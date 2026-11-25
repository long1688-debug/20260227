//! 窗口管理模块
//!
//! 提供跨平台的窗口操作接口。

use serde::{Deserialize, Serialize};

/// 窗口信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    /// 窗口句柄（平台特定）
    pub handle: u64,
    /// 窗口标题
    pub title: String,
    /// 窗口位置
    pub x: i32,
    pub y: i32,
    /// 窗口尺寸
    pub width: u32,
    pub height: u32,
    /// 是否可见
    pub visible: bool,
}

/// 窗口枚举器 trait
pub trait WindowEnumerator: Send {
    /// 枚举所有顶层窗口
    fn enumerate_windows(&self) -> Result<Vec<WindowInfo>, String>;

    /// 查找匹配标题的窗口
    fn find_window(&self, title_pattern: &str) -> Result<Option<WindowInfo>, String>;

    /// 获取前台窗口
    fn get_foreground_window(&self) -> Result<Option<WindowInfo>, String>;
}

/// 窗口操作 trait
pub trait WindowOperations: Send {
    /// 显示窗口
    fn show(&self, handle: u64) -> Result<(), String>;

    /// 隐藏窗口
    fn hide(&self, handle: u64) -> Result<(), String>;

    /// 设置窗口位置
    fn set_position(&self, handle: u64, x: i32, y: i32) -> Result<(), String>;

    /// 设置窗口尺寸
    fn set_size(&self, handle: u64, width: u32, height: u32) -> Result<(), String>;

    /// 最大化窗口
    fn maximize(&self, handle: u64) -> Result<(), String>;

    /// 最小化窗口
    fn minimize(&self, handle: u64) -> Result<(), String>;

    /// 还原窗口
    fn restore(&self, handle: u64) -> Result<(), String>;

    /// 关闭窗口
    fn close(&self, handle: u64) -> Result<(), String>;

    /// 获取窗口客户区截图
    fn capture(&self, handle: u64) -> Result<Vec<u8>, String>;
}

/// 创建平台特定的窗口枚举器
pub fn create_window_enumerator() -> Box<dyn WindowEnumerator> {
    #[cfg(target_os = "windows")]
    {
        Box::new(super::windows::window::Win32WindowEnumerator::new())
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(super::linux::window::X11WindowEnumerator::new())
    }

    #[cfg(target_os = "macos")]
    {
        Box::new(super::macos::window::CocoaWindowEnumerator::new())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Box::new(NullWindowEnumerator)
    }
}

/// 创建平台特定的窗口操作器
pub fn create_window_operations() -> Box<dyn WindowOperations> {
    #[cfg(target_os = "windows")]
    {
        Box::new(super::windows::window::Win32WindowOperations::new())
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(super::linux::window::X11WindowOperations::new())
    }

    #[cfg(target_os = "macos")]
    {
        Box::new(super::macos::window::CocoaWindowOperations::new())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        Box::new(NullWindowOperations)
    }
}

/// 空实现
pub struct NullWindowEnumerator;

impl WindowEnumerator for NullWindowEnumerator {
    fn enumerate_windows(&self) -> Result<Vec<WindowInfo>, String> {
        Ok(vec![])
    }

    fn find_window(&self, _title_pattern: &str) -> Result<Option<WindowInfo>, String> {
        Ok(None)
    }

    fn get_foreground_window(&self) -> Result<Option<WindowInfo>, String> {
        Ok(None)
    }
}

pub struct NullWindowOperations;

impl WindowOperations for NullWindowOperations {
    fn show(&self, _handle: u64) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn hide(&self, _handle: u64) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn set_position(&self, _handle: u64, _x: i32, _y: i32) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn set_size(&self, _handle: u64, _width: u32, _height: u32) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn maximize(&self, _handle: u64) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn minimize(&self, _handle: u64) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn restore(&self, _handle: u64) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn close(&self, _handle: u64) -> Result<(), String> {
        Err("不支持的操作".to_string())
    }

    fn capture(&self, _handle: u64) -> Result<Vec<u8>, String> {
        Err("不支持的操作".to_string())
    }
}
