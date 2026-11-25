use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::sync::Mutex;
use tauri::{AppHandle, Manager};
use tokio::net::TcpStream;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LiveStreamConfig {
    pub stream_id: String,
    pub resolution: String,
    pub framerate: u32,
    pub bitrate_kbps: u32,
    pub enable_audio: bool,
    pub enable_system_audio: bool,
    pub enable_microphone: bool,
    pub audio_bitrate_kbps: u32,
    // 🎯 画布区域屏幕坐标（用于仅采集左侧画布而非整个窗口）
    // #[serde(default)] 确保前端不传时使用默认值 0，不报反序列化错误
    #[serde(default)]
    pub crop_x: i32,
    #[serde(default)]
    pub crop_y: i32,
    #[serde(default)]
    pub crop_width: u32,
    #[serde(default)]
    pub crop_height: u32,
    // 🎯 画布区域在窗口内的相对坐标（物理像素，原点 = 窗口内容区左上角）
    // 用于「整窗捕获 + videobox 相对裁剪」方案，坐标系锚定捕获帧本身，
    // 规避 d3d11screencapturesrc crop 的屏幕绝对坐标在 DPI/多显示器下错位的问题。
    // window_content_* 为窗口内容区物理尺寸（Tauri innerSize）。
    #[serde(default)]
    pub window_crop_x: i32,
    #[serde(default)]
    pub window_crop_y: i32,
    #[serde(default)]
    pub window_crop_width: u32,
    #[serde(default)]
    pub window_crop_height: u32,
    #[serde(default)]
    pub window_content_width: u32,
    #[serde(default)]
    pub window_content_height: u32,
    // 电影模式：按 21:9 电影画幅裁切上下黑边，铺满目标分辨率
    #[serde(default)]
    pub cinema_mode: bool,
    // 🎯 音画同步补偿(ms)。屏幕捕获与系统声音(wasapisrc)是两条独立采集链路，
    // 设备缓冲/时钟差异会产生整体性音画时间差，需人工补偿对齐。
    // >0：声音相对画面延后该毫秒数（适用于「声音比画面快」）；<0：声音提前（适用于「声音比画面慢」）。
    // 0 = 不补偿。补偿通过 core 元素 identity ts-offset 调整时间戳实现。
    #[serde(default)]
    pub av_sync_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LiveStreamInfo {
    pub stream_id: String,
    pub status: String,
    pub rtmp_url: String,
    pub rtsp_url: String,
    pub flv_url: String,
    pub ws_flv_url: String,
    pub webrtc_url: String,
    pub viewers: u32,
    pub started_at: u64,
    // 运行提示（例如系统音频不可用，已自动降级为纯视频推流）
    #[serde(default)]
    pub note: Option<String>,
}

pub struct LiveStreamingState {
    pub active_streams: Mutex<HashMap<String, LiveStreamInfo>>,
    pub gst_processes: Mutex<HashMap<String, tokio::process::Child>>,
    pub zlmediakit_host: String,
    pub zlmediakit_http_port: u16, // HTTP/WS 拉流端口（默认 801）
    pub zlmediakit_rtmp_port: u16, // RTMP 推流端口（默认 1935）
    pub zlmediakit_rtsp_port: u16, // RTSP 拉流端口（默认 554）
}

impl LiveStreamingState {
    pub fn new() -> Self {
        // 从统一配置（config/network.ini）读取：本机局域网 IP + ZLMediaKit 端口
        let cfg = crate::network_config::get_config();
        Self {
            active_streams: Mutex::new(HashMap::new()),
            gst_processes: Mutex::new(HashMap::new()),
            zlmediakit_host: cfg.host_ip.clone(),
            zlmediakit_http_port: cfg.zlmediakit.http_port, // ZLMediaKit HTTP/WebSocket 端口
            zlmediakit_rtmp_port: cfg.zlmediakit.rtmp_port, // ZLMediaKit RTMP 接收端口
            zlmediakit_rtsp_port: cfg.zlmediakit.rtsp_port, // ZLMediaKit RTSP 接收端口
        }
    }

    pub async fn stop_all(&self) {
        let processes: Vec<(String, tokio::process::Child)> = {
            let mut procs = self.gst_processes.lock().await;
            procs.drain().collect()
        };

        for (id, mut child) in processes {
            println!("[LiveStreaming] 停止 GStreamer 进程: {}", id);
            crate::gst_utils::graceful_stop_async(&mut child).await;
            let _ = child.wait().await;
        }

        let mut streams = self.active_streams.lock().await;
        streams.clear();

        println!("[LiveStreaming] 所有直播流已停止");
    }
}

/// 检查端口是否开放（用于验证 ZLMediaKit 服务器是否运行）
async fn is_port_open(addr: &str) -> bool {
    TcpStream::connect(addr)
        .await
        .is_ok()
}

/// 正确分割 GStreamer 管道字符串，保留引号内的空格不被拆分
fn split_pipeline_args(pipeline: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = pipeline.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '"' {
            in_quotes = !in_quotes;
            current.push(c);
        } else if c.is_whitespace() && !in_quotes {
            if !current.is_empty() {
                args.push(current.clone());
                current.clear();
            }
        } else {
            current.push(c);
        }
    }

    if !current.is_empty() {
        args.push(current);
    }

    args
}

/// 获取教师端主窗口的 HWND 句柄，用于 d3d11screencapturesrc 窗口捕获
#[cfg(windows)]
fn get_main_window_handle(app: &AppHandle) -> Option<isize> {
    let title = app.get_webview_window("main")?.title().ok()?;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hwnd = FindWindowW(None, windows::core::PCWSTR(wide.as_ptr()));
        if hwnd.0 == 0 {
            None
        } else {
            Some(hwnd.0 as isize)
        }
    }
}

#[cfg(not(windows))]
fn get_main_window_handle(_app: &AppHandle) -> Option<isize> {
    None
}

#[tauri::command]
pub async fn start_canvas_live_streaming(
    app: AppHandle,
    config: LiveStreamConfig,
) -> Result<LiveStreamInfo, String> {
    let state = app.state::<LiveStreamingState>();

    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(&config.stream_id) {
            return Ok(streams.get(&config.stream_id).cloned().ok_or("stream_id 存在但获取失败")?);
        }
    }

    let (width, height) = config
        .resolution
        .split_once('x')
        .map(|(w, h)| (w.parse::<u32>().unwrap_or(1920), h.parse::<u32>().unwrap_or(1080)))
        .unwrap_or((1920, 1080));

    let rtmp_url = format!(
        "rtmp://{}:{}/live/{}",
        state.zlmediakit_host, state.zlmediakit_rtmp_port, config.stream_id
    );

    // 🎯 直播推流使用 x264enc 软件编码（已验证稳定，避免 nvh264enc/mfh264enc 与 d3d11screencapturesrc 的内存类型兼容问题）
    let encoder_name = if crate::gst_utils::element_exists("x264enc") {
        "x264enc".to_string()
    } else {
        crate::gst_utils::get_h264_encoder("ultrafast")
    };
    let encoder_string = crate::gst_utils::build_encoder_string(
        &encoder_name,
        "ultrafast",
        config.bitrate_kbps,
        23,
    );
    let encoder_args: Vec<String> = encoder_string.split_whitespace().map(|s| s.to_string()).collect();

    // 🎯 模式 1（首选）：窗口捕获 + videobox 相对裁剪。
    // 前端传入画布区域在窗口内的物理坐标（window_crop_*）与窗口内容区尺寸，
    // 后端整窗捕获后按相对坐标裁出画布，坐标系锚定捕获帧本身，
    // 规避 d3d11screencapturesrc crop 屏幕坐标在 DPI/多显示器下错位。
    let screen_pipeline_str = if config.window_crop_width > 0
        && config.window_crop_height > 0
        && config.window_content_width > 0
        && config.window_content_height > 0
    {
        if let Some(hwnd) = get_main_window_handle(&app) {
            println!(
                "[LiveStreaming] 使用窗口捕获+videobox相对裁剪模式: HWND=0x{:X} 窗口内区域=({},{} {}x{}) 窗口={}x{} → 输出={}x{}",
                hwnd,
                config.window_crop_x,
                config.window_crop_y,
                config.window_crop_width,
                config.window_crop_height,
                config.window_content_width,
                config.window_content_height,
                width,
                height
            );
            crate::gst_utils::window_capture_crop_pipeline(
                hwnd,
                config.window_content_width,
                config.window_content_height,
                config.window_crop_x,
                config.window_crop_y,
                config.window_crop_width,
                config.window_crop_height,
                width,
                height,
                config.framerate,
                config.cinema_mode,
            )
        } else {
            println!("[LiveStreaming] 未找到主窗口句柄，回退到屏幕坐标裁剪");
            crate::gst_utils::screen_capture_pipeline(
                config.crop_x,
                config.crop_y,
                config.crop_width,
                config.crop_height,
                config.framerate,
            )
        }
    } else if config.crop_width > 0 && config.crop_height > 0 {
        // 模式 2：屏幕坐标裁剪（仅采集左侧画布区域）
        println!(
            "[LiveStreaming] 使用画布裁剪模式: origin=({},{}) size={}x{}",
            config.crop_x, config.crop_y, config.crop_width, config.crop_height
        );
        crate::gst_utils::screen_capture_pipeline(
            config.crop_x,
            config.crop_y,
            config.crop_width,
            config.crop_height,
            config.framerate,
        )
    } else if let Some(hwnd) = get_main_window_handle(&app) {
        println!("[LiveStreaming] 回退到窗口捕获模式 (HWND: 0x{:X})", hwnd);
        crate::gst_utils::window_capture_pipeline(hwnd, width, height, config.framerate)
    } else {
        println!("[LiveStreaming] 回退到全屏捕获模式");
        crate::gst_utils::screen_capture_pipeline(0, 0, width, height, config.framerate)
    };

    //  验证所有必需的 GStreamer 元素是否可用
    let required_elements = vec!["flvmux", "rtmpsink", "h264parse"];
    let mut missing_elements = Vec::new();
    for elem in &required_elements {
        if !crate::gst_utils::element_exists(elem) {
            missing_elements.push(elem.to_string());
        }
    }
    if config.enable_audio {
        let audio_src = if config.enable_system_audio { "wasapisrc" } else { "autoaudiosrc" };
        if !crate::gst_utils::element_exists(audio_src) {
            missing_elements.push(audio_src.to_string());
        }
        if !crate::gst_utils::element_exists("avenc_aac") {
            missing_elements.push("avenc_aac".to_string());
        }
    }
    if !missing_elements.is_empty() {
        return Err(format!(
            "缺少必需的 GStreamer 元素: {}。\n请安装 gst-plugins-bad (rtmpsink, flvmux) 和 gst-plugins-good (wasapisrc/autoaudiosrc)。\n运行 gst-inspect-1.0 <元素名> 检查元素是否可用。",
            missing_elements.join(", ")
        ));
    }

    // 🎯 检查 ZLMediaKit 服务器是否运行
    let rtmp_addr = format!("{}:{}", state.zlmediakit_host, state.zlmediakit_rtmp_port);
    if !is_port_open(&rtmp_addr).await {
        return Err(format!(
            "无法连接到 ZLMediaKit RTMP 服务器 ({})。\n请确保 ZLMediaKit 正在运行，RTMP 端口 {} 已开放。\n可以使用命令检查: netstat -ano | findstr :{}",
            rtmp_addr, state.zlmediakit_rtmp_port, state.zlmediakit_rtmp_port
        ));
    }

    // 🎯 构建管道：优先尝试带音频，失败时自动回退到纯视频
    let audio_src = if config.enable_system_audio { "wasapisrc" } else { "autoaudiosrc" };
    let mut use_audio = config.enable_audio;

    // 如果启用音频，先验证音频元素是否可用
    if use_audio {
        if !crate::gst_utils::element_exists(audio_src) {
            eprintln!("[LiveStreaming] ️ 音频源 {} 不可用，将使用纯视频推流", audio_src);
            use_audio = false;
        }
        if !crate::gst_utils::element_exists("avenc_aac") {
            eprintln!("[LiveStreaming] ️ AAC 编码器 avenc_aac 不可用，将使用纯视频推流");
            use_audio = false;
        }
    }

    // 🔧 关键修复：正确解析包含引号空格的管道字符串
    // d3d11screencapturesrc window="实训教学实践系统 - 教师端" 中引号内的空格不能分割
    let screen_pipeline_args = split_pipeline_args(&screen_pipeline_str);

    // 🎯 音画同步补偿换算成纳秒。
    // 为规避对音频做负向时间戳偏移导致 flvmux 丢弃流首段音频，
    // 采用“只做正向延时”方案：
    //   av_sync_ms > 0 → 声音要后移 → 在音频支路 identity ts-offset=+Ns
    //   av_sync_ms < 0 → 声音要前移(相对视频) → 改为把视频支路整体后移 |Ns|
    let av_sync_ns: i64 = config.av_sync_ms.saturating_mul(1_000_000);
    let audio_delay_ns: i64 = av_sync_ns.max(0);
    let video_delay_ns: i64 = (-av_sync_ns).max(0);
    if config.av_sync_ms != 0 {
        println!(
            "[LiveStreaming] 音画同步补偿: av_sync_ms={}ms (audio_delay={}ms video_delay={}ms)",
            config.av_sync_ms,
            audio_delay_ns / 1_000_000,
            video_delay_ns / 1_000_000
        );
    }

    // 🎯 统一构建 gst-launch 参数（区分是否携带音频分支），
    //    供“带音频失败 → 纯视频自动重试”复用同一套逻辑
    let build_pipeline_args = |use_audio: bool| -> Vec<String> {
        let mut args = screen_pipeline_args.clone();
        args.extend(vec![
            "!".to_string(),
            "queue".to_string(),
            "max-size-buffers=2".to_string(),
            "leaky=downstream".to_string(),
            "!".to_string(),
        ]);
        args.extend(encoder_args.clone());
        if use_audio {
            // 多分支管道：视频流和音频流合并到 flvmux，然后输出到 rtmpsink
            // 语法：video_src ! ... ! flvmux name=mux ! rtmpsink  audio_src ! ... ! mux.
            // ⚠️ location 不加引号——Command::new 不走 shell，引号会成为参数的一部分，
            //    在 Windows 上导致 gst-launch 报 "syntax error"
            // 🎯 音画同步：av_sync_ms<0（声音要提前）时，把视频整体后移，等效于声音相对提前
            if video_delay_ns > 0 {
                args.extend(vec![
                    "!".to_string(),
                    "identity".to_string(),
                    format!("ts-offset={}", video_delay_ns),
                ]);
            }
            args.extend(vec![
                "!".to_string(),
                "h264parse".to_string(),
                "!".to_string(),
                "flvmux".to_string(),
                "name=mux".to_string(),
                "streamable=true".to_string(),
                "!".to_string(),
                "rtmpsink".to_string(),
                format!("location={}", rtmp_url),
                // 音频流分支（注意：音频源直接连接到 mux.，不需要 ! 分隔）
                audio_src.to_string(),
                "!".to_string(),
                "audioconvert".to_string(),
                "!".to_string(),
                "avenc_aac".to_string(),
                format!("bitrate={}", config.audio_bitrate_kbps * 1000),
                "!".to_string(),
            ]);
            // 🎯 音画同步：av_sync_ms>0（声音要延后）时，在 AAC 与 mux 之间插入 identity 正向偏移时间戳。
            // 仅做正向延时，避免负时间戳使 flvmux 丢弃音频流首段。
            if audio_delay_ns > 0 {
                args.extend(vec![
                    "identity".to_string(),
                    format!("ts-offset={}", audio_delay_ns),
                    "!".to_string(),
                    "mux.".to_string(),
                ]);
            } else {
                args.extend(vec![
                    "mux.".to_string(),
                ]);
            }
        } else {
            // 纯视频管道
            args.extend(vec![
                "!".to_string(),
                "h264parse".to_string(),
                "!".to_string(),
                "flvmux".to_string(),
                "streamable=true".to_string(),
                "!".to_string(),
                "rtmpsink".to_string(),
                format!("location={}", rtmp_url),
            ]);
        }
        args
    };

    // 记录推流运行提示（如：音频不可用，已自动降级为纯视频）
    let mut fallback_reason: Option<String> = None;

    // 🎯 先按配置（默认含系统音频）启动，等待 3 秒初始化期
    let attempt_args = build_pipeline_args(use_audio);
    let attempt_pipeline = attempt_args.join(" ");
    println!("[LiveStreaming] GStreamer: gst-launch-1.0 -e {}", attempt_pipeline);

    let mut child = match crate::gst_utils::spawn_pipeline_async(&attempt_args) {
        Ok(c) => c,
        Err(e) => {
            if use_audio {
                // 启动即失败：自动回退纯视频
                use_audio = false;
                fallback_reason = Some(format!("系统音频源({})不可用，已自动切换为纯视频推流", audio_src));
                let retry_args = build_pipeline_args(false);
                let retry_pipeline = retry_args.join(" ");
                println!("[LiveStreaming] 带音频管道启动失败({})，自动回退纯视频: gst-launch-1.0 -e {}", e, retry_pipeline);
                crate::gst_utils::spawn_pipeline_async(&retry_args)?
            } else {
                return Err(format!(
                    "GStreamer 未能成功启动推流: {}。\n管道: gst-launch-1.0 -e {}",
                    e,
                    attempt_pipeline
                ));
            }
        }
    };

    // 等待 3 秒让管道有足够时间初始化
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    // 🎯 关键：wasapisrc 这类音频源“插件存在 ≠ 运行时可用”。
    // 若机器没有可用的系统音频设备（无默认输入/被独占/回环不可用），
    // 含音频管道会在初始化期内立即退出(exit 1)，让整次推流失败。
    // 这里捕获该情况并自动用纯视频管道重推，无需用户手动关音频。
    if use_audio {
        if let Ok(Some(_status)) = child.try_wait() {
            eprintln!("[LiveStreaming] ⚠️ 含音频管道异常退出，音频源 {} 运行时不可用，自动回退为纯视频推流...", audio_src);
            let _ = child.kill().await;
            let _ = child.wait().await;

            use_audio = false;
            fallback_reason = Some(format!("系统音频源({})不可用，已自动切换为纯视频推流", audio_src));
            let retry_args = build_pipeline_args(false);
            let retry_pipeline = retry_args.join(" ");
            println!("[LiveStreaming] GStreamer(纯视频回退): gst-launch-1.0 -e {}", retry_pipeline);

            let mut retry_child = crate::gst_utils::spawn_pipeline_async(&retry_args)?;
            tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
            match retry_child.try_wait() {
                Ok(None) => {
                    child = retry_child;
                    println!("[LiveStreaming] ✅ GStreamer 纯视频回退管道运行正常");
                }
                Ok(Some(status)) => {
                    let exit_code = status.code().unwrap_or(-1);
                    let _ = retry_child.kill().await;
                    let _ = retry_child.wait().await;
                    return Err(format!(
                        "GStreamer 进程异常退出 (exit code: {})。\n已依次尝试『带音频』与『纯视频』两种管道，均启动失败。\n🔍 说明问题更可能出在视频采集 / 编码或 RTMP 链路，而非音频。\n请检查：\n  - 教师端主窗口是否被最小化或遮挡（d3d11screencapturesrc 无法捕获不可见窗口）\n  - ZLMediaKit 是否运行: netstat -ano | findstr :{}\n\n🔧 失败管道(纯视频):\n   gst-launch-1.0 -e {}",
                        exit_code,
                        state.zlmediakit_rtmp_port,
                        retry_pipeline
                    ));
                }
                Err(e) => {
                    let _ = retry_child.kill().await;
                    let _ = retry_child.wait().await;
                    return Err(format!(
                        "GStreamer 纯视频回退管道未能启动: {}。\n🔧 gst-launch-1.0 -e {}",
                        e,
                        retry_pipeline
                    ));
                }
            }
        }
    }

    match child.try_wait() {
        Ok(None) => {
            // 进程仍在运行，管道正常
            println!("[LiveStreaming] ✅ GStreamer 管道运行正常{}", if use_audio { "（含音频）" } else { "（纯视频）" });
        }
        Ok(Some(status)) => {
            let exit_code = status.code().unwrap_or(-1);
            let mut error_msg = format!("GStreamer 进程异常退出 (exit code: {})。\n\n", exit_code);

            // 根据退出码提供针对性建议
            if exit_code == 1 {
                error_msg.push_str("🔍 诊断建议：\n\n");

                // 检查 ZLMediaKit
                if !is_port_open(&rtmp_addr).await {
                    error_msg.push_str(&format!(
                        "❌ ZLMediaKit RTMP 服务器未运行（端口 {}）\n",
                        state.zlmediakit_rtmp_port
                    ));
                    error_msg.push_str("   → 请先启动 ZLMediaKit 服务\n\n");
                }

                // 通用检查
                error_msg.push_str("📋 请运行以下命令检查 GStreamer 插件：\n");
                error_msg.push_str("   - gst-inspect-1.0 rtmpsink\n");
                error_msg.push_str("   - gst-inspect-1.0 x264enc\n");
                error_msg.push_str("   - gst-inspect-1.0 flvmux\n");
                error_msg.push_str(&format!(
                    "\n📡 检查 ZLMediaKit 端口: netstat -ano | findstr :{}",
                    state.zlmediakit_rtmp_port
                ));
            }

            error_msg.push_str(&format!("\n\n🔧 管道命令:\n   gst-launch-1.0 -e {}", attempt_pipeline));

            return Err(error_msg);
        }
        Err(e) => {
            return Err(format!(
                "GStreamer 未能成功启动推流: {}。\n管道: gst-launch-1.0 -e {}",
                e,
                attempt_pipeline
            ));
        }
    }

    {
        let mut processes = state.gst_processes.lock().await;
        processes.insert(config.stream_id.clone(), child);
    }

    let rtmp_url = format!(
        "rtmp://{}:{}/live/{}",
        state.zlmediakit_host, state.zlmediakit_rtmp_port, config.stream_id
    );
    let rtsp_url = format!(
        "rtsp://{}:{}/live/{}",
        state.zlmediakit_host, state.zlmediakit_rtsp_port, config.stream_id
    );
    let flv_url = format!(
        "http://{}:{}/live/{}.live.flv",
        state.zlmediakit_host, state.zlmediakit_http_port, config.stream_id
    );
    let ws_flv_url = format!(
        "ws://{}:{}/live/{}.live.flv",
        state.zlmediakit_host, state.zlmediakit_http_port, config.stream_id
    );
    let webrtc_url = format!(
        "http://{}:{}/index/api/webrtc?app=live&stream={}&type=play",
        state.zlmediakit_host, state.zlmediakit_http_port, config.stream_id
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let info = LiveStreamInfo {
        stream_id: config.stream_id.clone(),
        status: "active".to_string(),
        rtmp_url,
        rtsp_url,
        flv_url: flv_url.clone(),
        ws_flv_url,
        webrtc_url,
        viewers: 0,
        started_at: now,
        note: fallback_reason,
    };

    {
        let mut streams = state.active_streams.lock().await;
        streams.insert(config.stream_id.clone(), info.clone());
    }

    println!("[LiveStreaming] 直播推流已启动: {}", flv_url);
    Ok(info)
}

#[tauri::command]
pub async fn stop_canvas_live_streaming(
    app: AppHandle,
    stream_id: String,
) -> Result<bool, String> {
    let state = app.state::<LiveStreamingState>();

    let child = {
        let mut processes = state.gst_processes.lock().await;
        processes.remove(&stream_id)
    };

    if let Some(mut child) = child {
        println!("[LiveStreaming] 停止 GStreamer 进程: {}", stream_id);
        crate::gst_utils::graceful_stop_async(&mut child).await;
        let _ = child.wait().await;
    }

    let api_url = format!(
        "http://{}:{}/index/api/close_streams?secret=8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3",
        state.zlmediakit_host, state.zlmediakit_http_port
    );

    let client = reqwest::Client::new();
    let resp = client
        .post(&api_url)
        .json(&serde_json::json!({
            "vhost": "__defaultVhost__",
            "app": "live",
            "stream": &stream_id
        }))
        .send()
        .await
        .map_err(|e| format!("ZLMediaKit 请求失败: {}", e))?;

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))?;

    if body["code"].as_i64().unwrap_or(1) != 0 {
        return Err(format!(
            "ZLM 关闭流失败: {}",
            body["msg"].as_str().unwrap_or("未知错误")
        ));
    }

    {
        let mut streams = state.active_streams.lock().await;
        streams.remove(&stream_id);
    }

    println!("[LiveStreaming] 直播推流已停止: {}", stream_id);
    Ok(true)
}

#[tauri::command]
pub async fn get_live_stream_info(
    app: AppHandle,
    stream_id: String,
) -> Result<LiveStreamInfo, String> {
    let state = app.state::<LiveStreamingState>();
    let streams = state.active_streams.lock().await;

    streams
        .get(&stream_id)
        .cloned()
        .ok_or_else(|| format!("直播流 {} 不存在", stream_id))
}

#[tauri::command]
pub async fn get_all_live_streams(app: AppHandle) -> Result<Vec<LiveStreamInfo>, String> {
    let state = app.state::<LiveStreamingState>();
    let streams = state.active_streams.lock().await;
    Ok(streams.values().cloned().collect())
}
