use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tokio::sync::Mutex;
use mdns_sd::{ServiceDaemon, ServiceInfo};
use futures_util::{StreamExt, SinkExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::{protocol::Message};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::SystemTime;

use crate::stream_proxy::{StreamMeta, StreamState, StreamType};
use crate::zlmediakit_manager::ZLMediaKitState;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AirPlayStatus {
    Starting,
    Active,
    Stopped,
    Error,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AirPlaySession {
    pub session_id: String,
    pub stream_id: String,
    pub device_name: Option<String>,
    pub device_ip: Option<String>,
    pub status: AirPlayStatus,
    pub flv_url: String,
    pub ws_flv_url: String,
    pub webrtc_url: String,
    pub created_at: u64,
    pub error_message: Option<String>,
}

pub struct AirPlayState {
    pub sessions: Mutex<HashMap<String, AirPlaySession>>,
    pub mdns_service: Mutex<Option<ServiceDaemon>>,
    pub is_running: Mutex<bool>,
}

impl AirPlayState {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            mdns_service: Mutex::new(None),
            is_running: Mutex::new(false),
        }
    }
}

fn get_local_ip_address() -> Option<String> {
    if let Ok(output) = std::process::Command::new("ipconfig").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            if line.contains("IPv4") || line.contains("ipv4") {
                if let Some(addr_part) = line.split(':').nth(1) {
                    let ip = addr_part.trim().to_string();
                    if !ip.starts_with("127.") && ip.contains('.') {
                        return Some(ip);
                    }
                }
            }
        }
    }
    Some("127.0.0.1".to_string())
}

#[tauri::command]
pub async fn start_airplay_service(app: AppHandle) -> Result<serde_json::Value, String> {
    let state = app.state::<AirPlayState>();
    let stream_state = app.state::<StreamState>();
    let zlm_state = app.state::<ZLMediaKitState>();

    let mut is_running = state.is_running.lock().await;
    if *is_running {
        return Ok(serde_json::json!({
            "success": true,
            "message": "AirPlay服务已在运行"
        }));
    }

    let server_ip = get_local_ip_address().unwrap_or_else(|| "127.0.0.1".to_string());
    let port: u16 = 7000;

    let mdns = ServiceDaemon::new().map_err(|e| format!("创建mDNS服务失败: {}", e))?;

    let txt_props: &[(&str, &str)] = &[
        ("deviceid", "00:00:00:00:00:01"),
        ("features", "0x5A7FFFF7"),
        ("srcvers", "220.68"),
        ("model", "AppleTV6,2"),
        ("protovers", "1.0"),
        ("pi", "1"),
    ];
    let service_info = ServiceInfo::new(
        "_airplay._tcp.local.",
        "实训教学系统",
        &format!("{}.local.", server_ip),
        &server_ip,
        port,
        txt_props,
    ).map_err(|e| format!("创建ServiceInfo失败: {}", e))?;

    mdns.register(service_info).map_err(|e| format!("注册mDNS服务失败: {}", e))?;

    {
        *state.mdns_service.lock().await = Some(mdns);
        *is_running = true;
    }

    let app_clone = app.clone();
    let server_ip_clone = server_ip.clone();
    tokio::spawn(async move {
        let listener = match TcpListener::bind(&format!("{}:{}", server_ip_clone, port)).await {
            Ok(l) => l,
            Err(e) => {
                log::error!("[AirPlay] 监听端口失败: {}", e);
                return;
            }
        };

        log::info!("[AirPlay] 服务已启动，监听 {}:{}", server_ip_clone, port);

        while let Ok((stream, addr)) = listener.accept().await {
            log::info!("[AirPlay] 新连接: {}", addr);
            let app = app_clone.clone();
            tokio::spawn(async move {
                if let Err(e) = handle_airplay_connection(app, stream, addr).await {
                    log::error!("[AirPlay] 连接处理失败: {}", e);
                }
            });
        }
    });

    Ok(serde_json::json!({
        "success": true,
        "message": "AirPlay服务已启动",
        "server_ip": server_ip,
        "port": port
    }))
}

async fn handle_airplay_connection(app: AppHandle, stream: TcpStream, addr: SocketAddr) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ws_stream = accept_async(stream).await?;
    let (mut write, mut read) = ws_stream.split();

    let state = app.state::<StreamState>();
    let airplay_state = app.state::<AirPlayState>();
    let zlm_state = app.state::<ZLMediaKitState>();

    let session_id = format!("airplay_{}", uuid::Uuid::new_v4().to_string().replace("-", "")[..12].to_string());
    let stream_id = format!("airplay_{}", &session_id[8..]);

    let zlm_host = &state.zlmediakit_host;
    let zlm_port = state.zlmediakit_port;

    let flv_url = format!("http://{}:{}/live/{}.live.flv", zlm_host, zlm_port, stream_id);
    let ws_flv_url = format!("ws://{}:{}/live/{}.live.flv", zlm_host, zlm_port, stream_id);
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        zlm_host, zlm_port, stream_id
    );

    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let session = AirPlaySession {
        session_id: session_id.clone(),
        stream_id: stream_id.clone(),
        device_name: None,
        device_ip: Some(addr.ip().to_string()),
        status: AirPlayStatus::Active,
        flv_url: flv_url.clone(),
        ws_flv_url: ws_flv_url.clone(),
        webrtc_url: webrtc_url.clone(),
        created_at: now,
        error_message: None,
    };

    {
        let mut sessions = airplay_state.sessions.lock().await;
        sessions.insert(session_id.clone(), session);
    }

    let meta = StreamMeta {
        id: stream_id.clone(),
        stream_type: StreamType::WebRTC,
        source_url: format!("airplay://{}", addr.ip()),
        flv_url: flv_url.clone(),
        webrtc_url: webrtc_url.clone(),
        ws_flv_url: ws_flv_url.clone(),
        status: "active".to_string(),
        has_audio: true,
        has_video: true,
        created_at: now,
    };
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id.clone(), meta);
    }

    let rtmp_url = format!("rtmp://{}/live/{}", zlm_host, stream_id);

    let mut gst_child = crate::gst_utils::build_gst_command_async(&[
        "rtmpsrc".to_string(),
        format!("location={}", rtmp_url),
        "!".to_string(),
        "flvdemux".to_string(),
        "!".to_string(),
        "h264parse".to_string(),
        "!".to_string(),
        "queue".to_string(),
        "!".to_string(),
        "autovideosink".to_string(),
    ])?.spawn()?;

    while let Some(msg) = read.next().await {
        match msg {
            Ok(Message::Binary(data)) => {
                if let Err(e) = write.send(Message::Binary(data)).await {
                    log::warn!("[AirPlay] 发送数据失败: {}", e);
                    break;
                }
            }
            Ok(Message::Text(text)) => {
                log::debug!("[AirPlay] 收到文本消息: {}", text);
                if let Err(e) = write.send(Message::Text(text)).await {
                    log::warn!("[AirPlay] 发送文本消息失败: {}", e);
                    break;
                }
            }
            Ok(Message::Close(_)) => {
                log::info!("[AirPlay] 连接关闭");
                break;
            }
            Err(e) => {
                log::error!("[AirPlay] 读取错误: {}", e);
                break;
            }
            _ => {}
        }
    }

    let _ = gst_child.kill().await;

    {
        let mut sessions = airplay_state.sessions.lock().await;
        if let Some(s) = sessions.get_mut(&session_id) {
            s.status = AirPlayStatus::Stopped;
        }
    }

    {
        let mut streams = state.active_streams.lock().await;
        streams.remove(&stream_id);
    }

    Ok(())
}

#[tauri::command]
pub async fn stop_airplay_service(app: AppHandle) -> Result<bool, String> {
    let state = app.state::<AirPlayState>();

    let mut is_running = state.is_running.lock().await;
    if !*is_running {
        return Ok(true);
    }

    {
        let mut mdns = state.mdns_service.lock().await;
        *mdns = None;
    }

    *is_running = false;

    log::info!("[AirPlay] 服务已停止");
    Ok(true)
}

#[tauri::command]
pub async fn get_airplay_status(app: AppHandle) -> Result<serde_json::Value, String> {
    let state = app.state::<AirPlayState>();
    let is_running = *state.is_running.lock().await;
    let sessions = state.sessions.lock().await;

    Ok(serde_json::json!({
        "is_running": is_running,
        "active_sessions": sessions.len()
    }))
}

#[tauri::command]
pub async fn get_airplay_sessions(app: AppHandle) -> Result<Vec<AirPlaySession>, String> {
    let state = app.state::<AirPlayState>();
    let sessions = state.sessions.lock().await;
    Ok(sessions.values().cloned().collect())
}

#[tauri::command]
pub async fn disconnect_airplay_session(app: AppHandle, session_id: String) -> Result<bool, String> {
    let state = app.state::<AirPlayState>();
    let stream_state = app.state::<StreamState>();

    let mut sessions = state.sessions.lock().await;
    if let Some(session) = sessions.get_mut(&session_id) {
        session.status = AirPlayStatus::Stopped;

        let mut streams = stream_state.active_streams.lock().await;
        streams.remove(&session.stream_id);

        log::info!("[AirPlay] 已断开会话: {}", session_id);
        Ok(true)
    } else {
        Err(format!("AirPlay会话不存在: {}", session_id))
    }
}
