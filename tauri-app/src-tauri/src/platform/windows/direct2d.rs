//! Windows Direct2D 批注渲染器
//!
//! 使用 Direct2D 实现高性能桌面批注。

use crate::platform::annotation::{AnnotationItem, AnnotationRenderer, AnnotationType, Color, Point};
use std::collections::VecDeque;

/// Direct2D 批注渲染器
pub struct Direct2DRenderer {
    width: u32,
    height: u32,
    items: VecDeque<AnnotationItem>,
    undo_stack: VecDeque<AnnotationItem>,
    current_item: Option<AnnotationItem>,
}

impl Direct2DRenderer {
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            items: VecDeque::new(),
            undo_stack: VecDeque::new(),
            current_item: None,
        }
    }
}

impl Default for Direct2DRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl AnnotationRenderer for Direct2DRenderer {
    fn start_session(&mut self, width: u32, height: u32) -> Result<(), String> {
        self.width = width;
        self.height = height;
        self.items.clear();
        self.undo_stack.clear();
        self.current_item = None;
        Ok(())
    }

    fn end_session(&mut self) {
        self.current_item = None;
    }

    fn add_item(&mut self, item: AnnotationItem) -> Result<(), String> {
        self.items.push_back(item.clone());
        self.undo_stack.clear();
        Ok(())
    }

    fn clear(&mut self) {
        self.items.clear();
        self.undo_stack.clear();
        self.current_item = None;
    }

    fn undo(&mut self) -> bool {
        if let Some(item) = self.items.pop_back() {
            self.undo_stack.push_back(item);
            true
        } else {
            false
        }
    }

    fn redo(&mut self) -> bool {
        if let Some(item) = self.undo_stack.pop_back() {
            self.items.push_back(item);
            true
        } else {
            false
        }
    }

    fn export_image(&self, path: &str) -> Result<(), String> {
        // TODO: 使用 Direct2D 渲染到位图并保存
        // 目前委托给 UI 层处理
        Ok(())
    }
}
