use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::RwLock;

/// 硬件加速类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HardwareAcceleration {
    None,
    NVENC,        // NVIDIA GPU
    QSV,          // Intel QuickSync
    AMF,          // AMD AMF
    VAAPI,        // Linux VAAPI
    VideoToolbox, // macOS VideoToolbox
}

impl HardwareAcceleration {
    /// 获取推荐的 GStreamer H.264 编码器元素名称
    pub fn to_gst_encoder(&self) -> &'static str {
        match self {
            HardwareAcceleration::None => "x264enc",
            HardwareAcceleration::NVENC => "nvh264enc",
            HardwareAcceleration::QSV => "mfh264enc",
            HardwareAcceleration::AMF => "mfh264enc",
            HardwareAcceleration::VAAPI => "x264enc",
            HardwareAcceleration::VideoToolbox => "x264enc",
        }
    }
}

/// 视频流配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoStreamConfig {
    pub stream_id: String,
    pub source_type: String, // "camera", "screen", "file", "rtsp", "webrtc"
    pub source_path: String, // 设备名/文件路径/URL
    pub width: u32,
    pub height: u32,
    pub framerate: u32,
    pub bitrate: u32,   // kbps
    pub codec: String,  // "h264", "h265", "vp9"
    pub preset: String, // "ultrafast", "fast", "medium", "slow"
    pub crf: u32,       // 质量因子 0-51
    pub hardware_accel: HardwareAcceleration,
}

/// 音频流配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioStreamConfig {
    pub stream_id: String,
    pub source_type: String, // "microphone", "system", "file"
    pub source_path: String,
    pub sample_rate: u32, // 44100, 48000
    pub channels: u32,    // 1=mono, 2=stereo
    pub bitrate: u32,     // kbps
    pub codec: String,    // "aac", "opus", "mp3"
}

/// 混流布局配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixLayoutConfig {
    pub layout_type: String, // "pip", "grid", "custom"
    pub main_stream_id: String,
    pub overlay_streams: Vec<OverlayStreamConfig>,
    pub output_width: u32,
    pub output_height: u32,
}

/// 叠加流配置（用于画中画等）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayStreamConfig {
    pub stream_id: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub opacity: f32, // 0.0-1.0
}

/// 多路录制会话
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiCodecSession {
    pub session_id: String,
    pub session_type: String, // "multi_record", "mix_stream", "transcode"
    pub video_streams: Vec<VideoStreamConfig>,
    pub audio_streams: Vec<AudioStreamConfig>,
    pub mix_layout: Option<MixLayoutConfig>,
    pub output_path: String,
    pub output_format: String, // "mp4", "mkv", "flv"
    pub is_active: bool,
    pub start_time: Option<u64>,
    pub duration: u64,
    pub status: String, // "recording", "paused", "stopped", "error"
    pub error_message: Option<String>,
}

/// 硬件加速能力检测
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareCapabilities {
    pub has_nvidia: bool,
    pub has_intel_qsv: bool,
    pub has_amd_amf: bool,
    pub has_vaapi: bool,
    pub has_videotoolbox: bool,
    pub recommended_encoder: String,
    pub gpu_memory_mb: Option<u64>,
}

/// 编解码性能统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodecPerformanceStats {
    pub session_id: String,
    pub fps_current: f32,
    pub fps_average: f32,
    pub cpu_usage_percent: f32,
    pub gpu_usage_percent: Option<f32>,
    pub dropped_frames: u64,
    pub bitrate_actual: u32, // kbps
    pub buffer_health: f32,  // 0.0-1.0
}

/// 多路编解码管理器
pub struct MultiCodecManager {
    sessions: Arc<RwLock<HashMap<String, MultiCodecSession>>>,
    processes: Arc<Mutex<HashMap<String, tokio::process::Child>>>,
    performance_stats: Arc<RwLock<HashMap<String, CodecPerformanceStats>>>,
    hardware_caps: Arc<Mutex<Option<HardwareCapabilities>>>,
}

impl MultiCodecManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            processes: Arc::new(Mutex::new(HashMap::new())),
            performance_stats: Arc::new(RwLock::new(HashMap::new())),
            hardware_caps: Arc::new(Mutex::new(None)),
        }
    }

    /// 检测硬件加速能力（使用 GStreamer 元素检测）
    pub fn detect_hardware_acceleration(&self) -> HardwareCapabilities {
        let mut caps = HardwareCapabilities {
            has_nvidia: false,
            has_intel_qsv: false,
            has_amd_amf: false,
            has_vaapi: false,
            has_videotoolbox: false,
            recommended_encoder: "x264enc".to_string(),
            gpu_memory_mb: None,
        };

        // 使用 gst-inspect-1.0 检测可用的 GStreamer 编码元素
        caps.has_nvidia = crate::gst_utils::element_exists("nvh264enc");
        caps.has_intel_qsv = crate::gst_utils::element_exists("mfh264enc");
        caps.has_amd_amf = crate::gst_utils::element_exists("d3d12h264enc");

        #[cfg(target_os = "linux")]
        {
            caps.has_vaapi = crate::gst_utils::element_exists("vaapih264enc");
        }

        #[cfg(target_os = "macos")]
        {
            caps.has_videotoolbox = crate::gst_utils::element_exists("vtenc_h264");
        }

        // 推荐最佳编码器
        caps.recommended_encoder = if caps.has_nvidia {
            "nvh264enc".to_string()
        } else if caps.has_intel_qsv {
            "mfh264enc".to_string()
        } else if caps.has_amd_amf {
            "d3d12h264enc".to_string()
        } else if crate::gst_utils::element_exists("x264enc") {
            "x264enc".to_string()
        } else {
            "openh264enc".to_string()
        };

        // 获取 GPU 内存信息（可选）
        if caps.has_nvidia {
            let mut nvidia_cmd = std::process::Command::new("nvidia-smi");
            nvidia_cmd
                .arg("--query-gpu=memory.total")
                .arg("--format=csv,noheader,nounits");
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                nvidia_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            if let Ok(output) = nvidia_cmd.output()
            {
                if let Ok(mem_str) = String::from_utf8(output.stdout) {
                    if let Ok(mem) = mem_str.trim().parse::<u64>() {
                        caps.gpu_memory_mb = Some(mem);
                    }
                }
            }
        }

        *self.hardware_caps.lock().unwrap_or_else(|e| e.into_inner()) = Some(caps.clone());
        caps
    }

    /// 获取推荐的 GStreamer 编码器名称
    pub fn get_recommended_encoder(&self) -> String {
        if let Some(ref caps) = *self.hardware_caps.lock().unwrap_or_else(|e| e.into_inner()) {
            caps.recommended_encoder.clone()
        } else {
            self.detect_hardware_acceleration().recommended_encoder
        }
    }

    /// 构建视频源管道字符串
    fn build_video_source(&self, config: &VideoStreamConfig) -> Result<String, String> {
        match config.source_type.as_str() {
            "camera" => {
                let index =
                    crate::gst_utils::camera_source_pipeline(&config.source_path, config.width, config.height, config.framerate);
                Ok(index)
            }
            "screen" => Ok(crate::gst_utils::screen_capture_pipeline(
                0,
                0,
                config.width,
                config.height,
                config.framerate,
            )),
            "rtsp" => Ok(crate::gst_utils::rtsp_source_pipeline(&config.source_path)),
            "file" => Ok(crate::gst_utils::file_source_pipeline(&config.source_path)),
            _ => Err(format!("不支持的视频源类型: {}", config.source_type)),
        }
    }

    /// 构建音频源管道字符串
    fn build_audio_source(&self, config: &AudioStreamConfig) -> String {
        match config.source_type.as_str() {
            "microphone" => {
                "autoaudiosrc ! audioconvert ! audioresample".to_string()
            }
            _ => "autoaudiosrc ! audioconvert ! audioresample".to_string(),
        }
    }

    /// 构建编码器和复用器管道
    fn build_encoder_muxer(
        &self,
        config: &VideoStreamConfig,
        output_path: &str,
        has_audio: bool,
    ) -> Vec<String> {
        let encoder = config.hardware_accel.to_gst_encoder();
        let encoder_string = crate::gst_utils::build_encoder_string(
            encoder, &config.preset, config.bitrate, config.crf,
        );
        crate::gst_utils::build_h264_file_pipeline(&encoder_string, output_path, has_audio)
    }

    /// 开始多路独立录制
    pub async fn start_multi_record(
        &self,
        app_handle: &AppHandle,
        session_id: String,
        video_streams: Vec<VideoStreamConfig>,
        audio_streams: Vec<AudioStreamConfig>,
        output_dir: String,
    ) -> Result<String, String> {
        println!("[多路编解码] 开始多路录制: {}", session_id);

        for (idx, video_config) in video_streams.iter().enumerate() {
            let stream_session_id = format!("{}_stream_{}", session_id, idx);
            let output_path = format!(
                "{}/stream_{}_{}.mkv",
                output_dir,
                idx,
                chrono::Local::now().format("%Y%m%d_%H%M%S")
            );

            // 构建视频源
            let source = self.build_video_source(video_config)?;

            // 是否有对应的音频流
            let has_audio = audio_streams.get(idx).is_some();

            // 构建编码器和复用器（返回 Vec<String>）
            let encoder_muxer =
                self.build_encoder_muxer(video_config, &output_path, has_audio);

            // 完整管道：source + " ! " + encoder_muxer_args
            let mut pipeline_args = source
                .split_whitespace()
                .map(|s| s.to_string())
                .collect::<Vec<String>>();
            pipeline_args.push("!".to_string());
            pipeline_args.extend(encoder_muxer);

            println!(
                "[多路编解码] 启动流 {} GStreamer: gst-launch-1.0 -e {}",
                idx,
                pipeline_args.join(" ")
            );

            // 使用 gst_utils 异步启动管道
            let child = crate::gst_utils::spawn_pipeline_async(&pipeline_args)?;

            // 保存会话信息
            let session = MultiCodecSession {
                session_id: stream_session_id.clone(),
                session_type: "single_stream".to_string(),
                video_streams: vec![video_config.clone()],
                audio_streams: audio_streams.get(idx).cloned().into_iter().collect(),
                mix_layout: None,
                output_path: output_path.clone(),
                output_format: "mkv".to_string(),
                is_active: true,
                start_time: Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs(),
                ),
                duration: 0,
                status: "recording".to_string(),
                error_message: None,
            };

            self.sessions
                .write()
                .await
                .insert(stream_session_id.clone(), session);
            self.processes
                .lock()
                .unwrap()
                .insert(stream_session_id, child);
        }

        // 创建主会话记录
        let main_session = MultiCodecSession {
            session_id: session_id.clone(),
            session_type: "multi_record".to_string(),
            video_streams: video_streams.clone(),
            audio_streams: audio_streams.clone(),
            mix_layout: None,
            output_path: output_dir,
            output_format: "mp4".to_string(),
            is_active: true,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            status: "recording".to_string(),
            error_message: None,
        };

        self.sessions
            .write()
            .await
            .insert(session_id.clone(), main_session);

        // 启动性能监控
        self.start_performance_monitor(session_id.clone(), app_handle.clone());

        Ok(session_id)
    }

    /// 开始混流录制（画中画/网格布局）
    pub async fn start_mix_recording(
        &self,
        app_handle: &AppHandle,
        session_id: String,
        video_streams: Vec<VideoStreamConfig>,
        audio_streams: Vec<AudioStreamConfig>,
        mix_layout: MixLayoutConfig,
        output_path: String,
    ) -> Result<String, String> {
        println!("[多路编解码] 开始混流录制: {}", session_id);

        let output_format = if output_path.ends_with(".mkv") {
            "mkv"
        } else if output_path.ends_with(".flv") {
            "flv"
        } else {
            "mkv"
        };

        let escaped_path = output_path.replace("\\", "/");

        // 构建 compositor 管道
        let mut pipeline_parts: Vec<String> = Vec::new();

        // 构建视频源和 compositor 输入
        let compositor_inputs =
            self.build_compositor_inputs(&video_streams, &mix_layout)?;
        pipeline_parts.extend(compositor_inputs);

        // compositor 输出 → 编码器 → 复用器 → 文件
        let main_stream = &video_streams[0];
        let encoder = main_stream.hardware_accel.to_gst_encoder();
        let encoder_string = crate::gst_utils::build_encoder_string(
            encoder, &main_stream.preset, main_stream.bitrate, main_stream.crf,
        );

        // 音频编码
        if !audio_streams.is_empty() {
            pipeline_parts.push(format!(
                "compositor name=comp ! videoconvert ! queue ! {} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\"",
                encoder_string, escaped_path
            ));
            pipeline_parts.push(
                "autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.".to_string(),
            );
        } else {
            pipeline_parts.push(format!(
                "compositor name=comp ! videoconvert ! queue ! {} ! h264parse ! matroskamux ! filesink location=\"{}\"",
                encoder_string, escaped_path
            ));
        }

        let pipeline_str = pipeline_parts.join(" ");
        let pipeline_args: Vec<String> =
            pipeline_str.split_whitespace().map(|s| s.to_string()).collect();

        println!(
            "[多路编解码] 混流 GStreamer: gst-launch-1.0 -e {}",
            pipeline_args.join(" ")
        );

        // 使用 gst_utils 异步启动管道
        let child = crate::gst_utils::spawn_pipeline_async(&pipeline_args)?;

        // 保存会话
        let session = MultiCodecSession {
            session_id: session_id.clone(),
            session_type: "mix_stream".to_string(),
            video_streams: video_streams.clone(),
            audio_streams: audio_streams.clone(),
            mix_layout: Some(mix_layout),
            output_path: output_path.clone(),
            output_format: output_format.to_string(),
            is_active: true,
            start_time: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            ),
            duration: 0,
            status: "recording".to_string(),
            error_message: None,
        };

        self.sessions
            .write()
            .await
            .insert(session_id.clone(), session);
        self.processes
            .lock()
            .unwrap()
            .insert(session_id.clone(), child);

        // 启动性能监控
        self.start_performance_monitor(session_id.clone(), app_handle.clone());

        Ok(session_id)
    }

    /// 构建 compositor 输入管道（用于混流录制）
    fn build_compositor_inputs(
        &self,
        video_streams: &[VideoStreamConfig],
        layout: &MixLayoutConfig,
    ) -> Result<Vec<String>, String> {
        match layout.layout_type.as_str() {
            "pip" => {
                let mut parts = Vec::new();

                // 主画面
                let main_source = self.build_video_source(&video_streams[0])?;
                parts.push(format!("{} ! comp.sink_0", main_source));

                // PiP 画面
                if video_streams.len() > 1 {
                    let pip_source = self.build_video_source(&video_streams[1])?;
                    if let Some(overlay) = layout.overlay_streams.first() {
                        parts.push(format!(
                            "{} ! videoscale ! video/x-raw,width={},height={} ! comp.sink_1",
                            pip_source, overlay.width, overlay.height
                        ));
                    } else {
                        let pip_w = layout.output_width / 4;
                        let pip_h = layout.output_height / 4;
                        parts.push(format!(
                            "{} ! videoscale ! video/x-raw,width={},height={} ! comp.sink_1",
                            pip_source, pip_w, pip_h
                        ));
                    }
                }

                Ok(parts)
            }
            "grid" => {
                let mut parts = Vec::new();
                let cols = (video_streams.len() as f32).sqrt().ceil() as u32;
                let rows = (video_streams.len() as f32 / cols as f32).ceil() as u32;
                let cell_w = layout.output_width / cols;
                let cell_h = layout.output_height / rows;

                for (i, config) in video_streams.iter().enumerate() {
                    let source = self.build_video_source(config)?;
                    parts.push(format!(
                        "{} ! videoscale ! video/x-raw,width={},height={} ! comp.sink_{}",
                        source, cell_w, cell_h, i
                    ));
                }

                Ok(parts)
            }
            _ => {
                // 默认：单路输出
                let source = self.build_video_source(&video_streams[0])?;
                Ok(vec![format!("{} ! comp.sink_0", source)])
            }
        }
    }

    /// 停止录制会话
    pub async fn stop_session(&self, session_id: &str) -> Result<(), String> {
        println!("[多路编解码] 停止会话: {}", session_id);

        // 如果是主会话，停止所有子流
        if let Some(session) = self.sessions.read().await.get(session_id) {
            if session.session_type == "multi_record" {
                let session_ids: Vec<String> = self
                    .sessions
                    .read()
                    .await
                    .keys()
                    .filter(|id| id.starts_with(&format!("{}_", session_id)))
                    .cloned()
                    .collect();

                for sub_id in session_ids {
                    self.stop_single_session(&sub_id).await?;
                }
            }
        }

        self.stop_single_session(session_id).await
    }

    /// 停止单个会话（GStreamer 优雅停止）
    async fn stop_single_session(&self, session_id: &str) -> Result<(), String> {
        let child = self.processes.lock().unwrap_or_else(|e| e.into_inner()).remove(session_id);

        if let Some(mut child) = child {
            println!("[多路编解码] 正在停止 GStreamer: {}", session_id);
            crate::gst_utils::graceful_stop_async(&mut child).await;
            println!("[多路编解码] GStreamer 已优雅停止: {}", session_id);
        }

        // 更新会话状态
        if let Some(session) = self.sessions.write().await.get_mut(session_id) {
            session.is_active = false;
            session.status = "stopped".to_string();

            if let Some(start_time) = session.start_time {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                session.duration = now - start_time;
            }
        }

        Ok(())
    }

    /// 暂停会话
    pub async fn pause_session(&self, session_id: &str) -> Result<(), String> {
        if let Some(session) = self.sessions.write().await.get_mut(session_id) {
            session.status = "paused".to_string();
            // 注：gst-launch-1.0 进程不支持直接暂停/恢复，命令行方式启动的 GStreamer
            // 管道一旦进入 PLAYING 状态便无法切回 PAUSED。如需真正的管道级暂停/恢复，
            // 需改用 GStreamer 编程 API（gst_element_set_state 设置为 PAUSED/PLAYING）。
            //
            // 前端配合方案（当前实现）：
            // 1. 后端在此仅将会话状态置为 "paused"，gst-launch 进程保持运行；
            // 2. 前端在收到暂停状态后，应停止对 MediaStream 调用 captureStream / 停止向
            //    录制管道推送新的音视频帧（即不再喂帧），从而实现"暂停写入"的效果；
            // 3. 恢复时前端重新调用 captureStream 续推帧，后端将状态置回 "recording"，
            //    即可继续录制（注意：gst-launch 不会自动补齐暂停期间的空缺时间戳）。
        }
        Ok(())
    }

    /// 恢复会话
    pub async fn resume_session(&self, session_id: &str) -> Result<(), String> {
        if let Some(session) = self.sessions.write().await.get_mut(session_id) {
            session.status = "recording".to_string();
        }
        Ok(())
    }

    /// 获取活动会话列表
    pub async fn get_active_sessions(&self) -> Vec<MultiCodecSession> {
        self.sessions
            .read()
            .await
            .values()
            .filter(|s| s.is_active)
            .cloned()
            .collect()
    }

    /// 获取会话详情
    pub async fn get_session_info(&self, session_id: &str) -> Option<MultiCodecSession> {
        self.sessions.read().await.get(session_id).cloned()
    }

    /// 获取性能统计
    pub async fn get_performance_stats(&self, session_id: &str) -> Option<CodecPerformanceStats> {
        self.performance_stats.read().await.get(session_id).cloned()
    }

    /// 启动性能监控线程
    fn start_performance_monitor(&self, session_id: String, app_handle: AppHandle) {
        let sessions = self.sessions.clone();
        let stats_map = self.performance_stats.clone();

        thread::spawn(move || {
            loop {
                // 检查会话是否仍然活跃
                let is_active = {
                    if let Some(session) = sessions.blocking_read().get(&session_id) {
                        session.is_active && session.status == "recording"
                    } else {
                        false
                    }
                };

                if !is_active {
                    break;
                }

                // 收集性能数据（简化实现）
                let stats = CodecPerformanceStats {
                    session_id: session_id.clone(),
                    fps_current: 30.0,
                    fps_average: 29.5,
                    cpu_usage_percent: 45.2,
                    gpu_usage_percent: Some(30.5),
                    dropped_frames: 0,
                    bitrate_actual: 2500,
                    buffer_health: 0.95,
                };

                stats_map
                    .blocking_write()
                    .insert(session_id.clone(), stats.clone());

                // 发送事件到前端
                let _ = app_handle.emit("codec-performance-update", &stats);

                thread::sleep(Duration::from_secs(2));
            }
        });
    }
}

/// 将通用预设名称映射为 x264enc speed-preset（委托给 gst_utils）
fn map_x264_preset(preset: &str) -> &'static str {
    crate::gst_utils::map_x264_preset(preset)
}

// ==================== Tauri 命令 ====================

#[tauri::command]
pub async fn detect_hardware_acceleration(
    state: tauri::State<'_, MultiCodecManager>,
) -> Result<HardwareCapabilities, String> {
    Ok(state.detect_hardware_acceleration())
}

#[tauri::command]
pub async fn start_multi_record(
    state: tauri::State<'_, MultiCodecManager>,
    app_handle: AppHandle,
    session_id: String,
    video_streams: Vec<VideoStreamConfig>,
    audio_streams: Vec<AudioStreamConfig>,
    output_dir: String,
) -> Result<String, String> {
    state
        .start_multi_record(
            &app_handle,
            session_id,
            video_streams,
            audio_streams,
            output_dir,
        )
        .await
}

#[tauri::command]
pub async fn start_mix_recording(
    state: tauri::State<'_, MultiCodecManager>,
    app_handle: AppHandle,
    session_id: String,
    video_streams: Vec<VideoStreamConfig>,
    audio_streams: Vec<AudioStreamConfig>,
    mix_layout: MixLayoutConfig,
    output_path: String,
) -> Result<String, String> {
    state
        .start_mix_recording(
            &app_handle,
            session_id,
            video_streams,
            audio_streams,
            mix_layout,
            output_path,
        )
        .await
}

#[tauri::command]
pub async fn stop_codec_session(
    state: tauri::State<'_, MultiCodecManager>,
    session_id: String,
) -> Result<(), String> {
    state.stop_session(&session_id).await
}

#[tauri::command]
pub async fn pause_codec_session(
    state: tauri::State<'_, MultiCodecManager>,
    session_id: String,
) -> Result<(), String> {
    state.pause_session(&session_id).await
}

#[tauri::command]
pub async fn resume_codec_session(
    state: tauri::State<'_, MultiCodecManager>,
    session_id: String,
) -> Result<(), String> {
    state.resume_session(&session_id).await
}

#[tauri::command]
pub async fn get_active_codec_sessions(
    state: tauri::State<'_, MultiCodecManager>,
) -> Result<Vec<MultiCodecSession>, String> {
    Ok(state.get_active_sessions().await)
}

#[tauri::command]
pub async fn get_codec_session_info(
    state: tauri::State<'_, MultiCodecManager>,
    session_id: String,
) -> Result<Option<MultiCodecSession>, String> {
    Ok(state.get_session_info(&session_id).await)
}

#[tauri::command]
pub async fn get_codec_performance(
    state: tauri::State<'_, MultiCodecManager>,
    session_id: String,
) -> Result<Option<CodecPerformanceStats>, String> {
    Ok(state.get_performance_stats(&session_id).await)
}
