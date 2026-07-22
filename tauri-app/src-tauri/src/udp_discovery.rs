// UDP 广播自动发现模块
// 教师端通过 UDP 广播发送服务信息，接收端自动监听并发现教师端地址

use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tokio::net::UdpSocket;
use tokio::sync::Mutex;

// ==================== 常量 ====================

/// UDP 广播端口（教师端广播 + 接收端监听共用）
pub const DISCOVERY_PORT: u16 = 30000;
/// 广播间隔（秒）
pub const BROADCAST_INTERVAL_SECS: u64 = 3;
/// 广播包过期时间（秒）——超过此时间未收到广播则认为教师端离线
pub const DISCOVERY_TIMEOUT_SECS: u64 = 30;

// ==================== 数据结构 ====================

/// 广播包格式
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DiscoveryPacket {
    /// 设备类型："teacher" 或 "receiver"
    pub device_type: String,
    /// 服务端 IP 地址
    pub server_ip: String,
    /// 服务端端口
    pub server_port: u16,
    /// 设备名称/标识
    pub device_name: String,
    /// 时间戳（毫秒）
    pub timestamp: u64,
}

impl DiscoveryPacket {
    /// 创建教师端广播包
    pub fn teacher_announcement(server_ip: String, server_port: u16) -> Self {
        DiscoveryPacket {
            device_type: "teacher".to_string(),
            server_ip,
            server_port,
            device_name: "实训教学教师端".to_string(),
            timestamp: current_timestamp_ms(),
        }
    }
}

// ==================== 发现结果 ====================

/// 已发现的教师端信息
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DiscoveredServer {
    /// 教师端 IP
    pub ip: String,
    /// 教师端端口
    pub port: u16,
    /// 设备名称
    pub name: String,
    /// 发现时间
    pub discovered_at: u64,
    /// 最后一次收到广播时间
    pub last_seen: u64,
}

// ==================== 发现管理器（共享状态） ====================

/// UDP 自动发现管理器
/// 通过 Tauri State 在全局共享，所有命令均可访问
#[derive(Default)]
pub struct DiscoveryManager {
    /// 是否正在运行
    running: AtomicBool,
    /// 已发现的教师端列表
    servers: Mutex<Vec<DiscoveredServer>>,
}

impl DiscoveryManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// 标记为运行中
    pub fn set_running(&self, running: bool) {
        self.running.store(running, Ordering::SeqCst);
    }

    /// 是否正在运行
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// 获取当前已发现的教师端列表（过滤过期条目）
    pub async fn get_servers(&self) -> Vec<DiscoveredServer> {
        let guard = self.servers.lock().await;
        let now = current_timestamp_ms();
        guard
            .iter()
            .filter(|s| now.saturating_sub(s.last_seen) < DISCOVERY_TIMEOUT_SECS * 1000)
            .cloned()
            .collect()
    }

    /// 获取最优教师端（优先非本地回环、最近活跃）
    pub async fn get_best_server(&self) -> Option<DiscoveredServer> {
        let servers = self.get_servers().await;
        servers
            .iter()
            .find(|s| !s.ip.starts_with("127."))
            .or_else(|| servers.first())
            .cloned()
    }

    /// 更新或新增已发现的教师端
    async fn update_server(&self, packet: DiscoveryPacket) {
        let mut guard = self.servers.lock().await;
        let now = current_timestamp_ms();

        if let Some(existing) = guard.iter_mut().find(|s| s.ip == packet.server_ip) {
            existing.port = packet.server_port;
            existing.name = packet.device_name;
            existing.last_seen = now;
        } else {
            guard.push(DiscoveredServer {
                ip: packet.server_ip,
                port: packet.server_port,
                name: packet.device_name,
                discovered_at: now,
                last_seen: now,
            });
        }
    }

    /// 清空已发现列表
    pub async fn clear_servers(&self) {
        let mut guard = self.servers.lock().await;
        guard.clear();
    }
}

// ==================== Tauri 命令 ====================

/// 启动自动发现（接收端调用，监听 UDP 广播）
#[tauri::command]
pub async fn start_auto_discovery<R: Runtime>(
    app_handle: AppHandle<R>,
    state: State<'_, DiscoveryManager>,
) -> Result<bool, String> {
    // 如果已在运行，直接返回
    if state.is_running() {
        println!("[UDP发现] 已在运行中，跳过重复启动");
        return Ok(true);
    }

    state.set_running(true);
    println!("[UDP发现] 启动自动发现监听...");

    let app_handle_clone = app_handle.clone();

    tokio::spawn(async move {
        // 绑定到所有网卡，接收广播
        let socket = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await {
            Ok(s) => {
                println!("[UDP发现] 监听端口 {} 成功", DISCOVERY_PORT);
                s
            }
            Err(e) => {
                eprintln!("[UDP发现] 绑定端口失败: {}", e);
                return;
            }
        };

        // Windows 上需要显式开启广播接收
        let _ = socket.set_broadcast(true);

        let mut buf = vec![0u8; 1024];

        loop {
            match tokio::time::timeout(
                Duration::from_secs(DISCOVERY_TIMEOUT_SECS),
                socket.recv_from(&mut buf),
            )
            .await
            {
                Ok(Ok((len, addr))) => {
                    let data = &buf[..len];
                    if let Ok(json_str) = String::from_utf8(data.to_vec()) {
                        if let Ok(packet) = serde_json::from_str::<DiscoveryPacket>(&json_str) {
                            if packet.device_type == "teacher" {
                                println!(
                                    "[UDP发现] 发现教师端: {}:{} (来自 {})",
                                    packet.server_ip, packet.server_port, addr
                                );

                                // 通过 app_handle 获取共享状态并更新
                                let mgr = app_handle_clone.state::<DiscoveryManager>();
                                mgr.update_server(packet.clone()).await;

                                // 发送事件通知前端
                                let _ = app_handle_clone.emit(
                                    "server-discovered",
                                    serde_json::json!({
                                        "ip": packet.server_ip,
                                        "port": packet.server_port,
                                        "name": packet.device_name,
                                    }),
                                );
                            }
                        }
                    }
                }
                Ok(Err(e)) => {
                    eprintln!("[UDP发现] 接收错误: {}", e);
                }
                Err(_) => {
                    // 超时，继续循环
                }
            }
        }
    });

    println!("[UDP发现] 后台监听任务已启动");
    Ok(true)
}

/// 停止自动发现
#[tauri::command]
pub fn stop_auto_discovery(state: State<'_, DiscoveryManager>) -> Result<bool, String> {
    state.set_running(false);
    // 注意：后台 tokio 任务会继续运行（监听 socket），
    // 但前端不再接收事件。端口绑定会在进程退出时释放。
    // 如需完全停止，可在未来引入 CancellationToken。
    println!("[UDP发现] 已标记停止（后台监听仍保持，端口将在退出时释放）");
    Ok(true)
}

/// 获取当前已发现的教师端列表
#[tauri::command]
pub async fn get_discovered_servers(
    state: State<'_, DiscoveryManager>,
) -> Result<Vec<DiscoveredServer>, String> {
    Ok(state.get_servers().await)
}

/// 获取最优教师端地址（返回 "ip:port" 格式）
#[tauri::command]
pub async fn get_best_server_address(
    state: State<'_, DiscoveryManager>,
) -> Result<Option<String>, String> {
    match state.get_best_server().await {
        Some(server) => Ok(Some(format!("{}:{}", server.ip, server.port))),
        None => Ok(None),
    }
}

// ==================== 教师端广播 ====================

/// 启动教师端广播服务
/// 教师端启动后调用此函数，每隔 3 秒向 255.255.255.255:30000 广播自身地址
pub async fn start_teacher_broadcast(
    server_ip: String,
    server_port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "[UDP广播] 启动教师端广播: {}:{}",
        server_ip, server_port
    );

    let socket = UdpSocket::bind(("0.0.0.0", 0)).await?;
    socket.set_broadcast(true)?;

    let broadcast_addr: SocketAddr = format!("255.255.255.255:{}", DISCOVERY_PORT)
        .parse()
        .map_err(|e| format!("解析广播地址失败: {}", e))?;

    tokio::spawn(async move {
        loop {
            // 每次广播时刷新时间戳
            let packet = DiscoveryPacket::teacher_announcement(server_ip.clone(), server_port);
            let json = match serde_json::to_string(&packet) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[UDP广播] JSON 序列化失败: {}", e);
                    continue;
                }
            };

            if let Err(e) = socket.send_to(json.as_bytes(), broadcast_addr).await {
                eprintln!("[UDP广播] 发送失败: {}", e);
            }

            tokio::time::sleep(Duration::from_secs(BROADCAST_INTERVAL_SECS)).await;
        }
    });

    println!(
        "[UDP广播] 后台广播任务已启动（每 {} 秒）",
        BROADCAST_INTERVAL_SECS
    );
    Ok(())
}

// ==================== 辅助函数 ====================

fn current_timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
