// 流媒体路由层 - 统一三套流媒体能力
//
// 架构目标：
// - ZLMediaKit 作为唯一流媒体出口（RTSP/RTMP/HTTP-FLV/WebRTC）
// - Rust 内嵌只做"采集→推流到 ZLM"
// - Node.js 只做信令不做流
//
// 当前状态：过渡期，三套并存但通过统一入口管理

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// 流媒体服务类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StreamType {
    TcpMjpeg,      // Rust 内嵌 TCP MJPEG
    Rtmp,          // ZLMediaKit RTMP/FLV
    WebRTC,        // ZLMediaKit WebRTC
    MobileScreen,  // 手机投屏 (WSS 8443)
    RegionWebRTC,  // 区域直播（前端区域流合成 + WebRTC 推流）
}

/// 统一流媒体请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamRequest {
    pub stream_type: StreamType,
    pub action: StreamAction,
    pub stream_id: Option<String>,
    pub config: Option<StreamConfig>,
}

/// 流媒体操作类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StreamAction {
    Start,
    Stop,
    GetStatus,
    GetUrl,
}

/// 统一流媒体配置（兼容 TCP 和 RTMP 两种模式）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StreamConfig {
    pub stream_id: Option<String>,
    pub resolution: Option<String>,
    pub fps: Option<u32>,
    pub bitrate: Option<u32>,
    pub enable_audio: Option<bool>,
    pub enable_system_audio: Option<bool>,
    pub enable_microphone: Option<bool>,
    pub audio_bitrate: Option<u32>,
    pub crop_x: Option<i32>,
    pub crop_y: Option<i32>,
    pub crop_width: Option<u32>,
    pub crop_height: Option<u32>,
    pub window_title: Option<String>,
    pub av_sync_ms: Option<i64>,
}

/// 统一流媒体响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResponse {
    pub success: bool,
    pub stream_type: String,
    pub stream_id: Option<String>,
    pub stream_url: Option<String>,
    pub tcp_url: Option<String>,
    pub mjpeg_url: Option<String>,
    pub flv_url: Option<String>,
    pub ws_flv_url: Option<String>,
    pub webrtc_url: Option<String>,
    pub viewer_count: Option<u32>,
    pub started_at: Option<u64>,
    pub teacher_ip: Option<String>,
    pub port: Option<u16>,
    pub message: String,
}

/// 启动流媒体服务（统一入口）
#[tauri::command]
pub async fn start_stream(
    app_handle: AppHandle,
    stream_type: String,
    config: Option<StreamConfig>,
) -> Result<StreamResponse, String> {
    let cfg = config.unwrap_or_default();
    let stream_id = cfg.stream_id.clone().unwrap_or_else(|| "canvas".to_string());

    match stream_type.as_str() {
        "tcp_mjpeg" => {
            // 调用 Rust 内嵌 TCP MJPEG 直播
            #[cfg(feature = "gstreamer-decoder")]
            {
                let tcp_config = crate::tcp_streaming::TcpLiveConfig {
                    stream_id: stream_id.clone(),
                    resolution: cfg.resolution.clone().unwrap_or_else(|| "1920x1080".to_string()),
                    framerate: cfg.fps.unwrap_or(30),
                    bitrate_kbps: cfg.bitrate.unwrap_or(2500),
                    enable_audio: cfg.enable_audio.unwrap_or(true),
                    enable_system_audio: cfg.enable_system_audio.unwrap_or(true),
                    enable_microphone: cfg.enable_microphone.unwrap_or(false),
                    audio_bitrate_kbps: cfg.audio_bitrate.unwrap_or(128),
                    crop_x: cfg.crop_x.unwrap_or(0),
                    crop_y: cfg.crop_y.unwrap_or(0),
                    crop_width: cfg.crop_width.unwrap_or(1920),
                    crop_height: cfg.crop_height.unwrap_or(1080),
                    window_title: cfg.window_title.clone().unwrap_or_else(|| "实训教学实践系统 - 教师端".to_string()),
                };

                match crate::tcp_streaming::start_tcp_live_streaming(app_handle, tcp_config).await {
                    Ok(info) => Ok(StreamResponse {
                        success: true,
                        stream_type: "tcp_mjpeg".to_string(),
                        stream_id: Some(info.stream_id),
                        stream_url: Some(info.mjpeg_url.clone()),
                        tcp_url: Some(info.tcp_url),
                        mjpeg_url: Some(info.mjpeg_url),
                        flv_url: None,
                        ws_flv_url: None,
                        webrtc_url: None,
                        viewer_count: Some(info.viewer_count),
                        started_at: Some(info.started_at),
                        teacher_ip: Some(info.teacher_ip),
                        port: Some(info.port),
                        message: "TCP H.264 直播已启动".to_string(),
                    }),
                    Err(e) => Err(format!("TCP MJPEG 直播启动失败: {}", e)),
                }
            }
            #[cfg(not(feature = "gstreamer-decoder"))]
            {
                Err("TCP MJPEG 直播功能未启用（缺少 gstreamer-decoder feature）".to_string())
            }
        }
        "rtmp" | "flv" => {
            // 调用 ZLMediaKit RTMP 推流
            #[cfg(feature = "streaming-server")]
            {
                // 确保 ZLMediaKit 已启动
                let is_running = {
                    let zlmediakit_state = app_handle.state::<crate::zlmediakit_manager::ZLMediaKitState>();
                    let process = zlmediakit_state.process.lock().await;
                    process.is_some()
                };
                if !is_running {
                    // 尝试自动启动 ZLMediaKit
                    match crate::zlmediakit_manager::start_zlmediakit(app_handle.clone()).await {
                        Ok(_) => {
                            // 等待初始化
                            tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
                        }
                        Err(e) => {
                            return Err(format!("ZLMediaKit 启动失败: {}", e));
                        }
                    }
                }

                let live_config = crate::live_streaming::LiveStreamConfig {
                    stream_id: stream_id.clone(),
                    resolution: cfg.resolution.clone().unwrap_or_else(|| "1920x1080".to_string()),
                    framerate: cfg.fps.unwrap_or(30),
                    bitrate_kbps: cfg.bitrate.unwrap_or(2500),
                    enable_audio: cfg.enable_audio.unwrap_or(true),
                    enable_system_audio: cfg.enable_system_audio.unwrap_or(true),
                    enable_microphone: cfg.enable_microphone.unwrap_or(false),
                    audio_bitrate_kbps: cfg.audio_bitrate.unwrap_or(128),
                    crop_x: cfg.crop_x.unwrap_or(0),
                    crop_y: cfg.crop_y.unwrap_or(0),
                    crop_width: cfg.crop_width.unwrap_or(1920),
                    crop_height: cfg.crop_height.unwrap_or(1080),
                    window_crop_x: 0,
                    window_crop_y: 0,
                    window_crop_width: 0,
                    window_crop_height: 0,
                    window_content_width: 0,
                    window_content_height: 0,
                    cinema_mode: false,
                    av_sync_ms: cfg.av_sync_ms.unwrap_or(0),
                };

                match crate::live_streaming::start_canvas_live_streaming(app_handle, live_config).await {
                    Ok(info) => Ok(StreamResponse {
                        success: true,
                        stream_type: stream_type.clone(),
                        stream_id: Some(info.stream_id),
                        stream_url: Some(info.flv_url.clone()),
                        tcp_url: None,
                        mjpeg_url: None,
                        flv_url: Some(info.flv_url),
                        ws_flv_url: Some(info.ws_flv_url),
                        webrtc_url: Some(info.webrtc_url),
                        viewer_count: Some(info.viewers),
                        started_at: Some(info.started_at),
                        teacher_ip: None,
                        port: None,
                        message: "RTMP 直播已启动".to_string(),
                    }),
                    Err(e) => Err(format!("RTMP 直播启动失败: {}", e)),
                }
            }
            #[cfg(not(feature = "streaming-server"))]
            {
                Err("RTMP/FLV 流媒体功能未启用（缺少 streaming-server feature）".to_string())
            }
        }
        "webrtc" => {
            // WebRTC 使用 Node.js 信令 + ZLMediaKit 媒体流
            let cfg = crate::network_config::get_config();
            let ws_url = crate::network_config::get_service_url("websocket", "ws");
            Ok(StreamResponse {
                success: true,
                stream_type: "webrtc".to_string(),
                stream_id: Some(stream_id),
                stream_url: Some(format!("{}/webrtc", ws_url)),
                tcp_url: None,
                mjpeg_url: None,
                flv_url: None,
                ws_flv_url: None,
                webrtc_url: Some(format!("{}/webrtc", ws_url)),
                viewer_count: None,
                started_at: None,
                teacher_ip: None,
                port: Some(cfg.server.ws_port),
                message: "WebRTC 信令已就绪".to_string(),
            })
        }
        "region_webrtc" => {
            // 区域直播：前端区域流合成 + WebRTC 推流到 ZLMediaKit
            // 后端只需创建流元信息，实际推流由前端完成
            let meta = crate::stream_proxy::proxy_webrtc_push(
                app_handle,
                stream_id.clone(),
                Some(crate::stream_proxy::WebRTCPushOptions {
                    app: Some("live".to_string()),
                    enable_audio: cfg.enable_audio,
                    enable_video: Some(true),
                    timeout_sec: None,
                }),
            ).await?;

            Ok(StreamResponse {
                success: true,
                stream_type: "region_webrtc".to_string(),
                stream_id: Some(meta.id),
                stream_url: Some(meta.source_url.clone()),
                tcp_url: None,
                mjpeg_url: None,
                flv_url: Some(meta.flv_url.clone()),
                ws_flv_url: Some(meta.ws_flv_url.clone()),
                webrtc_url: Some(meta.webrtc_url.clone()),
                viewer_count: Some(0),
                started_at: Some(meta.created_at),
                teacher_ip: None,
                port: None,
                message: "区域直播已就绪，等待前端推流".to_string(),
            })
        }
        _ => Err(format!("不支持的流媒体类型: {}", stream_type)),
    }
}

/// 停止流媒体服务（统一入口）
#[tauri::command]
pub async fn stop_stream(
    app_handle: AppHandle,
    stream_type: String,
    stream_id: Option<String>,
) -> Result<StreamResponse, String> {
    let sid = stream_id.unwrap_or_else(|| "canvas".to_string());

    match stream_type.as_str() {
        "tcp_mjpeg" => {
            #[cfg(feature = "gstreamer-decoder")]
            {
                match crate::tcp_streaming::stop_tcp_live_streaming(app_handle, sid.clone()).await {
                    Ok(_) => Ok(StreamResponse {
                        success: true,
                        stream_type: "tcp_mjpeg".to_string(),
                        stream_id: Some(sid),
                        stream_url: None,
                        tcp_url: None,
                        mjpeg_url: None,
                        flv_url: None,
                        ws_flv_url: None,
                        webrtc_url: None,
                        viewer_count: None,
                        started_at: None,
                        teacher_ip: None,
                        port: None,
                        message: "TCP MJPEG 直播已停止".to_string(),
                    }),
                    Err(e) => Err(format!("停止 TCP MJPEG 直播失败: {}", e)),
                }
            }
            #[cfg(not(feature = "gstreamer-decoder"))]
            {
                Err("TCP MJPEG 直播功能未启用".to_string())
            }
        }
        "rtmp" | "flv" => {
            #[cfg(feature = "streaming-server")]
            {
                match crate::live_streaming::stop_canvas_live_streaming(app_handle, sid.clone()).await {
                    Ok(_) => Ok(StreamResponse {
                        success: true,
                        stream_type: stream_type.clone(),
                        stream_id: Some(sid),
                        stream_url: None,
                        tcp_url: None,
                        mjpeg_url: None,
                        flv_url: None,
                        ws_flv_url: None,
                        webrtc_url: None,
                        viewer_count: None,
                        started_at: None,
                        teacher_ip: None,
                        port: None,
                        message: format!("{} 直播已停止", stream_type.to_uppercase()),
                    }),
                    Err(e) => Err(format!("停止 {} 直播失败: {}", stream_type, e)),
                }
            }
            #[cfg(not(feature = "streaming-server"))]
            {
                Err("RTMP/FLV 流媒体功能未启用".to_string())
            }
        }
        "webrtc" => {
            Ok(StreamResponse {
                success: true,
                stream_type: "webrtc".to_string(),
                stream_id: Some(sid),
                stream_url: None,
                tcp_url: None,
                mjpeg_url: None,
                flv_url: None,
                ws_flv_url: None,
                webrtc_url: None,
                viewer_count: None,
                started_at: None,
                teacher_ip: None,
                port: None,
                message: "WebRTC 信令已停止".to_string(),
            })
        }
        "region_webrtc" => {
            // 区域直播：前端推流，后端只需清理流元信息
            match crate::stream_proxy::stop_stream_proxy(app_handle, sid.clone()).await {
                Ok(_) => Ok(StreamResponse {
                    success: true,
                    stream_type: "region_webrtc".to_string(),
                    stream_id: Some(sid),
                    stream_url: None,
                    tcp_url: None,
                    mjpeg_url: None,
                    flv_url: None,
                    ws_flv_url: None,
                    webrtc_url: None,
                    viewer_count: None,
                    started_at: None,
                    teacher_ip: None,
                    port: None,
                    message: "区域直播已停止".to_string(),
                }),
                Err(e) => Err(format!("停止区域直播失败: {}", e)),
            }
        }
        _ => Err(format!("不支持的流媒体类型: {}", stream_type)),
    }
}

/// 获取流媒体状态（统一入口）
#[tauri::command]
pub async fn get_stream_status(
    app_handle: AppHandle,
    stream_type: String,
    stream_id: Option<String>,
) -> Result<StreamResponse, String> {
    let sid = stream_id.unwrap_or_else(|| "canvas".to_string());

    match stream_type.as_str() {
        "tcp_mjpeg" => {
            #[cfg(feature = "gstreamer-decoder")]
            {
                match crate::tcp_streaming::get_tcp_live_stream_info(app_handle, sid.clone()) {
                    Ok(info) => Ok(StreamResponse {
                        success: true,
                        stream_type: "tcp_mjpeg".to_string(),
                        stream_id: Some(info.stream_id),
                        stream_url: Some(info.mjpeg_url.clone()),
                        tcp_url: Some(info.tcp_url.clone()),
                        mjpeg_url: Some(info.mjpeg_url),
                        flv_url: None,
                        ws_flv_url: None,
                        webrtc_url: None,
                        viewer_count: Some(info.viewer_count),
                        started_at: Some(info.started_at),
                        teacher_ip: Some(info.teacher_ip),
                        port: Some(info.port),
                        message: format!("TCP MJPEG 直播 {}", info.status),
                    }),
                    Err(_) => Ok(StreamResponse {
                        success: false,
                        stream_type: "tcp_mjpeg".to_string(),
                        stream_id: Some(sid),
                        stream_url: None,
                        tcp_url: None,
                        mjpeg_url: None,
                        flv_url: None,
                        ws_flv_url: None,
                        webrtc_url: None,
                        viewer_count: Some(0),
                        started_at: None,
                        teacher_ip: None,
                        port: None,
                        message: "TCP MJPEG 直播未运行".to_string(),
                    }),
                }
            }
            #[cfg(not(feature = "gstreamer-decoder"))]
            {
                Err("TCP MJPEG 直播功能未启用".to_string())
            }
        }
        "rtmp" | "flv" => {
            #[cfg(feature = "streaming-server")]
            {
                match crate::live_streaming::get_live_stream_info(app_handle, sid.clone()).await {
                    Ok(info) => Ok(StreamResponse {
                        success: true,
                        stream_type: stream_type.clone(),
                        stream_id: Some(info.stream_id.clone()),
                        stream_url: Some(info.flv_url.clone()),
                        tcp_url: None,
                        mjpeg_url: None,
                        flv_url: Some(info.flv_url),
                        ws_flv_url: Some(info.ws_flv_url),
                        webrtc_url: Some(info.webrtc_url),
                        viewer_count: Some(info.viewers),
                        started_at: Some(info.started_at),
                        teacher_ip: None,
                        port: None,
                        message: format!("RTMP 直播 {}", info.status),
                    }),
                    Err(_) => Ok(StreamResponse {
                        success: false,
                        stream_type: stream_type.clone(),
                        stream_id: Some(sid),
                        stream_url: None,
                        tcp_url: None,
                        mjpeg_url: None,
                        flv_url: None,
                        ws_flv_url: None,
                        webrtc_url: None,
                        viewer_count: Some(0),
                        started_at: None,
                        teacher_ip: None,
                        port: None,
                        message: "RTMP 直播未运行".to_string(),
                    }),
                }
            }
            #[cfg(not(feature = "streaming-server"))]
            {
                Err("RTMP/FLV 流媒体功能未启用".to_string())
            }
        }
        "webrtc" => {
            // WebRTC 状态通过 Node.js 信令服务器获取
            let ws_url = crate::network_config::get_service_url("websocket", "ws");
            let cfg = crate::network_config::get_config();
            Ok(StreamResponse {
                success: true,
                stream_type: "webrtc".to_string(),
                stream_id: Some(sid),
                stream_url: Some(format!("{}/webrtc", ws_url)),
                tcp_url: None,
                mjpeg_url: None,
                flv_url: None,
                ws_flv_url: None,
                webrtc_url: Some(format!("{}/webrtc", ws_url)),
                viewer_count: None,
                started_at: None,
                teacher_ip: None,
                port: Some(cfg.server.ws_port),
                message: "WebRTC 信令就绪".to_string(),
            })
        }
        _ => Err(format!("不支持的流媒体类型: {}", stream_type)),
    }
}
