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
        // 默认端口从全局网络配置读取（config/network.ini 的 [server] 段）
        let default_port = crate::network_config::get_config().server.http_port;
        ReceiverConfig {
            server_ip: "127.0.0.1".to_string(),
            server_port: default_port,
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
    .additional_browser_args(ADDITIONAL_BROWSER_ARGS)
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

// ==================== 桌面悬浮工具栏 & 批注模式 ====================

// WebView2 要求同一进程内所有 WebView 使用相同的额外浏览器参数，
// 否则后续 WebView 创建会失败（HRESULT 0x8007139F / "没有注册类"）。
// 这里必须与 tauri.conf.json 中 main / annotation / toolbar 三个窗口的
// additionalBrowserArgs 完全一致，改动时需同步修改。
const ADDITIONAL_BROWSER_ARGS: &str =
    "--disable-features=CalculateNativeWinOcclusion --ignore-gpu-blocklist --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding";

/// 读取上次保存的工具栏位置（拖动后持久化，需求3）
pub fn load_toolbar_position<R: Runtime>(app_handle: &AppHandle<R>) -> Option<(f64, f64)> {
    let app_data_dir = app_handle.path().app_data_dir().ok()?;
    let config_path = app_data_dir.join("toolbar_position.json");
    let content = std::fs::read_to_string(config_path).ok()?;

    #[derive(Deserialize)]
    struct Pos {
        x: f64,
        y: f64,
    }
    let pos: Pos = serde_json::from_str(&content).ok()?;
    Some((pos.x, pos.y))
}

/// 获取悬浮工具栏窗口：优先复用 tauri.conf.json 预定义的窗口（Tauri 启动时创建，
/// 避免动态创建窗口的 WebView2 初始化问题），不存在时（旧配置）动态创建兜底
fn create_toolbar_window<R: Runtime>(
    app_handle: &AppHandle<R>,
) -> Result<tauri::WebviewWindow<R>, Box<dyn std::error::Error>> {
    // 优先复用预定义窗口
    if let Some(win) = app_handle.get_webview_window("toolbar") {
        return Ok(win);
    }

    build_toolbar_window(app_handle)
}

/// 直接创建工具栏窗口（不检查是否已存在，供"句柄失效后重建"使用）
fn build_toolbar_window<R: Runtime>(
    app_handle: &AppHandle<R>,
) -> Result<tauri::WebviewWindow<R>, Box<dyn std::error::Error>> {
    let (pos_x, pos_y) = load_toolbar_position(app_handle).unwrap_or((100.0, 100.0));

    let win = WebviewWindowBuilder::new(
        app_handle,
        "toolbar",
        WebviewUrl::App("index.html#/toolbar".into()),
    )
    .title("悬浮工具栏")
    // inner_size 默认使用逻辑像素，与 tauri.conf.json 保持一致
    .inner_size(150.0, 150.0)
    .min_inner_size(88.0, 88.0)
    // 收缩态 150x150、展开态 841x88，高度上限必须 >= 150，否则收缩态会被压扁
    .max_inner_size(1000.0, 160.0)
    .position(pos_x, pos_y)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(true)
    .maximizable(false)
    .minimizable(false)
    .shadow(false)
    .visible(false)
    .additional_browser_args(ADDITIONAL_BROWSER_ARGS)
    .build()?;

    Ok(win)
}

/// 获取全屏透明批注窗口：优先复用 tauri.conf.json 预定义的窗口，
/// 不存在时（旧配置）动态创建兜底
fn create_annotation_window<R: Runtime>(
    app_handle: &AppHandle<R>,
) -> Result<tauri::WebviewWindow<R>, Box<dyn std::error::Error>> {
    if let Some(win) = app_handle.get_webview_window("annotation") {
        return Ok(win);
    }

    let win = WebviewWindowBuilder::new(
        app_handle,
        "annotation",
        WebviewUrl::App("annotation.html".into()),
    )
    .title("批注层")
    .inner_size(1920.0, 1080.0)
    .decorations(false)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false) // 默认隐藏，点击批注按钮后才显示
    .position(0.0, 0.0)
    .additional_browser_args(ADDITIONAL_BROWSER_ARGS)
    .build()?;

    // 批注层默认鼠标穿透，不拦截桌面操作
    let _ = win.set_ignore_cursor_events(true);

    println!("[桌面工具栏] 批注窗口创建完成");
    Ok(win)
}

// ==================== 桌面录制状态管理 ====================

use std::sync::Mutex;

/// 桌面录制状态 - 用于在 enter/exit 之间保持 session_id
pub struct DesktopRecordingState {
    session_id: Mutex<Option<String>>,
}

impl DesktopRecordingState {
    pub fn new() -> Self {
        Self {
            session_id: Mutex::new(None),
        }
    }

    pub fn set_session(&self, id: Option<String>) {
        if let Ok(mut guard) = self.session_id.lock() {
            *guard = id;
        }
    }

    pub fn get_session(&self) -> Option<String> {
        self.session_id.lock().ok().and_then(|g| g.clone())
    }
}

/// 显示 Vue3 工具栏窗口（现有 WebView2 路径）
pub fn show_toolbar_vue_internal<R: Runtime>(app_handle: &AppHandle<R>) {
    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        show_existing_toolbar(&toolbar, app_handle);
        return;
    }

    match create_toolbar_window(app_handle) {
        Ok(win) => show_existing_toolbar(&win, app_handle),
        Err(e) => {
            eprintln!("[桌面工具栏] 创建工具栏窗口失败: {}", e);
        }
    }
}

/// 显示已存在的工具栏窗口：置顶、定位到屏幕内、通知前端重置为收缩态
fn show_existing_toolbar<R: Runtime>(toolbar: &tauri::WebviewWindow<R>, app_handle: &AppHandle<R>) {
    let _ = toolbar.unminimize();
    if let Err(e) = toolbar.show() {
        eprintln!("[桌面工具栏] 显示工具栏窗口失败: {}", e);
    }
    let handle = app_handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(120));
        if let Some(tb) = handle.get_webview_window("toolbar") {
            let _ = tb.unminimize();
            let _ = tb.set_size(tauri::LogicalSize::new(150.0, 150.0));

            // 位置越界（换过显示器、上次拖到屏幕外）时移回屏幕，
            // 否则窗口 show() 成功了但用户看不到。
            if let Ok(pos) = tb.outer_position() {
                let monitor = tb
                    .current_monitor()
                    .ok()
                    .flatten()
                    .or_else(|| handle.primary_monitor().ok().flatten());
                if let Some(monitor) = monitor {
                    let mpos = monitor.position();
                    let msize = monitor.size();
                    let scale = monitor.scale_factor();
                    let w = (150.0 * scale) as i32;
                    let h = (150.0 * scale) as i32;
                    let visible = pos.x + w > mpos.x + 24
                        && pos.y + h > mpos.y + 24
                        && pos.x < mpos.x + msize.width as i32 - 24
                        && pos.y < mpos.y + msize.height as i32 - 24;
                    if !visible {
                        let nx = (mpos.x + (msize.width as i32 - w) / 2).max(mpos.x);
                        let ny = (mpos.y + msize.height as i32 - h - 120).max(mpos.y);
                        let _ = tb.set_position(tauri::PhysicalPosition::new(nx, ny));
                        println!("[桌面工具栏] 工具栏位置越界，已移回屏幕内: ({}, {})", nx, ny);
                    }
                }
            }

            // 重新置顶一次，确保盖在批注层/其他置顶窗口之上
            let _ = tb.set_always_on_top(false);
            let _ = tb.set_always_on_top(true);
            let _ = tb.set_focus();
            let _ = tb.emit("toolbar-shown", ());

            let visible_now = match tb.is_visible() {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("[桌面工具栏] 读取工具栏可见状态失败: {}", e);
                    false
                }
            };

            if visible_now {
                println!("[桌面工具栏] 工具栏窗口已显示并设置为收缩态 150x150 (逻辑像素)");
                return;
            }

            // 可能是 WebView2 首次初始化较慢导致的短暂不可用，先延迟复查，
            // 复查仍不可见再销毁重建，避免误杀正在初始化的窗口。
            eprintln!("[桌面工具栏] 工具栏显示后暂不可见，开始延迟复查");
            let mut visible_after_retry = false;
            for _ in 0..2 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                visible_after_retry = match handle.get_webview_window("toolbar") {
                    Some(tb) => tb.is_visible().unwrap_or(false),
                    None => false,
                };
                if visible_after_retry {
                    break;
                }
            }
            if visible_after_retry {
                println!("[桌面工具栏] 复查通过，工具栏窗口已就绪");
            } else {
                eprintln!("[桌面工具栏] 复查仍不可见，开始重建工具栏窗口");
                recreate_toolbar_window(&handle);
            }
        } else {
            eprintln!("[桌面工具栏] 工具栏窗口不存在（show 之后）");
        }
    });
}

/// 销毁失效的工具栏窗口并重新创建
///
/// 在后台线程里执行：先 destroy 旧窗口，等事件循环清理完 label 映射后再 build，
/// 避免同 label 冲突；首次重建失败会再重试一次。
fn recreate_toolbar_window<R: Runtime>(app_handle: &AppHandle<R>) {
    let app = app_handle.clone();
    std::thread::spawn(move || {
        if let Some(toolbar) = app.get_webview_window("toolbar") {
            if let Err(e) = toolbar.destroy() {
                eprintln!("[桌面工具栏] 销毁失效工具栏窗口失败: {}", e);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));

        let mut last_err = None;
        for attempt in 1..=2 {
            match build_toolbar_window(&app) {
                Ok(win) => {
                    let _ = win.show();
                    let _ = win.set_always_on_top(true);
                    let _ = win.set_focus();
                    let _ = win.emit("toolbar-shown", ());
                    println!("[桌面工具栏] 工具栏窗口已重建并显示（第 {} 次）", attempt);
                    return;
                }
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(std::time::Duration::from_millis(300));
                }
            }
        }
        if let Some(e) = last_err {
            eprintln!("[桌面工具栏] 重建工具栏窗口失败: {}", e);
        }
    });
}

/// 销毁当前工具栏窗口
///
/// 当前只有 Vue 前端方案，隐藏 WebView2 窗口即可。
pub(crate) fn destroy_current_toolbar<R: Runtime>(
    app_handle: &AppHandle<R>,
    _current_backend: crate::toolbar_eval::models::RenderBackend,
) {
    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        if let Err(e) = toolbar.hide() {
            eprintln!("[toolbar_eval] 销毁窗口失败: {}", e);
        }
    }
}

/// 进入桌面批注模式：隐藏教师端主窗口 → 创建批注层（隐藏状态）→ 通知独立工具栏显示
/// 如果正在进行录制，会自动启动桌面全屏录制
#[tauri::command]
pub fn enter_annotation_mode<R: Runtime>(
    app_handle: AppHandle<R>,
    is_recording: Option<bool>,
) -> Result<(), String> {
    println!(
        "[桌面工具栏] 进入桌面批注模式, is_recording={:?}",
        is_recording
    );

    // 1. 隐藏主窗口
    if let Some(main_win) = app_handle.get_webview_window("main") {
        let _ = main_win.hide();
        println!("[桌面工具栏] 主窗口已隐藏");
    }

    // 2. 创建批注层（默认隐藏状态，鼠标穿透回桌面）
    // 注意顺序：先创建/隐藏批注层，最后再显示工具栏，
    // 这样工具栏最后 set_always_on_top，确保层级始终高于批注层
    // 批注层创建失败不阻断工具栏显示：至少保证用户能看到悬浮工具栏并能退出桌面模式
    match create_annotation_window(&app_handle) {
        Ok(annot) => {
            let _ = annot.set_always_on_top(true);
            let _ = annot.hide();
            let _ = annot.set_ignore_cursor_events(true);
            println!("[桌面工具栏] 批注层已创建并隐藏（鼠标穿透）");
        }
        Err(e) => {
            eprintln!(
                "[桌面工具栏] 创建批注层失败: {}（继续显示工具栏，批注功能暂不可用）",
                e
            );
        }
    }

    // 3. 显示工具栏窗口（Vue 前端是唯一方案）
    show_toolbar_vue_internal(&app_handle);

    // 4. 如果正在录制，启动桌面全屏录制
    if is_recording == Some(true) {
        let session_id = format!(
            "desktop_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );

        // 使用默认配置（与画布录制保持一致的画质）
        let config = crate::recording_manager::RecordingConfig {
            output_format: "mkv".to_string(),
            resolution: "1920x1080".to_string(),
            frame_rate: 30,
            video_bitrate: 5000,
            audio_enabled: true,
            audio_channels: vec![],
            encoder: "h264".to_string(),
            preset: "fast".to_string(),
            crf: 23,
            watermark: None,
            chromakey: None,
            rtmp_stream: None,
            vr_config: None,
        };

        let manager = app_handle.state::<crate::recording_manager::RecordingManager>();
        match manager.start_desktop_recording(session_id.clone(), config) {
            Ok(path) => {
                println!(
                    "[桌面录制] 自动启动桌面全屏录制: session={}, path={}",
                    session_id, path
                );
                // 保存 session_id 到状态
                if let Some(state) = app_handle.try_state::<DesktopRecordingState>() {
                    state.set_session(Some(session_id));
                }
            }
            Err(e) => {
                eprintln!("[桌面录制] 启动桌面录制失败: {}", e);
            }
        }
    }

    Ok(())
}

/// 退出桌面批注模式：隐藏工具栏 + 批注层 → 显示主窗口
/// 如果桌面录制进行中，自动停止
#[tauri::command]
pub fn exit_annotation_mode<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    println!("[桌面工具栏] 退出桌面批注模式");

    // 1. 检查并停止桌面录制
    if let Some(state) = app_handle.try_state::<DesktopRecordingState>() {
        if let Some(session_id) = state.get_session() {
            let manager = app_handle.state::<crate::recording_manager::RecordingManager>();
            match manager.stop_recording(&session_id) {
                Ok(path) => println!("[桌面录制] 桌面录制已停止: {}", path),
                Err(e) => eprintln!("[桌面录制] 停止桌面录制失败: {}", e),
            }
            state.set_session(None);
        }
    }

    // 2. 隐藏批注层
    if let Some(annot) = app_handle.get_webview_window("annotation") {
        let _ = annot.hide();
        let _ = annot.set_ignore_cursor_events(true);
    }

    // 3. 隐藏工具栏窗口
    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        let _ = toolbar.hide();
        println!("[桌面工具栏] 工具栏窗口已隐藏");
    }

    // 4. 显示主窗口
    if let Some(main_win) = app_handle.get_webview_window("main") {
        let _ = main_win.show();
        let _ = main_win.set_focus();
        let _ = main_win.set_always_on_top(true);
        println!("[桌面工具栏] 主窗口已恢复");
    }

    // 5. 通知前端：已退出桌面批注模式
    let _ = app_handle.emit("annotation-mode-exited", ());

    Ok(())
}

/// 显示批注层（打开批注功能）— 显示全屏 Canvas + 拦截鼠标
#[tauri::command]
pub fn show_annotation<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    println!("[桌面工具栏] 显示批注层");

    if let Some(annot) = app_handle.get_webview_window("annotation") {
        let _ = annot.show();
        // 拦截鼠标事件（不穿透），用于绘图
        let _ = annot.set_ignore_cursor_events(false);
        // 注意：不再 set_focus 到批注层；
        // 通过设置工具栏 always_on_top 保持置顶，确保工具栏始终浮在批注层之上
        let handle = app_handle.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if let Some(toolbar) = handle.get_webview_window("toolbar") {
                let _ = toolbar.set_always_on_top(false);
                let _ = toolbar.set_always_on_top(true);
            }
        });
    } else {
        // 批注层不存在则创建并显示
        match create_annotation_window(&app_handle) {
            Ok(annot) => {
                let _ = annot.show();
                let _ = annot.set_ignore_cursor_events(false);
                // 同样延迟确保工具栏置顶
                let handle = app_handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if let Some(toolbar) = handle.get_webview_window("toolbar") {
                        let _ = toolbar.set_always_on_top(false);
                        let _ = toolbar.set_always_on_top(true);
                    }
                });
            }
            Err(e) => return Err(format!("创建批注层失败: {}", e)),
        }
    }

    Ok(())
}

/// 隐藏批注层（关闭批注功能）— 隐藏 Canvas + 鼠标穿透回桌面
#[tauri::command]
pub fn hide_annotation<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    println!("[桌面工具栏] 隐藏批注层");

    if let Some(annot) = app_handle.get_webview_window("annotation") {
        let _ = annot.hide();
        let _ = annot.set_ignore_cursor_events(true);
    }

    Ok(())
}

/// 切换批注开/关（新增需求1：批注功能打开/关闭按钮）
#[tauri::command]
pub fn toggle_annotation<R: Runtime>(app_handle: AppHandle<R>) -> Result<bool, String> {
    // 批注层控制逻辑不受渲染后端影响（始终操作 WebviewWindow("annotation")）
    let backend = crate::toolbar_eval::config::read_backend_config(&app_handle);
    if backend != crate::toolbar_eval::models::RenderBackend::Vue {
        println!(
            "[桌面工具栏] toggle_annotation: 后端={} 批注层控制不变",
            backend
        );
    }
    if let Some(annot) = app_handle.get_webview_window("annotation") {
        let is_visible = annot.is_visible().unwrap_or(false);
        if is_visible {
            // 当前显示 → 关闭
            let _ = annot.hide();
            let _ = annot.set_ignore_cursor_events(true);
            println!("[桌面工具栏] 批注已关闭");
            Ok(false)
        } else {
            // 当前隐藏 → 打开
            let _ = annot.show();
            let _ = annot.set_ignore_cursor_events(false);
            // 不再 set_focus 到批注层，避免批注层抢到工具栏上方
            // 延迟确保工具栏置顶
            let handle = app_handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if let Some(toolbar) = handle.get_webview_window("toolbar") {
                    let _ = toolbar.set_always_on_top(false);
                    let _ = toolbar.set_always_on_top(true);
                }
            });
            println!("[桌面工具栏] 批注已打开");
            Ok(true)
        }
    } else {
        // 批注层不存在，创建并显示
        match create_annotation_window(&app_handle) {
            Ok(annot) => {
                let _ = annot.show();
                let _ = annot.set_ignore_cursor_events(false);
                // 新建批注层也不抢焦点，延迟确保工具栏置顶
                let handle = app_handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if let Some(toolbar) = handle.get_webview_window("toolbar") {
                        let _ = toolbar.set_always_on_top(false);
                        let _ = toolbar.set_always_on_top(true);
                    }
                });
                println!("[桌面工具栏] 批注已打开（新建）");
                Ok(true)
            }
            Err(e) => Err(format!("创建批注层失败: {}", e)),
        }
    }
}

/// 切换批注层鼠标拦截/穿透
/// ignore=true → 鼠标穿透到桌面；ignore=false → 拦截鼠标用于绘图
#[tauri::command]
pub fn toggle_annotation_capture<R: Runtime>(
    app_handle: AppHandle<R>,
    ignore: bool,
) -> Result<(), String> {
    // 批注层鼠标穿透/拦截控制不受渲染后端影响
    let backend = crate::toolbar_eval::config::read_backend_config(&app_handle);
    if backend != crate::toolbar_eval::models::RenderBackend::Vue {
        println!(
            "[桌面工具栏] toggle_annotation_capture: 后端={} 批注层控制不变",
            backend
        );
    }
    if let Some(annot) = app_handle.get_webview_window("annotation") {
        let _ = annot.set_ignore_cursor_events(ignore);
        // 切换到鼠标拦截（绘图模式）时，批注层会挡住工具栏，延迟确保工具栏置顶
        if !ignore {
            let handle = app_handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if let Some(toolbar) = handle.get_webview_window("toolbar") {
                    let _ = toolbar.set_always_on_top(false);
                    let _ = toolbar.set_always_on_top(true);
                }
            });
        }
        // 切换到鼠标拦截时也不把焦点交给批注层，保持工具栏焦点才能确保它位于最上层
        println!(
            "[桌面工具栏] 批注层鼠标事件: {}",
            if ignore { "穿透" } else { "拦截" }
        );
    }
    Ok(())
}

/// 将工具栏重新置顶并聚焦（批注层绘图时调用，防止批注层遮住工具栏）
#[tauri::command]
pub fn raise_toolbar<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        let _ = toolbar.set_always_on_top(false);
        let _ = toolbar.set_always_on_top(true);
        println!("[桌面工具栏] 工具栏已置顶");
    }
    Ok(())
}

/// 收缩工具栏
/// collapsed=true → 缩小到圆形（内容 100×100）
/// collapsed=false → 恢复完整尺寸（内容 420×72）
#[tauri::command]
pub fn collapse_toolbar<R: Runtime>(
    app_handle: AppHandle<R>,
    collapsed: bool,
) -> Result<(), String> {
    let (content_w, content_h): (f64, f64) = if collapsed {
        (100.0, 100.0) // 收缩态内容尺寸
    } else {
        (420.0, 72.0) // 展开态内容尺寸
    };

    // Windows 透明窗口安全边距：收缩态 50px，展开态 16px
    let margin = if collapsed { 50.0 } else { 16.0 };
    let w = content_w + margin;
    let h = content_h + margin;

    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        let _ = toolbar.set_size(tauri::LogicalSize::new(w, h));
        println!(
            "[桌面工具栏] 已{} => 内容{}x{} => 边距{:.1}px => 窗口{}x{}",
            if collapsed { "收缩" } else { "展开" },
            content_w,
            content_h,
            margin,
            w,
            h
        );
    }
    Ok(())
}

/// 按实际内容尺寸调整工具栏窗口大小（使用逻辑像素，与 tauri.conf.json 预定义窗口保持一致）
/// 窗口已设为 resizable=true，无需临时切换
/// 注意：前端传入的尺寸已包含安全边距，直接使用
#[tauri::command]
pub fn resize_toolbar<R: Runtime>(
    app_handle: AppHandle<R>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
        let r = toolbar.set_size(tauri::LogicalSize::new(width, height));
        println!(
            "[桌面工具栏] 窗口尺寸调整(逻辑像素): {}x{} => {:?}",
            width, height, r
        );
    }
    Ok(())
}

/// 保存工具栏位置（新增需求3：拖动后持久化位置）
#[tauri::command]
pub fn save_toolbar_position<R: Runtime>(
    app_handle: AppHandle<R>,
    x: f64,
    y: f64,
) -> Result<(), String> {
    // 保存到应用数据目录
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("获取应用数据目录失败: {}", e))?;

    let config_path = app_data_dir.join("toolbar_position.json");
    let json = format!("{{\"x\":{},\"y\":{}}}", x, y);

    std::fs::write(&config_path, json).map_err(|e| format!("保存工具栏位置失败: {}", e))?;

    println!("[桌面工具栏] 位置已保存: ({}, {})", x, y);
    Ok(())
}

/// 显示主窗口
#[tauri::command]
pub fn show_main_window<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    if let Some(main_win) = app_handle.get_webview_window("main") {
        let _ = main_win.show();
        let _ = main_win.set_focus();
        let _ = main_win.set_always_on_top(true);
    }
    Ok(())
}

/// 隐藏主窗口
#[tauri::command]
pub fn hide_main_window<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    if let Some(main_win) = app_handle.get_webview_window("main") {
        let _ = main_win.hide();
    }
    Ok(())
}

/// 创建桌面悬浮层（兼容旧命令名）
#[tauri::command]
pub fn create_desktop_overlay<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
    enter_annotation_mode(app_handle, None)
}

/// 将键名解析为 Windows 虚拟键码
#[cfg(target_os = "windows")]
fn key_name_to_vk(name: &str) -> Option<u8> {
    use winapi::um::winuser::*;
    let lower = name.to_lowercase();
    // F1-F12
    if lower.len() >= 2 && lower.as_bytes()[0] == b'f' {
        if let Ok(n) = lower[1..].parse::<u32>() {
            if (1..=12).contains(&n) {
                return Some(0x6f + n as u8); // VK_F1 = 0x70
            }
        }
    }
    Some(match lower.as_str() {
        "enter" | "return" => VK_RETURN as u8,
        "escape" | "esc" => VK_ESCAPE as u8,
        "space" => VK_SPACE as u8,
        "tab" => VK_TAB as u8,
        "backspace" | "back" | "bs" => VK_BACK as u8,
        "delete" | "del" => VK_DELETE as u8,
        "insert" | "ins" => VK_INSERT as u8,
        "home" => VK_HOME as u8,
        "end" => VK_END as u8,
        "pageup" | "pgup" => VK_PRIOR as u8,
        "pagedown" | "pgdn" => VK_NEXT as u8,
        "up" => VK_UP as u8,
        "down" => VK_DOWN as u8,
        "left" => VK_LEFT as u8,
        "right" => VK_RIGHT as u8,
        "ctrl" | "control" => VK_CONTROL as u8,
        "alt" | "menu" => VK_MENU as u8,
        "shift" => VK_SHIFT as u8,
        "win" | "meta" | "super" => VK_LWIN as u8,
        s if s.chars().count() == 1 => {
            let c = s.chars().next().unwrap();
            let vk = unsafe { VkKeyScanW(c as u16) };
            (vk & 0xff) as u8
        }
        _ => return None,
    })
}

/// 发送系统按键（系统级按键模拟，支持单键与 ctrl/alt/shift 组合，如 "ctrl+c"、"alt+f4"）
#[tauri::command]
pub fn send_key(key: String) -> Result<(), String> {
    println!("[桌面工具栏] 按键: {}", key);
    #[cfg(target_os = "windows")]
    {
        use winapi::um::winuser::{keybd_event, KEYEVENTF_KEYUP};
        let lower = key.to_lowercase();
        let parts: Vec<&str> = lower.split('+').map(|s| s.trim()).collect();
        if parts.is_empty() || parts.iter().any(|p| p.is_empty()) {
            return Err("无效的按键表达式".into());
        }
        let main_key = parts.last().unwrap();
        let mods = &parts[..parts.len() - 1];
        let vk = key_name_to_vk(main_key).ok_or_else(|| format!("未知按键: {}", main_key))?;
        let mod_vks: Vec<u8> = mods.iter().filter_map(|m| key_name_to_vk(m)).collect();
        if mod_vks.len() != mods.len() {
            return Err(format!("包含未知修饰键: {}", key));
        }
        // 按下修饰键
        for mvk in &mod_vks {
            unsafe { keybd_event(*mvk, 0, 0, 0); }
        }
        // 按下并释放主键
        unsafe {
            keybd_event(vk, 0, 0, 0);
            keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
        }
        // 逆序释放修饰键
        for mvk in mod_vks.iter().rev() {
            unsafe { keybd_event(*mvk, 0, KEYEVENTF_KEYUP, 0); }
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = key;
        Err("send_key 仅支持 Windows 平台".into())
    }
}
