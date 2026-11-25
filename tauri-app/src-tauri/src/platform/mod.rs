//! 跨平台抽象层
//!
//! 本模块提供跨平台接口抽象，将平台特定实现分离到独立子模块。
//!
//! # 模块结构
//! - `annotation` - 桌面批注（Windows Direct2D / Linux Cairo / macOS CoreGraphics）
//! - `window` - 窗口管理（Win32 / X11/Wayland / Cocoa）
//! - `tts` - 文本转语音
//! - `virtual_camera` - 虚拟摄像头
//!
//! # 使用方式
//! ```rust
//! use crate::platform::annotation::AnnotationRenderer;
//! let renderer = AnnotationRenderer::new();
//! ```

pub mod annotation;
pub mod window;
pub mod tts;
pub mod virtual_camera;

use serde::{Deserialize, Serialize};

/// 平台类型枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    Linux,
    MacOS,
    Android,
}

impl Platform {
    /// 获取当前平台
    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        return Platform::Windows;
        #[cfg(target_os = "linux")]
        return Platform::Linux;
        #[cfg(target_os = "macos")]
        return Platform::MacOS;
        #[cfg(target_os = "android")]
        return Platform::Android;
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos", target_os = "android")))]
        return Platform::Linux; // 默认为 Linux
    }

    /// 检查是否为 Windows
    pub fn is_windows(&self) -> bool {
        matches!(self, Platform::Windows)
    }

    /// 检查是否为桌面平台
    pub fn is_desktop(&self) -> bool {
        matches!(self, Platform::Windows | Platform::Linux | Platform::MacOS)
    }
}

/// 平台特性支持情况
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformFeatures {
    /// 是否支持 Direct2D 批注（Windows）
    pub direct2d_annotation: bool,
    /// 是否支持 Cairo 批注（Linux）
    pub cairo_annotation: bool,
    /// 是否支持 TTS
    pub tts: bool,
    /// 是否支持虚拟摄像头
    pub virtual_camera: bool,
    /// 是否支持 AirPlay
    pub airplay: bool,
    /// 是否支持屏幕采集
    pub screen_capture: bool,
}

impl Default for PlatformFeatures {
    fn default() -> Self {
        let platform = Platform::current();
        Self {
            #[cfg(target_os = "windows")]
            {
                direct2d_annotation: true,
                cairo_annotation: false,
                tts: true,
                virtual_camera: true,
                airplay: false,
                screen_capture: true,
            }
            #[cfg(target_os = "linux")]
            {
                direct2d_annotation: false,
                cairo_annotation: true,
                tts: true,
                virtual_camera: true, // 需要 v4l2loopback
                airplay: false,
                screen_capture: true,
            }
            #[cfg(target_os = "macos")]
            {
                direct2d_annotation: false,
                cairo_annotation: false,
                tts: true,
                virtual_camera: true,
                airplay: true,
                screen_capture: true,
            }
            #[cfg(target_os = "android")]
            {
                direct2d_annotation: false,
                cairo_annotation: false,
                tts: false,
                virtual_camera: false,
                airplay: false,
                screen_capture: true,
            }
            #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos", target_os = "android")))]
            {
                direct2d_annotation: false,
                cairo_annotation: false,
                tts: false,
                virtual_camera: false,
                airplay: false,
                screen_capture: false,
            }
        }
    }
}

/// 获取平台特性
pub fn get_platform_features() -> PlatformFeatures {
    PlatformFeatures::default()
}

/// 获取平台名称（人类可读）
pub fn get_platform_name() -> &'static str {
    match Platform::current() {
        Platform::Windows => "Windows",
        Platform::Linux => "Linux",
        Platform::MacOS => "macOS",
        Platform::Android => "Android",
    }
}
