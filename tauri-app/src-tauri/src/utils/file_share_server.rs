use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

/// 文件分享服务器状态
pub struct FileShareServerState {
    pub server_handle: Mutex<Option<oneshot::Sender<()>>>,
    pub server_info: Mutex<Option<ServerInfo>>,
}

impl FileShareServerState {
    pub fn new() -> Self {
        Self {
            server_handle: Mutex::new(None),
            server_info: Mutex::new(None),
        }
    }
}

/// 服务器信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub ip: String,
    pub port: u16,
    pub url: String,
    pub recording_dir: String,
}

/// 启动文件分享服务器
#[tauri::command]
pub async fn start_file_share_server(app: AppHandle) -> Result<ServerInfo, String> {
    let state = app.state::<FileShareServerState>();

    // 检查服务器是否已经在运行
    {
        let info = state.server_info.lock().map_err(|e| e.to_string())?;
        if let Some(existing_info) = info.as_ref() {
            return Ok(existing_info.clone());
        }
    }

    // 获取录制目录（优先使用设置中的路径）
    let recording_dir = if let Ok(settings_path) = app.path().app_data_dir() {
        let settings_file = settings_path.join("settings.json");
        if settings_file.exists() {
            if let Ok(content) = fs::read_to_string(&settings_file) {
                if let Ok(settings) = serde_json::from_str::<crate::commands::AppSettings>(&content) {
                    if !settings.recording_path.is_empty() {
                        std::path::PathBuf::from(&settings.recording_path)
                    } else {
                        app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings")
                    }
                } else {
                    app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings")
                }
            } else {
                app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings")
            }
        } else {
            app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings")
        }
    } else {
        app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings")
    };

    if !recording_dir.exists() {
        fs::create_dir_all(&recording_dir).map_err(|e| e.to_string())?;
    }

    let recording_dir_str = recording_dir
        .to_str()
        .ok_or("Invalid recording directory path")?
        .to_string();

    // 获取本机 IP 地址
    let local_ip = get_local_ip().unwrap_or_else(|| "127.0.0.1".to_string());

    // 查找可用端口
    let port = find_available_port().map_err(|e| e.to_string())?;

    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), port);

    let server_url = format!("http://{}:{}", local_ip, port);

    println!(
        "[FileShareServer] 启动文件分享服务器: {}, 目录: {}",
        server_url, recording_dir_str
    );

    // 创建关闭信号通道
    let (tx, rx) = oneshot::channel::<()>();

    // 保存服务器信息
    {
        let mut info = state.server_info.lock().map_err(|e| e.to_string())?;
        *info = Some(ServerInfo {
            ip: local_ip.clone(),
            port,
            url: server_url.clone(),
            recording_dir: recording_dir_str.clone(),
        });
    }

    // 保存关闭句柄
    {
        let mut handle = state.server_handle.lock().map_err(|e| e.to_string())?;
        *handle = Some(tx);
    }

    // 在后台线程中启动 HTTP 服务器
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        run_http_server(addr, recording_dir, rx, app_handle).await;
    });

    Ok(ServerInfo {
        ip: local_ip,
        port,
        url: server_url,
        recording_dir: recording_dir_str,
    })
}

/// 停止文件分享服务器
#[tauri::command]
pub async fn stop_file_share_server(app: AppHandle) -> Result<(), String> {
    let state = app.state::<FileShareServerState>();

    let tx = {
        let mut handle = state.server_handle.lock().map_err(|e| e.to_string())?;
        handle.take()
    };

    if let Some(tx) = tx {
        let _ = tx.send(());
        println!("[FileShareServer] 文件分享服务器已停止");
    }

    // 清除服务器信息
    {
        let mut info = state.server_info.lock().map_err(|e| e.to_string())?;
        *info = None;
    }

    Ok(())
}

/// 获取服务器信息
#[tauri::command]
pub async fn get_file_share_server_info(app: AppHandle) -> Result<Option<ServerInfo>, String> {
    let state = app.state::<FileShareServerState>();
    let info = state.server_info.lock().map_err(|e| e.to_string())?;
    Ok(info.clone())
}

/// 获取本机 IP 地址
fn get_local_ip() -> Option<String> {
    // 使用 if-addrs crate 获取本机 IP
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        if !iface.is_loopback() && iface.ip().is_ipv4() {
            return Some(iface.ip().to_string());
        }
    }
    None
}

/// 查找可用端口
fn find_available_port() -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind("0.0.0.0:0")?;
    let addr = listener.local_addr()?;
    Ok(addr.port())
}

/// 运行 HTTP 服务器
async fn run_http_server(
    addr: SocketAddr,
    recording_dir: PathBuf,
    shutdown_rx: oneshot::Receiver<()>,
    _app: AppHandle,
) {
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};

    let running = Arc::new(AtomicBool::new(true));
    let running_clone = running.clone();

    // 设置关闭信号处理
    tokio::spawn(async move {
        if shutdown_rx.await.is_ok() {
            running_clone.store(false, Ordering::SeqCst);
        }
    });

    // 使用标准库的 TcpListener 创建简单的 HTTP 服务器
    let listener = match TcpListener::bind(addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[FileShareServer] 绑定端口失败: {}", e);
            return;
        }
    };

    println!("[FileShareServer] HTTP 服务器已启动: http://{}", addr);

    // 设置非阻塞模式
    listener
        .set_nonblocking(true)
        .expect("Failed to set non-blocking");

    while running.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let recording_dir = recording_dir.clone();
                let running = running.clone();

                // 在新任务中处理请求
                tokio::spawn(async move {
                    handle_client(&mut stream, &recording_dir, running).await;
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                // 没有连接可用，短暂休眠
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            Err(e) => {
                eprintln!("[FileShareServer] 接受连接失败: {}", e);
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    }

    println!("[FileShareServer] HTTP 服务器已关闭");
}

/// 处理客户端请求
async fn handle_client(
    stream: &mut std::net::TcpStream,
    recording_dir: &PathBuf,
    _running: Arc<std::sync::atomic::AtomicBool>,
) {
    use std::io::{BufRead, BufReader};

    // 读取请求
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request_line = String::new();

    if reader.read_line(&mut request_line).is_err() {
        return;
    }

    // 解析请求路径
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }

    let path = parts[1];
    println!("[FileShareServer] 请求: {}", path);

    // 读取所有请求头
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line == "\r\n" || line.is_empty() {
            break;
        }
    }

    // 处理请求
    if path == "/" || path == "/index.html" {
        // 返回文件列表页面
        let (status, content_type, body) = generate_file_list_page(recording_dir);
        send_text_response(stream, status, content_type, &body);
    } else if path.starts_with("/download/") {
        // 下载文件（二进制）
        let filename = &path[10..]; // 去掉 "/download/"
        serve_binary_file(stream, recording_dir, filename);
    } else if path.starts_with("/api/files") {
        // 返回文件列表 JSON
        let (status, content_type, body) = generate_file_list_json(recording_dir);
        send_text_response(stream, status, content_type, &body);
    } else {
        // 404
        send_text_response(stream, 404, "text/html", "<h1>404 Not Found</h1>");
    }
}

/// 发送文本响应
fn send_text_response(
    stream: &mut std::net::TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) {
    use std::io::Write;
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        get_status_text(status),
        content_type,
        body.len(),
        body
    );

    if stream.write_all(response.as_bytes()).is_err() {
        eprintln!("[FileShareServer] 发送响应失败");
    }
}

/// 提供二进制文件下载
fn serve_binary_file(
    stream: &mut std::net::TcpStream,
    recording_dir: &PathBuf,
    filename: &str,
) {
    use std::io::Write;

    // 安全检查：防止路径遍历攻击
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        let response = "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html\r\nContent-Length: 21\r\nConnection: close\r\n\r\n<h1>400 Bad Request</h1>";
        let _ = stream.write_all(response.as_bytes());
        return;
    }

    let file_path = recording_dir.join(filename);

    if !file_path.exists() || !file_path.is_file() {
        let response = "HTTP/1.1 404 Not Found\r\nContent-Type: text/html\r\nContent-Length: 21\r\nConnection: close\r\n\r\n<h1>404 File Not Found</h1>";
        let _ = stream.write_all(response.as_bytes());
        return;
    }

    // 获取文件大小
    let file_size = match fs::metadata(&file_path) {
        Ok(meta) => meta.len(),
        Err(_) => {
            let response = "HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/html\r\nContent-Length: 28\r\nConnection: close\r\n\r\n<h1>500 Internal Server Error</h1>";
            let _ = stream.write_all(response.as_bytes());
            return;
        }
    };

    // 确定 MIME 类型
    let content_type = match file_path.extension().and_then(|e| e.to_str()) {
        Some("mp4") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    };

    // 发送 HTTP 响应头
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nContent-Disposition: attachment; filename=\"{}\"\r\nConnection: close\r\n\r\n",
        content_type,
        file_size,
        filename
    );

    if stream.write_all(headers.as_bytes()).is_err() {
        eprintln!("[FileShareServer] 发送响应头失败");
        return;
    }

    // 以流式方式发送文件内容（避免将整个文件加载到内存）
    match fs::File::open(&file_path) {
        Ok(mut file) => {
            // 使用 64KB 缓冲区进行流式传输
            let mut buffer = [0u8; 65536];
            loop {
                match file.read(&mut buffer) {
                    Ok(0) => break, // 文件读取完毕
                    Ok(n) => {
                        if stream.write_all(&buffer[..n]).is_err() {
                            eprintln!("[FileShareServer] 发送文件数据失败");
                            break;
                        }
                    }
                    Err(e) => {
                        eprintln!("[FileShareServer] 读取文件失败: {}", e);
                        break;
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("[FileShareServer] 打开文件失败: {}", e);
        }
    }
}

/// 获取状态码文本
fn get_status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    }
}

/// 生成文件列表页面
fn generate_file_list_page(recording_dir: &PathBuf) -> (u16, &'static str, String) {
    let files = match fs::read_dir(recording_dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path().is_file()
                    && e.path()
                        .extension()
                        .map(|ext| ext == "mp4" || ext == "mkv" || ext == "webm")
                        .unwrap_or(false)
            })
            .collect::<Vec<_>>(),
        Err(_) => return (500, "text/html", "<h1>500 Internal Server Error</h1>".to_string()),
    };

    let mut html = String::from(
        r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>录制文件下载</title>
    <style>
        * { margin: 0; padding: 0; box-sizing: border-box; }
        body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #f5f5f5; padding: 20px; }
        .container { max-width: 800px; margin: 0 auto; }
        h1 { color: #333; margin-bottom: 20px; font-size: 24px; }
        .file-list { background: white; border-radius: 8px; box-shadow: 0 2px 8px rgba(0,0,0,0.1); overflow: hidden; }
        .file-item { padding: 16px 20px; border-bottom: 1px solid #eee; display: flex; justify-content: space-between; align-items: center; }
        .file-item:last-child { border-bottom: none; }
        .file-name { color: #333; font-size: 14px; word-break: break-all; }
        .file-size { color: #999; font-size: 12px; margin-top: 4px; }
        .download-btn { background: #1890ff; color: white; border: none; padding: 8px 16px; border-radius: 4px; cursor: pointer; text-decoration: none; font-size: 14px; }
        .download-btn:hover { background: #40a9ff; }
        .empty { text-align: center; padding: 40px; color: #999; }
    </style>
</head>
<body>
    <div class="container">
        <h1>📹 录制文件下载</h1>
        <div class="file-list">
"#,
    );

    if files.is_empty() {
        html.push_str("            <div class='empty'>暂无录制文件</div>\n");
    } else {
        for file in files {
            let filename = file.file_name().to_string_lossy().to_string();
            let size = match file.metadata() {
                Ok(meta) => format_file_size(meta.len()),
                Err(_) => "未知大小".to_string(),
            };

            html.push_str(&format!(
                r#"            <div class="file-item">
                <div>
                    <div class="file-name">{}</div>
                    <div class="file-size">{}</div>
                </div>
                <a href="/download/{}" class="download-btn">下载</a>
            </div>
"#,
                filename, size, filename
            ));
        }
    }

    html.push_str(
        r#"        </div>
    </div>
</body>
</html>"#,
    );

    (200, "text/html; charset=utf-8", html)
}

/// 生成文件列表 JSON
fn generate_file_list_json(recording_dir: &PathBuf) -> (u16, &'static str, String) {
    let files = match fs::read_dir(recording_dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path().is_file()
                    && e.path()
                        .extension()
                        .map(|ext| ext == "mp4" || ext == "mkv" || ext == "webm")
                        .unwrap_or(false)
            })
            .map(|e| {
                let filename = e.file_name().to_string_lossy().to_string();
                let size = match e.metadata() {
                    Ok(meta) => meta.len(),
                    Err(_) => 0,
                };
                serde_json::json!({
                    "name": filename,
                    "size": size,
                    "url": format!("/download/{}", filename)
                })
            })
            .collect::<Vec<_>>(),
        Err(_) => return (500, "application/json", "[]".to_string()),
    };

    let json = serde_json::to_string(&files).unwrap_or_default();
    (200, "application/json", json)
}

/// 提供文件下载
fn serve_file(recording_dir: &PathBuf, filename: &str) -> (u16, &'static str, String) {
    // 安全检查：防止路径遍历攻击
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return (400, "text/html", "<h1>400 Bad Request</h1>".to_string());
    }

    let file_path = recording_dir.join(filename);

    if !file_path.exists() || !file_path.is_file() {
        return (404, "text/html", "<h1>404 File Not Found</h1>".to_string());
    }

    // 读取文件内容
    let mut file = match fs::File::open(&file_path) {
        Ok(f) => f,
        Err(_) => return (500, "text/html", "<h1>500 Internal Server Error</h1>".to_string()),
    };

    let mut content = Vec::new();
    if file.read_to_end(&mut content).is_err() {
        return (500, "text/html", "<h1>500 Internal Server Error</h1>".to_string());
    }

    // 确定 MIME 类型
    let content_type = match file_path.extension().and_then(|e| e.to_str()) {
        Some("mp4") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    };

    // 对于二进制文件，我们需要特殊处理
    // 这里返回一个标记，让调用者知道这是二进制文件
    if content_type.starts_with("video/") || content_type == "application/octet-stream" {
        // 返回特殊标记，实际处理在 handle_client 中
        (200, content_type, String::from_utf8_lossy(&content).to_string())
    } else {
        (200, content_type, String::from_utf8_lossy(&content).to_string())
    }
}

/// 格式化文件大小
fn format_file_size(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    let k = 1024.0;
    let sizes = ["B", "KB", "MB", "GB"];
    let i = (bytes as f64).log(k).floor() as usize;
    let i = i.min(sizes.len() - 1);
    format!("{:.2} {}", bytes as f64 / k.powi(i as i32), sizes[i])
}
