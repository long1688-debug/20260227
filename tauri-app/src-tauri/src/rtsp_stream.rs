use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

/// RTSP 流会话状态
#[derive(Debug, Clone, serde::Serialize)]
pub struct RtspSession {
    pub id: String,
    pub rtsp_url: String,
    pub output_path: String,
    pub http_port: u16,
    pub status: SessionStatus,
    pub start_time: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum SessionStatus {
    Starting,
    Running,
    Stopped,
}

/// RTSP 流管理器（线程安全）
///
/// 使用 GStreamer 替代 FFmpeg 实现 RTSP → MJPEG 转码。
/// GStreamer 管道将 RTSP 流转码为 JPEG 帧，通过 stdout 管道输出，
/// 由内置 HTTP 服务器封装为 multipart/x-mixed-replace 流。
pub struct RtspStreamManager {
    sessions: Arc<Mutex<HashMap<String, RtspSession>>>,
    processes: Arc<AsyncMutex<HashMap<String, tokio::process::Child>>>,
}

impl RtspStreamManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            processes: Arc::new(AsyncMutex::new(HashMap::new())),
        }
    }

    /// 启动 RTSP 转码服务（GStreamer）
    pub async fn start_rtsp_stream(
        &self,
        rtsp_url: String,
        username: Option<String>,
        password: Option<String>,
    ) -> Result<(String, String), String> {
        let session_id = Uuid::new_v4().to_string();

        // 构建带认证的 RTSP URL
        let auth_url = if let (Some(user), Some(pass)) = (username, password) {
            rtsp_url.replace("rtsp://", &format!("rtsp://{}:{}@", user, pass))
        } else {
            rtsp_url.clone()
        };

        // 创建临时输出目录
        let temp_dir = std::env::temp_dir();
        let output_dir = temp_dir.join("tauri-rtsp-streams");
        std::fs::create_dir_all(&output_dir).map_err(|e| format!("创建目录失败: {}", e))?;

        let http_port = self.find_available_port(crate::network_config::get_config().server.http_port).await?;
        let teacher_ip = crate::network_config::get_local_ip();
        let output_path = format!("http://{}:{}/stream.mjpg", teacher_ip, http_port);

        // 更新会话状态
        {
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            sessions.insert(
                session_id.clone(),
                RtspSession {
                    id: session_id.clone(),
                    rtsp_url: rtsp_url.clone(),
                    output_path: output_path.clone(),
                    http_port,
                    status: SessionStatus::Starting,
                    start_time: chrono::Utc::now(),
                },
            );
        }

        // 启动 GStreamer 管道
        let process = self.spawn_gst_mjpeg(&auth_url, http_port).await?;

        // 保存进程句柄
        {
            let mut processes = self.processes.lock().await;
            processes.insert(session_id.clone(), process);
        }

        // 更新状态为运行中
        {
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(session) = sessions.get_mut(&session_id) {
                session.status = SessionStatus::Running;
            }
        }

        println!(
            "[RTSP] GStreamer 流已启动: session={}, url={}",
            session_id, output_path
        );
        Ok((session_id, output_path))
    }

    /// 停止 RTSP 流
    pub async fn stop_rtsp_stream(&self, session_id: &str) -> Result<(), String> {
        {
            let mut processes = self.processes.lock().await;
            if let Some(mut child) = processes.remove(session_id) {
                // 使用 gst_utils 统一优雅停止
                crate::gst_utils::graceful_stop_async(&mut child).await;
            }
        }

        {
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(session) = sessions.get_mut(session_id) {
                session.status = SessionStatus::Stopped;
            }
        }

        println!("[RTSP] 流已停止: session={}", session_id);
        Ok(())
    }

    /// 获取所有活跃会话
    pub fn get_active_sessions(&self) -> Vec<RtspSession> {
        let sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        sessions
            .values()
            .filter(|s| s.status == SessionStatus::Running)
            .cloned()
            .collect()
    }

    /// 查找可用端口
    async fn find_available_port(&self, start_port: u16) -> Result<u16, String> {
        for port in start_port..start_port + 100 {
            if self.is_port_available(port).await {
                return Ok(port);
            }
        }
        Err("找不到可用端口".to_string())
    }

    async fn is_port_available(&self, port: u16) -> bool {
        tokio::net::TcpListener::bind(format!("127.0.0.1:{}", port))
            .await
            .is_ok()
    }

    /// 启动 GStreamer MJPEG 流服务
    ///
    /// 使用 GStreamer 管道将 RTSP 流解码为 JPEG 帧，
    /// 通过 stdout 管道输出。HTTP 服务器将 JPEG 帧封装为
    /// multipart/x-mixed-replace 流供浏览器播放。
    async fn spawn_gst_mjpeg(
        &self,
        rtsp_url: &str,
        _http_port: u16,
    ) -> Result<tokio::process::Child, String> {
        println!("[RTSP] 使用 GStreamer 构建 MJPEG 管道: {}", rtsp_url);

        // 使用 gst_utils 构建 RTSP → MJPEG 管道
        let pipeline_args = crate::gst_utils::build_rtsp_mjpeg_pipeline(rtsp_url, 85);

        // 使用 gst_utils 异步启动（stdout 管道输出 JPEG 帧）
        let child = crate::gst_utils::spawn_pipeline_async_with_stdout(&pipeline_args)?;

        println!("[RTSP] GStreamer 管道已启动: PID={:?}", child.id());
        Ok(child)
    }
}

impl Clone for RtspStreamManager {
    fn clone(&self) -> Self {
        Self {
            sessions: self.sessions.clone(),
            processes: self.processes.clone(),
        }
    }
}

// ==================== Tauri 命令 ====================


#[cfg(not(feature = "ptz"))]
#[tauri::command]
pub async fn start_rtsp_stream(
    state: tauri::State<'_, RtspStreamManager>,
    rtsp_url: String,
    username: Option<String>,
    password: Option<String>,
) -> Result<(String, String), String> {
    state.start_rtsp_stream(rtsp_url, username, password).await
}


#[cfg(not(feature = "ptz"))]
#[tauri::command]
pub async fn stop_rtsp_stream(
    state: tauri::State<'_, RtspStreamManager>,
    session_id: String,
) -> Result<(), String> {
    state.stop_rtsp_stream(&session_id).await
}


#[cfg(not(feature = "ptz"))]
#[tauri::command]
pub fn get_active_rtsp_sessions(
    state: tauri::State<'_, RtspStreamManager>,
) -> Vec<RtspSession> {
    state.get_active_sessions()
}
