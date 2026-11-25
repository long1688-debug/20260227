// 远程电源管理模块 - 支持 Wake-on-LAN 开机、远程关机、远程重启
// 用于教师端远程控制学生端/接收端的电源状态

use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

// ==================== 数据结构 ====================

/// 电源操作类型
#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum PowerAction {
    /// 远程开机（Wake-on-LAN）
    PowerOn,
    /// 远程关机
    Shutdown,
    /// 远程重启
    Restart,
    /// 休眠
    Sleep,
    /// 唤醒
    Wake,
}

impl std::fmt::Display for PowerAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PowerAction::PowerOn => write!(f, "开机"),
            PowerAction::Shutdown => write!(f, "关机"),
            PowerAction::Restart => write!(f, "重启"),
            PowerAction::Sleep => write!(f, "休眠"),
            PowerAction::Wake => write!(f, "唤醒"),
        }
    }
}

/// 电源操作结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PowerActionResult {
    pub success: bool,
    pub action: String,
    pub target: String,
    pub message: String,
    pub timestamp: u64,
}

/// 设备电源状态
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DevicePowerState {
    pub device_id: String,
    pub device_name: String,
    pub mac_address: String,
    pub ip_address: String,
    pub is_online: bool,
    pub last_seen: Option<u64>,
    pub supports_wol: bool,
}

// ==================== 电源管理器 ====================

/// 电源管理器状态
pub struct PowerManagementState {
    /// 操作历史记录
    pub action_history: Mutex<Vec<PowerActionResult>>,
    /// 是否正在执行操作
    pub is_operating: AtomicBool,
}

impl PowerManagementState {
    pub fn new() -> Self {
        Self {
            action_history: Mutex::new(Vec::new()),
            is_operating: AtomicBool::new(false),
        }
    }

    /// 添加操作记录
    pub async fn add_record(&self, record: PowerActionResult) {
        let mut history = self.action_history.lock().await;
        history.push(record);
        // 只保留最近100条记录
        if history.len() > 100 {
            history.remove(0);
        }
    }

    /// 获取操作历史
    pub async fn get_history(&self) -> Vec<PowerActionResult> {
        self.action_history.lock().await.clone()
    }
}

impl Default for PowerManagementState {
    fn default() -> Self {
        Self::new()
    }
}

// ==================== Wake-on-LAN 实现 ====================

/// 发送 Wake-on-LAN 魔法包
///
/// # 参数
/// * `mac_address` - 目标设备的MAC地址，格式如 "00:11:22:33:44:55" 或 "00-11-22-33-44-55"
/// * `broadcast_ip` - 广播地址，通常为 "255.255.255.255" 或子网广播地址
/// * `port` - 目标端口，通常为 9 或 7
///
/// # 返回
/// 成功返回 Ok(())，失败返回错误信息
pub fn send_wol_magic_packet(
    mac_address: &str,
    broadcast_ip: &str,
    port: u16,
) -> Result<(), String> {
    // 解析MAC地址
    let mac_bytes = parse_mac_address(mac_address)?;

    // 构建魔法包：6字节的0xFF + 16次目标MAC地址
    let mut magic_packet = Vec::with_capacity(102);

    // 6个0xFF作为同步流
    magic_packet.extend_from_slice(&[0xFF; 6]);

    // 重复16次MAC地址
    for _ in 0..16 {
        magic_packet.extend_from_slice(&mac_bytes);
    }

    // 创建UDP socket并发送
    let socket = UdpSocket::bind("0.0.0.0:0")
        .map_err(|e| format!("创建UDP socket失败: {}", e))?;

    socket
        .set_broadcast(true)
        .map_err(|e| format!("设置广播模式失败: {}", e))?;

    let broadcast_addr = format!("{}:{}", broadcast_ip, port);

    socket
        .send_to(&magic_packet, &broadcast_addr)
        .map_err(|e| format!("发送魔法包失败: {}", e))?;

    println!("[WOL] 已发送开机魔法包到 MAC: {}, 地址: {}", mac_address, broadcast_addr);
    Ok(())
}

/// 解析MAC地址字符串为字节数组
fn parse_mac_address(mac: &str) -> Result<[u8; 6], String> {
    // 支持格式: "00:11:22:33:44:55" 或 "00-11-22-33-44-55" 或 "001122334455"
    let cleaned = mac.replace(':', "").replace('-', "");

    if cleaned.len() != 12 {
        return Err(format!("无效的MAC地址格式: {}", mac));
    }

    let mut bytes = [0u8; 6];
    for i in 0..6 {
        let hex_str = &cleaned[i * 2..i * 2 + 2];
        bytes[i] = u8::from_str_radix(hex_str, 16)
            .map_err(|e| format!("MAC地址解析失败: {}", e))?;
    }

    Ok(bytes)
}

// ==================== 远程关机/重启实现（通过WebSocket发送命令到学生端/接收端） ====================

/// 通过WebSocket发送电源管理命令到目标设备
/// 目标设备收到命令后执行本地电源操作，无需远程认证
///
/// # 参数
/// * `target_id` - 目标设备ID（receiverId或studentId）
/// * `action` - 电源操作类型：shutdown/restart/sleep
///
/// # 返回
/// 成功返回消息，失败返回错误
pub fn send_power_command_via_ws(
    target_id: &str,
    action: &str,
) -> Result<String, String> {
    // 注意：实际的WebSocket发送逻辑需要在receiverStore中实现
    // 这里只是返回命令消息，由前端通过WebSocket发送
    let command = serde_json::json!({
        "type": "power-command",
        "action": action,
        "targetId": target_id,
        "timestamp": chrono::Utc::now().timestamp_millis()
    });

    println!("[电源管理] 发送电源命令到 {}: {}", target_id, action);
    Ok(command.to_string())
}

// ==================== 本地电源操作（用于学生端/接收端执行） ====================

/// 执行本地关机（学生端/接收端自身调用）
pub fn execute_local_shutdown() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("shutdown");
        cmd.args(&["/s", "/f", "/t", "0"]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        cmd.output()
            .map_err(|e| format!("执行关机命令失败: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("shutdown")
            .args(&["-h", "now"])
            .output()
            .map_err(|e| format!("执行关机命令失败: {}", e))?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("osascript")
            .args(&["-e", "tell application \"Finder\" to shut down"])
            .output()
            .map_err(|e| format!("执行关机命令失败: {}", e))?;
    }

    println!("[电源管理] 执行本地关机");
    Ok(())
}

/// 执行本地重启（学生端/接收端自身调用）
pub fn execute_local_restart() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("shutdown");
        cmd.args(&["/r", "/f", "/t", "0"]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        cmd.output()
            .map_err(|e| format!("执行重启命令失败: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("shutdown")
            .args(&["-r", "now"])
            .output()
            .map_err(|e| format!("执行重启命令失败: {}", e))?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("osascript")
            .args(&["-e", "tell application \"Finder\" to restart"])
            .output()
            .map_err(|e| format!("执行重启命令失败: {}", e))?;
    }

    println!("[电源管理] 执行本地重启");
    Ok(())
}

/// 执行本地休眠
pub fn execute_local_sleep() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("shutdown");
        cmd.args(&["/h"]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        cmd.output()
            .map_err(|e| format!("执行休眠命令失败: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("systemctl")
            .args(&["suspend"])
            .output()
            .map_err(|e| format!("执行休眠命令失败: {}", e))?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("osascript")
            .args(&["-e", "tell application \"Finder\" to sleep"])
            .output()
            .map_err(|e| format!("执行休眠命令失败: {}", e))?;
    }

    println!("[电源管理] 执行本地休眠");
    Ok(())
}

// ==================== Tauri 命令 ====================

/// 发送 Wake-on-LAN 魔法包（远程开机）
#[tauri::command]
pub async fn wol_send_magic_packet(
    mac_address: String,
    broadcast_ip: Option<String>,
    port: Option<u16>,
) -> Result<PowerActionResult, String> {
    let ip = broadcast_ip.unwrap_or_else(|| "255.255.255.255".to_string());
    let p = port.unwrap_or(9);

    println!(
        "[WOL] 发送开机魔法包: MAC={}, IP={}, Port={}",
        mac_address, ip, p
    );

    match send_wol_magic_packet(&mac_address, &ip, p) {
        Ok(()) => {
            let result = PowerActionResult {
                success: true,
                action: "开机".to_string(),
                target: mac_address.clone(),
                message: format!("已向 MAC 地址 {} 发送开机魔法包", mac_address),
                timestamp: current_timestamp_ms(),
            };
            Ok(result)
        }
        Err(e) => {
            let _result = PowerActionResult {
                success: false,
                action: "开机".to_string(),
                target: mac_address.clone(),
                message: format!("开机失败: {}", e),
                timestamp: current_timestamp_ms(),
            };
            Err(e)
        }
    }
}

/// 远程关机（通过WebSocket发送命令到学生端/接收端，无需认证）
#[tauri::command]
pub async fn remote_power_off(
    target_id: String,
    app_handle: AppHandle,
) -> Result<PowerActionResult, String> {
    println!("[电源管理] 远程关机: {}", target_id);

    let result = match send_power_command_via_ws(&target_id, "shutdown") {
        Ok(_) => PowerActionResult {
            success: true,
            action: "关机".to_string(),
            target: target_id.clone(),
            message: format!("已向 {} 发送关机命令", target_id),
            timestamp: current_timestamp_ms(),
        },
        Err(e) => PowerActionResult {
            success: false,
            action: "关机".to_string(),
            target: target_id.clone(),
            message: format!("关机失败: {}", e),
            timestamp: current_timestamp_ms(),
        },
    };

    // 发送事件到前端
    let _ = app_handle.emit("power-action-result", &result);

    if result.success {
        Ok(result)
    } else {
        Err(result.message.clone())
    }
}

/// 远程重启（通过WebSocket发送命令到学生端/接收端，无需认证）
#[tauri::command]
pub async fn remote_restart(
    target_id: String,
    app_handle: AppHandle,
) -> Result<PowerActionResult, String> {
    println!("[电源管理] 远程重启: {}", target_id);

    let result = match send_power_command_via_ws(&target_id, "restart") {
        Ok(_) => PowerActionResult {
            success: true,
            action: "重启".to_string(),
            target: target_id.clone(),
            message: format!("已向 {} 发送重启命令", target_id),
            timestamp: current_timestamp_ms(),
        },
        Err(e) => PowerActionResult {
            success: false,
            action: "重启".to_string(),
            target: target_id.clone(),
            message: format!("重启失败: {}", e),
            timestamp: current_timestamp_ms(),
        },
    };

    // 发送事件到前端
    let _ = app_handle.emit("power-action-result", &result);

    if result.success {
        Ok(result)
    } else {
        Err(result.message.clone())
    }
}

/// 远程休眠（通过WebSocket发送命令到学生端/接收端，无需认证）
#[tauri::command]
pub async fn remote_sleep(
    target_id: String,
    app_handle: AppHandle,
) -> Result<PowerActionResult, String> {
    println!("[电源管理] 远程休眠: {}", target_id);

    let result = match send_power_command_via_ws(&target_id, "sleep") {
        Ok(_) => PowerActionResult {
            success: true,
            action: "休眠".to_string(),
            target: target_id.clone(),
            message: format!("已向 {} 发送休眠命令", target_id),
            timestamp: current_timestamp_ms(),
        },
        Err(e) => PowerActionResult {
            success: false,
            action: "休眠".to_string(),
            target: target_id.clone(),
            message: format!("休眠失败: {}", e),
            timestamp: current_timestamp_ms(),
        },
    };

    // 发送事件到前端
    let _ = app_handle.emit("power-action-result", &result);

    if result.success {
        Ok(result)
    } else {
        Err(result.message.clone())
    }
}

/// 本地关机（学生端/接收端调用）
#[tauri::command]
pub async fn local_shutdown(app_handle: AppHandle) -> Result<(), String> {
    println!("[电源管理] 执行本地关机");

    let _result = PowerActionResult {
        success: true,
        action: "关机".to_string(),
        target: "local".to_string(),
        message: "正在关机...".to_string(),
        timestamp: current_timestamp_ms(),
    };

    let _ = app_handle.emit("power-action-result", &_result);

    execute_local_shutdown()
}

/// 本地重启（学生端/接收端调用）
#[tauri::command]
pub async fn local_restart(app_handle: AppHandle) -> Result<(), String> {
    println!("[电源管理] 执行本地重启");

    let result = PowerActionResult {
        success: true,
        action: "重启".to_string(),
        target: "local".to_string(),
        message: "正在重启...".to_string(),
        timestamp: current_timestamp_ms(),
    };

    let _ = app_handle.emit("power-action-result", &result);

    execute_local_restart()
}

/// 本地休眠
#[tauri::command]
pub async fn local_sleep(app_handle: AppHandle) -> Result<(), String> {
    println!("[电源管理] 执行本地休眠");

    let result = PowerActionResult {
        success: true,
        action: "休眠".to_string(),
        target: "local".to_string(),
        message: "正在休眠...".to_string(),
        timestamp: current_timestamp_ms(),
    };

    let _ = app_handle.emit("power-action-result", &result);

    execute_local_sleep()
}

/// 获取电源操作历史
#[tauri::command]
pub async fn get_power_action_history(
    state: tauri::State<'_, PowerManagementState>,
) -> Result<Vec<PowerActionResult>, String> {
    Ok(state.get_history().await)
}

/// 批量远程电源操作（无需认证）
#[tauri::command]
pub async fn batch_power_action(
    action: String,
    targets: Vec<String>,
    app_handle: AppHandle,
    state: tauri::State<'_, PowerManagementState>,
) -> Result<Vec<PowerActionResult>, String> {
    println!("[电源管理] 批量操作: {} 个目标, 动作: {}", targets.len(), action);

    let mut results = Vec::new();

    for target_id in targets {
        let result = match action.as_str() {
            "shutdown" => send_power_command_via_ws(&target_id, "shutdown"),
            "restart" => send_power_command_via_ws(&target_id, "restart"),
            "sleep" => send_power_command_via_ws(&target_id, "sleep"),
            _ => Err(format!("不支持的操作: {}", action)),
        };

        let record = PowerActionResult {
            success: result.is_ok(),
            action: action.clone(),
            target: target_id.clone(),
            message: result.unwrap_or_else(|e| e),
            timestamp: current_timestamp_ms(),
        };

        state.add_record(record.clone()).await;
        results.push(record);

        // 发送单个结果事件
        let _ = app_handle.emit("power-action-result", &results.last().unwrap());

        // 每个操作之间稍微延迟，避免系统负载过高
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    Ok(results)
}

// ==================== 辅助函数 ====================

fn current_timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
