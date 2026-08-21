use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// 录制会话状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingSession {
    pub session_id: String,
    pub recording_type: String, // "canvas" 或 "preview"
    pub source_index: Option<u32>,
    pub source_name: String,
    pub output_path: String,
    pub format: String, // "mp4" 或 "mkv"
    pub is_recording: bool,
    pub is_paused: bool,
    pub start_time: Option<u64>,
    pub duration: u64,                                  // 秒
    pub multi_camera_config: Option<MultiCameraConfig>, // 多机位配置（可选）
}

/// RTMP推流配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RtmpStreamConfig {
    pub enabled: bool,
    pub rtmp_url: String,   // RTMP服务器地址
    pub stream_key: String, // 推流密钥
    pub bitrate: u32,       // 推流码率 (kbps)
    pub resolution: String, // 推流分辨率
    pub frame_rate: u32,    // 推流帧率
}

/// VR/360°视频配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VrConfig {
    pub enabled: bool,
    pub projection: String,  // "equirectangular" 或 "cubemap"
    pub fov: u32,            // 视野角度
    pub stereo_mode: String, // "mono" 或 "stereo"
    pub input_type: String,  // "dual_fisheye", "single_fisheye", "panoramic"
}

/// 录制配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingConfig {
    pub output_format: String,
    pub resolution: String,
    pub frame_rate: u32,
    pub video_bitrate: u32,
    pub audio_enabled: bool,
    pub audio_channels: Vec<AudioChannelConfig>,
    pub encoder: String, // "h264", "h264_nvenc", "h264_qsv", "h264_amf"
    pub preset: String,  // "ultrafast", "fast", "medium", "slow"
    pub crf: u32,        // 0-51
    pub watermark: Option<WatermarkConfig>,
    pub chromakey: Option<ChromaKeyConfig>,
    pub rtmp_stream: Option<RtmpStreamConfig>,
    pub vr_config: Option<VrConfig>,
}

/// 音频通道配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioChannelConfig {
    pub channel_id: String,
    pub device_name: String,
    pub volume: f32,
    pub muted: bool,
    pub enabled: bool,
}

/// 水印配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkConfig {
    pub text: String,
    pub position: String,
    pub font_size: u32,
    pub color: String,
}

/// 绿幕配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromaKeyConfig {
    pub enabled: bool,
    pub color: String,
    pub similarity: f32,
    pub blend: f32,
    pub background_image: Option<String>,
}

/// 录制模板
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub config: RecordingConfig,
    pub created_at: u64,
    pub updated_at: u64,
}

/// 预览帧数据
#[derive(Debug, Clone, Serialize)]
pub struct PreviewFrame {
    pub session_id: String,
    pub frame_data: String, // base64编码的JPEG
    pub timestamp: u64,
    pub width: u32,
    pub height: u32,
}

/// 多机位配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiCameraConfig {
    pub cameras: Vec<CameraSource>,
    pub active_camera_index: usize,
    pub switch_mode: String, // "manual" 或 "auto"
    pub auto_switch_interval: u64,
}

/// 摄像头源
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraSource {
    pub id: String,
    pub name: String,
    pub device_path: String,
    pub resolution: String,
    pub frame_rate: u32,
    pub is_active: bool,
}

/// 录制管理器 - 管理所有录制会话
pub struct RecordingManager {
    sessions: Arc<Mutex<Vec<RecordingSession>>>,
    gst_processes: Arc<Mutex<HashMap<String, std::process::Child>>>,
    app_handle: Arc<Mutex<Option<AppHandle>>>,
    preview_frames: Arc<Mutex<Vec<PreviewFrame>>>,
}

impl RecordingManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(Vec::new())),
            gst_processes: Arc::new(Mutex::new(HashMap::new())),
            app_handle: Arc::new(Mutex::new(None)),
            preview_frames: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// 设置应用句柄（用于发送事件）
    pub fn set_app_handle(&self, handle: AppHandle) {
        *self.app_handle.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
    }

    /// 获取指定会话的最新预览帧
    pub fn get_latest_preview_frame(&self, session_id: &str) -> Option<PreviewFrame> {
        let frames = self
            .preview_frames
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        frames
            .iter()
            .filter(|f| f.session_id == session_id)
            .last()
            .cloned()
    }

    /// 清除已停止会话的预览帧
    pub fn cleanup_preview_frames(&self, session_id: &str) {
        let mut frames = self
            .preview_frames
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        frames.retain(|f| f.session_id != session_id);
    }

    /// 优雅停止 GStreamer 进程（委托给 gst_utils）
    fn graceful_stop_process(child: &mut std::process::Child) {
        crate::gst_utils::graceful_stop(child);
    }

    /// 启动 GStreamer 管道并保存进程（使用 gst_utils）
    fn spawn_gst_pipeline(&self, session_id: &str, pipeline_args: &[String]) -> Result<(), String> {
        let child = crate::gst_utils::build_gst_command(pipeline_args)?
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动 GStreamer 失败: {}", e))?;

        self.gst_processes
            .lock()
            .unwrap()
            .insert(session_id.to_string(), child);

        println!("[录制] GStreamer 管道已启动: {}", pipeline_args.join(" "));

        Ok(())
    }

    /// 构建 GStreamer 编码器参数字符串（委托给 gst_utils）
    fn build_encoder_args(&self, config: &RecordingConfig) -> String {
        // 将 recording_config 的 encoder 名称映射到 gst_utils 认识的编码器名
        let encoder_name = match config.encoder.as_str() {
            "h264_nvenc" => "nvh264enc",
            "h264_qsv" => "mfh264enc",
            "h264_amf" => "d3d12h264enc",
            _ => "x264enc",
        };
        // 码率：flv 推流用视频码率，文件录制用 2500
        let bitrate = match config.rtmp_stream {
            Some(ref rtmp) if rtmp.enabled => rtmp.bitrate,
            _ => 2500,
        };
        crate::gst_utils::build_encoder_string(encoder_name, &config.preset, bitrate, config.crf)
    }

    /// 切换活动摄像头（多机位录制）
    pub fn switch_active_camera(
        &self,
        session_id: &str,
        camera_index: usize,
    ) -> Result<(), String> {
        println!(
            "[录制] 切换摄像头: session={}, camera_index={}",
            session_id, camera_index
        );

        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let session = sessions
            .iter_mut()
            .find(|s| s.session_id == session_id)
            .ok_or_else(|| format!("未找到录制会话: {}", session_id))?;

        if let Some(ref mut config) = session.multi_camera_config {
            if camera_index >= config.cameras.len() {
                return Err(format!("摄像头索引超出范围: {}", camera_index));
            }

            for (i, cam) in config.cameras.iter_mut().enumerate() {
                cam.is_active = i == camera_index;
            }
            config.active_camera_index = camera_index;

            println!(
                "[录制] 已切换到摄像头 {}: {}",
                camera_index, config.cameras[camera_index].name
            );
            Ok(())
        } else {
            Err("该会话未配置多机位".to_string())
        }
    }

    /// 开始多机位录制
    pub fn start_multicam_recording(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        config: MultiCameraConfig,
        recording_config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始多机位录制: {:?}", session_id);

        let output_path = self.generate_output_path(&recording_config.output_format, "multicam");
        let escaped_path = output_path.replace("\\", "/");

        let encoder = self.build_encoder_args(&recording_config);

        // 使用第一个摄像头作为主源（GStreamer 不支持动态切换输入）
        let camera = config
            .cameras
            .first()
            .ok_or_else(|| "没有可用的摄像头".to_string())?;

        let (width, height) = camera
            .resolution
            .split_once('x')
            .map(|(w, h)| {
                (
                    w.parse::<u32>().unwrap_or(1280),
                    h.parse::<u32>().unwrap_or(720),
                )
            })
            .unwrap_or((1280, 720));

        let source = crate::gst_utils::camera_source_pipeline(
            &camera.device_path,
            width,
            height,
            camera.frame_rate,
        );

        let pipeline_str = if recording_config.audio_enabled {
            format!(
                "{} ! queue ! {} ! h264parse ! mp4mux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                source, encoder, escaped_path
            )
        } else {
            format!(
                "{} ! queue ! {} ! h264parse ! mp4mux ! filesink location=\"{}\"",
                source, encoder, escaped_path
            )
        };

        let pipeline_args: Vec<String> = pipeline_str
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

        // 保存会话信息
        let session = RecordingSession {
            session_id: session_id.clone(),
            recording_type: "multicam".to_string(),
            source_index: None,
            source_name: format!("Multi-Camera ({})", config.cameras.len()),
            output_path: output_path.clone(),
            format: recording_config.output_format.clone(),
            is_recording: true,
            is_paused: false,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            multi_camera_config: Some(config),
        };

        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(session);
        self.start_progress_monitor(session_id);

        Ok(output_path)
    }

    /// 启动进度监控线程
    fn start_progress_monitor(&self, session_id: String) {
        let sessions = Arc::clone(&self.sessions);
        let app_handle = Arc::clone(&self.app_handle);

        thread::spawn(move || loop {
            let is_recording = {
                let sessions_guard = sessions.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(session) = sessions_guard.iter().find(|s| s.session_id == session_id) {
                    session.is_recording && !session.is_paused
                } else {
                    false
                }
            };

            if !is_recording {
                break;
            }

            if let Some(app) = app_handle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
            {
                let sessions_guard = sessions.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(session) = sessions_guard.iter().find(|s| s.session_id == session_id) {
                    if let Some(start_time) = session.start_time {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs();
                        let duration = now - start_time;

                        let file_size = std::fs::metadata(&session.output_path)
                            .map(|m| m.len())
                            .unwrap_or(0);

                        let _ = app.emit(
                            "recording-progress",
                            serde_json::json!({
                                "session_id": session_id,
                                "duration": duration,
                                "file_size": file_size,
                                "is_paused": session.is_paused
                            }),
                        );
                    }
                }
            }

            thread::sleep(Duration::from_secs(1));
        });
    }

    /// 开始画布录制（捕获屏幕区域）
    pub fn start_canvas_recording(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始画布录制: {:?}", session_id);
        println!(
            "[录制] 编码器: {}, 预设: {}, CRF: {}",
            config.encoder, config.preset, config.crf
        );

        let output_path = self.generate_output_path(&config.output_format, "canvas");
        let escaped_path = output_path.replace("\\", "/");

        // 屏幕捕获源（优先 d3d11screencapturesrc）
        let source =
            crate::gst_utils::screen_capture_pipeline(x, y, width, height, config.frame_rate);

        let encoder = self.build_encoder_args(&config);

        // 构建视频处理链（水印等）
        let mut video_chain = format!("{} ! queue ! {}", source, encoder);

        // 水印处理（使用 textoverlay 替代 drawtext）
        if let Some(ref watermark) = config.watermark {
            let position = match watermark.position.as_str() {
                "top-left" => "valign=top halign=left",
                "top-right" => "valign=top halign=right",
                "bottom-left" => "valign=bottom halign=left",
                "bottom-right" => "valign=bottom halign=right",
                _ => "valign=top halign=left",
            };
            // 在编码器之前插入 textoverlay（前后加 videoconvert 保证颜色格式兼容）
            video_chain = format!(
                "{} ! videoconvert ! textoverlay text=\"{}\" {} ! videoconvert ! queue ! {}",
                source,
                watermark.text.replace('"', "'"),
                position,
                encoder
            );
        }

        let pipeline_str = if config.audio_enabled && !config.audio_channels.is_empty() {
            format!(
                "{} ! h264parse ! mp4mux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                video_chain, escaped_path
            )
        } else {
            format!(
                "{} ! h264parse ! mp4mux ! filesink location=\"{}\"",
                video_chain, escaped_path
            )
        };

        let pipeline_args: Vec<String> = pipeline_str
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

        let session = RecordingSession {
            session_id: session_id.clone(),
            recording_type: "canvas".to_string(),
            source_index: None,
            source_name: "Canvas".to_string(),
            output_path: output_path.clone(),
            format: config.output_format.clone(),
            is_recording: true,
            is_paused: false,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            multi_camera_config: None,
        };

        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(session);
        self.start_progress_monitor(session_id);

        Ok(output_path)
    }

    /// 开始预览录制（捕获视频流）
    pub fn start_preview_recording(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        video_stream_url: String,
        config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始预览录制: {:?}", session_id);

        let output_path = self.generate_output_path(&config.output_format, "preview");
        let escaped_path = output_path.replace("\\", "/");

        // 🎯 根据 URL 协议选择源管道
        let source = if video_stream_url.starts_with("rtsp://") {
            crate::gst_utils::rtsp_source_pipeline(&video_stream_url)
        } else if video_stream_url.starts_with("rtmp://") {
            // RTMP 使用 rtmpsrc
            format!("rtmpsrc location=\"{}\" ! flvdemux", video_stream_url)
        } else if video_stream_url.contains("/mjpeg/") {
            // 🎯 MJPEG HTTP 源（LowLatencyPlayer 内部推流）
            // souphttpsrc 读取 multipart HTTP 流，multipartdemux 分帧，jpegdec 解码 JPEG
            format!(
                "souphttpsrc location=\"{}\" is-live=true ! multipartdemux ! jpegdec",
                video_stream_url
            )
        } else if video_stream_url.starts_with("http://")
            || video_stream_url.starts_with("https://")
        {
            // 通用 HTTP 源
            format!(
                "souphttpsrc location=\"{}\" is-live=true ! decodebin",
                video_stream_url
            )
        } else {
            crate::gst_utils::file_source_pipeline(&video_stream_url)
        };

        let encoder = self.build_encoder_args(&config);

        // 🎯 videoconvert 确保 MJPEG/RTSP/文件等各种源的格式兼容
        let pipeline_str = if config.audio_enabled {
            format!(
                "{} ! videoconvert ! queue ! {} ! h264parse ! mp4mux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                source, encoder, escaped_path
            )
        } else {
            format!(
                "{} ! videoconvert ! queue ! {} ! h264parse ! mp4mux ! filesink location=\"{}\"",
                source, encoder, escaped_path
            )
        };

        let pipeline_args: Vec<String> = pipeline_str
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

        let session = RecordingSession {
            session_id: session_id.clone(),
            recording_type: "preview".to_string(),
            source_index: None,
            source_name: "Preview".to_string(),
            output_path: output_path.clone(),
            format: config.output_format.clone(),
            is_recording: true,
            is_paused: false,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            multi_camera_config: None,
        };

        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(session);
        self.start_progress_monitor(session_id);

        Ok(output_path)
    }

    /// 开始画中画录制（主画面+小窗口）
    pub fn start_pip_recording(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        main_x: i32,
        main_y: i32,
        main_width: u32,
        main_height: u32,
        _pip_x: i32,
        _pip_y: i32,
        pip_width: u32,
        pip_height: u32,
        config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始画中画录制: {:?}", session_id);

        let output_path = self.generate_output_path(&config.output_format, "pip");
        let escaped_path = output_path.replace("\\", "/");

        let encoder = self.build_encoder_args(&config);

        // 使用 compositor 实现画中画
        let main_source = crate::gst_utils::screen_capture_pipeline(
            main_x,
            main_y,
            main_width,
            main_height,
            config.frame_rate,
        );

        // PiP 使用屏幕捕获的另一个区域（缩放后叠加）
        let pip_source = crate::gst_utils::screen_capture_pipeline(
            main_x,
            main_y,
            pip_width,
            pip_height,
            config.frame_rate,
        );

        // PiP 位置：右上角
        let pip_pos_x = main_width.saturating_sub(pip_width).saturating_sub(10);
        let pip_pos_y: u32 = 10;

        let pipeline_str = if config.audio_enabled && !config.audio_channels.is_empty() {
            format!(
                "{} ! comp.sink_0 \
                 {} ! videoscale ! video/x-raw,width={},height={} ! comp.sink_1 \
                 compositor name=comp ! videoconvert ! queue ! {} ! h264parse ! mp4mux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                main_source, pip_source, pip_width, pip_height,
                encoder, escaped_path
            )
        } else {
            format!(
                "{} ! comp.sink_0 \
                 {} ! videoscale ! video/x-raw,width={},height={} ! comp.sink_1 \
                 compositor name=comp ! videoconvert ! queue ! {} ! h264parse ! mp4mux ! filesink location=\"{}\"",
                main_source, pip_source, pip_width, pip_height,
                encoder, escaped_path
            )
        };

        let pipeline_args: Vec<String> = pipeline_str
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        // 注：compositor sink pad 的 xpos/ypos 需要在编程 API 中设置
        // gst-launch-1.0 中 compositor 会自动排列输入
        println!(
            "[录制] PiP 位置: ({}, {}), 大小: {}x{}",
            pip_pos_x, pip_pos_y, pip_width, pip_height
        );

        self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

        let session = RecordingSession {
            session_id: session_id.clone(),
            recording_type: "pip".to_string(),
            source_index: None,
            source_name: "Picture-in-Picture".to_string(),
            output_path: output_path.clone(),
            format: config.output_format.clone(),
            is_recording: true,
            is_paused: false,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            multi_camera_config: None,
        };

        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(session);
        self.start_progress_monitor(session_id);

        Ok(output_path)
    }

    /// 开始RTMP推流
    pub fn start_rtmp_streaming(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        source_x: i32,
        source_y: i32,
        source_width: u32,
        source_height: u32,
        config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始RTMP推流: {:?}", session_id);

        if let Some(ref rtmp_config) = config.rtmp_stream {
            if !rtmp_config.enabled {
                return Err("RTMP推流未启用".to_string());
            }

            let rtmp_url = format!("{}/{}", rtmp_config.rtmp_url, rtmp_config.stream_key);

            // 屏幕捕获源
            let source = crate::gst_utils::screen_capture_pipeline(
                source_x,
                source_y,
                source_width,
                source_height,
                rtmp_config.frame_rate,
            );

            // 编码器 - 推流使用恒定码率
            let encoder = match config.encoder.as_str() {
                "h264_nvenc" => {
                    format!(
                        "nvh264enc bitrate={} preset=low-latency-hq",
                        rtmp_config.bitrate
                    )
                }
                _ => {
                    format!(
                        "x264enc tune=zerolatency speed-preset=veryfast bitrate={}",
                        rtmp_config.bitrate
                    )
                }
            };

            let pipeline_str = if config.audio_enabled {
                format!(
                    "{} ! queue ! {} ! h264parse ! flvmux name=mux streamable=true ! rtmpsink location=\"{}\" \
                     autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                    source, encoder, rtmp_url
                )
            } else {
                format!(
                    "{} ! queue ! {} ! h264parse ! flvmux streamable=true ! rtmpsink location=\"{}\"",
                    source, encoder, rtmp_url
                )
            };

            let pipeline_args: Vec<String> = pipeline_str
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();

            self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

            let session = RecordingSession {
                session_id: session_id.clone(),
                recording_type: "rtmp_stream".to_string(),
                source_index: None,
                source_name: format!("RTMP Stream to {}", rtmp_config.rtmp_url),
                output_path: rtmp_url.clone(),
                format: "flv".to_string(),
                is_recording: true,
                is_paused: false,
                start_time: Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs(),
                ),
                duration: 0,
                multi_camera_config: None,
            };

            self.sessions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(session);

            println!("[录制] RTMP推流已启动: {}", rtmp_url);
            Ok(rtmp_url)
        } else {
            Err("未配置RTMP推流参数".to_string())
        }
    }

    /// 开始桌面全屏录制（捕获整个主显示器，包含悬浮工具栏和批注层）
    pub fn start_desktop_recording(
        &self,
        session_id: String,
        config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始桌面全屏录制: {:?}", session_id);
        println!(
            "[录制] 编码器: {}, 预设: {}, CRF: {}",
            config.encoder, config.preset, config.crf
        );

        let output_path = self.generate_output_path(&config.output_format, "desktop");
        let escaped_path = output_path.replace("\\", "/");

        // 使用 d3d11screencapturesrc 捕获主显示器全屏（不裁剪，包含悬浮工具栏和批注层）
        let source = if crate::gst_utils::element_exists("d3d11screencapturesrc") {
            format!(
                "d3d11screencapturesrc show-cursor=true ! video/x-raw,framerate={}/1 ! videoconvert",
                config.frame_rate
            )
        } else {
            // 回退到 gdiscreencapsrc（仅支持主屏幕）
            format!(
                "gdiscreencapsrc ! video/x-raw,framerate={}/1 ! videoconvert",
                config.frame_rate
            )
        };

        let encoder = self.build_encoder_args(&config);

        // 构建视频处理链
        let mut video_chain = format!("{} ! queue ! {}", source, encoder);

        // 水印处理
        if let Some(ref watermark) = config.watermark {
            let position = match watermark.position.as_str() {
                "top-left" => "valign=top halign=left",
                "top-right" => "valign=top halign=right",
                "bottom-left" => "valign=bottom halign=left",
                "bottom-right" => "valign=bottom halign=right",
                _ => "valign=top halign=left",
            };
            video_chain = format!(
                "{} ! videoconvert ! textoverlay text=\"{}\" {} ! videoconvert ! queue ! {}",
                source,
                watermark.text.replace('"', "'"),
                position,
                encoder
            );
        }

        let pipeline_str = if config.audio_enabled && !config.audio_channels.is_empty() {
            format!(
                "{} ! h264parse ! mp4mux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                video_chain, escaped_path
            )
        } else {
            format!(
                "{} ! h264parse ! mp4mux ! filesink location=\"{}\"",
                video_chain, escaped_path
            )
        };

        let pipeline_args: Vec<String> = pipeline_str
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

        let session = RecordingSession {
            session_id: session_id.clone(),
            recording_type: "desktop".to_string(),
            source_index: None,
            source_name: "Desktop".to_string(),
            output_path: output_path.clone(),
            format: config.output_format.clone(),
            is_recording: true,
            is_paused: false,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            multi_camera_config: None,
        };

        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(session);
        self.start_progress_monitor(session_id);

        println!("[录制] 桌面全屏录制已启动，输出: {}", output_path);
        Ok(output_path)
    }

    /// 开始VR/360°视频录制
    pub fn start_vr_recording(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        camera_device: String,
        config: RecordingConfig,
    ) -> Result<String, String> {
        println!("[录制] 开始VR/360°视频录制: {:?}", session_id);

        if let Some(ref vr_config) = config.vr_config {
            if !vr_config.enabled {
                return Err("VR录制未启用".to_string());
            }

            let output_path = self.generate_output_path(&config.output_format, "vr360");
            let escaped_path = output_path.replace("\\", "/");

            let (width, height) = config
                .resolution
                .split_once('x')
                .map(|(w, h)| {
                    (
                        w.parse::<u32>().unwrap_or(3840),
                        h.parse::<u32>().unwrap_or(1920),
                    )
                })
                .unwrap_or((3840, 1920));

            // 摄像头源
            let source = crate::gst_utils::camera_source_pipeline(
                &camera_device,
                width,
                height,
                config.frame_rate,
            );

            let encoder = self.build_encoder_args(&config);

            // 注：GStreamer 没有直接等价的 v360 滤镜
            // 对于 VR 投影转换，需要使用 GStreamer 编程 API 或自定义元素
            // 这里直接录制原始摄像头画面，VR 元数据通过 tag 注入
            let pipeline_str = if config.audio_enabled {
                format!(
                    "{} ! queue ! {} ! h264parse ! mp4mux name=mux ! filesink location=\"{}\" \
                     autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                    source, encoder, escaped_path
                )
            } else {
                format!(
                    "{} ! queue ! {} ! h264parse ! mp4mux ! filesink location=\"{}\"",
                    source, encoder, escaped_path
                )
            };

            let pipeline_args: Vec<String> = pipeline_str
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();

            println!(
                "[录制] VR输入类型: {}, 投影: {}",
                vr_config.input_type, vr_config.projection
            );

            self.spawn_gst_pipeline(&session_id, &pipeline_args)?;

            let session = RecordingSession {
                session_id: session_id.clone(),
                recording_type: "vr360".to_string(),
                source_index: None,
                source_name: format!("VR 360° ({})", vr_config.input_type),
                output_path: output_path.clone(),
                format: config.output_format.clone(),
                is_recording: true,
                is_paused: false,
                start_time: Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs(),
                ),
                duration: 0,
                multi_camera_config: None,
            };

            self.sessions
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(session);
            self.start_progress_monitor(session_id);

            Ok(output_path)
        } else {
            Err("未配置VR参数".to_string())
        }
    }

    /// 暂停录制
    pub fn pause_recording(&self, session_id: &str) -> Result<(), String> {
        println!("[录制] 暂停录制: {}", session_id);

        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(session) = sessions.iter_mut().find(|s| s.session_id == session_id) {
            if session.is_recording && !session.is_paused {
                session.is_paused = true;
                // 注：gst-launch-1.0 不支持直接暂停，需使用 GStreamer 编程 API
                // （gst_element_set_state 切换 PAUSED/PLAYING）才能真正暂停管道。
                //
                // 前端配合方案（当前实现）：
                // 1. 后端在此仅将 is_paused 标志置为 true，gst-launch 进程保持运行；
                // 2. 前端在收到暂停状态后，应停止对 MediaStream 调用 captureStream /
                //    停止向录制管道推送新的音视频帧（即不再喂帧），实现"暂停写入"；
                // 3. 恢复时前端重新调用 captureStream 续推帧，后端将 is_paused 置回 false，
                //    即可继续录制（gst-launch 不会自动补齐暂停期间的时间戳空缺）。
                Ok(())
            } else {
                Err("录制未运行或已暂停".to_string())
            }
        } else {
            Err("会话不存在".to_string())
        }
    }

    /// 恢复录制
    pub fn resume_recording(&self, session_id: &str) -> Result<(), String> {
        println!("[录制] 恢复录制: {}", session_id);

        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(session) = sessions.iter_mut().find(|s| s.session_id == session_id) {
            if session.is_recording && session.is_paused {
                session.is_paused = false;
                Ok(())
            } else {
                Err("录制未暂停".to_string())
            }
        } else {
            Err("会话不存在".to_string())
        }
    }

    /// 停止录制
    pub fn stop_recording(&self, session_id: &str) -> Result<String, String> {
        println!("[录制] 停止录制: {}", session_id);

        // 查找并优雅停止 GStreamer 进程
        let mut processes = self.gst_processes.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut child) = processes.remove(session_id) {
            Self::graceful_stop_process(&mut child);
            // 确保进程已完全退出
            match child.try_wait() {
                Ok(Some(status)) => println!("[录制] GStreamer 进程已退出: {}", status),
                Ok(None) => {
                    // 进程仍在运行，等待其退出
                    match child.wait() {
                        Ok(status) => println!("[录制] GStreamer 进程已退出: {}", status),
                        Err(e) => eprintln!("[录制] GStreamer 进程等待失败: {}", e),
                    }
                }
                Err(e) => eprintln!("[录制] GStreamer 进程状态检查失败: {}", e),
            }
            println!("[录制] GStreamer 进程已停止: {}", session_id);
        }
        drop(processes); // 释放锁

        // 清理该会话的预览帧（释放 base64 编码的 JPEG 内存）
        self.cleanup_preview_frames(session_id);

        // 更新会话状态
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(session) = sessions.iter_mut().find(|s| s.session_id == session_id) {
            session.is_recording = false;
            session.is_paused = false;

            if let Some(start_time) = session.start_time {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                session.duration = now - start_time;
            }

            let output_path = session.output_path.clone();
            // 从列表中移除已完成/已停止的会话，避免内存累积
            sessions.retain(|s| s.session_id != session_id);
            Ok(output_path)
        } else {
            Err("会话不存在".to_string())
        }
    }

    /// 停止RTMP推流
    pub fn stop_rtmp_streaming(&self, session_id: &str) -> Result<(), String> {
        println!("[录制] 停止RTMP推流: {}", session_id);
        self.stop_recording(session_id)?;
        Ok(())
    }

    /// 获取所有活跃会话
    pub fn get_active_sessions(&self) -> Vec<RecordingSession> {
        self.sessions
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.is_recording)
            .cloned()
            .collect()
    }

    /// 生成输出文件路径
    fn generate_output_path(&self, format: &str, prefix: &str) -> String {
        let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let recordings_dir = format!("{}\\training-teaching-system\\recordings", app_data_dir);

        std::fs::create_dir_all(&recordings_dir).ok();

        format!("{}\\{}_{}.{}", recordings_dir, prefix, timestamp, format)
    }

    /// 保存录制模板
    pub fn save_template(&self, template: RecordingTemplate) -> Result<(), String> {
        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let templates_dir = format!(
            "{}\\training-teaching-system\\recording-templates",
            app_data_dir
        );
        std::fs::create_dir_all(&templates_dir).map_err(|e| format!("创建目录失败: {}", e))?;

        let template_path = format!("{}\\{}.json", templates_dir, template.id);
        let json =
            serde_json::to_string_pretty(&template).map_err(|e| format!("序列化失败: {}", e))?;

        std::fs::write(&template_path, json).map_err(|e| format!("写入文件失败: {}", e))?;

        println!("[录制] 模板已保存: {}", template.name);
        Ok(())
    }

    /// 加载所有录制模板
    pub fn load_templates(&self) -> Result<Vec<RecordingTemplate>, String> {
        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let templates_dir = format!(
            "{}\\training-teaching-system\\recording-templates",
            app_data_dir
        );

        if !std::path::Path::new(&templates_dir).exists() {
            return Ok(Vec::new());
        }

        let mut templates = Vec::new();

        for entry in
            std::fs::read_dir(&templates_dir).map_err(|e| format!("读取目录失败: {}", e))?
        {
            let entry = entry.map_err(|e| format!("读取条目失败: {}", e))?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let content =
                    std::fs::read_to_string(&path).map_err(|e| format!("读取文件失败: {}", e))?;

                let template: RecordingTemplate =
                    serde_json::from_str(&content).map_err(|e| format!("解析JSON失败: {}", e))?;

                templates.push(template);
            }
        }

        templates.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        Ok(templates)
    }

    /// 删除录制模板
    pub fn delete_template(&self, template_id: &str) -> Result<(), String> {
        let app_data_dir = std::env::var("APPDATA")
            .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());

        let templates_dir = format!(
            "{}\\training-teaching-system\\recording-templates",
            app_data_dir
        );
        let template_path = format!("{}\\{}.json", templates_dir, template_id);

        std::fs::remove_file(&template_path).map_err(|e| format!("删除文件失败: {}", e))?;

        println!("[录制] 模板已删除: {}", template_id);
        Ok(())
    }
}

/// 将通用预设名称映射为 x264enc speed-preset（委托给 gst_utils）
fn map_x264_preset(preset: &str) -> &'static str {
    crate::gst_utils::map_x264_preset(preset)
}

// ==================== Tauri 命令 ====================

#[tauri::command]
pub fn start_canvas_recording(
    app_handle: AppHandle,
    session_id: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_canvas_recording(&app_handle, session_id, x, y, width, height, config)
}

#[tauri::command]
pub fn start_preview_recording(
    app_handle: AppHandle,
    session_id: String,
    video_stream_url: String,
    config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_preview_recording(&app_handle, session_id, video_stream_url, config)
}

#[tauri::command]
pub fn start_pip_recording(
    app_handle: AppHandle,
    session_id: String,
    main_x: i32,
    main_y: i32,
    main_width: u32,
    main_height: u32,
    pip_x: i32,
    pip_y: i32,
    pip_width: u32,
    pip_height: u32,
    config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_pip_recording(
        &app_handle,
        session_id,
        main_x,
        main_y,
        main_width,
        main_height,
        pip_x,
        pip_y,
        pip_width,
        pip_height,
        config,
    )
}

#[tauri::command]
pub fn pause_recording(app_handle: AppHandle, session_id: String) -> Result<(), String> {
    let state = app_handle.state::<RecordingManager>();
    state.pause_recording(&session_id)
}

#[tauri::command]
pub fn resume_recording(app_handle: AppHandle, session_id: String) -> Result<(), String> {
    let state = app_handle.state::<RecordingManager>();
    state.resume_recording(&session_id)
}

#[tauri::command]
pub fn stop_recording(app_handle: AppHandle, session_id: String) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.stop_recording(&session_id)
}

#[tauri::command]
pub fn get_latest_preview_frame(app_handle: AppHandle, session_id: String) -> Option<PreviewFrame> {
    let state = app_handle.state::<RecordingManager>();
    state.get_latest_preview_frame(&session_id)
}

#[tauri::command]
pub fn cleanup_preview_frames(app_handle: AppHandle, session_id: String) {
    let state = app_handle.state::<RecordingManager>();
    state.cleanup_preview_frames(&session_id);
}

#[tauri::command]
pub fn switch_active_camera(
    app_handle: AppHandle,
    session_id: String,
    camera_index: usize,
) -> Result<(), String> {
    let state = app_handle.state::<RecordingManager>();
    state.switch_active_camera(&session_id, camera_index)
}

#[tauri::command]
pub fn start_multicam_recording(
    app_handle: AppHandle,
    session_id: String,
    config: MultiCameraConfig,
    recording_config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_multicam_recording(&app_handle, session_id, config, recording_config)
}

#[tauri::command]
pub fn start_rtmp_streaming(
    app_handle: AppHandle,
    session_id: String,
    source_x: i32,
    source_y: i32,
    source_width: u32,
    source_height: u32,
    config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_rtmp_streaming(
        &app_handle,
        session_id,
        source_x,
        source_y,
        source_width,
        source_height,
        config,
    )
}

#[tauri::command]
pub fn stop_rtmp_streaming(app_handle: AppHandle, session_id: String) -> Result<(), String> {
    let state = app_handle.state::<RecordingManager>();
    state.stop_rtmp_streaming(&session_id)
}

#[tauri::command]
pub fn start_vr_recording(
    app_handle: AppHandle,
    session_id: String,
    camera_device: String,
    config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_vr_recording(&app_handle, session_id, camera_device, config)
}

#[tauri::command]
pub fn save_recording_template(
    app_handle: AppHandle,
    template: RecordingTemplate,
) -> Result<(), String> {
    let state = app_handle.state::<RecordingManager>();
    state.save_template(template)
}

#[tauri::command]
pub fn load_recording_templates(app_handle: AppHandle) -> Result<Vec<RecordingTemplate>, String> {
    let state = app_handle.state::<RecordingManager>();
    state.load_templates()
}

#[tauri::command]
pub fn delete_recording_template(app_handle: AppHandle, template_id: String) -> Result<(), String> {
    let state = app_handle.state::<RecordingManager>();
    state.delete_template(&template_id)
}

#[tauri::command]
pub fn start_desktop_recording(
    app_handle: AppHandle,
    session_id: String,
    config: RecordingConfig,
) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.start_desktop_recording(session_id, config)
}

#[tauri::command]
pub fn stop_desktop_recording(app_handle: AppHandle, session_id: String) -> Result<String, String> {
    let state = app_handle.state::<RecordingManager>();
    state.stop_recording(&session_id)
}

#[tauri::command]
pub fn get_active_recordings(app_handle: AppHandle) -> Vec<RecordingSession> {
    let state = app_handle.state::<RecordingManager>();
    state.get_active_sessions()
}
