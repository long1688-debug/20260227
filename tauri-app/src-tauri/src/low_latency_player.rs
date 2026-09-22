use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, RwLock,
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::broadcast;
use uuid::Uuid;

// GStreamer 核心导入
use gstreamer::prelude::*;
use gstreamer::ElementFactory;
use gstreamer::MessageView;
use gstreamer_app::AppSink;

// ==================== 调试日志支持 ====================
#[allow(unused)]
macro_rules! gst_debug {
    ($($arg:tt)*) => {
        if cfg!(debug_assertions) || env::var("GST_DEBUG").is_ok() {
            eprintln!("[GStreamer] {}", format!($($arg)*));
        }
    };
}

#[allow(unused)]
macro_rules! gst_trace {
    ($($arg:tt)*) => {
        if env::var("GST_DEBUG").map(|v| v.contains("TRACE")).unwrap_or(false) {
            eprintln!("[GStreamer TRACE] {}", format!($($arg)*));
        }
    };
}

// ==================== 帧传输配置（默认值） ====================
const DEFAULT_PREVIEW_WIDTH: i32 = 640;
const DEFAULT_PREVIEW_HEIGHT: i32 = 480;
const DEFAULT_FRAME_RATE_NUM: i32 = 15;
const DEFAULT_FRAME_RATE_DEN: i32 = 1;

// MJPEG HTTP 服务端口范围（起始端口从全局配置读取，见 mjpeg_port_range）
const MJPEG_PORT_END_OFFSET: u16 = 99;

/// MJPEG 端口范围：起始端口取 config/network.ini 的 [low_latency_player] http_port
fn mjpeg_port_range() -> (u16, u16) {
    let start = crate::network_config::get_config()
        .low_latency_player
        .http_port;
    (start, start + MJPEG_PORT_END_OFFSET)
}

fn init_gst_debug() {
    if env::var("GST_DEBUG").is_ok() {
        match env::var("GST_DEBUG_DUMP_DOT_DIR") {
            Ok(dir) => {
                eprintln!("[GStreamer] 调试模式已启用，DOT 文件将保存到: {}", dir);
            }
            Err(_) => {
                eprintln!(
                    "[GStreamer] 调试模式已启用，设置 GST_DEBUG_DUMP_DOT_DIR 环境变量可导出管道图"
                );
            }
        }
    }
}

/// 播放模式枚举
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PlayMode {
    Passthrough,
    DecodeToMjpeg,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LowLatencySession {
    pub session_id: String,
    pub url: String,
    pub is_playing: bool,
    pub is_paused: bool,
    pub width: u32,
    pub height: u32,
    pub framerate: f32,
    pub latency_ms: u32,
    pub status: String,
    pub error_message: Option<String>,
    /// 播放模式
    pub play_mode: PlayMode,
    /// MJPEG 推流 URL，前端直接用 <img> 加载
    pub mjpeg_url: Option<String>,
}

/// 共享帧缓冲：appsink 写入，HTTP 服务读取
pub struct SharedFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub seq: u64,
}

pub struct LowLatencyPlayer {
    sessions: Arc<RwLock<HashMap<String, LowLatencySession>>>,
    pipelines: Arc<Mutex<HashMap<String, gstreamer::Pipeline>>>,
    app_handle: Option<AppHandle>,
    frame_tx: Option<broadcast::Sender<String>>,
    stop_flags: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    /// 每个 session 的最新 JPEG 帧
    frames: Arc<RwLock<HashMap<String, Arc<Mutex<SharedFrame>>>>>,
}

impl LowLatencyPlayer {
    pub fn new() -> Self {
        init_gst_debug();
        LowLatencyPlayer {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            pipelines: Arc::new(Mutex::new(HashMap::new())),
            app_handle: None,
            frame_tx: None,
            stop_flags: Arc::new(Mutex::new(HashMap::new())),
            frames: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn set_app_handle(&mut self, app_handle: AppHandle) {
        self.app_handle = Some(app_handle);
    }

    pub fn set_frame_tx(&mut self, frame_tx: broadcast::Sender<String>) {
        self.frame_tx = Some(frame_tx);
    }

    pub fn start_playback(
        &mut self,
        url: String,
        _window_label: String,
        enable_hw_accel: bool,
        preview_width: Option<i32>,
        preview_height: Option<i32>,
        fps: Option<i32>,
    ) -> Result<String, String> {
        let session_id = Uuid::new_v4().to_string();

        let stop_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut flags) = self.stop_flags.lock() {
            flags.insert(session_id.clone(), stop_flag.clone());
        } else {
            return Err("无法锁定 stop_flags".to_string());
        }

        let w = preview_width.unwrap_or(DEFAULT_PREVIEW_WIDTH);
        let h = preview_height.unwrap_or(DEFAULT_PREVIEW_HEIGHT);
        let f = fps.unwrap_or(DEFAULT_FRAME_RATE_NUM);

        let play_mode = Self::detect_play_mode(&url);
        eprintln!(
            "[LowLatencyPlayer] 检测播放模式: {:?} -> URL: {}",
            play_mode, url
        );

        // 创建共享帧缓冲
        let shared_frame = Arc::new(Mutex::new(SharedFrame {
            data: Vec::new(),
            width: 0,
            height: 0,
            seq: 0,
        }));
        if let Ok(mut frames) = self.frames.write() {
            frames.insert(session_id.clone(), shared_frame.clone());
        } else {
            return Err("无法锁定 frames".to_string());
        }

        // 分配 MJPEG HTTP 端口（预绑定，避免竞态条件）
        let mjpeg_listener = Self::bind_mjpeg_port()?;
        let mjpeg_port = mjpeg_listener
            .local_addr()
            .map_err(|e| format!("无法获取端口: {}", e))?
            .port();
        let mjpeg_url = format!("http://127.0.0.1:{}/mjpeg/{}", mjpeg_port, session_id);

        // 立即启动 MJPEG HTTP 服务器（在端口分配后立即启动，避免前端连接时端口未就绪）
        let http_stop = Arc::new(AtomicBool::new(false));
        let http_stop_clone = http_stop.clone();
        let http_shared = shared_frame.clone();
        let http_session_id = session_id.clone();
        std::thread::spawn(move || {
            Self::mjpeg_http_server_with_listener(
                mjpeg_listener,
                http_shared,
                http_stop_clone,
                http_session_id,
            );
        });
        let http_stop_for_decoder = http_stop.clone();
        if let Ok(mut flags) = self.stop_flags.lock() {
            flags.insert(session_id.clone(), http_stop);
        } else {
            return Err("无法锁定 stop_flags (HTTP)".to_string());
        }

        self.start_decoder_thread(
            session_id.clone(),
            url.clone(),
            enable_hw_accel,
            stop_flag.clone(),
            http_stop_for_decoder,
            w,
            h,
            f,
            play_mode.clone(),
            shared_frame,
        )?;

        let session = LowLatencySession {
            session_id: session_id.clone(),
            url,
            is_playing: true,
            is_paused: false,
            width: 0,
            height: 0,
            framerate: 0.0,
            latency_ms: 0,
            status: "playing".to_string(),
            error_message: None,
            play_mode,
            mjpeg_url: Some(mjpeg_url),
        };

        if let Ok(mut sess) = self.sessions.write() {
            sess.insert(session_id.clone(), session);
        } else {
            return Err("无法锁定 sessions".to_string());
        }
        Ok(session_id)
    }

    fn detect_play_mode(url: &str) -> PlayMode {
        if url.starts_with("rtsp://") || url.starts_with("rtmp://") {
            PlayMode::DecodeToMjpeg
        } else if url.starts_with("http://") || url.starts_with("https://") {
            if url.ends_with(".flv")
                || url.ends_with(".hls")
                || url.contains(".flv")
                || url.contains("/live/")
            {
                PlayMode::Passthrough
            } else {
                PlayMode::DecodeToMjpeg
            }
        } else {
            PlayMode::DecodeToMjpeg
        }
    }

    /// 分配一个可用的 MJPEG 端口
    fn allocate_port(&self) -> Result<u16, String> {
        let (start, end) = mjpeg_port_range();
        for port in start..=end {
            if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
                return Ok(port);
            }
        }
        Err("无可用 MJPEG 端口".to_string())
    }

    /// 绑定 MJPEG HTTP 端口并返回 Listener（避免竞态条件）
    fn bind_mjpeg_port() -> Result<std::net::TcpListener, String> {
        let (start, end) = mjpeg_port_range();
        for port in start..=end {
            if let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) {
                eprintln!("[LowLatencyPlayer] 预绑定 MJPEG 端口: {}", port);
                return Ok(listener);
            }
        }
        Err("无可用 MJPEG 端口".to_string())
    }

    fn start_decoder_thread(
        &self,
        session_id: String,
        url: String,
        enable_hw_accel: bool,
        stop_flag: Arc<AtomicBool>,
        http_stop: Arc<AtomicBool>,
        preview_width: i32,
        preview_height: i32,
        fps: i32,
        play_mode: PlayMode,
        shared_frame: Arc<Mutex<SharedFrame>>,
    ) -> Result<(), String> {
        let sessions = self.sessions.clone();
        let pipelines = self.pipelines.clone();
        let app_handle = self.app_handle.clone().ok_or("应用句柄未设置")?;
        let frame_tx = self.frame_tx.clone();

        let error_session_id = session_id.clone();
        let error_app_handle = app_handle.clone();
        let error_sessions = sessions.clone();

        std::thread::spawn(move || {
            if let Err(e) = Self::decode_and_serve(
                session_id.clone(),
                url,
                enable_hw_accel,
                stop_flag.clone(),
                http_stop,
                sessions.clone(),
                pipelines,
                app_handle.clone(),
                frame_tx,
                preview_width,
                preview_height,
                fps,
                play_mode,
                shared_frame,
            ) {
                eprintln!("[LowLatencyPlayer] 解码线程错误: {}", e);

                if let Ok(mut sess) = error_sessions.write() {
                    if let Some(session) = sess.get_mut(&error_session_id) {
                        session.is_playing = false;
                        session.status = "error".to_string();
                        session.error_message = Some(e.to_string());
                    }
                }

                let payload = serde_json::json!({
                    "session_id": error_session_id,
                    "error": e
                });
                for window in error_app_handle.webview_windows().values() {
                    let _ = window.emit("llp_error", payload.clone());
                }
            }
        });

        Ok(())
    }

    fn decode_and_serve(
        session_id: String,
        url: String,
        _enable_hw_accel: bool,
        stop_flag: Arc<AtomicBool>,
        http_stop: Arc<AtomicBool>,
        sessions: Arc<RwLock<HashMap<String, LowLatencySession>>>,
        pipelines: Arc<Mutex<HashMap<String, gstreamer::Pipeline>>>,
        app_handle: AppHandle,
        frame_tx: Option<broadcast::Sender<String>>,
        preview_width: i32,
        preview_height: i32,
        fps: i32,
        play_mode: PlayMode,
        shared_frame: Arc<Mutex<SharedFrame>>,
    ) -> Result<(), String> {
        eprintln!(
            "[LowLatencyPlayer] 开始播放: {} ({}x{} @ {}fps, 模式: {:?})",
            url, preview_width, preview_height, fps, play_mode
        );

        // GStreamer 已在 main() 中全局初始化，此处不再重复调用
        // 环境变量也已在 main() 中设置，避免子线程中的 set_var 竞争

        let pipeline = gstreamer::Pipeline::new();

        // 判断 URL 类型，选择合适的源元素
        let is_rtsp = url.starts_with("rtsp://");
        let is_rtmp = url.starts_with("rtmp://");

        // 对于 RTSP URL，直接使用 rtspsrc 元素而非 uridecodebin
        // 避免 source-setup 回调在 GStreamer 1.28 中的时序问题
        let (source_element, _is_dynamic_source) = if is_rtsp {
            eprintln!("[LowLatencyPlayer] 使用 rtspsrc 直接处理 RTSP URL");

            let rtspsrc = ElementFactory::make("rtspsrc")
                .build()
                .map_err(|e| format!("无法创建 rtspsrc: {}", e))?;
            rtspsrc.set_property("location", &url);
            rtspsrc.set_property("protocols", &gstreamer_rtsp::RTSPLowerTrans::TCP);
            rtspsrc.set_property("latency", 50u32);
            rtspsrc.set_property("drop-on-latency", true);
            rtspsrc.set_property("timeout", 2_000_000_000u64);
            // 禁用 RTSP keep-alive，避免某些非标准 RTSP 服务器（如 libavformat）的 Parse error
            rtspsrc.set_property("do-rtsp-keep-alive", false);
            rtspsrc.set_property("retry", 0u32);
            eprintln!("[LowLatencyPlayer] ✅ rtspsrc 配置完成: protocols=TCP, timeout=2s, latency=50, keep-alive=false");

            (rtspsrc, true)
        } else if is_rtmp {
            eprintln!("[LowLatencyPlayer] 使用 rtmpsrc 直接处理 RTMP URL");
            let rtmpsrc = ElementFactory::make("rtmpsrc")
                .build()
                .map_err(|e| format!("无法创建 rtmpsrc: {}", e))?;
            rtmpsrc.set_property("location", &url);
            (rtmpsrc, true)
        } else {
            // 非 RTSP/RTMP URL（本地文件、HTTP 流等），使用 uridecodebin
            eprintln!("[LowLatencyPlayer] 使用 uridecodebin 处理非 RTSP URL");
            let uridecodebin = ElementFactory::make("uridecodebin")
                .build()
                .map_err(|e| format!("无法创建 uridecodebin: {}", e))?;
            uridecodebin.set_property("uri", &url);
            uridecodebin.set_property("buffer-size", 1i32);
            uridecodebin.set_property("buffer-duration", 0i64);
            (uridecodebin, true)
        };

        // 后处理链
        // 对于 RTSP/RTMP，需要 rtph264depay + h264parse 来解封装 RTP 负载
        let depay_and_parse: Vec<gstreamer::Element> = if is_rtsp || is_rtmp {
            let depay = ElementFactory::make("rtph264depay")
                .build()
                .map_err(|e| format!("无法创建 rtph264depay: {}", e))?;
            let parse = ElementFactory::make("h264parse")
                .build()
                .map_err(|e| format!("无法创建 h264parse: {}", e))?;
            let dec = ElementFactory::make("avdec_h264")
                .build()
                .map_err(|e| format!("无法创建 avdec_h264: {}", e))?;
            vec![depay, parse, dec]
        } else {
            Vec::new()
        };

        let converter = ElementFactory::make("videoconvert")
            .build()
            .map_err(|e| format!("无法创建 videoconvert: {}", e))?;
        let scaler = ElementFactory::make("videoscale")
            .build()
            .map_err(|e| format!("无法创建 videoscale: {}", e))?;
        let rate_limiter = ElementFactory::make("videorate")
            .build()
            .map_err(|e| format!("无法创建 videorate: {}", e))?;
        let capsfilter = ElementFactory::make("capsfilter")
            .build()
            .map_err(|e| format!("无法创建 capsfilter: {}", e))?;

        let output_caps = if preview_width > 0 && preview_height > 0 {
            gstreamer::Caps::builder("video/x-raw")
                .field("width", preview_width)
                .field("height", preview_height)
                .field(
                    "framerate",
                    gstreamer::Fraction::new(fps, DEFAULT_FRAME_RATE_DEN),
                )
                .build()
        } else {
            gstreamer::Caps::builder("video/x-raw")
                .field(
                    "framerate",
                    gstreamer::Fraction::new(fps, DEFAULT_FRAME_RATE_DEN),
                )
                .build()
        };
        capsfilter.set_property("caps", &output_caps);

        // JPEG 编码器
        let jpegenc = ElementFactory::make("jpegenc")
            .build()
            .map_err(|e| format!("无法创建 jpegenc: {}", e))?;
        jpegenc.set_property("quality", 70i32);

        // appsink：严格限制缓冲区，防止网络抖动导致内存积压
        // max-buffers=2 是内存安全的黄金值：1个当前帧 + 1个待处理帧
        let appsink = ElementFactory::make("appsink")
            .name("sink")
            .build()
            .map_err(|e| format!("无法创建 appsink: {}", e))?;
        let appsink = appsink
            .downcast::<AppSink>()
            .map_err(|_| "appsink 元素类型转换失败")?;

        appsink.set_property("emit-signals", true);
        appsink.set_property("sync", false);
        appsink.set_property("max-buffers", 2u32);
        appsink.set_property("drop", true);
        appsink.set_property("max-lateness", 40i64);

        let sink_caps = match play_mode {
            PlayMode::DecodeToMjpeg => gstreamer::Caps::builder("image/jpeg").build(),
            PlayMode::Passthrough => gstreamer::Caps::builder("video/x-h264").build(),
        };
        appsink.set_caps(Some(&sink_caps));

        // 添加到管道
        // 对于 RTSP/RTMP：rtspsrc + depay + parse + decode + 后处理
        // 对于其他：uridecodebin + 后处理
        if depay_and_parse.is_empty() {
            // 非 RTSP/RTMP：uridecodebin 模式
            pipeline
                .add_many([
                    &source_element,
                    &converter,
                    &scaler,
                    &rate_limiter,
                    &capsfilter,
                    &jpegenc,
                    appsink.upcast_ref(),
                ])
                .map_err(|e| format!("无法添加元素到管道: {}", e))?;

            gstreamer::Element::link_many([
                &converter,
                &scaler,
                &rate_limiter,
                &capsfilter,
                &jpegenc,
                appsink.upcast_ref(),
            ])
            .map_err(|e| format!("无法链接后处理管道: {}", e))?;
        } else {
            // RTSP/RTMP：rtspsrc + depay + parse + decode + 后处理
            let dec = &depay_and_parse[2]; // avdec_h264
            pipeline
                .add_many([
                    &source_element,
                    &depay_and_parse[0], // rtph264depay
                    &depay_and_parse[1], // h264parse
                    dec,
                    &converter,
                    &scaler,
                    &rate_limiter,
                    &capsfilter,
                    &jpegenc,
                    appsink.upcast_ref(),
                ])
                .map_err(|e| format!("无法添加元素到管道: {}", e))?;

            // 静态链接：depay → parse → decode → converter → scaler → rate → capsfilter → jpegenc → appsink
            gstreamer::Element::link_many([
                &depay_and_parse[0], // rtph264depay
                &depay_and_parse[1], // h264parse
                dec,                 // avdec_h264
                &converter,
                &scaler,
                &rate_limiter,
                &capsfilter,
                &jpegenc,
                appsink.upcast_ref(),
            ])
            .map_err(|e| format!("无法链接 RTSP 后处理管道: {}", e))?;
        }

        // 动态 pad 链接：rtspsrc/uridecodebin 的 pad 在播放时才创建
        // 对于 RTSP：rtspsrc 的 pad 需要链接到 rtph264depay 的 sink
        // 对于 uridecodebin：pad 需要链接到 videoconvert 的 sink
        let app_handle_stream = app_handle.clone();
        let session_id_stream = session_id.clone();

        if depay_and_parse.is_empty() {
            // uridecodebin 模式：动态 pad 链接到 videoconvert
            let converter_sink = converter
                .static_pad("sink")
                .expect("videoconvert 必须存在 sink pad");

            source_element.connect_pad_added(move |_, src_pad| {
                let caps = src_pad
                    .current_caps()
                    .unwrap_or_else(|| src_pad.query_caps(None));
                if let Some(structure) = caps.structure(0) {
                    let name = structure.name().as_str();
                    eprintln!("[LowLatencyPlayer] uridecodebin pad-added: {}", name);

                    if name.starts_with("video/") {
                        if let (Ok(w), Ok(h)) = (
                            structure.get::<i32>("width"),
                            structure.get::<i32>("height"),
                        ) {
                            eprintln!("[LowLatencyPlayer] 原始分辨率: {}x{}", w, h);
                            let _ = app_handle_stream.emit(
                                "llp_stream_info",
                                serde_json::json!({
                                    "sessionId": session_id_stream,
                                    "originalWidth": w,
                                    "originalHeight": h
                                }),
                            );
                        }
                        match src_pad.link(&converter_sink) {
                            Ok(_) => {
                                eprintln!("[LowLatencyPlayer] uridecodebin → converter 链接成功")
                            }
                            Err(e) => eprintln!(
                                "[LowLatencyPlayer] uridecodebin → converter 链接失败: {:?}",
                                e
                            ),
                        }
                    }
                }
            });
        } else {
            // rtspsrc 模式：动态 pad 链接到 rtph264depay
            let depay_sink = depay_and_parse[0]
                .static_pad("sink")
                .expect("rtph264depay 必须存在 sink pad");

            source_element.connect_pad_added(move |_, src_pad| {
                let caps = src_pad
                    .current_caps()
                    .unwrap_or_else(|| src_pad.query_caps(None));
                if let Some(structure) = caps.structure(0) {
                    let name = structure.name().as_str();
                    eprintln!("[LowLatencyPlayer] rtspsrc pad-added: {}", name);

                    if name.starts_with("application/x-rtp") {
                        match src_pad.link(&depay_sink) {
                            Ok(_) => eprintln!("[LowLatencyPlayer] rtspsrc → depay 链接成功"),
                            Err(e) => {
                                eprintln!("[LowLatencyPlayer] rtspsrc → depay 链接失败: {:?}", e)
                            }
                        }
                    }
                }
            });
        }

        // 保存 pipeline 引用
        if let Ok(mut pl) = pipelines.lock() {
            pl.insert(session_id.clone(), pipeline.clone());
        }

        // appsink 回调：写入共享帧缓冲（零拷贝，无 IPC）
        let sessions_clone = sessions.clone();
        let session_id_clone = session_id.clone();
        let shared_frame_clone = shared_frame.clone();
        let frame_count = std::sync::atomic::AtomicU32::new(0);
        let first_frame_received = Arc::new(AtomicBool::new(false));
        let start_time_ts = std::sync::atomic::AtomicU64::new(0);
        let last_frame_time_ts = std::sync::atomic::AtomicU64::new(0);

        let stop_flag_clone = stop_flag.clone();
        let first_frame_received_callback = first_frame_received.clone();
        let frame_tx_clone = frame_tx.clone();
        appsink.set_callbacks(
            gstreamer_app::AppSinkCallbacks::builder()
                .new_sample(move |appsink| {
                    if stop_flag_clone.load(Ordering::Relaxed) {
                        return Err(gstreamer::FlowError::Eos);
                    }

                    let sample = appsink
                        .pull_sample()
                        .map_err(|_| gstreamer::FlowError::Error)?;
                    let buffer = sample.buffer().ok_or(gstreamer::FlowError::Error)?;
                    let map = buffer
                        .map_readable()
                        .map_err(|_| gstreamer::FlowError::Error)?;
                    let jpeg_data = map.as_slice();

                    // 获取分辨率
                    let (w, h) = if let Some(caps) = sample.caps() {
                        if let Some(structure) = caps.structure(0) {
                            (
                                structure.get::<i32>("width").unwrap_or(0) as u32,
                                structure.get::<i32>("height").unwrap_or(0) as u32,
                            )
                        } else {
                            (0, 0)
                        }
                    } else {
                        (0, 0)
                    };

                    // 写入共享帧缓冲（HTTP 服务从此读取）
                    // 使用 swap 策略避免 Vec 反复扩容：先构建新 Vec，再替换
                    {
                        let mut frame =
                            shared_frame_clone.lock().unwrap_or_else(|e| e.into_inner());
                        let new_data = jpeg_data.to_vec();
                        // 如果新帧比旧帧大很多，直接替换避免扩容；
                        // 如果更小，clear + extend 复用已分配内存
                        if new_data.len() > frame.data.capacity() {
                            frame.data = new_data;
                        } else {
                            frame.data.clear();
                            frame.data.extend_from_slice(jpeg_data);
                        }
                        frame.width = w;
                        frame.height = h;
                        frame.seq += 1;
                    }

                    // 发送帧数据给 AI 跟踪器（通过 broadcast channel）
                    // 使用非阻塞方式发送，避免影响视频解码性能
                    if w > 0 && h > 0 && !jpeg_data.is_empty() {
                        if let Some(tx) = frame_tx_clone.as_ref() {
                            let frame_data_clone = jpeg_data.to_vec();
                            let session_id_for_thread = session_id_clone.clone();
                            let tx_clone = tx.clone();
                            std::thread::spawn(move || {
                                let payload = serde_json::json!({
                                    "sessionId": session_id_for_thread,
                                    "data": base64::engine::general_purpose::STANDARD
                                        .encode(&frame_data_clone),
                                    "width": w,
                                    "height": h,
                                })
                                .to_string();
                                let _ = tx_clone.send(payload);
                            });
                        }
                    }

                    let count = frame_count.fetch_add(1, Ordering::Relaxed) + 1;
                    if count == 1 {
                        first_frame_received_callback.store(true, Ordering::Relaxed);
                        eprintln!(
                            "[LowLatencyPlayer] 首帧: {}x{} JPEG={}B → MJPEG",
                            w,
                            h,
                            jpeg_data.len()
                        );
                        start_time_ts.store(
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_nanos() as u64,
                            Ordering::Relaxed,
                        );
                    }

                    // 更新 session 统计
                    if count > 10 {
                        let now_nanos = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos() as u64;
                        let start_nanos = start_time_ts.load(Ordering::Relaxed);
                        let elapsed_nanos = now_nanos.saturating_sub(start_nanos);
                        let elapsed_secs = (elapsed_nanos as f64) / 1_000_000_000.0;
                        let actual_fps = count as f64 / elapsed_secs.max(0.001);
                        let last_nanos = last_frame_time_ts.load(Ordering::Relaxed);
                        let frame_delay =
                            ((now_nanos.saturating_sub(last_nanos)) / 1_000_000) as u32;

                        if let Ok(mut sess) = sessions_clone.write() {
                            if let Some(session) = sess.get_mut(&session_id_clone) {
                                session.framerate = actual_fps as f32;
                                session.latency_ms = frame_delay;
                                session.width = w;
                                session.height = h;
                            }
                        }
                    }

                    last_frame_time_ts.store(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos() as u64,
                        Ordering::Relaxed,
                    );

                    Ok(gstreamer::FlowSuccess::Ok)
                })
                .build(),
        );

        // 启动 GStreamer 管道
        pipeline
            .set_state(gstreamer::State::Playing)
            .map_err(|e| format!("无法启动管道: {}", e))?;

        eprintln!("[LowLatencyPlayer] GStreamer 管道已启动");

        // 监听 GStreamer bus
        let bus = pipeline.bus().ok_or("无法获取 GStreamer bus")?;
        let start_time = std::time::Instant::now();

        while !stop_flag.load(Ordering::Relaxed) {
            match bus.timed_pop(gstreamer::ClockTime::from_mseconds(100)) {
                Some(msg) => match msg.view() {
                    MessageView::Eos(..) => {
                        eprintln!("[LowLatencyPlayer] GStreamer EOS");
                        break;
                    }
                    MessageView::Error(err) => {
                        let debug_info = err.debug().map(|d| d.to_string()).unwrap_or_default();
                        let src_name = msg
                            .src()
                            .map(|s| s.path_string().to_string())
                            .unwrap_or_default();
                        eprintln!(
                            "[LowLatencyPlayer] GStreamer 错误: {} (元素: {}, 调试: {})",
                            err.error(),
                            src_name,
                            debug_info
                        );

                        let detailed_error = if debug_info.contains("rtspsrc") {
                            if debug_info.contains("connection refused")
                                || debug_info.contains("Connection refused")
                            {
                                "RTSP 连接被拒绝: 设备可能离线或端口未开放。请检查设备网络连接和RTSP端口配置。".to_string()
                            } else if debug_info.contains("timeout")
                                || debug_info.contains("Timeout")
                            {
                                "RTSP 连接超时: 网络延迟过高或设备响应缓慢。请检查网络质量。"
                                    .to_string()
                            } else if debug_info.contains("401")
                                || debug_info.contains("Unauthorized")
                            {
                                "RTSP 认证失败: 用户名或密码错误。请检查设备登录凭据。".to_string()
                            } else {
                                format!("RTSP 流错误: {} (元素: {})", err.error(), src_name)
                            }
                        } else {
                            format!("GStreamer 错误: {} (元素: {})", err.error(), src_name)
                        };

                        let _ = app_handle.emit(
                            "llp_error",
                            serde_json::json!({
                                "session_id": session_id,
                                "error": detailed_error,
                                "debug_info": debug_info,
                                "element": src_name,
                                "url": url.clone()
                            }),
                        );
                        break;
                    }
                    MessageView::Warning(warn) => {
                        let debug_info = warn.debug().map(|d| d.to_string()).unwrap_or_default();
                        let warn_msg = warn.error().to_string();
                        eprintln!(
                            "[LowLatencyPlayer] GStreamer 警告: {} (调试: {})",
                            warn_msg, debug_info
                        );
                        // 🎯 检测 RTSP 连接致命警告，提前终止而非等待超时
                        let is_fatal_rtsp_error = warn_msg.contains("Could not read from resource")
                            || debug_info.contains("Could not read from resource")
                            || debug_info.contains("gst_rtspsrc_reconnect")
                            || debug_info.contains("Could not receive message")
                            || debug_info.contains("Parse error");

                        if is_fatal_rtsp_error {
                            eprintln!("[LowLatencyPlayer] ⚠️ 检测到 RTSP 连接致命错误，终止管道");
                            let detailed_error = if debug_info.contains("Parse error") {
                                "RTSP 解析错误: 可能是URL格式错误或设备返回了无效数据。请检查RTSP地址是否正确，以及网络连接是否正常。".to_string()
                            } else if debug_info.contains("Could not receive message") {
                                "RTSP 接收失败: 网络连接可能中断或设备无响应。请检查网络和设备状态。".to_string()
                            } else {
                                format!("RTSP 连接失败: {}", warn_msg)
                            };
                            let _ = app_handle.emit(
                                "llp_error",
                                serde_json::json!({
                                    "session_id": session_id,
                                    "error": detailed_error,
                                    "debug_info": debug_info,
                                    "url": url.clone()
                                }),
                            );
                            break;
                        }
                    }
                    _ => (),
                },
                None => {
                    if start_time.elapsed().as_secs() > 15
                        && !first_frame_received.load(Ordering::Relaxed)
                    {
                        let error_message =
                            "连接超时: 15秒内未收到视频帧，请检查摄像头网络连通性".to_string();
                        eprintln!(
                            "[LowLatencyPlayer] ⚠️ 15秒超时: 仍未收到 appsink 首帧，终止管道"
                        );
                        if let Ok(mut sess) = sessions.write() {
                            if let Some(session) = sess.get_mut(&session_id) {
                                session.is_playing = false;
                                session.status = "timeout".to_string();
                                session.error_message = Some(error_message.clone());
                            }
                        }
                        let _ = app_handle.emit(
                            "llp_error",
                            serde_json::json!({
                                "session_id": session_id,
                                "error": error_message
                            }),
                        );
                        break;
                    }
                    continue;
                }
            }
        }

        // 停止 HTTP 服务
        http_stop.store(true, Ordering::Relaxed);

        // 关键：将 Pipeline 状态设为 NULL，释放所有 GStreamer Buffer
        // 这是最重要的内存释放步骤——如果不设为 NULL，Buffer Pool 中的视频帧不会释放
        match pipeline.set_state(gstreamer::State::Null) {
            Ok(_) => eprintln!("[LowLatencyPlayer] Pipeline 已设为 NULL，Buffer 已释放"),
            Err(e) => eprintln!("[LowLatencyPlayer] Pipeline 设为 NULL 失败: {:?}", e),
        }

        // 从全局 pipelines map 中移除引用，让 Pipeline 对象可以被 Drop
        pipelines
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&session_id);

        // 清除共享帧缓冲中的数据，释放 JPEG 内存
        {
            let mut frame = shared_frame.lock().unwrap_or_else(|e| e.into_inner());
            frame.data.clear();
            frame.data.shrink_to_fit();
        }

        eprintln!("[LowLatencyPlayer] 解码结束，资源已全部释放");
        Ok(())
    }

    /// 简易 MJPEG HTTP 推流服务器（使用预绑定的 listener）
    ///
    /// 协议：HTTP multipart/x-mixed-replace，浏览器原生支持的 MJPEG 格式。
    /// 前端只需 `<img src="http://127.0.0.1:18200/mjpeg/{sessionId}">` 即可显示。
    /// 零 base64、零 IPC 事件、零 JS 帧处理 —— 浏览器原生解码 + GPU 渲染。
    fn mjpeg_http_server_with_listener(
        listener: std::net::TcpListener,
        shared_frame: Arc<Mutex<SharedFrame>>,
        stop_flag: Arc<AtomicBool>,
        session_id: String,
    ) {
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        eprintln!(
            "[LowLatencyPlayer] MJPEG HTTP 服务启动: http://127.0.0.1:{}/mjpeg/{}",
            port, session_id
        );

        listener.set_nonblocking(true).ok();

        let mut client: Option<std::net::TcpStream> = None;
        let mut last_seq: u64 = 0;
        let boundary = "mjpeg_boundary";

        while !stop_flag.load(Ordering::Relaxed) {
            if client.is_none() {
                match listener.accept() {
                    Ok((mut stream, _addr)) => {
                        stream.set_nonblocking(false).ok();
                        let header = format!(
                            "HTTP/1.1 200 OK\r\n\
                             Content-Type: multipart/x-mixed-replace; boundary={}\r\n\
                             Cache-Control: no-cache\r\n\
                             Connection: close\r\n\r\n",
                            boundary
                        );
                        if stream.write_all(header.as_bytes()).is_ok() {
                            eprintln!("[LowLatencyPlayer] MJPEG 客户端已连接");
                            client = Some(stream);
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        continue;
                    }
                    Err(e) => {
                        eprintln!("[LowLatencyPlayer] MJPEG accept 错误: {}", e);
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        continue;
                    }
                }
            }

            if let Some(ref mut stream) = client {
                let frame_data = {
                    let frame = shared_frame.lock().unwrap_or_else(|e| e.into_inner());
                    if frame.seq > last_seq && !frame.data.is_empty() {
                        last_seq = frame.seq;
                        Some(frame.data.clone())
                    } else {
                        None
                    }
                };

                if let Some(jpeg) = frame_data {
                    let part = format!(
                        "--{}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                        boundary,
                        jpeg.len()
                    );
                    if stream.write_all(part.as_bytes()).is_err()
                        || stream.write_all(&jpeg).is_err()
                        || stream.write_all(b"\r\n").is_err()
                    {
                        eprintln!("[LowLatencyPlayer] MJPEG 客户端断开");
                        let _ = stream.shutdown(std::net::Shutdown::Both);
                        client = None;
                        last_seq = 0;
                        continue;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        }
    }

    /// 简易 MJPEG HTTP 推流服务器（使用端口号，已废弃，保留兼容）
    #[allow(dead_code)]
    fn mjpeg_http_server(
        port: u16,
        shared_frame: Arc<Mutex<SharedFrame>>,
        stop_flag: Arc<AtomicBool>,
        session_id: String,
    ) {
        if let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) {
            Self::mjpeg_http_server_with_listener(listener, shared_frame, stop_flag, session_id);
        } else {
            eprintln!("[LowLatencyPlayer] MJPEG HTTP 绑定失败: {}", port);
        }
    }

    pub fn stop_playback(&self, session_id: &str) -> Result<(), String> {
        // 1. 设置停止标志，通知解码线程退出
        if let Ok(mut stop_flags) = self.stop_flags.lock() {
            if let Some(stop_flag) = stop_flags.get(session_id) {
                stop_flag.store(true, Ordering::Relaxed);
            }
            stop_flags.remove(session_id);
        }

        // 2. 将 Pipeline 状态显式设为 NULL，释放 Buffer Pool
        //    这是最关键的内存释放步骤
        {
            let mut pipelines = self.pipelines.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(pipeline) = pipelines.remove(session_id) {
                match pipeline.set_state(gstreamer::State::Null) {
                    Ok(_) => eprintln!("[LowLatencyPlayer] stop_playback: Pipeline 已设为 NULL"),
                    Err(e) => eprintln!(
                        "[LowLatencyPlayer] stop_playback: Pipeline 设为 NULL 失败: {:?}",
                        e
                    ),
                }
                // pipeline 离开作用域时 Drop，释放所有 GStreamer 资源
            }
        }

        // 3. 清除共享帧缓冲，释放 JPEG 数据内存
        if let Ok(mut frames) = self.frames.write() {
            if let Some(frame) = frames.remove(session_id) {
                let mut frame = frame.lock().unwrap_or_else(|e| e.into_inner());
                frame.data.clear();
                frame.data.shrink_to_fit();
            }
        }

        // 4. 更新并移除会话状态
        if let Ok(mut sessions) = self.sessions.write() {
            sessions.remove(session_id);
        }

        eprintln!("[LowLatencyPlayer] stop_playback 完成: {}", session_id);
        Ok(())
    }

    pub fn pause_playback(&self, session_id: &str) -> Result<(), String> {
        if let Ok(mut sessions) = self.sessions.write() {
            if let Some(session) = sessions.get_mut(session_id) {
                session.is_paused = true;
                session.status = "paused".to_string();
            }
        }
        if let Ok(pipelines) = self.pipelines.lock() {
            if let Some(pipeline) = pipelines.get(session_id) {
                let _ = pipeline.set_state(gstreamer::State::Paused);
            }
        }
        Ok(())
    }

    pub fn resume_playback(&self, session_id: &str) -> Result<(), String> {
        if let Ok(mut sessions) = self.sessions.write() {
            if let Some(session) = sessions.get_mut(session_id) {
                session.is_paused = false;
                session.status = "playing".to_string();
            }
        }
        if let Ok(pipelines) = self.pipelines.lock() {
            if let Some(pipeline) = pipelines.get(session_id) {
                let _ = pipeline.set_state(gstreamer::State::Playing);
            }
        }
        Ok(())
    }

    pub fn get_session_info(&self, session_id: &str) -> Option<LowLatencySession> {
        self.sessions.read().ok()?.get(session_id).cloned()
    }

    pub fn get_active_sessions(&self) -> Vec<LowLatencySession> {
        self.sessions
            .read()
            .map(|sessions| {
                sessions
                    .values()
                    .filter(|s| s.is_playing)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 停止所有活跃会话（用于应用退出时清理）
    pub fn stop_all(&self) {
        let session_ids: Vec<String> = self
            .sessions
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect();
        for id in session_ids {
            if let Err(e) = self.stop_playback(&id) {
                eprintln!("[LowLatencyPlayer] 停止会话 {} 失败: {}", id, e);
            }
        }
        eprintln!("[LowLatencyPlayer] 所有会话已停止");
    }
}

impl Drop for LowLatencyPlayer {
    fn drop(&mut self) {
        // 确保所有 Pipeline 在 LowLatencyPlayer 被 Drop 时设为 NULL
        // 防止 GStreamer Buffer Pool 中的内存泄漏
        let session_ids: Vec<String> = self
            .sessions
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect();
        for id in &session_ids {
            // 设置停止标志
            if let Ok(stop_flags) = self.stop_flags.lock() {
                if let Some(stop_flag) = stop_flags.get(id) {
                    stop_flag.store(true, Ordering::Relaxed);
                }
            }
        }

        // 将所有 Pipeline 设为 NULL 并移除
        {
            let mut pipelines = self.pipelines.lock().unwrap_or_else(|e| e.into_inner());
            for (id, pipeline) in pipelines.drain() {
                match pipeline.set_state(gstreamer::State::Null) {
                    Ok(_) => eprintln!("[LowLatencyPlayer::Drop] Pipeline {} 已设为 NULL", id),
                    Err(e) => eprintln!(
                        "[LowLatencyPlayer::Drop] Pipeline {} 设为 NULL 失败: {:?}",
                        id, e
                    ),
                }
            }
        }

        // 清除所有帧缓冲
        {
            let mut frames = self.frames.write().unwrap_or_else(|e| e.into_inner());
            for (_, frame) in frames.drain() {
                let mut frame = frame.lock().unwrap_or_else(|e| e.into_inner());
                frame.data.clear();
                frame.data.shrink_to_fit();
            }
        }

        eprintln!("[LowLatencyPlayer::Drop] 资源清理完成");
    }
}

use std::io::Write;

// Tauri 命令
#[tauri::command]
pub fn llp_start_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    app_handle: AppHandle,
    frame_tx: tauri::State<'_, broadcast::Sender<String>>,
    url: String,
    window_label: String,
    enable_hw_accel: bool,
    preview_width: Option<i32>,
    preview_height: Option<i32>,
    fps: Option<i32>,
) -> Result<String, String> {
    let mut player = state.lock().unwrap_or_else(|e| e.into_inner());
    if player.app_handle.is_none() {
        player.set_app_handle(app_handle);
    }
    if player.frame_tx.is_none() {
        player.set_frame_tx(frame_tx.inner().clone());
    }
    player.start_playback(
        url,
        window_label,
        enable_hw_accel,
        preview_width,
        preview_height,
        fps,
    )
}

#[tauri::command]
pub fn llp_stop_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<(), String> {
    let player = state.lock().unwrap_or_else(|e| e.into_inner());
    player.stop_playback(&session_id)
}

#[tauri::command]
pub fn llp_pause_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<(), String> {
    let player = state.lock().unwrap_or_else(|e| e.into_inner());
    player.pause_playback(&session_id)
}

#[tauri::command]
pub fn llp_resume_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<(), String> {
    let player = state.lock().unwrap_or_else(|e| e.into_inner());
    player.resume_playback(&session_id)
}

#[tauri::command]
pub fn llp_get_session_info(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<Option<LowLatencySession>, String> {
    let player = state.lock().unwrap_or_else(|e| e.into_inner());
    Ok(player.get_session_info(&session_id))
}

#[tauri::command]
pub fn llp_get_active_sessions(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
) -> Result<Vec<LowLatencySession>, String> {
    let player = state.lock().unwrap_or_else(|e| e.into_inner());
    Ok(player.get_active_sessions())
}
