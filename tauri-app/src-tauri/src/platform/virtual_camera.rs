//! 虚拟摄像头模块
//!
//! 提供跨平台的虚拟摄像头功能。
//! - Windows: 使用 Windows Graphics Capture API 或 DirectShow
//! - Linux: 使用 v4l2loopback
//! - macOS: 使用 AVFoundation

use serde::{Deserialize, Serialize};

/// 虚拟摄像头状态
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum VirtualCameraStatus {
    Uninitialized,
    Starting,
    Running,
    Stopped,
    Error,
}

/// 虚拟摄像头信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualCameraInfo {
    /// 设备名称
    pub name: String,
    /// 设备路径 (Linux) 或设备ID (Windows)
    pub device_path: String,
    /// 支持的分辨率
    pub supported_resolutions: Vec<(u32, u32)>,
    /// 当前状态
    pub status: VirtualCameraStatus,
}

/// 虚拟摄像头 trait
pub trait VirtualCamera: Send {
    /// 检查是否可用
    fn is_available(&self) -> bool;

    /// 获取设备信息
    fn get_device_info(&self) -> Result<VirtualCameraInfo, String>;

    /// 启动虚拟摄像头
    fn start(&mut self, width: u32, height: u32, framerate: u32) -> Result<(), String>;

    /// 停止虚拟摄像头
    fn stop(&mut self) -> Result<(), String>;

    /// 推送视频帧
    fn push_frame(&mut self, frame_data: &[u8], width: u32, height: u32) -> Result<(), String>;

    /// 获取当前状态
    fn get_status(&self) -> VirtualCameraStatus;

    /// 安装虚拟摄像头驱动（需要管理员权限）
    fn install_driver(&self) -> Result<(), String>;

    /// 卸载虚拟摄像头驱动
    fn uninstall_driver(&self) -> Result<(), String>;
}

/// 创建平台特定的虚拟摄像头
pub fn create_virtual_camera() -> Box<dyn VirtualCamera> {
    #[cfg(target_os = "windows")]
    {
        Box::new(super::windows::virtual_camera::WindowsVirtualCamera::new())
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(super::linux::virtual_camera::LinuxVirtualCamera::new())
    }

    #[cfg(target_os = "macos")]
    {
        Box::new(super::macos::virtual_camera::MacosVirtualCamera::new())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Box::new(NullVirtualCamera)
    }
}

/// 空实现
pub struct NullVirtualCamera;

impl VirtualCamera for NullVirtualCamera {
    fn is_available(&self) -> bool {
        false
    }

    fn get_device_info(&self) -> Result<VirtualCameraInfo, String> {
        Err("虚拟摄像头不支持".to_string())
    }

    fn start(&mut self, _width: u32, _height: u32, _framerate: u32) -> Result<(), String> {
        Err("虚拟摄像头不支持".to_string())
    }

    fn stop(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn push_frame(&mut self, _frame_data: &[u8], _width: u32, _height: u32) -> Result<(), String> {
        Err("虚拟摄像头不支持".to_string())
    }

    fn get_status(&self) -> VirtualCameraStatus {
        VirtualCameraStatus::Uninitialized
    }

    fn install_driver(&self) -> Result<(), String> {
        Err("虚拟摄像头不支持".to_string())
    }

    fn uninstall_driver(&self) -> Result<(), String> {
        Ok(())
    }
}
