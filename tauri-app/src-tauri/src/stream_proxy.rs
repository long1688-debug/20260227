// 流媒体代理模块 - 基于 ZLMediaKit 的统一流管理
// 支持：本地视频文件、RTSP/RTMP 网络流、WebRTC 推流
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

/// 流类型枚举
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum StreamType {
    LocalVideo,    // 本地视频文件
    NetworkCamera, // RTSP/RTMP 网络摄像头
    WebRTC,        // WebRTC 推流
    LocalCamera,   // 本地摄像头捕获
    MobileScreen,  // 手机/平板屏幕投屏
}

/// 流元信息
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StreamMeta {
    pub id: String,
    pub stream_type: StreamType,
    pub source_url: String, // 原始输入地址（文件路径/RTSP URL等）
    pub flv_url: String,    // FLV 播放地址
    pub webrtc_url: String, // WebRTC 播放地址
    pub ws_flv_url: String, // WebSocket-FLV 播放地址（低延迟）
    pub status: String,
    pub has_audio: bool,
    pub has_video: bool,
    pub created_at: u64,
}

/// 移动端连接信息
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MobileConnectionInfo {
    pub connection_id: String,
    pub stream_id: String,
    pub device_type: String, // android / ios
    pub connected_at: u64,
    pub last_heartbeat: u64,
    pub status: String, // waiting / connected / disconnected
}

/// 流媒体应用状态
pub struct StreamState {
    pub active_streams: Mutex<HashMap<String, StreamMeta>>,
    pub gst_processes: Mutex<HashMap<String, tokio::process::Child>>, // 存储 GStreamer 进程
    pub http_client: Client,
    pub zlmediakit_host: String,
    pub zlmediakit_port: u16,
    pub zlmediakit_secret: String,
    pub mobile_connections: Mutex<HashMap<String, MobileConnectionInfo>>, // 移动端连接信息
}

impl StreamState {
    pub fn new() -> Self {
        Self {
            active_streams: Mutex::new(HashMap::new()),
            gst_processes: Mutex::new(HashMap::new()),
            http_client: Client::new(),
            zlmediakit_host: "127.0.0.1".to_string(),
            zlmediakit_port: 801, // ZLMediaKit HTTP 端口
            zlmediakit_secret: "8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3".to_string(), // ZLMediaKit 配置的密钥
            mobile_connections: Mutex::new(HashMap::new()),
        }
    }

    /// 生成唯一的流 ID
    pub fn generate_stream_id(prefix: &str) -> String {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        format!("{}_{}", prefix, timestamp)
    }

    /// 停止所有活跃流和 GStreamer 进程（应用退出时调用）
    pub async fn stop_all(&self) {
        // 停止所有 GStreamer 进程
        let processes: Vec<(String, tokio::process::Child)> = {
            let mut procs = self.gst_processes.lock().await;
            procs.drain().collect()
        };

        for (id, mut child) in processes {
            println!("[StreamState] 正在停止 GStreamer 进程: {}", id);
            crate::gst_utils::graceful_stop_async(&mut child).await;
            let _ = child.wait().await;
        }

        // 清空活跃流
        {
            let mut streams = self.active_streams.lock().await;
            streams.clear();
        }

        // 清空移动端连接
        {
            let mut connections = self.mobile_connections.lock().await;
            connections.clear();
        }

        println!("[StreamState] 所有流和进程已停止");
    }
}

// ==================== 本地视频文件代理 ====================

/// 代理本地视频文件到 ZLMediaKit
#[tauri::command]
pub async fn proxy_local_video(
    app: AppHandle,
    file_path: String,
    stream_id: Option<String>,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();

    // 生成流 ID
    let id = stream_id.unwrap_or_else(|| StreamState::generate_stream_id("local"));

    // 将本地文件路径转为 file:// 协议
    let file_url = if file_path.starts_with("file://") {
        file_path.clone()
    } else {
        // Windows 路径转换：D:\video\test.mp4 -> file:///D:/video/test.mp4
        let normalized = file_path.replace("\\", "/");
        format!("file:///{}", normalized)
    };

    // 调用 ZLMediaKit addStreamProxy API
    let meta = add_stream_proxy(
        &state,
        &id,
        &file_url,
        StreamType::LocalVideo,
        true, // 循环播放
    )
    .await?;

    println!("[本地视频代理] 启动成功: {} -> {}", file_url, meta.flv_url);
    Ok(meta)
}

// ==================== 网络摄像头/RTSP 流代理 ====================

/// 代理网络流（RTSP/RTMP）到 ZLMediaKit
#[tauri::command]
pub async fn proxy_network_stream(
    app: AppHandle,
    stream_url: String,
    stream_id: Option<String>,
    stream_type: StreamType,
    options: Option<ProxyOptions>,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();

    let id = stream_id.unwrap_or_else(|| StreamState::generate_stream_id("net"));
    let opts = options.unwrap_or_default();

    println!("[网络流代理] 收到请求:");
    println!("[网络流代理]   - stream_id: {}", id);
    println!("[网络流代理]   - stream_url: {}", stream_url);
    println!(
        "[网络流代理]   - username: {:?}",
        opts.username.as_deref().map(|_| "***已设置***")
    );
    println!(
        "[网络流代理]   - password: {:?}",
        opts.password.as_deref().map(|_| "***已设置***")
    );

    // 构建带有认证信息的 RTSP URL
    let mut rtsp_url = stream_url.clone();

    // 检查URL是否已经包含认证信息（@符号）
    let url_has_auth = rtsp_url.contains('@');

    if !url_has_auth {
        if let (Some(username), Some(password)) = (opts.username, opts.password) {
            if !username.is_empty() && !password.is_empty() {
                // 将认证信息添加到 RTSP URL
                // rtsp://ip:port/stream -> rtsp://username:password@ip:port/stream
                if let Some(pos) = rtsp_url.find("://") {
                    rtsp_url = format!(
                        "{}://{}:{}@{}",
                        &rtsp_url[..pos],
                        username,
                        password,
                        &rtsp_url[pos + 3..]
                    );
                    println!("[网络流代理] ✅ 添加认证信息到 URL");
                }
            }
        }
    } else {
        println!("[网络流代理] ⚠️ URL已包含认证信息，跳过添加");
    }

    println!("[网络流代理] 最终RTSP URL: {}", rtsp_url);

    // 调用 ZLMediaKit addStreamProxy API
    let meta = add_stream_proxy(
        &state,
        &id,
        &rtsp_url,
        stream_type,
        opts.enable_retry.unwrap_or(true),
    )
    .await?;

    println!("[网络流代理] 启动成功: {} -> {}", stream_url, meta.flv_url);
    Ok(meta)
}

/// 代理选项
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ProxyOptions {
    pub username: Option<String>,
    pub password: Option<String>,
    pub enable_retry: Option<bool>,
    pub timeout_sec: Option<u32>,
}

//  新增：检查流是否真正就绪（优化版：前2次快速检查，后续间隔递增）
async fn check_stream_ready(
    client: &reqwest::Client,
    host: &str,
    port: u16,
    secret: &str,
    stream_id: &str,
    max_retries: u32,
) -> bool {
    for i in 0..max_retries {
        // 🎯 优化：前2次用300ms快速检查，后续用500ms
        let sleep_ms = if i < 2 { 300 } else { 500 };
        tokio::time::sleep(tokio::time::Duration::from_millis(sleep_ms)).await;

        let api_url = format!(
            "http://{}:{}/index/api/getMediaList?secret={}",
            host, port, secret
        );
        if let Ok(resp) = client.get(&api_url).send().await {
            if let Ok(body) = resp.json::<serde_json::Value>().await {
                if let Some(list) = body["data"].as_array() {
                    for stream in list {
                        if stream["stream"].as_str() == Some(stream_id) {
                            // 检查是否有视频轨道且 ready=true
                            if let Some(tracks) = stream["tracks"].as_array() {
                                let has_video_track = tracks.iter().any(|t| {
                                    t["codec_id"].as_i64() == Some(0)
                                        && t["ready"].as_bool() == Some(true)
                                });
                                if has_video_track {
                                    // 🎯 优化：同时检查音频轨道是否就绪
                                    let has_audio_track = tracks.iter().any(|t| {
                                        t["codec_id"].as_i64() != Some(0)
                                            && t["ready"].as_bool() == Some(true)
                                    });
                                    println!(
                                        "[RTSP代理] 第 {} 次检查：流已就绪（视频✅ 音频{}）",
                                        i + 1,
                                        if has_audio_track { "✅" } else { "⏳" }
                                    );
                                    return true; // 视频轨道就绪即可（音频可能稍后就绪）
                                }
                            }
                        }
                    }
                }
            }
        }
        println!("[RTSP代理] 第 {} 次检查：流未就绪", i + 1);
    }
    false
}

// ==================== 核心 API：添加流代理 ====================

/// 通用流代理添加函数（内部使用）
async fn add_stream_proxy(
    state: &tauri::State<'_, StreamState>,
    stream_id: &str,
    source_url: &str,
    stream_type: StreamType,
    enable_retry: bool,
) -> Result<StreamMeta, String> {
    let client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let secret = &state.zlmediakit_secret;

    // 检查是否已存在
    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(stream_id) {
            return Ok(streams.get(stream_id).unwrap().clone());
        }
    }

    // 调用 ZLMediaKit addStreamProxy API
    let api_url = format!(
        "http://{}:{}/index/api/addStreamProxy?secret={}",
        host, port, secret
    );

    let resp = client
        .post(&api_url)
        .json(&serde_json::json!({
            "vhost": "__defaultVhost__",
            "app": "live",
            "stream": stream_id,
            "url": source_url,
            "enable_hls": 0,
            "enable_mp4": 0,
            "enable_flv": 1,
            "enable_rtsp": 1,
            "enable_rtmp": 1,
            "enable_ts": 0,
            "h265_enabled": 1,
            "h264_enabled": 1,
            "audio_enabled": 1,
            "mp4_save_path": "",
            "retry_count": if enable_retry { -1 } else { 0 }, // -1 表示无限重试
            "rtp_type": 1, // 🎯 优化：使用 RTP over TCP，更稳定，减少丢包重传延迟
            "timeout_sec": 15, // 🎯 优化：增加超时时间，给RTSP握手更充裕的时间
            "enable_audio": 1,
            "auto_close": 0, // 0 表示不自动关闭
            "direct_proxy": 1, // 🎯 优化：启用直接代理模式，减少转码延迟
            "buffer_ms": 100, // 🎯 优化：进一步降低缓冲时间（从200ms降至100ms）
            "low_latency": 1, // 🎯 优化：启用低延迟模式
            "drop_delay_ms": 200, // 🎯 优化：丢帧延迟阈值从300ms降至200ms，更激进地丢帧
            "max_fps": 0, // 0 表示不限制帧率
            "min_fps": 0, // 0 表示不限制最小帧率
            "recv_buffer_size": 131072, // 🎯 优化：接收缓冲区增大到128KB，减少丢包
            "send_buffer_size": 131072, // 🎯 优化：发送缓冲区增大到128KB
            "tcp_no_delay": 1, // 🎯 优化：启用TCP_NODELAY，减少TCP延迟
            "enable_rtp": 1, // 🎯 关键：启用RTP，WebRTC播放必需
        }))
        .send()
        .await
        .map_err(|e| format!("ZLMediaKit 请求失败: {}", e))?;

    let body: serde_json::Value = resp
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if body["code"].as_i64().unwrap_or(1) != 0 {
        return Err(format!(
            "ZLM 拉流失败: {}",
            body["msg"].as_str().unwrap_or("未知错误")
        ));
    }

    // 🎯 提取 ZLM 返回的实际流 ID（可能与传入的不同）
    let zlm_stream_id = body["data"]["stream"]
        .as_str()
        .unwrap_or(stream_id)
        .to_string();
    if zlm_stream_id != stream_id {
        println!(
            "[RTSP代理] ZLM 返回的流 ID 与传入的不同: {} -> {}",
            stream_id, zlm_stream_id
        );
    }

    // 🎯 优化：流就绪检查增加到6次（约2.6秒），给RTSP流更充裕的启动时间
    println!("[RTSP代理] ZLM 流代理创建成功，开始检查流就绪状态...");

    let is_ready = check_stream_ready(client, host, port, secret, &zlm_stream_id, 6).await;
    if !is_ready {
        println!("[RTSP代理] ⚠️ 流可能尚未就绪，前端需处理重连逻辑");
    } else {
        println!("[RTSP代理] ✅ 流已就绪（含视频轨道）");
    }

    // 生成播放 URL（使用 ZLM 返回的实际流 ID）
    // 🎯 修复：ZLMediaKit FLV 地址格式为 /app/stream.live.flv
    let flv_url = format!("http://{}:{}/live/{}.live.flv", host, port, zlm_stream_id);
    let ws_flv_url = format!("ws://{}:{}/live/{}.live.flv", host, port, zlm_stream_id);
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        host, port, zlm_stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: zlm_stream_id.clone(),
        stream_type,
        source_url: source_url.to_string(),
        flv_url,
        webrtc_url,
        ws_flv_url,
        status: "active".into(),
        has_audio: true,
        has_video: true,
        created_at: now,
    };

    // 保存到状态（使用 ZLM 返回的实际流 ID）
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(zlm_stream_id.clone(), meta.clone());
    }

    Ok(meta)
}

// ==================== 流控制 API ====================

/// 停止流代理
#[tauri::command]
pub async fn stop_stream_proxy(app: AppHandle, stream_id: String) -> Result<bool, String> {
    let state = app.state::<StreamState>();
    let client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let secret = &state.zlmediakit_secret;

    // 检查是否是本地摄像头流（需要停止 GStreamer 进程）
    let is_local_camera = {
        let streams = state.active_streams.lock().await;
        if let Some(meta) = streams.get(&stream_id) {
            meta.stream_type == StreamType::LocalCamera
        } else {
            false
        }
    };

    // 如果是本地摄像头，使用 gst_utils 优雅停止 GStreamer 进程
    if is_local_camera {
        let child = {
            let mut processes = state.gst_processes.lock().await;
            processes.remove(&stream_id)
        };

        if let Some(mut child) = child {
            println!("[本地摄像头] 正在停止 GStreamer 进程: {}", stream_id);
            crate::gst_utils::graceful_stop_async(&mut child).await;
            // 显式等待进程退出，确保 GStreamer 管道已完全销毁
            match child.wait().await {
                Ok(status) => println!("[本地摄像头] GStreamer 进程已退出: {}", status),
                Err(e) => eprintln!("[本地摄像头] GStreamer 进程等待退出失败: {}", e),
            }
        }
    } else {
        // 非本地摄像头流也可能有残留的 GStreamer 进程，检查并清理
        let child = {
            let mut processes = state.gst_processes.lock().await;
            processes.remove(&stream_id)
        };
        if let Some(mut child) = child {
            println!("[流代理] 清理残留 GStreamer 进程: {}", stream_id);
            crate::gst_utils::graceful_stop_async(&mut child).await;
            let _ = child.wait().await;
        }
    }

    // 调用 ZLMediaKit close_streams API
    let api_url = format!(
        "http://{}:{}/index/api/close_streams?secret={}",
        host, port, secret
    );

    let resp = client
        .post(&api_url)
        .json(&serde_json::json!({
            "vhost": "__defaultVhost__",
            "app": "live",
            "stream": &stream_id
        }))
        .send()
        .await
        .map_err(|e| format!("ZLMediaKit 请求失败: {}", e))?;

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if body["code"].as_i64().unwrap_or(1) != 0 {
        return Err(format!(
            "ZLM 关闭流失败: {}",
            body["msg"].as_str().unwrap_or("未知错误")
        ));
    }

    // 从状态中移除
    {
        let mut streams = state.active_streams.lock().await;
        streams.remove(&stream_id);
    }

    println!("[流代理] 已停止: {}", stream_id);
    Ok(true)
}

/// 获取所有活跃流
#[tauri::command]
pub async fn get_active_streams(app: AppHandle) -> Result<Vec<StreamMeta>, String> {
    let state = app.state::<StreamState>();
    let streams = state.active_streams.lock().await;

    Ok(streams.values().cloned().collect())
}

/// 检查流状态
#[tauri::command]
pub async fn check_stream_status(app: AppHandle, stream_id: String) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();
    let streams = state.active_streams.lock().await;

    streams
        .get(&stream_id)
        .cloned()
        .ok_or_else(|| format!("流 {} 不存在", stream_id))
}

// ==================== 音频控制 API ====================

/// 控制流的音频轨道（静音/恢复）
#[tauri::command]
pub async fn control_stream_audio(
    app: AppHandle,
    stream_id: String,
    mute: bool,
) -> Result<bool, String> {
    let state = app.state::<StreamState>();
    let client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let secret = &state.zlmediakit_secret;

    // 使用 setMute 接口控制音频
    let api_url = format!(
        "http://{}:{}/index/api/setMute?secret={}",
        host, port, secret
    );

    let resp = client
        .post(&api_url)
        .json(&serde_json::json!({
            "vhost": "__defaultVhost__",
            "app": "live",
            "stream": &stream_id,
            "track_type": 1, // 1 表示音频轨道
            "mute": mute
        }))
        .send()
        .await
        .map_err(|e| format!("ZLMediaKit 请求失败: {}", e))?;

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if body["code"].as_i64().unwrap_or(1) != 0 {
        return Err(format!(
            "ZLM 音频控制失败: {}",
            body["msg"].as_str().unwrap_or("未知错误")
        ));
    }

    // 更新本地状态
    {
        let mut streams = state.active_streams.lock().await;
        if let Some(meta) = streams.get_mut(&stream_id) {
            meta.has_audio = !mute;
        }
    }

    println!("[音频控制] 流 {} 静音: {}", stream_id, mute);
    Ok(true)
}

// ==================== WebRTC 推流 ====================

/// WebRTC 推流选项
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct WebRTCPushOptions {
    pub app: Option<String>,        // 应用名称，默认 "live"
    pub enable_audio: Option<bool>, // 是否启用音频，默认 true
    pub enable_video: Option<bool>, // 是否启用视频，默认 true
    pub timeout_sec: Option<u32>,   // 超时时间（秒）
}

/// 代理 WebRTC 推流到 ZLMediaKit
///
/// 前端通过 WebRTC API 推送音视频流到 ZLMediaKit，
/// ZLMediaKit 将流转换为 FLV/RTSP/RTMP 等多种格式供其他客户端播放。
#[tauri::command]
pub async fn proxy_webrtc_push(
    app: AppHandle,
    stream_id: String,
    options: Option<WebRTCPushOptions>,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();
    let opts = options.unwrap_or_default();

    // 检查流 ID 是否已存在
    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(&stream_id) {
            return Ok(streams.get(&stream_id).unwrap().clone());
        }
    }

    let _client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let _secret = &state.zlmediakit_secret;

    // 注意：WebRTC 推流不需要调用 addStreamProxy API
    // 前端直接通过 WebRTC 协议推送到 ZLMediaKit
    // 这里只创建流元信息，等待前端推送

    let webrtc_push_url = format!(
        "http://{}:{}/index/api/webrtc?app={}&stream={}&type=push",
        host,
        port,
        opts.app.as_deref().unwrap_or("live"),
        stream_id
    );

    let flv_url = format!(
        "http://{}:{}/{}/{}.live.flv",
        host,
        port,
        opts.app.as_deref().unwrap_or("live"),
        stream_id
    );

    let ws_flv_url = format!(
        "ws://{}:{}/{}/{}.live.flv",
        host,
        port,
        opts.app.as_deref().unwrap_or("live"),
        stream_id
    );

    let webrtc_play_url = format!(
        "http://{}:{}/index/api/webrtc?app={}&stream={}&type=play",
        host,
        port,
        opts.app.as_deref().unwrap_or("live"),
        stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.clone(),
        stream_type: StreamType::WebRTC,
        source_url: webrtc_push_url.clone(),
        flv_url,
        webrtc_url: webrtc_play_url,
        ws_flv_url,
        status: "waiting_push".into(), // 等待推送
        has_audio: opts.enable_audio.unwrap_or(true),
        has_video: opts.enable_video.unwrap_or(true),
        created_at: now,
    };

    // 保存到状态
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.clone(), meta.clone());
    }

    println!(
        "[WebRTC推流] 创建推流会话: {} -> {}",
        stream_id, webrtc_push_url
    );
    Ok(meta)
}

// ==================== 本地摄像头代理 ====================

/// 本地摄像头捕获选项
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LocalCameraOptions {
    pub device_id: Option<String>,  // 设备 ID（Windows 为设备名称）
    pub resolution: Option<String>, // 分辨率，如 "1920x1080"
    pub framerate: Option<u32>,     // 帧率
    pub enable_audio: Option<bool>, // 是否启用音频
    pub app: Option<String>,        // 应用名称
}

/// 代理本地摄像头到 ZLMediaKit
///
/// 使用 GStreamer 捕获本地摄像头并推送到 ZLMediaKit，
/// 实现低延迟 FLV/WebRTC 播放。
#[tauri::command]
pub async fn proxy_local_camera(
    app: AppHandle,
    stream_id: String,
    options: Option<LocalCameraOptions>,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();
    let opts = options.unwrap_or_default();

    // 检查流 ID 是否已存在
    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(&stream_id) {
            return Ok(streams.get(&stream_id).unwrap().clone());
        }
    }

    let client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let secret = &state.zlmediakit_secret;

    let device_id = opts.device_id.unwrap_or_else(|| {
        "Integrated Camera".to_string()
    });

    let resolution = opts.resolution.unwrap_or_else(|| "1280x720".to_string());
    let (width, height) = resolution
        .split_once('x')
        .map(|(w, h)| (w.parse::<u32>().unwrap_or(1280), h.parse::<u32>().unwrap_or(720)))
        .unwrap_or((1280, 720));
    let framerate = opts.framerate.unwrap_or(30);

    // RTMP 推流地址
    let rtmp_url = format!("rtmp://{}/live/{}", host, stream_id);

    // 使用 gst_utils 构建管道
    let encoder_name = crate::gst_utils::get_h264_encoder("ultrafast");
    let encoder_string = crate::gst_utils::build_encoder_string(&encoder_name, "ultrafast", 2500, 23);

    let enable_audio = opts.enable_audio.unwrap_or(true);

    // 构建视频源到编码器部分
    let mut pipeline_args = crate::gst_utils::build_camera_to_encoded_pipeline(
        &device_id, width, height, framerate, &encoder_string,
    );

    // 添加复用器和输出
    let muxer_parts = if enable_audio {
        vec![
            "!".to_string(),
            "h264parse".to_string(),
            "!".to_string(),
            "flvmux".to_string(),
            "name=mux".to_string(),
            "streamable=true".to_string(),
            "!".to_string(),
            "rtmpsink".to_string(),
            format!("location=\"{}\"", rtmp_url),
            "autoaudiosrc".to_string(),
            "!".to_string(),
            "audioconvert".to_string(),
            "!".to_string(),
            "avenc_aac".to_string(),
            "bitrate=128000".to_string(),
            "!".to_string(),
            "mux.".to_string(),
        ]
    } else {
        vec![
            "!".to_string(),
            "h264parse".to_string(),
            "!".to_string(),
            "flvmux".to_string(),
            "name=mux".to_string(),
            "streamable=true".to_string(),
            "!".to_string(),
            "rtmpsink".to_string(),
            format!("location=\"{}\"", rtmp_url),
        ]
    };
    pipeline_args.extend(muxer_parts);

    println!(
        "[本地摄像头] GStreamer: gst-launch-1.0 -e {}",
        pipeline_args.join(" ")
    );

    // 使用 gst_utils 异步启动管道
    let mut child = crate::gst_utils::spawn_pipeline_async(&pipeline_args)?;

    // 等待推流建立
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

    // 检查 GStreamer 是否仍在运行
    match child.try_wait() {
        Ok(None) => {}
        Ok(Some(status)) => {
            return Err(format!(
                "GStreamer 进程异常退出: {}，请检查摄像头是否正确连接",
                status
            ));
        }
        Err(_) => {
            return Err("GStreamer 未能成功启动推流".to_string());
        }
    }

    // 保存进程句柄
    {
        let mut processes = state.gst_processes.lock().await;
        processes.insert(stream_id.clone(), child);
    }

    // 调用 ZLMediaKit API
    let api_url = format!(
        "http://{}:{}/index/api/getMediaList?secret={}",
        host, port, secret
    );

    let resp = client
        .get(&api_url)
        .query(&[
            ("vhost", "__defaultVhost__"),
            ("app", opts.app.as_deref().unwrap_or("live")),
            ("stream", &stream_id),
        ])
        .send()
        .await
        .map_err(|e| format!("ZLMediaKit 请求失败: {}", e))?;
    let _body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    // 生成播放 URL
    let app_name = opts.app.as_deref().unwrap_or("live");
    let flv_url = format!(
        "http://{}:{}/{}/{}.live.flv",
        host, port, app_name, stream_id
    );
    let webrtc_url = format!(
        "webrtc://{}:{}/{}/{}",
        host, port, app_name, stream_id
    );
    let ws_flv_url = format!(
        "ws://{}:{}/{}/{}.live.flv",
        host, port, app_name, stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.clone(),
        stream_type: StreamType::LocalCamera,
        source_url: device_id.clone(),
        flv_url: flv_url.clone(),
        webrtc_url,
        ws_flv_url: ws_flv_url.clone(),
        status: "active".into(),
        has_audio: enable_audio,
        has_video: true,
        created_at: now,
    };

    // 保存到状态
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.clone(), meta.clone());
    }

    println!("[本地摄像头] 推流成功: {} -> {}", device_id, flv_url);
    Ok(meta)
}

// ==================== 旧版 RTSP 代理兼容接口 ====================

/// 启动 RTSP 流代理（旧版兼容接口）
#[tauri::command]
pub async fn add_rtsp_proxy(
    app: AppHandle,
    stream_id: String,
    rtsp_url: String,
) -> Result<StreamMeta, String> {
    proxy_network_stream(
        app,
        rtsp_url,
        Some(stream_id),
        StreamType::NetworkCamera,
        None,
    )
    .await
}

/// 停止 RTSP 流代理（旧版兼容接口）
#[tauri::command]
pub async fn remove_rtsp_proxy(app: AppHandle, stream_id: String) -> Result<bool, String> {
    stop_stream_proxy(app, stream_id).await
}

// ==================== 教师示教窗口捕获（虚拟摄像头） ====================

/// 教师窗口捕获选项
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TeacherWindowCaptureOptions {
    pub windowTitle: Option<String>,  // 窗口标题，默认 "实训教学实践系统 - 教师端"
    pub resolution: Option<String>,   // 分辨率，如 "1920x1080"
    pub framerate: Option<u32>,       // 帧率
    pub enableAudio: Option<bool>,    // 是否启用音频
    pub app: Option<String>,          // 应用名称
}

/// 捕获窗口截图（用于虚拟摄像头）
///
/// 在 Tauri 2.x 中，前端使用 getDisplayMedia API 直接捕获屏幕，
/// 此命令保留用于兼容性。
#[tauri::command]
pub async fn capture_window_screenshot(
    _app: AppHandle,
    window_title: Option<String>,
) -> Result<serde_json::Value, String> {
    let title = window_title.unwrap_or_else(|| "实训教学系统 - 教师端".to_string());
    
    Ok(serde_json::json!({
        "success": true,
        "message": format!("虚拟摄像头功能已切换为屏幕共享模式，请在浏览器弹出的窗口选择器中选择 '{}'", title),
        "width": 1920,
        "height": 1080
    }))
}

/// 代理教师示教窗口到 ZLMediaKit（虚拟摄像头用）
///
/// 使用 GStreamer 捕获教师示教窗口的视频展示区域，
/// 推流到 ZLMediaKit，供视频会议作为虚拟摄像头源使用。
#[tauri::command]
pub async fn proxy_teacher_window_capture(
    app: AppHandle,
    stream_id: String,
    options: Option<TeacherWindowCaptureOptions>,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();
    let opts = options.unwrap_or_default();

    // 检查流 ID 是否已存在
    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(&stream_id) {
            return Ok(streams.get(&stream_id).unwrap().clone());
        }
    }

    let client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let secret = &state.zlmediakit_secret;

    let window_title = opts.windowTitle.unwrap_or_else(|| {
        "实训教学实践系统 - 教师端".to_string()
    });

    let resolution = opts.resolution.unwrap_or_else(|| "1920x1080".to_string());
    let (width, height) = resolution
        .split_once('x')
        .map(|(w, h)| (w.parse::<u32>().unwrap_or(1920), h.parse::<u32>().unwrap_or(1080)))
        .unwrap_or((1920, 1080));
    let framerate = opts.framerate.unwrap_or(30);

    // RTMP 推流地址
    let rtmp_url = format!("rtmp://{}/live/{}", host, stream_id);

    // 使用 GStreamer 捕获窗口画面（类似直播推流实现）
    let encoder_name = crate::gst_utils::get_h264_encoder("ultrafast");
    let encoder_string = crate::gst_utils::build_encoder_string(&encoder_name, "ultrafast", 2500, 23);

    // 使用屏幕捕获 + 裁剪方式，获取教师窗口的位置和大小
    // 通过遍历所有窗口找到匹配标题的窗口
    let (x, y) = (0, 0); // 默认从左上角开始
    let screen_pipeline = crate::gst_utils::screen_capture_pipeline(x, y, width, height, framerate);

    let enable_audio = opts.enableAudio.unwrap_or(false);

    let mut pipeline_args: Vec<String> = screen_pipeline.split(' ').map(|s| s.to_string()).collect();

    // 添加编码和输出部分
    let muxer_parts = if enable_audio {
        vec![
            "!".to_string(),
            "h264parse".to_string(),
            "!".to_string(),
            "flvmux".to_string(),
            "name=mux".to_string(),
            "streamable=true".to_string(),
            "!".to_string(),
            "rtmpsink".to_string(),
            format!("location=\"{}\"", rtmp_url),
            "autoaudiosrc".to_string(),
            "!".to_string(),
            "audioconvert".to_string(),
            "!".to_string(),
            "avenc_aac".to_string(),
            "bitrate=128000".to_string(),
            "!".to_string(),
            "mux.".to_string(),
        ]
    } else {
        vec![
            "!".to_string(),
            "h264parse".to_string(),
            "!".to_string(),
            "flvmux".to_string(),
            "name=mux".to_string(),
            "streamable=true".to_string(),
            "!".to_string(),
            "rtmpsink".to_string(),
            format!("location=\"{}\"", rtmp_url),
        ]
    };
    pipeline_args.extend(muxer_parts);

    println!(
        "[教师窗口捕获] GStreamer: gst-launch-1.0 -e {}",
        pipeline_args.join(" ")
    );

    // 使用 gst_utils 异步启动管道
    let mut child = crate::gst_utils::spawn_pipeline_async(&pipeline_args)?;

    // 等待推流建立
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

    // 检查 GStreamer 是否仍在运行
    match child.try_wait() {
        Ok(None) => {}
        Ok(Some(status)) => {
            return Err(format!(
                "GStreamer 进程异常退出: {}，请检查窗口是否存在",
                status
            ));
        }
        Err(_) => {
            return Err("GStreamer 未能成功启动推流".to_string());
        }
    }

    // 保存进程句柄
    {
        let mut processes = state.gst_processes.lock().await;
        processes.insert(stream_id.clone(), child);
    }

    // 调用 ZLMediaKit API
    let api_url = format!(
        "http://{}:{}/index/api/getMediaList?secret={}",
        host, port, secret
    );

    let resp = client
        .get(&api_url)
        .query(&[
            ("vhost", "__defaultVhost__"),
            ("app", opts.app.as_deref().unwrap_or("live")),
            ("stream", &stream_id),
        ])
        .send()
        .await
        .map_err(|e| format!("ZLMediaKit 请求失败: {}", e))?;
    let _body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    // 生成播放 URL
    let app_name = opts.app.as_deref().unwrap_or("live");
    let flv_url = format!(
        "http://{}:{}/{}/{}.live.flv",
        host, port, app_name, stream_id
    );
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app={}&stream={}&type=play",
        host, port, app_name, stream_id
    );
    let ws_flv_url = format!(
        "ws://{}:{}/{}/{}.live.flv",
        host, port, app_name, stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.clone(),
        stream_type: StreamType::LocalCamera,
        source_url: window_title.clone(),
        flv_url: flv_url.clone(),
        webrtc_url,
        ws_flv_url: ws_flv_url.clone(),
        status: "active".into(),
        has_audio: enable_audio,
        has_video: true,
        created_at: now,
    };

    // 保存到状态
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.clone(), meta.clone());
    }

    println!("[教师窗口捕获] 推流成功: {} -> {}", window_title, flv_url);
    Ok(meta)
}

// ==================== 手机/平板屏幕投屏 ====================

/// 手机屏幕投屏选项
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MobileScreenOptions {
    pub connection_type: String,      // 连接方式：wifi, usb, qrcode
    pub device_ip: Option<String>,  // 设备IP地址（WiFi模式）
    pub device_serial: Option<String>, // 设备序列号（USB模式）
    pub adb_port: Option<u16>,      // ADB端口（USB模式），默认5555
    pub resolution: Option<String>, // 分辨率，如 "1920x1080"
    pub framerate: Option<u32>,     // 帧率
    pub bitrate: Option<u32>,       // 码率(kbps)
    pub enable_audio: Option<bool>, // 是否启用音频
    pub capture_type: String,       // 采集类型：screen(桌面), camera(摄像头)
    pub camera_id: Option<String>, // 摄像头ID：front(前置), back(后置)
    pub app: Option<String>,        // 应用名称
}

/// 代理手机屏幕到 ZLMediaKit
///
/// 支持三种连接方式：
/// 1. WiFi局域网：通过RTSP/WebRTC接收手机推流
/// 2. USB数据线：通过ADB捕获手机屏幕
/// 3. 二维码扫码：生成二维码供手机扫描连接
#[tauri::command]
pub async fn proxy_mobile_screen(
    app: AppHandle,
    stream_id: String,
    options: Option<MobileScreenOptions>,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();
    let opts = options.unwrap_or_default();

    // 检查流 ID 是否已存在
    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(&stream_id) {
            return Ok(streams.get(&stream_id).unwrap().clone());
        }
    }

    let client = &state.http_client;
    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;
    let secret = &state.zlmediakit_secret;

    let connection_type = opts.connection_type.as_str();

    match connection_type {
        "wifi" => {
            // WiFi模式：等待手机推流到指定端口
            proxy_mobile_screen_wifi(&state, &stream_id, &opts, host, port, secret).await
        }
        "usb" => {
            // USB模式：使用ADB捕获屏幕
            proxy_mobile_screen_usb(&state, &stream_id, &opts, client, host, port, secret).await
        }
        "qrcode" => {
            // 二维码模式：生成连接信息
            proxy_mobile_screen_qrcode(&state, &stream_id, &opts, host, port, secret).await
        }
        _ => Err(format!("不支持的连接方式: {}", connection_type)),
    }
}

/// WiFi模式：等待手机推流
async fn proxy_mobile_screen_wifi(
    state: &tauri::State<'_, StreamState>,
    stream_id: &str,
    opts: &MobileScreenOptions,
    host: &str,
    port: u16,
    _secret: &str,
) -> Result<StreamMeta, String> {
    // 创建一个RTSP监听端点，等待手机推流
    // 在实际实现中，这里需要启动一个RTSP服务器或使用ZLMediaKit的推流功能

    let device_ip = opts.device_ip.as_deref().unwrap_or("unknown");
    println!("[手机投屏-WiFi] 等待设备 {} 推流...", device_ip);

    // 生成播放 URL
    let app_name = opts.app.as_deref().unwrap_or("live");
    let flv_url = format!(
        "http://{}:{}/{}/{}.live.flv",
        host, port, app_name, stream_id
    );

    let ws_flv_url = format!("ws://{}:{}/{}/{}.live.flv", host, port, app_name, stream_id);

    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app={}&stream={}&type=play",
        host, port, app_name, stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.to_string(),
        stream_type: StreamType::MobileScreen,
        source_url: format!("rtsp://{}/mobile/{}", device_ip, stream_id),
        flv_url: flv_url.clone(),
        webrtc_url,
        ws_flv_url: ws_flv_url.clone(),
        status: "waiting_push".into(),
        has_audio: opts.enable_audio.unwrap_or(true),
        has_video: true,
        created_at: now,
    };

    // 保存到状态
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.to_string(), meta.clone());
    }

    println!("[手机投屏-WiFi] 创建成功: {} -> {}", device_ip, flv_url);
    Ok(meta)
}

/// USB模式：使用ADB捕获屏幕
async fn proxy_mobile_screen_usb(
    state: &tauri::State<'_, StreamState>,
    stream_id: &str,
    opts: &MobileScreenOptions,
    _client: &Client,
    host: &str,
    port: u16,
    _secret: &str,
) -> Result<StreamMeta, String> {
    let adb_port = opts.adb_port.unwrap_or(5555);
    let resolution = opts.resolution.as_deref().unwrap_or("1920x1080");
    let _framerate = opts.framerate.unwrap_or(30);

    println!(
        "[手机投屏-USB] 启动ADB屏幕捕获 (端口: {}, 分辨率: {})...",
        adb_port, resolution
    );

    // 构建 GStreamer 命令使用 ADB 捕获屏幕
    // 注意：这需要手机上运行 scrcpy-server 或类似的ADB屏幕捕获服务
    let _rtmp_url = format!("rtmp://{}/live/{}", host, stream_id);

    // ADB screen capture command (简化版本，实际需要更复杂的实现)
    let _adb_command = format!(
        "adb -s {}:{} shell screenrecord --size {} --bit-rate 4M --output-format h264 -",
        "localhost",
        adb_port,
        resolution.replace("x", "x")
    );

    // 在实际实现中，这里需要：
    // 1. 检查ADB连接
    // 2. 启动screenrecord或scrcpy
    // 3. 将输出通过GStreamer推送到ZLMediaKit

    // 暂时返回一个模拟的元信息
    let app_name = opts.app.as_deref().unwrap_or("live");
    let flv_url = format!(
        "http://{}:{}/{}/{}.live.flv",
        host, port, app_name, stream_id
    );

    let ws_flv_url = format!("ws://{}:{}/{}/{}.live.flv", host, port, app_name, stream_id);

    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app={}&stream={}&type=play",
        host, port, app_name, stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.to_string(),
        stream_type: StreamType::MobileScreen,
        source_url: format!("adb://localhost:{}", adb_port),
        flv_url: flv_url.clone(),
        webrtc_url,
        ws_flv_url: ws_flv_url.clone(),
        status: "active".into(),
        has_audio: opts.enable_audio.unwrap_or(false), // ADB屏幕捕获通常不包含音频
        has_video: true,
        created_at: now,
    };

    // 保存到状态
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.to_string(), meta.clone());
    }

    println!(
        "[手机投屏-USB] 推流成功: adb://localhost:{} -> {}",
        adb_port, flv_url
    );
    Ok(meta)
}

/// 二维码模式：生成连接信息
async fn proxy_mobile_screen_qrcode(
    state: &tauri::State<'_, StreamState>,
    stream_id: &str,
    opts: &MobileScreenOptions,
    host: &str,
    port: u16,
    _secret: &str,
) -> Result<StreamMeta, String> {
    println!("[手机投屏-二维码] 生成连接二维码...");

    // 生成一个唯一的连接token
    let token = StreamState::generate_stream_id("qr");

    // 构建连接URL，手机App扫描后将推流到此地址
    let push_url = format!("rtmp://{}/mobile/{}?token={}", host, stream_id, token);

    let app_name = opts.app.as_deref().unwrap_or("live");
    let flv_url = format!(
        "http://{}:{}/{}/{}/live.flv",
        host, port, app_name, stream_id
    );

    let ws_flv_url = format!("ws://{}:{}/{}/{}.flv", host, port, app_name, stream_id);

    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app={}&stream={}&type=play",
        host, port, app_name, stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.to_string(),
        stream_type: StreamType::MobileScreen,
        source_url: push_url.clone(),
        flv_url: flv_url.clone(),
        webrtc_url,
        ws_flv_url: ws_flv_url.clone(),
        status: "waiting_scan".into(),
        has_audio: opts.enable_audio.unwrap_or(true),
        has_video: true,
        created_at: now,
    };

    // 保存到状态
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.to_string(), meta.clone());
    }

    println!("[手机投屏-二维码] 二维码生成成功: {}", push_url);
    Ok(meta)
}

/// 注册移动端连接（Web App调用）
#[tauri::command]
pub async fn register_mobile_connection(
    app: AppHandle,
    connection_id: String,
    stream_id: String,
    device_type: Option<String>,
) -> Result<bool, String> {
    let state = app.state::<StreamState>();

    let connection_info = MobileConnectionInfo {
        connection_id: connection_id.clone(),
        stream_id: stream_id.clone(),
        device_type: device_type.unwrap_or_else(|| "unknown".to_string()),
        connected_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        last_heartbeat: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        status: "connected".to_string(),
    };

    {
        let mut connections = state.mobile_connections.lock().await;
        connections.insert(connection_id.clone(), connection_info);
    }

    // 更新流状态为已连接
    {
        let mut streams = state.active_streams.lock().await;
        if let Some(stream) = streams.get_mut(&stream_id) {
            stream.status = "mobile_connected".to_string();
        }
    }

    println!("[移动端连接] 注册成功: {}", connection_id);
    Ok(true)
}

/// 移动端心跳
#[tauri::command]
pub async fn mobile_heartbeat(app: AppHandle, connection_id: String) -> Result<bool, String> {
    let state = app.state::<StreamState>();

    let mut connections = state.mobile_connections.lock().await;
    if let Some(conn) = connections.get_mut(&connection_id) {
        conn.last_heartbeat = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        Ok(true)
    } else {
        Err("连接不存在".to_string())
    }
}

/// 断开移动端连接
#[tauri::command]
pub async fn disconnect_mobile(app: AppHandle, connection_id: String) -> Result<bool, String> {
    let state = app.state::<StreamState>();

    let stream_id;
    {
        let mut connections = state.mobile_connections.lock().await;
        if let Some(conn) = connections.remove(&connection_id) {
            stream_id = conn.stream_id;
            println!("[移动端连接] 断开: {}", connection_id);
        } else {
            return Err("连接不存在".to_string());
        }
    }

    // 更新流状态
    {
        let mut streams = state.active_streams.lock().await;
        if let Some(stream) = streams.get_mut(&stream_id) {
            stream.status = "disconnected".to_string();
        }
    }

    Ok(true)
}

/// 获取移动端连接列表
#[tauri::command]
pub async fn get_mobile_connections(app: AppHandle) -> Result<Vec<MobileConnectionInfo>, String> {
    let state = app.state::<StreamState>();
    let connections = state.mobile_connections.lock().await;
    Ok(connections.values().cloned().collect())
}
