use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter};
use serde::{Deserialize, Serialize};
use std::ffi::{CString, CStr, c_void};
use std::ptr;

#[repr(C)]
pub struct MediaLibHandle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct PlayerOutputContext {
    pub fn_video_display: Option<unsafe extern "C" fn(*const u8, i32, i32, i32, *mut c_void)>,
    pub fn_audio_output: Option<unsafe extern "C" fn(*const u8, usize, i32, i32, *mut c_void)>,
    pub fn_event_notify: Option<unsafe extern "C" fn(i32, *const u8, usize, *mut c_void)>,
    pub userdata: *mut c_void,
}

// 函数指针类型
type MCXInitialize = unsafe extern "C" fn(*mut c_void);
type MCXUninitialize = unsafe extern "C" fn();
type MCXPlayerCreate = unsafe extern "C" fn(*const PlayerOutputContext) -> *mut MediaLibHandle;
type MCXPlayerOpenFile = unsafe extern "C" fn(*mut MediaLibHandle, *const u16) -> bool;
type MCXPlayerClose = unsafe extern "C" fn(*mut MediaLibHandle) -> bool;
type MCXPlayerDestroy = unsafe extern "C" fn(*mut MediaLibHandle);
type MCXPlayerSetProperty = unsafe extern "C" fn(*mut MediaLibHandle, *const u16, *const u16);
type MCXPlayerFlush = unsafe extern "C" fn(*mut MediaLibHandle);

struct MediaLibFunctions {
    initialize: MCXInitialize,
    uninitialize: MCXUninitialize,
    player_create: MCXPlayerCreate,
    player_open_file: MCXPlayerOpenFile,
    player_close: MCXPlayerClose,
    player_destroy: MCXPlayerDestroy,
    player_set_property: MCXPlayerSetProperty,
    player_flush: MCXPlayerFlush,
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
            return Ok(());
        }

        unsafe {
            // 动态加载 MediaCoreX.dll
            let dll_path = "MediaCoreX.dll";
            let hmodule = winapi::um::libloaderapi::LoadLibraryA(dll_path.as_ptr() as *const i8);
            if hmodule.is_null() {
                return Err(format!("无法加载 MediaCoreX.dll"));
            }

            // 获取函数地址（使用别名）
            let get_func = |name: &str| -> *mut c_void {
                winapi::um::libloaderapi::GetProcAddress(hmodule, name.as_ptr() as *const i8)
            };

            let initialize = std::mem::transmute(get_func("Func_e225f1d9")); // MCX_Initialize
            let uninitialize = std::mem::transmute(get_func("Func_42e23edc")); // MCX_Uninitialize
            let player_create = std::mem::transmute(get_func("Func_c02a2bc7")); // MCX_Player_Create
            let player_open_file = std::mem::transmute(get_func("Func_ed57df05"));
            let player_close = std::mem::transmute(get_func("Func_bffe29a9"));
            let player_destroy = std::mem::transmute(get_func("Func_f51e8cbd"));
            let player_set_property = std::mem::transmute(get_func("Func_52203d84"));
            let player_flush = std::mem::transmute(get_func("Func_6a0147b6"));

            if player_create.is_null() || player_open_file.is_null() {
                return Err("无法获取 MediaLib 函数地址".to_string());
            }

            let funcs = MediaLibFunctions {
                initialize,
                uninitialize,
                player_create,
                player_open_file,
                player_close,
                player_destroy,
                player_set_property,
                player_flush,
            };

            *self.functions.lock().unwrap() = Some(funcs);

            // 调用初始化
            (funcs.initialize)(ptr::null_mut());

            *initialized = true;
            println!("[MediaLib] 初始化成功");
            Ok(())
        }
    }

    // 视频显示回调
    unsafe extern "C" fn video_display_callback(
        data: *const u8,
        width: i32,
        height: i32,
        stride: i32,
        userdata: *mut c_void,
    ) {
        if !userdata.is_null() && !data.is_null() {
            let app_handle = &*(userdata as *const AppHandle);
            let _ = app_handle.emit::<serde_json::Value>("medialib-frame", serde_json::json!({
                "width": width,
                "height": height,
                "stride": stride,
                "data_len": (stride * height) as usize
            }));
        }
    }

    // 音频输出回调
    unsafe extern "C" fn audio_output_callback(
        _data: *const u8,
        _bytes: usize,
        _channels: i32,
        _sample_rate: i32,
        _userdata: *mut c_void,
    ) {
        // 暂时不处理音频
    }

    // 事件通知回调
    unsafe extern "C" fn event_notify_callback(
        _ev: i32,
        _data: *const u8,
        _len: usize,
        _userdata: *mut c_void,
    ) {
        // 暂时不处理事件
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
        let app_handle_ptr = Box::into_raw(app_handle_box) as *mut c_void;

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

            // 设置属性
            let ignore_audio_key: Vec<u16> = "ignore_audio\0".encode_utf16().collect();
            let ignore_audio_val: Vec<u16> = "true\0".encode_utf16().collect();
            (funcs.player_set_property)(player_handle, ignore_audio_key.as_ptr(), ignore_audio_val.as_ptr());

            if enable_hw_accel {
                let hw_codec_key: Vec<u16> = "hw_codec\0".encode_utf16().collect();
                let hw_codec_val: Vec<u16> = "auto\0".encode_utf16().collect();
                (funcs.player_set_property)(player_handle, hw_codec_key.as_ptr(), hw_codec_val.as_ptr());
            }

            let analyze_key: Vec<u16> = "analyze\0".encode_utf16().collect();
            let analyze_val: Vec<u16> = "500\0".encode_utf16().collect();
            (funcs.player_set_property)(player_handle, analyze_key.as_ptr(), analyze_val.as_ptr());

            // 打开文件
            let url_wide: Vec<u16> = format!("{}\0", url).encode_utf16().collect();
            if !(funcs.player_open_file)(player_handle, url_wide.as_ptr()) {
                (funcs.player_destroy)(player_handle);
                return Err("打开 RTSP 流失败".to_string());
            }

            // 刷新播放器
            std::thread::sleep(std::time::Duration::from_millis(2000));
            (funcs.player_flush)(player_handle);

            // 保存会话信息
            let session = MediaLibSession {
                session_id: session_id.clone(),
                url: url.clone(),
                is_playing: true,
                stream_info: Some(StreamInfo {
                    codec: "unknown".to_string(),
                    width: 0,
                    height: 0,
                    framerate: 0.0,
                    bitrate: 0,
                }),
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
        let funcs = self.functions.lock().unwrap().clone().ok_or("MediaLib 未初始化")?;
        let mut handles = self.player_handles.lock().unwrap();

        if let Some(PlayerHandleWrapper(player_handle)) = handles.remove(session_id) {
            unsafe {
                (funcs.player_close)(player_handle);
                (funcs.player_destroy)(player_handle);
            }
        }

        if let Some(session) = self.sessions.lock().unwrap().get_mut(session_id) {
            session.is_playing = false;
            session.status = "stopped".to_string();
        }

        println!("[MediaLib] 停止播放: {}", session_id);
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
    enable_hw_accel: bool,
) -> Result<String, String> {
    state.start_playback(&app_handle, session_id, url, enable_hw_accel).await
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
