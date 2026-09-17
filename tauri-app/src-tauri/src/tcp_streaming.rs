//! TCP 直播服务模块
//!
//! 教师端通过 TCP/IP 单播将画布全局画面直播到多个学生端。
//! 协议流程：
//! 1. 教师端点击"开始直播" → GStreamer 屏幕采集 → MJPEG 编码
//! 2. 启动 TCP 监听端口（默认 19000），等待学生端连接
//! 3. 每个学生端连接后，独立推送 MJPEG 帧（HTTP multipart/x-mixed-replace）
//! 4. 学生端强制接收并全屏显示
//! 5. 支持多个学生端同时连接（单播，每个连接独立推送）
//!
//! 传输协议：TCP/IP 单播
//! 数据格式：HTTP MJPEG 流（multipart/x-mixed-replace）
//! 学生端播放：浏览器 <img> 标签或 fetch + Blob URL

#![cfg(feature = "gstreamer-decoder")]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::net::TcpListener;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    Arc, Mutex, RwLock,
};
use tauri::{AppHandle, Emitter, Manager};

// ==================== 配置常量 ====================

/// TCP 直播服务默认端口
const DEFAULT_TCP_LIVE_PORT: u16 = 19000;

/// TCP 直播服务端口范围（端口冲突时自动递增）
const TCP_LIVE_PORT_START: u16 = 19000;
const TCP_LIVE_PORT_END: u16 = 19099;

/// MJPEG 帧边界标识
const MJPEG_BOUNDARY: &str = "tcp_live_boundary";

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
    /// MJPEG HTTP 流地址（浏览器直接访问）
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
    /// JPEG 帧数据
    data: Vec<u8>,
    /// 帧序号
    seq: u64,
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
/// 编码为 MJPEG 帧写入共享缓冲区，
/// 然后启动 TCP 服务器向所有连接的学生端推送 MJPEG 流。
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
            return Ok(streams.get(&config.stream_id).unwrap().clone());
        }
    }

    eprintln!("[TcpStreaming] 开始 TCP 直播: stream_id={}", config.stream_id);

    // 1. 解析分辨率
    let (width, height) = config
        .resolution
        .split_once('x')
        .map(|(w, h)| (w.parse::<u32>().unwrap_or(1920), h.parse::<u32>().unwrap_or(1080)))
        .unwrap_or((1920, 1080));

    // 2. 创建共享帧缓冲
    let shared_frame = Arc::new(Mutex::new(SharedFrame {
        data: Vec::new(),
        seq: 0,
    }));
    state
        .frames
        .write()
        .unwrap()
        .insert(config.stream_id.clone(), shared_frame.clone());

    // 3. 创建停止标志
    let stop_flag = Arc::new(AtomicBool::new(false));
    state
        .stop_flags
        .lock()
        .unwrap()
        .insert(config.stream_id.clone(), stop_flag.clone());

    // 4. 创建连接计数器
    let viewer_counter = Arc::new(AtomicU32::new(0));
    state
        .viewer_counters
        .lock()
        .unwrap()
        .insert(config.stream_id.clone(), viewer_counter.clone());

    // 5. 绑定 TCP 端口
    let listener = bind_tcp_port()?;
    let port = listener.local_addr().map_err(|e| format!("获取端口失败: {}", e))?.port();
    eprintln!("[TcpStreaming] TCP 监听端口: {}", port);

    // 6. 获取本机 IP
    let teacher_ip = get_local_ip();

    // 7. 启动 GStreamer 屏幕采集 + MJPEG 编码管道
    let gst_stop = stop_flag.clone();
    let gst_frame = shared_frame.clone();
    let gst_stream_id = config.stream_id.clone();
    let gst_app = app.clone();

    std::thread::spawn(move || {
        if let Err(e) = run_gst_mjpeg_pipeline(
            &gst_stream_id,
            width,
            height,
            config.framerate,
            config.crop_x,
            config.crop_y,
            config.crop_width,
            config.crop_height,
            gst_frame,
            gst_stop,
        ) {
            eprintln!("[TcpStreaming] GStreamer 管道错误: {}", e);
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

    // 8. 启动 TCP MJPEG 服务（向多个学生端单播）
    let tcp_stop = stop_flag.clone();
    let tcp_frame = shared_frame.clone();
    let tcp_stream_id = config.stream_id.clone();
    let tcp_viewer_counter = viewer_counter.clone();
    let tcp_app = app.clone();

    std::thread::spawn(move || {
        run_tcp_mjpeg_server(
            listener,
            tcp_frame,
            tcp_stop,
            tcp_viewer_counter,
            &tcp_stream_id,
            tcp_app,
        );
    });

    // 9. 构建直播信息
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let tcp_url = format!("tcp://{}:{}", teacher_ip, port);
    let mjpeg_url = format!("http://{}:{}/live/{}.mjpeg", teacher_ip, port, config.stream_id);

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

    // 10. 初始化学生端列表
    {
        let mut viewers = state.viewers.write().unwrap_or_else(|e| e.into_inner());
        viewers.insert(config.stream_id.clone(), Vec::new());
    }

    eprintln!("[TcpStreaming] TCP 直播已启动: {} (端口: {})", info.mjpeg_url, port);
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

/// 绑定 TCP 端口（自动选择可用端口）
fn bind_tcp_port() -> Result<TcpListener, String> {
    for port in TCP_LIVE_PORT_START..=TCP_LIVE_PORT_END {
        if let Ok(listener) = TcpListener::bind(("0.0.0.0", port)) {
            eprintln!("[TcpStreaming] 绑定端口成功: {}", port);
            return Ok(listener);
        }
    }
    Err("无可用 TCP 直播端口 (19000-19099)".to_string())
}

/// 获取本机局域网 IP 地址
fn get_local_ip() -> String {
    // 尝试通过 UDP socket 获取本机 IP
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        // 连接到公共 DNS（不会真正发送数据）
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    // 回退到 127.0.0.1
    "127.0.0.1".to_string()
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

/// 运行 GStreamer 屏幕采集 → MJPEG 编码管道
///
/// 使用 GStreamer CLI (gst-launch-1.0) 采集屏幕，编码为 JPEG，
/// 通过共享帧缓冲传递给 TCP 服务线程。
/// 
/// 🎯 裁剪逻辑：
/// - 使用前端传来的 crop_x, crop_y, crop_width, crop_height 精确裁剪到 .video-area 区域
/// - 如果 crop_x=0, crop_y=0, crop_width=1920, crop_height=1080（默认值），则采集全屏
/// - 使用 videocrop 元素进行精确裁剪
fn run_gst_mjpeg_pipeline(
    _stream_id: &str,
    width: u32,
    height: u32,
    framerate: u32,
    crop_x: i32,
    crop_y: i32,
    crop_width: u32,
    crop_height: u32,
    shared_frame: Arc<Mutex<SharedFrame>>,
    stop_flag: Arc<AtomicBool>,
) -> Result<(), String> {
    use gstreamer::prelude::*;
    use gstreamer_app::AppSink;

    // GStreamer 已在 main() 中全局初始化，此处不再重复调用
    // gstreamer::init() 是幂等的，但避免在子线程中调用更安全

    // 构建管道
    let pipeline = gstreamer::Pipeline::new();

    // 🎯 屏幕捕获源：直接裁剪到目标区域
    let use_d3d11 = crate::gst_utils::element_exists("d3d11screencapturesrc");
    let (screen_src, use_videobox) = if use_d3d11 {
        // 方案 A：d3d11screencapturesrc 支持原生 crop 参数
        let src = gstreamer::ElementFactory::make("d3d11screencapturesrc")
            .build()
            .map_err(|e| format!("创建 d3d11screencapturesrc 失败: {}", e))?;
        src.set_property("crop-x", crop_x as i32);
        src.set_property("crop-y", crop_y as i32);
        src.set_property("crop-width", crop_width as i32);
        src.set_property("crop-height", crop_height as i32);
        (src, false) // 不需要 videobox
    } else {
        // 方案 B：gdiscreencapsrc 不支持 crop 参数，后面用 videobox 裁剪
        let src = gstreamer::ElementFactory::make("gdiscreencapsrc")
            .build()
            .map_err(|e| format!("创建 gdiscreencapsrc 失败: {}", e))?;
        (src, true) // 需要 videobox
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

    // 帧率/分辨率限制
    let capsfilter = gstreamer::ElementFactory::make("capsfilter")
        .build()
        .map_err(|e| format!("创建 capsfilter 失败: {}", e))?;
    let caps = gstreamer::Caps::builder("video/x-raw")
        .field("width", width as i32)
        .field("height", height as i32)
        .field("framerate", gstreamer::Fraction::new(framerate as i32, 1))
        .build();
    capsfilter.set_property("caps", &caps);

    // JPEG 编码（MJPEG 流核心）
    let jpegenc = gstreamer::ElementFactory::make("jpegenc")
        .build()
        .map_err(|e| format!("创建 jpegenc 失败: {}", e))?;
    jpegenc.set_property("quality", 75i32); // 质量 75%，平衡画质与带宽

    // appsink 接收 JPEG 帧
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

    let sink_caps = gstreamer::Caps::builder("image/jpeg").build();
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
                    &capsfilter,
                    &jpegenc,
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
                &capsfilter,
                &jpegenc,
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
                &capsfilter,
                &jpegenc,
                appsink.upcast_ref(),
            ])
            .map_err(|e| format!("添加元素到管道失败: {}", e))?;

        // 链接元素（无 videobox）
        gstreamer::Element::link_many([
            &screen_src,
            &videoconvert1,
            &videoscale,
            &videorate,
            &capsfilter,
            &jpegenc,
            appsink.upcast_ref(),
        ])
        .map_err(|e| format!("链接管道失败: {}", e))?;
    }

    // appsink 回调：将 JPEG 帧写入共享缓冲区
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

                // 写入共享帧缓冲
                {
                    let mut frame = frame_clone.lock().unwrap_or_else(|e| e.into_inner());
                    let new_data = jpeg_data.to_vec();
                    if new_data.len() > frame.data.capacity() {
                        frame.data = new_data;
                    } else {
                        frame.data.clear();
                        frame.data.extend_from_slice(jpeg_data);
                    }
                    frame.seq += 1;
                }

                let count = frame_count.fetch_add(1, Ordering::Relaxed) + 1;
                if count == 1 {
                    eprintln!("[TcpStreaming] 首帧采集成功: {}B", jpeg_data.len());
                }

                Ok(gstreamer::FlowSuccess::Ok)
            })
            .build(),
    );

    // 启动管道
    pipeline
        .set_state(gstreamer::State::Playing)
        .map_err(|e| format!("启动管道失败: {}", e))?;

    eprintln!("[TcpStreaming] GStreamer MJPEG 管道已启动 (裁剪: {},{} {}x{})", 
        crop_x, crop_y, crop_width, crop_height);

    // 监听总线消息
    let bus = pipeline.bus().ok_or("无法获取 GStreamer bus")?;
    while !stop_flag.load(Ordering::Relaxed) {
        match bus.timed_pop(gstreamer::ClockTime::from_mseconds(100)) {
            Some(msg) => match msg.view() {
                gstreamer::MessageView::Eos(..) => {
                    eprintln!("[TcpStreaming] GStreamer EOS");
                    break;
                }
                gstreamer::MessageView::Error(err) => {
                    eprintln!("[TcpStreaming] GStreamer 错误: {}", err.error());
                    break;
                }
                _ => (),
            },
            None => continue,
        }
    }

    // 停止管道
    let _ = pipeline.set_state(gstreamer::State::Null);
    eprintln!("[TcpStreaming] GStreamer MJPEG 管道已停止");

    Ok(())
}

/// 运行 TCP MJPEG 推流服务器
///
/// 监听 TCP 端口，为每个连接的学生端建立独立的 MJPEG 推流。
/// 每个学生端连接后，服务端发送 HTTP 响应头，
/// 然后持续推送 JPEG 帧（multipart/x-mixed-replace 格式）。
fn run_tcp_mjpeg_server(
    listener: TcpListener,
    shared_frame: Arc<Mutex<SharedFrame>>,
    stop_flag: Arc<AtomicBool>,
    viewer_counter: Arc<AtomicU32>,
    stream_id: &str,
    app: AppHandle,
) {
    listener.set_nonblocking(true).ok();
    eprintln!("[TcpStreaming] TCP MJPEG 服务启动，等待学生端连接...");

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
                let client_stop = stop_flag.clone();
                let client_counter = viewer_counter.clone();
                let client_stream_id = stream_id.to_string();
                let client_app = app.clone();

                let handle = std::thread::spawn(move || {
                    serve_mjpeg_to_client(
                        stream,
                        &client_ip,
                        client_frame,
                        client_stop,
                        client_counter,
                        &client_stream_id,
                        client_app,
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

    eprintln!("[TcpStreaming] TCP MJPEG 服务已停止");

    // 等待所有客户端线程结束
    let threads: Vec<_> = client_threads.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
    for t in threads {
        let _ = t.join();
    }
}

/// 为单个学生端推送 MJPEG 流（TCP 单播）
///
/// 协议：HTTP 1.1 multipart/x-mixed-replace
/// 学生端可以直接用浏览器 <img> 标签或 fetch 请求获取画面。
fn serve_mjpeg_to_client(
    mut stream: std::net::TcpStream,
    client_ip: &str,
    shared_frame: Arc<Mutex<SharedFrame>>,
    stop_flag: Arc<AtomicBool>,
    viewer_counter: Arc<AtomicU32>,
    stream_id: &str,
    app: AppHandle,
) {
    // 读取 HTTP 请求（忽略内容，只用于触发响应）
    let mut buf = [0u8; 1024];
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let _ = stream.peek(&mut buf);

    // 发送 HTTP 响应头
    let header = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: multipart/x-mixed-replace; boundary={}\r\n\
         Cache-Control: no-cache, no-store, must-revalidate\r\n\
         Connection: keep-alive\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, OPTIONS\r\n\
         Access-Control-Allow-Headers: *\r\n\r\n",
        MJPEG_BOUNDARY
    );

    if stream.write_all(header.as_bytes()).is_err() {
        eprintln!("[TcpStreaming] 发送 HTTP 头失败: {}", client_ip);
        return;
    }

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

    // 设置 TCP_NODELAY 降低延迟
    let _ = stream.set_nodelay(true);

    let mut last_seq: u64 = 0;

    // 持续推送 MJPEG 帧
    while !stop_flag.load(Ordering::Relaxed) {
        // 从共享缓冲区读取最新帧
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
            // 发送 MJPEG 分隔符和帧数据
            let part = format!(
                "--{}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                MJPEG_BOUNDARY,
                jpeg.len()
            );

            if stream.write_all(part.as_bytes()).is_err()
                || stream.write_all(&jpeg).is_err()
                || stream.write_all(b"\r\n").is_err()
            {
                eprintln!("[TcpStreaming] 学生端 {} 断开连接", client_ip);
                break;
            }

            // 帧间隔：根据帧率计算，默认 30fps → ~33ms
            std::thread::sleep(std::time::Duration::from_millis(15));
        } else {
            // 无新帧，短暂等待
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    // 减少观众计数
    let count = viewer_counter.fetch_sub(1, Ordering::Relaxed) - 1;
    eprintln!("[TcpStreaming] 学生端 {} 已断开，当前观众数: {}", client_ip, count);

    // 通知前端观众数量变化
    let _ = app.emit(
        "tcp_live_viewer_count_changed",
        serde_json::json!({
            "stream_id": stream_id,
            "viewer_count": count
        }),
    );

    // 关闭连接
    let _ = stream.shutdown(std::net::Shutdown::Both);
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
