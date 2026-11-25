use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// 帧录制会话（简化版，不包含不可 Clone 的字段）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameRecordingSession {
    pub session_id: String,
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub is_recording: bool,
    pub frame_count: u64,
    pub start_time: Option<u64>,
}

/// 帧数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameData {
    pub session_id: String,
    pub frame_index: u64,
    pub timestamp: u64,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub quality: f32,
    pub data: Vec<u8>,
}

/// 内部会话状态（包含 FFmpeg 句柄）
struct InternalSession {
    pub session: FrameRecordingSession,
    pub ffmpeg_stdin: Option<Arc<Mutex<std::process::ChildStdin>>>,
    pub ffmpeg_handle: Option<std::process::Child>,
    pub frame_queue: Arc<Mutex<Vec<FrameData>>>,
}

impl Drop for InternalSession {
    fn drop(&mut self) {
        // 确保 FFmpeg 进程被正确清理
        // 发送 'q' 命令给 FFmpeg 优雅退出
        if let Some(ffmpeg_stdin) = &self.ffmpeg_stdin {
            if let Ok(mut stdin) = ffmpeg_stdin.lock() {
                let _ = stdin.write_all(b"q\n");
            }
        }

        // 如果进程还未被等待，则 kill 它
        if let Some(mut ffmpeg) = self.ffmpeg_handle.take() {
            let _ = ffmpeg.kill();
            let _ = ffmpeg.wait();
        }
    }
}

/// 帧录制管理器
pub struct FrameRecordingManager {
    sessions: Arc<Mutex<HashMap<String, InternalSession>>>,
}

impl FrameRecordingManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 开始帧录制
    pub fn start_frame_recording(
        &self,
        app_handle: &AppHandle,
        session_id: String,
        output_path: String,
        width: u32,
        height: u32,
        frame_rate: u32,
        bitrate: Option<u32>, // 码率 (kbps)，None 时使用 CRF 模式
    ) -> Result<String, String> {
        println!("[帧录制] 开始帧录制: {:?}", session_id);
        println!(
            "[帧录制] 输出路径: {}, 分辨率: {}x{}, 帧率: {}, 码率: {:?}",
            output_path, width, height, frame_rate, bitrate
        );

        // 创建帧队列
        let frame_queue = Arc::new(Mutex::new(Vec::new()));

        // 启动 FFmpeg 进程
        let (ffmpeg_child, ffmpeg_stdin_arc) = self.start_ffmpeg_process(&output_path, width, height, frame_rate, bitrate)?;

        // 创建会话
        let session = FrameRecordingSession {
            session_id: session_id.clone(),
            output_path: output_path.clone(),
            width,
            height,
            frame_rate,
            is_recording: true,
            frame_count: 0,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
        };

        let internal_session = InternalSession {
            session,
            ffmpeg_stdin: Some(ffmpeg_stdin_arc),
            ffmpeg_handle: Some(ffmpeg_child),
            frame_queue: frame_queue.clone(),
        };

        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(session_id.clone(), internal_session);

        // 启动帧处理线程
        self.start_frame_processor(session_id.clone(), frame_queue, app_handle.clone());

        Ok(output_path)
    }

    /// 停止帧录制
    pub fn stop_frame_recording(&self, session_id: &str) -> Result<String, String> {
        println!("[帧录制] 停止帧录制: {:?}", session_id);

        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(mut session) = sessions.remove(session_id) {
            // 停止 FFmpeg 进程
            if let Some(ffmpeg_stdin) = session.ffmpeg_stdin.take() {
                // 发送 'q' 命令给 FFmpeg 优雅退出
                if let Ok(mut stdin) = ffmpeg_stdin.lock() {
                    let _ = stdin.write_all(b"q\n");
                }
            }

            // 等待 FFmpeg 完成
            if let Some(mut ffmpeg) = session.ffmpeg_handle.take() {
                let _ = ffmpeg.wait();
            }

            // 克隆 output_path 因为 session 实现了 Drop，不能移动出
            let output_path = session.session.output_path.clone();
            println!("[帧录制] 录制完成: {}", output_path);
            Ok(output_path)
        } else {
            Err(format!("未找到录制会话: {}", session_id))
        }
    }

    /// 推送帧到队列
    pub fn push_frame(&self, session_id: &str, frame_data: FrameData) -> Result<(), String> {
        let sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(session) = sessions.get(session_id) {
            let mut queue = session.frame_queue.lock().unwrap_or_else(|e| e.into_inner());
            queue.push(frame_data);
            Ok(())
        } else {
            Err(format!("未找到录制会话: {}", session_id))
        }
    }

    /// 启动 FFmpeg 进程
    fn start_ffmpeg_process(
        &self,
        output_path: &str,
        width: u32,
        height: u32,
        frame_rate: u32,
        bitrate: Option<u32>, // 码率 (kbps)
    ) -> Result<(std::process::Child, Arc<Mutex<std::process::ChildStdin>>), String> {
        let escaped_path = output_path.replace("\\", "/");

        // 构建 FFmpeg 编码参数
        let encoder_params = if let Some(bitrate_kbps) = bitrate {
            // 固定码率模式（适合4K等高码率场景）
            format!(
                "-c:v libx264 -preset medium -b:v {}k -maxrate {}k -bufsize {}k -pix_fmt yuv420p",
                bitrate_kbps,
                bitrate_kbps * 2, // 最大码率为目标码率的2倍
                bitrate_kbps * 4  // 缓冲区大小为码率的4倍
            )
        } else {
            // CRF 模式（固定质量，适合一般录制）
            "-c:v libx264 -preset medium -crf 23 -pix_fmt yuv420p".to_string()
        };

        // FFmpeg 命令：从 stdin 读取 JPEG 图像序列，编码为 H.264 MP4
        let ffmpeg_cmd = format!(
            "ffmpeg -y -f image2pipe -r {} -c:mjpeg -s {}x{} -i - \
             {} -r {} \"{}\"",
            frame_rate, width, height, encoder_params, frame_rate, escaped_path
        );

        println!("[帧录制] FFmpeg 命令: {}", ffmpeg_cmd);

        #[cfg(windows)]
        let mut child = {
            let mut cmd = std::process::Command::new("cmd");
            cmd.args(["/C", &ffmpeg_cmd])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            cmd.spawn()
                .map_err(|e| format!("启动 FFmpeg 失败: {}", e))?
        };

        #[cfg(not(windows))]
        let mut child = std::process::Command::new("sh")
            .args(["-c", &ffmpeg_cmd])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 FFmpeg 失败: {}", e))?;

        // 提取 stdin 并包装为 Arc<Mutex<>>
        let stdin = child.stdin.take()
            .ok_or("无法获取 FFmpeg stdin")?;
        let stdin_arc = Arc::new(Mutex::new(stdin));

        Ok((child, stdin_arc))
    }

    /// 启动帧处理线程
    fn start_frame_processor(
        &self,
        session_id: String,
        frame_queue: Arc<Mutex<Vec<FrameData>>>,
        app_handle: AppHandle,
    ) {
        let sessions = self.sessions.clone();

        thread::spawn(move || {
            println!("[帧录制] 启动帧处理线程: {:?}", session_id);

            loop {
                // 检查会话是否还存在
                {
                    let sessions_guard = sessions.lock().unwrap_or_else(|e| e.into_inner());
                    if !sessions_guard.contains_key(&session_id) {
                        println!("[帧录制] 会话已结束，停止帧处理: {:?}", session_id);
                        break;
                    }
                }

                // 从队列中获取帧
                let frame_data = {
                    let mut queue = frame_queue.lock().unwrap_or_else(|e| e.into_inner());
                    if queue.is_empty() {
                        drop(queue);
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    queue.remove(0)
                };

                // 写入帧到 FFmpeg stdin
                {
                    let sessions_guard = sessions.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(session) = sessions_guard.get(&session_id) {
                        if let Some(ffmpeg_stdin) = &session.ffmpeg_stdin {
                            if let Ok(mut stdin) = ffmpeg_stdin.lock() {
                                if let Err(e) = stdin.write_all(&frame_data.data) {
                                    eprintln!("[帧录制] 写入帧失败: {}", e);
                                }
                            }
                        }
                    }
                }

                // 发送进度事件
                let _ = app_handle.emit("frame-recording-progress", &serde_json::json!({
                    "session_id": session_id,
                    "frame_index": frame_data.frame_index,
                    "timestamp": frame_data.timestamp
                }));
            }
        });
    }

    /// 获取活跃会话列表
    pub fn get_active_sessions(&self) -> Vec<FrameRecordingSession> {
        let sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        sessions.values().map(|s| s.session.clone()).collect()
    }
}

/// Tauri 命令：开始帧录制
#[tauri::command]
pub fn start_frame_recording(
    app: AppHandle,
    session_id: String,
    output_path: String,
    width: u32,
    height: u32,
    frame_rate: u32,
    bitrate: Option<u32>, // 码率 (kbps)，None 时使用 CRF 模式
) -> Result<String, String> {
    let manager = app.state::<FrameRecordingManager>();
    manager.start_frame_recording(&app, session_id, output_path, width, height, frame_rate, bitrate)
}

/// Tauri 命令：停止帧录制
#[tauri::command]
pub fn stop_frame_recording(app: AppHandle, session_id: String) -> Result<String, String> {
    let manager = app.state::<FrameRecordingManager>();
    manager.stop_frame_recording(&session_id)
}

/// Tauri 命令：推送帧
#[tauri::command]
pub fn push_canvas_frame(
    app: AppHandle,
    session_id: String,
    frame_index: u64,
    timestamp: u64,
    width: u32,
    height: u32,
    format: String,
    quality: f32,
    data: Vec<u8>,
) -> Result<(), String> {
    let manager = app.state::<FrameRecordingManager>();
    let frame_data = FrameData {
        session_id: session_id.clone(),
        frame_index,
        timestamp,
        width,
        height,
        format,
        quality,
        data,
    };
    manager.push_frame(&session_id, frame_data)
}

/// Tauri 命令：获取活跃帧录制会话
#[tauri::command]
pub fn get_active_frame_sessions(app: AppHandle) -> Result<Vec<FrameRecordingSession>, String> {
    let manager = app.state::<FrameRecordingManager>();
    Ok(manager.get_active_sessions())
}
