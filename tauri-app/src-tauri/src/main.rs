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

// ===== 直播推流（教师端/服务端） =====
#[cfg(feature = "streaming-server")]
mod live_streaming;

// ===== TCP 直播推流（教师端/服务端，需GStreamer） =====
#[cfg(feature = "streaming-server")]
mod tcp_streaming;

// ===== 字幕（教师端） =====
#[cfg(feature = "subtitle")]
mod video_subtitle;

// ===== TTS（教师端） =====
#[cfg(feature = "tts")]
mod tts_service;

// ===== WebRTC（教师端） =====
#[cfg(feature = "webrtc")]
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
mod background_segmentation;
#[cfg(feature = "ai-vision")]
mod gpu_semaphore;

// ===== 低延迟播放器（学生端/接收端） =====
#[cfg(feature = "low-latency-player")]
mod low_latency_player;

// ===== 手机屏幕投屏（教师端） =====
#[cfg(feature = "mobile-screen")]
mod mobile_screen;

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
use background_segmentation::*;
#[cfg(feature = "ai-vision")]
use gpu_semaphore::*;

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
    delete_recorded_video, get_cleanup_policy, list_recorded_videos, set_cleanup_policy,
};
use utils::file_share_server::{
    get_file_share_server_info, start_file_share_server, stop_file_share_server, FileShareServerState,
};

// ===== 标准库 / 外部 crate =====
use tauri::Manager;

// ===== 主程序入口 =====
fn get_local_ip_address() -> Option<String> {
    use std::process::Command;
    if let Ok(output) = Command::new("ipconfig").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            if line.contains("IPv4") || line.contains("ipv4") {
                if let Some(addr_part) = line.split(':').nth(1) {
                    let ip = addr_part.trim().to_string();
                    if !ip.starts_with("127.") && ip.contains('.') {
                        return Some(ip);
                    }
                }
            }
        }
    }
    Some("127.0.0.1".to_string())
}

fn main() {
    // 初始化 GStreamer 运行时（全局只需一次）
    #[cfg(feature = "gstreamer-decoder")]
    {
        std::env::set_var(
            "GST_PLUGIN_FEATURE_RANK",
            "d3d11h264dec:NONE,d3d11h264device1dec:NONE,d3d11h264device2dec:NONE,\
             d3d12h264dec:NONE,d3d12h264device1dec:NONE,d3d12h264device2dec:NONE,\
             d3d11h265dec:NONE,d3d11h265device1dec:NONE,d3d11h265device2dec:NONE,\
             d3d12h265dec:NONE,d3d12h264device1dec:NONE,d3d12h264device2dec:NONE,\
             mf_h264dec:NONE,mfh264dec:NONE,mfh265dec:NONE",
        );
        if let Err(e) = gstreamer::init() {
            eprintln!("[Main] GStreamer 初始化失败: {}", e);
        } else {
            eprintln!("[Main] GStreamer 全局初始化完成");
        }
    }

    // 初始化日志系统
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();

    // 解析命令行参数
    let args: Vec<String> = std::env::args().collect();
    let mut start_as_student = false;
    let mut start_as_server = false;
    let mut start_as_license = false;
    let mut start_as_receiver = false;

    // 首先检查环境变量（用于 dev 模式绕过命令行参数传递问题）
    if let Ok(mode) = std::env::var("TAURI_APP_MODE") {
        match mode.as_str() {
            "student" => start_as_student = true,
            "server" => start_as_server = true,
            "license" => start_as_license = true,
            "receiver" => start_as_receiver = true,
            _ => {}
        }
    }

    // 然后检查命令行参数（用于生产模式）
    if !start_as_student && !start_as_server && !start_as_license && !start_as_receiver {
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
        }
    }

    // ===== 构建 Tauri Builder =====
    let mut builder = tauri::Builder::default()
        .manage(AudioCaptureState::new())
        .manage(MultiCodecManager::new())
        .manage(VideoPolicyState::new())
        .manage(AudioDeviceState::new())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init());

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
        builder = builder
            .manage(VisionServiceState::new())
            .manage(PythonInferenceState::new())
            .manage(SegmentationState::new())
            .manage(GpuSemaphoreState::new(2));
    }

    // ===== 低延迟播放器（学生端/接收端） =====
    #[cfg(feature = "low-latency-player")]
    {
        builder = builder.manage(std::sync::Mutex::new(LowLatencyPlayer::new()));
    }

    // ===== 手机投屏（教师端） =====
    #[cfg(feature = "mobile-screen")]
    {
        builder = builder.manage(MobileScreenState::new());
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
    ]);
    }

    // ===== 注册命令处理器（role-student，按需编译） =====
    #[cfg(feature = "role-student")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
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
    ]);
    }

    // ===== 注册命令处理器（role-receiver，按需编译） =====
    #[cfg(feature = "role-receiver")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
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
            // 窗口启动时自动最大化到工作区域
            if let Some(main_window) = app.get_webview_window("main") {
                let _ = main_window.maximize();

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
                } else {
                    println!("[Main] 👨‍🏫 以教师端模式启动...");
                    let _ = main_window.eval("window.location.hash = '#/teacher'");
                    let _ = main_window.set_title("实训教学实践系统 - 教师端");

                    // 教师端启动 UDP 广播
                    #[cfg(feature = "udp-broadcast")]
                    {
                        let _broadcast_handle = app.handle().clone();
                        tauri::async_runtime::spawn(async move {
                            let local_ip = get_local_ip_address().unwrap_or_else(|| "127.0.0.1".to_string());
                            println!("[Main] 教师端本机 IP: {}", local_ip);
                            if let Err(e) = udp_discovery::start_teacher_broadcast(local_ip, 8080).await {
                                eprintln!("[Main] UDP 广播启动失败: {}", e);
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
                        Ok(pid) => println!("[Main] ✅ Python 推理服务已启动, PID={}", pid),
                        Err(e) => println!("[Main] ⚠️ Python 推理服务启动失败: {} (将使用降级模式)", e),
                    }
                });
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
        .expect("error while running tauri application");
}
