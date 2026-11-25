//! 桌面批注模块
//!
//! 提供跨平台的桌面批注功能。
//! - Windows: 使用 Direct2D
//! - Linux: 使用 Cairo/Skia
//! - macOS: 使用 CoreGraphics

use serde::{Deserialize, Serialize};

/// 批注颜色
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn red() -> Self {
        Self { r: 255, g: 0, b: 0, a: 255 }
    }

    pub fn blue() -> Self {
        Self { r: 0, g: 0, b: 255, a: 255 }
    }

    pub fn green() -> Self {
        Self { r: 0, g: 255, b: 0, a: 255 }
    }

    pub fn yellow() -> Self {
        Self { r: 255, g: 255, b: 0, a: 255 }
    }
}

/// 批注类型
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AnnotationType {
    Pen,
    Highlighter,
    Eraser,
    Arrow,
    Rectangle,
    Ellipse,
}

/// 批注点
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 批注项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationItem {
    pub id: u64,
    pub item_type: AnnotationType,
    pub color: Color,
    pub stroke_width: f32,
    pub points: Vec<Point>,
}

/// 批注渲染器 trait
pub trait AnnotationRenderer: Send {
    /// 开始新的批注会话
    fn start_session(&mut self, width: u32, height: u32) -> Result<(), String>;

    /// 结束批注会话
    fn end_session(&mut self);

    /// 添加批注项
    fn add_item(&mut self, item: AnnotationItem) -> Result<(), String>;

    /// 清除所有批注
    fn clear(&mut self);

    /// 撤销上一步
    fn undo(&mut self) -> bool;

    /// 重做
    fn redo(&mut self) -> bool;

    /// 导出当前批注为图片
    fn export_image(&self, path: &str) -> Result<(), String>;
}

/// 创建平台特定的批注渲染器
pub fn create_renderer() -> Box<dyn AnnotationRenderer> {
    #[cfg(target_os = "windows")]
    {
        // Windows 使用 Direct2D
        Box::new(super::windows::direct2d::Direct2DRenderer::new())
    }

    #[cfg(target_os = "linux")]
    {
        // Linux 使用 Cairo
        Box::new(super::linux::cairo::CairoRenderer::new())
    }

    #[cfg(target_os = "macos")]
    {
        // macOS 使用 CoreGraphics
        Box::new(super::macos::coregraphics::CoreGraphicsRenderer::new())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        // 其他平台使用空实现
        Box::new(NullRenderer)
    }
}

/// 空实现（用于不支持的平台）
pub struct NullRenderer;

impl AnnotationRenderer for NullRenderer {
    fn start_session(&mut self, _width: u32, _height: u32) -> Result<(), String> {
        Ok(())
    }

    fn end_session(&mut self) {}

    fn add_item(&mut self, _item: AnnotationItem) -> Result<(), String> {
        Ok(())
    }

    fn clear(&mut self) {}

    fn undo(&mut self) -> bool {
        false
    }

    fn redo(&mut self) -> bool {
        false
    }

    fn export_image(&self, _path: &str) -> Result<(), String> {
        Ok(())
    }
}
