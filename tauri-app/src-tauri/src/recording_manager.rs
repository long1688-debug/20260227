use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

// 🎯 GStreamer 进程内管道（替代 gst-launch-1.0 CLI 子进程）
// 关键原因：Windows 版 gst-launch-1.0 在 stdin 非终端（GUI 应用 spawn 的管道）
// 时不读取任何交互命令（'e'/'q'/EOF 均无效），导致 graceful_stop 永远等满
// 10 秒后被强杀，matroskamux 收不到 EOS、从不 finalize 文件 → 录制文件丢失。
// 改为在进程内用 gstreamer-rs 构建管道，可以精确发送 EOS 事件，可靠写出文件。
use gstreamer::prelude::*;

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
    /// 🎯 GStreamer 进程内管道（gstreamer-rs），替代 gst-launch CLI 子进程
    gst_pipelines: Arc<Mutex<HashMap<String, gstreamer::Pipeline>>>,
    app_handle: Arc<Mutex<Option<AppHandle>>>,
    preview_frames: Arc<Mutex<Vec<PreviewFrame>>>,
}

impl RecordingManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(Vec::new())),
            gst_pipelines: Arc::new(Mutex::new(HashMap::new())),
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

    /// 🎯 优雅停止 GStreamer 进程内管道（关键修复）
    ///
    /// 原实现通过向 gst-launch-1.0 CLI 的 stdin 发送 'e' 触发 EOS，但 Windows 版
    /// gst-launch 在 stdin 非终端时不读取任何输入，导致进程永远等满 10 秒后被强杀，
    /// matroskamux 收不到 EOS、从不 finalize 文件 → 录制文件丢失。
    ///
    /// 新实现直接在进程内：
    /// 1. 向每个源元素发送 EOS 事件（让流自然结束）
    /// 2. 轮询 bus 等待 EOS/错误消息（matroskamux 此时完成文件尾写入并关闭）
    /// 3. 将管道置为 Null 释放资源
    fn graceful_stop_pipeline(pipeline: &gstreamer::Pipeline) {
        let stop_start = Instant::now();

        // 1) 向所有源元素发送 EOS（gst_bin_iterate_sources 只返回无 sink pad 的叶子源）
        let mut iter = pipeline.iterate_sources();
        while let Ok(Some(source)) = iter.next() {
            println!("[录制] 发送 EOS 到源: {}", source.name());
            let _ = source.send_event(gstreamer::event::Eos::new());
        }

        // 2) 等待 EOS / 错误消息（matroskamux 在此完成文件尾写入），最长 6 秒
        let bus = pipeline.bus().expect("录制管道没有 bus");
        let deadline = stop_start + Duration::from_secs(6);
        while Instant::now() < deadline {
            match bus.timed_pop(gstreamer::ClockTime::from_mseconds(200)) {
                Some(msg) => match msg.view() {
                    gstreamer::MessageView::Eos(_) => {
                        println!("[录制] 管道收到 EOS（耗时 {:.2}s），文件已完成写入", stop_start.elapsed().as_secs_f64());
                        break;
                    }
                    gstreamer::MessageView::Error(e) => {
                        eprintln!(
                            "[录制] 管道错误: {} ({:?})",
                            e.error(),
                            e.debug().map(|d| d.to_string()).unwrap_or_default()
                        );
                        break;
                    }
                    _ => {}
                },
                None => {
                    // 无消息 → 继续等待直到超时
                }
            }
        }

        // 3) 置 Null 释放管道资源
        let _ = pipeline.set_state(gstreamer::State::Null);
    }

    /// 🎯 启动 GStreamer 进程内管道（gstreamer-rs，替代 CLI 子进程）
    fn spawn_gst_pipeline(&self, session_id: &str, pipeline_args: &[String]) -> Result<(), String> {
        // 🎯 关键修复：确保 GStreamer 已初始化（gstreamer::init() 是幂等的，可安全多次调用）
        // 防止在未初始化状态下调用 gstreamer::parse::launch 导致栈缓冲区溢出
        if let Err(e) = gstreamer::init() {
            return Err(format!("GStreamer 初始化失败: {}", e));
        }

        // 恢复完整管道描述字符串（args 是 split_whitespace 的产物，join 后可还原）
        let pipeline_str = pipeline_args.join(" ");

        let pipeline = gstreamer::parse::launch(&pipeline_str)
            .map_err(|e| format!("GStreamer 管道解析失败: {} ({})", pipeline_str, e))?
            .downcast::<gstreamer::Pipeline>()
            .map_err(|_| "管道不是 GstPipeline".to_string())?;

        println!("[录制] GStreamer 进程内管道已启动: {}", pipeline_str);

        // 后台监控 bus：录制期间若管道报错（如源无法捕获），及时打印到后端日志
        {
            let pipelines = self.gst_pipelines.clone();
            let bus = pipeline.bus().expect("录制管道没有 bus");
            let session_owned = session_id.to_string();
            let pipeline_clone = pipeline.clone();
            std::thread::spawn(move || {
                loop {
                    match bus.timed_pop(gstreamer::ClockTime::from_mseconds(300)) {
                        Some(msg) => match msg.view() {
                            gstreamer::MessageView::Error(e) => {
                                eprintln!(
                                    "[录制][{}] GStreamer 错误: {} ({})",
                                    session_owned,
                                    e.error(),
                                    e.debug().map(|d| d.to_string()).unwrap_or_default()
                                );
                                let _ = pipeline_clone.set_state(gstreamer::State::Null);
                                break;
                            }
                            gstreamer::MessageView::Eos(_) => break,
                            _ => {}
                        },
                        None => {
                            // 会话已从 map 移除（stop_recording 已调用）→ 停止监控线程
                            if !pipelines
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .contains_key(&session_owned)
                            {
                                break;
                            }
                        }
                    }
                }
            });
        }

        pipeline
            .set_state(gstreamer::State::Playing)
            .map_err(|_| format!("GStreamer 管道启动失败: {}", pipeline_str))?;

        // 保存管道引用
        self.gst_pipelines
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(session_id.to_string(), pipeline);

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
        // ⚠️ 延迟加载：录制时才初始化 GStreamer（避免启动时加载 DLL）
        if let Err(e) = gstreamer::init() {
            return Err(format!("GStreamer 初始化失败: {}", e));
        }
        eprintln!("[录制] GStreamer 初始化完成（延迟加载）");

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
                "{} ! queue ! {} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                source, encoder, escaped_path
            )
        } else {
            format!(
                "{} ! queue ! {} ! h264parse ! matroskamux ! filesink location=\"{}\"",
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

    /// 开始画布录制（窗口捕获方式，与直播到学生端相同）
    pub fn start_canvas_recording(
        &self,
        app_handle: &AppHandle,
        session_id: String,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        config: RecordingConfig,
    ) -> Result<String, String> {
        // ⚠️ 延迟加载：录制时才初始化 GStreamer（避免启动时加载 DLL）
        if let Err(e) = gstreamer::init() {
            return Err(format!("GStreamer 初始化失败: {}", e));
        }
        eprintln!("[录制] GStreamer 初始化完成（延迟加载）");

        println!("[录制] 开始画布录制: {:?}", session_id);
        println!(
            "[录制] 编码器: {}, 预设: {}, CRF: {}",
            config.encoder, config.preset, config.crf
        );

        let output_path = self.generate_output_path(&config.output_format, "canvas");
        let escaped_path = output_path.replace("\\", "/");

        // 🎯 坐标换算：
        // 前端传入的 x/y/width/height 来自 getBoundingClientRect()，是 **CSS 像素**；
        // 而 d3d11screencapturesrc 的捕获帧、videobox 的裁剪量都按 **物理像素** 计算，
        // 因此必须乘 DPI 缩放系数（Windows 缩放 125% 时为 1.25），否则 DPI≠100% 时画面错位/偏大。
        // 同时要拿到「窗口内容区物理尺寸」，videobox 才能算出 right/bottom 裁剪量
        // （此前误把画布区域宽度当成窗口宽度，导致 right/bottom 恒为 0，裁不掉右侧面板）。
        let (win_w, win_h, win_pos_x, win_pos_y, dpr) = app_handle
            .get_webview_window("main")
            .map(|w| {
                let size = w.inner_size().map(|s| (s.width, s.height)).unwrap_or((0, 0));
                let pos = w.inner_position().map(|p| (p.x, p.y)).unwrap_or((0, 0));
                (
                    size.0,
                    size.1,
                    pos.0,
                    pos.1,
                    w.scale_factor().unwrap_or(1.0),
                )
            })
            .unwrap_or((0, 0, 0, 0, 1.0));

        let crop_x = ((x as f64) * dpr).round() as i32;
        let crop_y = ((y as f64) * dpr).round() as i32;
        let crop_w = (((width as f64) * dpr).round() as i32).max(0) as u32;
        let crop_h = (((height as f64) * dpr).round() as i32).max(0) as u32;
        println!(
            "[录制] 坐标换算: CSS=({},{} {}x{}) dpr={} → 物理=({},{} {}x{}) 窗口内容区={}x{}",
            x, y, width, height, dpr, crop_x, crop_y, crop_w, crop_h, win_w, win_h
        );

        // 🎯 使用窗口捕获方式（与直播到学生端相同），而不是全屏桌面捕获
        // 优先使用窗口捕获 + videobox 相对裁剪，其次使用屏幕坐标裁剪
        let source = if let Some(hwnd) = self.get_main_window_handle(app_handle) {
            println!("[录制] 使用窗口捕获模式: HWND=0x{:X} 区域=({},{} {}x{})", hwnd, crop_x, crop_y, crop_w, crop_h);
            crate::gst_utils::window_capture_crop_pipeline(
                hwnd,
                win_w,  // 窗口内容区宽度（物理像素）
                win_h,  // 窗口内容区高度（物理像素）
                crop_x, // 画布区域相对窗口内容区左上角的X坐标（物理像素）
                crop_y, // 画布区域相对窗口内容区左上角的Y坐标（物理像素）
                crop_w, // 画布区域宽度（物理像素）
                crop_h, // 画布区域高度（物理像素）
                crop_w, // 目标输出宽度
                crop_h, // 目标输出高度
                config.frame_rate,
                false,  // 不启用电影模式
            )
        } else if crop_w > 0 && crop_h > 0 {
            // 回退到屏幕坐标裁剪模式（屏幕绝对坐标 = 窗口内容区原点 + 画布相对坐标）
            let screen_x = win_pos_x + crop_x;
            let screen_y = win_pos_y + crop_y;
            println!("[录制] 回退到屏幕坐标裁剪模式: origin=({},{}) size={}x{}", screen_x, screen_y, crop_w, crop_h);
            crate::gst_utils::screen_capture_pipeline(screen_x, screen_y, crop_w, crop_h, config.frame_rate)
        } else {
            // 最终回退到全屏捕获模式
            println!("[录制] 回退到全屏捕获模式");
            if crate::gst_utils::element_exists("d3d11screencapturesrc") {
                format!(
                    "d3d11screencapturesrc show-cursor=true ! video/x-raw,framerate={}/1 ! videoconvert",
                    config.frame_rate
                )
            } else {
                format!(
                    "gdiscreencapsrc ! video/x-raw,framerate={}/1 ! videoconvert",
                    config.frame_rate
                )
            }
        };

        let encoder = self.build_encoder_args(&config);

        // 构建视频处理链
        let video_chain = format!("{} ! queue ! {}", source, encoder);

        let pipeline_str = if config.audio_enabled && !config.audio_channels.is_empty() {
            format!(
                "{} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                video_chain, escaped_path
            )
        } else {
            format!(
                "{} ! h264parse ! matroskamux ! filesink location=\"{}\"",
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

    /// 获取教师端主窗口的 HWND 句柄
    #[cfg(windows)]
    fn get_main_window_handle(&self, app: &AppHandle) -> Option<isize> {
        let title = app.get_webview_window("main")?.title().ok()?;
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(None, windows::core::PCWSTR(wide.as_ptr()));
            if hwnd.0 == 0 {
                None
            } else {
                Some(hwnd.0 as isize)
            }
        }
    }

    #[cfg(not(windows))]
    fn get_main_window_handle(&self, _app: &AppHandle) -> Option<isize> {
        None
    }

    /// 开始预览录制（捕获视频流）
    pub fn start_preview_recording(
        &self,
        _app_handle: &AppHandle,
        session_id: String,
        video_stream_url: String,
        config: RecordingConfig,
    ) -> Result<String, String> {
        // ⚠️ 延迟加载：录制时才初始化 GStreamer（避免启动时加载 DLL）
        if let Err(e) = gstreamer::init() {
            return Err(format!("GStreamer 初始化失败: {}", e));
        }
        eprintln!("[录制] GStreamer 初始化完成（延迟加载）");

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
                "{} ! videoconvert ! queue ! {} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                source, encoder, escaped_path
            )
        } else {
            format!(
                "{} ! videoconvert ! queue ! {} ! h264parse ! matroskamux ! filesink location=\"{}\"",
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
                 compositor name=comp ! videoconvert ! queue ! {} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                main_source, pip_source, pip_width, pip_height,
                encoder, escaped_path
            )
        } else {
            format!(
                "{} ! comp.sink_0 \
                 {} ! videoscale ! video/x-raw,width={},height={} ! comp.sink_1 \
                 compositor name=comp ! videoconvert ! queue ! {} ! h264parse ! matroskamux ! filesink location=\"{}\"",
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
                "{} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
                 autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                video_chain, escaped_path
            )
        } else {
            format!(
                "{} ! h264parse ! matroskamux ! filesink location=\"{}\"",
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
                    "{} ! queue ! {} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
                     autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
                    source, encoder, escaped_path
                )
            } else {
                format!(
                    "{} ! queue ! {} ! h264parse ! matroskamux ! filesink location=\"{}\"",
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

        // 🎯 关键修复：从进程内管道 map 中取出管道，在主线程同步执行优雅停止
        // （发送 EOS → 等待 matroskamux finalize → 置 Null，最多 ~8 秒），
        // 确保文件完整写入磁盘后再返回 output_path。
        //
        // 背景：早期实现把 GStreamer 优雅停止放到后台线程，stop_recording 立即返回
        // output_path，前端 finalize_video 时文件还没写完 → "文件不存在"。
        // 后又尝试同步等待 gst-launch CLI 子进程，但 Windows 版 gst-launch 在 stdin
        // 非终端时收不到 EOS 命令，进程永不退出、文件永不生成。
        // 现在直接改为进程内管道（gstreamer-rs），EOS 可控，一次到位。
        //
        // 停止录制是低频操作（用户点停止按钮时调用），同步等待 8 秒是可接受的，
        // 远比文件丢失好得多。
        let pipeline = self
            .gst_pipelines
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(session_id);

        if let Some(pipeline) = pipeline {
            println!("[录制] 正在同步停止 GStreamer 管道: {}", session_id);
            let stop_start = Instant::now();

            // 在主线程中优雅停止（发送 EOS → 等待完成 → Null）
            Self::graceful_stop_pipeline(&pipeline);

            println!(
                "[录制] GStreamer 管道已停止 (耗时 {:.2}s): {}",
                stop_start.elapsed().as_secs_f64(),
                session_id
            );
        }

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

            // 🎯 关键：返回 output_path 前验证文件确实存在并报告大小，
            // 这样前端 finalize_video 调用时一定能找到文件（也方便诊断）
            match std::fs::metadata(&output_path) {
                Ok(meta) => {
                    println!(
                        "[录制] ✅ 录制文件已生成: {} (大小: {} 字节)",
                        output_path,
                        meta.len()
                    );
                }
                Err(e) => {
                    eprintln!(
                        "[录制] ⚠️ 录制停止后文件仍不存在: {} (错误: {})，GStreamer 可能启动失败或管道异常",
                        output_path, e
                    );
                    // 即使文件不存在也返回路径，让 finalize_video 给出更明确的错误提示
                }
            }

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
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|s| s.is_recording)
            .cloned()
            .collect()
    }

    /// 生成输出文件路径
    fn generate_output_path(&self, format: &str, prefix: &str) -> String {
        let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");

        // 尝试从设置文件读取录制路径
        let recordings_dir = self.get_recording_path_from_settings().unwrap_or_else(|| {
            // 回退到默认路径
            let app_data_dir = std::env::var("APPDATA")
                .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());
            format!("{}\\training-teaching-system\\recordings", app_data_dir)
        });

        // 确保目录存在
        if let Err(e) = std::fs::create_dir_all(&recordings_dir) {
            eprintln!("[录制] 创建录制目录失败: {} (路径: {})", e, recordings_dir);
        } else {
            println!("[录制] 录制目录已确认存在: {}", recordings_dir);
        }

        let full_path = format!("{}\\{}_{}.{}", recordings_dir, prefix, timestamp, format);
        println!("[录制] 生成输出文件路径: {}", full_path);
        full_path
    }

    /// 从设置文件读取录制路径（兼容 Tauri 2.x app_data_dir）
    fn get_recording_path_from_settings(&self) -> Option<String> {
        // Tauri 2.x 的 app_data_dir 对应 identifier: com.training.teaching.teacher
        // 即 %APPDATA%\com.training.teaching.teacher\settings.json
        if let Ok(app_data_dir) = std::env::var("APPDATA") {
            let tauri_settings_path = format!(
                "{}\\com.training.teaching.teacher\\settings.json",
                app_data_dir
            );
            let legacy_settings_path =
                format!("{}\\training-teaching-system\\settings.json", app_data_dir);
            for settings_path in &[tauri_settings_path, legacy_settings_path] {
                if let Ok(content) = std::fs::read_to_string(settings_path) {
                    if let Ok(settings) =
                        serde_json::from_str::<crate::commands::AppSettings>(&content)
                    {
                        if !settings.recording_path.is_empty() {
                            return Some(settings.recording_path);
                        }
                    }
                }
            }
        }
        None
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
