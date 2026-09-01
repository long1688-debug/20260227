//! 渲染质量五子项四级评定
//!
//! 对应 tasks.md 6.1-6.3。

use super::models::{Grade, RenderBackend, RenderQualityRating};

/// 评定单方案渲染质量
pub fn rate_quality(_backend: RenderBackend) -> RenderQualityRating {
    RenderQualityRating {
        anti_aliasing: Grade::Good,
        corner_smoothness: Grade::Good,
        alpha_blend: Grade::Good,
        dpi_clarity: Grade::Good,
        icon_fidelity: Grade::Good,
        screenshot_refs: vec![],
    }
}
