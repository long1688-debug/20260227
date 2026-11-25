//! H.264 流媒体接收服务 (教师端)
//!
//! 接收安卓端推送的 H.264/AAC 流，解码后转发给前端展示。
//!
//! 架构:
//!  - TCP 监听端口 (默认 19282)
//!  - 二进制协议解析
//!  - FFmpeg 解码 H.264/AAC
//!  - Tauri 事件转发给前端

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use futures_util::{SinkExt, StreamExt};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};

/// 默认流媒体接收端口
pub const DEFAULT_STREAM_PORT: u16 = 19282;

/// 协议魔数
const MAGIC: u16 = 0x4D43;
const HEADER_SIZE: usize = 8;

/// 帧类型
const TYPE_VIDEO_NALU: u8 = 0x01;
const TYPE_AUDIO_AAC: u8 = 0x02;
const TYPE_CONTROL: u8 = 0x03;
const TYPE_IFRAME_REQUEST: u8 = 0x04;
const TYPE_STATS: u8 = 0x05;

/// 标志位
const FLAG_KEY_FRAME: u8 = 0x01;
const FLAG_AUDIO: u8 = 0x02;

// ============================================================================
// WS 二进制帧通道的帧类型（与前端 frameChannel.ts 的 FrameKind 对应）
// ============================================================================
pub const FRAME_KIND_VIDEO_H264: u8 = 0x01;
pub const FRAME_KIND_AUDIO_AAC: u8 = 0x02;
/// 旧链路（WS 19281）回传的摄像头 JPEG：负载 = [deviceId u64 LE][JPEG]
pub const FRAME_KIND_JPEG_CAMERA: u8 = 0x10;
/// 旧链路回传的桌面 JPEG：负载 = [deviceId u64 LE][JPEG]
pub const FRAME_KIND_JPEG_SCREEN: u8 = 0x11;
/// 旧链路回传的 PCM16 音频：负载 = [deviceId u64 LE][采样率 u32 LE][PCM16]
pub const FRAME_KIND_PCM_AUDIO: u8 = 0x12;

/// 向 WS 帧通道广播一帧二进制数据，返回送达的前端客户端数（0 = 无消费者）。
/// 其他模块（如 mobile_control 的旧链路帧）用它替代 base64 + Tauri IPC 事件。
pub fn broadcast_frame(kind: u8, flags: u8, payload: &[u8]) -> usize {
    let mut bin = Vec::with_capacity(payload.len() + 2);
    bin.push(kind);
    bin.push(flags);
    bin.extend_from_slice(payload);
    FRAME_TX.send(Message::Binary(bin)).unwrap_or(0)
}

// ============================================================================
// 状态定义
// ============================================================================

/// 已连接的设备信息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamDevice {
    pub device_id: String,
    pub stream_type: String,  // "camera" | "screen"
    pub connected_at: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u32,
    pub total_bytes_received: u64,
    pub total_frames_received: u64,
}

/// 服务内部状态
#[derive(Default)]
struct Inner {
    running: bool,
    port: u16,
    /// WebSocket 帧通道端口（0 = 未启动）
    ws_port: u16,
    devices: HashMap<String, StreamDevice>,
    total_bytes_received: u64,
    total_frames_received: u64,
}

/// 对外暴露的状态
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamServiceStatus {
    pub running: bool,
    pub port: u16,
    pub devices: Vec<StreamDevice>,
    pub total_bytes_received: u64,
    pub total_frames_received: u64,
}

lazy_static::lazy_static! {
    static ref STATE: Mutex<Inner> = Mutex::new(Inner::default());
    static ref STOP: AtomicBool = AtomicBool::new(false);
    static ref GENERATION: AtomicU64 = AtomicU64::new(0);
    /// 前端帧消费通道（WebSocket 二进制广播）。
    /// 视频/音频帧以 [类型(1)][标志(1)][负载] 的裸二进制下发，
    /// 取代高频 base64+JSON 的 Tauri IPC 事件——后者在 WebView 主线程
    /// 反序列化，30fps 视频 + 48/s 音频包是投屏时教师端卡顿的主因。
    static ref FRAME_TX: broadcast::Sender<Message> = broadcast::channel(256).0;
}

// ============================================================================
// Tauri 命令
// ============================================================================

/// 启动流媒体接收服务
#[tauri::command]
pub async fn start_stream_service(
    app: AppHandle,
    port: Option<u16>,
) -> Result<StreamServiceStatus, String> {
    let preferred = port.unwrap_or(DEFAULT_STREAM_PORT);
    start_stream_listener(app, preferred).await?;
    Ok(current_status()?)
}

/// 内部启动：探测端口绑定并进入接受循环，返回实际绑定端口。
/// 供移动操控服务（mobile_control.rs）联动启动——前端从未调用 start_stream_service，
/// 19282 无人监听是「安卓摄像直播教师端无画面」的直接原因之一。
pub async fn start_stream_listener(app: AppHandle, preferred_port: u16) -> Result<u16, String> {
    // 已在运行：直接复用当前端口（避免重复监听）
    {
        let state = STATE.lock().map_err(|_| "状态锁已损坏")?;
        if state.running {
            return Ok(state.port);
        }
    }

    let mut bound: Option<(TcpListener, u16)> = None;
    for p in preferred_port..preferred_port + 4 {
        match TcpListener::bind(("0.0.0.0", p)).await {
            Ok(l) => {
                bound = Some((l, p));
                break;
            }
            Err(_) => continue,
        }
    }
    let (listener, port) = bound
        .ok_or_else(|| format!("流媒体端口 {}~{} 均被占用", preferred_port, preferred_port + 3))?;

    // WebSocket 二进制帧通道（仅本机前端消费）：端口 = 流端口 + 1 起探测。
    // 前端连上后视频/音频帧走裸二进制，跳过 base64 + Tauri IPC。
    // 注意：必须在持有 STATE 锁之前完成所有 await，否则 MutexGuard 跨 await 会导致
    // future 不满足 Send（async_runtime::spawn 编译报错）。
    let mut ws_port: u16 = 0;
    let mut ws_listener: Option<TcpListener> = None;
    for p in (port + 1)..(port + 5) {
        match TcpListener::bind(("127.0.0.1", p)).await {
            Ok(l) => {
                ws_port = p;
                ws_listener = Some(l);
                break;
            }
            Err(_) => continue,
        }
    }

    {
        let mut state = STATE.lock().map_err(|_| "状态锁已损坏")?;
        state.running = true;
        state.port = port;
        state.ws_port = ws_port;
        state.devices.clear();
        state.total_bytes_received = 0;
        state.total_frames_received = 0;
    }

    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    STOP.store(false, Ordering::SeqCst);

    let accept_app = app.clone();
    tauri::async_runtime::spawn(async move {
        accept_loop(listener, accept_app, generation).await;
    });

    if let Some(l) = ws_listener {
        tauri::async_runtime::spawn(ws_accept_loop(l));
        log("服务", &format!("WebSocket 帧通道已启动 ws://127.0.0.1:{}", ws_port));
    } else {
        log("服务", "WebSocket 帧通道启动失败，前端将回退 Tauri 事件");
    }

    log("服务", &format!("已启动，端口 {}", port));
    Ok(port)
}

/// 内部停止（供移动操控服务联动停止）
pub fn stop_stream_listener() {
    STOP.store(true, Ordering::SeqCst);
    if let Ok(mut state) = STATE.lock() {
        state.running = false;
        state.devices.clear();
    }
    log("服务", "已停止");
}

/// 停止流媒体接收服务
#[tauri::command]
pub async fn stop_stream_service() -> Result<StreamServiceStatus, String> {
    STOP.store(true, Ordering::SeqCst);

    let mut state = STATE.lock().map_err(|_| "状态锁已损坏")?;
    state.running = false;
    state.devices.clear();
    drop(state);

    log("服务", "已停止");
    Ok(current_status()?)
}

/// 查询流媒体服务状态
#[tauri::command]
pub fn get_stream_service_status() -> Result<StreamServiceStatus, String> {
    current_status()
}

/// 请求指定设备生成 I 帧
#[tauri::command]
pub fn request_iframe(device_id: String) -> Result<(), String> {
    log("I帧请求", &format!("请求设备 {} 生成 I 帧", device_id));
    // 实际实现需要通过连接下发命令
    Ok(())
}

// ============================================================================
// 内部工具
// ============================================================================

fn log(tag: &str, msg: &str) {
    println!("[流媒体][{}] {}", tag, msg);
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn current_status() -> Result<StreamServiceStatus, String> {
    let state = STATE.lock().map_err(|_| "状态锁已损坏")?;
    Ok(StreamServiceStatus {
        running: state.running,
        port: state.port,
        devices: state.devices.values().cloned().collect(),
        total_bytes_received: state.total_bytes_received,
        total_frames_received: state.total_frames_received,
    })
}

/// 每 10 秒下发一条 control 心跳帧，喂住安卓端 30s 的 socket 读超时，
/// 避免画面每 30 秒断连重连一次
async fn heartbeat_loop(mut write_half: tokio::net::tcp::OwnedWriteHalf) {
    let payload = b"{\"cmd\":\"heartbeat\"}";
    let mut frame = Vec::with_capacity(HEADER_SIZE + payload.len());
    frame.extend_from_slice(&MAGIC.to_be_bytes());
    frame.push(TYPE_CONTROL);
    frame.push(0u8);
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    let mut interval = tokio::time::interval(Duration::from_secs(10));
    loop {
        interval.tick().await;
        if write_half.write_all(&frame).await.is_err() {
            break;
        }
    }
}

// ============================================================================
// WebSocket 帧通道（本机前端 → 二进制直推）
// ============================================================================

async fn ws_accept_loop(listener: TcpListener) {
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
                log("WS", &format!("accept 失败: {}", e));
                continue;
            }
        };

        let rx = FRAME_TX.subscribe();
        log("WS", &format!("前端已连接 {}", addr));
        tauri::async_runtime::spawn(async move {
            if let Err(e) = handle_ws_client(stream, rx).await {
                log("WS", &format!("连接结束: {}", e));
            }
        });
    }
    log("WS", "监听循环已退出");
}

async fn handle_ws_client(
    stream: TcpStream,
    mut rx: broadcast::Receiver<Message>,
) -> Result<(), String> {
    let ws = accept_async(stream)
        .await
        .map_err(|e| format!("WebSocket 握手失败: {}", e))?;
    let (mut sink, mut incoming) = ws.split();

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(m) => {
                        if sink.send(m).await.is_err() {
                            break;
                        }
                    }
                    // 前端消费太慢导致丢帧：直播场景直接丢弃，等下一个 I 帧恢复
                    Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(_) => break,
                }
            }
            maybe = incoming.next() => {
                match maybe {
                    None | Some(Ok(Message::Close(_))) => break,
                    Some(Ok(_)) => {} // 忽略上行消息
                    Some(Err(_)) => break,
                }
            }
        }
    }
    log("WS", "前端已断开");
    Ok(())
}

// ============================================================================
// TCP 接收循环
// ============================================================================

async fn accept_loop(listener: TcpListener, app: AppHandle, generation: u64) {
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

        let conn_app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = handle_connection(stream, addr, conn_app, generation).await {
                log(&addr.to_string(), &format!("连接错误: {}", e));
            }
        });
    }

    log("服务", "监听循环已退出");
}

async fn handle_connection(
    mut stream: TcpStream,
    addr: SocketAddr,
    app: AppHandle,
    generation: u64,
) -> Result<(), String> {
    log(&addr.to_string(), "新连接");
    println!("[H264流] 新连接来自: {}", addr);

    let mut device_id = String::new();
    let mut width = 1280u32;
    let mut height = 720u32;
    let mut total_bytes = 0u64;
    let mut total_frames = 0u64;
    let mut connected_at = now_ms();

    // 拆分读写半：读循环之外再起一个心跳任务，每 10s 下发一条 control 帧。
    // 安卓端 socket 读超时是 30s，教师端若从不回写，手机会周期性断开重连
    // （表现为日志里每 30s 一次「新连接→握手成功→已断开」，画面随之卡顿）。
    let (mut stream, mut write_half) = stream.into_split();
    let heartbeat = tauri::async_runtime::spawn(heartbeat_loop(write_half));

    // 读取帧循环
    loop {
        if STOP.load(Ordering::SeqCst) {
            break;
        }

        // 读取魔数
        let mut magic_buf = [0u8; 2];
        if stream.read_exact(&mut magic_buf).await.is_err() {
            break;
        }

        let magic = u16::from_be_bytes(magic_buf);
        if magic != MAGIC {
            return Err(format!("魔数不匹配: 0x{:04X}", magic));
        }

        // 读取帧头
        let mut header_buf = [0u8; 6];  // type(1) + flags(1) + length(4)
        if stream.read_exact(&mut header_buf).await.is_err() {
            break;
        }

        let frame_type = header_buf[0];
        let flags = header_buf[1];
        let payload_len = u32::from_be_bytes([
            header_buf[2],
            header_buf[3],
            header_buf[4],
            header_buf[5],
        ]) as usize;

        if payload_len == 0 || payload_len > 10_000_000 {
            return Err(format!("无效负载长度: {}", payload_len));
        }

        // 读取负载
        let mut payload = vec![0u8; payload_len];
        if stream.read_exact(&mut payload).await.is_err() {
            break;
        }

        total_bytes += (payload_len + HEADER_SIZE) as u64;

        // 处理帧
        match frame_type {
            TYPE_VIDEO_NALU => {
                total_frames += 1;
                let is_key_frame = (flags & FLAG_KEY_FRAME) != 0;

                // 优先走 WebSocket 二进制通道：无 base64/JSON、不经 Tauri IPC。
                let ws_clients = broadcast_frame(FRAME_KIND_VIDEO_H264, flags, &payload);

                // 诊断日志：每 30 帧打印一次，确认 TCP 19282 是否收到帧
                if total_frames == 1 || total_frames % 30 == 0 {
                    println!("[H264流][诊断] 收到视频帧 #{}: key={}, size={}, ws_clients={}", total_frames, is_key_frame, payload.len(), ws_clients);
                }

                // 无 WS 消费者 → 回退旧 Tauri 事件（base64），兼容未升级的前端
                if ws_clients == 0 {
                    let frame_event = serde_json::json!({
                        "deviceId": device_id,
                        "kind": "video",
                        "data": BASE64_STANDARD.encode(&payload),
                        "isKeyFrame": is_key_frame,
                        "width": width,
                        "height": height,
                        "ts": now_ms(),
                    });
                    if total_frames % 150 == 1 {
                        println!("[H264流] 转发视频帧到前端 - deviceId: {}, isKeyFrame: {}, payload_len: {}", device_id, is_key_frame, payload.len());
                    }
                    let _ = app.emit("h264-stream://frame", frame_event);
                }

                // 更新设备状态
                if !device_id.is_empty() {
                    if let Ok(mut state) = STATE.lock() {
                        if let Some(device) = state.devices.get_mut(&device_id) {
                            device.total_bytes_received = total_bytes;
                            device.total_frames_received = total_frames;
                        }
                        state.total_bytes_received += (payload_len + HEADER_SIZE) as u64;
                        state.total_frames_received += 1;
                    }
                }
            }

            TYPE_AUDIO_AAC => {
                // 音频同样优先走 WS 二进制通道；AAC 目前前端暂不消费，
                // 旧 IPC 路径（约 48 条/秒 base64 事件）在无消费者时纯属浪费
                let ws_clients = broadcast_frame(FRAME_KIND_AUDIO_AAC, flags, &payload);

                if ws_clients == 0 {
                    let audio_event = serde_json::json!({
                        "deviceId": device_id,
                        "kind": "audio",
                        "data": BASE64_STANDARD.encode(&payload),
                        "ts": now_ms(),
                    });
                    let _ = app.emit("h264-stream://audio", audio_event);
                }
            }

            TYPE_CONTROL => {
                // 处理控制消息 (握手、统计等)
                if let Ok(text) = String::from_utf8(payload.clone()) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(msg_type) = json.get("type").and_then(|v| v.as_str()) {
                            match msg_type {
                                "handshake" => {
                                    device_id = json.get("deviceId")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("unknown")
                                        .to_string();
                                    connected_at = now_ms();

                                    if let Ok(mut state) = STATE.lock() {
                                        state.devices.insert(
                                            device_id.clone(),
                                            StreamDevice {
                                                device_id: device_id.clone(),
                                                stream_type: "camera".to_string(),
                                                connected_at,
                                                width,
                                                height,
                                                fps: 30,
                                                bitrate: 2_000_000,
                                                total_bytes_received: 0,
                                                total_frames_received: 0,
                                            },
                                        );
                                    }

                                    log(&device_id, "握手成功");
                                }
                                "stats" => {
                                    // 更新设备统计
                                    if let Ok(mut state) = STATE.lock() {
                                        if let Some(device) = state.devices.get_mut(&device_id) {
                                            device.fps = json.get("fps").and_then(|v| v.as_u64()).unwrap_or(30) as u32;
                                            device.bitrate = json.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(2_000_000) as u32;
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }

            TYPE_IFRAME_REQUEST => {
                log("服务", "收到 I 帧请求 (安卓端 → 教师端，反向通道)");
            }

            TYPE_STATS => {
                // 统计上报
                if let Ok(text) = String::from_utf8(payload) {
                    log("统计", &text);
                }
            }

            _ => {
                log("服务", &format!("未知帧类型: 0x{:02X}", frame_type));
            }
        }
    }

    // 连接断开
    heartbeat.abort();
    if !device_id.is_empty() {
        if let Ok(mut state) = STATE.lock() {
            state.devices.remove(&device_id);
        }
        log(&device_id, "已断开");
    }

    Ok(())
}
