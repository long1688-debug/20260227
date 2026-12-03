// Server Manager - Node.js 后端服务管理
// 负责启动/停止 Node.js HTTP API 服务器和 WebSocket 服务器

use std::process::{Child, Command};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

/// 全局存储子进程句柄
pub struct ServerState {
    pub server_process: Mutex<Option<Child>>,
}

impl Default for ServerState {
    fn default() -> Self {
        ServerState {
            server_process: Mutex::new(None),
        }
    }
}

/// 探测后端是否已在监听（GET /api/health）
///
/// 用于启动前判断：端口已被上一次会话残留或开发模式手动启动的后端占用时，
/// 直接复用而不是再拉起一个，避免目标端口 EADDRINUSE 导致启动失败。
pub async fn is_backend_alive(port: u16) -> bool {
    let url = format!("http://127.0.0.1:{}/api/health", port);
    match reqwest::Client::new()
        .get(&url)
        .timeout(std::time::Duration::from_millis(1500))
        .send()
        .await
    {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

/// 启动 Node.js 后端服务器
#[tauri::command]
pub async fn start_backend_server(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<ServerState>();

    // 检查是否已有运行中的进程
    {
        let mut process = state.server_process.lock().await;
        if let Some(ref mut child) = *process {
            match child.try_wait() {
                Ok(Some(_)) => { /* 进程已退出 */ }
                Ok(None) => return Err("后端服务器已在运行中".to_string()),
                Err(_) => {}
            }
            *process = None;
        }
    }

    // 端口已在监听 → 后端已由外部拉起（残留进程 / 开发模式手动启动），直接复用。
    // 注意：此时我们不持有子进程句柄，退出时不会去杀它。
    let http_port = crate::network_config::get_config().server.http_port;
    if is_backend_alive(http_port).await {
        println!(
            "[ServerManager] 端口 {} 已有后端在运行，直接复用（未接管进程）",
            http_port
        );
        return Ok("reused".to_string());
    }

    // 获取 server 目录路径（从 bundle resources 中）
    let resource_path = app_handle
        .path()
        .resource_dir()
        .map_err(|e| format!("获取资源目录失败: {}", e))?;

    // ==================== 定位服务器入口 ====================
    // 发布模式优先使用随包分发的自包含单文件可执行程序（pkg 打包，内置 Node 运行时），
    // 目标机器【无需安装 Node.js】；找不到再回退到 node + server.js 方式。
    #[cfg(not(debug_assertions))]
    let (server_program, server_entry, use_node) = {
        // 优先随包自包含 exe（pkg 打包，内置 Node 运行时），无需目标机器安装 Node.js。
        // 支持两种资源布局：resource_dir/server/dist/ 与 resource_dir/ 根目录
        let candidates = [
            resource_path
                .join("server")
                .join("dist")
                .join("TrainingTeachingSystem-Server.exe"),
            resource_path.join("TrainingTeachingSystem-Server.exe"),
        ];
        let bundled_exe = candidates.into_iter().find(|p| p.exists());
        if let Some(exe) = bundled_exe {
            (exe.clone(), exe, false)
        } else {
            // 回退：node + server.js（需要目标机器已安装 Node.js）
            let entry = resource_path.join("server").join("server.js");
            (std::path::PathBuf::from("node"), entry, true)
        }
    };

    #[cfg(debug_assertions)]
    let (server_program, server_entry, use_node) = {
        // 开发模式：直接使用项目根目录下的 server/server.js
        let root_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")); // src-tauri 目录
        let dev_server_path = root_dir
            .parent() // tauri-app
            .and_then(|p| p.parent()) // 项目根目录
            .map(|p| p.join("server").join("server.js"))
            .ok_or_else(|| "无法定位 server.js".to_string())?;

        let bundled_exe = resource_path
            .join("server")
            .join("dist")
            .join("TrainingTeachingSystem-Server.exe");

        if !dev_server_path.exists() {
            // 优先打包的 exe（资源目录可能已包含）
            if bundled_exe.exists() {
                (bundled_exe.clone(), bundled_exe, false)
            } else {
                let entry = resource_path.join("server").join("server.js");
                (std::path::PathBuf::from("node"), entry, true)
            }
        } else {
            (std::path::PathBuf::from("node"), dev_server_path, true)
        }
    };

    if !server_entry.exists() {
        return Err(format!("找不到服务器入口: {}", server_entry.display()));
    }

    // 运行时数据目录：pkg 打包的 exe 内部是只读虚拟文件系统，
    // 且证书 SAN 绑定 IP，必须落盘到可写的应用数据目录（按目标机器 IP 重新生成）。
    // server.js 支持 DATA_DIR / SSL_CERT / SSL_KEY 环境变量覆盖。
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    let server_data_dir = app_data_dir.join("server-data");
    let server_certs_dir = server_data_dir.join("certs");
    let _ = std::fs::create_dir_all(&server_data_dir);
    let _ = std::fs::create_dir_all(&server_certs_dir);

    // 启动后端进程（随包 exe 或 node 脚本）
    let mut cmd = Command::new(&server_program);
    if use_node {
        cmd.arg(&server_entry);
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let child = cmd
        .current_dir(server_entry.parent().unwrap_or(&resource_path))
        .env("DATA_DIR", &server_data_dir)
        .env("SSL_CERT", server_certs_dir.join("cert.pem"))
        .env("SSL_KEY", server_certs_dir.join("key.pem"))
        // 随包 FFmpeg：resource_dir/bin/ffmpeg.exe（全新电脑无系统 FFmpeg 时手机投屏转码依赖它）
        .env("FFMPEG_DIR", resource_path.join("bin"))
        .spawn()
        .map_err(|e| {
            if use_node {
                format!(
                    "启动 Node.js 服务器失败: {}。请确认目标机器已安装 Node.js，或安装包含随包 server 程序的完整安装包。",
                    e
                )
            } else {
                format!("启动后端服务器失败: {}", e)
            }
        })?;

    let pid = child.id();

    {
        let mut process = state.server_process.lock().await;
        *process = Some(child);
    }

    println!("[ServerManager] 后端服务器已启动, PID={}", pid);
    Ok(format!("{}", pid))
}

/// 停止 Node.js 后端服务器
#[tauri::command]
pub async fn stop_backend_server(app_handle: AppHandle) -> Result<(), String> {
    let state = app_handle.state::<ServerState>();
    let mut process = state.server_process.lock().await;

    if let Some(ref mut child) = *process {
        // Windows 上需要先杀掉子树进程
        #[cfg(target_os = "windows")]
        {
            let pid = child.id();
            let mut cmd = Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            let _ = cmd.spawn();
        }

        child.kill().map_err(|e| format!("停止服务器失败: {}", e))?;
        *process = None;
        println!("[ServerManager] 后端服务器已停止");
    }

    Ok(())
}

/// 检查后端服务器状态
#[tauri::command]
pub async fn check_backend_status(app_handle: AppHandle) -> Result<serde_json::Value, String> {
    let state = app_handle.state::<ServerState>();
    let mut process = state.server_process.lock().await;

    match process.as_mut() {
        Some(child) => match child.try_wait() {
            Ok(Some(status)) => Ok(serde_json::json!({
                "running": false,
                "pid": child.id(),
                "exit_code": status.code(),
                "message": "进程已退出"
            })),
            Ok(None) => Ok(serde_json::json!({
                "running": true,
                "pid": child.id(),
                "message": "运行中"
            })),
            Err(e) => Err(format!("检查进程状态失败: {}", e)),
        },
        None => Ok(serde_json::json!({
            "running": false,
            "pid": null,
            "message": "未启动"
        })),
    }
}

/// 同步停止内置后端（仅用于进程退出阶段）
///
/// 退出时异步任务可能被运行时提前回收，这里用同步方式直接杀进程树，
/// 避免 Node 后端残留占用 8080 导致下次启动 EADDRINUSE。
pub fn stop_backend_sync(app_handle: &AppHandle) {
    let state = app_handle.state::<ServerState>();
    let Ok(mut guard) = state.server_process.try_lock() else {
        return;
    };
    if let Some(child) = guard.as_mut() {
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
        *guard = None;
        println!("[ServerManager] 退出时已停止内置后端");
    }
}
