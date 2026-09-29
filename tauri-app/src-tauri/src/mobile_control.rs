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
const DEFAULT_FPS: u64 = 12;
/// 默认 JPEG 质量
const DEFAULT_QUALITY: u8 = 75;
/// 安卓上行帧的最小间隔（约 16fps 上限，防洪泛）
const MIN_MEDIA_INTERVAL: Duration = Duration::from_millis(60);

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

    let mut state = STATE.lock().map_err(|_| "状态锁已损坏")?;
    let token = generate_token();
    let (tx, _) = broadcast::channel::<Vec<u8>>(8);

    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    STOP.store(false, Ordering::SeqCst);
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
    drop(state);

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

    log("[移动操控]", &format!("服务已启动，端口 {}", bound_port));
    Ok(current_status()?)
}

/// 停止移动操控服务
#[tauri::command]
pub async fn stop_mobile_control() -> Result<MobileControlStatus, String> {
    STOP.store(true, Ordering::SeqCst);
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

fn log(tag: &str, msg: &str) {
    println!("[移动操控][{}] {}", tag, msg);
}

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

    let (desk_w, desk_h) = {
        let state = STATE.lock().map_err(|_| "状态锁已损坏")?;
        (state.desktop_width, state.desktop_height)
    };
    send_json(
        &mut sink,
        &serde_json::json!({
            "type": "welcome",
            "id": id,
            "desktop": {"width": desk_w, "height": desk_h},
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
                    c.camera = camera;
                    c.screen = screen;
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
        // 以实际画面为准自愈，否则全屏回显永远起不来（投不到教师端）
        if let Some(c) = state.controllers.get_mut(&id) {
            match kind {
                "camera" => c.camera = true,
                "screen" => c.screen = true,
                _ => {}
            }
        }
    }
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
    let mut last_size: (u32, u32) = (0, 0);
    while !STOP.load(Ordering::SeqCst) && GENERATION.load(Ordering::SeqCst) == generation {
        if CONTROLLER_COUNT.load(Ordering::SeqCst) == 0 {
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

        match capture_desktop_jpeg(max_width, quality) {
            Some((jpeg, w, h)) => {
                if (w, h) != last_size {
                    last_size = (w, h);
                    if let Ok(mut state) = STATE.lock() {
                        state.desktop_width = w;
                        state.desktop_height = h;
                    }
                }
                if tx.send(jpeg).is_ok() {
                    if let Ok(mut state) = STATE.lock() {
                        state.frames_sent += 1;
                    }
                }
            }
            None => {
                std::thread::sleep(Duration::from_millis(400));
                continue;
            }
        }

        let elapsed = started.elapsed();
        if elapsed < interval {
            std::thread::sleep(interval - elapsed);
        }
    }
    log("采集", "采集线程已退出");
}

/// 抓取整个虚拟桌面并编码为 JPEG，返回 (jpeg, 桌面宽, 桌面高)
#[cfg(windows)]
fn capture_desktop_jpeg(max_width: u32, quality: u8) -> Option<(Vec<u8>, u32, u32)> {
    use std::mem::{size_of, zeroed};
    use winapi::shared::minwindef::UINT;
    use winapi::shared::windef::{HBITMAP, HDC, HGDIOBJ, HWND};
    use winapi::um::wingdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, SelectObject,
        StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    };
    use winapi::um::winuser::{
        GetDC, GetDesktopWindow, GetSystemMetrics, ReleaseDC, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };

    unsafe fn grab(
        max_width: u32,
        quality: u8,
    ) -> Option<(Vec<u8>, u32, u32)> {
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
        // StretchBlt 直接缩放到目标尺寸（比先全屏抓取再缩放快得多）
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

        // BGRA → RGB
        let mut rgb = Vec::with_capacity((tw * th * 3) as usize);
        for px in bgra.chunks_exact(4) {
            rgb.push(px[2]);
            rgb.push(px[1]);
            rgb.push(px[0]);
        }

        let mut out: Vec<u8> = Vec::with_capacity((tw * th / 6) as usize);
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
        match encoder.encode(&rgb, tw, th, image::ColorType::Rgb8.into()) {
            Ok(()) => Some((out, sw, sh)),
            Err(e) => {
                log("采集", &format!("JPEG 编码失败: {}", e));
                None
            }
        }
    }

    unsafe { grab(max_width, quality) }
}

#[cfg(not(windows))]
fn capture_desktop_jpeg(_max_width: u32, _quality: u8) -> Option<(Vec<u8>, u32, u32)> {
    None
}
