//! 移动操控（安卓端远程操控教师端）
//!
//! 架构：
//!  - 教师端 Rust 启动一个 WebSocket 服务（默认端口 19281，监听 0.0.0.0）
//!  - 教师端右侧面板「移动操控」生成二维码，内容为 `{t:mctrl, v, ip, port, token}`
//!  - 安卓端扫码后以 `role=controller` 连接并携带 token 鉴权，之后：
//!      * 下行：接收教师端桌面 JPEG 帧（二进制，首字节 0x00 + JPEG 数据）
//!      * 上行：触摸 / 按键输入事件（文本 JSON），由 Rust 使用 SendInput 注入教师端
//!      * 上行：安卓摄像头 / 安卓桌面 JPEG 帧（二进制，首字节 0x01 / 0x02 + JPEG 数据）
//!  - 安卓上行的摄像头 / 桌面帧经由 Tauri 事件 `mobile-control://frame` 转发给前端面板展示
//!
//! 桌面采集使用 GDI（StretchBlt 缩放 + GetDIBits），JPEG 编码使用 image crate。

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use lazy_static::lazy_static;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;

/// 默认控制端口
pub const DEFAULT_PORT: u16 = 19281;
/// 端口探测范围（默认端口被占用时自动向后探测）
const PORT_PROBE_RANGE: u16 = 8;
/// 桌面帧最大宽度（等比缩放）
const MAX_FRAME_WIDTH: u32 = 1920;
/// 默认采集帧率
const DEFAULT_FPS: u64 = 8;
/// 默认 JPEG 质量
const DEFAULT_QUALITY: u8 = 75;
/// 安卓上行帧的最小间隔（约 16fps 上限，防洪泛）
const MIN_MEDIA_INTERVAL: Duration = Duration::from_millis(60);
/// 画面静止时的采集间隔退避（静止不代表可以完全不抓，仍要能立刻发现变化）
const STATIC_INTERVAL: Duration = Duration::from_millis(400);
/// 静止期间补发缓存 JPEG 的间隔（供新连接 / 丢包恢复）
const STATIC_REFRESH: Duration = Duration::from_millis(700);

/// 二进制帧首字节：教师端桌面
const FRAME_DESKTOP: u8 = 0x00;
/// 二进制帧首字节：安卓摄像头
const FRAME_CAMERA: u8 = 0x01;
/// 二进制帧首字节：安卓桌面
const FRAME_SCREEN: u8 = 0x02;
/// 二进制帧首字节：安卓音频（0x03 + 4 字节小端采样率 + PCM16 单声道）
const FRAME_AUDIO: u8 = 0x03;

// ============================================================================
// 状态定义
// ============================================================================

/// 已连接的安卓操控端信息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControllerInfo {
    pub id: u64,
    pub name: String,
    pub camera: bool,
    pub screen: bool,
    pub connected_at: u64,
}

/// 采集配置
#[derive(Debug, Clone)]
struct CaptureConfig {
    fps: u64,
    quality: u8,
    max_width: u32,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self { fps: DEFAULT_FPS, quality: DEFAULT_QUALITY, max_width: MAX_FRAME_WIDTH }
    }
}

/// 服务内部状态
#[derive(Default)]
struct Inner {
    running: bool,
    port: u16,
    /// H.264 流媒体接收端口（0 = 未启动），随本服务联动启停
    stream_port: u16,
    token: String,
    next_id: u64,
    controllers: HashMap<u64, ControllerInfo>,
    desktop_width: u32,
    desktop_height: u32,
    frames_sent: u64,
    media_frames: u64,
}

/// 对外暴露的状态（前端轮询）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileControlStatus {
    pub running: bool,
    pub port: u16,
    pub token: String,
    /// 二维码负载（JSON 字符串）
    pub qr_payload: String,
    /// H.264 流媒体接收端口（0 = 未启动）
    pub stream_port: u16,
    pub desktop_width: u32,
    pub desktop_height: u32,
    pub frames_sent: u64,
    pub media_frames: u64,
    pub controllers: Vec<ControllerInfo>,
}

lazy_static! {
    static ref STATE: Mutex<Inner> = Mutex::new(Inner::default());
    static ref FRAME_TX: Mutex<Option<broadcast::Sender<Vec<u8>>>> = Mutex::new(None);
    static ref APP_HANDLE: Mutex<Option<AppHandle>> = Mutex::new(None);
    static ref CAPTURE_CONFIG: Mutex<CaptureConfig> = Mutex::new(CaptureConfig::default());
    /// 重写版下行服务实例（教师端桌面 → 手机，H.264 硬编推流）
    static ref DOWNLINK: Mutex<Option<crate::mc_server::McDownlinkService>> = Mutex::new(None);
    static ref ACCEPT_TASK: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> =
        Mutex::new(None);
}

/// 服务停止标志
static STOP: AtomicBool = AtomicBool::new(false);
/// 服务代次，避免重启时旧线程复活
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// 当前在线安卓端数量（采集线程据此决定是否抓屏）
static CONTROLLER_COUNT: AtomicUsize = AtomicUsize::new(0);
/// 前端面板是否正在观看（决定是否转发安卓上行帧）
static HOST_WATCHING: AtomicBool = AtomicBool::new(false);

// ============================================================================
// Tauri 命令
// ============================================================================

/// 启动移动操控服务
#[tauri::command]
pub async fn start_mobile_control(
    app: AppHandle,
    port: Option<u16>,
) -> Result<MobileControlStatus, String> {
    // 已在运行则直接返回当前状态
    {
        let state = STATE.lock().map_err(|_| "状态锁已损坏")?;
        if state.running {
            let status = build_status(&state);
            drop(state);
            return Ok(status);
        }
    }

    let base_port = port.filter(|p| *p > 0).unwrap_or(DEFAULT_PORT);

    // 探测可用端口
    let mut listener: Option<TcpListener> = None;
    let mut bound_port = 0u16;
    for p in base_port..base_port + PORT_PROBE_RANGE {
        match TcpListener::bind(("0.0.0.0", p)).await {
            Ok(l) => {
                listener = Some(l);
                bound_port = p;
                break;
            }
            Err(_) => continue,
        }
    }
    let listener =
        listener.ok_or_else(|| format!("端口 {}~{} 均被占用", base_port, base_port + PORT_PROBE_RANGE - 1))?;

    let token = generate_token();
    let (tx, _) = broadcast::channel::<Vec<u8>>(8);

    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    STOP.store(false, Ordering::SeqCst);
    {
        let mut state = STATE.lock().map_err(|_| "状态锁已损坏")?;
        // 服务启动即允许转发安卓回传帧（面板挂载时也会再置 true）
        HOST_WATCHING.store(true, Ordering::SeqCst);
        *FRAME_TX.lock().map_err(|_| "状态锁已损坏")? = Some(tx.clone());
        *APP_HANDLE.lock().map_err(|_| "状态锁已损坏")? = Some(app.clone());

        state.running = true;
        state.port = bound_port;
        state.token = token;
        state.next_id = 0;
        state.controllers.clear();
        state.desktop_width = 0;
        state.desktop_height = 0;
        state.frames_sent = 0;
        state.media_frames = 0;
        state.stream_port = 0;
    }

    // 必须先确定媒体端口，再开放控制连接；否则手机可能在 welcome 中收到 0，
    // 并按控制端口 +1 猜端口，遇到端口占用时视频会持续发往错误端口。
    let stream_port = bound_port + 1;
    match crate::h264_stream_service::start_stream_listener(app.clone(), stream_port).await {
        Ok(sp) => {
            if let Ok(mut state) = STATE.lock() {
                state.stream_port = sp;
            }
            log("[移动操控]", &format!("H.264 流媒体服务已联动启动，端口 {}", sp));
        }
        Err(e) => {
            log("[移动操控]", &format!("H.264 流媒体服务启动失败: {}", e));
        }
    }

    // 接受连接（记录 AbortHandle，停止时可立即释放监听端口）
    let accept_tx = tx.clone();
    let accept_app = app.clone();
    let handle = tauri::async_runtime::spawn(async move {
        accept_loop(listener, accept_tx, accept_app).await;
    });
    if let Ok(mut slot) = ACCEPT_TASK.lock() {
        *slot = Some(handle);
    }

    // 桌面采集线程
    std::thread::spawn(move || capture_loop(tx, app, generation));

    // 重写版下行服务：教师端桌面经 DXGI 采集 + NVENC 硬编，用新协议推给手机。
    // 与上面那条旧链路（JPEG 走 WS）并存，等 P6 收尾再统一。
    match crate::mc_server::McDownlinkService::start(
        crate::mc_server::REWRITE_DOWNLINK_PORT,
        crate::mc_downlink::CaptureRegion::virtual_desktop(),
    ) {
        Ok(svc) => {
            let p = svc.port();
            if let Ok(mut d) = DOWNLINK.lock() {
                *d = Some(svc);
            }
            log("下行", &format!("下行服务已启动，端口 {}", p));
        }
        Err(e) => {
            // 下行起不来时手机**看不到教师桌面**（新协议下行是唯一出画面的路，
            // 旧 JPEG 兜底已在 P2 迁移后停收帧）。所以这不再是「不影响旧链路」
            // 的可降级故障，必须显眼——真机联调时它被降级成一行普通日志，
            // 表现只是「手机连不上」，排查方向完全跑偏。
            log("下行", &format!(
                "⚠ 下行服务启动失败，手机将看不到教师桌面：{}（端口 {}）",
                e,
                crate::mc_server::REWRITE_DOWNLINK_PORT
            ));
        }
    }

    log("[移动操控]", &format!("服务已启动，端口 {}", bound_port));
    Ok(current_status()?)
}

/// 停止移动操控服务
#[tauri::command]
pub async fn stop_mobile_control() -> Result<MobileControlStatus, String> {
    STOP.store(true, Ordering::SeqCst);
    // 停掉重写下行服务（含采集编码管道）
    let mut dl = match DOWNLINK.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    if let Some(svc) = dl.take() {
        svc.stop();
    }
    if let Ok(mut slot) = ACCEPT_TASK.lock() {
        if let Some(h) = slot.take() {
            h.abort();
        }
    }
    if let Ok(mut tx) = FRAME_TX.lock() {
        *tx = None;
    }
    if let Ok(mut state) = STATE.lock() {
        state.running = false;
        state.controllers.clear();
        state.frames_sent = 0;
        state.media_frames = 0;
    }
    CONTROLLER_COUNT.store(0, Ordering::SeqCst);
    HOST_WATCHING.store(false, Ordering::SeqCst);
    // 联动停止 H.264 流媒体接收服务
    crate::h264_stream_service::stop_stream_listener();
    if let Ok(mut state) = STATE.lock() {
        state.stream_port = 0;
    }
    log("[移动操控]", "服务已停止");
    Ok(current_status()?)
}

/// 查询移动操控状态
#[tauri::command]
pub fn get_mobile_control_status() -> Result<MobileControlStatus, String> {
    current_status()
}

/// 刷新访问令牌（已连接设备会被保留在旧令牌下，重启服务更彻底）
#[tauri::command]
pub async fn refresh_mobile_control_token() -> Result<MobileControlStatus, String> {
    let mut state = STATE.lock().map_err(|_| "状态锁已损坏")?;
    state.token = generate_token();
    Ok(build_status(&state))
}

/// 前端面板是否正在观看安卓上行帧
#[tauri::command]
pub fn set_mobile_control_watching(watching: bool) -> Result<(), String> {
    HOST_WATCHING.store(watching, Ordering::SeqCst);
    Ok(())
}

/// 查询上行（手机画面/音频）播放状态
///
/// 前端 `MobileCastOverlay` 用它判断要不要退出 WebView 全屏：
/// 教师端原生窗口一旦打开（`display_on`），WebView 就不再叠第二层画面。
/// 这样「三态互斥」在教师端是单一裁决源——Rust 说了算，前端只跟随。
#[tauri::command]
pub fn get_mc_uplink_status() -> Result<crate::mc_server::UplinkSnapshot, String> {
    let dl = DOWNLINK.lock().map_err(|_| "下行服务锁已损坏")?;
    match dl.as_ref() {
        Some(svc) => Ok(svc.uplink_snapshot()),
        None => Ok(crate::mc_server::UplinkSnapshot::default()),
    }
}

/// 教师端主动清空手机画上的批注
///
/// 与手机端「清空」对称。一期只做教师端→本机清空；
/// 让手机端也同步清空需要额外下发一条 AnnotationCmd（P6 统一收）。
#[tauri::command]
pub fn clear_mc_annotation() -> Result<(), String> {
    let dl = DOWNLINK.lock().map_err(|_| "下行服务锁已损坏")?;
    if let Some(svc) = dl.as_ref() {
        svc.clear_annotation();
    }
    Ok(())
}

/// 更新采集参数（帧率 / 质量 / 最大宽度）
#[tauri::command]
pub fn set_mobile_control_config(
    fps: Option<u64>,
    quality: Option<u32>,
    max_width: Option<u32>,
) -> Result<(), String> {
    let mut cfg = CAPTURE_CONFIG.lock().map_err(|_| "状态锁已损坏")?;
    if let Some(v) = fps {
        cfg.fps = v.clamp(2, 24);
    }
    if let Some(v) = quality {
        cfg.quality = v.clamp(20, 90) as u8;
    }
    if let Some(v) = max_width {
        cfg.max_width = v.clamp(480, 1920);
    }
    Ok(())
}

// ============================================================================
// 内部工具
// ============================================================================

/// 把一条已格式化好的行同时写 stdout 和排障文件。`pub` 给其它模块用。
pub fn dev_log_append(line: &str) {
    println!("{}", line);
    append_to_file(line);
}

fn append_to_file(line: &str) {
    if let Some(mutex) = DEBUG_LOG.get_or_init(|| {
        let p = std::env::temp_dir().join("mc_debug.log");
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .ok()
            .map(std::sync::Mutex::new)
    }) {
        let mut f = match mutex.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        use std::io::Write;
        let _ = f.write_all((line.to_string() + "\n").as_bytes());
    }
}

/// 把一行写进排障日志文件 + stdout。`pub` 给其它文件用。
///
/// 动因：真机联调用时我只拿到用户手挑的几行 console 片段，
/// 关键前后文常缺失；落盘后你直接给我整份就行。
pub fn mc_log_line(tag: &str, msg: &str) -> String {
    let line = format!(
        "{} [{}] {}",
        chrono::Local::now().format("%H:%M:%S%.3f"),
        tag,
        msg
    );
    println!("[移动操控][{}] {}", tag, msg);
    append_to_file(&line);
    line
}

fn log(tag: &str, msg: &str) {
    let _ = mc_log_line(tag, msg);
}

static DEBUG_LOG: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> =
    std::sync::OnceLock::new();

fn generate_token() -> String {
    let uuid = uuid::Uuid::new_v4().simple().to_string();
    uuid[..16].to_string()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn build_status(state: &Inner) -> MobileControlStatus {
    let mut controllers: Vec<ControllerInfo> = state.controllers.values().cloned().collect();
    controllers.sort_by_key(|c| c.id);
    let qr_payload = if state.running {
        serde_json::json!({
            "t": "mctrl",
            "v": 1,
            "ip": preferred_ip(),
            "port": state.port,
            "token": state.token,
        })
        .to_string()
    } else {
        String::new()
    };
    MobileControlStatus {
        running: state.running,
        port: state.port,
        token: state.token.clone(),
        qr_payload,
        stream_port: state.stream_port,
        desktop_width: state.desktop_width,
        desktop_height: state.desktop_height,
        frames_sent: state.frames_sent,
        media_frames: state.media_frames,
        controllers,
    }
}

fn current_status() -> Result<MobileControlStatus, String> {
    let state = STATE.lock().map_err(|_| "状态锁已损坏")?;
    Ok(build_status(&state))
}

/// 首选本机 IP（供二维码使用；多网卡场景由前端面板选择后重建二维码负载）
fn preferred_ip() -> String {
    crate::network_config::get_local_ip()
}

// ============================================================================
// WebSocket 服务
// ============================================================================

async fn accept_loop(listener: TcpListener, tx: broadcast::Sender<Vec<u8>>, app: AppHandle) {
    loop {
        if STOP.load(Ordering::SeqCst) {
            break;
        }
        let accepted = tokio::select! {
            res = listener.accept() => res,
            _ = tokio::time::sleep(Duration::from_millis(300)) => continue,
        };
        let (stream, addr) = match accepted {
            Ok(v) => v,
            Err(e) => {
                log("服务", &format!("accept 失败: {}", e));
                continue;
            }
        };
        let conn_tx = tx.clone();
        let conn_app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = handle_connection(stream, conn_tx, conn_app).await {
                log(&addr.to_string(), &e);
            }
        });
    }
    log("服务", "监听循环已退出");
}

/// WebSocket 首帧（鉴权）
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectReq {
    role: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    name: String,
}

async fn handle_connection(
    stream: TcpStream,
    tx: broadcast::Sender<Vec<u8>>,
    app: AppHandle,
) -> Result<(), String> {
    let ws = tokio_tungstenite::accept_async(stream)
        .await
        .map_err(|e| format!("WebSocket 握手失败: {}", e))?;
    let (mut sink, mut stream) = ws.split();

    // 1. 读取鉴权首帧
    let first = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .map_err(|_| "鉴权超时".to_string())?;
    let first = first.ok_or("连接已关闭")?.map_err(|e| format!("读取失败: {}", e))?;
    let text = match first {
        Message::Text(t) => t,
        _ => return Err("首帧必须是文本 JSON".to_string()),
    };
    let req: ConnectReq =
        serde_json::from_str(&text).map_err(|e| format!("鉴权消息解析失败: {}", e))?;
    if req.role != "controller" {
        send_json(&mut sink, &serde_json::json!({"type":"error","message":"不支持的角色"})).await;
        return Err(format!("非法角色: {}", req.role));
    }
    let expected = { STATE.lock().map_err(|_| "状态锁已损坏")?.token.clone() };
    if expected.is_empty() || req.token != expected {
        send_json(&mut sink, &serde_json::json!({"type":"error","message":"令牌无效，请重新扫码"})).await;
        return Err("令牌校验失败".to_string());
    }

    // 2. 注册控制器
    let name = if req.name.trim().is_empty() {
        "Android".to_string()
    } else {
        req.name.trim().chars().take(32).collect()
    };
    let id = register_controller(name.clone());

    let (desk_w, desk_h, stream_port) = {
        let state = STATE.lock().map_err(|_| "状态锁已损坏")?;
        (state.desktop_width, state.desktop_height, state.stream_port)
    };
    send_json(
        &mut sink,
        &serde_json::json!({
            "type": "welcome",
            "id": id,
            "desktop": {"width": desk_w, "height": desk_h},
            "streamPort": stream_port,
            // 重写协议的下行端口：教师端桌面经 H.264 硬编推给手机的通道。
            // 手机收到后用 ClientHello 协商分辨率，随后收 DESKTOP_FRAME。
            "downlinkPort": crate::mc_server::REWRITE_DOWNLINK_PORT,
            "protocol": {"desktop": FRAME_DESKTOP, "camera": FRAME_CAMERA, "screen": FRAME_SCREEN, "audio": FRAME_AUDIO}
        }),
    )
    .await;

    log(&name, "已连接");

    // 3. 主循环：下行桌面帧 / 上行输入与媒体
    let mut frames = tx.subscribe();
    // 摄像头与桌面各自独立节流：两者共用一个时间槽会互相抢预算，
    // 桌面帧一多就把摄像头帧挤掉，表现为「手机直播很卡」
    let mut last_camera = Instant::now() - MIN_MEDIA_INTERVAL;
    let mut last_screen = Instant::now() - MIN_MEDIA_INTERVAL;
    let mut last_audio = Instant::now() - MIN_MEDIA_INTERVAL;
    loop {
        tokio::select! {
            frame = frames.recv() => {
                match frame {
                    Ok(mut f) => {
                        let mut msg = Vec::with_capacity(f.len() + 1);
                        msg.push(FRAME_DESKTOP);
                        msg.append(&mut f);
                        if sink.send(Message::Binary(msg)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        log(&name, &format!("落后 {} 帧（已跳过）", n));
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Text(t))) => {
                        if handle_text(&t, id, &app) {
                            let _ = send_json(&mut sink, &serde_json::json!({"type":"pong"})).await;
                        }
                    }
                    Some(Ok(Message::Binary(b))) => {
                        handle_media_frame(
                            &b,
                            id,
                            &app,
                            &mut last_camera,
                            &mut last_screen,
                            &mut last_audio,
                        );
                    }
                    Some(Ok(Message::Ping(p))) => {
                        let _ = sink.send(Message::Pong(p)).await;
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(e)) => {
                        log(&name, &format!("读取错误: {}", e));
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    unregister_controller(id);
    log(&name, "已断开");
    Ok(())
}

type WsSink = futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<TcpStream>, Message>;

async fn send_json(sink: &mut WsSink, value: &serde_json::Value) {
    let text = value.to_string();
    if let Err(e) = sink.send(Message::Text(text)).await {
        log("服务", &format!("发送失败: {}", e));
    }
}

fn register_controller(name: String) -> u64 {
    let id = {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        state.next_id += 1;
        state.next_id
    };
    if let Ok(mut state) = STATE.lock() {
        state.controllers.insert(
            id,
            ControllerInfo {
                id,
                name,
                camera: false,
                screen: false,
                connected_at: now_ms(),
            },
        );
    }
    CONTROLLER_COUNT.store(
        STATE.lock().map(|s| s.controllers.len()).unwrap_or(0),
        Ordering::SeqCst,
    );
    id
}

fn unregister_controller(id: u64) {
    if let Ok(mut state) = STATE.lock() {
        state.controllers.remove(&id);
        CONTROLLER_COUNT.store(state.controllers.len(), Ordering::SeqCst);
    }
}

/// 处理安卓端上行文本消息，返回 true 表示需要回复 pong
fn handle_text(text: &str, id: u64, app: &AppHandle) -> bool {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            log("输入", &format!("消息解析失败: {}", e));
            return false;
        }
    };
    match value.get("type").and_then(|t| t.as_str()).unwrap_or("") {
        "ping" => true,
        "input" => {
            if let Some(events) = value.get("events").and_then(|e| e.as_array()) {
                for ev in events {
                    if let Ok(ev) = serde_json::from_value::<InputEvent>(ev.clone()) {
                        inject_event(&ev);
                    }
                }
            }
            false
        }
        "media" => {
            let camera = value.get("camera").and_then(|v| v.as_bool()).unwrap_or(false);
            let screen = value.get("screen").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Ok(mut state) = STATE.lock() {
                if let Some(c) = state.controllers.get_mut(&id) {
                    // 三态互斥：任一回传开启时，另一个必须同时关掉，
                    // 否则迟到的旧状态会把刚停掉的那个又置回开启
                    if camera {
                        c.camera = true;
                        c.screen = false;
                    } else if screen {
                        c.screen = true;
                        c.camera = false;
                    } else {
                        // 两者都关
                        c.camera = false;
                        c.screen = false;
                    }
                }
                if let Some(c) = state.controllers.get(&id) {
                    log("状态", &format!("媒体状态: camera={} screen={}", c.camera, c.screen));
                }
            }
            // 两边都关 = 手机明确说回传结束了。立刻收原生窗口，别等 3s 看门狗。
            // 锁顺序：STATE 块已在上面结束，这里再拿 DOWNLINK，不会反向嵌套。
            if !camera && !screen {
                if let Ok(dl) = DOWNLINK.lock() {
                    if let Some(svc) = dl.as_ref() {
                        svc.hide_display_now();
                    }
                }
            }
            let _ = app;
            false
        }
        _ => false,
    }
}

/// 转发安卓上行媒体帧（摄像头 / 桌面 / 音频）给前端全屏展示
fn handle_media_frame(
    data: &[u8],
    id: u64,
    app: &AppHandle,
    last_camera: &mut Instant,
    last_screen: &mut Instant,
    last_audio: &mut Instant,
) {
    if data.len() < 2 || !HOST_WATCHING.load(Ordering::SeqCst) {
        return;
    }
    let kind = match data[0] {
        FRAME_CAMERA => "camera",
        FRAME_SCREEN => "screen",
        FRAME_AUDIO => "audio",
        _ => return,
    };

    // 每类帧各占一个时间槽：音频约 100ms 一块，摄像头与桌面互不挤占
    let slot = match kind {
        "audio" => last_audio,
        "camera" => last_camera,
        _ => last_screen,
    };
    if slot.elapsed() < MIN_MEDIA_INTERVAL {
        return;
    }
    *slot = Instant::now();

    // 音频载荷：4 字节小端采样率 + PCM16 单声道
    let (payload_data, sample_rate) = if kind == "audio" {
        if data.len() < 6 {
            return;
        }
        let rate = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
        if rate < 8_000 || rate > 384_000 {
            return;
        }
        (&data[5..], Some(rate))
    } else {
        (&data[1..], None)
    };

    let name = STATE
        .lock()
        .ok()
        .and_then(|s| s.controllers.get(&id).map(|c| c.name.clone()))
        .unwrap_or_else(|| "Android".to_string());
    if let Ok(mut state) = STATE.lock() {
        state.media_frames += 1;
        // 有帧到达即置位：媒体开关的文本状态可能在启动期竞态中丢失，
        // 以实际画面为准自愈，否则全屏回显永远起不来（投不到教师端）。
        // 同时清掉另一个 —— 三态互斥，避免迟到的旧帧把已停掉的回传重新置位
        if let Some(c) = state.controllers.get_mut(&id) {
            match kind {
                "camera" => {
                    c.camera = true;
                    c.screen = false;
                }
                "screen" => {
                    c.screen = true;
                    c.camera = false;
                }
                _ => {}
            }
        }
    }

    // 优先走 WS 二进制帧通道（无 base64/JSON、不经 Tauri IPC——
    // 高频 base64 事件在 WebView 主线程反序列化是投屏卡顿的主因）
    let kind_code = match kind {
        "camera" => crate::h264_stream_service::FRAME_KIND_JPEG_CAMERA,
        "screen" => crate::h264_stream_service::FRAME_KIND_JPEG_SCREEN,
        _ => crate::h264_stream_service::FRAME_KIND_PCM_AUDIO,
    };
    let mut bin = Vec::with_capacity(payload_data.len() + 12);
    bin.extend_from_slice(&id.to_le_bytes()); // deviceId u64 LE
    if let Some(rate) = sample_rate {
        bin.extend_from_slice(&rate.to_le_bytes()); // 采样率 u32 LE（仅音频）
    }
    bin.extend_from_slice(payload_data);
    let ws_clients = crate::h264_stream_service::broadcast_frame(kind_code, 0, &bin);
    if ws_clients > 0 {
        return;
    }

    // 回退：无 WS 消费者时走旧 base64 + Tauri 事件（兼容未升级前端）
    let mut payload = serde_json::json!({
        "deviceId": id,
        "deviceName": name,
        "kind": kind,
        "data": BASE64.encode(payload_data),
        "ts": now_ms(),
    });
    if let Some(rate) = sample_rate {
        payload["sampleRate"] = serde_json::json!(rate);
    }
    let _ = app.emit("mobile-control://frame", payload);
}

// ============================================================================
// 输入注入（SendInput）
// ============================================================================

#[derive(Debug, Deserialize)]
struct InputEvent {
    kind: String,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    button: u8,
    #[serde(default)]
    delta: i32,
    #[serde(default)]
    down: bool,
    #[serde(default)]
    vk: u32,
    #[serde(default)]
    ext: bool,
    #[serde(default)]
    text: String,
}

/// Windows 鼠标事件标志：绝对坐标基于整个虚拟桌面（SDK 定义 0x0200，winapi 未导出同名常量）
#[cfg(windows)]
const MOUSEEVENTF_VIRTUALDESKTOP: u32 = 0x0200;

#[cfg(windows)]
fn inject_event(ev: &InputEvent) {
    use winapi::shared::minwindef::{BYTE, DWORD};
    use winapi::um::winuser::{
        keybd_event, mouse_event, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSEEVENTF_ABSOLUTE,
        MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
        MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
    };

    unsafe {
        match ev.kind.as_str() {
            // 归一化坐标（0~1，对应整个虚拟屏幕）
            "move" => {
                let dx = (ev.x.clamp(0.0, 1.0) * 65535.0).round() as i32;
                let dy = (ev.y.clamp(0.0, 1.0) * 65535.0).round() as i32;
                mouse_event(
                    MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESKTOP,
                    dx as DWORD,
                    dy as DWORD,
                    0,
                    0,
                );
            }
            "down" | "up" => {
                let flag: DWORD = match (ev.button, ev.kind.as_str()) {
                    (0, "down") => MOUSEEVENTF_LEFTDOWN,
                    (0, _) => MOUSEEVENTF_LEFTUP,
                    (1, "down") => MOUSEEVENTF_MIDDLEDOWN,
                    (1, _) => MOUSEEVENTF_MIDDLEUP,
                    (2, "down") => MOUSEEVENTF_RIGHTDOWN,
                    (2, _) => MOUSEEVENTF_RIGHTUP,
                    _ => 0,
                };
                if flag != 0 {
                    mouse_event(flag, 0, 0, 0, 0);
                }
            }
            "wheel" => {
                mouse_event(MOUSEEVENTF_WHEEL, 0, 0, ev.delta as DWORD, 0);
            }
            "key" => {
                if ev.vk == 0 || ev.vk > 0xFE {
                    return;
                }
                let mut flags: DWORD = if ev.down { 0 } else { KEYEVENTF_KEYUP };
                if ev.ext {
                    flags |= KEYEVENTF_EXTENDEDKEY;
                }
                keybd_event(ev.vk as BYTE, 0, flags, 0);
            }
            "text" => {
                for ch in ev.text.chars().take(64) {
                    if let Some((vk, shift)) = vk_for_char(ch) {
                        if shift {
                            keybd_event(0x10, 0, 0, 0); // VK_SHIFT down
                        }
                        keybd_event(vk, 0, 0, 0);
                        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
                        if shift {
                            keybd_event(0x10, 0, KEYEVENTF_KEYUP, 0);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// ASCII 字符 → Windows 虚拟键（返回值：(vk, 是否需要 Shift)）
#[cfg(windows)]
fn vk_for_char(ch: char) -> Option<(u8, bool)> {
    // 字母
    if ch.is_ascii_alphabetic() {
        return Some((ch.to_ascii_uppercase() as u8, ch.is_ascii_uppercase()));
    }
    // 数字
    if ch.is_ascii_digit() {
        return Some((ch as u8, false));
    }
    // 需要 Shift 的符号 → 先换算成未按 Shift 的基础键
    let (base, need_shift) = match ch {
        ')' => ('0', true),
        '!' => ('1', true),
        '@' => ('2', true),
        '#' => ('3', true),
        '$' => ('4', true),
        '%' => ('5', true),
        '^' => ('6', true),
        '&' => ('7', true),
        '*' => ('8', true),
        '(' => ('9', true),
        '_' => ('-', true),
        '+' => ('=', true),
        '{' => ('[', true),
        '}' => (']', true),
        '|' => ('\\', true),
        ':' => (';', true),
        '"' => ('\'', true),
        '<' => (',', true),
        '>' => ('.', true),
        '?' => ('/', true),
        '~' => ('`', true),
        other => (other, false),
    };
    let vk = match base {
        ' ' => 0x20,
        '\t' => 0x09,
        '\n' | '\r' => 0x0D,
        '-' => 0xBD,
        '=' => 0xBB,
        '[' => 0xDB,
        ']' => 0xDD,
        '\\' => 0xDC,
        ';' => 0xBA,
        '\'' => 0xDE,
        '`' => 0xC0,
        ',' => 0xBC,
        '.' => 0xBE,
        '/' => 0xBF,
        _ => return None,
    };
    Some((vk, need_shift))
}

#[cfg(not(windows))]
fn inject_event(_ev: &InputEvent) {
    // 非 Windows 平台不支持输入注入
}

// ============================================================================
// 桌面采集 + JPEG 编码 + 广播
// ============================================================================

fn capture_loop(tx: broadcast::Sender<Vec<u8>>, _app: AppHandle, generation: u64) {
    // 低于正常优先级：抓屏+编码是纯后台工作，绝不能和界面抢 CPU，
    // 否则教师端自己的鼠标/窗口都会被它顶得发涩
    set_capture_thread_priority();
    let mut last_size: (u32, u32) = (0, 0);
    // 上一帧像素哈希 / 缓存的 JPEG：画面没变就不再重复编码
    let mut last_hash: Option<u64> = None;
    let mut cached_jpeg: Option<Vec<u8>> = None;
    // 连续几帧画面无变化（用于退避）
    let mut static_streak: u32 = 0;
    let mut last_push = Instant::now();
    while !STOP.load(Ordering::SeqCst) && GENERATION.load(Ordering::SeqCst) == generation {
        // 没有控制器、或有控制器正在回传（摄像直播 / 桌面投屏）时暂停采集：
        // 手机此时看的是自己的画面，不需要教师端桌面。停掉 GDI 抓屏 + JPEG 编码，
        // 教师端 CPU 立刻降下来——这是投屏时教师端卡顿的主因。
        // 回传停止后 300ms 内自动恢复，无需重启服务。
        let any_streaming = STATE
            .lock()
            .map(|s| s.controllers.values().any(|c| c.camera || c.screen))
            .unwrap_or(false);
        if CONTROLLER_COUNT.load(Ordering::SeqCst) == 0 || any_streaming {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        let (fps, quality, max_width) = {
            let cfg = CAPTURE_CONFIG.lock().map(|c| (c.fps, c.quality, c.max_width))
                .unwrap_or((DEFAULT_FPS, DEFAULT_QUALITY, MAX_FRAME_WIDTH));
            cfg
        };
        let interval = Duration::from_millis((1000 / fps.max(1)).max(30));
        let started = Instant::now();

        let frame = match capture_desktop(max_width) {
            Some(f) => f,
            None => {
                std::thread::sleep(Duration::from_millis(400));
                continue;
            }
        };
        if (frame.src_w, frame.src_h) != last_size {
            last_size = (frame.src_w, frame.src_h);
            if let Ok(mut state) = STATE.lock() {
                state.desktop_width = frame.src_w;
                state.desktop_height = frame.src_h;
            }
        }

        let hash = hash_pixels(&frame.bgra);
        let mut pushed = false;
        if last_hash == Some(hash) {
            // 画面完全没变：跳过 JPEG 编码（整条链路最贵的一步，1080p 约 34ms）。
            // 教学时桌面绝大多数时间是静止的，这一步能把空闲占用从 48% 单核压到 5% 上下，
            // 而清晰度、帧率在画面真动起来时完全不受影响。
            static_streak = static_streak.saturating_add(1);
            if let Some(cached) = &cached_jpeg {
                // 定期补发缓存帧：刚连上的设备、丢包后的设备仍能立刻拿到画面
                if last_push.elapsed() >= STATIC_REFRESH && tx.send(cached.clone()).is_ok() {
                    pushed = true;
                }
            }
        } else {
            static_streak = 0;
            if let Some(jpeg) = encode_jpeg(&frame, quality) {
                last_hash = Some(hash);
                cached_jpeg = Some(jpeg.clone());
                if tx.send(jpeg).is_ok() {
                    pushed = true;
                }
            }
        }
        if pushed {
            last_push = Instant::now();
            if let Ok(mut state) = STATE.lock() {
                state.frames_sent += 1;
            }
        }

        // 静止退避：连续几帧没变化就把采集频率降到 400ms 一次（仍会立刻响应画面变化）
        let target = if static_streak >= 2 {
            interval.max(STATIC_INTERVAL)
        } else {
            interval
        };
        let elapsed = started.elapsed();
        if elapsed < target {
            std::thread::sleep(target - elapsed);
        }
    }
    log("采集", "采集线程已退出");
}

/// 把采集线程压到「低于正常」优先级：界面、播放器永远优先于抓屏编码
#[cfg(windows)]
fn set_capture_thread_priority() {
    use winapi::um::processthreadsapi::{GetCurrentThread, SetThreadPriority};
    use winapi::um::winbase::THREAD_PRIORITY_BELOW_NORMAL;
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL as i32);
    }
}

#[cfg(not(windows))]
fn set_capture_thread_priority() {}

/// 快速像素哈希，用于判断画面是否变化（全帧 u64 折叠，1080p 约 0.5ms）
fn hash_pixels(buf: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in buf.chunks_exact(8) {
        h ^= u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 抓屏得到的一帧原始像素（BGRA，未编码）
struct DesktopFrame {
    /// BGRA8888，宽度 w、高度 h
    bgra: Vec<u8>,
    /// 编码尺寸（已按 max_width 等比缩小）
    w: u32,
    h: u32,
    /// 源（虚拟桌面）尺寸
    src_w: u32,
    src_h: u32,
}

/// 抓取整个虚拟桌面，返回未编码的 BGRA 像素
#[cfg(windows)]
fn capture_desktop(max_width: u32) -> Option<DesktopFrame> {
    use std::mem::{size_of, zeroed};
    use winapi::shared::minwindef::UINT;
    use winapi::shared::windef::{HBITMAP, HDC, HGDIOBJ, HWND};
    use winapi::um::wingdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits,
        SelectObject, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    };
    use winapi::um::winuser::{
        GetDC, GetDesktopWindow, GetSystemMetrics, ReleaseDC, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };

    unsafe fn grab(max_width: u32) -> Option<DesktopFrame> {
        let x0 = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y0 = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let sw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let sh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if sw <= 0 || sh <= 0 {
            return None;
        }
        let (sw, sh) = (sw as u32, sh as u32);
        let scale = (max_width as f32 / sw as f32).min(1.0);
        let tw = (((sw as f32 * scale) as u32).max(2) + 1) & !1;
        let th = (((sh as f32 * scale) as u32).max(2) + 1) & !1;

        let hwnd: HWND = GetDesktopWindow();
        let hdc: HDC = GetDC(hwnd);
        if hdc.is_null() {
            return None;
        }
        let memdc = CreateCompatibleDC(hdc);
        if memdc.is_null() {
            ReleaseDC(hwnd, hdc);
            return None;
        }
        let bmp: HBITMAP = CreateCompatibleBitmap(hdc, tw as i32, th as i32);
        if bmp.is_null() {
            DeleteDC(memdc);
            ReleaseDC(hwnd, hdc);
            return None;
        }
        let old: HGDIOBJ = SelectObject(memdc, bmp as HGDIOBJ);
        // 不需要缩放时用 BitBlt：实测 1920x1080 下 StretchBlt 22.3ms、BitBlt 仅约 2ms，
        // 是整条采集链路里最贵的一环（image 编码 31.4ms、GetDIBits 1.9ms、BGRA→RGB 4.7ms）
        if tw == sw && th == sh {
            BitBlt(memdc, 0, 0, tw as i32, th as i32, hdc, x0, y0, SRCCOPY);
        } else {
            // 需要缩放时才走 StretchBlt（直接缩到目标尺寸，比先全屏抓再缩快）
            StretchBlt(
                memdc,
                0,
                0,
                tw as i32,
                th as i32,
                hdc,
                x0,
                y0,
                sw as i32,
                sh as i32,
                SRCCOPY,
            );
        }

        let mut bmi: BITMAPINFO = zeroed();
        let header: &mut BITMAPINFOHEADER = &mut bmi.bmiHeader;
        header.biSize = size_of::<BITMAPINFOHEADER>() as UINT;
        header.biWidth = tw as i32;
        header.biHeight = -(th as i32); // 自底向上 → 正立像素顺序
        header.biPlanes = 1;
        header.biBitCount = 32;
        header.biCompression = BI_RGB;

        let mut bgra = vec![0u8; (tw * th * 4) as usize];
        let rows = GetDIBits(
            memdc,
            bmp,
            0,
            th,
            bgra.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(memdc, old);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(memdc);
        ReleaseDC(hwnd, hdc);

        if rows == 0 || bgra.len() < (tw * th * 4) as usize {
            return None;
        }

        Some(DesktopFrame {
            bgra,
            w: tw,
            h: th,
            src_w: sw,
            src_h: sh,
        })
    }

    unsafe { grab(max_width) }
}

/// 把抓屏得到的 BGRA 像素编码成 JPEG
#[cfg(windows)]
fn encode_jpeg(frame: &DesktopFrame, quality: u8) -> Option<Vec<u8>> {
    let (tw, th) = (frame.w, frame.h);
    // BGRA → RGB
    let mut rgb = Vec::with_capacity((tw * th * 3) as usize);
    for px in frame.bgra.chunks_exact(4) {
        rgb.push(px[2]);
        rgb.push(px[1]);
        rgb.push(px[0]);
    }

    let mut out: Vec<u8> = Vec::with_capacity((tw * th / 6) as usize);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    match encoder.encode(&rgb, tw, th, image::ColorType::Rgb8.into()) {
        Ok(()) => Some(out),
        Err(e) => {
            log("采集", &format!("JPEG 编码失败: {}", e));
            None
        }
    }
}

#[cfg(not(windows))]
fn capture_desktop(_max_width: u32) -> Option<DesktopFrame> {
    None
}

#[cfg(not(windows))]
fn encode_jpeg(_frame: &DesktopFrame, _quality: u8) -> Option<Vec<u8>> {
    None
}
