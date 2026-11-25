//! 手机屏幕/摄像头投屏模块（纯 WiFi 连接）
//!
//! 通过 ADB 无线调试 (TCP/IP) 实现手机屏幕镜像。
//! 支持多设备同时投屏，每个设备有独立的流 ID 和处理管道。

use std::collections::HashMap;
use std::env;
use std::path::Path;
use std::process::Stdio;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;
use tokio::process::Command;
use futures::future::join_all;

use crate::gst_utils;
use crate::stream_proxy::{StreamMeta, StreamState, StreamType, MobileScreenOptions};
use crate::zlmediakit_manager::ZLMediaKitState;

// ==================== 常量与枚举 ====================

/// WiFi ADB 默认端口
const DEFAULT_ADB_PORT: u16 = 5555;

/// 默认分辨率
const DEFAULT_RESOLUTION: &str = "1920x1080";
/// 最小支持分辨率（允许更低分辨率，仅做下限保护）
const MIN_WIDTH: u32 = 320;
const MIN_HEIGHT: u32 = 240;
/// 推荐分辨率
const REC_WIDTH: u32 = 1280;
const REC_HEIGHT: u32 = 720;
/// 默认帧率
const DEFAULT_FRAMERATE: u32 = 30;
/// 默认码率 (kbps)
const DEFAULT_BITRATE: u32 = 4000;

/// 捕获类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureType {
    Screen,
    Camera, // 当前仍为屏幕录制，待后续实现真实摄像头
}

/// 连接类型（仅支持 WiFi）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionType {
    Wifi,
}

/// 捕获状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureStatus {
    Starting,
    Active,
    Stopped,
    Error,
}

// ==================== 数据结构 ====================

/// ADB 设备信息
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AdbDevice {
    pub serial: String,
    pub status: String,
    pub product: Option<String>,
    pub model: Option<String>,
}

/// 手机屏幕捕获状态
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MobileScreenStatus {
    pub stream_id: String,
    pub capture_type: CaptureType,
    pub connection_type: ConnectionType,
    pub status: CaptureStatus,
    pub device_ip: Option<String>,
    pub adb_port: u16,
    pub flv_url: String,
    pub ws_flv_url: String,
    pub webrtc_url: String,
    pub error_message: Option<String>,
}

/// 投屏会话信息（二维码扫码/WebRTC 推流模式）
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CastSession {
    pub session_id: String,
    pub stream_id: String,
    pub device_name: Option<String>,
    pub status: CastSessionStatus,
    pub webrtc_push_url: String,
    pub flv_url: String,
    pub ws_flv_url: String,
    pub webrtc_play_url: String,
    pub created_at: u64,
}

/// 投屏会话状态
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CastSessionStatus {
    Waiting,   // 等待手机扫码/连接
    Connected, // 手机已连接并推流
    Disconnected, // 手机已断开
}

/// 手机屏幕状态管理器
pub struct MobileScreenState {
    pub active_captures: Mutex<HashMap<String, MobileScreenStatus>>,
    pub adb_processes: Mutex<HashMap<String, tokio::process::Child>>,
    pub gst_processes: Mutex<HashMap<String, tokio::process::Child>>,
    /// ADB→GStreamer 数据转发任务句柄，停止时用于取消任务避免资源泄漏
    pub forward_tasks: Mutex<HashMap<String, tokio::task::JoinHandle<()>>>,
    /// 二维码/WebRTC 投屏会话
    pub cast_sessions: Mutex<HashMap<String, CastSession>>,
}

impl MobileScreenState {
    pub fn new() -> Self {
        Self {
            active_captures: Mutex::new(HashMap::new()),
            adb_processes: Mutex::new(HashMap::new()),
            gst_processes: Mutex::new(HashMap::new()),
            forward_tasks: Mutex::new(HashMap::new()),
            cast_sessions: Mutex::new(HashMap::new()),
        }
    }
}

// ==================== ADB 辅助函数 ====================

/// 查找 ADB 可执行文件路径
/// 按优先级查找：
/// 1. 应用程序目录下的 tools/adb.exe (Windows) 或 tools/adb (Linux)
/// 2. 常见的 Android SDK 路径
/// 3. 用户主目录下的 Android SDK 路径
fn find_adb() -> Result<String, String> {
    let adb_exe = if cfg!(target_os = "windows") {
        "adb.exe"
    } else {
        "adb"
    };

    let exe_path = std::env::current_exe()
        .map_err(|e| format!("无法获取应用程序路径: {}", e))?;
    let app_dir = exe_path.parent()
        .ok_or("无法获取应用程序目录")?;

    let search_paths = vec![
        app_dir.join("tools").join(&adb_exe),
        app_dir.join("tools").join("platform-tools").join(&adb_exe),
        app_dir.parent().unwrap_or(app_dir).join("tools").join(&adb_exe),
        app_dir.parent().unwrap_or(app_dir).join("tools").join("platform-tools").join(&adb_exe),
        app_dir.parent().unwrap_or(app_dir).parent().unwrap_or(app_dir).join("tools").join(&adb_exe),
        app_dir.parent().unwrap_or(app_dir).parent().unwrap_or(app_dir).join("tools").join("platform-tools").join(&adb_exe),
    ];

    for path in search_paths {
        if path.exists() {
            return Ok(path.to_string_lossy().to_string());
        }
    }

    if let Ok(local_appdata) = env::var("LOCALAPPDATA") {
        let path = Path::new(&local_appdata).join("Android").join("Sdk").join("platform-tools").join(&adb_exe);
        if path.exists() {
            return Ok(path.to_string_lossy().to_string());
        }
    }

    if let Ok(program_files) = env::var("PROGRAMFILES") {
        let path = Path::new(&program_files).join("Android").join("Sdk").join("platform-tools").join(&adb_exe);
        if path.exists() {
            return Ok(path.to_string_lossy().to_string());
        }
    }

    if let Ok(home_dir) = env::var("HOME") {
        let home_paths = vec![
            Path::new(&home_dir).join("Android").join("Sdk").join("platform-tools").join(&adb_exe),
        ];
        for path in home_paths {
            if path.exists() {
                return Ok(path.to_string_lossy().to_string());
            }
        }
    }

    Err("ADB 未找到，请安装 Android Platform Tools 并配置环境变量。下载地址：https://developer.android.com/studio/releases/platform-tools".to_string())
}

/// 执行 ADB 命令，返回 stdout 或错误
async fn run_adb_command(args: &[&str]) -> Result<String, String> {
    let adb_path = find_adb()?;
    let mut cmd = Command::new(&adb_path);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {

        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let output = cmd
        .output()
        .await
        .map_err(|e| {
            let adb_path_display = if adb_path == "adb" { "adb (系统 PATH)" } else { &adb_path };
            format!("ADB 命令执行失败: {} (路径: {})", e, adb_path_display)
        })?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !output.status.success() {
        // 有些命令（如 connect）成功时也可能输出到 stderr，但此处按标准处理
        return Err(format!("ADB 错误: {}", stderr));
    }

    Ok(stdout)
}

/// 连接 WiFi 设备
async fn adb_connect(ip: &str, port: u16) -> Result<(), String> {
    let addr = format!("{}:{}", ip, port);
    let output = run_adb_command(&["connect", &addr]).await?;
    if output.contains("connected") || output.contains("already connected") {
        Ok(())
    } else {
        Err(format!("ADB 连接失败: {}", output))
    }
}

/// 断开 WiFi 设备（可选）
pub async fn adb_disconnect(ip: &str, port: u16) -> Result<(), String> {
    let addr = format!("{}:{}", ip, port);
    let output = run_adb_command(&["disconnect", &addr]).await?;
    if output.contains("disconnected") {
        Ok(())
    } else {
        Err(format!("ADB 断开失败: {}", output))
    }
}

/// 验证并规范化分辨率
/// 允许用户指定的任意合理分辨率，仅对极低值做下限保护
fn validate_resolution(resolution: &str) -> String {
    if let Some((w_str, h_str)) = resolution.split_once('x') {
        if let (Ok(mut width), Ok(mut height)) = (w_str.parse::<u32>(), h_str.parse::<u32>()) {
            if width < MIN_WIDTH {
                log::warn!("[投屏] 分辨率宽度过低 {}，调整为推荐值 {}", width, REC_WIDTH);
                width = REC_WIDTH;
            }
            if height < MIN_HEIGHT {
                log::warn!("[投屏] 分辨率高度过低 {}，调整为推荐值 {}", height, REC_HEIGHT);
                height = REC_HEIGHT;
            }
            return format!("{}x{}", width, height);
        }
    }
    DEFAULT_RESOLUTION.to_string()
}

// ==================== 核心投屏启动逻辑 ====================

/// 通用 WiFi 投屏启动函数
async fn start_wifi_capture_impl(
    state: &StreamState,
    mobile_state: &MobileScreenState,
    stream_id: &str,
    device_ip: &str,
    adb_port: u16,
    capture_type: CaptureType,
    resolution: &str,
    _framerate: u32,
    bitrate_kbps: u32,
) -> Result<StreamMeta, String> {
    log::info!(
        "[WiFi投屏] 启动捕获: stream={}, ip={}, type={:?}, resolution={}",
        stream_id, device_ip, capture_type, resolution
    );

    // 1. 连接设备
    adb_connect(device_ip, adb_port).await?;

    // 2. 构建 ADB 命令（通过 exec-out 直接输出 H.264）
    let device_serial = format!("{}:{}", device_ip, adb_port);
    let (width, height) = resolution
        .split_once('x')
        .map(|(w, h)| (w.parse::<u32>().unwrap_or(MIN_WIDTH), h.parse::<u32>().unwrap_or(MIN_HEIGHT)))
        .unwrap_or((MIN_WIDTH, MIN_HEIGHT));

    // 注意：当前摄像头类型仍使用 screenrecord，实际录制的是屏幕
    // 真正摄像头采集需要额外的 Android 端应用支持，后续可扩展
    let adb_args = vec![
        "-s".to_string(),
        device_serial.clone(),
        "exec-out".to_string(),
        "screenrecord".to_string(),
        "--size".to_string(),
        format!("{}x{}", width, height),
        "--bit-rate".to_string(),
        (bitrate_kbps * 1000).to_string(),
        "--output-format".to_string(),
        "h264".to_string(),
        "-".to_string(), // 输出到 stdout
    ];

    // 3. 启动 ADB 子进程
    let adb_path = find_adb()?;
    let mut adb_cmd = Command::new(&adb_path);
    adb_cmd.args(&adb_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {

        adb_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut adb_child = adb_cmd
        .spawn()
        .map_err(|e| {
            let adb_path_display = if adb_path == "adb" { "adb (系统 PATH)" } else { &adb_path };
            format!("启动 ADB screenrecord 失败: {} (路径: {})", e, adb_path_display)
        })?;

    // 4. 获取子进程 stdout（用于管道转发到 GStreamer）
    let stdout_fd = adb_child.stdout.take().ok_or("无法获取 ADB 输出管道")?;

    // 5. 构建 GStreamer 管道：fdsrc 读取 stdin → h264parse → flvmux → rtmpsink
    let rtmp_url = format!("rtmp://{}/live/{}", state.zlmediakit_host, stream_id);
    let location_arg = format!("location={}", rtmp_url);
    let gst_pipeline_args = vec![
        "fdsrc".to_string(), "blocksize=65536".to_string(), "fd=0".to_string(),
        "!".to_string(), "h264parse".to_string(),
        "!".to_string(), "flvmux".to_string(), "name=mux".to_string(), "streamable=true".to_string(),
        "!".to_string(), "rtmpsink".to_string(), location_arg,
    ];

    // 6. 使用 gst_utils 查找 gst-launch-1.0 并启动 GStreamer 进程
    let _gst_launch_path = gst_utils::find_gst_launch()
        .map_err(|e| format!("GStreamer 未安装或未找到: {}。请安装 GStreamer 后重试", e))?;

    let mut gst_cmd = gst_utils::build_gst_command_async(&gst_pipeline_args)
        .map_err(|e| format!("构建 GStreamer 命令失败: {}", e))?;
    #[cfg(target_os = "windows")]
    {

        gst_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut gst_child = gst_cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 GStreamer 管道失败: {}", e))?;

    let gst_stdin = gst_child.stdin.take().ok_or("无法获取 GStreamer stdin")?;

    // 7. 启动异步转发任务：ADB stdout → GStreamer stdin
    let adb_stdout = stdout_fd;

    let forward_task = tokio::spawn(async move {
        let mut adb_stdout = adb_stdout;
        let mut gst_stdin = gst_stdin;
        match tokio::io::copy(&mut adb_stdout, &mut gst_stdin).await {
            Ok(bytes) => log::debug!("[投屏] 数据转发完成，共 {} 字节", bytes),
            Err(e) => log::error!("[投屏] 数据转发错误: {}", e),
        }
    });

    // 存储转发任务句柄到状态，停止时可取消
    {
        let mut fwd_tasks = mobile_state.forward_tasks.lock().await;
        fwd_tasks.insert(stream_id.to_string(), forward_task);
    }

    // 存储子进程到状态
    {
        let mut adb_procs = mobile_state.adb_processes.lock().await;
        adb_procs.insert(stream_id.to_string(), adb_child);
    }
    {
        let mut gst_procs = mobile_state.gst_processes.lock().await;
        gst_procs.insert(stream_id.to_string(), gst_child);
    }

    // 等待几秒让流建立
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

    // 构建返回信息
    let flv_url = format!(
        "http://{}:{}/live/{}.live.flv",
        state.zlmediakit_host, state.zlmediakit_port, stream_id
    );
    let ws_flv_url = format!(
        "ws://{}:{}/live/{}.live.flv",
        state.zlmediakit_host, state.zlmediakit_port, stream_id
    );
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        state.zlmediakit_host, state.zlmediakit_port, stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("时间错误: {}", e))?
        .as_secs();

    let meta = StreamMeta {
        id: stream_id.to_string(),
        stream_type: StreamType::MobileScreen,
        source_url: format!("adb://{}/screenrecord", device_serial),
        flv_url: flv_url.clone(),
        webrtc_url: webrtc_url.clone(),
        ws_flv_url: ws_flv_url.clone(),
        status: "active".into(),
        has_audio: false,
        has_video: true,
        created_at: now,
    };

    Ok(meta)
}

// ==================== Tauri 命令 ====================

/// 检查 ADB 是否可用
#[tauri::command]
pub async fn check_adb_available() -> Result<serde_json::Value, String> {
    match find_adb() {
        Ok(path) => {
            match run_adb_command(&["version"]).await {
                Ok(version) => {
                    Ok(serde_json::json!({
                        "available": true,
                        "path": path,
                        "version": version
                    }))
                }
                Err(e) => {
                    Ok(serde_json::json!({
                        "available": false,
                        "path": path,
                        "error": format!("ADB 已找到但无法执行: {}", e)
                    }))
                }
            }
        }
        Err(e) => {
            Ok(serde_json::json!({
                "available": false,
                "error": e
            }))
        }
    }
}

/// 列出 ADB 设备（包括 WiFi 连接的）
#[tauri::command]
pub async fn adb_list_devices() -> Result<Vec<AdbDevice>, String> {
    let output = run_adb_command(&["devices", "-l"]).await?;
    let mut devices = Vec::new();
    for line in output.lines().skip(1) {
        let line = line.trim();
        if line.is_empty() { continue; }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 { continue; }
        let serial = parts[0].to_string();
        let status = parts[1].to_string();
        let mut product = None;
        let mut model = None;
        for part in parts.iter().skip(2) {
            if let Some(val) = part.strip_prefix("product:") {
                product = Some(val.to_string());
            } else if let Some(val) = part.strip_prefix("model:") {
                model = Some(val.replace("_", " "));
            }
        }
        devices.push(AdbDevice { serial, status, product, model });
    }
    Ok(devices)
}

/// 连接 WiFi 设备（显式命令）
#[tauri::command]
pub async fn adb_connect_device(ip: String, port: Option<u16>) -> Result<bool, String> {
    let port = port.unwrap_or(DEFAULT_ADB_PORT);
    adb_connect(&ip, port).await?;
    Ok(true)
}

/// 断开 WiFi 设备
#[tauri::command]
pub async fn adb_disconnect_device(ip: String, port: Option<u16>) -> Result<bool, String> {
    let port = port.unwrap_or(DEFAULT_ADB_PORT);
    adb_disconnect(&ip, port).await?;
    Ok(true)
}

/// 启动手机屏幕/摄像头投屏（仅 WiFi）
#[tauri::command]
pub async fn start_mobile_screen_capture(
    app: AppHandle,
    stream_id: String,
    options: MobileScreenOptions,
) -> Result<StreamMeta, String> {
    let state = app.state::<StreamState>();
    let mobile_state = app.state::<MobileScreenState>();

    // 检查是否已存在
    {
        let captures = mobile_state.active_captures.lock().await;
        if let Some(cap) = captures.get(&stream_id) {
            if cap.status == CaptureStatus::Active || cap.status == CaptureStatus::Starting {
                return Err(format!("流 {} 已在捕获中", stream_id));
            }
        }
    }

    // 仅支持 WiFi
    if options.connection_type.to_lowercase() != "wifi" {
        return Err("仅支持 WiFi 连接方式".to_string());
    }

    // 提取参数
    let device_ip = options.device_ip.ok_or("缺少设备 IP")?;
    let adb_port = DEFAULT_ADB_PORT;
    let capture_type_str = options.capture_type.as_str();
    let capture_type = match capture_type_str {
        "screen" => CaptureType::Screen,
        "camera" => CaptureType::Camera,
        _ => return Err("不支持的捕获类型，请使用 'screen' 或 'camera'".to_string()),
    };
    let resolution = validate_resolution(options.resolution.as_deref().unwrap_or(DEFAULT_RESOLUTION));
    let framerate = options.framerate.unwrap_or(DEFAULT_FRAMERATE);
    let bitrate = options.bitrate.unwrap_or(DEFAULT_BITRATE);

    // 预生成 URL，存入状态
    let flv_url = format!(
        "http://{}:{}/live/{}.live.flv",
        state.zlmediakit_host, state.zlmediakit_port, stream_id
    );
    let ws_flv_url = format!(
        "ws://{}:{}/live/{}.live.flv",
        state.zlmediakit_host, state.zlmediakit_port, stream_id
    );
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        state.zlmediakit_host, state.zlmediakit_port, stream_id
    );

    // 插入初始状态
    {
        let mut captures = mobile_state.active_captures.lock().await;
        captures.insert(stream_id.clone(), MobileScreenStatus {
            stream_id: stream_id.clone(),
            capture_type,
            connection_type: ConnectionType::Wifi,
            status: CaptureStatus::Starting,
            device_ip: Some(device_ip.clone()),
            adb_port,
            flv_url: flv_url.clone(),
            ws_flv_url: ws_flv_url.clone(),
            webrtc_url: webrtc_url.clone(),
            error_message: None,
        });
    }

    // 执行启动
    let result = start_wifi_capture_impl(
        &state,
        &mobile_state,
        &stream_id,
        &device_ip,
        adb_port,
        capture_type,
        &resolution,
        framerate,
        bitrate,
    ).await;

    // 更新状态
    {
        let mut captures = mobile_state.active_captures.lock().await;
        if let Some(cap) = captures.get_mut(&stream_id) {
            match &result {
                Ok(meta) => {
                    cap.status = CaptureStatus::Active;
                    cap.flv_url = meta.flv_url.clone();
                    cap.ws_flv_url = meta.ws_flv_url.clone();
                    cap.webrtc_url = meta.webrtc_url.clone();
                }
                Err(e) => {
                    cap.status = CaptureStatus::Error;
                    cap.error_message = Some(e.clone());
                }
            }
        }
    }

    result
}

/// 停止投屏
#[tauri::command]
pub async fn stop_mobile_screen_capture(
    app: AppHandle,
    stream_id: String,
) -> Result<bool, String> {
    let state = app.state::<StreamState>();
    let mobile_state = app.state::<MobileScreenState>();

    log::info!("[WiFi投屏] 停止捕获: {}", stream_id);

    // 按统一顺序清理资源：转发任务 → adb → gst → 状态

    // 1. 取消数据转发任务
    {
        let mut fwd_tasks = mobile_state.forward_tasks.lock().await;
        if let Some(handle) = fwd_tasks.remove(&stream_id) {
            handle.abort();
            log::debug!("[WiFi投屏] 已取消转发任务: {}", stream_id);
        }
    }

    // 2. 停止 ADB 子进程
    {
        let mut adb_procs = mobile_state.adb_processes.lock().await;
        if let Some(mut child) = adb_procs.remove(&stream_id) {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }

    {
        let mut gst_procs = mobile_state.gst_processes.lock().await;
        if let Some(mut child) = gst_procs.remove(&stream_id) {
            gst_utils::graceful_stop_async(&mut child).await;
        }
    }

    {
        let mut streams = state.active_streams.lock().await;
        streams.remove(&stream_id);
    }

    {
        let mut captures = mobile_state.active_captures.lock().await;
        if let Some(cap) = captures.get_mut(&stream_id) {
            cap.status = CaptureStatus::Stopped;
        }
    }

    Ok(true)
}

/// 获取单个投屏状态
#[tauri::command]
pub async fn get_mobile_screen_status(
    app: AppHandle,
    stream_id: String,
) -> Result<Option<MobileScreenStatus>, String> {
    let mobile_state = app.state::<MobileScreenState>();
    let captures = mobile_state.active_captures.lock().await;
    Ok(captures.get(&stream_id).cloned())
}

/// 获取所有投屏会话
#[tauri::command]
pub async fn get_all_mobile_screen_sessions(
    app: AppHandle,
) -> Result<Vec<MobileScreenStatus>, String> {
    let mobile_state = app.state::<MobileScreenState>();
    let captures = mobile_state.active_captures.lock().await;
    Ok(captures.values().cloned().collect())
}

/// 快捷启动（兼容旧接口）
#[tauri::command]
pub async fn start_mobile_screen_wifi_receiver(
    app: AppHandle,
    stream_id: String,
    device_ip: String,
    _port: u16,
) -> Result<StreamMeta, String> {
    let options = MobileScreenOptions {
        connection_type: "wifi".to_string(),
        device_ip: Some(device_ip),
        ..Default::default()
    };
    start_mobile_screen_capture(app, stream_id, options).await
}

// ==================== 局域网设备扫描 ====================

/// 扫描发现的网络设备信息
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScannedDevice {
    pub ip: String,
    pub name: Option<String>,
    pub model: Option<String>,
    pub port: u16,
}

/// 扫描局域网中开启了 ADB 无线调试的设备
///
/// 策略：
/// 1. 先调用 `adb devices` 获取已连接的 WiFi 设备
/// 2. 对本机每个网卡的子网进行端口 5555 探测，尝试 ADB connect
/// 3. 返回所有可达的设备列表
#[tauri::command]
pub async fn scan_network_devices(
    port: Option<u16>,
    timeout: Option<u64>,
) -> Result<Vec<ScannedDevice>, String> {
    let target_port = port.unwrap_or(DEFAULT_ADB_PORT);
    let _timeout_ms = timeout.unwrap_or(3000);

    let mut found = Vec::new();

    // 第一步：获取已连接的 ADB 设备列表
    let adb_output = run_adb_command(&["devices", "-l"]).await.unwrap_or_default();

    for line in adb_output.lines().skip(1) {
        let line = line.trim();
        if line.is_empty() { continue; }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 { continue; }
        let serial = parts[0];
        // 仅关注 WiFi 连接的设备（IP:port 格式）
        if serial.contains(':') {
            let (ip, port_str) = serial.split_once(':').unwrap();
            let device_port: u16 = port_str.parse().unwrap_or(DEFAULT_ADB_PORT);
            let mut name = None;
            let mut model = None;
            for part in parts.iter().skip(2) {
                if let Some(val) = part.strip_prefix("model:") {
                    model = Some(val.replace("_", " "));
                }
                if let Some(val) = part.strip_prefix("product:") {
                    name = Some(val.to_string());
                }
            }
            found.push(ScannedDevice {
                ip: ip.to_string(),
                name,
                model,
                port: device_port,
            });
        }
    }

    // 第二步：获取本机 IP 所在子网，进行快速端口探测
    let local_ips = get_local_ip_addresses();

    for local_ip in local_ips {
        if let Some(subnet) = local_ip.strip_suffix(|c: char| c.is_ascii_digit()) {
            // 分批探测，每批最多 50 个并发连接，避免端口耗尽
            let candidates: Vec<String> = (1u8..=254)
                .map(|i| format!("{}{}", subnet, i))
                .filter(|candidate| !found.iter().any(|d| d.ip == *candidate))
                .collect();

            for chunk in candidates.chunks(50) {
                let probes: Vec<_> = chunk
                    .iter()
                    .map(|candidate| probe_adb_port(candidate.clone(), target_port))
                    .collect();

                let results = join_all(probes).await;

                for result in results {
                    if let Some(ip) = result {
                        // 探测到设备，尝试获取设备信息
                        let connect_result = run_adb_command(&["connect", &format!("{}:{}", ip, target_port)]).await;
                        let (name, model) = if connect_result.is_ok() {
                            // 连接成功后尝试获取设备型号
                            let props = run_adb_command(&[
                                "-s", &format!("{}:{}", ip, target_port),
                                "shell", "getprop ro.product.model"
                            ]).await.ok();
                            let model_val = props.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
                            let name_props = run_adb_command(&[
                                "-s", &format!("{}:{}", ip, target_port),
                                "shell", "getprop ro.product.name"
                            ]).await.ok();
                            let name_val = name_props.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
                            (name_val, model_val)
                        } else {
                            (None, None)
                        };

                        found.push(ScannedDevice {
                            ip,
                            name,
                            model,
                            port: target_port,
                        });
                    }
                }
            }
        }
    }

    log::info!("[投屏] 局域网扫描完成，发现 {} 台设备", found.len());
    Ok(found)
}

/// 获取本机所有 IP 地址（过滤掉回环和 IPv6 link-local）
fn get_local_ip_addresses() -> Vec<String> {
    let mut cmd = std::process::Command::new("ipconfig");
    cmd.stdout(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let output = cmd.output();

    let mut ips = Vec::new();

    if let Ok(output) = output {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            // 匹配 IPv4 地址行
            if line.contains("IPv4") || line.contains("ipv4") {
                if let Some(addr_part) = line.split(':').nth(1) {
                    let ip = addr_part.trim().to_string();
                    // 排除回环和异常地址
                    if !ip.starts_with("127.") && ip.contains('.') {
                        ips.push(ip);
                    }
                }
            }
        }
    }

    if ips.is_empty() {
        log::warn!("[投屏] 未检测到本机 IPv4 地址，局域网扫描可能无法发现设备");
    }

    ips
}

/// 探测指定 IP 的 ADB 端口是否可达（带超时）
async fn probe_adb_port(ip: String, port: u16) -> Option<String> {
    let addr = format!("{}:{}", ip, port);
    let result = tokio::time::timeout(
        std::time::Duration::from_millis(500),
        tokio::net::TcpStream::connect(&addr)
    ).await;
    match result {
        Ok(Ok(_)) => Some(ip),
        _ => None,
    }
}

// ==================== 二维码投屏 / WebRTC 推流 ====================

/// 二维码投屏连接信息（编码到二维码中的 JSON）
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct QrCodeCastInfo {
    /// 投屏服务器类型标识
    #[serde(rename = "type")]
    pub cast_type: String,
    /// 投屏会话 ID
    pub session_id: String,
    /// 对应的流 ID
    pub stream_id: String,
    /// WebRTC 推流地址（手机端用于 SDP 交换）
    pub webrtc_push_url: String,
    /// 服务器 IP
    pub server_ip: String,
    /// 服务器 HTTP 端口（用于投屏页面）
    pub server_port: u16,
    /// 投屏页面 URL
    pub cast_page_url: String,
    /// 创建时间戳
    pub timestamp: u64,
}

/// 生成二维码投屏连接信息
///
/// 流程：教师端调用 → 返回二维码内容（JSON）→ 前端渲染二维码 → 手机扫码 → 打开投屏页面
#[tauri::command]
pub async fn generate_cast_qrcode(
    app: AppHandle,
    device_name: Option<String>,
) -> Result<QrCodeCastInfo, String> {
    let _ = &device_name;
    let state = app.state::<StreamState>();

    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;

    // 获取本机局域网 IP（供手机访问）
    let local_ips = get_local_ip_addresses();
    let server_ip = local_ips.first().cloned().unwrap_or_else(|| host.clone());

    // Node.js 服务器端口（提供投屏页面和会话 API）
    // ⚠️ 手机投屏必须使用 HTTPS，因为 getUserMedia/getDisplayMedia
    //    在移动端浏览器中要求安全上下文（Secure Context）才能使用
    let node_port: u16 = 8443;

    // 通用门户 URL（不包含 session，每个设备访问时创建自己的会话）
    let cast_page_url = format!(
        "https://{}:{}/mobile-cast",
        server_ip,
        node_port
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let qr_info = QrCodeCastInfo {
        cast_type: "mobile_cast".to_string(),
        session_id: "portal".to_string(),
        stream_id: "portal".to_string(),
        webrtc_push_url: "".to_string(),
        server_ip: server_ip.clone(),
        server_port: port,
        cast_page_url: cast_page_url.clone(),
        timestamp: now,
    };

    Ok(qr_info)
}

/// 创建投屏会话（供 Node.js 服务器调用）
#[tauri::command]
pub async fn create_cast_session(
    app: AppHandle,
    device_name: Option<String>,
) -> Result<QrCodeCastInfo, String> {
    let state = app.state::<StreamState>();
    let mobile_state = app.state::<MobileScreenState>();
    let _zlm_state = app.state::<ZLMediaKitState>();

    // 生成唯一 session_id 和 stream_id
    let session_id = format!("cast_{}", uuid::Uuid::new_v4().to_string().replace("-", "")[..12].to_string());
    let stream_id = format!("mobile_{}", &session_id[5..]);

    let host = &state.zlmediakit_host;
    let port = state.zlmediakit_port;

    // 构建推流 URL
    let webrtc_push_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=push",
        host, port, stream_id
    );
    let flv_url = format!("http://{}:{}/live/{}.live.flv", host, port, stream_id);
    let ws_flv_url = format!("ws://{}:{}/live/{}.live.flv", host, port, stream_id);
    let webrtc_play_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        host, port, stream_id
    );

    // 获取本机局域网 IP（供手机访问）
    let local_ips = get_local_ip_addresses();
    let server_ip = local_ips.first().cloned().unwrap_or_else(|| host.clone());

    // Node.js 服务器端口
    // ⚠️ 手机投屏必须使用 HTTPS，因为 getUserMedia/getDisplayMedia
    //    在移动端浏览器中要求安全上下文（Secure Context）才能使用
    let node_port: u16 = 8443;

    let cast_page_url = format!(
        "https://{}:{}/mobile-cast?session={}&push={}",
        server_ip,
        node_port,
        session_id,
        urlencoding::encode(&webrtc_push_url)
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let qr_info = QrCodeCastInfo {
        cast_type: "mobile_cast".to_string(),
        session_id: session_id.clone(),
        stream_id: stream_id.clone(),
        webrtc_push_url: webrtc_push_url.clone(),
        server_ip: server_ip.clone(),
        server_port: port,
        cast_page_url: cast_page_url.clone(),
        timestamp: now,
    };

    // 创建投屏会话
    let cast_session = CastSession {
        session_id: session_id.clone(),
        stream_id: stream_id.clone(),
        device_name: device_name.clone(),
        status: CastSessionStatus::Waiting,
        webrtc_push_url: webrtc_push_url.clone(),
        flv_url: flv_url.clone(),
        ws_flv_url: ws_flv_url.clone(),
        webrtc_play_url: webrtc_play_url.clone(),
        created_at: now,
    };

    {
        let mut sessions = mobile_state.cast_sessions.lock().await;
        sessions.insert(session_id.clone(), cast_session);
    }

    // 保存用于同步到 Node.js 的值（在移动前克隆）
    let node_sync_data = (
        session_id.clone(),
        stream_id.clone(),
        webrtc_push_url.clone(),
        flv_url.clone(),
        ws_flv_url.clone(),
        webrtc_play_url.clone(),
    );

    // 同时在 stream_proxy 的 active_streams 中注册这个流
    let meta = StreamMeta {
        id: stream_id.clone(),
        stream_type: StreamType::WebRTC,
        source_url: webrtc_push_url,
        flv_url,
        webrtc_url: webrtc_play_url,
        ws_flv_url,
        status: "waiting_push".to_string(),
        has_audio: true,
        has_video: true,
        created_at: now,
    };
    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(stream_id, meta);
    }

    // 同步会话到 Node.js 服务器（供手机端 API 查询）
    let (sync_session_id, sync_stream_id, sync_push_url, sync_flv_url, sync_ws_url, sync_play_url) = node_sync_data;
    let node_sync_result = reqwest::Client::new()
        .post(&format!("http://{}:{}/api/cast-sessions", server_ip, node_port))
        .json(&serde_json::json!({
            "session_id": sync_session_id,
            "stream_id": sync_stream_id,
            "webrtc_push_url": sync_push_url,
            "flv_url": sync_flv_url,
            "ws_flv_url": sync_ws_url,
            "webrtc_play_url": sync_play_url,
        }))
        .send()
        .await;

    match node_sync_result {
        Ok(resp) => {
            if resp.status().is_success() {
                log::info!("[投屏] 会话已同步到 Node.js 服务器");
            } else {
                log::warn!("[投屏] 同步到 Node.js 服务器失败: {}", resp.status());
            }
        }
        Err(e) => {
            log::warn!("[投屏] 同步到 Node.js 服务器异常: {}", e);
        }
    }

    log::info!("[投屏] 已生成二维码会话: {} -> {}", session_id, cast_page_url);
    Ok(qr_info)
}

/// 注册投屏会话（手机端扫码后调用，确认连接）
#[tauri::command]
pub async fn register_cast_session(
    app: AppHandle,
    session_id: String,
    device_name: Option<String>,
) -> Result<CastSession, String> {
    let mobile_state = app.state::<MobileScreenState>();

    let mut sessions = mobile_state.cast_sessions.lock().await;
    if let Some(session) = sessions.get_mut(&session_id) {
        session.status = CastSessionStatus::Connected;
        if let Some(name) = device_name {
            session.device_name = Some(name);
        }

        // 同时更新 stream_proxy 中的流状态
        let state = app.state::<StreamState>();
        let mut streams = state.active_streams.lock().await;
        if let Some(meta) = streams.get_mut(&session.stream_id) {
            meta.status = "pushing".to_string();
        }

        log::info!("[投屏] 设备已连接: {} ({})", session_id, session.device_name.as_deref().unwrap_or("未知"));
        Ok(session.clone())
    } else {
        Err(format!("投屏会话不存在: {}", session_id))
    }
}

/// 获取所有投屏会话
#[tauri::command]
pub async fn get_cast_sessions(
    app: AppHandle,
) -> Result<Vec<CastSession>, String> {
    let mobile_state = app.state::<MobileScreenState>();
    let sessions = mobile_state.cast_sessions.lock().await;
    Ok(sessions.values().cloned().collect())
}

/// 断开投屏会话
#[tauri::command]
pub async fn disconnect_cast_session(
    app: AppHandle,
    session_id: String,
) -> Result<bool, String> {
    let mobile_state = app.state::<MobileScreenState>();
    let state = app.state::<StreamState>();

    let mut sessions = mobile_state.cast_sessions.lock().await;
    if let Some(session) = sessions.get_mut(&session_id) {
        session.status = CastSessionStatus::Disconnected;

        // 更新流状态
        let mut streams = state.active_streams.lock().await;
        if let Some(meta) = streams.get_mut(&session.stream_id) {
            meta.status = "stopped".to_string();
        }

        log::info!("[投屏] 设备已断开: {}", session_id);
        Ok(true)
    } else {
        Err(format!("投屏会话不存在: {}", session_id))
    }
}

/// 删除投屏会话
#[tauri::command]
pub async fn remove_cast_session(
    app: AppHandle,
    session_id: String,
) -> Result<bool, String> {
    let mobile_state = app.state::<MobileScreenState>();
    let state = app.state::<StreamState>();

    let mut sessions = mobile_state.cast_sessions.lock().await;
    if let Some(session) = sessions.remove(&session_id) {
        // 同时移除流
        let mut streams = state.active_streams.lock().await;
        streams.remove(&session.stream_id);

        log::info!("[投屏] 已删除会话: {}", session_id);
        Ok(true)
    } else {
        Err(format!("投屏会话不存在: {}", session_id))
    }
}
