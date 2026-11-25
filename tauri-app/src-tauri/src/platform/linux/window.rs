//! Linux 窗口管理 (X11/Wayland)
//!
//! 待实现

use crate::platform::window::{WindowEnumerator, WindowInfo, WindowOperations};

pub struct X11WindowEnumerator;

impl X11WindowEnumerator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for X11WindowEnumerator {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowEnumerator for X11WindowEnumerator {
    fn enumerate_windows(&self) -> Result<Vec<WindowInfo>, String> {
        Err("Linux 窗口枚举尚未实现".to_string())
    }

    fn find_window(&self, _title_pattern: &str) -> Result<Option<WindowInfo>, String> {
        Err("Linux 窗口查找尚未实现".to_string())
    }

    fn get_foreground_window(&self) -> Result<Option<WindowInfo>, String> {
        Err("Linux 前台窗口获取尚未实现".to_string())
    }
}

pub struct X11WindowOperations;

impl X11WindowOperations {
    pub fn new() -> Self {
        Self
    }
}

impl Default for X11WindowOperations {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowOperations for X11WindowOperations {
    fn show(&self, _handle: u64) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn hide(&self, _handle: u64) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn set_position(&self, _handle: u64, _x: i32, _y: i32) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn set_size(&self, _handle: u64, _width: u32, _height: u32) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn maximize(&self, _handle: u64) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn minimize(&self, _handle: u64) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn restore(&self, _handle: u64) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn close(&self, _handle: u64) -> Result<(), String> {
        Err("Linux 窗口操作尚未实现".to_string())
    }

    fn capture(&self, _handle: u64) -> Result<Vec<u8>, String> {
        Err("Linux 窗口截图尚未实现".to_string())
    }
}
