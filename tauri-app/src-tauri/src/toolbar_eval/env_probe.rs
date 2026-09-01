//! 环境指纹采集与同环境校验
//!
//! 对应 tasks.md 5.1。

use super::models::EnvFingerprint;

/// 采集环境指纹
pub fn capture_fingerprint() -> EnvFingerprint {
    let os_version = std::env::consts::OS.to_string();
    EnvFingerprint {
        cpu_model: String::new(),
        gpu_model: String::new(),
        memory_mb: 0,
        os_version,
        dpi: 96,
        cpu_load_percent: 0.0,
        captured_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    }
}

/// 校验环境指纹一致
pub fn verify_fingerprint(expected: &EnvFingerprint) -> Result<(), Vec<String>> {
    let current = capture_fingerprint();
    let mut diffs = Vec::new();
    if current.cpu_model != expected.cpu_model {
        diffs.push("CPU 型号变化".to_string());
    }
    if current.gpu_model != expected.gpu_model {
        diffs.push("GPU 型号变化".to_string());
    }
    if current.os_version != expected.os_version {
        diffs.push("系统版本变化".to_string());
    }
    if current.dpi != expected.dpi {
        diffs.push("DPI 变化".to_string());
    }
    if diffs.is_empty() {
        Ok(())
    } else {
        Err(diffs)
    }
}
