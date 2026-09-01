//! toolbar_config.json 运行时配置读写
//!
//! 文件位于 `app_data_dir/toolbar_config.json`，与现有 `toolbar_position.json` 同目录互不干扰。
//! 对应 tasks.md 1.3。

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime};

use super::models::{RenderBackend, ToolbarState};

/// toolbar_config.json 文件结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolbarConfig {
    /// 当前采用的渲染后端
    pub backend: RenderBackend,
    /// 更新时间戳（Unix 秒）
    pub updated_at: u64,
    /// 降级原因（若因降级而写入）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
    /// 上次工具栏状态（降级恢复用）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_state: Option<ToolbarState>,
}

impl Default for ToolbarConfig {
    fn default() -> Self {
        Self {
            backend: RenderBackend::Vue,
            updated_at: now_unix(),
            fallback_reason: None,
            last_state: None,
        }
    }
}

/// 获取配置文件路径
fn config_path<R: Runtime>(app_handle: &AppHandle<R>) -> Result<PathBuf, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;
    Ok(app_data_dir.join("toolbar_config.json"))
}

/// 当前 Unix 时间戳（秒）
fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// 读取当前渲染后端配置
///
/// 文件不存在或解析失败时返回默认 `Vue`（spec 5.6.3 异常场景：首次运行）。
pub fn read_backend_config<R: Runtime>(app_handle: &AppHandle<R>) -> RenderBackend {
    match read_config(app_handle) {
        Ok(cfg) => cfg.backend,
        Err(e) => {
            eprintln!("[toolbar_eval] 读取配置失败，使用默认 Vue: {}", e);
            RenderBackend::Vue
        }
    }
}

/// 读取完整配置文件
pub fn read_config<R: Runtime>(app_handle: &AppHandle<R>) -> Result<ToolbarConfig, String> {
    let path = config_path(app_handle)?;
    if !path.exists() {
        return Ok(ToolbarConfig::default());
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取配置文件失败: {}", e))?;
    serde_json::from_str::<ToolbarConfig>(&content)
        .map_err(|e| format!("解析配置文件失败: {}", e))
}

/// 写入渲染后端配置
///
/// 更新 `backend` + `updated_at` + 可选 `fallback_reason`，保留 `last_state`。
pub fn write_backend_config<R: Runtime>(
    app_handle: &AppHandle<R>,
    backend: RenderBackend,
    fallback_reason: Option<String>,
) -> Result<(), String> {
    let mut cfg = read_config(app_handle).unwrap_or_default();
    cfg.backend = backend;
    cfg.updated_at = now_unix();
    cfg.fallback_reason = fallback_reason;
    write_config(app_handle, &cfg)
}

/// 写入上次工具栏状态（降级恢复用）
pub fn write_last_state<R: Runtime>(
    app_handle: &AppHandle<R>,
    state: &ToolbarState,
) -> Result<(), String> {
    let mut cfg = read_config(app_handle).unwrap_or_default();
    cfg.last_state = Some(state.clone());
    cfg.updated_at = now_unix();
    write_config(app_handle, &cfg)
}

/// 读取上次工具栏状态（降级恢复用）
pub fn read_last_state<R: Runtime>(app_handle: &AppHandle<R>) -> Option<ToolbarState> {
    read_config(app_handle).ok().and_then(|cfg| cfg.last_state)
}

/// 写入完整配置文件
fn write_config<R: Runtime>(
    app_handle: &AppHandle<R>,
    cfg: &ToolbarConfig,
) -> Result<(), String> {
    let path = config_path(app_handle)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {}", e))?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("写入配置文件失败: {}", e))?;
    Ok(())
}
