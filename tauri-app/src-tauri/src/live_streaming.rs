use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::sync::Mutex;
use tauri::{AppHandle, Manager};
use tokio::net::TcpStream;
use std::time::Duration;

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
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LiveStreamInfo {
    pub stream_id: String,
    pub status: String,
    pub flv_url: String,
    pub ws_flv_url: String,
    pub webrtc_url: String,
    pub viewers: u32,
    pub started_at: u64,
}

pub struct LiveStreamingState {
    pub active_streams: Mutex<HashMap<String, LiveStreamInfo>>,
    pub gst_processes: Mutex<HashMap<String, tokio::process::Child>>,
    pub zlmediakit_host: String,
    pub zlmediakit_http_port: u16, // HTTP/WS 拉流端口（默认 801）
    pub zlmediakit_rtmp_port: u16, // RTMP 推流端口（默认 1935）
}

impl LiveStreamingState {
    pub fn new() -> Self {
        Self {
            active_streams: Mutex::new(HashMap::new()),
            gst_processes: Mutex::new(HashMap::new()),
            zlmediakit_host: "127.0.0.1".to_string(),
            zlmediakit_http_port: 80,   // ZLMediaKit HTTP/WebSocket 端口（你的是80）
            zlmediakit_rtmp_port: 1935, // ZLMediaKit RTMP 接收端口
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

#[tauri::command]
pub async fn start_canvas_live_streaming(
    app: AppHandle,
    config: LiveStreamConfig,
) -> Result<LiveStreamInfo, String> {
    let state = app.state::<LiveStreamingState>();

    {
        let streams = state.active_streams.lock().await;
        if streams.contains_key(&config.stream_id) {
            return Ok(streams.get(&config.stream_id).unwrap().clone());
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

    let screen_pipeline = crate::gst_utils::screen_capture_pipeline(
        0,
        0,
        width,
        height,
        config.framerate,
    );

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

    let pipeline_args = if config.enable_audio {
        vec![
            screen_pipeline.clone(),
            "!".to_string(),
            "queue".to_string(),
            "max-size-buffers=2".to_string(),
            "leaky=downstream".to_string(),
            "!".to_string(),
            encoder_string,
            "!".to_string(),
            "h264parse".to_string(),
            "!".to_string(),
            "flvmux".to_string(),
            "name=mux".to_string(),
            "streamable=true".to_string(),
            "!".to_string(),
            "rtmpsink".to_string(),
            format!("location=\"{}\"", rtmp_url),
            if config.enable_system_audio {
                "wasapisrc".to_string()
            } else {
                "autoaudiosrc".to_string()
            },
            "!".to_string(),
            "audioconvert".to_string(),
            "!".to_string(),
            "avenc_aac".to_string(),
            format!("bitrate={}", config.audio_bitrate_kbps * 1000),
            "!".to_string(),
            "mux.".to_string(),
        ]
    } else {
        vec![
            screen_pipeline,
            "!".to_string(),
            "queue".to_string(),
            "max-size-buffers=2".to_string(),
            "leaky=downstream".to_string(),
            "!".to_string(),
            encoder_string,
            "!".to_string(),
            "h264parse".to_string(),
            "!".to_string(),
            "flvmux".to_string(),
            "streamable=true".to_string(),
            "!".to_string(),
            "rtmpsink".to_string(),
            format!("location=\"{}\"", rtmp_url),
        ]
    };

    println!(
        "[LiveStreaming] GStreamer: gst-launch-1.0 -e {}",
        pipeline_args.join(" ")
    );

    let mut child = crate::gst_utils::spawn_pipeline_async(&pipeline_args)?;

    // 等待 3 秒让管道有足够时间初始化
    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

    match child.try_wait() {
        Ok(None) => {
            // 进程仍在运行，管道正常
            println!("[LiveStreaming] GStreamer 管道运行正常");
        }
        Ok(Some(status)) => {
            return Err(format!(
                "GStreamer 进程异常退出: {}。\n\n可能原因：\n1. ZLMediaKit 服务器未运行（端口 {}）\n2. 缺少 GStreamer 插件（rtmpsink 需要 gst-plugins-bad）\n3. 音频设备不可用（wasapisrc/autoaudiosrc）\n4. 编码器不可用（x264enc）\n\n请运行以下命令检查：\n- gst-inspect-1.0 rtmpsink\n- gst-inspect-1.0 x264enc\n- netstat -ano | findstr :{}\n\n管道: gst-launch-1.0 -e {}",
                status,
                state.zlmediakit_rtmp_port,
                state.zlmediakit_rtmp_port,
                pipeline_args.join(" ")
            ));
        }
        Err(e) => {
            return Err(format!(
                "GStreamer 未能成功启动推流: {}。\n管道: gst-launch-1.0 -e {}",
                e,
                pipeline_args.join(" ")
            ));
        }
    }

    {
        let mut processes = state.gst_processes.lock().await;
        processes.insert(config.stream_id.clone(), child);
    }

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
        flv_url: flv_url.clone(),
        ws_flv_url,
        webrtc_url,
        viewers: 0,
        started_at: now,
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
