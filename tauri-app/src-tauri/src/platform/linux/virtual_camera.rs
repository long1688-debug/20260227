//! Linux 虚拟摄像头
//!
//! 使用 v4l2loopback 实现（待实现）。

use crate::platform::virtual_camera::{
    VirtualCamera, VirtualCameraInfo, VirtualCameraStatus,
};

pub struct LinuxVirtualCamera;

impl LinuxVirtualCamera {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LinuxVirtualCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualCamera for LinuxVirtualCamera {
    fn is_available(&self) -> bool {
        // TODO: 检查 /dev/video* 中是否有 v4l2loopback 设备
        false
    }

    fn get_device_info(&self) -> Result<VirtualCameraInfo, String> {
        // TODO: 枚举 v4l2loopback 设备
        Err("Linux 虚拟摄像头尚未实现".to_string())
    }

    fn start(&mut self, _width: u32, _height: u32, _framerate: u32) -> Result<(), String> {
        Err("Linux 虚拟摄像头尚未实现".to_string())
    }

    fn stop(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn push_frame(&mut self, _frame_data: &[u8], _width: u32, _height: u32) -> Result<(), String> {
        Err("Linux 虚拟摄像头尚未实现".to_string())
    }

    fn get_status(&self) -> VirtualCameraStatus {
        VirtualCameraStatus::Uninitialized
    }

    fn install_driver(&self) -> Result<(), String> {
        Err("请手动安装 v4l2loopback 内核模块: sudo modprobe v4l2loopback".to_string())
    }

    fn uninstall_driver(&self) -> Result<(), String> {
        Ok(())
    }
}
