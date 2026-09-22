// Service Registry - 统一服务编排层
// 集中管理所有子进程/端口/健康检查，前端只调一个 get_service_status command

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

/// 服务状态枚举
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServiceStatus {
    Running,
    Stopped,
    Starting,
    Error(String),
}

/// 单个服务的详细信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub name: String,
    pub status: ServiceStatus,
    pub port: Option<u16>,
    pub pid: Option<u32>,
    pub description: String,
    pub protocol: Option<String>,
}

/// 全局服务注册表状态
pub struct ServiceRegistryState {
    pub services: Mutex<HashMap<String, ServiceInfo>>,
    pub health_check_running: AtomicBool,
}

impl Default for ServiceRegistryState {
    fn default() -> Self {
        Self {
            services: Mutex::new(HashMap::new()),
            health_check_running: AtomicBool::new(false),
        }
    }
}

impl ServiceRegistryState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个服务
    pub async fn register(&self, info: ServiceInfo) {
        let mut services = self.services.lock().await;
        services.insert(info.name.clone(), info);
    }

    /// 更新服务状态
    pub async fn update_status(&self, name: &str, status: ServiceStatus) {
        let mut services = self.services.lock().await;
        if let Some(service) = services.get_mut(name) {
            service.status = status;
        }
    }

    /// 更新服务 PID
    pub async fn update_pid(&self, name: &str, pid: Option<u32>) {
        let mut services = self.services.lock().await;
        if let Some(service) = services.get_mut(name) {
            service.pid = pid;
        }
    }

    /// 获取所有服务状态
    pub async fn get_all_services(&self) -> Vec<ServiceInfo> {
        let services = self.services.lock().await;
        services.values().cloned().collect()
    }

    /// 获取单个服务状态
    pub async fn get_service(&self, name: &str) -> Option<ServiceInfo> {
        let services = self.services.lock().await;
        services.get(name).cloned()
    }

    /// 检查端口是否可连接
    fn check_port(port: u16) -> bool {
        TcpStream::connect(("127.0.0.1", port))
            .map(|_| true)
            .unwrap_or(false)
    }
}

/// 初始化服务注册表（在应用启动时调用）
#[tauri::command]
pub async fn init_service_registry(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<ServiceRegistryState>();

    // 从全局网络配置读取服务端口（config/network.ini）
    let cfg = crate::network_config::get_config();

    // 注册已知服务
    let services = vec![
        ServiceInfo {
            name: "node_server".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(cfg.server.http_port),
            pid: None,
            description: "Node.js 主服务器 (HTTP + WebSocket)".to_string(),
            protocol: Some("HTTP/WS".to_string()),
        },
        ServiceInfo {
            name: "license_server".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(cfg.license.port),
            pid: None,
            description: "License 授权管理服务器".to_string(),
            protocol: Some("HTTP".to_string()),
        },
        ServiceInfo {
            name: "webrtc_signaling".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(cfg.server.ws_port),
            pid: None,
            description: "WebRTC 信令服务器".to_string(),
            protocol: Some("WebSocket".to_string()),
        },
        ServiceInfo {
            name: "zlmediakit".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(cfg.zlmediakit.http_port),
            pid: None,
            description: "ZLMediaKit 流媒体服务器".to_string(),
            protocol: Some("RTSP/RTMP/HTTP-FLV".to_string()),
        },
        ServiceInfo {
            name: "tcp_streaming".to_string(),
            status: ServiceStatus::Stopped,
            port: None,
            pid: None,
            description: "Rust 内嵌 TCP MJPEG 直播".to_string(),
            protocol: Some("TCP/MJPEG".to_string()),
        },
        ServiceInfo {
            name: "file_share".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(cfg.tcp_mjpeg.port_range_start),
            pid: None,
            description: "文件分享服务器".to_string(),
            protocol: Some("HTTP".to_string()),
        },
    ];

    for service in services {
        state.register(service).await;
    }

    Ok("服务注册表已初始化".to_string())
}

/// 获取所有服务状态
#[tauri::command]
pub async fn get_service_status(
    app_handle: AppHandle,
) -> Result<Vec<ServiceInfo>, String> {
    let state = app_handle.state::<ServiceRegistryState>();

    // 执行一次健康检查
    let services = state.services.lock().await;
    let mut updated_services = Vec::new();

    for (name, service) in services.iter() {
        let mut updated = service.clone();

        // 检查端口连通性
        if let Some(port) = service.port {
            if ServiceRegistryState::check_port(port) {
                updated.status = ServiceStatus::Running;
            } else if matches!(updated.status, ServiceStatus::Running) {
                updated.status = ServiceStatus::Stopped;
            }
        }

        updated_services.push(updated);
    }

    Ok(updated_services)
}

/// 获取单个服务状态
#[tauri::command]
pub async fn get_single_service_status(
    app_handle: AppHandle,
    name: String,
) -> Result<Option<ServiceInfo>, String> {
    let state = app_handle.state::<ServiceRegistryState>();
    Ok(state.get_service(&name).await)
}

/// 启动健康检查循环
#[tauri::command]
pub async fn start_health_check(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<ServiceRegistryState>();

    if state.health_check_running.swap(true, Ordering::SeqCst) {
        return Ok("健康检查已在运行中".to_string());
    }

    let app_handle_clone = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        let state = app_handle_clone.state::<ServiceRegistryState>();

        while state.health_check_running.load(Ordering::SeqCst) {
            // 执行健康检查
            let services_to_check: Vec<(String, Option<u16>, ServiceStatus)> = {
                let services = state.services.lock().await;
                services.iter().map(|(name, s)| (name.clone(), s.port, s.status.clone())).collect()
            };

            for (_name, port, status) in services_to_check {
                if let Some(port) = port {
                    let is_running = ServiceRegistryState::check_port(port);
                    let new_status = if is_running {
                        ServiceStatus::Running
                    } else {
                        ServiceStatus::Stopped
                    };

                    // 只在状态变化时更新
                    if !matches!(&status, ServiceStatus::Running if is_running)
                        && !matches!(&status, ServiceStatus::Stopped if !is_running)
                    {
                        state.update_status(&_name, new_status).await;
                    }
                }
            }

            // 每 5 秒检查一次
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
        }
    });

    Ok("健康检查已启动".to_string())
}

/// 停止健康检查
#[tauri::command]
pub async fn stop_health_check(app_handle: AppHandle) -> Result<String, String> {
    let state = app_handle.state::<ServiceRegistryState>();
    state.health_check_running.store(false, Ordering::SeqCst);
    Ok("健康检查已停止".to_string())
}

/// 统一启动所有核心服务
#[tauri::command]
pub async fn start_all_services(app_handle: AppHandle) -> Result<HashMap<String, String>, String> {
    let mut results = HashMap::new();

    // 1. 启动 Node.js 服务器
    #[cfg(feature = "server-manage")]
    {
        match crate::server_manager::start_backend_server(app_handle.clone()).await {
            Ok(pid) => {
                results.insert("node_server".to_string(), format!("已启动, PID={}", pid));
                let state = app_handle.state::<ServiceRegistryState>();
                state.update_status("node_server", ServiceStatus::Running).await;
                if let Ok(pid_num) = pid.parse::<u32>() {
                    state.update_pid("node_server", Some(pid_num)).await;
                }
            }
            Err(e) => {
                results.insert("node_server".to_string(), format!("启动失败: {}", e));
            }
        }
    }

    // 2. 启动 ZLMediaKit
    #[cfg(feature = "streaming-server")]
    {
        match crate::zlmediakit_manager::start_zlmediakit(app_handle.clone()).await {
            Ok(msg) => {
                results.insert("zlmediakit".to_string(), msg);
                let state = app_handle.state::<ServiceRegistryState>();
                state.update_status("zlmediakit", ServiceStatus::Running).await;
            }
            Err(e) => {
                results.insert("zlmediakit".to_string(), format!("启动失败: {}", e));
            }
        }
    }

    // 3. 启动健康检查
    let _ = start_health_check(app_handle).await;

    results.insert("health_check".to_string(), "已启动".to_string());

    Ok(results)
}

/// 统一停止所有核心服务
#[tauri::command]
pub async fn stop_all_services(app_handle: AppHandle) -> Result<HashMap<String, String>, String> {
    let mut results = HashMap::new();

    // 停止健康检查
    let _ = stop_health_check(app_handle.clone()).await;

    // 1. 停止 Node.js 服务器
    #[cfg(feature = "server-manage")]
    {
        match crate::server_manager::stop_backend_server(app_handle.clone()).await {
            Ok(_) => {
                results.insert("node_server".to_string(), "已停止".to_string());
                let state = app_handle.state::<ServiceRegistryState>();
                state.update_status("node_server", ServiceStatus::Stopped).await;
                state.update_pid("node_server", None).await;
            }
            Err(e) => {
                results.insert("node_server".to_string(), format!("停止失败: {}", e));
            }
        }
    }

    // 2. 停止 ZLMediaKit
    #[cfg(feature = "streaming-server")]
    {
        match crate::zlmediakit_manager::stop_zlmediakit(app_handle.clone()).await {
            Ok(msg) => {
                results.insert("zlmediakit".to_string(), msg);
                let state = app_handle.state::<ServiceRegistryState>();
                state.update_status("zlmediakit", ServiceStatus::Stopped).await;
            }
            Err(e) => {
                results.insert("zlmediakit".to_string(), format!("停止失败: {}", e));
            }
        }
    }

    Ok(results)
}
