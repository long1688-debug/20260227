/// Windows TTS 服务 - 使用 Windows SAPI 提供可靠的语音播报
///
/// 用于解决 WebView2 中 speechSynthesis API 不可靠的问题
/// 通过 Tauri 命令暴露给前端调用
/// 支持异步可中断：tts_speak 后台执行，tts_stop 可中途取消

use std::sync::atomic::{AtomicBool, AtomicU32};

// 全局当前进程 PID，用于 tts_stop 读取并杀掉
static CURRENT_PID: AtomicU32 = AtomicU32::new(0);
// 取消信号：tts_stop 设置此标志，speak_windows 检测到后停止重试
static CANCELLED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "windows")]
mod platform {
    use std::process::{Command, Stdio};
    use std::sync::atomic::Ordering;
    use super::{CURRENT_PID, CANCELLED};

    /// 使用 Windows SAPI 朗读中文文本
    /// 可通过 tts_stop 中途取消
    pub fn speak_windows(text: &str, rate: f64, volume: f64) -> Result<bool, String> {
        // 重置取消信号
        CANCELLED.store(false, Ordering::SeqCst);

        // 对文本进行转义，防止 PowerShell 注入
        let escaped_text = text
            .replace('"', "'")
            .replace('`', "")
            .replace('$', "")
            .replace('\n', " ")
            .replace('\r', "");

        let ps_script = format!(
            r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth.Rate = {rate}
$synth.Volume = {volume}
try {{ $synth.SelectVoice('Microsoft Huihui Desktop') }} catch {{ }}
$synth.Speak('{text}')
"#,
            rate = (rate * 10.0 - 10.0).round() as i32,
            volume = (volume * 100.0).round() as i32,
            text = escaped_text
        );

        // 启动 PowerShell 进程
        let mut ps_cmd = Command::new("powershell");
        ps_cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        {
            use std::os::windows::process::CommandExt;
            ps_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = match ps_cmd.spawn()
        {
            Ok(c) => c,
            Err(e) => return Err(format!("PowerShell 启动失败: {}", e)),
        };

        // 保存 PID 供 tts_stop 使用
        let pid = child.id();
        CURRENT_PID.store(pid, Ordering::SeqCst);
        log::info!("[TTS] 开始播报, PID={}: {}", pid, text);

        // 等待进程完成（tts_stop 会通过 taskkill 杀掉进程，导致 wait 立即返回）
        let status = child.wait();

        // 检查是否被取消
        if CANCELLED.load(Ordering::SeqCst) {
            // 被 tts_stop 取消，不报错
            CURRENT_PID.store(0, Ordering::SeqCst);
            return Ok(true);
        }

        match status {
            Ok(exit_status) if exit_status.success() => {
                log::info!("[TTS] 播报成功: {}", text);
                CURRENT_PID.store(0, Ordering::SeqCst);
                Ok(true)
            }
            Ok(_) => {
                // 首次尝试失败，尝试备选方案（不指定语音）
                if CANCELLED.load(Ordering::SeqCst) {
                    CURRENT_PID.store(0, Ordering::SeqCst);
                    return Ok(true);
                }

                let fallback_script = format!(
                    r#"
Add-Type -AssemblyName System.Speech
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth.Rate = {rate}
$synth.Volume = {volume}
$synth.Speak('{text}')
"#,
                    rate = (rate * 10.0 - 10.0).round() as i32,
                    volume = (volume * 100.0).round() as i32,
                    text = escaped_text
                );

                let mut ps_cmd = Command::new("powershell");
                ps_cmd.args(["-NoProfile", "-NonInteractive", "-Command", &fallback_script]);
                {
                    use std::os::windows::process::CommandExt;
                    ps_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                }
                let fallback_output = ps_cmd
                    .output()
                    .map_err(|e| format!("PowerShell 备选执行失败: {}", e))?;

                CURRENT_PID.store(0, Ordering::SeqCst);

                if fallback_output.status.success() {
                    log::info!("[TTS] 默认语音播报成功: {}", text);
                    Ok(true)
                } else {
                    Err(format!(
                        "TTS 执行失败: {}",
                        String::from_utf8_lossy(&fallback_output.stderr)
                    ))
                }
            }
            Err(e) => {
                CURRENT_PID.store(0, Ordering::SeqCst);
                Err(format!("等待进程失败: {}", e))
            }
        }
    }

    /// 停止当前正在进行的 TTS 播报
    pub fn stop_tts() -> Result<(), String> {
        let pid = CURRENT_PID.load(Ordering::SeqCst);
        if pid == 0 {
            // 没有正在播报的进程
            return Ok(());
        }

        // 设置取消标志
        CANCELLED.store(true, Ordering::SeqCst);
        log::info!("[TTS] 停止播报, PID={}", pid);

        // 使用 taskkill 杀掉进程树
        let mut cmd = Command::new("taskkill");
        cmd.args(["/F", "/T", "/PID", &pid.to_string()]);
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let _ = cmd.spawn();

        // 等待一小段时间让 taskkill 完成（不阻塞调用者）
        std::thread::sleep(std::time::Duration::from_millis(500));
        CURRENT_PID.store(0, Ordering::SeqCst);

        Ok(())
    }

    /// 检查 Windows TTS 是否可用
    pub fn is_tts_available() -> bool {
        let mut ps_cmd = Command::new("powershell");
        ps_cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                r#"
try {
    Add-Type -AssemblyName System.Speech
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $voices = $synth.GetInstalledVoices()
    Write-Output $voices.Count
} catch {
    Write-Output 'ERROR'
}
"#,
            ]);
        {
            use std::os::windows::process::CommandExt;
            ps_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let output = ps_cmd.output();

        match output {
            Ok(o) if o.status.success() => {
                let stdout = String::from_utf8_lossy(&o.stdout);
                !stdout.contains("ERROR") && !stdout.trim().is_empty() && stdout.trim() != "0"
            }
            _ => false,
        }
    }

    /// 获取已安装的 TTS 语音列表
    pub fn get_installed_voices() -> Result<Vec<String>, String> {
        let mut ps_cmd = Command::new("powershell");
        ps_cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                r#"
try {
    Add-Type -AssemblyName System.Speech
    $synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $synth.GetInstalledVoices() | ForEach-Object { $_.VoiceInfo.Name }
} catch {
    Write-Output 'ERROR'
}
"#,
            ]);
        {
            use std::os::windows::process::CommandExt;
            ps_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let output = ps_cmd
            .output()
            .map_err(|e| format!("获取语音列表失败: {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "PowerShell 执行失败: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.contains("ERROR") {
            return Err("System.Speech 不可用".to_string());
        }

        let voices: Vec<String> = stdout
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();

        Ok(voices)
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    pub fn speak_windows(_text: &str, _rate: f64, _volume: f64) -> Result<bool, String> {
        Err("TTS 仅支持 Windows 平台".to_string())
    }

    pub fn stop_tts() -> Result<(), String> {
        Err("TTS 仅支持 Windows 平台".to_string())
    }

    pub fn is_tts_available() -> bool {
        false
    }

    pub fn get_installed_voices() -> Result<Vec<String>, String> {
        Err("TTS 仅支持 Windows 平台".to_string())
    }
}

// 重新导出
pub use platform::*;

// ==================== Tauri 命令 ====================

/// Tauri 命令：使用 Windows TTS 朗读文本（后台执行，可被 tts_stop 取消）
#[tauri::command]
pub async fn tts_speak(text: String, rate: Option<f64>, volume: Option<f64>) -> Result<bool, String> {
    let rate = rate.unwrap_or(1.0);
    let volume = volume.unwrap_or(1.0);

    // 在阻塞线程中执行，不阻塞 Tauri 主线程
    tokio::task::spawn_blocking(move || {
        speak_windows(&text, rate, volume)
    })
    .await
    .map_err(|e| format!("TTS 任务失败: {}", e))?
}

/// Tauri 命令：停止当前 TTS 播报
#[tauri::command]
pub fn tts_stop() -> Result<(), String> {
    stop_tts()
}

/// Tauri 命令：检查 Windows TTS 是否可用
#[tauri::command]
pub fn tts_is_available() -> bool {
    is_tts_available()
}

/// Tauri 命令：获取已安装的 TTS 语音列表
#[tauri::command]
pub fn tts_get_voices() -> Result<Vec<String>, String> {
    get_installed_voices()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tts_available() {
        let available = is_tts_available();
        println!("Windows TTS 可用: {}", available);
    }

    #[test]
    fn test_get_voices() {
        match get_installed_voices() {
            Ok(voices) => {
                println!("已安装的语音: {:?}", voices);
            }
            Err(e) => {
                println!("获取语音失败: {}", e);
            }
        }
    }
}
