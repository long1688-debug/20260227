use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::path::Path;
use tauri::{AppHandle, Emitter};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HMODULE, GetLastError};
use windows::core::PCSTR;
use windows::Win32::System::LibraryLoader::{
    LoadLibraryExW, GetProcAddress, SetDllDirectoryW,
    AddDllDirectory, RemoveDllDirectory, SetDefaultDllDirectories,
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_USER_DIRS,
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_WITH_ALTERED_SEARCH_PATH,
};

// MediaLib 类型和绑定
#[repr(C)]
pub struct MediaLibHandle {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PlayerOutputContext {
    pub fn_video_display: Option<unsafe extern "C" fn(*const u8, i32, i32, i32, *mut std::ffi::c_void)>,
    pub fn_audio_output: Option<unsafe extern "C" fn(*const u8, usize, i32, i32, *mut std::ffi::c_void)>,
    pub fn_event_notify: Option<unsafe extern "C" fn(i32, *const u8, usize, *mut std::ffi::c_void)>,
    pub userdata: *mut std::ffi::c_void,
}

// 函数指针类型
type MCXInitialize = unsafe extern "C" fn(*mut std::ffi::c_void);
type MCXUninitialize = unsafe extern "C" fn();
type MCXPlayerCreate = unsafe extern "C" fn(*const PlayerOutputContext) -> *mut MediaLibHandle;
type MCXPlayerOpenFile = unsafe extern "C" fn(*mut MediaLibHandle, *const u16) -> bool;
type MCXPlayerClose = unsafe extern "C" fn(*mut MediaLibHandle) -> bool;
type MCXPlayerDestroy = unsafe extern "C" fn(*mut MediaLibHandle);
type MCXPlayerSetProperty = unsafe extern "C" fn(*mut MediaLibHandle, *const u16, *const u16);
type MCXPlayerFlush = unsafe extern "C" fn(*mut MediaLibHandle);
type MCXPlayerGetProperty = unsafe extern "C" fn(*mut MediaLibHandle, *const u16, *mut u16) -> bool;
type MCXPlayerPause = unsafe extern "C" fn(*mut MediaLibHandle) -> bool;
type MCXPlayerResume = unsafe extern "C" fn(*mut MediaLibHandle) -> bool;

struct MediaLibFunctions {
    initialize: MCXInitialize,
    uninitialize: MCXUninitialize,
    player_create: MCXPlayerCreate,
    player_open_file: MCXPlayerOpenFile,
    player_close: MCXPlayerClose,
    player_destroy: MCXPlayerDestroy,
    player_set_property: MCXPlayerSetProperty,
    player_flush: MCXPlayerFlush,
    player_get_property: MCXPlayerGetProperty,
    player_pause: MCXPlayerPause,
    player_resume: MCXPlayerResume,
}

impl Clone for MediaLibFunctions {
    fn clone(&self) -> Self {
        MediaLibFunctions {
            initialize: self.initialize,
            uninitialize: self.uninitialize,
            player_create: self.player_create,
            player_open_file: self.player_open_file,
            player_close: self.player_close,
            player_destroy: self.player_destroy,
            player_set_property: self.player_set_property,
            player_flush: self.player_flush,
            player_get_property: self.player_get_property,
            player_pause: self.player_pause,
            player_resume: self.player_resume,
        }
    }
}

// 线程安全的播放器句柄包装
struct PlayerHandleWrapper(*mut MediaLibHandle);

unsafe impl Send for PlayerHandleWrapper {}
unsafe impl Sync for PlayerHandleWrapper {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamInfo {
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub framerate: f32,
    pub bitrate: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaLibSession {
    pub session_id: String,
    pub url: String,
    pub is_playing: bool,
    pub is_paused: bool,
    pub stream_info: Option<StreamInfo>,
    pub status: String,
    pub error_message: Option<String>,
}

pub struct MediaLibManager {
    sessions: Arc<Mutex<HashMap<String, MediaLibSession>>>,
    player_handles: Arc<Mutex<HashMap<String, PlayerHandleWrapper>>>,
    is_initialized: Arc<Mutex<bool>>,
    functions: Arc<Mutex<Option<MediaLibFunctions>>>,
}

impl MediaLibManager {
    fn get_load_error_details(path: &Path) -> String {
        let mut details = String::new();
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.filter_map(|e| e.ok()) {
                let entry_path = entry.path();
                if entry_path.extension().map(|e| e == "dll").unwrap_or(false) {
                    if let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) {
                        details.push_str(&format!("  - {}\n", name));
                    }
                }
            }
        }
        if details.is_empty() {
            format!("目录 {} 为空或不可访问", path.display())
        } else {
            format!("目录 {} 中的可用 DLL:\n{}", path.display(), details)
        }
    }

    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            player_handles: Arc::new(Mutex::new(HashMap::new())),
            is_initialized: Arc::new(Mutex::new(false)),
            functions: Arc::new(Mutex::new(None)),
        }
    }

    pub fn initialize(&self) -> Result<(), String> {
        let mut initialized = self.is_initialized.lock().unwrap();
        if *initialized {
            println!("[MediaLib] 已经初始化过，跳过");
            return Ok(());
        }

        println!("[MediaLib] 开始初始化...");

        unsafe {
            // 获取可执行文件所在目录
            let exe_path = std::env::current_exe()
                .map_err(|e| format!("无法获取可执行文件路径: {:?}", e))?;
            let exe_dir = exe_path.parent()
                .ok_or_else(|| "无法获取可执行文件目录".to_string())?;

            println!("[MediaLib] 可执行文件目录: {}", exe_dir.display());

            // 设置多个 DLL 搜索目录
            let current_dir = std::env::current_dir().map_err(|e| format!("无法获取当前工作目录: {:?}", e))?;

            println!("[MediaLib] 当前工作目录: {}", current_dir.display());

            // 获取应用根目录（tauri-app）
            let app_root = current_dir.clone();

            // 设置多个 DLL 搜索目录，包含所有可能的位置
            // 🎯 优先搜索有完整依赖的目录
            let search_paths = vec![
                // 1. 优先搜索可执行文件所在目录（DLL 应该被复制到这里）
                exe_dir.to_path_buf(),

                // 2. 搜索可执行文件目录下的 MediaLib 子目录
                exe_dir.join("MediaLib").join("bin"),

                // 3. 从可执行文件路径向上查找 MediaLib
                exe_dir.parent().map(|p| p.join("MediaLib").join("bin")).unwrap_or_default(),
                exe_dir.parent().and_then(|p| p.parent()).map(|p| p.join("MediaLib").join("bin")).unwrap_or_default(),

                // 4. 当前工作目录及其子目录
                current_dir.clone(),
                current_dir.join("MediaLib").join("bin"),

                // 5. 应用根目录（从当前目录推断）
                app_root.clone(),
                app_root.join("MediaLib").join("bin"),

                // 6. src-tauri 目录下的搜索
                app_root.join("src-tauri").join("target").join("debug"),
                app_root.join("src-tauri").join("MediaLib").join("bin"),

                // 7. 向上查找工作区
                app_root.parent().map(|p| p.join("MediaLib").join("bin")).unwrap_or_default(),
                app_root.parent().and_then(|p| p.parent()).map(|p| p.join("MediaLib").join("bin")).unwrap_or_default(),

                // 8. MediaCoreX 嵌套插件目录（一些 DLL 可能从子目录加载）
                current_dir.join("MediaLib").join("bin").join("MediaCoreX"),
                exe_dir.join("MediaLib").join("bin").join("MediaCoreX"),
            ];

            println!("[MediaLib] 搜索路径列表:");
            let mut valid_paths = Vec::new();
            for (i, path) in search_paths.iter().enumerate() {
                let exists = path.exists();
                println!("[MediaLib]   {}: {} (存在: {})", i + 1, path.display(), exists);
                if exists {
                    valid_paths.push(path.clone());
                }
            }

            // 设置默认 DLL 搜索目录标志（必须在 AddDllDirectory 之前调用）
            let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS);

            // 将所有有效路径添加到 PATH 环境变量，确保 DLL 依赖可以被找到
            let mut path_var = std::env::var("PATH").unwrap_or_default();
            let mut path_updated = false;
            for path in &valid_paths {
                let path_str = path.to_string_lossy().replace('/', "\\");
                if !path_var.split(';').any(|p| p.eq_ignore_ascii_case(&path_str)) {
                    path_var.push(';');
                    path_var.push_str(&path_str);
                    path_updated = true;
                }
            }
            if path_updated {
                std::env::set_var("PATH", &path_var);
                println!("[MediaLib] ✅ 已将有效路径添加到 PATH 环境变量");
            }

            // 使用 AddDllDirectory 添加多个搜索路径（这样可以同时搜索多个目录）
            let mut dll_dir_handles = Vec::new();
            for path in &valid_paths {
                let canonical_path = match path.canonicalize() {
                    Ok(p) => p,
                    Err(e) => {
                        println!("[MediaLib] ❌ 路径规范化失败: {} - {:?}", path.display(), e);
                        continue;
                    }
                };

                let dir_str = match canonical_path.to_str() {
                    Some(s) => s.replace('/', "\\"),
                    None => continue,
                };

                let dir_wide: Vec<u16> = dir_str.encode_utf16().chain(std::iter::once(0)).collect();
                let handle = AddDllDirectory(windows::core::PCWSTR(dir_wide.as_ptr()));
                if !handle.is_null() {
                    dll_dir_handles.push(handle);
                    println!("[MediaLib] ✅ 添加 DLL 搜索目录: {}", dir_str);
                } else {
                    println!("[MediaLib] ❌ 添加 DLL 搜索目录失败: {}", dir_str);
                }
            }

            // 尝试从多个路径加载 DLL
            let mut hmodule: Option<HMODULE> = None;
            let mut last_error: Option<String> = None;

            for path in &valid_paths {
                let canonical_path = match path.canonicalize() {
                    Ok(p) => p,
                    Err(e) => {
                        println!("[MediaLib] ❌ 路径规范化失败: {} - {:?}", path.display(), e);
                        continue;
                    }
                };

                let dll_path = canonical_path.join("MediaCoreX.dll");
                println!("[MediaLib] 尝试加载: {}", dll_path.display());

                if dll_path.exists() {
                    println!("[MediaLib] DLL 文件存在");

                    // 获取 DLL 所在目录的宽字符串
                    let dir_wide: Vec<u16> = canonical_path.to_string_lossy()
                        .replace('/', "\\")
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();

                    // 设置 DLL 搜索目录为 DLL 所在目录
                    let _ = SetDllDirectoryW(windows::core::PCWSTR(dir_wide.as_ptr()));

                    // 方法1：使用完整路径加载 DLL
                    let dll_path_str = dll_path.to_string_lossy().replace('/', "\\");
                    let dll_path_wide: Vec<u16> = dll_path_str.encode_utf16().chain(std::iter::once(0)).collect();

                    println!("[MediaLib] 使用完整路径加载: {}", dll_path_str);

                    // 尝试使用 LoadLibraryExW 加载（支持 LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR）
                    match LoadLibraryExW(
                        windows::core::PCWSTR(dll_path_wide.as_ptr()),
                        None,
                        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS
                    ) {
                        Ok(handle) => {
                            if !handle.is_invalid() {
                                hmodule = Some(handle);
                                println!("[MediaLib] ✅ DLL 加载成功 (LoadLibraryExW)!");
                                let _ = SetDllDirectoryW(windows::core::PCWSTR(std::ptr::null()));
                                break;
                            } else {
                                last_error = Some("DLL 句柄无效".to_string());
                                println!("[MediaLib] ❌ DLL 句柄无效");
                            }
                        }
                        Err(e) => {
                            let error_code = unsafe { GetLastError() };
                            println!("[MediaLib] LoadLibraryExW 失败: {:?}, 错误码: {:?}", e, error_code);

// 方法2：使用 LOAD_WITH_ALTERED_SEARCH_PATH
                            match LoadLibraryExW(
                                windows::core::PCWSTR(dll_path_wide.as_ptr()),
                                None,
                                LOAD_WITH_ALTERED_SEARCH_PATH
                            ) {
                                Ok(handle) => {
                                    if !handle.is_invalid() {
                                        hmodule = Some(handle);
                                        println!("[MediaLib] ✅ DLL 加载成功 (LOAD_WITH_ALTERED_SEARCH_PATH)!");
                                        let _ = SetDllDirectoryW(windows::core::PCWSTR(std::ptr::null()));
                                        break;
                                    }
                                }
                                Err(e2) => {
                                    let error_code2 = unsafe { GetLastError() };
                                    let dep_error = Self::get_load_error_details(&canonical_path);
                                    last_error = Some(format!("尝试从 {} 加载失败 (方法1: {:?}, 方法2: {:?})\n{}", canonical_path.display(), e, e2, dep_error));
                                    println!("[MediaLib] LOAD_WITH_ALTERED_SEARCH_PATH 也失败: {:?}, 错误码: {:?}\n依赖检查: {}", e2, error_code2, dep_error);
                                }
                            }
                        }
                    }

                    // 恢复默认 DLL 搜索路径
                    let _ = SetDllDirectoryW(windows::core::PCWSTR(std::ptr::null()));
                } else {
                    println!("[MediaLib] ❌ DLL 文件不存在");
                }
            }

            // 清理：移除添加的 DLL 搜索目录
            for handle in dll_dir_handles {
                let _ = unsafe { RemoveDllDirectory(handle) };
            }

// 恢复默认 DLL 搜索路径
            let _ = SetDllDirectoryW(windows::core::PCWSTR(std::ptr::null()));

            let hmodule = hmodule.ok_or_else(|| {
                let err_msg = last_error.unwrap_or_default();
                format!("无法加载 MediaCoreX.dll。已尝试以下路径: {:?}\n错误信息: {}", search_paths, err_msg)
            })?;

            if hmodule.is_invalid() {
                return Err("无法加载 MediaCoreX.dll".to_string());
            }

            // 获取函数地址（使用别名）- 直接返回 usize 地址
            let get_func_addr = |name: &str| -> Option<usize> {
                let name_pascal = format!("{}\0", name);
                GetProcAddress(hmodule, PCSTR(name_pascal.as_ptr()))
                    .map(|p| p as usize)
            };

            // 检查关键函数是否存在
            let create_ptr = get_func_addr("Func_c02a2bc7");
            let open_ptr = get_func_addr("Func_ed57df05");

            if create_ptr.is_none() || open_ptr.is_none() {
                return Err("无法获取 MediaLib 函数地址".to_string());
            }

            // 使用 transmute 转换函数指针
            let initialize: MCXInitialize = unsafe { std::mem::transmute(get_func_addr("Func_e225f1d9").unwrap()) };
            let uninitialize: MCXUninitialize = unsafe { std::mem::transmute(get_func_addr("Func_42e23edc").unwrap()) };
            let player_create: MCXPlayerCreate = unsafe { std::mem::transmute(create_ptr.unwrap()) };
            let player_open_file: MCXPlayerOpenFile = unsafe { std::mem::transmute(open_ptr.unwrap()) };
            let player_close: MCXPlayerClose = unsafe { std::mem::transmute(get_func_addr("Func_bffe29a9").unwrap()) };
            let player_destroy: MCXPlayerDestroy = unsafe { std::mem::transmute(get_func_addr("Func_f51e8cbd").unwrap()) };
            let player_set_property: MCXPlayerSetProperty = unsafe { std::mem::transmute(get_func_addr("Func_52203d84").unwrap()) };
            let player_flush: MCXPlayerFlush = unsafe { std::mem::transmute(get_func_addr("Func_6a0147b6").unwrap()) };
            let player_get_property: MCXPlayerGetProperty = unsafe { std::mem::transmute(get_func_addr("Func_11c7be78").unwrap()) };

            // 加载暂停/恢复函数（可选，不存在时使用默认空函数）
            let player_pause: MCXPlayerPause = match get_func_addr("Func_7a3b2c8d") {
                Some(ptr) => unsafe { std::mem::transmute(ptr) },
                None => {
                    println!("[MediaLib] 警告: 未找到暂停函数，使用模拟实现");
                    unsafe { std::mem::transmute(Self::default_pause as usize) }
                }
            };
            let player_resume: MCXPlayerResume = match get_func_addr("Func_8d4c3e9a") {
                Some(ptr) => unsafe { std::mem::transmute(ptr) },
                None => {
                    println!("[MediaLib] 警告: 未找到恢复函数，使用模拟实现");
                    unsafe { std::mem::transmute(Self::default_resume as usize) }
                }
            };

            let funcs = MediaLibFunctions {
                initialize,
                uninitialize,
                player_create,
                player_open_file,
                player_close,
                player_destroy,
                player_set_property,
                player_flush,
                player_get_property,
                player_pause,
                player_resume,
            };

            // 调用初始化
            (funcs.initialize)(std::ptr::null_mut());

            *self.functions.lock().unwrap() = Some(funcs);

            *initialized = true;
            println!("[MediaLib] 初始化成功");
            Ok(())
        }
    }

    // 视频帧数据结构体 - 用于序列化传递给前端
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoFrameData {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub data: Vec<u8>,
    pub format: String, // 添加格式标识："bgra", "rgba", "yuv420p", "grayscale"
}

// YUV转RGB转换函数
fn yuv_to_rgb(y: u8, u: u8, v: u8) -> (u8, u8, u8) {
    let yf = y as f32;
    let uf = (u as i8 - 128) as f32;
    let vf = (v as i8 - 128) as f32;
    
    let r = yf + 1.402 * vf;
    let g = yf - 0.34414 * uf - 0.71414 * vf;
    let b = yf + 1.772 * uf;
    
    (
        r.max(0.0).min(255.0) as u8,
        g.max(0.0).min(255.0) as u8,
        b.max(0.0).min(255.0) as u8,
    )
}

// 视频显示回调 - 将视频帧数据传递给前端
unsafe extern "C" fn video_display_callback(
    data: *const u8,
    width: i32,
    height: i32,
    stride: i32,
    userdata: *mut std::ffi::c_void,
) {
    if userdata.is_null() || data.is_null() {
        return;
    }

    let app_handle = &*(userdata as *const AppHandle);

    // 计算实际数据长度
    let data_len = (stride as usize) * (height as usize);
    
    // 复制帧数据到Vec
    let mut frame_data = Vec::with_capacity(data_len);
    std::ptr::copy_nonoverlapping(data, frame_data.as_mut_ptr(), data_len);
    unsafe { frame_data.set_len(data_len); }

    // 🎯 检测并转换为 RGBA 格式
    // MediaCoreX 返回的是 BGRA 格式（Windows DirectShow 标准）
    let (output_data, format) = convert_to_rgba(&frame_data, width as usize, height as usize, stride as usize);

    // 构建帧数据对象
    let frame = VideoFrameData {
        width: width as u32,
        height: height as u32,
        stride: (width * 4) as u32, // RGBA stride
        data: output_data,
        format,
    };

    // 发送帧数据到前端
    let _ = app_handle.emit::<VideoFrameData>("medialib-frame", frame);
}

// 将原始帧数据转换为 RGBA 格式
fn convert_to_rgba(raw_data: &[u8], width: usize, height: usize, stride: usize) -> (Vec<u8>, String) {
    // 方案1: 如果 stride == width * 4，假设是 BGRA 格式（Windows DirectShow 常用）
    if stride == width * 4 && raw_data.len() >= height * stride {
        let mut rgba_data = Vec::with_capacity(height * width * 4);
        
        for y in 0..height {
            let row_start = y * stride;
            for x in 0..width {
                let pixel_start = row_start + x * 4;
                if pixel_start + 3 < raw_data.len() {
                    // BGRA -> RGBA
                    rgba_data.push(raw_data[pixel_start + 2]); // R
                    rgba_data.push(raw_data[pixel_start + 1]); // G
                    rgba_data.push(raw_data[pixel_start]);     // B
                    rgba_data.push(raw_data[pixel_start + 3]); // A
                }
            }
        }
        return (rgba_data, "rgba".to_string());
    }

    // 方案2: 尝试作为 YUV420P 格式处理
    let y_size = width * height;
    let uv_size = (width / 2) * (height / 2);
    if raw_data.len() >= y_size + uv_size * 2 {
        let mut rgba_data = Vec::with_capacity(height * width * 4);
        
        let y_data = &raw_data[0..y_size];
        let u_data = &raw_data[y_size..y_size + uv_size];
        let v_data = &raw_data[y_size + uv_size..y_size + uv_size * 2];
        
        let half_width = width / 2;
        
        for y in 0..height {
            for x in 0..width {
                let y_idx = y * width + x;
                let uv_row = y / 2;
                let uv_col = x / 2;
                let uv_idx = uv_row * half_width + uv_col;
                
                let y_val = y_data.get(y_idx).copied().unwrap_or(0);
                let u_val = u_data.get(uv_idx).copied().unwrap_or(128);
                let v_val = v_data.get(uv_idx).copied().unwrap_or(128);
                
                let (r, g, b) = yuv_to_rgb(y_val, u_val, v_val);
                rgba_data.extend_from_slice(&[r, g, b, 255]);
            }
        }
        return (rgba_data, "yuv420p".to_string());
    }

    // 方案3: 默认直接返回（假设已经是 RGBA 或灰度）
    (raw_data.to_vec(), "unknown".to_string())
}

    // 音频输出回调（暂不处理）
    unsafe extern "C" fn audio_output_callback(
        _data: *const u8,
        _bytes: usize,
        _channels: i32,
        _sample_rate: i32,
        _userdata: *mut std::ffi::c_void,
    ) {}

    // 事件通知回调（暂不处理）
    unsafe extern "C" fn event_notify_callback(
        _ev: i32,
        _data: *const u8,
        _len: usize,
        _userdata: *mut std::ffi::c_void,
    ) {}

    // 默认暂停函数（当 DLL 中不存在时使用）
    unsafe extern "C" fn default_pause(_player_handle: *mut MediaLibHandle) -> bool {
        println!("[MediaLib] 使用模拟暂停");
        true
    }

    // 默认恢复函数（当 DLL 中不存在时使用）
    unsafe extern "C" fn default_resume(_player_handle: *mut MediaLibHandle) -> bool {
        println!("[MediaLib] 使用模拟恢复");
        true
    }

    pub async fn start_playback(
        &self,
        app_handle: &AppHandle,
        session_id: String,
        url: String,
        enable_hw_accel: bool,
    ) -> Result<String, String> {
        self.initialize()?;

        let funcs = self.functions.lock().unwrap().clone().ok_or("MediaLib 未初始化")?;

        // 创建 PlayerOutputContext
        let app_handle_box = Box::new(app_handle.clone());
        let app_handle_ptr = Box::into_raw(app_handle_box) as *mut std::ffi::c_void;

        let output_context = PlayerOutputContext {
            fn_video_display: Some(Self::video_display_callback),
            fn_audio_output: Some(Self::audio_output_callback),
            fn_event_notify: Some(Self::event_notify_callback),
            userdata: app_handle_ptr,
        };

        unsafe {
            // 创建播放器
            let player_handle = (funcs.player_create)(&output_context);
            if player_handle.is_null() {
                return Err("创建 MediaLib 播放器失败".to_string());
            }

            // 设置属性：忽略音频
            let ignore_audio_key = "ignore_audio\0".encode_utf16().collect::<Vec<u16>>();
            let ignore_audio_val = "true\0".encode_utf16().collect::<Vec<u16>>();
            (funcs.player_set_property)(player_handle, ignore_audio_key.as_ptr(), ignore_audio_val.as_ptr());

            // 设置硬件加速
            if enable_hw_accel {
                let hw_codec_key = "hw_codec\0".encode_utf16().collect::<Vec<u16>>();
                let hw_codec_val = "auto\0".encode_utf16().collect::<Vec<u16>>();
                (funcs.player_set_property)(player_handle, hw_codec_key.as_ptr(), hw_codec_val.as_ptr());
            }

            // 设置分析时间
            let analyze_key = "analyze\0".encode_utf16().collect::<Vec<u16>>();
            let analyze_val = "500\0".encode_utf16().collect::<Vec<u16>>();
            (funcs.player_set_property)(player_handle, analyze_key.as_ptr(), analyze_val.as_ptr());

            // 打开文件
            let url_wide = format!("{}\0", url).encode_utf16().collect::<Vec<u16>>();
            if !(funcs.player_open_file)(player_handle, url_wide.as_ptr()) {
                (funcs.player_destroy)(player_handle);
                return Err(format!("打开 RTSP 流失败: {}", url));
            }

            // 等待流初始化
            std::thread::sleep(std::time::Duration::from_millis(2000));
            (funcs.player_flush)(player_handle);

            // 获取媒体信息
            let mut media_info_buf = [0u16; 1024];
            let media_info_key = "media_info\0".encode_utf16().collect::<Vec<u16>>();
            let has_info = (funcs.player_get_property)(player_handle, media_info_key.as_ptr(), media_info_buf.as_mut_ptr());

            let stream_info = if has_info {
                Some(StreamInfo {
                    codec: "auto".to_string(),
                    width: 0,
                    height: 0,
                    framerate: 0.0,
                    bitrate: 0,
                })
            } else {
                None
            };

            // 保存会话信息
            let session = MediaLibSession {
                session_id: session_id.clone(),
                url: url.clone(),
                is_playing: true,
                is_paused: false,
                stream_info,
                status: "playing".to_string(),
                error_message: None,
            };

            self.sessions.lock().unwrap().insert(session_id.clone(), session);
            self.player_handles.lock().unwrap().insert(session_id.clone(), PlayerHandleWrapper(player_handle));

            println!("[MediaLib] 开始播放: {}", url);
            Ok(session_id)
        }
    }

    pub async fn stop_playback(&self, session_id: &str) -> Result<(), String> {
        let funcs = match self.functions.lock().unwrap().clone() {
            Some(f) => f,
            None => return Err("MediaLib 未初始化".to_string()),
        };

        let mut handles = self.player_handles.lock().unwrap();
        if let Some(PlayerHandleWrapper(player_handle)) = handles.remove(session_id) {
            unsafe {
                (funcs.player_close)(player_handle);
                (funcs.player_destroy)(player_handle);
            }
        }

        if let Some(session) = self.sessions.lock().unwrap().get_mut(session_id) {
            session.is_playing = false;
            session.is_paused = false;
            session.status = "stopped".to_string();
        }

        println!("[MediaLib] 停止播放: {}", session_id);
        Ok(())
    }

    pub async fn pause_playback(&self, session_id: &str) -> Result<(), String> {
        let funcs = match self.functions.lock().unwrap().clone() {
            Some(f) => f,
            None => return Err("MediaLib 未初始化".to_string()),
        };

        let handles = self.player_handles.lock().unwrap();
        if let Some(PlayerHandleWrapper(player_handle)) = handles.get(session_id) {
            unsafe {
                if !(funcs.player_pause)(*player_handle) {
                    return Err("暂停播放失败".to_string());
                }
            }
        } else {
            return Err("未找到会话".to_string());
        }

        if let Some(session) = self.sessions.lock().unwrap().get_mut(session_id) {
            session.is_paused = true;
            session.status = "paused".to_string();
        }

        println!("[MediaLib] 暂停播放: {}", session_id);
        Ok(())
    }

    pub async fn resume_playback(&self, session_id: &str) -> Result<(), String> {
        let funcs = match self.functions.lock().unwrap().clone() {
            Some(f) => f,
            None => return Err("MediaLib 未初始化".to_string()),
        };

        let handles = self.player_handles.lock().unwrap();
        if let Some(PlayerHandleWrapper(player_handle)) = handles.get(session_id) {
            unsafe {
                if !(funcs.player_resume)(*player_handle) {
                    return Err("恢复播放失败".to_string());
                }
            }
        } else {
            return Err("未找到会话".to_string());
        }

        if let Some(session) = self.sessions.lock().unwrap().get_mut(session_id) {
            session.is_paused = false;
            session.status = "playing".to_string();
        }

        println!("[MediaLib] 恢复播放: {}", session_id);
        Ok(())
    }

    pub async fn get_session_info(&self, session_id: &str) -> Option<MediaLibSession> {
        self.sessions.lock().unwrap().get(session_id).cloned()
    }

    pub async fn get_active_sessions(&self) -> Vec<MediaLibSession> {
        self.sessions.lock().unwrap()
            .values()
            .filter(|s| s.is_playing)
            .cloned()
            .collect()
    }
}

impl Default for MediaLibManager {
    fn default() -> Self {
        Self::new()
    }
}

// Tauri 命令
#[tauri::command]
pub async fn medialib_initialize(
    state: tauri::State<'_, MediaLibManager>
) -> Result<(), String> {
    state.initialize()
}

#[tauri::command]
pub async fn medialib_start_playback(
    state: tauri::State<'_, MediaLibManager>,
    app_handle: AppHandle,
    session_id: String,
    url: String,
    enableHwAccel: bool,
) -> Result<String, String> {
    state.start_playback(&app_handle, session_id, url, enableHwAccel).await
}

#[tauri::command]
pub async fn medialib_stop_playback(
    state: tauri::State<'_, MediaLibManager>,
    session_id: String,
) -> Result<(), String> {
    state.stop_playback(&session_id).await
}

#[tauri::command]
pub async fn medialib_get_session_info(
    state: tauri::State<'_, MediaLibManager>,
    session_id: String,
) -> Result<Option<MediaLibSession>, String> {
    Ok(state.get_session_info(&session_id).await)
}

#[tauri::command]
pub async fn medialib_get_active_sessions(
    state: tauri::State<'_, MediaLibManager>,
) -> Result<Vec<MediaLibSession>, String> {
    Ok(state.get_active_sessions().await)
}

#[tauri::command]
pub async fn medialib_pause_playback(
    state: tauri::State<'_, MediaLibManager>,
    session_id: String,
) -> Result<(), String> {
    state.pause_playback(&session_id).await
}

#[tauri::command]
pub async fn medialib_resume_playback(
    state: tauri::State<'_, MediaLibManager>,
    session_id: String,
) -> Result<(), String> {
    state.resume_playback(&session_id).await
}
