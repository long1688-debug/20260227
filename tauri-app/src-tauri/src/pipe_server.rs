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

// ============================================================================
// 方案A Tauri 端集成（tasks.md 3.1-3.3）
// ============================================================================

/// 命名管道服务端（方案A 独立进程通信）
///
/// 对应 tasks.md 3.1。`CreateNamedPipe` 本机回环 + 异步帧读取 + 心跳。
/// 当前为骨架实现，待填充 Win32 命名管道 API 调用。
pub struct NamedPipeServer {
    pub pipe_name: String,
    pub connected: AtomicBool,
}

impl NamedPipeServer {
    pub fn new(pipe_name: &str) -> Self {
        Self {
            pipe_name: pipe_name.to_string(),
            connected: AtomicBool::new(false),
        }
    }

    /// 启动管道服务端，接受独立进程连接并双向通信
    ///
    /// TODO: 填充 CreateNamedPipe + 异步读取帧 + 心跳 ping/pong。
    pub fn start<R: Runtime, F>(
        _app_handle: &AppHandle<R>,
        pipe_name: &str,
        _on_event: F,
    ) -> Result<Self, String>
    where
        F: Fn(ToolbarEvent) + Send + 'static,
    {
        eprintln!("[Toolbar] NamedPipeServer::start({}): 骨架实现", pipe_name);
        Err("命名管道服务端未实现（方案A 骨架）".to_string())
    }

    /// 发送指令帧至独立进程
    pub fn send_command(&self, _cmd: &str) -> Result<(), String> {
        Err("发送指令未实现（方案A 骨架）".to_string())
    }
}

/// 工具栏事件（独立进程 → 主进程回传）
#[derive(Debug, Clone)]
pub enum ToolbarEvent {
    Ready,
    Clicked { target: String },
    ToolSelected { tool_id: String },
    ColorSelected { color: String },
    Dragged { x: f64, y: f64 },
    Error { message: String },
}

/// 拉起方案A 独立进程（已移除）
///
/// 方案A（toolbar_native）已移除，当前仅使用 Vue 前端。
/// 保留函数签名以兼容已有代码，调用时直接返回错误。
pub fn spawn_toolbar_native<R: Runtime>(_app_handle: &AppHandle<R>) -> Result<String, String> {
    Err("方案A独立进程已移除，当前使用 Vue 前端".to_string())
}

/// 事件回传桥接
///
/// 对应 tasks.md 3.3。将独立进程回传的事件转为现有 Tauri emit/invoke 等价调用。
pub fn bridge_event<R: Runtime>(app_handle: &AppHandle<R>, event: &ToolbarEvent) {
    use tauri::Emitter;
    match event {
        ToolbarEvent::Ready => {
            let _ = app_handle.emit("toolbar-shown", ());
        }
        ToolbarEvent::Clicked { target } => {
            let _ = app_handle.emit(
                "annotation-tool",
                json!({ "action": "click", "target": target }),
            );
        }
        ToolbarEvent::ToolSelected { tool_id } => {
            let _ = app_handle.emit(
                "annotation-tool",
                json!({ "action": "select_tool", "tool_id": tool_id }),
            );
        }
        ToolbarEvent::ColorSelected { color } => {
            let _ = app_handle.emit(
                "annotation-tool",
                json!({ "action": "select_color", "color": color }),
            );
        }
        ToolbarEvent::Dragged { x, y } => {
            let _ = app_handle.emit("toolbar-dragged", json!({ "x": x, "y": y }));
        }
        ToolbarEvent::Error { message } => {
            eprintln!("[Toolbar] 独立进程错误: {}", message);
        }
    }
}
