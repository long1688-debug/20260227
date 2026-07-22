// 接收端专用命令模块 - 系统托盘、后台运行、自动连接
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder},
    AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder,
};

// ==================== 接收端配置 ====================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReceiverConfig {
    pub server_ip: String,
    pub server_port: u16,
    pub receiver_id: String,
    pub auto_start: bool,
    pub allow_remote_desktop: bool,
    pub show_camera_on_start: bool,
    pub hardware_decode: String,
    pub hardware_encode: String,
    /// 是否启用自动发现（UDP广播/mDNS）
    pub auto_discover: bool,
    /// 已发现的教师端IP（自动发现成功时填充）
    pub discovered_server_ip: Option<String>,
    /// 已发现的教师端端口
    pub discovered_server_port: Option<u16>,
}

impl Default for ReceiverConfig {
    fn default() -> Self {
        ReceiverConfig {
            server_ip: "127.0.0.1".to_string(),
            server_port: 8080,
            receiver_id: "R001".to_string(),
            auto_start: false,
            allow_remote_desktop: false,
            show_camera_on_start: false,
            hardware_decode: "auto".to_string(),
            hardware_encode: "auto".to_string(),
            auto_discover: true, // 默认启用自动发现
            discovered_server_ip: None,
            discovered_server_port: None,
        }
    }
}

impl ReceiverConfig {
    fn config_path<R: Runtime>(app_handle: &AppHandle<R>) -> Result<PathBuf, String> {
        let app_data = app_handle
            .path()
            .app_data_dir()
            .map_err(|e| e.to_string())?;
        Ok(app_data.join("receiver_config.json"))
    }

    pub fn load<R: Runtime>(app_handle: &AppHandle<R>) -> Result<Self, String> {
        let path = Self::config_path(app_handle)?;
        if path.exists() {
            let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            serde_json::from_str(&content).map_err(|e| e.to_string())
        } else {
            let config = ReceiverConfig::default();
            config.save(app_handle)?;
            Ok(config)
        }
    }

    pub fn save<R: Runtime>(&self, app_handle: &AppHandle<R>) -> Result<(), String> {
        let path = Self::config_path(app_handle)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let content = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
        Ok(())
    }
}

// ==================== Tauri 命令 ====================

#[tauri::command]
pub fn get_receiver_config<R: Runtime>(app_handle: AppHandle<R>) -> Result<ReceiverConfig, String> {
    ReceiverConfig::load(&app_handle)
}

#[tauri::command]
pub fn save_receiver_config<R: Runtime>(
    app_handle: AppHandle<R>,
    config: ReceiverConfig,
) -> Result<bool, String> {
    config.save(&app_handle)?;

    // 发送配置变更事件
    let _ = app_handle.emit("receiver-config-changed", &config);

    Ok(true)
}

#[tauri::command]
pub fn receiver_connected<R: Runtime>(app_handle: AppHandle<R>, url: String) -> Result<(), String> {
    println!("[接收端] 已连接到: {}", url);
    // 有直播画面时自动显示并置顶窗口
    show_receiver_window(&app_handle);
    let _ = app_handle.emit("receiver-connected", url);
    Ok(())
}

#[tauri::command]
pub fn receiver_disconnected<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    println!("[接收端] 已断开连接");
    // 无直播画面时隐藏窗口到托盘
    hide_receiver_window(&app_handle);
    let _ = app_handle.emit("receiver-disconnected", ());
    Ok(())
}

#[tauri::command]
pub fn get_app_version() -> Result<String, String> {
    Ok("6.0.0".to_string())
}

#[tauri::command]
pub fn receiver_exit<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    println!("[接收端] 用户请求退出");
    app_handle.exit(0);
    Ok(())
}

// ==================== 系统托盘设置 ====================

static TRAY_INITIALIZED: AtomicBool = AtomicBool::new(false);

/// 初始化接收端系统托盘
pub fn init_receiver_tray<R: Runtime>(
    app_handle: &AppHandle<R>,
) -> Result<(), Box<dyn std::error::Error>> {
    if TRAY_INITIALIZED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let menu = Menu::with_items(
        app_handle,
        &[
            // 显示主窗口
            &MenuItem::with_id(app_handle, "show", "显示画面", true, None::<&str>)?,
            // 设置
            &MenuItem::with_id(app_handle, "settings", "设置", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app_handle)?,
            // 举手
            &MenuItem::with_id(app_handle, "hand", "举手/放下", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app_handle)?,
            // 退出
            &MenuItem::with_id(app_handle, "quit", "退出", true, None::<&str>)?,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("receiver-tray")
        .tooltip("实训教学系统 - 接收端")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            // Tauri v2: 检查是否为左键点击事件
            if let tauri::tray::TrayIconEvent::Click {
                button,
                button_state,
                ..
            } = event
            {
                if button == MouseButton::Left && button_state == MouseButtonState::Down {
                    let app = tray.app_handle();
                    if let Some(window) = app.get_webview_window("receiver-main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("receiver-main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "settings" => {
                open_settings_window(app);
            }
            "hand" => {
                let _ = app.emit("receiver-hand-raise", ());
            }
            "quit" => {
                println!("[接收端] 用户从托盘退出");
                app.exit(0);
            }
            _ => {}
        });

    // 添加图标（如果有的话）
    if let Some(icon) = app_handle.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let _tray = builder.build(app_handle)?;

    println!("[接收端] 系统托盘初始化完成");
    Ok(())
}

/// 打开设置窗口
fn open_settings_window<R: Runtime>(app_handle: &AppHandle<R>) {
    // 检查设置窗口是否已存在
    if let Some(window) = app_handle.get_webview_window("receiver-settings") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    // 创建设置窗口
    let result = WebviewWindowBuilder::new(
        app_handle,
        "receiver-settings",
        WebviewUrl::App("index.html".into()),
    )
    .title("接收端设置")
    .inner_size(520.0, 480.0)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .decorations(true)
    .center()
    .build();

    match result {
        Ok(window) => {
            // 加载完成后跳转到设置页面
            let _ = window.eval("window.location.hash = '#/receiver-settings'");
        }
        Err(e) => {
            println!("[接收端] 创建设置窗口失败: {}", e);
        }
    }
}

/// 创建接收端主窗口（无边框、全屏、纯视频画面）
pub fn create_receiver_main_window<R: Runtime>(
    app_handle: &AppHandle<R>,
) -> Result<tauri::WebviewWindow<R>, Box<dyn std::error::Error>> {
    let window = WebviewWindowBuilder::new(
        app_handle,
        "receiver-main",
        WebviewUrl::App("index.html".into()),
    )
    .title("实训教学系统 - 接收端")
    .fullscreen(true)
    .decorations(false)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .transparent(false)
    .visible(true)
    .focused(true)
    .additional_browser_args(
        "--disable-features=CalculateNativeWinOcclusion --ignore-gpu-blocklist",
    )
    .build()?;

    // 设置前端路由到接收端画面页面
    let _ = window.eval("window.location.hash = '#/receiver'");

    println!("[接收端] 主窗口创建完成");
    Ok(window)
}

/// 显示接收端主窗口并置顶
pub fn show_receiver_window<R: Runtime>(app_handle: &AppHandle<R>) {
    if let Some(window) = app_handle.get_webview_window("receiver-main") {
        let _ = window.show();
        let _ = window.set_focus();
        // 置顶显示
        let _ = window.set_always_on_top(true);
        println!("[接收端] 窗口已显示并置顶");
    } else {
        println!("[接收端] 窗口不存在，创建新窗口...");
        let _ = create_receiver_main_window(app_handle);
        if let Some(window) = app_handle.get_webview_window("receiver-main") {
            let _ = window.set_always_on_top(true);
        }
    }
}

/// 隐藏接收端主窗口到托盘
pub fn hide_receiver_window<R: Runtime>(app_handle: &AppHandle<R>) {
    if let Some(window) = app_handle.get_webview_window("receiver-main") {
        let _ = window.hide();
        let _ = window.set_always_on_top(false);
        println!("[接收端] 窗口已隐藏到托盘");
    }
}

/// 前端可调用的命令：显示接收端窗口
#[tauri::command]
pub fn show_receiver<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    show_receiver_window(&app_handle);
    Ok(())
}

/// 前端可调用的命令：隐藏接收端窗口
#[tauri::command]
pub fn hide_receiver<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    hide_receiver_window(&app_handle);
    Ok(())
}

// ==================== 接收端状态管理 ====================

#[derive(Default, Debug)]
pub struct ReceiverState {
    pub is_connected: AtomicBool,
    pub is_streaming: AtomicBool,
}

impl ReceiverState {
    pub fn new() -> Self {
        ReceiverState::default()
    }

    pub fn connected(&self) {
        self.is_connected.store(true, Ordering::SeqCst);
    }

    pub fn disconnected(&self) {
        self.is_connected.store(false, Ordering::SeqCst);
    }

    pub fn is_connected(&self) -> bool {
        self.is_connected.load(Ordering::SeqCst)
    }
}
