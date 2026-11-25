//! Windows 虚拟摄像头
//!
//! 使用 Windows Graphics Capture API 实现虚拟摄像头。

use crate::platform::virtual_camera::{
    VirtualCamera, VirtualCameraInfo, VirtualCameraStatus,
};

/// Windows 虚拟摄像头
pub struct WindowsVirtualCamera {
    status: VirtualCameraStatus,
    device_path: String,
    width: u32,
    height: u32,
}

impl WindowsVirtualCamera {
    pub fn new() -> Self {
        Self {
            status: VirtualCameraStatus::Uninitialized,
            device_path: String::new(),
            width: 0,
            height: 0,
        }
    }
}

impl Default for WindowsVirtualCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualCamera for WindowsVirtualCamera {
    fn is_available(&self) -> bool {
        // TODO: 检测是否有可用的虚拟摄像头驱动
        false
    }

    fn get_device_info(&self) -> Result<VirtualCameraInfo, String> {
        Ok(VirtualCameraInfo {
            name: "Virtual Camera".to_string(),
            device_path: self.device_path.clone(),
            supported_resolutions: vec![
                (640, 480),
                (1280, 720),
                (1920, 1080),
            ],
            status: self.status,
        })
    }

    fn start(&mut self, width: u32, height: u32, framerate: u32) -> Result<(), String> {
        self.width = width;
        self.height = height;
        self.status = VirtualCameraStatus::Starting;
        // TODO: 启动虚拟摄像头
        self.status = VirtualCameraStatus::Running;
        log::info!("[VirtualCamera] 启动 {}x{} @ {}fps", width, height, framerate);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), String> {
        self.status = VirtualCameraStatus::Stopped;
        log::info!("[VirtualCamera] 停止");
        Ok(())
    }

    fn push_frame(&mut self, frame_data: &[u8], width: u32, height: u32) -> Result<(), String> {
        if self.status != VirtualCameraStatus::Running {
            return Err("虚拟摄像头未运行".to_string());
        }
        // TODO: 将帧数据推送到虚拟摄像头
        Ok(())
    }

    fn get_status(&self) -> VirtualCameraStatus {
        self.status
    }

    fn install_driver(&self) -> Result<(), String> {
        Err("需要安装虚拟摄像头驱动（需要管理员权限）".to_string())
    }

    fn uninstall_driver(&self) -> Result<(), String> {
        Ok(())
    }
}
