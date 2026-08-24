// 桌面工具栏窗口管理（内嵌模式）
// 工具栏作为内嵌 WebviewWindow 运行，直接通过窗口 API 操作
#![cfg(windows)]

use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, Runtime};

/// 持有桌面模式状态
pub struct ToolbarPipeState {
    /// 当前是否处于桌面批注模式（工具栏应显示）
    pub in_desktop_mode: AtomicBool,
    /// 工具栏窗口是否可见
    pub connected: AtomicBool,
}

impl Default for ToolbarPipeState {
    fn default() -> Self {
        Self {
            in_desktop_mode: AtomicBool::new(false),
            connected: AtomicBool::new(false),
        }
    }
}

/// 向工具栏发送指令（直接操作窗口）
pub fn notify_toolbar<R: Runtime>(app: &AppHandle<R>, cmd: &str) {
    if let Some(toolbar) = app.get_webview_window("toolbar") {
        match cmd {
            "enter_desktop_mode" => {
                let _ = toolbar.show();
                let _ = toolbar.set_always_on_top(true);
                let _ = toolbar.set_focus();
                println!("[Toolbar] 已进入桌面模式，窗口已显示");
            }
            "exit_desktop_mode" => {
                let _ = toolbar.hide();
                println!("[Toolbar] 已退出桌面模式，窗口已隐藏");
            }
            "raise" => {
                let _ = toolbar.set_always_on_top(false);
                let _ = toolbar.set_always_on_top(true);
                let _ = toolbar.set_focus();
            }
            "shutdown" => {
                // 内嵌模式下 shutdown 只是隐藏窗口
                let _ = toolbar.hide();
            }
            _ => {}
        }
    }
}

/// 通知工具栏重新置顶
pub fn raise_toolbar<R: Runtime>(app: &AppHandle<R>) {
    notify_toolbar(app, "raise");
}

/// 通知工具栏关闭
pub fn shutdown_toolbar<R: Runtime>(app: &AppHandle<R>) {
    notify_toolbar(app, "shutdown");
}

/// 通知工具栏进入桌面模式
pub fn enter_desktop_mode<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<ToolbarPipeState>() {
        state.in_desktop_mode.store(true, Ordering::SeqCst);
        state.connected.store(true, Ordering::SeqCst);
    }
    notify_toolbar(app, "enter_desktop_mode");
}

/// 通知工具栏退出桌面模式
pub fn exit_desktop_mode<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<ToolbarPipeState>() {
        state.in_desktop_mode.store(false, Ordering::SeqCst);
    }
    notify_toolbar(app, "exit_desktop_mode");
}

/// 启动工具栏（内嵌模式：直接显示预定义窗口）
/// 不再需要启动独立进程
pub fn spawn_toolbar_exe<R: Runtime>(_app_handle: &AppHandle<R>) -> Result<(), String> {
    // 内嵌模式下工具栏窗口已预定义，无需额外启动
    println!("[Toolbar] 内嵌模式：工具栏窗口已预定义，无需启动独立进程");
    Ok(())
}

/// 启动管道服务（内嵌模式：不再需要命名管道）
/// 保留函数签名以兼容旧代码，但内部不做任何事
pub fn start_pipe_server<R: Runtime>(_app_handle: AppHandle<R>) {
    println!("[Toolbar] 内嵌模式：命名管道服务已禁用");
}
