/// 视频采集设备管理模块
/// 支持采集卡、高拍仪等硬件设备的枚举和控制
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// 采集设备信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureDeviceInfo {
    pub id: String,
    pub name: String,
    pub device_type: CaptureDeviceType,
    pub interface_type: Option<String>, // HDMI, SDI, USB, etc.
    pub resolution: Option<String>,     // "1920x1080", "3840x2160", etc.
    pub fps: Option<u32>,
    pub is_available: bool,
}

/// 采集设备类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CaptureDeviceType {
    CaptureCard,     // 采集卡
    DocumentScanner, // 高拍仪/文档扫描仪
}

/// 高拍仪配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannerConfig {
    pub device_id: String,
    pub mode: ScannerMode, // single, continuous, auto_focus
    pub resolution: String,
    pub enable_enhancement: bool,
    pub enable_auto_crop: bool,
}

/// 高拍仪扫描模式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScannerMode {
    Single,     // 单页扫描
    Continuous, // 连续扫描
    AutoFocus,  // 自动对焦
}

/// 采集设备状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureDeviceState {
    pub devices: Vec<CaptureDeviceInfo>,
    pub active_device_id: Option<String>,
}

impl Default for CaptureDeviceState {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            active_device_id: None,
        }
    }
}

/// Tauri 状态管理
pub struct CaptureDeviceManager {
    pub state: Mutex<CaptureDeviceState>,
}

impl CaptureDeviceManager {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(CaptureDeviceState::default()),
        }
    }

    /// 刷新设备列表
    pub fn refresh_devices(&self) -> Result<Vec<CaptureDeviceInfo>, String> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| format!("锁定状态失败: {}", e))?;

        // 采集设备枚举：Windows/macOS 通过前端 getUserMedia API 完成，Linux 通过 V4L2 枚举
        // 后端不直接访问 DirectShow/Media Foundation/AVFoundation

        #[cfg(target_os = "windows")]
        {
            // Windows 平台实现
            state.devices = self.enumerate_windows_devices()?;
        }

        #[cfg(target_os = "linux")]
        {
            // Linux 平台实现
            state.devices = self.enumerate_linux_devices()?;
        }

        #[cfg(target_os = "macos")]
        {
            // macOS 平台实现
            state.devices = self.enumerate_macos_devices()?;
        }

        Ok(state.devices.clone())
    }

    /// 启动采集设备
    pub fn start_capture(&self, device_id: &str) -> Result<String, String> {
        let state = self
            .state
            .lock()
            .map_err(|e| format!("锁定状态失败: {}", e))?;

        // 检查设备是否存在
        let device = state
            .devices
            .iter()
            .find(|d| d.id == device_id)
            .ok_or_else(|| format!("设备不存在: {}", device_id))?;

        if !device.is_available {
            return Err(format!("设备不可用: {}", device.name));
        }

        // 采集设备硬采集需要系统 SDK（DirectShow/Media Foundation/AVFoundation）
        // 当前版本使用前端 getUserMedia / WebRTC 作为回退方案
        Err(format!(
            "采集设备流启动未实现，请使用前端 getUserMedia API 获取设备流 (device: {})",
            device.name
        ))
    }

    /// 停止采集设备
    pub fn stop_capture(&self, device_id: &str) -> Result<(), String> {
        let mut state = self
            .state
            .lock()
            .map_err(|e| format!("锁定状态失败: {}", e))?;

        if state.active_device_id.as_deref() == Some(device_id) {
            state.active_device_id = None;
            // 采集设备硬采集停止需要系统 SDK，当前版本使用前端流控制
        }

        Ok(())
    }

    /// 高拍仪拍照
    pub fn scanner_capture(&self, _config: &ScannerConfig) -> Result<String, String> {
        // 高拍仪拍照需要接入厂商 SDK（良田、点易拍等），当前版本暂不支持
        Err("高拍仪拍照功能需要接入厂商 SDK，当前版本暂不支持".to_string())
    }

    /// 设置高拍仪参数
    pub fn set_scanner_config(&self, config: &ScannerConfig) -> Result<(), String> {
        // 高拍仪配置应用需要厂商 SDK，当前仅记录配置
        println!("[高拍仪] 配置已记录（需厂商 SDK 支持）: {:?}", config);
        Ok(())
    }

    // ============================================
    // 平台特定实现
    // ============================================

    #[cfg(target_os = "windows")]
    fn enumerate_windows_devices(&self) -> Result<Vec<CaptureDeviceInfo>, String> {
        // Windows 平台不通过后端枚举采集设备。
        // 采集设备（摄像头/采集卡/高拍仪）的枚举需要前端通过浏览器 getUserMedia / WebRTC API 完成，
        // 后端无法直接访问 DirectShow/Media Foundation 设备列表，因此返回空列表。
        println!("[CaptureDevice] Windows 平台设备枚举需要前端 getUserMedia API，后端返回空列表");
        Ok(vec![])
    }

    #[cfg(target_os = "linux")]
    fn enumerate_linux_devices(&self) -> Result<Vec<CaptureDeviceInfo>, String> {
        // Linux 通过扫描 /dev/video* 进行基础 V4L2 设备枚举
        use std::fs;

        let mut devices = Vec::new();

        // 扫描 /dev/video* 设备
        if let Ok(entries) = fs::read_dir("/dev") {
            for entry in entries {
                if let Ok(entry) = entry {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.starts_with("video") {
                            devices.push(CaptureDeviceInfo {
                                id: name.to_string(),
                                name: format!("V4L2 设备 ({})", name),
                                device_type: CaptureDeviceType::CaptureCard,
                                interface_type: Some("V4L2".to_string()),
                                resolution: None,
                                fps: None,
                                is_available: true,
                            });
                        }
                    }
                }
            }
        }

        Ok(devices)
    }

    #[cfg(target_os = "macos")]
    fn enumerate_macos_devices(&self) -> Result<Vec<CaptureDeviceInfo>, String> {
        // macOS 采集设备枚举需要 AVFoundation，当前版本通过前端 getUserMedia API 完成
        println!("[CaptureDevice] macOS 平台设备枚举需要前端 getUserMedia API，后端返回空列表");
        Ok(vec![])
    }
}

// ============================================
// Tauri Commands
// ============================================

/// 获取采集设备列表
#[tauri::command]
pub fn list_capture_devices(
    manager: tauri::State<CaptureDeviceManager>,
) -> Result<Vec<CaptureDeviceInfo>, String> {
    manager.refresh_devices()
}

/// 启动采集设备
#[tauri::command]
pub fn start_capture_device(
    manager: tauri::State<CaptureDeviceManager>,
    device_id: String,
) -> Result<String, String> {
    manager.start_capture(&device_id)
}

/// 停止采集设备
#[tauri::command]
pub fn stop_capture_device(
    manager: tauri::State<CaptureDeviceManager>,
    device_id: String,
) -> Result<(), String> {
    manager.stop_capture(&device_id)
}

/// 高拍仪拍照
#[tauri::command]
pub fn scanner_take_photo(
    manager: tauri::State<CaptureDeviceManager>,
    config: ScannerConfig,
) -> Result<String, String> {
    manager.scanner_capture(&config)
}

/// 设置高拍仪配置
#[tauri::command]
pub fn set_scanner_configuration(
    manager: tauri::State<CaptureDeviceManager>,
    config: ScannerConfig,
) -> Result<(), String> {
    manager.set_scanner_config(&config)
}
