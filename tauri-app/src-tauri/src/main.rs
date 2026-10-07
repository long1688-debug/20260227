// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// 5 个角色二进制（teacher/student/server/receiver/license）共用此源码，
// 通过互斥 role-* feature 按需编译。对当前角色"从未使用"的代码往往是
// 其他角色的功能代码（例如 teacher 端不引用的 receiver 命令），不可删除，
// 故在 crate 根统一允许 dead_code，避免结构性误报。
#![allow(dead_code)]

// ===== 音频（通用） =====
mod audio_capture;
mod audio_device;
mod audio_processor;
mod network_config;

// ===== 教师端/服务端共用：PTZ + ONVIF =====
#[cfg(feature = "ptz")]
mod camera_discovery;
#[cfg(feature = "ptz")]
mod onvif_discovery;
#[cfg(feature = "ptz")]
mod ptz;
#[cfg(feature = "ptz")]
mod ptz_commands;

// ===== 教师端：AI 跟踪 =====
#[cfg(feature = "ptz-ai-track")]
mod ai_tracker;

// ===== 教师端/服务端：采集设备 =====
#[cfg(feature = "capture-device")]
mod capture_device;

// ===== 教师端：火焰/烟雾检测 =====
#[cfg(feature = "fire-detection")]
mod fire_detection;

// ===== 通用核心 =====
mod commands;
mod document_converter;
mod gst_utils;
mod license;
mod media_codec;
mod models;
mod platform_detector;
mod rtsp_stream;
mod rtsp_validator;
mod video_layout;
mod utils;

// ===== 接收端专用 =====
#[cfg(any(feature = "receiver-ui", feature = "toolbar"))]
mod receiver_commands;
#[cfg(feature = "receiver-ui")]
mod pipe_server;
#[cfg(feature = "toolbar")]
mod toolbar_eval;

// ===== 网络发现（按角色启用不同方向） =====
mod udp_discovery;

// ===== 录制管理（教师端） =====
#[cfg(feature = "recording")]
mod frame_recording;
#[cfg(feature = "recording")]
mod recording_manager;
#[cfg(feature = "recording")]
mod recording_markers;

// ===== RTSP 解析（教师端/服务端） =====
#[cfg(feature = "ptz")]
mod rtsp_resolver;

// ===== 服务端：后端服务器管理 =====
#[cfg(feature = "server-manage")]
mod server_manager;

// ===== 服务注册表（统一服务编排） =====
mod service_registry;

// ===== 语音识别（教师端/学生端/接收端） =====
#[cfg(feature = "speech")]
mod speech_recognition;
#[cfg(feature = "speech")]
mod whisper_wrapper;

// ===== QA 模型推理（教师端） =====
#[cfg(feature = "role-teacher")]
mod qa_model;
#[cfg(feature = "role-teacher")]
mod ollama;
#[cfg(feature = "role-teacher")]
mod ollama_client;

// ===== 流媒体代理（教师端/服务端） =====
#[cfg(feature = "streaming-server")]
mod stream_proxy;
#[cfg(feature = "streaming-server")]
mod zlmediakit_manager;
#[cfg(feature = "streaming-server")]
mod stream_router;

// ===== 直播推流（教师端/服务端） =====
#[cfg(feature = "streaming-server")]
mod live_streaming;

// ===== TCP 直播推流（教师端/服务端，需GStreamer） =====
#[cfg(feature = "streaming-server")]
mod tcp_streaming;

// ===== H.264 TCP 客户端（接收端用，无需GStreamer） =====
mod h264_tcp_client;

// ===== 字幕（教师端） =====
#[cfg(feature = "subtitle")]
mod video_subtitle;

// ===== TTS（教师端） =====
#[cfg(feature = "tts")]
mod tts_service;

// ===== WebRTC（教师端，已废弃，使用 Node.js ws://8080/webrtc 替代） =====
#[cfg(feature = "webrtc")]
#[allow(dead_code)]
mod webrtc_service;

// ===== 虚拟摄像头（教师端） =====
#[cfg(feature = "virtual-camera")]
mod virtual_camera;

// ===== 视觉分析 + AI 推理（教师端/服务端） =====
#[cfg(feature = "ai-vision")]
mod vision_service;
#[cfg(feature = "ai-vision")]
mod python_inference_manager;
#[cfg(feature = "ai-vision")]
mod pose_estimator;
#[cfg(feature = "ai-vision")]
mod background_segmentation;
#[cfg(feature = "ai-vision")]
mod gpu_semaphore;

// ===== GPU 类型检测（公共模块，所有角色可用） =====
mod gpu_detector;

// ===== 低延迟播放器（学生端/接收端） =====
#[cfg(feature = "low-latency-player")]
mod low_latency_player;

// ===== 手机屏幕投屏（教师端） =====
#[cfg(feature = "mobile-screen")]
mod mobile_screen;

// ===== H.264 流媒体接收服务（教师端，替代 JPEG 推流方案） =====
#[cfg(feature = "role-teacher")]
mod h264_stream_service;

// ===== 移动操控（安卓端远程操控教师端，教师端独有） =====
#[cfg(feature = "role-teacher")]
mod mobile_control;

// ===== 移动操控重写：协议 + 会话状态机（P1 骨架，纯逻辑） =====
#[cfg(feature = "role-teacher")]
mod mc_protocol;
#[cfg(feature = "role-teacher")]
mod mc_session;
// ===== 移动操控重写：下行推流（P2 教师端桌面 → 手机） =====
#[cfg(feature = "role-teacher")]
mod mc_downlink;
// ===== 移动操控重写：协议 I/O 增量帧解析 =====
#[cfg(feature = "role-teacher")]
mod mc_wire;
// ===== 移动操控重写：下行 TCP 服务（教师端 → 安卓端） =====
#[cfg(feature = "role-teacher")]
mod mc_server;
// ===== 移动操控重写：上行解码（手机 → 教师端原生窗口） =====
#[cfg(feature = "role-teacher")]
mod mc_uplink;
// 移动操控统一日志宏：输出到 stdout + 同步落盘到 %TEMP%\mc_debug.log，
// 让我能一次拿到完整排障上下文（真机联调用）。
#[macro_export]
macro_rules! mc_out {
    ($($t:tt)*) => {{
        let s = format!($($t)*);
        crate::mobile_control::dev_log_append(&s);
    }};
}

// ===== 移动操控重写：批注（手机 → 教师端矢量图元） =====
#[cfg(feature = "role-teacher")]
mod mc_annotation;
#[cfg(feature = "role-teacher")]
mod mc_annotation_win;

// ===== AirPlay（教师端） =====
#[cfg(feature = "airplay")]
mod airplay_service;

// ===== 电源管理 =====
#[cfg(feature = "power-ctrl")]
mod power_management;
#[cfg(feature = "power-receiver")]
mod power_command_handler;

// ===== 摄像机数据库（教师端/服务端） =====
#[cfg(feature = "camera-db")]
mod camera_database;

// ===== 音频采集通用 Use =====
use audio_capture::*;
use audio_device::*;

// ===== 采集设备 Use =====
#[cfg(feature = "capture-device")]
use capture_device::*;

use commands::*;
use document_converter::*;
use license::*;
use udp_discovery::*;

// ===== PTZ 相关 Use =====
#[cfg(feature = "ptz")]
use ptz_commands::*;
#[cfg(feature = "ptz")]
use ptz::PtzDeviceManager;

// ===== AI 跟踪 Use =====
#[cfg(feature = "ptz-ai-track")]
use ai_tracker::AiTracker;

// ===== 服务端管理 Use =====
#[cfg(feature = "server-manage")]
use server_manager::*;

// ===== 接收端 Use =====
#[cfg(feature = "receiver-ui")]
use receiver_commands::*;

// ===== 低延迟播放器 Use =====
#[cfg(feature = "low-latency-player")]
use low_latency_player::{
    llp_get_active_sessions, llp_get_session_info, llp_pause_playback, llp_resume_playback,
    llp_start_playback, llp_stop_playback, LowLatencyPlayer,
};

// ===== 录制管理 Use =====
#[cfg(feature = "recording")]
use recording_manager::*;
#[cfg(feature = "recording")]
use recording_markers::*;
#[cfg(feature = "recording")]
use frame_recording::*;

// ===== 语音识别 Use =====
#[cfg(feature = "speech")]
use speech_recognition::*;
#[cfg(feature = "speech")]
use whisper_wrapper::*;

// ===== QA 模型 Use =====
#[cfg(feature = "role-teacher")]
use qa_model::*;

// ===== RTSP 流 Use =====
// rtsp_validator 命令仅在 streaming-server（teacher/server）下注册
#[cfg(feature = "streaming-server")]
use rtsp_validator::*;
// ptz feature（teacher/server）下同名命令由 ptz_commands 提供；无 ptz 且有 receive 能力的
// 角色（student/receiver）走 rtsp_stream；license 不需要
#[cfg(all(not(feature = "ptz"), feature = "streaming-receive"))]
use rtsp_stream::*;

// ===== 流媒体代理 Use =====
#[cfg(feature = "streaming-server")]
use stream_proxy::*;
#[cfg(feature = "streaming-server")]
use zlmediakit_manager::*;

// ===== 直播推流 Use =====
#[cfg(feature = "streaming-server")]
use live_streaming::*;

// ===== TCP 直播 Use =====
#[cfg(feature = "streaming-server")]
use tcp_streaming::{
    connect_to_tcp_live, get_all_tcp_live_streams, get_tcp_live_stream_info,
    get_tcp_live_viewers, start_tcp_live_streaming, stop_tcp_live_streaming, test_tcp_live_connection,
    TcpStreamingState,
};

// ===== H.264 TCP 客户端 Use =====
use h264_tcp_client::{start_h264_tcp_client, stop_h264_tcp_client, H264ClientState};

// ===== TTS Use =====
#[cfg(feature = "tts")]
use tts_service::*;

// ===== 虚拟摄像头 Use =====
#[cfg(feature = "virtual-camera")]
use virtual_camera::*;

// ===== WebRTC Use =====
#[cfg(feature = "webrtc")]
use webrtc_service::*;

// ===== 视觉分析 Use =====
#[cfg(feature = "ai-vision")]
use vision_service::*;
#[cfg(feature = "ai-vision")]
use python_inference_manager::*;
#[cfg(feature = "ai-vision")]
use pose_estimator::*;
#[cfg(feature = "ai-vision")]
use background_segmentation::*;
#[cfg(feature = "ai-vision")]
use gpu_semaphore::*;

// GPU 检测公共 use（所有角色可用）
use gpu_detector::{detect_gpu, get_gpu_info, GpuInfoCache};

// ===== 火焰检测 Use =====
#[cfg(feature = "fire-detection")]
use fire_detection::*;

// ===== 电源管理 Use =====
#[cfg(feature = "power-ctrl")]
use power_management::*;
#[cfg(feature = "power-receiver")]
use power_command_handler::*;

// ===== 手机投屏 Use =====
#[cfg(feature = "mobile-screen")]
use mobile_screen::*;

// ===== H.264 流媒体接收 Use =====
#[cfg(feature = "role-teacher")]
use h264_stream_service::*;

// ===== AirPlay Use =====
#[cfg(feature = "airplay")]
use airplay_service::*;

// ===== 摄像机数据库 Use =====
#[cfg(feature = "camera-db")]
use camera_database::*;
#[cfg(feature = "ptz")]
use rtsp_resolver::*;
#[cfg(feature = "subtitle")]
use video_subtitle::*;

// ===== 通用状态 Use =====
use media_codec::*;
use models::*;
use platform_detector::*;
use video_layout::*;
use utils::video_naming::generate_video_filename_cmd;
use utils::video_policy::VideoPolicyState;
#[cfg(any(feature = "role-teacher", feature = "role-server"))]
use utils::video_policy::{
    append_video_blob_chunk, begin_video_blob_file, delete_recorded_video, finish_video_blob_file,
    get_cleanup_policy, list_recorded_videos, save_preview_video_blob, set_cleanup_policy,
};
use utils::file_share_server::{
    get_file_share_server_info, start_file_share_server, stop_file_share_server, FileShareServerState,
};

// ===== 标准库 / 外部 crate =====
use tauri::Manager;

// ===== 主程序入口 =====
fn get_local_ip_address() -> Option<String> {
    Some(crate::network_config::get_local_ip())
}

/// 检测并配置内嵌的 GStreamer 运行时（随安装包分发，无需系统预装）
#[cfg(all(target_os = "windows", feature = "gstreamer-decoder"))]
fn setup_bundled_gstreamer() {
    use std::path::PathBuf;

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    // 1. 检查 exe 同级目录是否有 GStreamer 核心 DLL
    let gst_core_dll = exe_dir.join("gstreamer-1.0-0.dll");
    if !gst_core_dll.exists() {
        return;
    }

    // 2. 设置 GST_PLUGIN_SYSTEM_PATH_1_0 指向插件目录
    let plugin_path = exe_dir.join("lib").join("gstreamer-1.0");
    if plugin_path.is_dir() {
        std::env::set_var("GST_PLUGIN_SYSTEM_PATH_1_0", plugin_path.to_string_lossy().to_string());
        eprintln!("[GStreamer] 使用内嵌插件目录: {}", plugin_path.display());
    }

    // DLL 在 exe 同级目录, Windows 自动加载, 无需修改 PATH
    eprintln!("[GStreamer] 内嵌运行时配置完成（目标机无需预装 GStreamer）");
}

/// 检测并静默安装 Visual C++ Redistributable（全新电脑首次运行时需此依赖）
#[cfg(target_os = "windows")]
fn ensure_vc_redist_installed() {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::process::Command;

    // 通过注册表判断 VC++ 2015-2022 Redist 是否已安装（x64）
    let installed = Command::new("reg")
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64",
            "/v", "Installed",
            "/reg:64",
        ])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output()
        .map(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            text.contains("0x1")
        })
        .unwrap_or(false);

    if installed {
        return;
    }

    // 随包 vc_redist.x64.exe 位于 exe 同级目录
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let vc_redist = exe_dir.join("vc_redist.x64.exe");

    if !vc_redist.is_file() {
        eprintln!("[VC++ Redist] 警告: 未找到随包 vc_redist.x64.exe，跳过自动安装");
        return;
    }

    eprintln!(
        "[VC++ Redist] 检测到系统未安装 VC++ Redist，正在静默安装..."
    );
    let result = Command::new(&vc_redist)
        .args(["/install", "/quiet", "/norestart"])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .spawn();

    match result {
        Ok(mut child) => {
            // 等待安装完成，最多 120 秒
            let start = std::time::Instant::now();
            let timeout = std::time::Duration::from_secs(120);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) if status.success() => {
                        eprintln!("[VC++ Redist] 静默安装成功");
                        break;
                    }
                    Ok(Some(_)) => {
                        eprintln!("[VC++ Redist] 静默安装返回非零，可能已安装或需重启");
                        break;
                    }
                    Ok(None) if start.elapsed() < timeout => {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    Ok(None) => {
                        eprintln!("[VC++ Redist] 静默安装超时（120s），继续启动...");
                        break;
                    }
                    Err(e) => {
                        eprintln!("[VC++ Redist] 检查安装状态失败: {}", e);
                        break;
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("[VC++ Redist] 启动安装失败: {}", e);
        }
    }
}

fn main() {
    if let Err(e) = run_app() {
        eprintln!("[FATAL] 应用程序启动失败: {}", e);
        #[cfg(target_os = "windows")]
        show_error_dialog("启动失败", &format!("应用程序无法启动：\n\n{}\n\n请查看日志文件获取详细信息。", e));
        std::process::exit(1);
    }
}

fn run_app() -> Result<(), Box<dyn std::error::Error>> {
    // 确保 VC++ Redistributable 已安装（全新电脑首次运行需要）
    #[cfg(target_os = "windows")]
    ensure_vc_redist_installed();

    // GPU 类型检测（启动时一次，结果供 ONNX EP / 编码器 / 并发数等消费）
    let gpu_info = detect_gpu();
    let gpu_info_for_setup = gpu_info.clone();

    // 初始化 GStreamer 运行时（全局只需一次）
    #[cfg(feature = "gstreamer-decoder")]
    {
        setup_bundled_gstreamer();

        std::env::set_var(
            "GST_PLUGIN_FEATURE_RANK",
            "d3d11h264dec:NONE,d3d11h264device1dec:NONE,d3d11h264device2dec:NONE,\
             d3d12h264dec:NONE,d3d12h264device1dec:NONE,d3d12h264device2dec:NONE,\
             d3d11h265dec:NONE,d3d11h265device1dec:NONE,d3d11h265device2dec:NONE,\
             d3d12h265dec:NONE,d3d12h264device1dec:NONE,d3d12h264device2dec:NONE,\
             mf_h264dec:NONE,mfh264dec:NONE,mfh265dec:NONE,\
             python:NONE",
        );
        gstreamer::init().map_err(|e| format!("GStreamer初始化失败: {}", e))?;
        eprintln!("[Main] GStreamer 全局初始化完成");
    }

    // 初始化日志系统
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();

    // 环境诊断（仅在发布模式且首次运行时）
    #[cfg(not(debug_assertions))]
    {
        if std::env::var("SKIP_ENV_CHECK").is_err() {
            run_environment_check()?;
        }
    }

    // 解析命令行参数
    let args: Vec<String> = std::env::args().collect();
    let mut start_as_student = false;
    let mut start_as_server = false;
    let mut start_as_license = false;
    let mut start_as_receiver = false;
    let mut start_as_vms = false;

    // 首先检查环境变量（用于 dev 模式绕过命令行参数传递问题）
    if let Ok(mode) = std::env::var("TAURI_APP_MODE") {
        match mode.as_str() {
            "student" => start_as_student = true,
            "server" => start_as_server = true,
            "license" => start_as_license = true,
            "receiver" => start_as_receiver = true,
            "vms" => start_as_vms = true,
            _ => {}
        }
    }

    // 然后检查命令行参数（用于生产模式）
    if !start_as_student && !start_as_server && !start_as_license && !start_as_receiver && !start_as_vms {
        for arg in args.iter() {
            if arg == "--student" || arg == "-s" {
                start_as_student = true;
                break;
            }
            if arg == "--server" {
                start_as_server = true;
                break;
            }
            if arg == "--license" {
                start_as_license = true;
                break;
            }
            if arg == "--receiver" || arg == "-r" {
                start_as_receiver = true;
                break;
            }
            if arg == "--vms" {
                start_as_vms = true;
                break;
            }
        }
    }

    // ===== 构建 Tauri Builder =====
    let mut builder = tauri::Builder::default()
        .manage(AudioCaptureState::new())
        .manage(MultiCodecManager::new())
        .manage(VideoPolicyState::new())
        .manage(AudioDeviceState::new())
        .manage(service_registry::ServiceRegistryState::new())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(GpuInfoCache::new());

    // 服务端管理状态（教师端/服务端）
    #[cfg(feature = "server-manage")]
    {
        builder = builder.manage(ServerState::default());
    }

    // 流媒体代理状态（教师端/服务端）
    #[cfg(feature = "streaming-server")]
    {
        builder = builder.manage(StreamState::new());
    }

    // 字幕处理状态（教师端）
    #[cfg(feature = "subtitle")]
    {
        builder = builder.manage(VideoAudioCaptureState::new());
    }

    // ===== 教师端/服务端共用状态 =====
    #[cfg(feature = "ptz")]
    {
        builder = builder.manage(PtzDeviceManager::new());
    }
    #[cfg(feature = "ptz-ai-track")]
    {
        builder = builder.manage(AiTracker::new());
    }
    #[cfg(feature = "ai-vision")]
    {
        builder = builder.manage(PoseEstimator::new());
    }
    #[cfg(feature = "camera-db")]
    {
        // 摄像机数据库将在 setup 中初始化
    }

    // ===== 录制管理（教师端） =====
    #[cfg(feature = "recording")]
    {
        builder = builder
            .manage(RecordingManager::new())
            .manage(MarkerManager::new())
            .manage(FrameRecordingManager::new());
    }

    // ===== 接收端状态 =====
    #[cfg(feature = "receiver-ui")]
    {
        builder = builder.manage(receiver_commands::DesktopRecordingState::new());
    }

    // ===== 采集设备状态（教师端/服务端） =====
    #[cfg(feature = "capture-device")]
    {
        builder = builder.manage(CaptureDeviceManager::new());
    }

    // ===== ZLMediaKit（教师端/服务端） =====
    #[cfg(feature = "streaming-server")]
    {
        builder = builder
            .manage(ZLMediaKitState::new())
            .manage(LiveStreamingState::new())
            .manage(TcpStreamingState::new());
    }

    builder = builder.manage(H264ClientState::default());

    // ===== WebRTC（教师端） =====
    #[cfg(feature = "webrtc")]
    {
        builder = builder.manage(WebRTCServiceState::new());
    }

    // ===== 虚拟摄像头（教师端） =====
    #[cfg(feature = "virtual-camera")]
    {
        builder = builder.manage(VirtualCameraState::new());
    }

    // ===== 视觉分析 + AI（教师端/服务端） =====
    #[cfg(feature = "ai-vision")]
    {
        let gpu_concurrency = gpu_info.gpu_type.recommended_gpu_concurrency();
        println!("[Main] GPU 并发推理数: {} (type={:?})", gpu_concurrency, gpu_info.gpu_type);
        builder = builder
            .manage(VisionServiceState::new())
            .manage(PythonInferenceState::new())
            .manage(SegmentationState::new())
            .manage(GpuSemaphoreState::new(gpu_concurrency));
    }

    // ===== 低延迟播放器（教师端/学生端/接收端） =====
    #[cfg(feature = "low-latency-player")]
    {
        // 帧数据广播通道：LLP 解码出的每帧以 base64 JPEG 发布，教师端 AI 跟踪消费者订阅。
        // 必须与 LLP 一起注册，否则 llp_start_playback 会因缺少 state 直接失败。
        let (frame_tx, _frame_rx) = tokio::sync::broadcast::channel::<String>(64);
        builder = builder
            .manage(std::sync::Mutex::new(LowLatencyPlayer::new()))
            .manage(frame_tx);
    }

    // ===== 手机投屏（教师端） =====
    #[cfg(feature = "mobile-screen")]
    {
        builder = builder.manage(MobileScreenState::new());
    }

    // ===== H.264 流媒体接收服务（教师端） =====
    #[cfg(feature = "role-teacher")]
    {
        // H.264 流媒体服务使用全局状态，无需额外 manage
    }

    // ===== AirPlay（教师端） =====
    #[cfg(feature = "airplay")]
    {
        builder = builder.manage(AirPlayState::new());
    }

    // ===== 语音识别（教师端/学生端/接收端） =====
    #[cfg(feature = "speech")]
    {
        builder = builder
            .manage(SpeechRecognitionState::new())
            .manage(WhisperState::new());
    }

    // ===== QA 模型推理（教师端） =====
    #[cfg(feature = "role-teacher")]
    {
        builder = builder.manage(init_qa_model_state());
    }

    // ===== 电源管理（教师端） =====
    #[cfg(feature = "power-ctrl")]
    {
        builder = builder.manage(PowerManagementState::new());
    }

    // ===== UDP 发现 =====
    builder = builder.manage(udp_discovery::DiscoveryManager::new());

    // ===== 文件分享服务器 =====
    builder = builder.manage(FileShareServerState::new());

    #[cfg(feature = "role-teacher")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
        get_gpu_info,
        network_config::get_network_config,
        network_config::refresh_network_config,
        start_auto_discovery,
        stop_auto_discovery,
        get_discovered_servers,
        get_best_server_address,
        minimize_window,
        maximize_window,
        close_window,
        exit_application,
        get_settings,
        save_settings,
        get_default_recording_path,
        select_directory,
        get_machine_code,
        get_registration_status,
        activate_registration,
        deactivate_registration,
        verify_license_offline,
        generate_registration_codes,
        list_registration_codes,
        revoke_registration_code,
        import_registration_codes,
        export_registration_codes,
        get_system_info,
        check_port_available,
        read_file,
        write_file,
        write_binary_file,
        file_exists,
        create_dir,
        list_models,
        download_model,
        download_segmentation_model,
        delete_model,
        clear_model_cache,
        download_reid_model,
        check_reid_model,
        start_audio_capture,
        stop_audio_capture,
        get_audio_capture_status,
        get_audio_devices,
        get_input_devices,
        get_platform_info,
        is_touch_device,
        get_linux_distro,
        get_device_model,
        check_gpu_acceleration,
        convert_document_to_pdf,
        detect_hardware_acceleration,
        save_layout,
        load_layout,
        list_saved_layouts,
        delete_layout,
        export_layout,
        import_layout,
        generate_video_filename_cmd,
        begin_video_blob_file,
        append_video_blob_chunk,
        finish_video_blob_file,
        save_preview_video_blob,
        start_file_share_server,
        stop_file_share_server,
        get_file_share_server_info,
        get_app_version,
        start_backend_server,
        stop_backend_server,
        check_backend_status,
        start_zlmediakit,
        stop_zlmediakit,
        check_zlmediakit_status,
        add_rtsp_proxy,
        remove_rtsp_proxy,
        proxy_local_video,
        proxy_network_stream,
        stop_stream_proxy,
        control_stream_audio,
        get_active_streams,
        check_stream_status,
        start_canvas_live_streaming,
        stop_canvas_live_streaming,
        get_live_stream_info,
        get_all_live_streams,
        validate_rtsp_address,
        try_multiple_rtsp_templates_cmd,
        start_tcp_live_streaming,
        stop_tcp_live_streaming,
        get_tcp_live_stream_info,
        get_all_tcp_live_streams,
        get_tcp_live_viewers,
        connect_to_tcp_live,
        test_tcp_live_connection,
        start_h264_tcp_client,
        stop_h264_tcp_client,
        init_camera_database,
        save_camera_config,
        get_all_cameras,
        get_camera_by_id,
        delete_camera_config,
        update_camera_status,
        get_online_camera_count,
        get_offline_camera_count,
        start_camera_status_monitor,
        proxy_webrtc_push,
        proxy_local_camera,
        list_capture_devices,
        start_capture_device,
        stop_capture_device,
        scanner_take_photo,
        set_scanner_configuration,
        list_recorded_videos,
        delete_recorded_video,
        get_cleanup_policy,
        set_cleanup_policy,
        proxy_mobile_screen,
        register_mobile_connection,
        mobile_heartbeat,
        disconnect_mobile,
        get_mobile_connections,
        ptz_move_absolute,
        ptz_move_click,
        ptz_zoom_to_region,
        ptz_absolute_zoom,
        ptz_relative_move,
        ptz_continuous_move,
        ptz_stop,
        ptz_goto_preset,
        ptz_register_device,
        register_onvif_device_with_rtsp,
        ptz_get_presets,
        ptz_set_preset,
        ptz_remove_preset,
        ptz_set_speed,
        ptz_set_invert_tilt,
        ptz_set_invert_pan,
        ptz_list_devices,
        check_ptz_capability,
        get_camera_details,
        update_camera_config,
        remove_camera_device,
        get_onvif_stream_uri,
        get_device_rtsp_url,
        set_device_rtsp_url,
        try_common_rtsp_templates,
        probe_rtsp_connection,
        detect_onvif_services,
        test_onvif_connection,
        diagnose_onvif_flow,
        test_tcp_connection,
        ptz_get_current_position,
        ptz_get_device_info,
        ptz_start_cruise,
        ptz_stop_cruise,
        ptz_goto_home,
        ptz_quick_register,
        ptz_get_device_fov,
        ptz_set_device_fov,
        ptz_detect_device_fov,
        ptz_calibrate_fov,
        ptz_system_diagnostic,
        ptz_start_focus,
        ptz_stop_focus,
        ptz_set_auto_focus,
        scan_network_cameras,
        scan_local_subnet,
        scan_local_subnet_with_progress,
        scan_all_network_interfaces,
        scan_specific_subnets,
        discover_all_cameras,
        get_local_ip,
        get_lan_ip_candidates,
        get_network_interfaces_info,
        resolve_rtsp,
        probe_rtsp_candidates,
        ptz_start_ai_tracking,
        ptz_stop_ai_tracking,
        ptz_set_ai_tracking_region,
        ptz_update_ai_target,
        ai_load_model,
        ai_auto_load_model,
        ai_start_tracking,
        ai_stop_tracking,
        ai_get_tracking_status,
        ai_lock_target,
        ai_unlock_target,
        detect_fire_smoke,
        quick_color_check,
        start_speech_recognition,
        stop_speech_recognition,
        get_speech_recognition_status,
        process_audio_data,
        update_recognition_settings,
        init_whisper,
        recognize_audio,
        cleanup_whisper,
        get_whisper_status,
        download_whisper_model,
        delete_whisper_model,
        check_whisper_model_exists,
        stop_recording,
        pause_recording,
        resume_recording,
        get_active_recordings,
        get_latest_preview_frame,
        cleanup_preview_frames,
        save_recording_template,
        load_recording_templates,
        delete_recording_template,
        switch_active_camera,
        start_multicam_recording,
        start_rtmp_streaming,
        stop_rtmp_streaming,
        start_vr_recording,
        start_frame_recording,
        stop_frame_recording,
        // 录制打点标记
        start_marker_session,
        end_marker_session,
        add_recording_marker,
        get_markers_for_file,
        get_all_marker_sessions,
        remove_recording_marker,
        update_recording_marker_label,
        clear_all_markers,
        load_markers,
        push_canvas_frame,
        get_active_frame_sessions,
        tts_speak,
        tts_stop,
        tts_is_available,
        tts_get_voices,
        start_airplay_service,
        stop_airplay_service,
        get_airplay_status,
        get_airplay_sessions,
        disconnect_airplay_session,
        wol_send_magic_packet,
        remote_power_off,
        remote_restart,
        remote_sleep,
        local_shutdown,
        local_restart,
        local_sleep,
        get_power_action_history,
        batch_power_action,
        start_video_audio_capture,
        stop_video_audio_capture,
        start_rtsp_stream,
        stop_rtsp_stream,
        get_active_rtsp_sessions,
        set_coco_dataset_path,
        get_coco_dataset_path,
        validate_coco_dataset,
        get_coco_dataset_stats,
        search_coco_images_by_category,
        coco_load_images,
        coco_get_annotations,
        coco_get_categories,
        analyze_image,
        get_analysis_history,
        clear_analysis_history,
        set_exam_config,
        get_exam_config,
        start_batch_test,
        analyze_exam_results,
        get_vision_service_status,
        start_python_inference,
        stop_python_inference,
        check_python_inference_status,
        restart_python_inference,
        init_segmentation_model,
        is_segmentation_ready,
        release_segmentation_model,
        segment_image,
        get_segmentation_ep,
        init_reid_model,
        is_reid_ready,
        lock_segmentation_target,
        segment_target_person,
        unlock_segmentation_target,
        get_segmentation_tracking_status,
        acquire_gpu_semaphore,
        release_gpu_semaphore,
        pose_estimator::load_pose_models,
        pose_estimator::detect_pose,
        pose_estimator::is_pose_model_loaded,
        pose_estimator::detect_objects_command,
        pose_estimator::detect_faces_command,
        pose_estimator::analyze_image_command,
        pose_estimator::batch_test_command,
        pose_estimator::analyze_emotions_command,
        qa_load_model,
        qa_query_stream,
        qa_set_system_prompt,
        qa_clear_history,
        qa_get_history,
        qa_get_status,
        // 桌面批注模式
        receiver_commands::enter_annotation_mode,
        receiver_commands::exit_annotation_mode,
        receiver_commands::toggle_annotation,
        receiver_commands::toggle_annotation_capture,
        receiver_commands::collapse_toolbar,
        receiver_commands::resize_toolbar,
        receiver_commands::raise_toolbar,
        receiver_commands::save_toolbar_position,
        receiver_commands::show_annotation,
        receiver_commands::hide_annotation,
        // 服务注册表
        service_registry::init_service_registry,
        service_registry::get_service_status,
        service_registry::get_single_service_status,
        service_registry::start_health_check,
        service_registry::stop_health_check,
        service_registry::start_all_services,
        service_registry::stop_all_services,
        // 流媒体路由层
        stream_router::start_stream,
        stream_router::stop_stream,
        stream_router::get_stream_status,
        // 移动操控（安卓端远程控制教师端）
        mobile_control::start_mobile_control,
        mobile_control::stop_mobile_control,
        mobile_control::get_mobile_control_status,
        mobile_control::refresh_mobile_control_token,
        mobile_control::set_mobile_control_watching,
        mobile_control::get_mc_uplink_status,
        mobile_control::clear_mc_annotation,
        mobile_control::set_mobile_control_config,
        // H.264 流媒体接收服务（替代 JPEG 推流方案）
        h264_stream_service::start_stream_service,
        h264_stream_service::stop_stream_service,
        h264_stream_service::get_stream_service_status,
        h264_stream_service::request_iframe,
        // 🎯 低延迟播放器（GStreamer 解码 → JPEG → MJPEG）：教师端摄像预览
        //    同时也是 AI 自动跟踪的帧来源（发往 main 里的帧数据广播通道）
        llp_start_playback,
        llp_stop_playback,
        llp_pause_playback,
        llp_resume_playback,
        llp_get_session_info,
        llp_get_active_sessions,
    ]);
    }

    // ===== 注册命令处理器（role-student，按需编译） =====
    #[cfg(feature = "role-student")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
        get_gpu_info,
        start_auto_discovery,
        stop_auto_discovery,
        get_discovered_servers,
        get_best_server_address,
        minimize_window,
        maximize_window,
        close_window,
        exit_application,
        get_settings,
        save_settings,
        get_default_recording_path,
        select_directory,
        get_machine_code,
        get_registration_status,
        activate_registration,
        deactivate_registration,
        verify_license_offline,
        generate_registration_codes,
        list_registration_codes,
        revoke_registration_code,
        import_registration_codes,
        export_registration_codes,
        get_system_info,
        check_port_available,
        read_file,
        write_file,
        write_binary_file,
        file_exists,
        create_dir,
        list_models,
        download_model,
        download_segmentation_model,
        delete_model,
        clear_model_cache,
        download_reid_model,
        check_reid_model,
        start_audio_capture,
        stop_audio_capture,
        get_audio_capture_status,
        get_audio_devices,
        get_input_devices,
        get_platform_info,
        is_touch_device,
        get_linux_distro,
        get_device_model,
        check_gpu_acceleration,
        convert_document_to_pdf,
        detect_hardware_acceleration,
        save_layout,
        load_layout,
        list_saved_layouts,
        delete_layout,
        export_layout,
        import_layout,
        generate_video_filename_cmd,
        start_file_share_server,
        stop_file_share_server,
        get_file_share_server_info,
        get_app_version,
        start_speech_recognition,
        stop_speech_recognition,
        get_speech_recognition_status,
        process_audio_data,
        update_recognition_settings,
        init_whisper,
        recognize_audio,
        cleanup_whisper,
        get_whisper_status,
        download_whisper_model,
        delete_whisper_model,
        check_whisper_model_exists,
        start_rtsp_stream,
        stop_rtsp_stream,
        get_active_rtsp_sessions,
        llp_start_playback,
        llp_stop_playback,
        llp_pause_playback,
        llp_resume_playback,
        llp_get_session_info,
        llp_get_active_sessions,
        local_shutdown,
        local_restart,
        local_sleep,
    ]);
    }

    // ===== 注册命令处理器（role-server，按需编译） =====
    #[cfg(feature = "role-server")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
        get_gpu_info,
        start_auto_discovery,
        stop_auto_discovery,
        get_discovered_servers,
        get_best_server_address,
        minimize_window,
        maximize_window,
        close_window,
        exit_application,
        get_settings,
        save_settings,
        get_default_recording_path,
        select_directory,
        get_machine_code,
        get_registration_status,
        activate_registration,
        deactivate_registration,
        verify_license_offline,
        generate_registration_codes,
        list_registration_codes,
        revoke_registration_code,
        import_registration_codes,
        export_registration_codes,
        get_system_info,
        check_port_available,
        read_file,
        write_file,
        write_binary_file,
        file_exists,
        create_dir,
        list_models,
        download_model,
        download_segmentation_model,
        delete_model,
        clear_model_cache,
        download_reid_model,
        check_reid_model,
        start_audio_capture,
        stop_audio_capture,
        get_audio_capture_status,
        get_audio_devices,
        get_input_devices,
        get_platform_info,
        is_touch_device,
        get_linux_distro,
        get_device_model,
        check_gpu_acceleration,
        convert_document_to_pdf,
        detect_hardware_acceleration,
        save_layout,
        load_layout,
        list_saved_layouts,
        delete_layout,
        export_layout,
        import_layout,
        generate_video_filename_cmd,
        begin_video_blob_file,
        append_video_blob_chunk,
        finish_video_blob_file,
        save_preview_video_blob,
        start_file_share_server,
        stop_file_share_server,
        get_file_share_server_info,
        get_app_version,
        start_backend_server,
        stop_backend_server,
        check_backend_status,
        start_zlmediakit,
        stop_zlmediakit,
        check_zlmediakit_status,
        add_rtsp_proxy,
        remove_rtsp_proxy,
        proxy_local_video,
        proxy_network_stream,
        stop_stream_proxy,
        control_stream_audio,
        get_active_streams,
        check_stream_status,
        start_canvas_live_streaming,
        stop_canvas_live_streaming,
        get_live_stream_info,
        get_all_live_streams,
        validate_rtsp_address,
        try_multiple_rtsp_templates_cmd,
        start_tcp_live_streaming,
        stop_tcp_live_streaming,
        get_tcp_live_stream_info,
        get_all_tcp_live_streams,
        get_tcp_live_viewers,
        connect_to_tcp_live,
        test_tcp_live_connection,
        start_h264_tcp_client,
        stop_h264_tcp_client,
        init_camera_database,
        save_camera_config,
        get_all_cameras,
        get_camera_by_id,
        delete_camera_config,
        update_camera_status,
        get_online_camera_count,
        get_offline_camera_count,
        start_camera_status_monitor,
        proxy_local_camera,
        list_capture_devices,
        start_capture_device,
        stop_capture_device,
        scanner_take_photo,
        set_scanner_configuration,
        list_recorded_videos,
        delete_recorded_video,
        get_cleanup_policy,
        set_cleanup_policy,
        ptz_move_absolute,
        ptz_move_click,
        ptz_zoom_to_region,
        ptz_absolute_zoom,
        ptz_relative_move,
        ptz_continuous_move,
        ptz_stop,
        ptz_goto_preset,
        ptz_register_device,
        register_onvif_device_with_rtsp,
        ptz_get_presets,
        ptz_set_preset,
        ptz_remove_preset,
        ptz_set_speed,
        ptz_set_invert_tilt,
        ptz_set_invert_pan,
        ptz_list_devices,
        check_ptz_capability,
        get_camera_details,
        update_camera_config,
        remove_camera_device,
        get_onvif_stream_uri,
        get_device_rtsp_url,
        set_device_rtsp_url,
        try_common_rtsp_templates,
        probe_rtsp_connection,
        detect_onvif_services,
        test_onvif_connection,
        diagnose_onvif_flow,
        test_tcp_connection,
        ptz_get_current_position,
        ptz_get_device_info,
        ptz_start_cruise,
        ptz_stop_cruise,
        ptz_goto_home,
        ptz_quick_register,
        ptz_get_device_fov,
        ptz_set_device_fov,
        ptz_detect_device_fov,
        ptz_calibrate_fov,
        ptz_system_diagnostic,
        ptz_start_focus,
        ptz_stop_focus,
        ptz_set_auto_focus,
        scan_network_cameras,
        scan_local_subnet,
        scan_local_subnet_with_progress,
        scan_all_network_interfaces,
        scan_specific_subnets,
        discover_all_cameras,
        get_local_ip,
        get_lan_ip_candidates,
        get_network_interfaces_info,
        resolve_rtsp,
        probe_rtsp_candidates,
        start_rtsp_stream,
        stop_rtsp_stream,
        get_active_rtsp_sessions,
        set_coco_dataset_path,
        get_coco_dataset_path,
        validate_coco_dataset,
        get_coco_dataset_stats,
        search_coco_images_by_category,
        coco_load_images,
        coco_get_annotations,
        coco_get_categories,
        analyze_image,
        get_analysis_history,
        clear_analysis_history,
        set_exam_config,
        get_exam_config,
        start_batch_test,
        analyze_exam_results,
        get_vision_service_status,
        start_python_inference,
        stop_python_inference,
        check_python_inference_status,
        restart_python_inference,
        init_segmentation_model,
        is_segmentation_ready,
        release_segmentation_model,
        segment_image,
        get_segmentation_ep,
        init_reid_model,
        is_reid_ready,
        lock_segmentation_target,
        segment_target_person,
        unlock_segmentation_target,
        get_segmentation_tracking_status,
        acquire_gpu_semaphore,
        release_gpu_semaphore,
        pose_estimator::load_pose_models,
        pose_estimator::detect_pose,
        pose_estimator::is_pose_model_loaded,
        pose_estimator::detect_objects_command,
        pose_estimator::detect_faces_command,
        pose_estimator::analyze_image_command,
        pose_estimator::batch_test_command,
        pose_estimator::analyze_emotions_command,
        // 服务注册表
        service_registry::init_service_registry,
        service_registry::get_service_status,
        service_registry::get_single_service_status,
        service_registry::start_health_check,
        service_registry::stop_health_check,
        service_registry::start_all_services,
        service_registry::stop_all_services,
        // 流媒体路由层
        stream_router::start_stream,
        stream_router::stop_stream,
        stream_router::get_stream_status,
    ]);
    }

    // ===== 注册命令处理器（role-receiver，按需编译） =====
    #[cfg(feature = "role-receiver")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
        get_gpu_info,
        start_auto_discovery,
        stop_auto_discovery,
        get_discovered_servers,
        get_best_server_address,
        minimize_window,
        maximize_window,
        close_window,
        exit_application,
        get_settings,
        save_settings,
        get_default_recording_path,
        select_directory,
        get_machine_code,
        get_registration_status,
        activate_registration,
        deactivate_registration,
        verify_license_offline,
        generate_registration_codes,
        list_registration_codes,
        revoke_registration_code,
        import_registration_codes,
        export_registration_codes,
        get_system_info,
        check_port_available,
        read_file,
        write_file,
        write_binary_file,
        file_exists,
        create_dir,
        list_models,
        download_model,
        download_segmentation_model,
        delete_model,
        clear_model_cache,
        download_reid_model,
        check_reid_model,
        start_audio_capture,
        stop_audio_capture,
        get_audio_capture_status,
        get_audio_devices,
        get_input_devices,
        get_platform_info,
        is_touch_device,
        get_linux_distro,
        get_device_model,
        check_gpu_acceleration,
        convert_document_to_pdf,
        detect_hardware_acceleration,
        save_layout,
        load_layout,
        list_saved_layouts,
        delete_layout,
        export_layout,
        import_layout,
        generate_video_filename_cmd,
        start_file_share_server,
        stop_file_share_server,
        get_file_share_server_info,
        get_app_version,
        get_receiver_config,
        save_receiver_config,
        receiver_connected,
        receiver_disconnected,
        receiver_exit,
        show_receiver,
        hide_receiver,
        start_speech_recognition,
        stop_speech_recognition,
        get_speech_recognition_status,
        process_audio_data,
        update_recognition_settings,
        init_whisper,
        recognize_audio,
        cleanup_whisper,
        get_whisper_status,
        download_whisper_model,
        delete_whisper_model,
        check_whisper_model_exists,
        start_rtsp_stream,
        stop_rtsp_stream,
        get_active_rtsp_sessions,
        llp_start_playback,
        llp_stop_playback,
        llp_pause_playback,
        llp_resume_playback,
        llp_get_session_info,
        llp_get_active_sessions,
        local_shutdown,
        local_restart,
        local_sleep,
        stop_recording,
        pause_recording,
        resume_recording,
        get_active_recordings,
        get_latest_preview_frame,
        cleanup_preview_frames,
        save_recording_template,
        load_recording_templates,
        delete_recording_template,
        switch_active_camera,
        start_multicam_recording,
        start_rtmp_streaming,
        stop_rtmp_streaming,
        start_vr_recording,
        start_frame_recording,
        stop_frame_recording,
        push_canvas_frame,
        get_active_frame_sessions,
    ]);
    }

    // ===== 注册命令处理器（role-license，按需编译） =====
    #[cfg(feature = "role-license")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
        get_gpu_info,
        start_auto_discovery,
        stop_auto_discovery,
        get_discovered_servers,
        get_best_server_address,
        minimize_window,
        maximize_window,
        close_window,
        exit_application,
        get_settings,
        save_settings,
        get_default_recording_path,
        select_directory,
        get_machine_code,
        get_registration_status,
        activate_registration,
        deactivate_registration,
        verify_license_offline,
        generate_registration_codes,
        list_registration_codes,
        revoke_registration_code,
        import_registration_codes,
        export_registration_codes,
        get_system_info,
        check_port_available,
        read_file,
        write_file,
        write_binary_file,
        file_exists,
        create_dir,
        list_models,
        download_model,
        download_segmentation_model,
        delete_model,
        clear_model_cache,
        download_reid_model,
        check_reid_model,
        start_audio_capture,
        stop_audio_capture,
        get_audio_capture_status,
        get_audio_devices,
        get_input_devices,
        get_platform_info,
        is_touch_device,
        get_linux_distro,
        get_device_model,
        check_gpu_acceleration,
        convert_document_to_pdf,
        detect_hardware_acceleration,
        save_layout,
        load_layout,
        list_saved_layouts,
        delete_layout,
        export_layout,
        import_layout,
        generate_video_filename_cmd,
        start_file_share_server,
        stop_file_share_server,
        get_file_share_server_info,
        get_app_version,
    ]);
    }

    // ===== 注册命令处理器（role-vms，按需编译） =====
    #[cfg(feature = "role-vms")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
        get_gpu_info,
        start_auto_discovery,
        stop_auto_discovery,
        get_discovered_servers,
        get_best_server_address,
        minimize_window,
        maximize_window,
        close_window,
        exit_application,
        get_settings,
        save_settings,
        get_default_recording_path,
        select_directory,
        get_machine_code,
        get_registration_status,
        activate_registration,
        deactivate_registration,
        verify_license_offline,
        generate_registration_codes,
        list_registration_codes,
        revoke_registration_code,
        import_registration_codes,
        export_registration_codes,
        get_system_info,
        check_port_available,
        read_file,
        write_file,
        write_binary_file,
        file_exists,
        create_dir,
        list_models,
        download_model,
        download_segmentation_model,
        delete_model,
        clear_model_cache,
        download_reid_model,
        check_reid_model,
        start_audio_capture,
        stop_audio_capture,
        get_audio_capture_status,
        get_audio_devices,
        get_input_devices,
        get_platform_info,
        is_touch_device,
        get_linux_distro,
        get_device_model,
        check_gpu_acceleration,
        convert_document_to_pdf,
        detect_hardware_acceleration,
        save_layout,
        load_layout,
        list_saved_layouts,
        delete_layout,
        export_layout,
        import_layout,
        generate_video_filename_cmd,
        start_file_share_server,
        stop_file_share_server,
        get_file_share_server_info,
        get_app_version,
    ]);
    }

    builder
        .setup(move |app| {
            // 缓存 GPU 检测结果到全局状态（供前端 get_gpu_info 命令读取）
            if let Some(cache) = app.try_state::<GpuInfoCache>() {
                cache.set(gpu_info_for_setup.clone());
            }

            // 教师端自动拉起移动操控服务。
            //
            // 必须放在这里而不是前端面板的 onMounted：面板是
            // `<MobileControlPanel v-if="activeTab === 'mobileControl'" />`
            // 按需挂载的，不切到那个标签页就不会挂载 → 写在面板里等于没写。
            // 联调实测栽过：进程起来了但端口一个都没监听，手机报 Host unreachable。
            //
            // 只在教师端角色启动；start_mobile_control 自带「已在运行」守卫，
            // 重复调用无副作用。
            #[cfg(feature = "role-teacher")]
            if !start_as_receiver && !start_as_student && !start_as_server {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    // 等前端 WebView 就绪，避免和前端首屏抢端口探测
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    match mobile_control::start_mobile_control(app_handle.clone(), None).await {
                        Ok(s) => println!(
                            "[移动操控] 已自动启动，控制端口 {}，下行端口 {}",
                            s.port,
                            mc_server::REWRITE_DOWNLINK_PORT
                        ),
                        Err(e) => eprintln!("[移动操控] 自动启动失败: {}", e),
                    }
                });
            }

            // 初始化服务注册表
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = service_registry::init_service_registry(app_handle).await {
                    eprintln!("[ServiceRegistry] 初始化失败: {}", e);
                } else {
                    println!("[ServiceRegistry] 服务注册表已初始化");
                }
            });

            // 教师端先以紧凑授权窗口启动，验证通过后再最大化；其他角色保持原有行为。
            if let Some(main_window) = app.get_webview_window("main") {
                if start_as_receiver || start_as_student || start_as_server || start_as_license || start_as_vms {
                    let _ = main_window.maximize();
                }

                // 根据启动参数设置初始URL
                if start_as_receiver {
                    println!("[Main] 📡 以接收端模式启动...");
                    #[cfg(feature = "receiver-ui")]
                    {
                        let app_handle = app.handle().clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(e) = receiver_commands::init_receiver_tray(&app_handle) {
                                eprintln!("[接收端] 托盘初始化失败: {}", e);
                            }
                            if let Err(e) = receiver_commands::create_receiver_main_window(&app_handle) {
                                eprintln!("[接收端] 主窗口创建失败: {}", e);
                            }
                            receiver_commands::hide_receiver_window(&app_handle);
                            println!("[接收端] 已启动并隐藏到托盘，等待教师端直播信号...");
                            if let Some(main) = app_handle.get_webview_window("main") {
                                let _ = main.hide();
                            }
                        });
                    }
                } else if start_as_student {
                    println!("[Main] 🎓 以学生端模式启动...");
                    let _ = main_window.eval("window.location.hash = '#/student'");
                    let _ = main_window.set_title("实训教学实践系统 - 学生端");
                } else if start_as_server {
                    println!("[Main] 🖥️ 以服务端模式启动...");
                    let _ = main_window.eval("window.location.hash = '#/server'");
                    let _ = main_window.set_title("实训教学实践系统 - 服务端");
                } else if start_as_license {
                    println!("[Main] 🔑 以授权管理模式启动...");
                    let _ = main_window.eval("window.location.hash = '#/license'");
                    let _ = main_window.set_title("实训教学实践系统 - 授权管理");
                } else if start_as_vms {
                    println!("[Main] 📹 以视频管理系统模式启动...");
                    let _ = main_window.eval("window.location.hash = '#/vms'");
                    let _ = main_window.set_title("实训教学实践系统 - 视频管理系统");
                } else {
                    println!("[Main] 👨🏫 以教师端模式启动...");
                    let _ = main_window.eval("window.location.hash = '#/teacher'");
                    let _ = main_window.set_title("实训教学实践系统 - 教师端");

                    // 教师端启动 UDP 广播
                    #[cfg(feature = "udp-broadcast")]
                    {
                        let _broadcast_handle = app.handle().clone();
                        tauri::async_runtime::spawn(async move {
                            // 本机 IP 与信令服务端口从统一配置（config/network.ini）读取
                            let cfg = crate::network_config::get_config();
                            let local_ip = cfg.teacher.public_host.clone();
                            let server_port = cfg.server.http_port;
                            println!("[Main] 教师端本机 IP: {}", local_ip);
                            if let Err(e) = udp_discovery::start_teacher_broadcast(local_ip, server_port).await {
                                eprintln!("[Main] UDP 广播启动失败: {}", e);
                            }
                        });
                    }

                    // 教师端自动启动 H.264 流媒体接收服务（用于接收安卓端摄像直播/桌面投屏）
                    {
                        let app_handle = app.handle().clone();
                        tauri::async_runtime::spawn(async move {
                            match h264_stream_service::start_stream_service(app_handle, None).await {
                                Ok(status) => println!("[Main] ✅ H.264 流媒体服务已启动，端口: {}", status.port),
                                Err(e) => eprintln!("[Main] ❌ H.264 流媒体服务启动失败: {}", e),
                            }
                        });
                    }
                }
            }

            // 初始化摄像机数据库
            #[cfg(feature = "camera-db")]
            {
                println!("[Main] 初始化网络摄像机数据库...");
                let db = CameraDatabase::new(None).map_err(|e| {
                    eprintln!("[Main] ❌ 数据库初始化失败: {}", e);
                    e.to_string()
                })?;
                app.manage(db);
                println!("[Main] ✅ 网络摄像机数据库初始化成功");
            }

            // 自动启动 Python 推理服务
            #[cfg(feature = "ai-vision")]
            {
                println!("[Main] 启动 Python 推理服务...");
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    match start_python_inference(app_handle).await {
                        Ok(pid) if pid.starts_with("skipped") => println!("[Main] ⏭️ Python 推理服务已跳过: {} (功能由 Rust 原生实现)", pid),
                        Ok(pid) => println!("[Main] ✅ Python 推理服务已启动, PID={}", pid),
                        Err(e) => println!("[Main] ⚠️ Python 推理服务启动失败: {} (将使用降级模式)", e),
                    }
                });
            }

            // ===== AI 自动跟踪：PTZ 注入 + 帧数据通道 + 帧消费者 =====
            //
            // 帧来源：low_latency_player 的 GStreamer 管线（RTSP 解码 → JPEG）把每帧
            // 以 {sessionId, data(base64 JPEG), width, height} 的 JSON 发到 broadcast 通道；
            // 这里消费后交给 AiTracker 推理，并按锁定状态下发 PTZ 速度指令。
            #[cfg(all(feature = "ptz-ai-track", feature = "low-latency-player"))]
            {
                // 1) 让 AiTracker 持有 PTZ 管理器（否则 track_target 直接返回 Stop）
                let ptz_manager =
                    std::sync::Arc::new(app.state::<PtzDeviceManager>().inner().clone());
                app.state::<AiTracker>().inner().set_ptz_manager(ptz_manager);
                println!("[Main] ✅ AI 跟踪器已绑定 PTZ 管理器");

                // 2) 订阅帧数据广播通道（通道在 builder 阶段随 LLP 一起注册）
                let frame_rx = app
                    .state::<tokio::sync::broadcast::Sender<String>>()
                    .subscribe();

                // 3) 帧消费者：解码 → 推理 → 跟踪
                let app_handle_for_frame = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    use tokio::sync::broadcast::error::RecvError;

                    let tracker = app_handle_for_frame.state::<AiTracker>().clone();
                    let mut receiver = frame_rx;
                    let mut frame_recv_count: u64 = 0;

                    loop {
                        let payload = match receiver.recv().await {
                            Ok(p) => p,
                            Err(RecvError::Lagged(n)) => {
                                log::warn!(
                                    "[Main] 帧消费者: 接收延迟, 跳过 {} 帧 (已接收 {} 帧)",
                                    n,
                                    frame_recv_count
                                );
                                continue;
                            }
                            Err(RecvError::Closed) => {
                                log::warn!(
                                    "[Main] 帧消费者: broadcast channel 已关闭, 共接收 {} 帧",
                                    frame_recv_count
                                );
                                break;
                            }
                        };
                        frame_recv_count += 1;

                        // 未启用跟踪时直接丢弃，避免无谓的解码与推理开销
                        if !tracker.inner().is_model_loaded() || !tracker.inner().is_tracking_enabled()
                        {
                            continue;
                        }

                        let data: serde_json::Value = match serde_json::from_str(&payload) {
                            Ok(d) => d,
                            Err(e) => {
                                log::error!("[Main] 解析帧数据失败: {}", e);
                                continue;
                            }
                        };

                        let base64_data = data.get("data").and_then(|v| v.as_str()).unwrap_or("");
                        let width = data.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        let height = data.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;

                        let jpeg_data = {
                            use base64::Engine;
                            match base64::engine::general_purpose::STANDARD.decode(base64_data) {
                                Ok(d) => d,
                                Err(e) => {
                                    log::error!("[Main] 解码 base64 帧数据失败: {}", e);
                                    continue;
                                }
                            }
                        };

                        if frame_recv_count % 30 == 1 {
                            log::info!(
                                "[Main] 帧消费者: 已接收 {} 帧 ({}x{}), 锁定={}",
                                frame_recv_count,
                                width,
                                height,
                                tracker.inner().is_target_locked()
                            );
                        }

                        // ===== 锁定模式 vs 自由模式 =====
                        if tracker.inner().is_target_locked() {
                            // 锁定模式：取全部检测结果，匹配锁定目标后跟随
                            let all_detections = tracker.inner().process_jpeg_frame_all(&jpeg_data);
                            let device_id = tracker.inner().get_target_device_id();

                            if all_detections.is_empty() {
                                // 没有检测到任何目标 → 停止 PTZ（丢失计数由 track_locked 维护）
                                if !device_id.is_empty() {
                                    if let Some(manager) = tracker.inner().get_ptz_manager() {
                                        let _ = manager.stop(&device_id).await;
                                    }
                                }
                                continue;
                            }

                            if frame_recv_count % 30 == 1 {
                                log::info!(
                                    "[Main] 帧{} 锁定模式: 检测到 {} 个目标",
                                    frame_recv_count,
                                    all_detections.len()
                                );
                            }

                            let decision = tracker
                                .inner()
                                .track_locked(&all_detections, width, height)
                                .await;

                            if let crate::ai_tracker::TrackingDecision::Stop = decision {
                                if !device_id.is_empty() {
                                    if let Some(manager) = tracker.inner().get_ptz_manager() {
                                        let _ = manager.stop(&device_id).await;
                                    }
                                }
                            }
                        } else {
                            // 自由模式：只检测不跟踪，必须先锁定目标
                            if let Some(detection) = tracker.inner().process_jpeg_frame(&jpeg_data) {
                                if frame_recv_count % 30 == 1 {
                                    log::info!(
                                        "[Main] 帧{} 检测到目标(未锁定): {} (置信度={:.3}, 中心=({:.1},{:.1}))",
                                        frame_recv_count,
                                        detection.label,
                                        detection.confidence,
                                        detection.center_x(),
                                        detection.center_y()
                                    );
                                }
                            }
                        }
                    }
                });
                println!("[Main] ✅ AI 跟踪帧消费者已启动");

                // 4) 看门狗：帧流或指令中断但云台仍在移动时强制停转
                //    （ONVIF ContinuousMove 不带超时，链路一断云台会一直保持最后速度）
                let watchdog_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let mut ticker = tokio::time::interval(std::time::Duration::from_millis(200));
                    loop {
                        ticker.tick().await;
                        let tracker = watchdog_handle.state::<AiTracker>();
                        if tracker.inner().is_tracking_enabled() {
                            tracker.inner().watchdog_tick().await;
                        }
                    }
                });
                println!(
                    "[Main] ✅ AI 跟踪看门狗已启动（{}ms 无帧/指令即停转）",
                    crate::ai_tracker::TRACK_WATCHDOG_MS
                );
            }

            Ok(())
        })
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                println!("[Main] 窗口关闭，清理资源...");
                // app_handle 仅在 ai-vision / receiver-ui 组合下使用
                #[cfg(any(feature = "ai-vision", feature = "receiver-ui"))]
                {
                    let app_handle = _window.app_handle();
                    #[cfg(feature = "ai-vision")]
                    python_inference_manager::cleanup_on_exit(app_handle);
                    #[cfg(feature = "receiver-ui")]
                    if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
                        let _ = toolbar.hide();
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .map_err(|e| format!("Tauri运行时错误: {}", e))?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn show_error_dialog(title: &str, message: &str) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("mshta")
        .args(["vbscript:MsgBox(\"\" & Replace(message, \"\"\", \"'\"\"), 64, \"\" & title)(window.close)"])
        .env("title", title)
        .env("message", message)
        .creation_flags(0x08000000)
        .spawn();
}

#[cfg(not(debug_assertions))]
fn run_environment_check() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "windows")]
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;

    let mut warnings: Vec<String> = Vec::new();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    eprintln!("[EnvCheck] 开始环境诊断...");
    eprintln!("[EnvCheck] 可执行文件目录: {}", exe_dir.display());

    // 1. 检查 VC++ Redist
    let vc_check = std::process::Command::new("reg")
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64",
            "/v", "Installed",
        ])
        .creation_flags(0x08000000)
        .output();

    match vc_check {
        Ok(output) => {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.contains("0x1") {
                eprintln!("[EnvCheck] ✅ VC++ Redistributable 已安装");
            } else {
                warnings.push("VC++ Redistributable 未安装（将尝试自动安装）".to_string());
            }
        }
        Err(_) => {
            warnings.push("无法检测 VC++ Redistributable 状态".to_string());
        }
    }

    // 2. 检查 GStreamer
    let gst_core_dll = exe_dir.join("gstreamer-1.0-0.dll");
    if gst_core_dll.exists() {
        eprintln!("[EnvCheck] ✅ 检测到内嵌 GStreamer 运行时");

        let gst_plugins = exe_dir.join("lib").join("gstreamer-1.0");
        if gst_plugins.is_dir() {
            eprintln!("[EnvCheck] ✅ GStreamer 插件目录存在");
        } else {
            warnings.push("GStreamer 插件目录缺失（lib/gstreamer-1.0/）".to_string());
        }
    } else {
        eprintln!("[EnvCheck] ⚠️ 未检测到内嵌 GStreamer，将依赖系统安装");
    }

    // 3. 检查 Server EXE
    let server_exe_candidates = [
        exe_dir.join("server").join("dist").join("TrainingTeachingSystem-Server.exe"),
        exe_dir.join("TrainingTeachingSystem-Server.exe"),
    ];

    let server_found = server_exe_candidates.iter().any(|p| p.exists());
    if server_found {
        eprintln!("[EnvCheck] ✅ 后端服务器程序存在");
    } else {
        warnings.push("后端服务器程序（TrainingTeachingSystem-Server.exe）未找到".to_string());
    }

    // 4. 检查 FFmpeg
    let ffmpeg_exe = exe_dir.join("bin").join("ffmpeg.exe");
    if ffmpeg_exe.exists() {
        eprintln!("[EnvCheck] ✅ FFmpeg 存在");
    } else {
        warnings.push("FFmpeg 未找到（手机投屏功能可能受限）".to_string());
    }

    // 5. 检查模型文件
    let models_dir = exe_dir.join("models");
    let model_files = ["yolox_s.onnx", "isnet_rmbg.onnx", "ggml-small.bin", "person_reid_youtu_2021nov.onnx"];
    for model in &model_files {
        let model_path = models_dir.join(model);
        if model_path.exists() {
            eprintln!("[EnvCheck] ✅ 模型文件 {} 存在", model);
        } else {
            warnings.push(format!("模型文件 {} 缺失", model));
        }
    }

    // 6. 系统信息收集
    eprintln!("[EnvCheck] 📊 系统信息:");
    if let Ok(hostname) = std::env::var("COMPUTERNAME") {
        eprintln!("[EnvCheck]   计算机名: {}", hostname);
    }
    if let Ok(os) = std::env::var("OS") {
        eprintln!("[EnvCheck]   操作系统: {}", os);
    }
    if let Ok(processor) = std::env::var("PROCESSOR_ARCHITECTURE") {
        eprintln!("[EnvCheck]   架构: {}", processor);
    }

    // 输出警告
    if !warnings.is_empty() {
        eprintln!("[EnvCheck] ⚠️ 发现 {} 个潜在问题:", warnings.len());
        for (i, warning) in warnings.iter().enumerate() {
            eprintln!("[EnvCheck]   {}. {}", i + 1, warning);
        }
    } else {
        eprintln!("[EnvCheck] 🎉 环境检查通过，所有关键组件就绪！");
    }

    eprintln!("[EnvCheck] 环境诊断完成\n");

    Ok(())
}
