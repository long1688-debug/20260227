//! Linux Cairo 批注渲染器
//!
//! 使用 Cairo 库实现批注（待实现）。

use crate::platform::annotation::{AnnotationItem, AnnotationRenderer};

pub struct CairoRenderer;

impl CairoRenderer {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CairoRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl AnnotationRenderer for CairoRenderer {
    fn start_session(&mut self, _width: u32, _height: u32) -> Result<(), String> {
        // TODO: 初始化 Cairo 上下文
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
