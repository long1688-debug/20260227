//! GStreamer CLI 工具辅助模块
//!
//! 替代 FFmpeg CLI，使用 gst-launch-1.0 构建媒体管道。
//! GStreamer 动态链接系统运行时，无 DLL 版本兼容问题。

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

/// GStreamer 工具路径缓存
static GST_LAUNCH_PATH: std::sync::LazyLock<Mutex<Option<PathBuf>>> =
    std::sync::LazyLock::new(|| Mutex::new(None));

static GST_INSPECT_PATH: std::sync::LazyLock<Mutex<Option<PathBuf>>> =
    std::sync::LazyLock::new(|| Mutex::new(None));

/// 查找 gst-launch-1.0 可执行文件
pub fn find_gst_launch() -> Result<PathBuf, String> {
    // 检查缓存
    if let Ok(cache) = GST_LAUNCH_PATH.lock() {
        if let Some(ref path) = *cache {
            return Ok(path.clone());
        }
    }

    let path = find_gst_tool("gst-launch-1.0")?;

    // 写入缓存
    if let Ok(mut cache) = GST_LAUNCH_PATH.lock() {
        *cache = Some(path.clone());
    }

    Ok(path)
}

/// 查找 gst-inspect-1.0 可执行文件
pub fn find_gst_inspect() -> Result<PathBuf, String> {
    if let Ok(cache) = GST_INSPECT_PATH.lock() {
        if let Some(ref path) = *cache {
            return Ok(path.clone());
        }
    }

    let path = find_gst_tool("gst-inspect-1.0")?;

    if let Ok(mut cache) = GST_INSPECT_PATH.lock() {
        *cache = Some(path.clone());
    }

    Ok(path)
}

/// 在常见路径中查找 GStreamer 工具
fn find_gst_tool(tool_name: &str) -> Result<PathBuf, String> {
    // 1. 尝试 PATH
    if let Ok(path) = which::which(tool_name) {
        return Ok(path);
    }

    // 2. 常见 Windows 安装路径
    #[cfg(windows)]
    {
        let candidates = [
            format!("C:\\gstreamer\\1.0\\msvc_x86_64\\bin\\{}.exe", tool_name),
            format!(
                "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin\\{}.exe",
                tool_name
            ),
            format!(
                "C:\\Program Files (x86)\\gstreamer\\1.0\\msvc_x86_64\\bin\\{}.exe",
                tool_name
            ),
        ];
        for candidate in &candidates {
            let p = PathBuf::from(candidate);
            if p.exists() {
                return Ok(p);
            }
        }
    }

    // 3. 常见 Linux/macOS 路径
    #[cfg(unix)]
    {
        let candidates = [
            format!("/usr/bin/{}", tool_name),
            format!("/usr/local/bin/{}", tool_name),
            format!("/opt/homebrew/bin/{}", tool_name),
        ];
        for candidate in &candidates {
            let p = PathBuf::from(candidate);
            if p.exists() {
                return Ok(p);
            }
        }
    }

    Err(format!(
        "{} 未找到。请安装 GStreamer: https://gstreamer.freedesktop.org/download/",
        tool_name
    ))
}

/// 检查 GStreamer 元素是否可用
pub fn element_exists(element_name: &str) -> bool {
    if let Ok(inspect) = find_gst_inspect() {
        let mut cmd = Command::new(inspect);
        cmd.arg(element_name)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        cmd.status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        false
    }
}

/// 构建 gst-launch-1.0 命令
///
/// 自动添加 `-e` 标志（EOS-on-shutdown），确保录制文件正确关闭。
pub fn build_gst_command(pipeline_args: &[String]) -> Result<Command, String> {
    let gst_launch = find_gst_launch()?;
    let mut cmd = Command::new(gst_launch);
    cmd.arg("-e"); // EOS on shutdown，确保文件正确关闭
    cmd.args(pipeline_args);
    Ok(cmd)
}

/// 构建 gst-launch-1.0 异步命令（tokio）
pub fn build_gst_command_async(pipeline_args: &[String]) -> Result<tokio::process::Command, String> {
    let gst_launch = find_gst_launch()?;
    let mut cmd = tokio::process::Command::new(gst_launch);
    cmd.arg("-e");
    cmd.args(pipeline_args);
    Ok(cmd)
}

/// 启动 GStreamer 管道进程（stderr 会在后台线程中读取并打印）
pub fn spawn_pipeline(pipeline_args: &[String]) -> Result<Child, String> {
    let mut cmd = build_gst_command(pipeline_args)?;
    println!("[GStreamer] 管道: gst-launch-1.0 -e {}", pipeline_args.join(" "));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map(|mut child| {
            // 后台读取 stderr 防止管道缓冲区满导致进程阻塞
            if let Some(stderr) = child.stderr.take() {
                std::thread::spawn(move || {
                    use std::io::{BufRead, BufReader};
                    let reader = BufReader::new(stderr);
                    for line in reader.lines() {
                        if let Ok(line) = line {
                            eprintln!("[GStreamer stderr] {}", line);
                        }
                    }
                });
            }
            child
        })
        .map_err(|e| format!("启动 GStreamer 失败: {}", e))
}

/// 优雅停止 GStreamer 进程（通过 stdin 发送 'e' 触发 EOS）
pub fn graceful_stop(child: &mut Child) {
    // 发送 'e' 到 stdin 触发 EOS（End of Stream）
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(b"e\n");
        let _ = stdin.flush();
    }
    // 等待进程自行退出（最多 10 秒，EOS 需要时间传播完管道并写入文件尾）
    for _ in 0..100 {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // 超时后强制终止
    #[cfg(windows)]
    {
        let _ = child.kill();
    }
    #[cfg(not(windows))]
    {
        let _ = child.kill();
    }
    let _ = child.wait();
}

// ==================== 异步进程管理（tokio） ====================

/// 异步启动 GStreamer 管道进程（返回 tokio::process::Child，stderr 会被读取并打印）
pub fn spawn_pipeline_async(pipeline_args: &[String]) -> Result<tokio::process::Child, String> {
    let mut cmd = build_gst_command_async(pipeline_args)?;
    println!("[GStreamer] 管道: gst-launch-1.0 -e {}", pipeline_args.join(" "));
    #[cfg(target_os = "windows")]
    {

        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map(|mut child| {
            // 后台读取 stderr 防止管道缓冲区满导致进程阻塞
            if let Some(stderr) = child.stderr.take() {
                tokio::spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let reader = tokio::io::BufReader::new(stderr);
                    let mut lines = reader.lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        eprintln!("[GStreamer stderr] {}", line);
                    }
                });
            }
            child
        })
        .map_err(|e| format!("启动 GStreamer 失败: {}", e))
}

/// 异步启动 GStreamer 管道，stdout 重定向到管道（用于 MJPEG 流输出）
pub fn spawn_pipeline_async_with_stdout(
    pipeline_args: &[String],
) -> Result<tokio::process::Child, String> {
    let mut cmd = build_gst_command_async(pipeline_args)?;
    println!("[GStreamer] 管道(stdout): gst-launch-1.0 -e {}", pipeline_args.join(" "));
    #[cfg(target_os = "windows")]
    {

        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    cmd.stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map(|mut child| {
            // 后台读取 stderr 防止管道缓冲区满导致进程阻塞
            if let Some(stderr) = child.stderr.take() {
                tokio::spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let reader = tokio::io::BufReader::new(stderr);
                    let mut lines = reader.lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        eprintln!("[GStreamer stderr] {}", line);
                    }
                });
            }
            child
        })
        .map_err(|e| format!("启动 GStreamer 失败: {}", e))
}

/// 优雅停止 tokio::process::Child（发送 'e' → 等待 10s → 强制终止）
pub async fn graceful_stop_async(child: &mut tokio::process::Child) {
    use tokio::io::AsyncWriteExt;

    // 发送 'e' 到 stdin 触发 EOS
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"e\n").await;
        let _ = stdin.flush().await;
    }

    // 等待进程自行退出（最多 10 秒，EOS 需要时间传播完管道并写入文件尾）
    let wait_fut = child.wait();
    if tokio::time::timeout(std::time::Duration::from_secs(10), wait_fut)
        .await
        .is_err()
    {
        // 超时后强制终止（tokio::process::Child::kill 跨平台兼容）
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
}

/// 获取编码器的完整参数字符串（按硬件/软件自动选择）
///
/// # 参数
/// - `encoder_name`: 编码器名称（如 "x264enc", "nvh264enc", "mfh264enc"）
/// - `preset`: x264 预设（仅软件编码有效，如 "ultrafast", "fast", "medium"）
/// - `bitrate_kbps`: 目标码率（kbps，仅硬件编码有效）
/// - `crf`: CRF 质量值（仅软件编码有效，0-51，越小质量越好）
pub fn build_encoder_string(encoder_name: &str, preset: &str, bitrate_kbps: u32, crf: u32) -> String {
    match encoder_name {
        "nvh264enc" => format!("nvh264enc bitrate={} preset=low-latency-hq", bitrate_kbps),
        "mfh264enc" => format!("mfh264enc bitrate={}", bitrate_kbps * 1000),
        "d3d12h264enc" => format!("d3d12h264enc bitrate={}", bitrate_kbps * 1000),
        _ => {
            // CPU 软件编码：使用 CRF 模式
            let speed = map_x264_preset(preset);
            format!(
                "x264enc tune=zerolatency speed-preset={} qp-min={} qp-max={}",
                speed,
                crf.saturating_sub(5),
                crf + 5
            )
        }
    }
}

/// 构建 H.264 文件录制管道（编码器 → h264parse → matroskamux → filesink）
///
/// # 参数
/// - `encoder_string`: `build_encoder_string()` 的返回值
/// - `output_path`: 输出文件路径
/// - `has_audio`: 是否包含音频
pub fn build_h264_file_pipeline(encoder_string: &str, output_path: &str, has_audio: bool) -> Vec<String> {
    let escaped_path = output_path.replace("\\", "/");

    let pipeline_str = if has_audio {
        format!(
            "queue ! {} ! h264parse ! matroskamux name=mux ! filesink location=\"{}\" \
             autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
            encoder_string, escaped_path
        )
    } else {
        format!(
            "queue ! {} ! h264parse ! matroskamux ! filesink location=\"{}\"",
            encoder_string, escaped_path
        )
    };

    pipeline_str.split_whitespace().map(|s| s.to_string()).collect()
}

/// 构建 H.264 RTMP 推流管道（编码器 → h264parse → flvmux → rtmpsink）
pub fn build_h264_rtmp_pipeline(
    encoder_string: &str,
    rtmp_url: &str,
    has_audio: bool,
) -> Vec<String> {
    let pipeline_str = if has_audio {
        format!(
            "queue ! {} ! h264parse ! flvmux name=mux streamable=true ! rtmpsink location=\"{}\" \
             autoaudiosrc ! audioconvert ! avenc_aac bitrate=128000 ! mux.",
            encoder_string, rtmp_url
        )
    } else {
        format!(
            "queue ! {} ! h264parse ! flvmux streamable=true ! rtmpsink location=\"{}\"",
            encoder_string, rtmp_url
        )
    };

    pipeline_str.split_whitespace().map(|s| s.to_string()).collect()
}

/// 构建 RTSP → MJPEG 管道（输出到 stdout，供 HTTP multipart 流使用）
///
/// 注意：此管道会进行完整解码和重新编码，内存占用较高。
/// 对于多路并发场景，建议使用 build_rtsp_passthrough_pipeline。
pub fn build_rtsp_mjpeg_pipeline(rtsp_url: &str, jpeg_quality: u32) -> Vec<String> {
    let jpeg_encoder = get_mjpeg_encoder();
    vec![
        "rtspsrc".to_string(),
        format!("location=\"{}\"", rtsp_url),
        "latency=50".to_string(),
        "protocols=tcp".to_string(),
        "drop-on-latency=true".to_string(),
        "!".to_string(),
        "rtph264depay".to_string(),
        "!".to_string(),
        "h264parse".to_string(),
        "!".to_string(),
        "avdec_h264".to_string(),
        "!".to_string(),
        "videoconvert".to_string(),
        "!".to_string(),
        "videoscale".to_string(),
        "!".to_string(),
        format!("video/x-raw,framerate=25/1"),
        "!".to_string(),
        jpeg_encoder.to_string(),
        format!("quality={}", jpeg_quality),
        "!".to_string(),
        "queue".to_string(),
        "max-size-buffers=2".to_string(),
        "leaky=downstream".to_string(),
        "!".to_string(),
        "fdsink".to_string(),
        "fd=1".to_string(),
    ]
}

/// 构建 RTSP → H.264 透传管道（输出原始 H.264 数据到 stdout）
///
/// 内存优化关键策略：
/// - 跳过 avdec_h264 解码（避免将压缩帧解码为巨大的 RGB/YUV 原始帧）
/// - 跳过 videoconvert/videoscale 转换（避免额外的 Buffer 分配）
/// - 全程保持 H.264 压缩状态，内存占用极低
///
/// 适用场景：前端使用 mpegts.js / flv.js 等播放器直接播放 H.264 流
pub fn build_rtsp_passthrough_pipeline(rtsp_url: &str) -> Vec<String> {
    vec![
        "rtspsrc".to_string(),
        format!("location=\"{}\"", rtsp_url),
        "latency=50".to_string(),
        "protocols=tcp".to_string(),
        "drop-on-latency=true".to_string(),
        "!".to_string(),
        "rtph264depay".to_string(),
        "!".to_string(),
        "h264parse".to_string(),
        "!".to_string(),
        "queue".to_string(),
        "max-size-buffers=2".to_string(),
        "leaky=downstream".to_string(),
        "!".to_string(),
        "fdsink".to_string(),
        "fd=1".to_string(),
    ]
}

/// 构建 RTSP → FLV 透传管道（输出 FLV 封装流到 stdout）
///
/// 适用于前端使用 flv.js 播放器，提供更好的兼容性和流控制
pub fn build_rtsp_flv_pipeline(rtsp_url: &str) -> Vec<String> {
    vec![
        "rtspsrc".to_string(),
        format!("location=\"{}\"", rtsp_url),
        "latency=50".to_string(),
        "protocols=tcp".to_string(),
        "drop-on-latency=true".to_string(),
        "!".to_string(),
        "rtph264depay".to_string(),
        "!".to_string(),
        "h264parse".to_string(),
        "!".to_string(),
        "flvmux".to_string(),
        "streamable=true".to_string(),
        "!".to_string(),
        "queue".to_string(),
        "max-size-buffers=2".to_string(),
        "leaky=downstream".to_string(),
        "!".to_string(),
        "fdsink".to_string(),
        "fd=1".to_string(),
    ]
}

/// 构建本地摄像头 → H.264 编码管道
/// 返回包含视频源到编码器输出的管道参数
pub fn build_camera_to_encoded_pipeline(
    device_name: &str,
    width: u32,
    height: u32,
    framerate: u32,
    encoder_string: &str,
) -> Vec<String> {
    let source = camera_source_pipeline(device_name, width, height, framerate);
    let pipeline_str = format!("{} ! queue max-size-buffers=2 leaky=downstream ! {}", source, encoder_string);
    pipeline_str.split_whitespace().map(|s| s.to_string()).collect()
}

/// 构建屏幕捕获 → H.264 编码管道
pub fn build_screen_to_encoded_pipeline(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    framerate: u32,
    encoder_string: &str,
) -> Vec<String> {
    let source = screen_capture_pipeline(x, y, width, height, framerate);
    let pipeline_str = format!("{} ! queue ! {}", source, encoder_string);
    pipeline_str.split_whitespace().map(|s| s.to_string()).collect()
}

// ==================== 视频编码器选择 ====================

/// 获取 H.264 编码器元素名称（按优先级尝试硬件加速）
/// 注意：只返回纯编码器名称（如 "x264enc"），不带参数。
/// 参数由 `build_encoder_string` 或 `video_encoder_pipeline` 统一处理。
pub fn get_h264_encoder(_preset: &str) -> String {
    // 尝试硬件编码器（按优先级）
    let hw_encoders = [
        ("nvh264enc", "NVIDIA NVENC"),
        ("mfh264enc", "Intel QSV / MediaFoundation"),
        ("d3d12h264enc", "D3D12 Hardware"),
    ];

    for (element, _name) in &hw_encoders {
        if element_exists(element) {
            println!("[GStreamer] 使用硬件编码器: {} ({})", element, _name);
            return element.to_string();
        }
    }

    // 回退到软件编码
    if element_exists("x264enc") {
        println!("[GStreamer] 使用软件编码器: x264enc");
        return "x264enc".to_string();
    }

    // 最终回退
    "openh264enc".to_string()
}

/// 获取 MJPEG 编码器元素
pub fn get_mjpeg_encoder() -> &'static str {
    if element_exists("jpegenc") {
        "jpegenc"
    } else {
        "avenc_mjpeg"
    }
}

/// 将通用预设名称映射为 x264enc speed-preset
pub fn map_x264_preset(preset: &str) -> &'static str {
    match preset {
        "ultrafast" => "ultrafast",
        "superfast" => "superfast",
        "veryfast" => "veryfast",
        "faster" => "faster",
        "fast" => "fast",
        "medium" => "medium",
        "slow" => "slow",
        "slower" => "slower",
        "veryslow" => "veryslow",
        _ => "fast",
    }
}

// ==================== 平台特定的源元素 ====================

/// 获取 Windows 摄像头源管道片段
/// 返回: ("ksvideosrc device-index=N ! videoconvert", device_name)
pub fn camera_source_pipeline(device_name: &str, width: u32, height: u32, fps: u32) -> String {
    // ksvideosrc 使用设备索引或名称
    // 尝试从设备名称获取索引，失败则默认 0
    let index = find_camera_index(device_name).unwrap_or(0);
    format!(
        "ksvideosrc device-index={} ! video/x-raw,width={},height={},framerate={}/1 ! videoconvert",
        index, width, height, fps
    )
}

/// 获取屏幕捕获源管道片段（Windows）
pub fn screen_capture_pipeline(x: i32, y: i32, width: u32, height: u32, fps: u32) -> String {
    // 优先使用 d3d11screencapturesrc（更现代）
    // 注意：d3d11screencapturesrc 的属性名是 crop-x/crop-y/crop-width/crop-height
    if element_exists("d3d11screencapturesrc") {
        format!(
            "d3d11screencapturesrc crop-x={} crop-y={} crop-width={} crop-height={} ! video/x-raw,framerate={}/1 ! videoconvert",
            x, y, width, height, fps
        )
    } else {
        // 回退到 gdiscreencapsrc（仅支持全屏或主屏幕）
        format!(
            "gdiscreencapsrc ! videobox left=-{} top=-{} right=-{} bottom=-{} ! video/x-raw,width={},height={},framerate={}/1 ! videoconvert",
            x, y,
            0, 0, // right/bottom 不裁剪
            width, height, fps
        )
    }
}

/// 获取窗口捕获源管道片段（Windows）
/// 使用 d3d11screencapturesrc 捕获指定窗口（通过 HWND 句柄）
/// 注意：d3d11screencapturesrc 窗口捕获输出的是窗口原生尺寸，
/// 不能硬绑 width/height，必须经 videoscale 缩放到目标分辨率
pub fn window_capture_pipeline(hwnd: isize, width: u32, height: u32, fps: u32) -> String {
    if element_exists("d3d11screencapturesrc") {
        if element_exists("videoscale") {
            format!(
                "d3d11screencapturesrc window-handle={} ! video/x-raw,framerate={}/1 ! videoconvert ! videoscale ! video/x-raw,width={},height={}",
                hwnd, fps, width, height
            )
        } else {
            // videoscale 不可用时退而求其次：不强制尺寸，直接输出窗口原生分辨率
            format!(
                "d3d11screencapturesrc window-handle={} ! video/x-raw,framerate={}/1 ! videoconvert",
                hwnd, fps
            )
        }
    } else if element_exists("gdx9screensrc") {
        format!(
            "gdx9screensrc ! video/x-raw,width={},height={},framerate={}/1 ! videoconvert",
            width, height, fps
        )
    } else {
        format!(
            "gdiscreencapsrc ! video/x-raw,width={},height={},framerate={}/1 ! videoconvert",
            width, height, fps
        )
    }
}

/// 窗口捕获 + videobox 相对裁剪管道片段（仅画面，后续再接编码器）
///
/// 与 `d3d11screencapturesrc crop-x/y/width/height` 的区别：
/// 屏幕绝对坐标裁剪在 DPI 缩放 / 多显示器下可能与实际抓帧坐标空间不一致，
/// 这里改为「整窗捕获 → 按窗口内相对坐标裁出画布区域」，坐标系锚定在捕获帧本身，
/// 彻底规避屏幕坐标换算误差。
///
/// # 参数
/// - `hwnd`: 教师端主窗口句柄
/// - `window_width/height`: 窗口内容区物理尺寸（Tauri innerSize，无系统边框时 = 捕获帧尺寸）
/// - `crop_left/top/width/height`: 画布区域相对窗口内容区左上角的物理像素坐标
/// - `out_width/height`: 目标输出分辨率（videoscale 缩放到该尺寸）
/// - `cinema_mode`: 电影模式，按 21:9 裁切画面上下黑边后铺满目标分辨率
pub fn window_capture_crop_pipeline(
    hwnd: isize,
    window_width: u32,
    window_height: u32,
    crop_left: i32,
    crop_top: i32,
    crop_width: u32,
    crop_height: u32,
    out_width: u32,
    out_height: u32,
    fps: u32,
    cinema_mode: bool,
) -> String {
    if element_exists("d3d11screencapturesrc") && element_exists("videobox") {
        // 🎯 videobox 要求裁剪量符合 YUV 4:2:0 采样（须为偶数），先向下取偶，避免输出奇尺寸
        let left = (crop_left.max(0) / 2) * 2;
        let top = (crop_top.max(0) / 2) * 2;
        let cw = ((crop_width as i32).max(0) / 2) * 2;
        let ch = ((crop_height as i32).max(0) / 2) * 2;
        let right = (((window_width as i32) - left - cw).max(0) / 2) * 2;
        let bottom = (((window_height as i32) - top - ch).max(0) / 2) * 2;
        // 电影模式：先用 aspectratiocrop 裁成 21:9，去掉常见的上下黑边，再用 videoscale 铺满目标分辨率
        // 注意：元素之间必须用 " ! " 连接；若漏掉 "!"（如 "bottom=0 videoscale"），
        // gst_parse_launch 会把 videoscale 当成 videobox 的属性名解析，导致下游 not-linked、录制文件为 0 字节。
        let cinema_crop = if cinema_mode && element_exists("aspectratiocrop") {
            "aspectratiocrop aspect-ratio=21/9 !"
        } else {
            ""
        };
        // add-borders=false：不再保留黑边，居中裁切到目标分辨率填满画面（会损失画布区域左右边缘）
        format!(
            "d3d11screencapturesrc window-handle={} ! video/x-raw,framerate={}/1 ! videoconvert ! videobox left={} top={} right={} bottom={} ! {} videoscale add-borders=false ! video/x-raw,width={},height={} ! videoconvert",
            hwnd, fps, left, top, right, bottom, cinema_crop, out_width, out_height
        )
    } else {
        // videobox 缺失时退化为整窗采集（保底能出画面，但包含标题栏等）
        window_capture_pipeline(hwnd, out_width, out_height, fps)
    }
}

/// 获取 RTSP 源管道片段
pub fn rtsp_source_pipeline(rtsp_url: &str) -> String {
    format!(
        "rtspsrc location=\"{}\" latency=100 protocols=tcp ! rtph264depay ! h264parse",
        rtsp_url
    )
}

/// 获取文件源管道片段
pub fn file_source_pipeline(file_path: &str) -> String {
    // 转换 Windows 路径为 URI
    let uri = if file_path.starts_with("file://") {
        file_path.to_string()
    } else {
        let normalized = file_path.replace("\\", "/");
        format!("file:///{}", normalized)
    };
    format!("uridecodebin uri=\"{}\"", uri)
}

/// 获取视频编码器管道片段
pub fn video_encoder_pipeline(preset: &str, bitrate_kbps: u32, crf: u32) -> String {
    let encoder = get_h264_encoder(preset);

    if encoder.starts_with("x264enc") {
        // 软件编码：使用 CRF 模式
        format!("{} qp-min={} qp-max={}", encoder, crf.saturating_sub(5), crf + 5)
    } else if encoder == "nvh264enc" {
        format!("{} bitrate={} preset=low-latency-hq", encoder, bitrate_kbps)
    } else if encoder == "mfh264enc" {
        format!("{} bitrate={} quality=quality", encoder, bitrate_kbps * 1000)
    } else {
        // 其他编码器：使用码率模式
        format!("{} bitrate={}", encoder, bitrate_kbps)
    }
}

/// 尝试通过设备名称查找摄像头索引
pub fn find_camera_index(_device_name: &str) -> Option<u32> {
    // 简化实现：大多数情况下第一个摄像头是 index=0
    // 更完整的实现需要枚举 DirectShow/KsVideo 设备
    Some(0)
}
