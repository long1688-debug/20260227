//! 虚拟摄像头模块（共享内存 IPC + DirectShow）
//!
//! 采用 共享内存 + 事件 + 互斥锁 的经典 IPC 方案，
//! 将应用渲染的画面实时传递给一个注册为 DirectShow 设备的 DLL。
//!
//! 架构：
//! 应用进程 (Tauri)                    VCAM DLL (DirectShow Filter)
//! ┌─────────────────────────┐         ┌──────────────────────────┐
//! │ pushVideoFrame()        │         │  VCAM_x64.dll            │
//! │   ↓ 缩放到 1280x720     │  Shared │  (注册为系统摄像头设备)    │
//! │   ↓ 写入共享内存        │ ──Memory──→ │  读取共享内存帧数据       │
//! │   ↓ SetEvent 通知       │ ──Event───→ │  通过 DirectShow 输出     │
//! └─────────────────────────┘         └──────────────────────────┘

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::sync::Mutex;
use tauri::{AppHandle, Manager};

/// 虚拟摄像头配置
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VirtualCameraConfig {
    /// 虚拟摄像头名称（显示在会议软件中）
    pub signal_name: String,
    /// 输出分辨率
    pub resolution: String,
    /// 帧率
    pub fps: u32,
    /// 是否包含音频
    pub include_audio: bool,
    /// 窗口句柄（用于捕获特定窗口）
    #[serde(default)]
    pub hwnd: Option<isize>,
    /// 是否水平翻转画面
    #[serde(default)]
    pub flip_horizontal: bool,
}

impl Default for VirtualCameraConfig {
    fn default() -> Self {
        Self {
            signal_name: "实训教学系统".to_string(),
            resolution: "1280x720".to_string(),
            fps: 30,
            include_audio: true,
            hwnd: None,
            flip_horizontal: false,
        }
    }
}

/// 虚拟摄像头信息
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VirtualCameraInfo {
    pub signal_name: String,
    pub status: String,
    pub resolution: String,
    pub fps: u32,
    pub device_name: String,
    pub started_at: u64,
    pub is_native: bool,
}

/// 共享内存虚拟摄像头状态
#[cfg(windows)]
pub struct SharedMemoryVcam {
    pub h_map_file: winapi::um::winnt::HANDLE,
    pub h_event: winapi::um::winnt::HANDLE,
    pub h_mutex: winapi::um::winnt::HANDLE,
    pub p_data: *mut u8,
    pub enabled: bool,
}

#[cfg(windows)]
unsafe impl Send for SharedMemoryVcam {}
#[cfg(windows)]
unsafe impl Sync for SharedMemoryVcam {}

/// 虚拟摄像头状态管理
pub struct VirtualCameraState {
    pub active_cameras: Mutex<HashMap<String, VirtualCameraInfo>>,
    #[cfg(windows)]
    pub shared_memory_vcam: Mutex<Option<SharedMemoryVcam>>,
}

impl VirtualCameraState {
    pub fn new() -> Self {
        Self {
            active_cameras: Mutex::new(HashMap::new()),
            #[cfg(windows)]
            shared_memory_vcam: Mutex::new(None),
        }
    }

    pub async fn stop_all(&self) {
        #[cfg(windows)]
        {
            let mut vcam = self.shared_memory_vcam.lock().await;
            if let Some(shared) = vcam.take() {
                unsafe {
                    winapi::um::handleapi::CloseHandle(shared.h_map_file);
                    winapi::um::handleapi::CloseHandle(shared.h_event);
                    winapi::um::handleapi::CloseHandle(shared.h_mutex);
                }
            }
        }

        let mut cameras = self.active_cameras.lock().await;
        cameras.clear();

        println!("[VirtualCamera] 所有虚拟摄像头已停止");
    }
}

/// 共享内存帧结构
#[repr(C)]
struct VCFrame {
    format: u32,
    width: u32,
    height: u32,
    data: u32,
}

const VCAM_WIDTH: u32 = 1280;
const VCAM_HEIGHT: u32 = 720;
const VCAM_FRAME_SIZE: usize = std::mem::size_of::<VCFrame>() + (VCAM_WIDTH * VCAM_HEIGHT * 4) as usize;

/// 创建 FOURCC 码
fn make_fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
}

/// 初始化共享内存虚拟摄像头
#[cfg(windows)]
fn init_shared_memory_vcam() -> Result<SharedMemoryVcam, String> {
    use std::ffi::CString;
    use winapi::um::{
        handleapi::INVALID_HANDLE_VALUE,
        memoryapi::{MapViewOfFile, UnmapViewOfFile},
        winbase::CreateFileMappingA,
        synchapi::{CreateMutexA, CreateEventA},
    };
    const PAGE_READWRITE: u32 = 0x04;
    const FILE_MAP_ALL_ACCESS: u32 = 0xF001F;

    unsafe {
        let name = CString::new("Mineway_Virtual_Camera").unwrap();
        let event_name = CString::new("Mineway_Virtual_Camera.mutex.wait").unwrap();
        let mutex_name = CString::new("Mineway_Virtual_Camera.mutex").unwrap();

        // 1. 创建共享内存
        let h_map_file = CreateFileMappingA(
            INVALID_HANDLE_VALUE,
            std::ptr::null_mut(),
            PAGE_READWRITE,
            0,
            VCAM_FRAME_SIZE as u32,
            name.as_ptr(),
        );

        if h_map_file.is_null() {
            return Err("创建共享内存失败".to_string());
        }

        // 2. 映射到进程地址空间
        let p_data = MapViewOfFile(
            h_map_file,
            FILE_MAP_ALL_ACCESS,
            0,
            0,
            VCAM_FRAME_SIZE,
        ) as *mut u8;

        if p_data.is_null() {
            winapi::um::handleapi::CloseHandle(h_map_file);
            return Err("映射共享内存失败".to_string());
        }

        // 3. 创建事件对象
        let h_event = CreateEventA(
            std::ptr::null_mut(),
            0, // 自动重置
            0, // 初始无信号
            event_name.as_ptr(),
        );

        if h_event.is_null() {
            UnmapViewOfFile(p_data as *mut _);
            winapi::um::handleapi::CloseHandle(h_map_file);
            return Err("创建事件失败".to_string());
        }

        // 4. 创建互斥锁
        let h_mutex = CreateMutexA(
            std::ptr::null_mut(),
            0,
            mutex_name.as_ptr(),
        );

        if h_mutex.is_null() {
            winapi::um::handleapi::CloseHandle(h_event);
            UnmapViewOfFile(p_data as *mut _);
            winapi::um::handleapi::CloseHandle(h_map_file);
            return Err("创建互斥锁失败".to_string());
        }

        // 初始化帧头
        let frame = p_data as *mut VCFrame;
        (*frame).format = make_fourcc(b'R', b'G', b'B', b'4');
        (*frame).width = VCAM_WIDTH;
        (*frame).height = VCAM_HEIGHT;
        (*frame).data = std::mem::size_of::<VCFrame>() as u32;

        Ok(SharedMemoryVcam {
            h_map_file,
            h_event,
            h_mutex,
            p_data,
            enabled: true,
        })
    }
}

#[cfg(not(windows))]
fn init_shared_memory_vcam() -> Result<SharedMemoryVcam, String> {
    Err("非 Windows 平台不支持虚拟摄像头")
}

/// 推送视频帧到共享内存
#[cfg(windows)]
pub fn push_video_frame_to_vcam(
    vcam: &SharedMemoryVcam,
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    flip_horizontal: bool,
) -> Result<(), String> {
    use winapi::um::{
        synchapi::{WaitForSingleObject, ReleaseMutex, SetEvent},
        winbase::WAIT_OBJECT_0,
    };

    unsafe {
        // 1. 等待互斥锁（最多 500ms）
        let wait_result = WaitForSingleObject(vcam.h_mutex, 500);
        if wait_result != WAIT_OBJECT_0 {
            return Err("获取互斥锁超时".to_string());
        }

        // 2. 获取帧数据起始地址
        let frame_data_start = std::mem::size_of::<VCFrame>();
        let dst_buffer = std::slice::from_raw_parts_mut(
            vcam.p_data.add(frame_data_start),
            (VCAM_WIDTH * VCAM_HEIGHT * 4) as usize,
        );

        // 3. 缩放和翻转处理
        if width == VCAM_WIDTH && height == VCAM_HEIGHT && stride == (VCAM_WIDTH * 4) as usize {
            dst_buffer.copy_from_slice(&data[..data.len().min(dst_buffer.len())]);
        } else {
            resize_and_copy_frame(
                dst_buffer,
                data,
                width as usize,
                height as usize,
                stride,
                VCAM_WIDTH as usize,
                VCAM_HEIGHT as usize,
                flip_horizontal,
            );
        }

        // 4. 释放互斥锁
        ReleaseMutex(vcam.h_mutex);

        // 5. 设置事件通知（新帧就绪）
        SetEvent(vcam.h_event);

        Ok(())
    }
}

/// 缩放并复制帧数据
fn resize_and_copy_frame(
    dst: &mut [u8],
    src: &[u8],
    src_width: usize,
    src_height: usize,
    src_stride: usize,
    dst_width: usize,
    dst_height: usize,
    flip_horizontal: bool,
) {
    let src_bytes_per_pixel = 4;
    let dst_stride = dst_width * src_bytes_per_pixel;

    for y in 0..dst_height {
        let src_y = ((y as f64 / dst_height as f64) * src_height as f64) as usize;
        let src_row_start = src_y * src_stride;

        for x in 0..dst_width {
            let src_x = if flip_horizontal {
                dst_width - 1 - x
            } else {
                x
            };
            let src_x_scaled = ((src_x as f64 / dst_width as f64) * src_width as f64) as usize;

            let dst_idx = y * dst_stride + x * src_bytes_per_pixel;
            let src_idx = src_row_start + src_x_scaled * src_bytes_per_pixel;

            if dst_idx + 3 < dst.len() && src_idx + 3 < src.len() {
                // RGBA 转 BGRA（DirectShow 期望 BGRA 格式）
                dst[dst_idx] = src[src_idx + 2];     // B
                dst[dst_idx + 1] = src[src_idx + 1]; // G
                dst[dst_idx + 2] = src[src_idx];     // R
                dst[dst_idx + 3] = src[src_idx + 3]; // A
            }
        }
    }
}

#[cfg(not(windows))]
pub fn push_video_frame_to_vcam(
    _vcam: &SharedMemoryVcam,
    _data: &[u8],
    _width: u32,
    _height: u32,
    _stride: usize,
    _flip_horizontal: bool,
) -> Result<(), String> {
    Err("非 Windows 平台不支持虚拟摄像头")
}

/// VCAM DLL 注册表 CLSID（注册后固定）
#[cfg(windows)]
const VCAM_CLSID: &str = "{2618CC73-077A-44B3-AA39-331D4F3BB814}";

/// 修改 VCAM 注册表显示名称
#[cfg(windows)]
fn update_vcam_registry_name(name: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use winapi::um::winreg::{
        RegOpenKeyExW, RegSetValueExW, RegCloseKey,
        HKEY_CLASSES_ROOT,
    };
    use winapi::um::winnt::KEY_WRITE;
    const REG_SZ: u32 = 1;

    unsafe {
        let clsid_path_str = format!("CLSID\\{}", VCAM_CLSID);
        let clsid_path: Vec<u16> = OsStr::new(&clsid_path_str)
            .encode_wide()
            .chain(Some(0))
            .collect();

        let name_wide: Vec<u16> = OsStr::new(name)
            .encode_wide()
            .chain(Some(0))
            .collect();

        let mut hkey = std::ptr::null_mut();
        let result = RegOpenKeyExW(
            HKEY_CLASSES_ROOT,
            clsid_path.as_ptr(),
            0,
            KEY_WRITE,
            &mut hkey,
        );

        if result != 0 {
            return Err(format!("打开注册表项失败，错误码: {}", result));
        }

        let result = RegSetValueExW(
            hkey,
            std::ptr::null(),
            0,
            REG_SZ,
            name_wide.as_ptr() as *const u8,
            ((name_wide.len() - 1) * 2) as u32,
        );

        RegCloseKey(hkey);

        if result != 0 {
            return Err(format!("设置注册表值失败，错误码: {}", result));
        }

        println!("[VirtualCamera] 注册表名称已更新为: {}", name);
        Ok(())
    }
}

/// 启动虚拟摄像头
#[tauri::command]
pub async fn start_virtual_camera(
    app: AppHandle,
    config: VirtualCameraConfig,
) -> Result<VirtualCameraInfo, String> {
    let state = app.state::<VirtualCameraState>();

    {
        let cameras = state.active_cameras.lock().await;
        if cameras.contains_key(&config.signal_name) {
            return Ok(cameras.get(&config.signal_name).unwrap().clone());
        }
    }

    println!(
        "[VirtualCamera] 启动虚拟摄像头: {} @ {}fps, flip={}",
        config.signal_name, config.fps, config.flip_horizontal
    );

    // 更新 VCAM 注册表名称为用户配置的名称
    #[cfg(windows)]
    {
        if let Err(e) = update_vcam_registry_name(&config.signal_name) {
            eprintln!("[VirtualCamera] 更新注册表名称失败: {}", e);
            // 不阻断启动，继续执行
        }
    }

    #[cfg(windows)]
    let vcam = init_shared_memory_vcam()?;

    #[cfg(not(windows))]
    return Err("非 Windows 平台不支持虚拟摄像头".to_string());

    #[cfg(windows)]
    {
        let mut shared_vcam = state.shared_memory_vcam.lock().await;
        *shared_vcam = Some(vcam);
    }

    let device_name = format!("{} (Virtual Camera)", config.signal_name);
    let camera_info = VirtualCameraInfo {
        signal_name: config.signal_name.clone(),
        status: "running".to_string(),
        resolution: format!("{}x{}", VCAM_WIDTH, VCAM_HEIGHT),
        fps: config.fps,
        device_name,
        started_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        is_native: true,
    };

    {
        let mut cameras = state.active_cameras.lock().await;
        cameras.insert(config.signal_name.clone(), camera_info.clone());
    }

    println!("[VirtualCamera] 共享内存虚拟摄像头已启动: {}", config.signal_name);

    Ok(camera_info)
}

/// 停止虚拟摄像头
#[tauri::command]
pub async fn stop_virtual_camera(
    app: AppHandle,
    signal_name: String,
) -> Result<bool, String> {
    let state = app.state::<VirtualCameraState>();

    #[cfg(windows)]
    {
        let mut vcam = state.shared_memory_vcam.lock().await;
        if let Some(shared) = vcam.take() {
            unsafe {
                winapi::um::handleapi::CloseHandle(shared.h_map_file);
                winapi::um::handleapi::CloseHandle(shared.h_event);
                winapi::um::handleapi::CloseHandle(shared.h_mutex);
            }
        }
    }

    {
        let mut cameras = state.active_cameras.lock().await;
        cameras.remove(&signal_name);
    }

    println!("[VirtualCamera] 虚拟摄像头已停止: {}", signal_name);

    Ok(true)
}

/// 获取虚拟摄像头状态
#[tauri::command]
pub async fn get_virtual_camera_status(
    app: AppHandle,
    signal_name: String,
) -> Result<Option<VirtualCameraInfo>, String> {
    let state = app.state::<VirtualCameraState>();
    let cameras = state.active_cameras.lock().await;

    Ok(cameras.get(&signal_name).cloned())
}

/// 获取所有虚拟摄像头
#[tauri::command]
pub async fn get_all_virtual_cameras(
    app: AppHandle,
) -> Result<Vec<VirtualCameraInfo>, String> {
    let state = app.state::<VirtualCameraState>();
    let cameras = state.active_cameras.lock().await;

    Ok(cameras.values().cloned().collect())
}

/// 检查虚拟摄像头驱动状态
#[tauri::command]
pub async fn check_virtual_camera_driver() -> Result<HashMap<String, bool>, String> {
    let mut drivers = HashMap::new();
    drivers.insert("shared_memory_vcam".to_string(), cfg!(windows));
    drivers.insert("directshow_available".to_string(), cfg!(windows));
    Ok(drivers)
}

/// 推送视频帧到虚拟摄像头
#[tauri::command]
pub async fn push_virtual_camera_frame(
    app: AppHandle,
    signal_name: String,
    frame_data: Vec<u8>,
    width: u32,
    height: u32,
    stride: usize,
    flip_horizontal: bool,
) -> Result<bool, String> {
    let _ = &signal_name;
    let state = app.state::<VirtualCameraState>();

    #[cfg(windows)]
    {
        let vcam = state.shared_memory_vcam.lock().await;
        if let Some(shared) = vcam.as_ref() {
            if shared.enabled {
                push_video_frame_to_vcam(shared, &frame_data, width, height, stride, flip_horizontal)?;
                return Ok(true);
            } else {
                return Err("虚拟摄像头未启用".to_string());
            }
        } else {
            return Err("虚拟摄像头未初始化".to_string());
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (app, signal_name, frame_data, width, height, stride, flip_horizontal);
        Err("非 Windows 平台不支持虚拟摄像头")
    }
}
