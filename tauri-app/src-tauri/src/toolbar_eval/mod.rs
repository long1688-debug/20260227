//! 桌面悬浮工具栏渲染方案评估与选型子系统
//!
//! 职责：对比 方案A（Win32 原生绘图独立进程）、方案B（Rust + Direct2D + 分层窗口）
//! 与现有 Vue3 + WebView2 方案，按十维度采集 + 五子项评定 + 六档优先级加权决策，
//! 输出最终采用方案决策书，并提供运行时降级兜底。
//!
//! 详见 `.codeartsdoer/specs/toolbar_render_eval/spec.md` 与 `design.md`。

pub mod models;
pub mod config;
pub mod env_probe;
pub mod benchmark;
pub mod quality_rater;
pub mod decision_maker;
pub mod fallback_controller;
pub mod commands;
