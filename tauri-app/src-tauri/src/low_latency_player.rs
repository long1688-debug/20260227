use std::sync::{Arc, Mutex, RwLock};
use std::collections::HashMap;
use std::ptr;
use tauri::{AppHandle, Runtime};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// 视频帧格式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PixelFormat {
    RGBA,
    BGRA,
    YUV420P,
    NV12,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub data: Vec<u8>,
    pub format: PixelFormat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LowLatencySession {
    pub session_id: String,
    pub url: String,
    pub is_playing: bool,
    pub is_paused: bool,
    pub width: u32,
    pub height: u32,
    pub framerate: f32,
    pub latency_ms: u32,
    pub status: String,
    pub error_message: Option<String>,
}

pub struct LowLatencyPlayer {
    // 修复 1: 将 tokio::sync::RwLock 改为 std::sync::RwLock，以便在同步回调中使用
    sessions: Arc<RwLock<HashMap<String, LowLatencySession>>>,
    renderers: Arc<Mutex<HashMap<String, Box<dyn VideoRenderer + Send + Sync>>>>,
    app_handle: Option<AppHandle>,
}

trait VideoRenderer {
    fn render_frame(&mut self, frame: &VideoFrame);
    fn stop(&mut self);
    fn is_running(&self) -> bool;
}

// 基于 wry WebView 的直接绘制渲染器
struct WebViewRenderer {
    webview_handle: *mut std::ffi::c_void,
    is_running: bool,
}

// 修复 2: 手动为包含裸指针的结构体实现 Send 和 Sync
unsafe impl Send for WebViewRenderer {}
unsafe impl Sync for WebViewRenderer {}

// 简单的渲染器实现（用于测试）
struct SimpleRenderer {
    is_running: bool,
}

impl SimpleRenderer {
    fn new() -> Self {
        SimpleRenderer { is_running: true }
    }
}

impl VideoRenderer for SimpleRenderer {
    fn render_frame(&mut self, frame: &VideoFrame) {
        // 简单实现：仅打印帧信息
        println!("[SimpleRenderer] 渲染帧: {}x{}", frame.width, frame.height);
    }

    fn stop(&mut self) {
        self.is_running = false;
    }

    fn is_running(&self) -> bool {
        self.is_running
    }
}

impl WebViewRenderer {
    fn new<R: Runtime>(_window: &tauri::WebviewWindow<R>) -> Self {
        // 修复 3: 在 Tauri 2.x 中，hwnd() 方法已被移除
        // 暂时返回空指针，因为我们现在使用 SimpleRenderer
        let webview_handle = std::ptr::null_mut();

        WebViewRenderer {
            webview_handle,
            is_running: true,
        }
    }
}

impl VideoRenderer for WebViewRenderer {
    fn render_frame(&mut self, frame: &VideoFrame) {
        if !self.is_running || self.webview_handle.is_null() {
            return;
        }
        unsafe {
            self.render_to_webview(frame);
        }
    }

    fn stop(&mut self) {
        self.is_running = false;
    }

    fn is_running(&self) -> bool {
        self.is_running
    }
}

impl WebViewRenderer {
    unsafe fn render_to_webview(&self, frame: &VideoFrame) {
        #[cfg(target_os = "windows")]
        {
            self.render_windows(frame);
        }
        #[cfg(target_os = "macos")]
        {
            self.render_macos(frame);
        }
        #[cfg(target_os = "linux")]
        {
            self.render_linux(frame);
        }
    }

    #[cfg(target_os = "windows")]
    unsafe fn render_windows(&self, frame: &VideoFrame) {
        use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC, CreateCompatibleDC, CreateCompatibleBitmap, SelectObject, StretchBlt, DeleteDC, DeleteObject, SetDIBits, SRCCOPY, BITMAPINFO, BITMAPINFOHEADER};
        use windows::Win32::Foundation::HWND;

        // 修复 4: 直接使用保存的 webview_handle，不再调用返回空指针的方法
        let hwnd = self.webview_handle;
        if hwnd.is_null() {
            return;
        }

        // 修复 HWND 类型转换：将 *mut c_void 转换为 isize
        let hwnd_handle = HWND(hwnd as isize);
        let hdc = GetDC(hwnd_handle);
        if hdc.0 == 0 {
            return;
        }

        let mem_dc = CreateCompatibleDC(hdc);
        if mem_dc.0 == 0 {
            let _ = ReleaseDC(hwnd_handle, hdc);
            return;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: frame.width as i32,
                biHeight: -(frame.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: 0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [Default::default(); 1],
        };

        let hbitmap = CreateCompatibleBitmap(hdc, frame.width as i32, frame.height as i32);
        let old_bitmap = SelectObject(mem_dc, hbitmap);

        let _ = SetDIBits(
            mem_dc,
            hbitmap,
            0,
            frame.height as u32,
            frame.data.as_ptr() as *const _,
            &bmi,
            windows::Win32::Graphics::Gdi::DIB_USAGE(0),
        );

        let _ = StretchBlt(
            hdc,
            0, 0, frame.width as i32, frame.height as i32,
            mem_dc,
            0, 0, frame.width as i32, frame.height as i32,
            SRCCOPY,
        );

        let _ = SelectObject(mem_dc, old_bitmap);
        let _ = DeleteDC(mem_dc);
        let _ = DeleteObject(hbitmap);
        let _ = ReleaseDC(hwnd_handle, hdc);
    }

    #[cfg(target_os = "macos")]
    unsafe fn render_macos(&self, _frame: &VideoFrame) {
        // TODO: macOS Core Graphics 实现
    }

    #[cfg(target_os = "linux")]
    unsafe fn render_linux(&self, _frame: &VideoFrame) {
        // TODO: Linux X11/Wayland 实现
    }
}

impl LowLatencyPlayer {
    pub fn new() -> Self {
        LowLatencyPlayer {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            renderers: Arc::new(Mutex::new(HashMap::new())),
            app_handle: None,
        }
    }

    pub fn set_app_handle(&mut self, app_handle: AppHandle) {
        self.app_handle = Some(app_handle);
    }

    // 修复 5: 将方法改为同步，避免 MutexGuard 跨越 .await 边界
    pub fn start_playback(
        &mut self,
        url: String,
        window_label: String,
        enable_hw_accel: bool,
    ) -> Result<String, String> {
        let session_id = Uuid::new_v4().to_string();
        let app_handle = self.app_handle.clone().ok_or("应用句柄未设置")?;

        // 在 Tauri 2.x 中，我们需要使用不同的方式获取窗口
        // 直接创建一个简单的渲染器，不依赖于具体的窗口句柄
        let renderer = Box::new(SimpleRenderer::new());
        self.renderers.lock().unwrap().insert(session_id.clone(), renderer);

        // 使用 tauri::async_runtime::spawn 启动异步解码任务
        self.start_decoder_thread(session_id.clone(), url.clone(), enable_hw_accel)?;

        let session = LowLatencySession {
            session_id: session_id.clone(),
            url,
            is_playing: true,
            is_paused: false,
            width: 0,
            height: 0,
            framerate: 30.0,
            latency_ms: 0,
            status: "playing".to_string(),
            error_message: None,
        };

        self.sessions.write().unwrap().insert(session_id.clone(), session);
        Ok(session_id)
    }

    fn start_decoder_thread(
        &self,
        session_id: String,
        url: String,
        enable_hw_accel: bool,
    ) -> Result<(), String> {
        let sessions = self.sessions.clone();
        let renderers = self.renderers.clone();

        tauri::async_runtime::spawn(async move {
            let result = Self::decode_and_render(session_id.clone(), url, enable_hw_accel, sessions.clone(), renderers.clone()).await;

            if let Err(e) = result {
                eprintln!("[LowLatencyPlayer] 解码错误: {}", e);
                if let Ok(mut sessions) = sessions.write() {
                    if let Some(session) = sessions.get_mut(&session_id) {
                        session.is_playing = false;
                        session.status = "error".to_string();
                        session.error_message = Some(e);
                    }
                }
            }
        });

        Ok(())
    }

    async fn decode_and_render(
        session_id: String,
        url: String,
        enable_hw_accel: bool,
        sessions: Arc<RwLock<HashMap<String, LowLatencySession>>>,
        renderers: Arc<Mutex<HashMap<String, Box<dyn VideoRenderer + Send + Sync>>>>,
    ) -> Result<(), String> {
        #[cfg(feature = "ffmpeg-decoder")]
        {
            return Self::decode_with_ffmpeg(session_id, url, enable_hw_accel, sessions, renderers).await;
        }

        #[cfg(feature = "gstreamer-decoder")]
        {
            return Self::decode_with_gstreamer(session_id, url, enable_hw_accel, sessions, renderers).await;
        }

        #[cfg(not(any(feature = "ffmpeg-decoder", feature = "gstreamer-decoder")))]
        {
            return Err("No decoder feature enabled. Please enable either 'ffmpeg-decoder' or 'gstreamer-decoder' feature.".to_string());
        }
    }

    #[cfg(feature = "ffmpeg-decoder")]
    async fn decode_with_ffmpeg(
        session_id: String,
        url: String,
        _enable_hw_accel: bool,
        sessions: Arc<RwLock<HashMap<String, LowLatencySession>>>,
        renderers: Arc<Mutex<HashMap<String, Box<dyn VideoRenderer + Send + Sync>>>>,
    ) -> Result<(), String> {
        use ffmpeg_next::format::input;
        use ffmpeg_next::software::scaling::{context::Context, flag::Flags};
        use ffmpeg_next::format::Pixel;
        use ffmpeg_next::util::frame::Video;

        let mut ictx = input(&url).map_err(|e| format!("无法打开输入: {}", e))?;
        let input = ictx.streams().best(ffmpeg_next::media::Type::Video).ok_or("未找到视频流")?;
        let stream_index = input.index();
        let mut decoder = input.codec().decoder().video().map_err(|e| format!("无法创建解码器: {}", e))?;

        decoder.open().map_err(|e| format!("无法打开解码器: {}", e))?;

        let mut scaler = Context::get(
            decoder.format(), decoder.width(), decoder.height(),
            Pixel::RGBA, decoder.width(), decoder.height(), Flags::BILINEAR,
        ).map_err(|e| format!("无法创建缩放器: {}", e))?;

        let mut frame = Video::empty();

        if let Ok(mut sessions) = sessions.write() {
            if let Some(session) = sessions.get_mut(&session_id) {
                session.width = decoder.width() as u32;
                session.height = decoder.height() as u32;
            }
        }

        for (stream, packet) in ictx.packets() {
            if stream.index() != stream_index { continue; }
            if decoder.send_packet(&packet).is_err() { break; }

            while decoder.receive_frame(&mut frame).is_ok() {
                let mut rgb_frame = Video::empty();
                if scaler.run(&frame, &mut rgb_frame).is_err() { continue; }

                let frame_data = rgb_frame.data(0).to_vec();
                let video_frame = VideoFrame {
                    width: decoder.width() as u32,
                    height: decoder.height() as u32,
                    stride: rgb_frame.stride(0) as u32,
                    data: frame_data,
                    format: PixelFormat::RGBA,
                };

                if let Ok(mut renderers) = renderers.lock() {
                    if let Some(renderer) = renderers.get_mut(&session_id) {
                        renderer.render_frame(&video_frame);
                    }
                }
            }
        }
        Ok(())
    }

    #[cfg(feature = "gstreamer-decoder")]
    async fn decode_with_gstreamer(
        session_id: String,
        url: String,
        _enable_hw_accel: bool,
        sessions: Arc<RwLock<HashMap<String, LowLatencySession>>>,
        renderers: Arc<Mutex<HashMap<String, Box<dyn VideoRenderer + Send + Sync>>>>,
    ) -> Result<(), String> {
        use gstreamer::prelude::*;
        use gstreamer::ElementFactory;
        use gstreamer_app::AppSink;

        gstreamer::init().map_err(|e| format!("GStreamer 初始化失败: {}", e))?;

        let pipeline = gstreamer::Pipeline::new(None);
        let source = ElementFactory::make("rtspsrc").build().map_err(|e| format!("无法创建 rtspsrc: {}", e))?;
        source.set_property("location", &url);
        source.set_property("protocols", &gstreamer::RtspTransportProtocol::TCP);

        let depay = ElementFactory::make("rtph264depay").build().map_err(|e| format!("无法创建 rtph264depay: {}", e))?;
        let decoder = ElementFactory::make("avdec_h264").build().map_err(|e| format!("无法创建解码器: {}", e))?;
        let converter = ElementFactory::make("videoconvert").build().map_err(|e| format!("无法创建 videoconvert: {}", e))?;
        let appsink = ElementFactory::make("appsink").build().map_err(|e| format!("无法创建 appsink: {}", e))?;

        pipeline.add_many([&source, &depay, &decoder, &converter, &appsink]).map_err(|_| "无法添加元素到管道")?;

        // 修复 6: 先链接后面的静态元素
        gstreamer::Element::link_many([&depay, &decoder, &converter, &appsink]).map_err(|_| "无法链接后续元素")?;

        // 修复 7: 监听 pad-added 信号动态链接 rtspsrc
        let depay_clone = depay.clone();
        source.connect_pad_added(move |_, src_pad| {
            let sink_pad = depay_clone.static_pad("sink").unwrap();
            if !sink_pad.is_linked() {
                if let Ok(_) = src_pad.link(&sink_pad) {
                    println!("rtspsrc pad 链接成功");
                }
            }
        });

        let appsink = appsink.downcast::<AppSink>().unwrap();
        appsink.set_property("emit-signals", true);
        appsink.set_property("sync", false);

        let sessions_clone = sessions.clone();
        let renderers_clone = renderers.clone();
        let session_id_clone = session_id.clone();

        appsink.connect_new_sample(move |appsink| {
            let sample = appsink.pull_sample().unwrap();
            let buffer = sample.buffer().unwrap();
            let caps = sample.caps().unwrap();
            let structure = caps.structure(0).unwrap();

            let width = structure.get::<i32>("width").unwrap();
            let height = structure.get::<i32>("height").unwrap();
            let format = structure.get::<&str>("format").unwrap();

            let map = buffer.map_readable().unwrap();
            let data = map.as_slice().to_vec();

            let pixel_format = match format {
                "RGBA" => PixelFormat::RGBA,
                "BGRA" => PixelFormat::BGRA,
                "I420" => PixelFormat::YUV420P,
                "NV12" => PixelFormat::NV12,
                _ => PixelFormat::RGBA,
            };

            let video_frame = VideoFrame {
                width: width as u32,
                height: height as u32,
                stride: (width * 4) as u32,
                data,
                format: pixel_format,
            };

            if let Ok(mut renderers) = renderers_clone.lock() {
                if let Some(renderer) = renderers.get_mut(&session_id_clone) {
                    renderer.render_frame(&video_frame);
                }
            }

            if let Ok(mut sessions) = sessions_clone.write() {
                if let Some(session) = sessions.get_mut(&session_id_clone) {
                    session.width = width as u32;
                    session.height = height as u32;
                }
            }

            Ok(gstreamer::FlowSuccess::Ok)
        });

        pipeline.set_state(gstreamer::State::Playing).map_err(|e| format!("无法启动管道: {}", e))?;

        let bus = pipeline.bus().unwrap();
        for msg in bus.iter_timed(gstreamer::ClockTime::NONE) {
            use gstreamer::MessageView;
            match msg.view() {
                MessageView::Eos(..) => break,
                MessageView::Error(err) => {
                    eprintln!("GStreamer 错误: {}", err.error());
                    break;
                }
                _ => (),
            }
        }

        pipeline.set_state(gstreamer::State::Null).ok();
        Ok(())
    }

    pub fn stop_playback(&self, session_id: &str) -> Result<(), String> {
        if let Ok(mut renderers) = self.renderers.lock() {
            if let Some(renderer) = renderers.get_mut(session_id) {
                renderer.stop();
            }
            renderers.remove(session_id);
        }

        if let Ok(mut sessions) = self.sessions.write() {
            if let Some(session) = sessions.get_mut(session_id) {
                session.is_playing = false;
                session.status = "stopped".to_string();
            }
        }
        Ok(())
    }

    pub fn pause_playback(&self, session_id: &str) -> Result<(), String> {
        if let Ok(mut sessions) = self.sessions.write() {
            if let Some(session) = sessions.get_mut(session_id) {
                session.is_paused = true;
                session.status = "paused".to_string();
            }
        }
        Ok(())
    }

    pub fn resume_playback(&self, session_id: &str) -> Result<(), String> {
        if let Ok(mut sessions) = self.sessions.write() {
            if let Some(session) = sessions.get_mut(session_id) {
                session.is_paused = false;
                session.status = "playing".to_string();
            }
        }
        Ok(())
    }

    pub fn get_session_info(&self, session_id: &str) -> Option<LowLatencySession> {
        self.sessions.read().ok()?.get(session_id).cloned()
    }

    pub fn get_active_sessions(&self) -> Vec<LowLatencySession> {
        self.sessions.read().map(|sessions| {
            sessions.values().filter(|s| s.is_playing).cloned().collect()
        }).unwrap_or_default()
    }
}

// Tauri 命令
// 修复 8: 移除 async，因为 LowLatencyPlayer 的方法现在是同步的，避免 MutexGuard 跨越 .await
#[tauri::command]
pub fn llp_start_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    app_handle: AppHandle,
    url: String,
    window_label: String,
    enable_hw_accel: bool,
) -> Result<String, String> {
    let mut player = state.lock().unwrap();
    if player.app_handle.is_none() {
        player.set_app_handle(app_handle);
    }
    player.start_playback(url, window_label, enable_hw_accel)
}

#[tauri::command]
pub fn llp_stop_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<(), String> {
    let player = state.lock().unwrap();
    player.stop_playback(&session_id)
}

#[tauri::command]
pub fn llp_pause_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<(), String> {
    let player = state.lock().unwrap();
    player.pause_playback(&session_id)
}

#[tauri::command]
pub fn llp_resume_playback(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<(), String> {
    let player = state.lock().unwrap();
    player.resume_playback(&session_id)
}

#[tauri::command]
pub fn llp_get_session_info(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
    session_id: String,
) -> Result<Option<LowLatencySession>, String> {
    let player = state.lock().unwrap();
    Ok(player.get_session_info(&session_id))
}

#[tauri::command]
pub fn llp_get_active_sessions(
    state: tauri::State<'_, std::sync::Mutex<LowLatencyPlayer>>,
) -> Result<Vec<LowLatencySession>, String> {
    let player = state.lock().unwrap();
    Ok(player.get_active_sessions())
}
