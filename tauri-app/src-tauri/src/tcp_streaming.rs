//! TCP 直播服务模块
//!
//! 教师端通过 TCP/IP 单播将画布全局画面直播到多个学生端。
//! 协议流程：
//! 1. 教师端点击"开始直播" → GStreamer 屏幕采集 → H.264 编码
//! 2. 启动 TCP 监听端口（默认 19000），等待学生端连接
//! 3. 每个学生端连接后，通过自定义 TCP 私有协议推送 H.264 帧
//! 4. 学生端用 MediaCodec 硬解渲染
//! 5. 支持多个学生端同时连接（单播，每个连接独立推送）
//!
//! 传输协议：TCP/IP 单播 + 自定义分帧
//! 分帧格式：[4字节总长度 LE] + [4字节JSON长度 LE] + [JSON头] + [二进制数据体]
//! 数据格式：H.264 Annex-B 裸流 + AAC-LC raw access unit（cmd 区分）
//! 学生端播放：Android MediaCodec 硬解 / Windows WebCodecs 解码

#![cfg(feature = "gstreamer-decoder")]

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex, RwLock,
};
use tauri::{AppHandle, Emitter, Manager};

// ==================== 配置常量 ====================

/// TCP 直播服务使用自定义 H.264 分帧协议，不再复用 MJPEG boundary。

// ==================== 数据结构 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpLiveConfig {
    /// 直播流 ID
    pub stream_id: String,
    /// 分辨率（如 "1920x1080"）
    pub resolution: String,
    /// 帧率
    pub framerate: u32,
    /// 码率 (kbps)
    pub bitrate_kbps: u32,
    /// 是否启用音频
    pub enable_audio: bool,
    /// 是否启用系统音频
    pub enable_system_audio: bool,
    /// 是否启用麦克风
    pub enable_microphone: bool,
    /// 音频码率 (kbps)
    pub audio_bitrate_kbps: u32,
    /// 🎯 裁剪区域 X 坐标（相对于屏幕左上角的像素）
    pub crop_x: i32,
    /// 🎯 裁剪区域 Y 坐标（相对于屏幕左上角的像素）
    pub crop_y: i32,
    /// 🎯 裁剪区域宽度（像素）
    pub crop_width: u32,
    /// 🎯 裁剪区域高度（像素）
    pub crop_height: u32,
    /// 🎯 教师端窗口标题（用于在 Rust 端查找窗口）
    pub window_title: String,
}

impl Default for TcpLiveConfig {
    fn default() -> Self {
        Self {
            stream_id: "canvas".to_string(),
            resolution: "1920x1080".to_string(),
            framerate: 30,
            bitrate_kbps: 2500,
            enable_audio: true,
            enable_system_audio: true,
            enable_microphone: false,
            audio_bitrate_kbps: 128,
            // 🎯 默认裁剪参数（0,0 表示使用 GStreamer 默认全屏）
            crop_x: 0,
            crop_y: 0,
            crop_width: 1920,
            crop_height: 1080,
            window_title: "实训教学实践系统 - 教师端".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpLiveInfo {
    /// 直播流 ID
    pub stream_id: String,
    /// TCP 直播服务地址（学生端连接地址）
    pub tcp_url: String,
    /// 兼容旧字段的直播地址；TCP H.264 模式下为 tcp://host:port/h264
    pub mjpeg_url: String,
    /// 服务监听端口
    pub port: u16,
    /// 当前连接的学生端数量
    pub viewer_count: u32,
    /// 直播状态
    pub status: String,
    /// 开始时间戳
    pub started_at: u64,
    /// 教师端 IP 地址
    pub teacher_ip: String,
}

/// 已连接的学生端信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpViewerInfo {
    /// 学生端 ID
    pub id: String,
    /// 学生端 IP 地址
    pub ip: String,
    /// 连接时间戳
    pub connected_at: u64,
}

/// 共享帧缓冲（GStreamer 管道写入，TCP 服务读取）
pub struct SharedFrame {
    /// H.264 帧数据
    data: Vec<u8>,
    /// 帧序号
    seq: u64,
    /// 最近一个可独立解码的 IDR access unit。
    /// 新客户端连接时先发送它，避免从 P 帧开始导致 Android 永远等不到 SPS/PPS。
    keyframe: Vec<u8>,
    /// 最近 IDR 的帧序号
    keyframe_seq: u64,
}

/// AAC-LC 输出固定参数（音频管道 caps 强制）。
/// 客户端据 sampleRate/channels 构造 AudioSpecificConfig (csd-0) 解码 AAC。
const AUDIO_SAMPLE_RATE: u32 = 48000;
const AUDIO_CHANNELS: u32 = 2;
/// 音频环形缓冲容量（48000/1024 ≈ 47 帧/秒，128 帧 ≈ 2.7 秒）。
/// 超出后丢弃最旧帧，保证慢客户端的音频延迟有上界。
const AUDIO_RING_CAPACITY: usize = 128;

/// 共享音频帧缓冲（音频管道写入，TCP 服务读取）
///
/// 与 SharedFrame（单帧最新值）不同，音频帧小且密集（约 21ms 一帧），
/// 只保留最新值会在发送视频大帧期间静默丢音。这里存一个有界环形队列，
/// 每个客户端用自己的 last_audio_seq 游标读取增量，互不影响。
pub struct SharedAudio {
    /// (seq, AAC access unit) 环形队列
    frames: VecDeque<(u64, Vec<u8>)>,
    /// 下一个待分配的帧序号
    next_seq: u64,
    /// 采样率（管道 caps 固定为 AUDIO_SAMPLE_RATE）
    sample_rate: u32,
    /// 声道数（管道 caps 固定为 AUDIO_CHANNELS）
    channels: u32,
    /// 音频管道是否正在产出（首个 AAC 帧到达后为 true）
    running: bool,
}

impl SharedAudio {
    fn new() -> Self {
        Self {
            frames: VecDeque::new(),
            next_seq: 0,
            sample_rate: AUDIO_SAMPLE_RATE,
            channels: AUDIO_CHANNELS,
            running: false,
        }
    }

    fn push(&mut self, data: Vec<u8>) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.frames.push_back((seq, data));
        while self.frames.len() > AUDIO_RING_CAPACITY {
            self.frames.pop_front();
        }
    }
}

/// TCP 直播服务状态
pub struct TcpStreamingState {
    /// 活跃的直播流信息
    pub active_streams: RwLock<HashMap<String, TcpLiveInfo>>,
    /// GStreamer 进程
    pub gst_processes: Mutex<HashMap<String, tokio::process::Child>>,
    /// 停止标志
    pub stop_flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// 共享帧缓冲
    pub frames: RwLock<HashMap<String, Arc<Mutex<SharedFrame>>>>,
    /// 已连接的学生端
    pub viewers: RwLock<HashMap<String, Vec<TcpViewerInfo>>>,
    /// 学生端连接计数器
    pub viewer_counters: Mutex<HashMap<String, Arc<AtomicU32>>>,
}

impl TcpStreamingState {
    pub fn new() -> Self {
        Self {
            active_streams: RwLock::new(HashMap::new()),
            gst_processes: Mutex::new(HashMap::new()),
            stop_flags: Mutex::new(HashMap::new()),
            frames: RwLock::new(HashMap::new()),
            viewers: RwLock::new(HashMap::new()),
            viewer_counters: Mutex::new(HashMap::new()),
        }
    }

    pub async fn stop_all(&self) {
        // 停止所有 GStreamer 进程
        let processes: Vec<(String, tokio::process::Child)> = {
            let mut procs = self.gst_processes.lock().unwrap_or_else(|e| e.into_inner());
            procs.drain().collect()
        };

        for (id, mut child) in processes {
            eprintln!("[TcpStreaming] 停止 GStreamer 进程: {}", id);
            crate::gst_utils::graceful_stop_async(&mut child).await;
            let _ = child.wait().await;
        }

        // 设置所有停止标志
        let flags: Vec<Arc<AtomicBool>> = {
            let f = self.stop_flags.lock().unwrap_or_else(|e| e.into_inner());
            f.values().cloned().collect()
        };
        for flag in flags {
            flag.store(true, Ordering::Relaxed);
        }

        // 清理帧缓冲
        {
            let mut frames = self.frames.write().unwrap_or_else(|e| e.into_inner());
            for (_, frame) in frames.drain() {
                let mut frame = frame.lock().unwrap_or_else(|e| e.into_inner());
                frame.data.clear();
                frame.data.shrink_to_fit();
                frame.keyframe.clear();
                frame.keyframe.shrink_to_fit();
                frame.keyframe_seq = 0;
            }
        }

        // 清理流信息
        {
            let mut streams = self.active_streams.write().unwrap_or_else(|e| e.into_inner());
            streams.clear();
        }

        eprintln!("[TcpStreaming] 所有 TCP 直播流已停止");
    }
}

// ==================== Tauri 命令 ====================

/// 开始 TCP 直播
///
/// 启动 GStreamer 屏幕采集管道，采集画布全局画面，
/// 编码为 H.264 帧写入共享缓冲区，
/// 然后启动 TCP 服务器向所有连接的学生端推送 H.264 流。
#[tauri::command]
pub async fn start_tcp_live_streaming(
    app: AppHandle,
    config: TcpLiveConfig,
) -> Result<TcpLiveInfo, String> {
    let state = app.state::<TcpStreamingState>();

    // 检查是否已在直播
    {
        let streams = state.active_streams.read().unwrap_or_else(|e| e.into_inner());
        if streams.contains_key(&config.stream_id) {
            return Ok(streams.get(&config.stream_id).cloned().ok_or("stream_id 存在但获取失败")?);
        }
    }

    eprintln!("[TcpStreaming] 开始 TCP 直播: stream_id={}", config.stream_id);

    // 1. 解析分辨率
    let (width, height) = config
        .resolution
        .split_once('x')
        .map(|(w, h)| (w.parse::<u32>().unwrap_or(1920), h.parse::<u32>().unwrap_or(1080)))
        .unwrap_or((1920, 1080));
    eprintln!(
        "[TcpStreaming] 直播配置: 输出={}x{}, 帧率={}fps, 裁剪=({},{}) {}x{}, 码率={}kbps, 窗口='{}'",
        width, height, config.framerate, config.crop_x, config.crop_y,
        config.crop_width, config.crop_height, config.bitrate_kbps, config.window_title
    );

    // 2. 创建共享帧缓冲
    let shared_frame = Arc::new(Mutex::new(SharedFrame {
        data: Vec::new(),
        seq: 0,
        keyframe: Vec::new(),
        keyframe_seq: 0,
    }));
    state
        .frames
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(config.stream_id.clone(), shared_frame.clone());

    // 3. 创建停止标志
    let stop_flag = Arc::new(AtomicBool::new(false));
    state
        .stop_flags
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(config.stream_id.clone(), stop_flag.clone());

    // 4. 创建连接计数器
    let viewer_counter = Arc::new(AtomicU32::new(0));
    state
        .viewer_counters
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(config.stream_id.clone(), viewer_counter.clone());

    // 4.5 创建共享音频缓冲。音频走独立 GStreamer 管道（独立线程）：
    //     音源/编码器运行时不可用只影响声音，绝不拖垮已验证可用的视频链路。
    let shared_audio = Arc::new(Mutex::new(SharedAudio::new()));
    let audio_wanted =
        config.enable_audio && (config.enable_system_audio || config.enable_microphone);
    if audio_wanted {
        let audio_stop = stop_flag.clone();
        let audio_buf = shared_audio.clone();
        let audio_system = config.enable_system_audio;
        let audio_mic = config.enable_microphone;
        let audio_bitrate = config.audio_bitrate_kbps;
        std::thread::spawn(move || {
            eprintln!(
                "[TcpStreaming] 启动音频管道 (系统声音={}, 麦克风={}, 码率={}kbps)",
                audio_system, audio_mic, audio_bitrate
            );
            if let Err(e) = run_gst_audio_pipeline(
                audio_system,
                audio_mic,
                audio_bitrate,
                &audio_buf,
                &audio_stop,
            ) {
                eprintln!("[TcpStreaming] ⚠️ 音频管道不可用，继续纯视频直播: {}", e);
            }
            // 无论正常退出还是失败，都让 TCP 服务停止再下发 audio-start。
            let mut buf = audio_buf.lock().unwrap_or_else(|err| err.into_inner());
            buf.running = false;
            buf.frames.clear();
        });
    } else {
        eprintln!("[TcpStreaming] 音频按配置禁用，仅推送视频");
    }

    // 5. 绑定 TCP 端口
    let listener = bind_tcp_port()?;
    let port = listener.local_addr().map_err(|e| format!("获取端口失败: {}", e))?.port();
    eprintln!("[TcpStreaming] TCP 监听端口: {}", port);

    // 6. 获取本机 IP
    let teacher_ip = get_local_ip();

    // 7. 启动 GStreamer 屏幕采集 + H.264 编码管道
    let gst_stop = stop_flag.clone();
    let gst_frame = shared_frame.clone();
    let gst_stream_id = config.stream_id.clone();
    let gst_app = app.clone();

    std::thread::spawn(move || {
        if let Err(e) = run_gst_h264_pipeline(
            &gst_stream_id,
            width,
            height,
            config.framerate,
            config.bitrate_kbps,
            config.crop_x,
            config.crop_y,
            config.crop_width,
            config.crop_height,
            gst_frame,
            gst_stop.clone(),
        ) {
            gst_stop.store(true, Ordering::Relaxed);
            eprintln!("[TcpStreaming] GStreamer 管道错误: {}", e);
            // 管道失败后立即清理对外状态，避免前端继续看到 active/正在直播。
            let state = gst_app.state::<TcpStreamingState>();
            state.active_streams.write().unwrap_or_else(|err| err.into_inner()).remove(&gst_stream_id);
            state.viewers.write().unwrap_or_else(|err| err.into_inner()).remove(&gst_stream_id);
            state.viewer_counters.lock()
                .unwrap_or_else(|err| err.into_inner())
                .remove(&gst_stream_id);
            // 通知前端管道错误
            let _ = gst_app.emit(
                "tcp_live_error",
                serde_json::json!({
                    "stream_id": gst_stream_id,
                    "error": e.to_string()
                }),
            );
        }
    });

    // 8. 启动 TCP H.264 服务（向多个学生端单播）
    let tcp_stop = stop_flag.clone();
    let tcp_frame = shared_frame.clone();
    let tcp_audio = shared_audio.clone();
    let tcp_stream_id = config.stream_id.clone();
    let tcp_viewer_counter = viewer_counter.clone();
    let tcp_app = app.clone();
    let tcp_width = width;
    let tcp_height = height;
    let tcp_framerate = config.framerate;

    std::thread::spawn(move || {
        run_tcp_h264_server(
            listener,
            tcp_frame,
            tcp_audio,
            tcp_stop,
            tcp_viewer_counter,
            &tcp_stream_id,
            tcp_app,
            tcp_width,
            tcp_height,
            tcp_framerate,
        );
    });

    // 9. 等待首个可解码 IDR，再向前端报告启动成功。
    // 否则 GStreamer 初始化失败时仍会广播 media-start，客户端只能得到黑屏。
    let ready_deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let (has_frame, has_keyframe) = {
            let frame = shared_frame.lock().unwrap_or_else(|e| e.into_inner());
            (frame.seq > 0, !frame.keyframe.is_empty())
        };
        if has_frame && has_keyframe {
            eprintln!("[TcpStreaming] 首个 H.264 IDR 已就绪");
            break;
        }
        if stop_flag.load(Ordering::Relaxed) {
            // 管道线程已报告错误，清理尚未对外发布的启动状态。
            state.frames.write().unwrap_or_else(|e| e.into_inner()).remove(&config.stream_id);
            state.stop_flags.lock().unwrap_or_else(|e| e.into_inner()).remove(&config.stream_id);
            state.viewer_counters.lock().unwrap_or_else(|e| e.into_inner()).remove(&config.stream_id);
            return Err("GStreamer H.264 管道启动失败".to_string());
        }
        if std::time::Instant::now() >= ready_deadline {
            stop_flag.store(true, Ordering::Relaxed);
            eprintln!("[TcpStreaming] 等待首个 H.264 IDR 超时");
            state.frames.write().unwrap_or_else(|e| e.into_inner()).remove(&config.stream_id);
            state.stop_flags.lock().unwrap_or_else(|e| e.into_inner()).remove(&config.stream_id);
            state.viewer_counters.lock().unwrap_or_else(|e| e.into_inner()).remove(&config.stream_id);
            return Err("GStreamer H.264 管道未产生首帧，请检查屏幕采集和 GStreamer 编码器".to_string());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    // 10. 构建直播信息
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let tcp_url = format!("tcp://{}:{}", teacher_ip, port);
    let mjpeg_url = format!("tcp://{}:{}/h264", teacher_ip, port);

    let info = TcpLiveInfo {
        stream_id: config.stream_id.clone(),
        tcp_url,
        mjpeg_url,
        port,
        viewer_count: 0,
        status: "active".to_string(),
        started_at: now,
        teacher_ip: teacher_ip.clone(),
    };

    {
        let mut streams = state.active_streams.write().unwrap_or_else(|e| e.into_inner());
        streams.insert(config.stream_id.clone(), info.clone());
    }

    // 11. 初始化学生端列表
    {
        let mut viewers = state.viewers.write().unwrap_or_else(|e| e.into_inner());
        viewers.insert(config.stream_id.clone(), Vec::new());
    }

    eprintln!("[TcpStreaming] TCP H.264 直播已启动: {} (端口: {})", info.mjpeg_url, port);
    Ok(info)
}

/// 停止 TCP 直播
#[tauri::command]
pub async fn stop_tcp_live_streaming(
    app: AppHandle,
    stream_id: String,
) -> Result<bool, String> {
    let state = app.state::<TcpStreamingState>();

    // 1. 停止 GStreamer 进程
    let child = {
        let mut processes = state.gst_processes.lock().unwrap_or_else(|e| e.into_inner());
        processes.remove(&stream_id)
    };

    if let Some(mut child) = child {
        eprintln!("[TcpStreaming] 停止 GStreamer 进程: {}", stream_id);
        crate::gst_utils::graceful_stop_async(&mut child).await;
        let _ = child.wait().await;
    }

    // 2. 设置停止标志（通知 TCP 服务线程和 GStreamer 线程退出）
    {
        let flags = state.stop_flags.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(flag) = flags.get(&stream_id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    // 3. 清理帧缓冲
    {
        let mut frames = state.frames.write().unwrap_or_else(|e| e.into_inner());
        if let Some(frame) = frames.remove(&stream_id) {
            let mut frame = frame.lock().unwrap_or_else(|e| e.into_inner());
            frame.data.clear();
            frame.data.shrink_to_fit();
            frame.keyframe.clear();
            frame.keyframe.shrink_to_fit();
            frame.keyframe_seq = 0;
        }
    }

    // 4. 清理状态
    {
        let mut streams = state.active_streams.write().unwrap_or_else(|e| e.into_inner());
        streams.remove(&stream_id);
    }
    {
        let mut viewers = state.viewers.write().unwrap_or_else(|e| e.into_inner());
        viewers.remove(&stream_id);
    }
    {
        let mut counters = state.viewer_counters.lock().unwrap_or_else(|e| e.into_inner());
        counters.remove(&stream_id);
    }

    eprintln!("[TcpStreaming] TCP 直播已停止: {}", stream_id);
    Ok(true)
}

/// 获取 TCP 直播流信息
#[tauri::command]
pub fn get_tcp_live_stream_info(
    app: AppHandle,
    stream_id: String,
) -> Result<TcpLiveInfo, String> {
    let state = app.state::<TcpStreamingState>();
    let streams = state.active_streams.read().unwrap_or_else(|e| e.into_inner());
    streams
        .get(&stream_id)
        .cloned()
        .ok_or_else(|| format!("TCP 直播流 {} 不存在", stream_id))
}

/// 获取所有 TCP 直播流
#[tauri::command]
pub fn get_all_tcp_live_streams(app: AppHandle) -> Result<Vec<TcpLiveInfo>, String> {
    let state = app.state::<TcpStreamingState>();
    let streams = state.active_streams.read().unwrap_or_else(|e| e.into_inner());
    Ok(streams.values().cloned().collect())
}

/// 获取已连接的学生端列表
#[tauri::command]
pub fn get_tcp_live_viewers(
    app: AppHandle,
    stream_id: String,
) -> Result<Vec<TcpViewerInfo>, String> {
    let state = app.state::<TcpStreamingState>();
    let viewers = state.viewers.read().unwrap_or_else(|e| e.into_inner());
    Ok(viewers.get(&stream_id).cloned().unwrap_or_default())
}

/// 学生端连接到 TCP 直播（由学生端调用）
#[tauri::command]
pub async fn connect_to_tcp_live(
    app: AppHandle,
    stream_id: String,
    student_id: String,
    server_ip: String,
    server_port: u16,
) -> Result<TcpLiveInfo, String> {
    let state = app.state::<TcpStreamingState>();

    // 检查直播流是否存在
    let info = {
        let streams = state.active_streams.read().unwrap_or_else(|e| e.into_inner());
        streams.get(&stream_id).cloned()
    };

    if let Some(mut info) = info {
        // 更新学生端地址
        info.mjpeg_url = format!("http://{}:{}/live/{}.mjpeg", server_ip, server_port, stream_id);
        info.tcp_url = format!("tcp://{}:{}", server_ip, server_port);

        // 增加观众计数
        if let Some(counter) = state.viewer_counters.lock().unwrap_or_else(|e| e.into_inner()).get(&stream_id) {
            counter.fetch_add(1, Ordering::Relaxed);
        }

        // 添加到观众列表
        let viewer = TcpViewerInfo {
            id: student_id,
            ip: server_ip.clone(),
            connected_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        };
        if let Some(viewers) = state.viewers.write().unwrap_or_else(|e| e.into_inner()).get_mut(&stream_id) {
            viewers.push(viewer);
        }

        // 通知教师端有新学生连接
        let _ = app.emit(
            "tcp_live_viewer_joined",
            serde_json::json!({
                "stream_id": stream_id,
                "viewer_count": state.viewer_counters.lock().unwrap_or_else(|e| e.into_inner()).get(&stream_id).map(|c| c.load(Ordering::Relaxed)).unwrap_or(0)
            }),
        );

        Ok(info)
    } else {
        Err(format!("TCP 直播流 {} 不存在", stream_id))
    }
}

// ==================== 内部实现 ====================

/// 绑定 TCP 端口（自动选择可用端口，范围从统一配置读取）
fn bind_tcp_port() -> Result<TcpListener, String> {
    let cfg = crate::network_config::get_config();
    let start = cfg.tcp_mjpeg.port_range_start;
    let end = cfg.tcp_mjpeg.port_range_end;
    for port in start..=end {
        if let Ok(listener) = TcpListener::bind(("0.0.0.0", port)) {
            eprintln!("[TcpStreaming] 绑定端口成功: {}", port);
            return Ok(listener);
        }
    }
    Err(format!("无可用 TCP 直播端口 ({}-{})", start, end))
}

/// 获取本机局域网 IP 地址（复用统一配置的成熟实现：虚拟网卡过滤 + 无线优先）
fn get_local_ip() -> String {
    crate::network_config::get_local_ip()
}

/// 获取主屏幕分辨率（用于计算 videobox 的 right/bottom 裁剪值）
fn get_screen_resolution() -> (u32, u32) {
    #[cfg(windows)]
    {
        use windows::Win32::Graphics::Gdi::{GetDeviceCaps, GetDC, HORZRES, VERTRES, ReleaseDC};
        use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

        unsafe {
            let hwnd = GetDesktopWindow();
            let hdc = GetDC(hwnd);
            if !hdc.is_invalid() {
                let width = GetDeviceCaps(hdc, HORZRES) as u32;
                let height = GetDeviceCaps(hdc, VERTRES) as u32;
                let _ = ReleaseDC(hwnd, hdc);
                return (width, height);
            }
        }
    }

    // 如果 Windows API 失败，尝试标准方式
    // 在 Linux 上可以用 xrandr 等方式
    #[cfg(unix)]
    {
        // Unix 平台：尝试通过 xrandr 获取（简化实现）
        if let Ok(output) = std::process::Command::new("xrandr")
            .arg("--current")
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            // 查找类似 "1920x1080" 的分辨率
            for line in stdout.lines() {
                if line.contains('*') {
                    if let Some(start) = line.find(' ') {
                        if let Some(x_pos) = line[start..].find('x') {
                            if let Ok(w) = line[start..start+x_pos].trim().parse::<u32>() {
                                if let Ok(h) = line[start+x_pos+1..].split_whitespace().next().unwrap_or("0").parse::<u32>() {
                                    return (w, h);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 最终回退
    (1920, 1080)
}

/// 运行 GStreamer 屏幕采集 → H.264 编码管道
///
/// 使用 GStreamer 采集屏幕，编码为 H.264 Annex-B 裸流，
/// 通过共享帧缓冲传递给 TCP 服务线程。
///
/// 🎯 裁剪逻辑：
/// - 使用前端传来的 crop_x, crop_y, crop_width, crop_height 精确裁剪到 .video-area 区域
/// - 如果 crop_x=0, crop_y=0, crop_width=1920, crop_height=1080（默认值），则采集全屏
/// - 使用 videocrop 元素进行精确裁剪
fn run_gst_h264_pipeline(
    _stream_id: &str,
    width: u32,
    height: u32,
    framerate: u32,
    bitrate_kbps: u32,
    crop_x: i32,
    crop_y: i32,
    crop_width: u32,
    crop_height: u32,
    shared_frame: Arc<Mutex<SharedFrame>>,
    stop_flag: Arc<AtomicBool>,
) -> Result<(), String> {
    use gstreamer::prelude::*;
    use gstreamer_app::AppSink;

    // 防止前端/配置传入 0 帧率、0 尺寸或负坐标导致 caps 协商失败。
    // 这些值在 GStreamer 中通常表现为“管道能启动但永远没有 sample”。
    let width = width.max(16);
    let height = height.max(16);
    let framerate = framerate.clamp(1, 120);
    let crop_x = crop_x.max(0);
    let crop_y = crop_y.max(0);
    let crop_width = crop_width.max(1);
    let crop_height = crop_height.max(1);

    // GStreamer 已在 main() 中全局初始化，此处不再重复调用
    // gstreamer::init() 是幂等的，但避免在子线程中调用更安全

    // 构建管道
    let pipeline = gstreamer::Pipeline::new();

    // 🎯 屏幕捕获源：直接裁剪到目标区域
    // 不依赖外部 gst-inspect 判断插件是否可用。打包/开发环境的 PATH
    // 经常不包含 gst-inspect，但 GStreamer registry 本身可能已经加载了插件。
    let d3d11_src = gstreamer::ElementFactory::make("d3d11screencapturesrc")
        .build()
        .ok();
    let use_d3d11 = d3d11_src.is_some();
    eprintln!(
        "[TcpStreaming] 屏幕采集源: {} (裁剪=({},{}) {}x{})",
        if use_d3d11 { "d3d11screencapturesrc" } else { "gdiscreencapsrc" },
        crop_x, crop_y, crop_width, crop_height
    );
    let (screen_src, use_videobox) = if let Some(src) = d3d11_src {
        // 方案 A：d3d11screencapturesrc 支持原生 crop 参数。
        // 某些旧版 GStreamer 没有 crop-* 属性；直接 set_property 会 panic，
        // 因此先检查属性，缺失时退化为全屏采集而不是让整个工作线程退出。
        let crop_props = ["crop-x", "crop-y", "crop-width", "crop-height"];
        let has_crop_props = crop_props.iter().all(|name| src.find_property(name).is_some());
        if has_crop_props {
            src.set_property("crop-x", crop_x as u32);
            src.set_property("crop-y", crop_y as u32);
            src.set_property("crop-width", crop_width);
            src.set_property("crop-height", crop_height);
        } else {
            eprintln!(
                "[TcpStreaming] d3d11screencapturesrc 不支持 crop-*，改用全屏采集"
            );
        }
        (src, false) // D3D11 全屏/原生 crop 都不需要 videobox
    } else {
        // 方案 B：gdiscreencapsrc 使用 videobox 裁剪。坐标必须是目标
        // monitor 的相对坐标；全局坐标越界时宁可全屏采集，也不要生成
        // 零尺寸 videobox 导致整条管道没有输出。
        let src = gstreamer::ElementFactory::make("gdiscreencapsrc")
            .build()
            .map_err(|e| format!("创建 gdiscreencapsrc 失败: {}", e))?;
        let (screen_width, screen_height) = get_screen_resolution();
        let crop_fits = (crop_x as u32).checked_add(crop_width)
            .map(|right| right <= screen_width)
            .unwrap_or(false)
            && (crop_y as u32).checked_add(crop_height)
                .map(|bottom| bottom <= screen_height)
                .unwrap_or(false);
        if !crop_fits {
            eprintln!(
                "[TcpStreaming] 裁剪区域超出当前显示器范围，GDI 回退改为全屏采集"
            );
        }
        (src, crop_fits)
    };

    // 视频转换
    let videoconvert1 = gstreamer::ElementFactory::make("videoconvert")
        .build()
        .map_err(|e| format!("创建 videoconvert1 失败: {}", e))?;

    // 🎯 videobox：仅在 gdiscreencapsrc 回退方案中使用
    let maybe_videobox: Option<gstreamer::Element> = if use_videobox {
        let videobox = gstreamer::ElementFactory::make("videobox")
            .build()
            .map_err(|e| format!("创建 videobox 失败: {}", e))?;

        let (screen_width, screen_height) = get_screen_resolution();
        let right_crop = if screen_width > (crop_x as u32 + crop_width) {
            screen_width - (crop_x as u32 + crop_width)
        } else {
            0
        };
        let bottom_crop = if screen_height > (crop_y as u32 + crop_height) {
            screen_height - (crop_y as u32 + crop_height)
        } else {
            0
        };

        videobox.set_property("left", crop_x as i32);
        videobox.set_property("top", crop_y as i32);
        videobox.set_property("right", right_crop as i32);
        videobox.set_property("bottom", bottom_crop as i32);
        Some(videobox)
    } else {
        None
    };

    // 缩放和帧率调整
    let videoscale = gstreamer::ElementFactory::make("videoscale")
        .build()
        .map_err(|e| format!("创建 videoscale 失败: {}", e))?;
    let videorate = gstreamer::ElementFactory::make("videorate")
        .build()
        .map_err(|e| format!("创建 videorate 失败: {}", e))?;

    // 实时源和软件编码器之间需要解耦。小容量 queue 可避免 x264 短暂
    // 背压时反向阻塞屏幕采集线程；这与 RTMP 管道的策略保持一致。
    let video_queue = gstreamer::ElementFactory::make("queue")
        .build()
        .map_err(|e| format!("创建视频 queue 失败: {}", e))?;
    video_queue.set_property("max-size-buffers", 2u32);
    video_queue.set_property_from_str("leaky", "downstream");

    // 帧率/分辨率限制
    let capsfilter = gstreamer::ElementFactory::make("capsfilter")
        .build()
        .map_err(|e| format!("创建 capsfilter 失败: {}", e))?;
    let caps = gstreamer::Caps::builder("video/x-raw")
        // 明确使用 4:2:0。否则 x264enc 可能与 videoconvert 协商出
        // High 4:4:4 (profile_idc=244)，很多 Android MediaCodec 不支持该 profile，
        // 结果就是 TCP 有帧但手机解码器黑屏。
        .field("format", "I420")
        .field("width", width as i32)
        .field("height", height as i32)
        .field("framerate", gstreamer::Fraction::new(framerate as i32, 1))
        .build();
    capsfilter.set_property("caps", &caps);

    // H.264 编码（低延迟私有协议核心）
    let x264enc = gstreamer::ElementFactory::make("x264enc")
        .build()
        .map_err(|e| format!("创建 x264enc 失败: {}", e))?;
    x264enc.set_property("bitrate", bitrate_kbps.max(400).min(20_000));
    x264enc.set_property("key-int-max", 30u32);
    // tune/speed-preset 在 gstreamer-rs 中是 GEnum/Flags，不是 gchararray。
    // 直接 set_property("tune", "zerolatency") 会在工作线程 panic，导致只
    // 广播 media-start 而永远没有首帧；使用 GStreamer 的字符串反序列化接口。
    x264enc.set_property_from_str("tune", "zerolatency");
    x264enc.set_property("bframes", 0u32);
    x264enc.set_property_from_str("speed-preset", "ultrafast");
    // x264enc 在当前 GStreamer 版本没有 insert-sps-pps 属性。
    // byte-stream=true 负责 Annex-B 格式；repeat-headers 确保每个 IDR 都携带
    // SPS/PPS，Android 端即使晚于教师端连接，也能在下一个关键帧恢复解码。
    // 不能设置不存在的 insert-sps-pps，否则 gstreamer-rs 会在线程中 panic，
    // 最终只发送 media-start 而没有视频帧。
    x264enc.set_property("byte-stream", true);
    x264enc.set_property("option-string", "repeat-headers=true");

    // appsink 接收 H.264 帧
    let appsink = gstreamer::ElementFactory::make("appsink")
        .name("sink")
        .build()
        .map_err(|e| format!("创建 appsink 失败: {}", e))?;
    let appsink = appsink
        .downcast::<AppSink>()
        .map_err(|_| "appsink 类型转换失败")?;
    appsink.set_property("emit-signals", true);
    appsink.set_property("sync", false);
    appsink.set_property("max-buffers", 2u32);
    appsink.set_property("drop", true);

    let sink_caps = gstreamer::Caps::builder("video/x-h264")
        .field("stream-format", "byte-stream")
        .field("alignment", "au")
        .build();
    appsink.set_caps(Some(&sink_caps));

    // 添加所有元素到管道
    if use_videobox {
        if let Some(ref vb) = maybe_videobox {
            pipeline
                .add_many([
                    &screen_src,
                    &videoconvert1,
                    vb,
                    &videoscale,
                    &videorate,
                    &video_queue,
                    &capsfilter,
                    &x264enc,
                    appsink.upcast_ref(),
                ])
                .map_err(|e| format!("添加元素到管道失败: {}", e))?;

            // 链接元素（含 videobox）
            gstreamer::Element::link_many([
                &screen_src,
                &videoconvert1,
                vb,
                &videoscale,
                &videorate,
                &video_queue,
                &capsfilter,
                &x264enc,
                appsink.upcast_ref(),
            ])
            .map_err(|e| format!("链接管道失败: {}", e))?;
        }
    } else {
        pipeline
            .add_many([
                &screen_src,
                &videoconvert1,
                &videoscale,
                &videorate,
                &video_queue,
                &capsfilter,
                &x264enc,
                appsink.upcast_ref(),
            ])
            .map_err(|e| format!("添加元素到管道失败: {}", e))?;

        // 链接元素（无 videobox）
        gstreamer::Element::link_many([
            &screen_src,
            &videoconvert1,
            &videoscale,
            &videorate,
            &video_queue,
            &capsfilter,
            &x264enc,
            appsink.upcast_ref(),
        ])
        .map_err(|e| format!("链接管道失败: {}", e))?;
    }

    // appsink 回调：将 H.264 帧写入共享缓冲区
    let frame_clone = shared_frame.clone();
    let stop_clone = stop_flag.clone();
    let frame_count = std::sync::atomic::AtomicU32::new(0);

    appsink.set_callbacks(
        gstreamer_app::AppSinkCallbacks::builder()
            .new_sample(move |appsink| {
                if stop_clone.load(Ordering::Relaxed) {
                    return Err(gstreamer::FlowError::Eos);
                }

                let sample = appsink.pull_sample().map_err(|_| gstreamer::FlowError::Error)?;
                let buffer = sample.buffer().ok_or(gstreamer::FlowError::Error)?;
                let map = buffer.map_readable().map_err(|_| gstreamer::FlowError::Error)?;
                let jpeg_data = map.as_slice();

                // 写入共享帧缓冲，并缓存最近一个 IDR 供晚连接的客户端使用。
                {
                    let mut frame = frame_clone.lock().unwrap_or_else(|e| e.into_inner());
                    let new_data = jpeg_data.to_vec();
                    let is_idr = annex_b_contains_nal_type(jpeg_data, 5);
                    if new_data.len() > frame.data.capacity() {
                        frame.data = new_data.clone();
                    } else {
                        frame.data.clear();
                        frame.data.extend_from_slice(jpeg_data);
                    }
                    frame.seq += 1;
                    if is_idr {
                        if new_data.len() > frame.keyframe.capacity() {
                            frame.keyframe = new_data;
                        } else {
                            frame.keyframe.clear();
                            frame.keyframe.extend_from_slice(jpeg_data);
                        }
                        frame.keyframe_seq = frame.seq;
                    }
                }

                let count = frame_count.fetch_add(1, Ordering::Relaxed) + 1;
                if count == 1 {
                    eprintln!("[TcpStreaming] GStreamer 首帧采集成功: {}B", jpeg_data.len());
                } else if count % 30 == 0 {
                    eprintln!(
                        "[TcpStreaming] GStreamer 正在采帧: 第 {} 帧 (最近一帧 {}B)",
                        count,
                        jpeg_data.len()
                    );
                }

                Ok(gstreamer::FlowSuccess::Ok)
            })
            .build(),
    );

    // 启动管道
    pipeline
        .set_state(gstreamer::State::Playing)
        .map_err(|e| format!("启动管道失败: {}", e))?;

    eprintln!(
        "[TcpStreaming] GStreamer H.264 管道已启动 (裁剪: {},{} {}x{})",
        crop_x, crop_y, crop_width, crop_height
    );

    // 监听总线消息
    let bus = pipeline.bus().ok_or("无法获取 GStreamer bus")?;
    let mut pipeline_error: Option<String> = None;
    while !stop_flag.load(Ordering::Relaxed) {
        match bus.timed_pop(gstreamer::ClockTime::from_mseconds(100)) {
            Some(msg) => match msg.view() {
                gstreamer::MessageView::Eos(..) => {
                    if !stop_flag.load(Ordering::Relaxed) {
                        pipeline_error = Some("GStreamer H.264 管道意外结束".to_string());
                    }
                    eprintln!("[TcpStreaming] GStreamer EOS");
                    break;
                }
                gstreamer::MessageView::Error(err) => {
                    let error = format!(
                        "{} ({})",
                        err.error(),
                        err.debug().map(|d| d.to_string()).unwrap_or_default()
                    );
                    eprintln!("[TcpStreaming] GStreamer 错误: {}", error);
                    pipeline_error = Some(error);
                    break;
                }
                gstreamer::MessageView::Warning(w) => {
                    eprintln!(
                        "[TcpStreaming] GStreamer 警告: {} - {}",
                        w.error(),
                        w.debug().map(|d| d.to_string()).unwrap_or_default()
                    );
                }
                _ => (),
            },
            None => continue,
        }
    }

    // 停止管道
    let _ = pipeline.set_state(gstreamer::State::Null);
    eprintln!("[TcpStreaming] GStreamer H.264 管道已停止");

    if let Some(error) = pipeline_error {
        return Err(error);
    }
    Ok(())
}

// ==================== 音频管道 ====================

/// 运行 TCP 直播的音频采集 + AAC 编码管道（与视频管道完全独立）。
///
/// 之所以用独立管道：wasapisrc “插件存在 ≠ 运行时可用”，音源在运行期
/// 打不开时会抛 bus error。混进视频管道会连带黑屏，独立后失败只掉声音。
///
/// 音源组合按配置逐级降级（系统声音 + 麦克风 → 单音源）：
/// - 系统声音: `wasapisrc loopback=true`（默认渲染设备回环 = 课件/视频声音）
/// - 麦克风:   `wasapisrc`（默认采集设备）
/// - 混音:     `audiomixer` → `avenc_aac`（AAC-LC，raw access unit，非 ADTS）
///
/// 编码输出固定 48kHz/双声道（caps 强制），客户端按此构造
/// AudioSpecificConfig (csd-0) 解码。
fn run_gst_audio_pipeline(
    enable_system_audio: bool,
    enable_microphone: bool,
    bitrate_kbps: u32,
    shared_audio: &Arc<Mutex<SharedAudio>>,
    stop_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    if !enable_system_audio && !enable_microphone {
        return Ok(());
    }

    // 插件存在性是确定性条件：缺失直接报错，不做降级重试。
    for element in ["wasapisrc", "audiomixer", "avenc_aac"] {
        if !crate::gst_utils::element_exists(element) {
            return Err(format!("缺少 GStreamer 元素: {}", element));
        }
    }

    let mut variants: Vec<(bool, bool)> = Vec::new();
    if enable_system_audio && enable_microphone {
        variants.push((true, true));
        variants.push((true, false));
        variants.push((false, true));
    } else if enable_system_audio {
        variants.push((true, false));
    } else {
        variants.push((false, true));
    }

    let mut last_error = "音频未启用".to_string();
    for (system, mic) in variants {
        if stop_flag.load(Ordering::Relaxed) {
            return Ok(());
        }
        match try_start_audio_pipeline(system, mic, bitrate_kbps, shared_audio, stop_flag) {
            Ok(()) => return Ok(()),
            Err(e) => {
                eprintln!(
                    "[TcpStreaming] 音频方案 (系统声音={}, 麦克风={}) 失败: {}",
                    system, mic, e
                );
                last_error = e;
            }
        }
    }
    Err(last_error)
}

/// 尝试启动一个具体的音源组合，成功后阻塞监控直到 stop_flag 置位。
///
/// 返回 Err 表示“启动失败”（调用方可以降级重试）；
/// 返回 Ok 表示“已正常运行并因停止而退出”。
fn try_start_audio_pipeline(
    system: bool,
    mic: bool,
    bitrate_kbps: u32,
    shared_audio: &Arc<Mutex<SharedAudio>>,
    stop_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    use gstreamer::prelude::*;
    use gstreamer_app::AppSink;

    let pipeline = gstreamer::Pipeline::new();
    let mixer = gstreamer::ElementFactory::make("audiomixer")
        .build()
        .map_err(|e| format!("创建 audiomixer 失败: {}", e))?;
    pipeline
        .add(&mixer)
        .map_err(|e| format!("添加 audiomixer 失败: {}", e))?;

    // 每路音源: SRC ! queue ! audioconvert ! audioresample ! capsfilter ! mixer.
    // capsfilter 统一为 S16LE/48kHz/双声道：mixer 输入完全一致，
    // 同时保证下发给客户端的 sampleRate/channels 与实际编码严格一致。
    for (label, enable_src) in [("system", system), ("mic", mic)] {
        if !enable_src {
            continue;
        }
        let src = gstreamer::ElementFactory::make("wasapisrc")
            .build()
            .map_err(|e| format!("创建 wasapisrc 失败: {}", e))?;
        if label == "system" {
            src.set_property("loopback", true);
        }

        // 小容量 leaky queue 解耦实时音源与编码器，避免短暂背压阻塞采集线程。
        let queue = gstreamer::ElementFactory::make("queue")
            .build()
            .map_err(|e| format!("创建音频 queue 失败: {}", e))?;
        queue.set_property("max-size-buffers", 100u32);
        queue.set_property_from_str("leaky", "downstream");

        let convert = gstreamer::ElementFactory::make("audioconvert")
            .build()
            .map_err(|e| format!("创建 audioconvert 失败: {}", e))?;
        let resample = gstreamer::ElementFactory::make("audioresample")
            .build()
            .map_err(|e| format!("创建 audioresample 失败: {}", e))?;
        let capsf = gstreamer::ElementFactory::make("capsfilter")
            .build()
            .map_err(|e| format!("创建音频 capsfilter 失败: {}", e))?;
        let caps = gstreamer::Caps::builder("audio/x-raw")
            .field("format", "S16LE")
            .field("layout", "interleaved")
            .field("rate", AUDIO_SAMPLE_RATE as i32)
            .field("channels", AUDIO_CHANNELS as i32)
            .build();
        capsf.set_property("caps", &caps);

        pipeline
            .add_many([&src, &queue, &convert, &resample, &capsf])
            .map_err(|e| format!("添加音频元素失败: {}", e))?;
        gstreamer::Element::link_many([&src, &queue, &convert, &resample, &capsf])
            .map_err(|e| format!("链接 {} 音频支路失败: {}", label, e))?;
        // Element::link 会为 audiomixer 自动请求一个新的 sink pad。
        capsf
            .link(&mixer)
            .map_err(|e| format!("链接 {} 到 audiomixer 失败: {}", label, e))?;
    }

    // mixer ! audioconvert(协商出 avenc_aac 要求的 F32LE) ! avenc_aac ! appsink
    let final_convert = gstreamer::ElementFactory::make("audioconvert")
        .build()
        .map_err(|e| format!("创建音频输出 audioconvert 失败: {}", e))?;
    let encoder = gstreamer::ElementFactory::make("avenc_aac")
        .build()
        .map_err(|e| format!("创建 avenc_aac 失败: {}", e))?;
    encoder.set_property(
        "bitrate",
        (bitrate_kbps.clamp(32, 512) * 1000) as i32,
    );

    let appsink = gstreamer::ElementFactory::make("appsink")
        .name("audio-sink")
        .build()
        .map_err(|e| format!("创建音频 appsink 失败: {}", e))?;
    let appsink = appsink
        .downcast::<AppSink>()
        .map_err(|_| "音频 appsink 类型转换失败")?;
    appsink.set_property("emit-signals", true);
    appsink.set_property("sync", false);
    appsink.set_property("max-buffers", 8u32);
    appsink.set_property("drop", true);

    pipeline
        .add_many([
            &final_convert,
            &encoder,
            appsink.upcast_ref(),
        ])
        .map_err(|e| format!("添加编码元素失败: {}", e))?;
    gstreamer::Element::link_many([
        &mixer,
        &final_convert,
        &encoder,
        appsink.upcast_ref(),
    ])
    .map_err(|e| format!("链接音频编码链失败: {}", e))?;

    // appsink 回调：AAC access unit 写入共享环形缓冲
    let audio_buf = shared_audio.clone();
    let audio_stop = stop_flag.clone();
    let audio_count = std::sync::atomic::AtomicU32::new(0);
    appsink.set_callbacks(
        gstreamer_app::AppSinkCallbacks::builder()
            .new_sample(move |appsink| {
                if audio_stop.load(Ordering::Relaxed) {
                    return Err(gstreamer::FlowError::Eos);
                }
                let sample = appsink.pull_sample().map_err(|_| gstreamer::FlowError::Error)?;
                let buffer = sample.buffer().ok_or(gstreamer::FlowError::Error)?;
                let map = buffer.map_readable().map_err(|_| gstreamer::FlowError::Error)?;
                {
                    let mut audio = audio_buf.lock().unwrap_or_else(|e| e.into_inner());
                    let was_running = audio.running;
                    audio.push(map.as_slice().to_vec());
                    if !was_running {
                        // 首个 AAC 帧 = 管道真正可用，客户端据此收到 audio-start。
                        audio.running = true;
                    }
                }
                let count = audio_count.fetch_add(1, Ordering::Relaxed) + 1;
                if count == 1 {
                    eprintln!("[TcpStreaming] 音频首帧采集成功: {}B", map.as_slice().len());
                } else if count % 500 == 0 {
                    eprintln!("[TcpStreaming] 音频正在采集: 第 {} 帧", count);
                }
                Ok(gstreamer::FlowSuccess::Ok)
            })
            .build(),
    );

    if let Err(e) = pipeline.set_state(gstreamer::State::Playing) {
        let _ = pipeline.set_state(gstreamer::State::Null);
        return Err(format!("启动音频管道失败: {}", e));
    }
    let bus = pipeline
        .bus()
        .ok_or_else(|| "无法获取音频 GStreamer bus".to_string())?;

    // 等待首个 AAC 帧确认管道真正产出（最长 4 秒）。
    // 音源运行时不可用的错误通常在启动后立刻上抛，这里捕获后交给降级逻辑。
    let ready_deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
    loop {
        if stop_flag.load(Ordering::Relaxed) {
            let _ = pipeline.set_state(gstreamer::State::Null);
            return Ok(());
        }
        match bus.timed_pop(gstreamer::ClockTime::from_mseconds(50)) {
            Some(msg) => match msg.view() {
                gstreamer::MessageView::Error(err) => {
                    let error = format!(
                        "{} ({})",
                        err.error(),
                        err.debug().map(|d| d.to_string()).unwrap_or_default()
                    );
                    let _ = pipeline.set_state(gstreamer::State::Null);
                    let mut audio = shared_audio.lock().unwrap_or_else(|e| e.into_inner());
                    audio.running = false;
                    audio.frames.clear();
                    return Err(error);
                }
                gstreamer::MessageView::Eos(..) => {
                    let _ = pipeline.set_state(gstreamer::State::Null);
                    let mut audio = shared_audio.lock().unwrap_or_else(|e| e.into_inner());
                    audio.running = false;
                    audio.frames.clear();
                    return Err("音频管道 EOS（音源不可用）".to_string());
                }
                _ => {}
            },
            None => {}
        }
        if shared_audio
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .running
        {
            break;
        }
        if std::time::Instant::now() >= ready_deadline {
            let _ = pipeline.set_state(gstreamer::State::Null);
            let mut audio = shared_audio.lock().unwrap_or_else(|e| e.into_inner());
            audio.running = false;
            audio.frames.clear();
            return Err("4 秒内没有产出音频帧（音源运行时不可用）".to_string());
        }
    }

    eprintln!(
        "[TcpStreaming] ✅ 音频管道已启动: {}Hz {}声道, 码率 {}kbps (系统声音={}, 麦克风={})",
        AUDIO_SAMPLE_RATE, AUDIO_CHANNELS, bitrate_kbps, system, mic
    );

    // 已就绪：监控总线直到停止。运行期出错只掉声音，不触碰视频链路。
    while !stop_flag.load(Ordering::Relaxed) {
        match bus.timed_pop(gstreamer::ClockTime::from_mseconds(100)) {
            Some(msg) => match msg.view() {
                gstreamer::MessageView::Error(err) => {
                    eprintln!(
                        "[TcpStreaming] ⚠️ 音频管道运行错误: {} ({})",
                        err.error(),
                        err.debug().map(|d| d.to_string()).unwrap_or_default()
                    );
                    break;
                }
                gstreamer::MessageView::Eos(..) => {
                    eprintln!("[TcpStreaming] 音频管道 EOS");
                    break;
                }
                gstreamer::MessageView::Warning(w) => {
                    eprintln!(
                        "[TcpStreaming] 音频管道警告: {} - {}",
                        w.error(),
                        w.debug().map(|d| d.to_string()).unwrap_or_default()
                    );
                }
                _ => {}
            },
            None => {}
        }
    }

    let _ = pipeline.set_state(gstreamer::State::Null);
    {
        let mut audio = shared_audio.lock().unwrap_or_else(|e| e.into_inner());
        audio.running = false;
        audio.frames.clear();
    }
    eprintln!("[TcpStreaming] 音频管道已停止");
    Ok(())
}

/// 运行 TCP H.264 推流服务器
///
/// 监听 TCP 端口，为每个连接的学生端建立独立的 H.264 推流。
/// 使用自定义 TCP 私有协议分帧：
/// [4字节总长度 LE] + [4字节JSON长度 LE] + [JSON头] + [二进制数据体]
fn run_tcp_h264_server(
    listener: TcpListener,
    shared_frame: Arc<Mutex<SharedFrame>>,
    shared_audio: Arc<Mutex<SharedAudio>>,
    stop_flag: Arc<AtomicBool>,
    viewer_counter: Arc<AtomicU32>,
    stream_id: &str,
    app: AppHandle,
    width: u32,
    height: u32,
    framerate: u32,
) {
    listener.set_nonblocking(true).ok();
    eprintln!("[TcpStreaming] TCP H.264 服务启动，等待学生端连接...");

    // 管理所有活跃的学生端连接线程
    let client_threads: Arc<Mutex<Vec<std::thread::JoinHandle<()>>>> =
        Arc::new(Mutex::new(Vec::new()));

    while !stop_flag.load(Ordering::Relaxed) {
        // 接受新连接
        match listener.accept() {
            Ok((stream, addr)) => {
                let client_ip = addr.ip().to_string();
                eprintln!("[TcpStreaming] 学生端连接: {}", client_ip);

                // 为每个学生端创建独立的推流线程（TCP 单播）
                let client_frame = shared_frame.clone();
                let client_audio = shared_audio.clone();
                let client_stop = stop_flag.clone();
                let client_counter = viewer_counter.clone();
                let client_stream_id = stream_id.to_string();
                let client_app = app.clone();

                let handle = std::thread::spawn(move || {
                    serve_h264_to_client(
                        stream,
                        &client_ip,
                        client_frame,
                        client_audio,
                        client_stop,
                        client_counter,
                        &client_stream_id,
                        client_app,
                        width,
                        height,
                        framerate,
                    );
                });

                client_threads.lock().unwrap_or_else(|e| e.into_inner()).push(handle);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                continue;
            }
            Err(e) => {
                eprintln!("[TcpStreaming] 接受连接错误: {}", e);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }

        // 定期清理已完成的客户端线程
        {
            let mut threads = client_threads.lock().unwrap_or_else(|e| e.into_inner());
            threads.retain(|t| !t.is_finished());
        }
    }

    eprintln!("[TcpStreaming] TCP H.264 服务已停止");

    // 等待所有客户端线程结束
    let threads: Vec<_> = client_threads.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
    for t in threads {
        let _ = t.join();
    }
}

/// 为单个学生端推送 H.264 流（TCP 私有协议）
///
/// 协议格式：[4字节总长度 LE] + [4字节JSON长度 LE] + [JSON头] + [二进制数据体]
/// JSON 头包含 cmd 字段区分负载类型：
/// - media-start: 下发帧率等参数
/// - video-data: H.264 Annex-B 裸流
/// - audio-start: 音频参数（AAC-LC raw，客户端据此构造 csd-0 并初始化解码器）
/// - audio-data: 单个 AAC access unit
/// - media-stop: 停止播放
fn serve_h264_to_client(
    mut stream: std::net::TcpStream,
    client_ip: &str,
    shared_frame: Arc<Mutex<SharedFrame>>,
    shared_audio: Arc<Mutex<SharedAudio>>,
    stop_flag: Arc<AtomicBool>,
    viewer_counter: Arc<AtomicU32>,
    stream_id: &str,
    app: AppHandle,
    width: u32,
    height: u32,
    framerate: u32,
) {
    // 设置 TCP_NODELAY 降低延迟
    let _ = stream.set_nodelay(true);
    // 监听 socket 是非阻塞的（用于 accept 轮询），Windows 下 accept 出来的
    // 连接会继承非阻塞模式。非阻塞 write_all 在发送缓冲填满时返回
    // WouldBlock 错误，导致推流 1 秒左右（缓冲约 500KB 写满）就误判为
    // “客户端断开”。必须显式恢复阻塞写。
    let _ = stream.set_nonblocking(false);
    // 阻塞写仍需上限：客户端假死（不再读数据）时避免发送线程永久卡死。
    // 超过 10 秒写不完即视为客户端离线。
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(10)));

    // 增加观众计数
    let count = viewer_counter.fetch_add(1, Ordering::Relaxed) + 1;
    eprintln!("[TcpStreaming] 学生端 {} 已连接，当前观众数: {}", client_ip, count);

    // 通知前端观众数量变化
    let _ = app.emit(
        "tcp_live_viewer_count_changed",
        serde_json::json!({
            "stream_id": stream_id,
            "viewer_count": count
        }),
    );

    // 发送 media-start 帧。尺寸和帧率必须来自本次实际编码配置，
    // Android 端需要用它们初始化 MediaCodec，不能固定假设 1920x1080/15fps。
    let start_json = format!(
        r#"{{"cmd":"media-start","frameRate":{},"width":{},"height":{},"codec":"avc","streamFormat":"annex-b"}}"#,
        framerate, width, height
    );
    if send_tcp_frame(&mut stream, start_json.as_bytes(), &[]).is_err() {
        eprintln!("[TcpStreaming] 发送 media-start 失败: {}", client_ip);
        return;
    }
    eprintln!("[TcpStreaming] 已向 {} 发送 media-start，等待 H.264 帧...", client_ip);

    let mut last_seq: u64 = 0;
    let mut sent_count: u32 = 0;
    // 音频游标：记录已发送到哪个 AAC 帧，audio-start 之前不发音频。
    let mut last_audio_seq: u64 = 0;
    let mut audio_start_sent = false;
    let mut audio_sent_count: u32 = 0;
    // 新客户端不能从共享缓冲区里的 P 帧开始解码。先发送缓存 IDR，
    // 如果缓存为空则等待下一帧 IDR；repeat-headers 会保证该 IDR 带 SPS/PPS。
    let mut waiting_for_keyframe = true;

    let (cached_keyframe, cached_keyframe_seq) = {
        let frame = shared_frame.lock().unwrap_or_else(|e| e.into_inner());
        (frame.keyframe.clone(), frame.keyframe_seq)
    };
    if !cached_keyframe.is_empty() {
        let video_json = r#"{"cmd":"video-data"}"#;
        if send_tcp_frame(&mut stream, video_json.as_bytes(), &cached_keyframe).is_ok() {
            last_seq = cached_keyframe_seq;
            sent_count += 1;
            eprintln!(
                "[TcpStreaming] 已向 {} 发送缓存 IDR: {}B",
                client_ip,
                cached_keyframe.len()
            );
        } else {
            eprintln!("[TcpStreaming] 学生端 {} 断开连接 (发送缓存 IDR 失败)", client_ip);
        }
    }

    // 持续推送视频帧与音频帧
    'client: while !stop_flag.load(Ordering::Relaxed) {
        // 音频管道可能晚于视频就绪，就绪后再补发 audio-start。
        // 不回放缓冲区里的历史音频：从当前序号开始，避免声音落后画面。
        if !audio_start_sent {
            let (running, sample_rate, channels, next_seq) = {
                let audio = shared_audio.lock().unwrap_or_else(|e| e.into_inner());
                (audio.running, audio.sample_rate, audio.channels, audio.next_seq)
            };
            if running {
                let audio_json = format!(
                    r#"{{"cmd":"audio-start","codec":"aac","streamFormat":"raw","sampleRate":{},"channels":{},"frameLength":1024}}"#,
                    sample_rate, channels
                );
                if let Err(e) = send_tcp_frame(&mut stream, audio_json.as_bytes(), &[]) {
                    eprintln!(
                        "[TcpStreaming] 学生端 {} 断开连接 (发送 audio-start 失败: {})",
                        client_ip, e
                    );
                    break 'client;
                }
                last_audio_seq = next_seq;
                audio_start_sent = true;
                eprintln!(
                    "[TcpStreaming] 已向 {} 发送 audio-start ({}Hz, {}声道)",
                    client_ip, sample_rate, channels
                );
            }
        }

        let mut sent_any = false;

        let frame_data = {
            let frame = shared_frame.lock().unwrap_or_else(|e| e.into_inner());
            if frame.seq > last_seq && !frame.data.is_empty() {
                last_seq = frame.seq;
                Some(frame.data.clone())
            } else {
                None
            }
        };

        if let Some(h264_data) = frame_data {
            // 在发送缓存 IDR 后，先丢弃 P 帧，直到下一个 IDR，避免参考帧链断裂。
            if waiting_for_keyframe && !annex_b_contains_nal_type(&h264_data, 5) {
                // 仍在等待 IDR：跳过该 P 帧（不计入 sent_any，稍后统一休眠）
            } else {
                waiting_for_keyframe = false;

                let video_json = r#"{"cmd":"video-data"}"#;
                if let Err(e) = send_tcp_frame(&mut stream, video_json.as_bytes(), &h264_data) {
                    // 打印具体 IO 错误（WouldBlock/连接重置/超时），便于区分
                    // “缓冲满的假断开”和真正的客户端离线。
                    eprintln!(
                        "[TcpStreaming] 学生端 {} 断开连接 (已发送 {} 帧, 写失败: {})",
                        client_ip, sent_count, e
                    );
                    break 'client;
                }
                sent_count += 1;
                sent_any = true;
                if sent_count == 1 {
                    eprintln!("[TcpStreaming] 已向 {} 发送首帧: {}B", client_ip, h264_data.len());
                } else if sent_count % 30 == 0 {
                    eprintln!(
                        "[TcpStreaming] 已向 {} 发送 {} 帧 (最近一帧 {}B)",
                        client_ip,
                        sent_count,
                        h264_data.len()
                    );
                }
            }
        }

        // 音频：把环形缓冲中所有新增 AAC 帧立即发出
        if audio_start_sent {
            let pending: Vec<(u64, Vec<u8>)> = {
                let audio = shared_audio.lock().unwrap_or_else(|e| e.into_inner());
                if audio.running {
                    audio
                        .frames
                        .iter()
                        .filter(|(seq, _)| *seq > last_audio_seq)
                        .map(|(seq, data)| (*seq, data.clone()))
                        .collect()
                } else {
                    Vec::new()
                }
            };
            for (seq, aac) in pending {
                last_audio_seq = seq;
                let audio_json = r#"{"cmd":"audio-data"}"#;
                if let Err(e) = send_tcp_frame(&mut stream, audio_json.as_bytes(), &aac) {
                    eprintln!(
                        "[TcpStreaming] 学生端 {} 断开连接 (已发送 {} 帧音频, 写失败: {})",
                        client_ip, audio_sent_count, e
                    );
                    break 'client;
                }
                audio_sent_count += 1;
                sent_any = true;
            }
        }

        if !sent_any {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    eprintln!(
        "[TcpStreaming] 停止向 {} 推流 (视频 {} 帧, 音频 {} 帧)",
        client_ip, sent_count, audio_sent_count
    );

    // 发送 media-stop 帧
    let stop_json = r#"{"cmd":"media-stop"}"#;
    let _ = send_tcp_frame(&mut stream, stop_json.as_bytes(), &[]);

    // 减少观众计数
    let count = viewer_counter.fetch_sub(1, Ordering::Relaxed) - 1;
    eprintln!("[TcpStreaming] 学生端 {} 已断开，当前观众数: {}", client_ip, count);

    let _ = app.emit(
        "tcp_live_viewer_count_changed",
        serde_json::json!({
            "stream_id": stream_id,
            "viewer_count": count
        }),
    );

    let _ = stream.shutdown(std::net::Shutdown::Both);
}

/// 检查 Annex-B 数据中是否包含指定类型的 NAL 单元。
fn annex_b_contains_nal_type(data: &[u8], target_type: u8) -> bool {
    let mut i = 0usize;
    while i + 3 <= data.len() {
        let code_len = if i + 4 <= data.len()
            && data[i] == 0
            && data[i + 1] == 0
            && data[i + 2] == 0
            && data[i + 3] == 1
        {
            4
        } else if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            3
        } else {
            i += 1;
            continue;
        };

        let nal_start = i + code_len;
        if nal_start < data.len() && (data[nal_start] & 0x1f) == target_type {
            return true;
        }
        i = nal_start;
    }
    false
}

/// 发送 TCP 私有协议帧
///
/// 帧格式：[4字节总长度 LE] + [4字节JSON长度 LE] + [JSON头] + [数据体]
fn send_tcp_frame(
    stream: &mut std::net::TcpStream,
    json: &[u8],
    data: &[u8],
) -> std::io::Result<()> {
    let json_len = json.len() as u32;
    let total_len = (4 + 4 + json.len() + data.len()) as u32;

    stream.write_all(&total_len.to_le_bytes())?;
    stream.write_all(&json_len.to_le_bytes())?;
    stream.write_all(json)?;
    stream.write_all(data)?;

    Ok(())
}

// ==================== 测试命令 ====================

/// 测试 TCP 直播服务连通性
#[tauri::command]
pub fn test_tcp_live_connection(
    host: String,
    port: u16,
) -> Result<bool, String> {
    let addr = format!("{}:{}", host, port);
    match std::net::TcpStream::connect_timeout(
        &addr.parse().map_err(|e: std::net::AddrParseError| format!("地址解析失败: {}", e))?,
        std::time::Duration::from_secs(3),
    ) {
        Ok(_) => Ok(true),
        Err(e) => Err(format!("连接 {} 失败: {}", addr, e)),
    }
}
