// 接收端/学生端电源命令处理器
// 此模块用于在学生端/接收端接收并执行来自教师端的电源管理命令
//
// 使用方式：
// 1. 在接收端/学生端的WebSocket消息处理中调用 handle_power_command()
// 2. 当收到 type 为 "power-command" 的消息时，解析并执行相应的电源操作

use serde::{Deserialize, Serialize};

/// 电源命令消息（从教师端接收）
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PowerCommandMessage {
    #[serde(rename = "type")]
    pub message_type: String,
    pub action: String, // shutdown / restart / sleep
    #[serde(rename = "targetId")]
    pub target_id: String,
    pub timestamp: i64,
}

/// 电源命令执行结果
#[derive(Debug, Serialize, Clone)]
pub struct PowerCommandResult {
    pub success: bool,
    pub action: String,
    pub message: String,
    pub timestamp: i64,
}

/// 处理来自教师端的电源管理命令
///
/// # 参数
/// * `message` - WebSocket接收到的JSON消息字符串
///
/// # 返回
/// 返回执行结果，如果消息不是电源命令则返回None
pub fn handle_power_command(message: &str) -> Option<PowerCommandResult> {
    // 尝试解析为电源命令消息
    let cmd: PowerCommandMessage = match serde_json::from_str::<PowerCommandMessage>(message) {
        Ok(msg) if msg.message_type == "power-command" => msg,
        _ => return None, // 不是电源命令，返回None
    };

    println!(
        "[电源命令] 收到电源命令: action={}, targetId={}",
        cmd.action, cmd.target_id
    );

    // 执行相应的电源操作
    let result = match cmd.action.as_str() {
        "shutdown" => execute_local_shutdown(),
        "restart" => execute_local_restart(),
        "sleep" => execute_local_sleep(),
        _ => PowerCommandResult {
            success: false,
            action: cmd.action.clone(),
            message: format!("不支持的电源操作: {}", cmd.action),
            timestamp: chrono::Utc::now().timestamp_millis(),
        },
    };

    Some(result)
}

#[tauri::command]
pub fn local_shutdown() -> PowerCommandResult {
    execute_local_shutdown()
}

#[tauri::command]
pub fn local_restart() -> PowerCommandResult {
    execute_local_restart()
}

#[tauri::command]
pub fn local_sleep() -> PowerCommandResult {
    execute_local_sleep()
}

/// 执行本地关机
fn execute_local_shutdown() -> PowerCommandResult {
    println!("[电源命令] 执行本地关机");

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let mut cmd = Command::new("shutdown");
        cmd.args(&["/s", "/f", "/t", "0"]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let result = cmd.output();

        match result {
            Ok(_) => PowerCommandResult {
                success: true,
                action: "shutdown".to_string(),
                message: "正在关机...".to_string(),
                timestamp: chrono::Utc::now().timestamp_millis(),
            },
            Err(e) => PowerCommandResult {
                success: false,
                action: "shutdown".to_string(),
                message: format!("关机失败: {}", e),
                timestamp: chrono::Utc::now().timestamp_millis(),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        PowerCommandResult {
            success: false,
            action: "shutdown".to_string(),
            message: "仅支持Windows系统".to_string(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }
}

/// 执行本地重启
fn execute_local_restart() -> PowerCommandResult {
    println!("[电源命令] 执行本地重启");

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let mut cmd = Command::new("shutdown");
        cmd.args(&["/r", "/f", "/t", "0"]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let result = cmd.output();

        match result {
            Ok(_) => PowerCommandResult {
                success: true,
                action: "restart".to_string(),
                message: "正在重启...".to_string(),
                timestamp: chrono::Utc::now().timestamp_millis(),
            },
            Err(e) => PowerCommandResult {
                success: false,
                action: "restart".to_string(),
                message: format!("重启失败: {}", e),
                timestamp: chrono::Utc::now().timestamp_millis(),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        PowerCommandResult {
            success: false,
            action: "restart".to_string(),
            message: "仅支持Windows系统".to_string(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }
}

/// 执行本地休眠
fn execute_local_sleep() -> PowerCommandResult {
    println!("[电源命令] 执行本地休眠");

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let mut cmd = Command::new("shutdown");
        cmd.args(&["/h"]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let result = cmd.output();

        match result {
            Ok(_) => PowerCommandResult {
                success: true,
                action: "sleep".to_string(),
                message: "正在休眠...".to_string(),
                timestamp: chrono::Utc::now().timestamp_millis(),
            },
            Err(e) => PowerCommandResult {
                success: false,
                action: "sleep".to_string(),
                message: format!("休眠失败: {}", e),
                timestamp: chrono::Utc::now().timestamp_millis(),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        PowerCommandResult {
            success: false,
            action: "sleep".to_string(),
            message: "仅支持Windows系统".to_string(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_power_command() {
        let json = r#"{
            "type": "power-command",
            "action": "shutdown",
            "targetId": "receiver-001",
            "timestamp": 1234567890
        }"#;

        let result = handle_power_command(json);
        assert!(result.is_some());
        let cmd_result = result.unwrap();
        assert_eq!(cmd_result.action, "shutdown");
        // 注意：测试环境中关机命令会失败，所以success可能为false
    }

    #[test]
    fn test_ignore_non_power_command() {
        let json = r#"{
            "type": "other-message",
            "data": "test"
        }"#;

        let result = handle_power_command(json);
        assert!(result.is_none());
    }
}
