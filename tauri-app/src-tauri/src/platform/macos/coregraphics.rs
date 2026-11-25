//! macOS CoreGraphics 批注渲染器
//!
//! 使用 CoreGraphics 实现批注（待实现）。

use crate::platform::annotation::{AnnotationItem, AnnotationRenderer};

pub struct CoreGraphicsRenderer;

impl CoreGraphicsRenderer {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CoreGraphicsRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl AnnotationRenderer for CoreGraphicsRenderer {
    fn start_session(&mut self, _width: u32, _height: u32) -> Result<(), String> {
        // TODO: 初始化 CoreGraphics 上下文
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
