// Tauri Commands - 主命令模块
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime, Window};

// ==================== 窗口控制 ====================

#[tauri::command]
pub fn minimize_window<R: Runtime>(window: Window<R>) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn maximize_window<R: Runtime>(window: Window<R>) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
pub fn close_window<R: Runtime>(window: Window<R>) {
    let _ = window.close();
}

/// 退出整个应用（试用到期、用户主动退出等场景）
/// 注意：不要用 window.close() 代替 —— 存在工具栏/接收端等子窗口时，
/// 关闭主窗口后进程会残留；这里先清理 Python 推理服务再结束进程。
#[tauri::command]
pub fn exit_application(app_handle: AppHandle) {
    println!("[Commands] 应用退出请求，清理资源后结束进程");
    #[cfg(feature = "ai-vision")]
    crate::python_inference_manager::cleanup_on_exit(&app_handle);
    app_handle.exit(0);
}

// ==================== 设置相关 ====================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppSettings {
    pub recording_path: String,
    pub language: String,
    pub theme: String,
    // 录制模式：'canvas'（屏幕捕获）或 'frame'（直接帧编码）
    #[serde(default = "default_recording_mode")]
    pub recording_mode: String,
    // 帧录制质量（JPEG 质量，0-1）
    #[serde(default = "default_frame_recording_quality")]
    pub frame_recording_quality: f32,
}

fn default_recording_mode() -> String {
    "frame".to_string()
}

fn default_frame_recording_quality() -> f32 {
    0.8
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            recording_path: dirs::video_dir()
                .unwrap_or_else(|| PathBuf::from("Videos"))
                .join("Recordings")
                .to_string_lossy()
                .to_string(),
            language: "zh-CN".to_string(),
            theme: "dark".to_string(),
            recording_mode: "frame".to_string(),
            frame_recording_quality: 0.8,
        }
    }
}

#[tauri::command]
pub fn get_settings(app_handle: AppHandle) -> Result<AppSettings, String> {
    let settings_path = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("settings.json");

    if settings_path.exists() {
        let content = std::fs::read_to_string(&settings_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&content).map_err(|e| e.to_string())
    } else {
        let settings = AppSettings::default();
        // 保存默认设置
        let _ = save_settings(app_handle, settings.clone());
        Ok(settings)
    }
}

#[tauri::command]
pub fn save_settings(app_handle: AppHandle, settings: AppSettings) -> Result<bool, String> {
    // 获取设置文件路径
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    // 如果目录不存在，创建它
    if !app_data_dir.exists() {
        std::fs::create_dir_all(&app_data_dir)
            .map_err(|e| format!("Failed to create app data directory: {}", e))?;
        println!("[设置] 已创建应用数据目录: {:?}", app_data_dir);
    }

    let settings_path = app_data_dir.join("settings.json");
    println!("[设置] 保存设置到: {:?}", settings_path);

    let content = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;

    std::fs::write(&settings_path, content).map_err(|e| {
        println!("[设置] 写入文件失败: {}", e);
        e.to_string()
    })?;

    println!("[设置] ✅ 设置保存成功");
    Ok(true)
}

#[tauri::command]
pub fn get_default_recording_path() -> Result<String, String> {
    dirs::video_dir()
        .map(|p| p.join("Recordings").to_string_lossy().to_string())
        .ok_or_else(|| "Failed to get video directory".to_string())
}

#[tauri::command]
pub async fn select_directory<R: Runtime>(
    window: Window<R>,
) -> Result<tauri_plugin_dialog::FilePath, String> {
    use std::sync::Arc;
    use tauri_plugin_dialog::DialogExt;
    use tokio::sync::{oneshot, Mutex};

    let (tx, rx) = oneshot::channel::<Option<tauri_plugin_dialog::FilePath>>();
    let tx = Arc::new(Mutex::new(Some(tx)));

    window.dialog().file().pick_folder(move |path| {
        // 使用 spawn 来处理异步操作
        let tx_clone = tx.clone();
        tokio::spawn(async move {
            if let Some(tx) = tx_clone.lock().await.take() {
                let _ = tx.send(path);
            }
        });
    });

    rx.await
        .map_err(|_| "Dialog cancelled".to_string())?
        .ok_or_else(|| "No directory selected".to_string())
}

// ==================== 系统相关 ====================

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub hostname: String,
    pub os_version: String,
    pub cpu_model: String,
    pub cpu_usage: f32,
    pub total_memory: u64,
    pub available_memory: u64,
    pub memory_used: u64,
}

static SYS_INFO: std::sync::LazyLock<std::sync::Mutex<sysinfo::System>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(sysinfo::System::new()));

// get_system_info 节流：TitleBar(2s) 与 SidePanel(3s) 两处轮询并存，
// 合并为最短 1s 一次真实刷新，降低 CPU/锁争用（全新低配电脑更流畅）。
static SYS_INFO_LAST_REFRESH: std::sync::LazyLock<std::sync::Mutex<std::time::Instant>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(10)));

static SYS_INFO_CACHE: std::sync::LazyLock<std::sync::Mutex<Option<SystemInfo>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(None));

#[tauri::command]
pub fn get_system_info() -> Result<SystemInfo, String> {
    {
        let last = SYS_INFO_LAST_REFRESH.lock().map_err(|e| e.to_string())?;
        if last.elapsed() < std::time::Duration::from_millis(1000) {
            // 1s 内重复调用直接返回缓存值
            if let Some(cache) = SYS_INFO_CACHE.lock().map_err(|e| e.to_string())?.as_ref() {
                return Ok(cache.clone());
            }
        }
    }

    let mut sys = SYS_INFO.lock().map_err(|e| e.to_string())?;
    // refresh_all 计算与上一次调用之间的 CPU 使用率差值
    // 首次调用 CPU 使用率为 0（无基准），之后每 2 秒前端调用一次即可获得真实值
    sys.refresh_all();

    let total = sys.total_memory();
    let available = sys.available_memory();
    let cpu_usage: f32 = if sys.cpus().is_empty() {
        0.0
    } else {
        sys.cpus().iter().map(|c| c.cpu_usage()).sum::<f32>() / sys.cpus().len() as f32
    };

    let info = SystemInfo {
        hostname: sysinfo::System::host_name().unwrap_or_default(),
        os_version: sysinfo::System::os_version().unwrap_or_default(),
        cpu_model: sys
            .cpus()
            .first()
            .map(|cpu| cpu.brand().to_string())
            .unwrap_or_default(),
        total_memory: total,
        available_memory: available,
        memory_used: total.saturating_sub(available),
        cpu_usage,
    };

    // 更新缓存与节流时间戳
    if let Ok(mut cache) = SYS_INFO_CACHE.lock() {
        *cache = Some(info.clone());
    }
    if let Ok(mut last) = SYS_INFO_LAST_REFRESH.lock() {
        *last = std::time::Instant::now();
    }

    Ok(info)
}

#[tauri::command]
pub fn check_port_available(port: u16) -> Result<bool, String> {
    use std::net::TcpListener;

    match TcpListener::bind(("127.0.0.1", port)) {
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

// ==================== 文件操作 ====================

#[tauri::command]
pub fn read_file(path: PathBuf) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Failed to read file: {}", e))
}

#[tauri::command]
pub fn write_file(path: PathBuf, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|e| format!("Failed to write file: {}", e))
}

/// 写入二进制文件（用于保存录制的视频 Blob 等二进制数据）
#[tauri::command]
pub fn write_binary_file(path: PathBuf, data: Vec<u8>) -> Result<(), String> {
    // 确保父目录存在
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create directory: {}", e))?;
    }
    std::fs::write(&path, data).map_err(|e| format!("Failed to write binary file: {}", e))
}

#[tauri::command]
pub fn file_exists(path: PathBuf) -> bool {
    path.exists()
}

#[tauri::command]
pub fn create_dir(path: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&path).map_err(|e| format!("Failed to create directory: {}", e))
}

// ==================== 应用版本 ====================

#[tauri::command]
pub fn get_app_version() -> Result<String, String> {
    Ok("6.0.0".to_string())
}
