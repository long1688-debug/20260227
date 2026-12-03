// ZLMediaKit 管理器 - 自动启动/停止 ZLMediaKit 服务
use reqwest::Client;
use std::process::{Child, Command};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

/// ZLMediaKit 进程状态
pub struct ZLMediaKitState {
    pub process: Mutex<Option<Child>>,
    pub host: String,
    pub port: u16,
    pub rtsp_port: u16,
    pub rtmp_port: u16,
    #[allow(dead_code)] // 预留字段，用于未来扩展
    pub secret: String,
}

impl ZLMediaKitState {
    pub fn new() -> Self {
        let cfg = crate::network_config::get_config();
        let http_port = cfg.zlmediakit.http_port;
        let rtsp_port = cfg.zlmediakit.rtsp_port;
        let rtmp_port = cfg.zlmediakit.rtmp_port;

        println!(
            "[ZLMediaKit] 初始化端口: HTTP={}, RTSP={}, RTMP={}",
            http_port, rtsp_port, rtmp_port
        );

        Self {
            process: Mutex::new(None),
            host: cfg.zlmediakit.host,
            port: http_port,
            rtsp_port,
            rtmp_port,
            secret: cfg.zlmediakit.api_secret,
        }
    }
}

fn find_available_port(start: u16, end: u16) -> Option<u16> {
    use std::net::TcpListener;
    for port in start..=end {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return Some(port);
        }
    }
    None
}

/// 启动 ZLMediaKit 服务
#[tauri::command]
pub async fn start_zlmediakit(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    // 检查是否已有运行中的进程
    {
        let mut process = state.process.lock().await;
        if let Some(ref mut child) = *process {
            match child.try_wait() {
                Ok(Some(_)) => { /* 进程已退出，需要重新启动 */ }
                Ok(None) => return Ok("ZLMediaKit 已在运行中".to_string()),
                Err(_) => {}
            }
            *process = None;
        }
    }

    // 尝试多种路径查找 ZLMediaKit 可执行文件
    let zlmediakit_path = find_zlmediakit_binary()?;

    println!("[ZLMediaKit] 启动服务: {}", zlmediakit_path);

    // 🎯 关键修复：确保必要的目录存在
    // ZLMediaKit 需要 log 和 data 目录来存储日志和运行时数据
    let zlmediakit_dir = std::path::Path::new(&zlmediakit_path)
        .parent()
        .unwrap_or(std::path::Path::new("."));

    // 创建日志目录
    let log_dir = zlmediakit_dir.join("log");
    if !log_dir.exists() {
        std::fs::create_dir_all(&log_dir).map_err(|e| format!("创建日志目录失败: {}", e))?;
        println!("[ZLMediaKit] 创建日志目录: {}", log_dir.display());
    }

    // 创建数据目录（ZLMediaKit 可能需要）
    let data_dir = zlmediakit_dir.join("data");
    if !data_dir.exists() {
        std::fs::create_dir_all(&data_dir).map_err(|e| format!("创建数据目录失败: {}", e))?;
        println!("[ZLMediaKit] 创建数据目录: {}", data_dir.display());
    }

    // 🎯 关键修复：确保配置文件存在
    let conf_dir = zlmediakit_dir.join("conf");
    if !conf_dir.exists() {
        std::fs::create_dir_all(&conf_dir).map_err(|e| format!("创建配置目录失败: {}", e))?;
        println!("[ZLMediaKit] 创建配置目录: {}", conf_dir.display());
    }

    // 复制配置文件（使用动态端口 + 按 GPU 类型选择编码器）
    let gpu_type = crate::gpu_detector::get_gpu_type_from_handle(&app_handle);
    copy_config_file(&conf_dir, state.port, state.rtsp_port, state.rtmp_port, gpu_type)?;

    // 启动 ZLMediaKit 进程
    let mut cmd = Command::new(&zlmediakit_path);
    cmd.current_dir(zlmediakit_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 ZLMediaKit 失败: {}", e))?;

    // 等待服务启动完成（检查端口是否被监听）
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    // 验证服务是否启动成功
    if !is_port_listening(state.port) {
        // 端口未被监听，说明服务未成功启动
        child.kill().ok();

        // 尝试获取错误日志
        let error_log = get_startup_error_log(&log_dir);
        let error_msg = if let Some(log) = error_log {
            format!("ZLMediaKit 启动失败：端口未被监听。启动日志：{}", log)
        } else {
            "ZLMediaKit 启动失败：端口未被监听".to_string()
        };

        return Err(error_msg);
    }

    *state.process.lock().await = Some(child);

    println!(
        "[ZLMediaKit] 服务启动成功: http://{}:{}",
        state.host, state.port
    );
    Ok(format!(
        "ZLMediaKit 已启动: http://{}:{}",
        state.host, state.port
    ))
}

/// 停止 ZLMediaKit 服务
#[tauri::command]
pub async fn stop_zlmediakit(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    let mut process = state.process.lock().await;
    if let Some(mut child) = process.take() {
        // 优雅关闭
        child
            .kill()
            .map_err(|e| format!("停止 ZLMediaKit 失败: {}", e))?;
        child.wait().ok();
        println!("[ZLMediaKit] 服务已停止");
        Ok("ZLMediaKit 已停止".to_string())
    } else {
        Ok("ZLMediaKit 未运行".to_string())
    }
}

/// 同步停止 ZLMediaKit（仅用于进程退出阶段）
///
/// 退出时异步任务可能被运行时提前回收，这里同步杀进程树，
/// 避免 ZLMediaKit 残留占住 HTTP(801)/RTSP/RTMP 端口，导致下次启动失败。
pub fn stop_zlmediakit_sync(app_handle: &AppHandle) {
    let state = app_handle.state::<ZLMediaKitState>();
    let Ok(mut guard) = state.process.try_lock() else {
        return;
    };
    if let Some(mut child) = guard.take() {
        #[cfg(target_os = "windows")]
        {
            let pid = child.id();
            let mut cmd = Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            let _ = cmd.status();
        }
        let _ = child.kill();
        let _ = child.wait();
        println!("[ZLMediaKit] 退出时已停止服务");
    }
}

/// 重启 ZLMediaKit 服务
/// 先停止现有进程，等待 1 秒，再重新启动
#[tauri::command]
pub async fn restart_zlmediakit(app_handle: AppHandle) -> Result<String, String> {
    println!("[ZLMediaKit] 开始重启服务...");

    // 1. 停止现有服务（复用 stop_zlmediakit 逻辑）
    let stop_msg = stop_zlmediakit(app_handle.clone()).await;
    match &stop_msg {
        Ok(msg) => println!("[ZLMediaKit] 停止阶段: {}", msg),
        Err(e) => {
            // 停止失败不直接中断，记录警告后继续尝试启动
            println!("[ZLMediaKit] ⚠️ 停止阶段出现错误（将继续尝试启动）: {}", e);
        }
    }

    // 2. 等待 1 秒，确保端口与资源完全释放
    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

    // 3. 重新启动服务（复用 start_zlmediakit 逻辑）
    let start_msg = start_zlmediakit(app_handle).await?;

    Ok(format!(
        "ZLMediaKit 已重启（{} -> {}）",
        stop_msg.unwrap_or_else(|_| "已停止".to_string()),
        start_msg
    ))
}

/// 清理 ZLMediaKit 缓存目录
/// 清理日志文件、HLS 流媒体分段缓存（.m3u8/.ts/.flv/.tmp）等临时文件
#[tauri::command]
pub async fn clear_server_cache(_app_handle: AppHandle) -> Result<serde_json::Value, String> {
    println!("[ZLMediaKit] 开始清理缓存...");

    // 定位 ZLMediaKit 可执行文件所在目录（缓存目录在其下）
    let zlmediakit_path = find_zlmediakit_binary()?;
    let zlmediakit_dir = std::path::Path::new(&zlmediakit_path)
        .parent()
        .unwrap_or(std::path::Path::new("."));

    let mut cleared: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    // 1. 清理日志目录中的日志文件（*.log 及 log_* 前缀文件）
    let log_dir = zlmediakit_dir.join("log");
    if log_dir.exists() {
        let mut cleared_count = 0u64;
        if let Ok(entries) = std::fs::read_dir(&log_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                let is_log = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("log"))
                    .unwrap_or(false);
                if is_log || name.starts_with("log_") {
                    if let Err(e) = std::fs::remove_file(&path) {
                        errors.push(format!("删除日志失败 {}: {}", path.display(), e));
                    } else {
                        cleared_count += 1;
                    }
                }
            }
        }
        cleared.push(format!("日志文件: {} 个", cleared_count));
    }

    // 2. 递归清理流媒体临时缓存文件（.m3u8 / .ts / .flv / .tmp）
    //    这些是 HLS 分段、FLV 流及临时文件，可在运行时重新生成
    //    注意：不清理 .mp4（可能是用户录像），不清理 .html/.js/.css（Web 控制台）
    let tmp_exts = ["m3u8", "ts", "flv", "tmp"];
    let tmp_count = remove_files_by_ext_recursive(zlmediakit_dir, &tmp_exts);
    cleared.push(format!("流媒体临时文件: {} 个", tmp_count));

    println!(
        "[ZLMediaKit] 缓存清理完成: {}",
        cleared.join(", ")
    );

    Ok(serde_json::json!({
        "success": true,
        "message": "ZLMediaKit 缓存已清理",
        "cleared": cleared,
        "errors": errors,
        "cache_dir": zlmediakit_dir.to_string_lossy().to_string()
    }))
}

/// 递归删除指定扩展名的文件，返回删除数量
fn remove_files_by_ext_recursive(dir: &std::path::Path, exts: &[&str]) -> u64 {
    let mut count = 0u64;
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return 0,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            count += remove_files_by_ext_recursive(&path, exts);
        } else if path.is_file() {
            let matches = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| exts.iter().any(|t| e.eq_ignore_ascii_case(t)))
                .unwrap_or(false);
            if matches {
                if std::fs::remove_file(&path).is_ok() {
                    count += 1;
                }
            }
        }
    }
    count
}

/// 检查 ZLMediaKit 状态
#[tauri::command]
pub async fn check_zlmediakit_status(app_handle: AppHandle) -> Result<serde_json::Value, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    let mut process = state.process.lock().await;
    let is_process_alive = if let Some(ref mut child) = *process {
        matches!(child.try_wait(), Ok(None))
    } else {
        false
    };

    // 不仅检查进程是否存在，还要检查端口是否正在监听
    let is_port_listening = is_port_listening(state.port);

    // 只有进程存在且端口在监听，才认为服务真正在运行
    let is_running = is_process_alive && is_port_listening;

    Ok(serde_json::json!({
        "running": is_running,
        "process_alive": is_process_alive,
        "port_listening": is_port_listening,
        "host": state.host,
        "port": state.port,
        "rtsp_port": state.rtsp_port,
        "rtmp_port": state.rtmp_port,
        "url": format!("http://{}:{}", state.host, state.port)
    }))
}

/// 查找 ZLMediaKit 可执行文件
fn find_zlmediakit_binary() -> Result<String, String> {
    // 尝试多个可能的路径
    let candidates = vec![
        // 开发环境 ZLMediaKit-master 编译路径 - 优先使用 MediaServer_new.exe
        "F:\\20260227\\ZLMediaKit-master\\release\\windows\\Debug\\MediaServer_new.exe".to_string(),
        "F:\\20260227\\ZLMediaKit-master\\release\\windows\\Release\\MediaServer_new.exe".to_string(),
        // 开发环境 ZLMediaKit-master 编译路径 - 备用
        "F:\\20260227\\ZLMediaKit-master\\release\\windows\\Debug\\MediaServer.exe".to_string(),
        "F:\\20260227\\ZLMediaKit-master\\release\\windows\\Release\\MediaServer.exe".to_string(),
        // 相对路径（开发环境）
        "../ZLMediaKit/release/windows/Debug/MediaServer_new.exe".to_string(),
        "../ZLMediaKit/release/windows/Release/MediaServer_new.exe".to_string(),
        "../ZLMediaKit/release/windows/Debug/MediaServer.exe".to_string(),
        "../ZLMediaKit/release/windows/Release/MediaServer.exe".to_string(),
        "../../ZLMediaKit/MediaServer_new.exe".to_string(),
        "../../ZLMediaKit/MediaServer.exe".to_string(),
        // Windows 根目录（直接安装）
        "C:\\ZLMediaKit\\MediaServer_new.exe".to_string(),
        "C:\\ZLMediaKit\\MediaServer.exe".to_string(),
        "D:\\ZLMediaKit\\MediaServer_new.exe".to_string(),
        "D:\\ZLMediaKit\\MediaServer.exe".to_string(),
        "F:\\ZLMediaKit\\MediaServer_new.exe".to_string(),
        "F:\\ZLMediaKit\\MediaServer.exe".to_string(),
        // Windows 常见路径
        "C:\\ZLMediaKit\\release\\windows\\Debug\\MediaServer_new.exe".to_string(),
        "C:\\ZLMediaKit\\release\\windows\\Debug\\MediaServer.exe".to_string(),
        "C:\\ZLMediaKit\\release\\windows\\Release\\MediaServer_new.exe".to_string(),
        "C:\\ZLMediaKit\\release\\windows\\Release\\MediaServer.exe".to_string(),
        "D:\\ZLMediaKit\\release\\windows\\Debug\\MediaServer_new.exe".to_string(),
        "D:\\ZLMediaKit\\release\\windows\\Debug\\MediaServer.exe".to_string(),
        "D:\\ZLMediaKit\\release\\windows\\Release\\MediaServer_new.exe".to_string(),
        "D:\\ZLMediaKit\\release\\windows\\Release\\MediaServer.exe".to_string(),
        "F:\\ZLMediaKit\\release\\windows\\Debug\\MediaServer_new.exe".to_string(),
        "F:\\ZLMediaKit\\release\\windows\\Debug\\MediaServer.exe".to_string(),
        "F:\\ZLMediaKit\\release\\windows\\Release\\MediaServer_new.exe".to_string(),
        "F:\\ZLMediaKit\\release\\windows\\Release\\MediaServer.exe".to_string(),
        // Linux/macOS 路径
        "/usr/local/bin/MediaServer".to_string(),
        "/opt/ZLMediaKit/MediaServer".to_string(),
    ];

    for path in &candidates {
        if std::path::Path::new(path).exists() {
            return Ok(path.clone());
        }
    }

    // 尝试从 PATH 中查找
    if which::which("MediaServer").is_ok() {
        return Ok("MediaServer".to_string());
    }

    Err(
        "未找到 ZLMediaKit 可执行文件 (MediaServer.exe)。\n\
         请先编译 ZLMediaKit：\n\
         1. cd ZLMediaKit-master\n\
         2. mkdir build && cd build\n\
         3. cmake .. -G \"Visual Studio 17 2022\" -A x64\n\
         4. cmake --build . --config Release\n\
         编译完成后可执行文件位于: ZLMediaKit-master/release/windows/Release/MediaServer.exe\n\
         或者使用 Docker 运行: docker run -d --name zlmediakit -p 801:801 -p 1935:1935 -p 554:554 zlmediakit/zlmediakit:master"
        .to_string(),
    )
}

/// 检查端口是否正在被监听（服务已启动）
fn is_port_listening(port: u16) -> bool {
    use std::net::TcpStream;
    use std::time::Duration;

    // 尝试连接端口，如果能连接说明服务正在监听
    TcpStream::connect_timeout(
        &format!("127.0.0.1:{}", port).parse().unwrap(),
        Duration::from_millis(500),
    )
    .is_ok()
}

/// 检查端口是否可用（未被占用）- 保留用于其他场景
#[allow(dead_code)]
fn is_port_available(port: u16) -> bool {
    use std::net::TcpListener;
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// RTSP 流代理配置
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct StreamProxyConfig {
    pub app: String,
    pub stream: String,
    pub url: String,
    pub enable_rtsp: bool,
    pub enable_rtmp: bool,
    pub enable_hls: bool,
    pub enable_mp4: bool,
    pub enable_rtp: bool,
    pub enable_webrtc: bool,
}

impl Default for StreamProxyConfig {
    fn default() -> Self {
        Self {
            app: "live".to_string(),
            stream: "".to_string(),
            url: "".to_string(),
            enable_rtsp: false,
            enable_rtmp: false,
            enable_hls: false,
            enable_mp4: false,
            enable_rtp: true,    // 开启 RTP，用于 WebRTC
            enable_webrtc: true, // 开启 WebRTC
        }
    }
}

/// 启动摄像头流（添加 RTSP 拉流代理）
#[tauri::command]
pub async fn start_camera_stream(
    app_handle: AppHandle,
    camera_id: String,
    rtsp_url: String,
) -> Result<serde_json::Value, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    let api_url = format!("http://{}:{}/index/api", state.host, state.port);
    let client = Client::new();

    // 调用 addStreamProxy 接口
    let params = [
        ("app", "live"),
        ("stream", &camera_id),
        ("url", &rtsp_url),
        ("enable_rtsp", "0"),
        ("enable_rtmp", "0"),
        ("enable_hls", "0"),
        ("enable_mp4", "0"),
        ("enable_rtp", "1"),    // 开启 RTP，用于 WebRTC
        ("enable_webrtc", "1"), // 开启 WebRTC
    ];

    println!(
        "[ZLMediaKit] 添加 RTSP 拉流代理: camera_id={}, rtsp_url={}",
        camera_id, rtsp_url
    );

    let resp = client
        .post(&api_url)
        .query(&[("action", "addStreamProxy")])
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if json["code"].as_i64() != Some(0) {
        let msg = json["msg"].as_str().unwrap_or("未知错误");
        return Err(format!("添加代理失败: {}", msg));
    }

    // 构造各种播放地址
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        state.host, state.port, camera_id
    );
    let flv_url = format!(
        "http://{}:{}/live/{}.flv",
        state.host, state.port, camera_id
    );
    let hls_url = format!(
        "http://{}:{}/live/{}/hls.m3u8",
        state.host, state.port, camera_id
    );

    println!("[ZLMediaKit] 流代理添加成功: {}", camera_id);

    Ok(serde_json::json!({
        "code": 0,
        "message": "success",
        "stream_id": camera_id,
        "webrtc_url": webrtc_url,
        "flv_url": flv_url,
        "hls_url": hls_url,
        "rtsp_proxy_url": format!("rtsp://{}:{}/live/{}", state.host, 554, camera_id),
    }))
}

/// 停止摄像头流（移除 RTSP 拉流代理）
#[tauri::command]
pub async fn stop_camera_stream(
    app_handle: AppHandle,
    camera_id: String,
) -> Result<String, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    let api_url = format!("http://{}:{}/index/api", state.host, state.port);
    let client = Client::new();

    // 调用 delStreamProxy 接口（使用 POST 方法）
    let params = [
        ("action", "delStreamProxy"),
        ("app", "live"),
        ("stream", &camera_id),
    ];

    println!("[ZLMediaKit] 移除 RTSP 拉流代理: camera_id={}", camera_id);

    let resp = client
        .post(&api_url)
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if json["code"].as_i64() != Some(0) {
        let msg = json["msg"].as_str().unwrap_or("未知错误");
        return Err(format!("移除代理失败: {}", msg));
    }

    println!("[ZLMediaKit] 流代理移除成功: {}", camera_id);
    Ok("流代理已停止".to_string())
}

/// 获取媒体流列表
#[tauri::command]
pub async fn get_media_streams(app_handle: AppHandle) -> Result<serde_json::Value, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    let api_url = format!(
        "http://{}:{}/index/api/getMediaList",
        state.host, state.port
    );
    let client = Client::new();

    let resp = client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if json["code"].as_i64() != Some(0) {
        let msg = json["msg"].as_str().unwrap_or("未知错误");
        return Err(format!("获取流列表失败: {}", msg));
    }

    Ok(json)
}

/// 获取服务器信息
#[tauri::command]
pub async fn get_zlmediakit_info(app_handle: AppHandle) -> Result<serde_json::Value, String> {
    let state = app_handle.state::<ZLMediaKitState>();

    let api_url = format!(
        "http://{}:{}/index/api/getApiList?secret={}",
        state.host, state.port, state.secret
    );
    let client = Client::new();

    let resp = client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if json["code"].as_i64() != Some(0) {
        let msg = json["msg"].as_str().unwrap_or("未知错误");
        return Err(format!("获取服务器信息失败: {}", msg));
    }

    Ok(json)
}

fn generate_config_content(
    http_port: u16,
    rtsp_port: u16,
    rtmp_port: u16,
    gpu_type: crate::gpu_detector::GpuType,
) -> String {
    let video_encoder = gpu_type.recommended_zlm_encoder();
    println!(
        "[ZLMediaKit] 视频编码器: {} (GPU 类型: {:?})",
        video_encoder, gpu_type
    );
    format!(
        r#"[http]
port={}
sslport=8443
max_req_size=10485760
enable_hls=1
enable_fmp4=1
enable_rtsp=1
enable_rtmp=1

[rtsp]
port={}
sslport=332
rtp_type=1
lowLatency=1

[rtmp]
port={}

[rtp]
port=8000
lowLatency=1

[rtp_proxy]
port=10000

[rtc]
enabled=1
port=8000
timeoutSec=15
preferUdp=1

[webrtc]
enabled=1
port=8000-9000
tcp_port=8000
enable_webrtc=1
extern_ip=127.0.0.1
ice_timeout=10
max_candidate=10
keep_ice_candidate=1

[sdp]
add_extmap=1

[general]
wait_track_ready_ms=5000
wait_add_track_ms=3000
media_timeout_sec=15
tcp_nodelay=1
thread_num=auto

[proxy]
rtp_type=1
tcp_mode=1
recv_buffer_size=1048576
send_buffer_size=1048576
max_buffer_ms=100
fast_start=1
enable_drop=1
drop_threshold_ms=200
enable_rtp=1

[hls]
segment_duration=1000
keep_count=3
low_latency=1

[ffmpeg]
enable_hwaccel=0
hwaccel_type=cuda
video_encoder={video_encoder}
audio_encoder=aac
crf=23
preset=ultrafast
"#,
        http_port, rtsp_port, rtmp_port, video_encoder = video_encoder
    )
}

/// 复制配置文件到 ZLMediaKit 的 conf 目录
fn copy_config_file(
    conf_dir: &std::path::Path,
    http_port: u16,
    rtsp_port: u16,
    rtmp_port: u16,
    gpu_type: crate::gpu_detector::GpuType,
) -> Result<(), String> {
    let config_content = generate_config_content(http_port, rtsp_port, rtmp_port, gpu_type);

    let config_path = conf_dir.join("config.ini");

    // 只有在配置文件不存在时才创建
    if !config_path.exists() {
        std::fs::write(&config_path, config_content)
            .map_err(|e| format!("写入配置文件失败: {}", e))?;
        println!("[ZLMediaKit] 创建配置文件: {}", config_path.display());
    } else {
        println!("[ZLMediaKit] 配置文件已存在: {}", config_path.display());
    }

    Ok(())
}

/// 获取启动错误日志
fn get_startup_error_log(log_dir: &std::path::Path) -> Option<String> {
    // 尝试读取最新的日志文件
    if let Ok(entries) = std::fs::read_dir(log_dir) {
        // 按修改时间排序，获取最新的文件
        let mut files: Vec<_> = entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                if let Some(name) = e.file_name().to_str() {
                    name.ends_with(".log") || name.starts_with("log_")
                } else {
                    false
                }
            })
            .collect();

        files.sort_by_key(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .unwrap_or_else(|_| std::time::SystemTime::UNIX_EPOCH)
        });

        if let Some(latest_file) = files.last() {
            if let Ok(content) = std::fs::read_to_string(latest_file.path()) {
                // 返回最后几行作为错误信息
                let lines: Vec<&str> = content.lines().rev().take(20).collect();
                return Some(lines.join("\n"));
            }
        }
    }

    None
}
