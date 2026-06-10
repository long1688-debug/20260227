// Python Inference Manager - Python 推理服务管理
// 负责启动/停止 Python FastAPI + YOLOv8 推理服务

use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;
use std::time::Duration;
use reqwest;

/// Python 推理服务状态
pub struct PythonInferenceState {
    pub process: Mutex<Option<Child>>,
    pub is_running: AtomicBool,
    pub service_url: String,
}

impl Default for PythonInferenceState {
    fn default() -> Self {
        PythonInferenceState {
            process: Mutex::new(None),
            is_running: AtomicBool::new(false),
            service_url: "http://127.0.0.1:8000".to_string(),
        }
    }
}

impl PythonInferenceState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// 启动 Python 推理服务
#[tauri::command]
pub async fn start_python_inference(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<PythonInferenceState>();
    
    // 检查是否已有运行中的进程
    {
        let mut process = state.process.lock().await;
        if let Some(ref mut child) = *process {
            match child.try_wait() {
                Ok(Some(_)) => { /* 进程已退出，清理 */ }
                Ok(None) => {
                    // 进程还在运行，先检查健康状态
                    if check_service_health(&state.service_url).await {
                        return Err("Python 推理服务已在运行中".to_string());
                    }
                }
                Err(_) => {}
            }
            *process = None;
        }
    }

    // 获取 python-inference-service 目录路径
    let resource_path = app_handle
        .path()
        .resource_dir()
        .map_err(|e| format!("获取资源目录失败: {}", e))?;

    // 开发模式: 使用项目根目录下的 python-inference-service
    // 发布模式: 使用打包的 python-inference-service 目录
    #[cfg(debug_assertions)]
    let service_dir = {
        // 开发模式：直接使用 tauri-app 下的 python-inference-service
        let root_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")); // src-tauri 目录
        let dev_service_path = root_dir
            .parent() // tauri-app
            .map(|p| p.join("python-inference-service"))
            .ok_or_else(|| "无法定位 python-inference-service 目录".to_string())?;

        if !dev_service_path.exists() {
            resource_path.join("python-inference-service")
        } else {
            dev_service_path
        }
    };

    #[cfg(not(debug_assertions))]
    let service_dir = resource_path.join("python-inference-service");

    if !service_dir.exists() {
        return Err(format!("找不到 Python 推理服务目录: {}", service_dir.display()));
    }

    let main_py = service_dir.join("main.py");
    if !main_py.exists() {
        return Err(format!("找不到 main.py: {}", main_py.display()));
    }

    println!("[PythonInference] 启动 Python 推理服务: {}", service_dir.display());

    // 启动 Python 进程
    let child = Command::new("python")
        .arg("main.py")
        .current_dir(&service_dir)
        .env("PYTHONPATH", service_dir.join("packages").to_string_lossy().to_string())
        .spawn()
        .map_err(|e| format!("启动 Python 推理服务失败: {}", e))?;

    let pid = child.id();

    {
        let mut process = state.process.lock().await;
        *process = Some(child);
    }

    state.is_running.store(true, Ordering::SeqCst);

    // 等待服务启动（最多等待 30 秒）
    println!("[PythonInference] 等待服务启动...");
    let max_wait = 30;
    for i in 0..max_wait {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if check_service_health(&state.service_url).await {
            println!("[PythonInference] Python 推理服务已启动成功, PID={}, 耗时 {}s", pid, i + 1);
            return Ok(format!("{}", pid));
        }
        println!("[PythonInference] 等待中... {}s", i + 1);
    }

    println!("[PythonInference] 服务启动超时，但进程已创建 PID={}", pid);
    Ok(format!("{}", pid))
}

/// 停止 Python 推理服务
#[tauri::command]
pub async fn stop_python_inference(app_handle: AppHandle) -> Result<(), String> {
    let state = app_handle.state::<PythonInferenceState>();
    let mut process = state.process.lock().await;

    if let Some(ref mut child) = *process {
        let pid = child.id();
        
        // Windows 上需要先杀掉子树进程
        #[cfg(target_os = "windows")]
        {
            // 使用 taskkill 杀掉整个进程树
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .spawn();
        }

        #[cfg(not(target_os = "windows"))]
        {
            // Unix 系统直接 kill
            let _ = child.kill();
        }

        // 清理进程句柄
        let _ = child.wait(); // 等待进程完全退出
        *process = None;
        
        println!("[PythonInference] Python 推理服务已停止, PID={}", pid);
    }

    state.is_running.store(false, Ordering::SeqCst);
    Ok(())
}

/// 检查 Python 推理服务状态
#[tauri::command]
pub async fn check_python_inference_status(app_handle: AppHandle) -> Result<PythonInferenceStatus, String> {
    let state = app_handle.state::<PythonInferenceState>();
    
    let mut process_alive = false;
    {
        let mut process = state.process.lock().await;
        if let Some(ref mut child) = *process {
            match child.try_wait() {
                Ok(Some(_)) => {
                    *process = None;
                    process_alive = false;
                }
                Ok(None) => {
                    process_alive = true;
                }
                Err(_) => {
                    process_alive = false;
                }
            }
        } else {
            process_alive = false;
        }
    }

    if !process_alive {
        state.is_running.store(false, Ordering::SeqCst);
    }

    let service_healthy = check_service_health(&state.service_url).await;
    
    let pid = state.process.lock().await.as_ref().map(|c| c.id());

    Ok(PythonInferenceStatus {
        is_running: process_alive && service_healthy,
        pid,
        service_url: state.service_url.clone(),
        service_healthy,
    })
}

/// 重启 Python 推理服务
#[tauri::command]
pub async fn restart_python_inference(app_handle: AppHandle) -> Result<String, String> {
    // 先停止
    stop_python_inference(app_handle.clone()).await?;
    
    // 等待一秒
    tokio::time::sleep(Duration::from_secs(1)).await;
    
    // 再启动
    start_python_inference(app_handle).await
}

/// Python 推理服务状态信息
#[derive(serde::Serialize)]
pub struct PythonInferenceStatus {
    pub is_running: bool,
    pub pid: Option<u32>,
    pub service_url: String,
    pub service_healthy: bool,
}

async fn check_service_health(url: &str) -> bool {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .ok();

    if let Some(client) = client {
        let health_url = format!("{}/health", url);
        match client.get(&health_url).send().await {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    } else {
        false
    }
}

/// 在应用退出时自动清理
pub fn cleanup_on_exit(app_handle: &AppHandle) {
    let state = app_handle.state::<PythonInferenceState>();
    
    // 尝试获取进程锁并停止
    let mut process = state.process.blocking_lock();
    if let Some(ref mut child) = *process {
        let pid = child.id();
        
        #[cfg(target_os = "windows")]
        {
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .spawn();
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = child.kill();
        }
        
        println!("[PythonInference] 应用退出，已清理 Python 推理服务 PID={}", pid);
    }
    *process = None;
    
    state.is_running.store(false, Ordering::SeqCst);
}