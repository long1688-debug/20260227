//! macOS 平台模块
//!
//! 包含 macOS 特定的实现（待完善）。

pub mod coregraphics;
pub mod window;
pub mod tts;
pub mod virtual_camera;

pub use coregraphics::CoreGraphicsRenderer;
pub use window::{CocoaWindowEnumerator, CocoaWindowOperations};
pub use tts::MacosTtsEngine;
pub use virtual_camera::MacosVirtualCamera;
