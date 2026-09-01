// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio_capture;
mod audio_device;
mod audio_processor;
mod camera_discovery;
mod capture_device;
mod commands;
mod document_converter;
mod fire_detection;
mod license;
mod media_codec;
mod models;
mod receiver_commands; // 接收端专用命令 + 桌面批注/工具栏
mod pipe_server;      // 桌面工具栏命名管道服务端（与独立 toolbar-tool.exe 通信）
mod toolbar_eval;     // 悬浮工具栏渲染方案评估与选型子系统
// 方案B（toolbar_d2d）和方案A（toolbar_native）已移除，当前使用 Vue 前端
mod udp_discovery;     // UDP 自动发现模块
mod ai_tracker;
mod platform_detector;
mod ptz;
mod ptz_commands;
mod recording_manager;
mod recording_markers; // 🎯 打点标记管理
mod rtsp_stream;
mod rtsp_validator;
mod server_manager;
mod speech_recognition;
mod stream_proxy;
mod live_streaming;
#[cfg(feature = "gstreamer-decoder")]
mod tcp_streaming;
mod utils;
mod video_layout;
mod video_subtitle;
mod whisper_wrapper;
mod zlmediakit_manager;

mod camera_database; // 🎯 网络摄像机数据库管理
mod low_latency_player;
mod onvif_discovery; // 🎯 ONVIF 设备发现和流地址探索
mod rtsp_resolver; // 🎯 RTSP 地址解析器（ONVIF + 模板匹配 + 探针）
mod gst_utils; // 🎯 GStreamer CLI 辅助工具（替代 FFmpeg）
mod tts_service; // 🎯 Windows TTS 语音播报服务（SAPI）
mod vision_service; // 🎯 视觉分析服务（COCO数据集 + 智能视觉分析 + AI评估）
mod webrtc_service; // 🎯 WebRTC 实时传输服务 // 🎯 低延迟视频播放器（支持 < 50ms 延迟）
mod python_inference_manager; // 🎯 Python 推理服务管理（FastAPI + YOLOv8）
mod background_segmentation; // 🎯 AI 背景分割（ONNX Runtime + DirectML）
mod gpu_semaphore; // 🎯 GPU 并发信号量管理
mod mobile_screen; // 🎯 手机屏幕/摄像头投屏（ADB + GStreamer）
mod airplay_service; // 🎯 AirPlay 镜像投屏服务
mod power_management; // 🎯 远程电源管理（Wake-on-LAN + 远程关机/重启）

use audio_capture::*;
use audio_device::*;
use capture_device::*;
use commands::*;
use document_converter::*;
use fire_detection::*;
use license::*;
use receiver_commands::*;
use udp_discovery::*;
use ai_tracker::AiTracker;
use low_latency_player::{
    llp_get_active_sessions, llp_get_session_info, llp_pause_playback, llp_resume_playback,
    llp_start_playback, llp_stop_playback, LowLatencyPlayer,
};
use media_codec::*;
use models::*;

use platform_detector::*;
use ptz::PtzDeviceManager;
use ptz_commands::*;
use recording_manager::*;
use recording_markers::*; // 🎯 打点标记管理
use rtsp_validator::*;
use server_manager::*;
use speech_recognition::*;
use stream_proxy::*;
use live_streaming::*;
#[cfg(feature = "gstreamer-decoder")]
use tcp_streaming::*;
use tauri::Manager;
use utils::video_naming::generate_video_filename_cmd;
use utils::video_policy::{
    delete_recorded_video, finalize_video, get_cleanup_policy, get_video_dir, list_recorded_videos,
    save_preview_video_blob, set_cleanup_policy, VideoPolicyState,
};
use utils::file_share_server::{
    start_file_share_server, stop_file_share_server, get_file_share_server_info, FileShareServerState,
};
use video_layout::*;
use video_subtitle::*;
use whisper_wrapper::{
    check_whisper_model_exists, cleanup_whisper, delete_whisper_model, download_whisper_model,
    get_whisper_status, init_whisper, recognize_audio, WhisperState,
};
use zlmediakit_manager::*;

use camera_database::*; // 🎯 网络摄像机数据库管理
use onvif_discovery::{get_onvif_device_info, get_onvif_profiles, test_rtsp_connection}; // 🎯 ONVIF 设备发现和流地址探索
use rtsp_resolver::*; // 🎯 RTSP 地址解析器
use std::sync::Arc;
use tokio::sync::broadcast;
use vision_service::*;
use webrtc_service::*; // 🎯 WebRTC 实时传输服务 // 🎯 视觉分析服务
use tts_service::*; // 🎯 Windows TTS 语音播报服务
use python_inference_manager::*; // 🎯 Python 推理服务管理
use background_segmentation::*; // 🎯 AI 背景分割
use gpu_semaphore::*; // 🎯 GPU 并发信号量
use mobile_screen::*; // 🎯 手机屏幕/摄像头投屏
use airplay_service::*; // 🎯 AirPlay 镜像投屏服务
use power_management::*; // 🎯 远程电源管理

/// 获取本机非回环 IP 地址（用于教师端 UDP 广播）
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
    // 抑制 GStreamer GIO 代理模块加载警告（Windows 上 giolibproxy.dll 的传递依赖 pxbackend-1.0.dll 在 lib/libproxy 下）
    std::env::set_var("GIO_EXTRA_MODULES", "");
    std::env::set_var("GIO_USE_VFS", "local");

    // 🎯 GStreamer 全局初始化（必须在主线程中、任何子线程启动前完成）
    // 环境变量必须在 gstreamer::init() 之前设置才能生效
    std::env::set_var("GIO_MODULE_DIR", "");
    std::env::set_var("GST_DEBUG", "*:warning");
    // 禁用硬件解码器，避免某些设备上的兼容性问题
    std::env::set_var(
        "GST_PLUGIN_FEATURE_RANK",
        "d3d11h264dec:NONE,d3d11h264device1dec:NONE,d3d11h264device2dec:NONE,\
         d3d12h264dec:NONE,d3d12h264device1dec:NONE,d3d12h264device2dec:NONE,\
         d3d11h265dec:NONE,d3d11h265device1dec:NONE,d3d11h265device2dec:NONE,\
         d3d12h265dec:NONE,d3d12h264device1dec:NONE,d3d12h264device2dec:NONE,\
         mf_h264dec:NONE,mfh264dec:NONE,mfh265dec:NONE",
    );
    // 初始化 GStreamer 运行时（全局只需一次）
    #[cfg(feature = "gstreamer-decoder")]
    {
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

    let mut builder = tauri::Builder::default()
        // 管理状态
        .manage(ServerState::default())
        .manage(StreamState::new())
        .manage(ZLMediaKitState::new())
        .manage(AudioCaptureState::new())
        .manage(SpeechRecognitionState::new())
        .manage(WhisperState::new())
        .manage(VideoAudioCaptureState::new())
        .manage(RecordingManager::new())
        .manage(MarkerManager::new()) // 🎯 打点标记管理
        .manage(receiver_commands::DesktopRecordingState::new())
        .manage(CaptureDeviceManager::new())
        .manage(MultiCodecManager::new())
        .manage(PtzDeviceManager::new())
        .manage(AiTracker::new())
        .manage(VideoPolicyState::new())
        .manage(AudioDeviceState::new())
        .manage(WebRTCServiceState::new()) // 🎯 WebRTC 服务状态
        .manage(LiveStreamingState::new()) // 🎯 直播推流状态
        .manage(TcpStreamingState::new()) // 🎯 TCP 直播推流状态
        .manage(VisionServiceState::new()) // 🎯 视觉分析服务状态
        .manage(PythonInferenceState::new()) // 🎯 Python 推理服务状态
        .manage(SegmentationState::new()) // 🎯 AI 背景分割模型状态
        .manage(GpuSemaphoreState::new(2)) // 🎯 GPU 并发信号量（最多2路同时推理）
        .manage(std::sync::Mutex::new(LowLatencyPlayer::new())) // 🎯 低延迟视频播放器
        .manage(MobileScreenState::new()) // 🎯 手机屏幕投屏状态
        .manage(AirPlayState::new()) // 🎯 AirPlay 镜像投屏状态
        .manage(udp_discovery::DiscoveryManager::new()) // UDP 自动发现状态
        .manage(PowerManagementState::new()) // 🎯 远程电源管理状态
        .manage(FileShareServerState::new()) // 🎯 文件分享服务器状态
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            // 接收端命令
            get_receiver_config,
            save_receiver_config,
            receiver_connected,
            receiver_disconnected,
            receiver_exit,
            show_receiver,
            hide_receiver,
            get_app_version,
            // UDP 自动发现
            start_auto_discovery,
            stop_auto_discovery,
            get_discovered_servers,
            get_best_server_address,
            // 窗口控制
            minimize_window,
            maximize_window,
            close_window,
            // 设置相关
            get_settings,
            save_settings,
            get_default_recording_path,
            select_directory,
            // 注册相关
            get_machine_code,
            get_registration_status,
            activate_registration,
            deactivate_registration,
            generate_registration_codes,
            list_registration_codes,
            revoke_registration_code,
            import_registration_codes,
            export_registration_codes,
            // 系统相关
            get_system_info,
            check_port_available,
            // 文件操作
            read_file,
            write_file,
            write_binary_file,
            file_exists,
            create_dir,
            // 模型管理
            list_models,
            download_model,
            download_segmentation_model,
            delete_model,
            clear_model_cache,
            // ReID 模型下载/检查（AI 抠像目标人重识别）
            download_reid_model,
            check_reid_model,
            // 后端服务器管理
            start_backend_server,
            stop_backend_server,
            check_backend_status,
            // ZLMediaKit 服务管理
            start_zlmediakit,
            stop_zlmediakit,
            check_zlmediakit_status,
            // 🎯 网络摄像机数据库管理
            init_camera_database,
            save_camera_config,
            get_all_cameras,
            get_camera_by_id,
            delete_camera_config,
            update_camera_status,
            get_online_camera_count,
            get_offline_camera_count,
            start_camera_status_monitor, // 🎯 启动状态监控服务
            // 流媒体代理（ZLMediaKit）
            add_rtsp_proxy,
            remove_rtsp_proxy,
            proxy_local_video,
            proxy_network_stream,
            stop_stream_proxy,
            control_stream_audio,
            get_active_streams,
            check_stream_status,
            // WebRTC 推流
            proxy_webrtc_push,
            // 本地摄像头代理
            proxy_local_camera,
            // 手机/平板屏幕投屏
            proxy_mobile_screen,

            // 新版 PTZ 控制命令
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
            try_common_rtsp_templates, // 🎯 新增：通用RTSP模板备选方案
            probe_rtsp_connection,     // 🎯 新增：轻量级RTSP探测（使用OPTIONS请求）
            detect_onvif_services,     // 🎯 新增：ONVIF服务路径检测
            test_onvif_connection,
            diagnose_onvif_flow, // 🎯 ONVIF完整流程诊断
            test_tcp_connection, // 🎯 新增：TCP连接测试
            // 🎯 巡航控制命令
            ptz_get_current_position,
            ptz_get_device_info,
            ptz_start_cruise,
            ptz_stop_cruise,
            // 🎯 AI 自动跟踪命令
            ptz_start_ai_tracking,
            ptz_stop_ai_tracking,
            ptz_set_ai_tracking_region,
            ptz_update_ai_target,
            // 🎯 应用层 AI 跟踪命令（VisionAI）
            ai_load_model,
            ai_auto_load_model,
            ai_start_tracking,
            ai_stop_tracking,
            ai_get_tracking_status,
            ai_lock_target,
            ai_unlock_target,
            // 🎯 聚焦控制命令
            ptz_start_focus,
            ptz_stop_focus,
            ptz_set_auto_focus,
            // 🎯 标准复位命令
            ptz_goto_home,
            // 🎯 快速注册
            ptz_quick_register,
            // 🎯 FOV 管理（视场角自动探测/校准/手动设置）
            ptz_get_device_fov,
            ptz_set_device_fov,
            ptz_detect_device_fov,
            ptz_calibrate_fov,
            // 🎯 调试工具命令
            ptz_system_diagnostic,
            // 音频捕获
            start_audio_capture,
            stop_audio_capture,
            get_audio_capture_status,
            // 音频设备
            get_audio_devices,
            get_input_devices,
            // 语音识别
            start_speech_recognition,
            stop_speech_recognition,
            get_speech_recognition_status,
            // 🎤 Whisper 语音识别
            init_whisper,
            recognize_audio,
            cleanup_whisper,
            get_whisper_status,
            // 📥 模型下载管理
            download_whisper_model,
            delete_whisper_model,
            check_whisper_model_exists,
            // 录制管理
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
            // 采集卡和高拍仪管理
            list_capture_devices,
            start_capture_device,
            stop_capture_device,
            scanner_take_photo,
            set_scanner_configuration,
            list_recorded_videos,
            delete_recorded_video,
            get_cleanup_policy,
            set_cleanup_policy,
            // 跨平台设备检测
            get_platform_info,
            is_touch_device,
            get_linux_distro,
            get_device_model,
            check_gpu_acceleration,
            // 文档转换
            convert_document_to_pdf,
            // 硬件加速检测
            detect_hardware_acceleration,
            // 视频布局管理
            save_layout,
            load_layout,
            list_saved_layouts,
            delete_layout,
            export_layout,
            import_layout,
            // 火焰/烟雾检测
            detect_fire_smoke,
            quick_color_check,
            // 网络摄像机发现
            scan_network_cameras,
            scan_local_subnet,
            scan_local_subnet_with_progress,
            scan_all_network_interfaces,
            scan_specific_subnets,
            discover_all_cameras,
            get_local_ip,
            get_lan_ip_candidates,
            get_network_interfaces_info,
            // 🎯 RTSP 流管理
            start_rtsp_stream,
            stop_rtsp_stream,
            get_active_rtsp_sessions,
            // 🎯 直播推流管理
            start_canvas_live_streaming,
            stop_canvas_live_streaming,
            get_live_stream_info,
            get_all_live_streams,
            // 🎯 TCP 直播推流管理（GStreamer 特性）
            #[cfg(feature = "gstreamer-decoder")]
            start_tcp_live_streaming,
            #[cfg(feature = "gstreamer-decoder")]
            stop_tcp_live_streaming,
            #[cfg(feature = "gstreamer-decoder")]
            get_tcp_live_stream_info,
            #[cfg(feature = "gstreamer-decoder")]
            get_all_tcp_live_streams,
            #[cfg(feature = "gstreamer-decoder")]
            get_tcp_live_viewers,
            #[cfg(feature = "gstreamer-decoder")]
            connect_to_tcp_live,
            #[cfg(feature = "gstreamer-decoder")]
            test_tcp_live_connection,
            // 📱 移动端连接管理
            register_mobile_connection,
            mobile_heartbeat,
            disconnect_mobile,
            get_mobile_connections,
            // 🔍 RTSP 地址验证
            validate_rtsp_address,
            try_multiple_rtsp_templates_cmd,
            // 🎯 RTSP 地址解析（ONVIF + 模板匹配 + 探针）
            resolve_rtsp,
            probe_rtsp_candidates,
            // 🎯 视频文件名生成
            generate_video_filename_cmd,
            // 🎯 COCO 数据集管理
            set_coco_dataset_path,
            get_coco_dataset_path,
            validate_coco_dataset,
            get_coco_dataset_stats,
            search_coco_images_by_category,
            coco_load_images,
            coco_get_annotations,
            coco_get_categories,
            // 智能视觉分析
            analyze_image,
            get_analysis_history,
            clear_analysis_history,
            // 人工智能评估系统
            set_exam_config,
            get_exam_config,
            start_batch_test,
            analyze_exam_results,
            get_vision_service_status,
            // 🎯 Python 推理服务管理（FastAPI + YOLOv8）
            start_python_inference,
            stop_python_inference,
            check_python_inference_status,
            restart_python_inference,
            // 🎯 低延迟视频播放器（支持 < 50ms 延迟）
            llp_start_playback,
            llp_stop_playback,
            llp_pause_playback,
            llp_resume_playback,
            llp_get_session_info,
            llp_get_active_sessions,
            // 🎯 Windows TTS 语音播报
            tts_speak,
            tts_stop,
            tts_is_available,
            tts_get_voices,
            // 🎯 AI 背景分割（ONNX Runtime + DirectML）
            init_segmentation_model,
            is_segmentation_ready,
            release_segmentation_model,
            segment_image,
            get_segmentation_ep,
            // 🎯 AI 抠像目标人锁定 / 重识别（多维度视角信息处理）
            init_reid_model,
            is_reid_ready,
            lock_segmentation_target,
            segment_target_person,
            unlock_segmentation_target,
            get_segmentation_tracking_status,
            // 🎯 GPU 并发信号量
            acquire_gpu_semaphore,
            release_gpu_semaphore,
            get_gpu_semaphore_status,
            // 🎯 手机屏幕/摄像头投屏（ADB + GStreamer）
            check_adb_available,
            adb_list_devices,
            adb_connect_device,
            adb_disconnect_device,
            start_mobile_screen_capture,
            stop_mobile_screen_capture,
            get_mobile_screen_status,
            get_all_mobile_screen_sessions,
            start_mobile_screen_wifi_receiver,
            scan_network_devices,
            generate_cast_qrcode,
            create_cast_session,
            register_cast_session,
            get_cast_sessions,
            disconnect_cast_session,
            remove_cast_session,
            // 🎯 AirPlay 镜像投屏服务
            start_airplay_service,
            stop_airplay_service,
            get_airplay_status,
            get_airplay_sessions,
            disconnect_airplay_session,
            // 🎯 media_codec 多路音视频编解码
            start_multi_record,
            start_mix_recording,
            stop_codec_session,
            pause_codec_session,
            resume_codec_session,
            get_active_codec_sessions,
            get_codec_session_info,
            get_codec_performance,
            // 🎯 WebRTC 实时传输服务
            webrtc_generate_peer_id,
            webrtc_join_room,
            webrtc_leave_room,
            webrtc_get_room_peers,
            webrtc_get_service_status,
            webrtc_send_offer,
            webrtc_send_answer,
            webrtc_send_ice_candidate,
            // 🎯 视频字幕 + 语音识别
            start_video_audio_capture,
            stop_video_audio_capture,
            process_audio_data,
            // 🎯 ONVIF 设备发现
            get_onvif_device_info,
            get_onvif_profiles,
            test_rtsp_connection,
            // 🎯 视频文件策略管理
            get_video_dir,
            finalize_video,
            save_preview_video_blob,
            // 🎯 文件分享服务器
            start_file_share_server,
            stop_file_share_server,
            get_file_share_server_info,
            // 🎯 PTZ/录制/音频设备
            onvif_discover_devices,
            ptz_set_ptz_ranges,
            start_canvas_recording,
            start_preview_recording,
            start_desktop_recording,
            stop_desktop_recording,
            // 🎯 打点标记命令
            start_marker_session,
            add_recording_marker,
            end_marker_session,
            get_markers_for_file,
            get_all_marker_sessions,
            remove_recording_marker,
            clear_all_markers,
            load_markers,
            set_audio_device,
            // 🎯 新增：服务重启/缓存清理/语音设置/ONVIF PTZ 控制
            restart_zlmediakit,
            clear_server_cache,
            update_recognition_settings,
            set_device_onvif_config,
            onvif_ptz,
            onvif_ptz_stop,
            onvif_get_presets,
            onvif_goto_preset,
            // 桌面悬浮工具栏
            create_desktop_overlay,
            show_main_window,
            hide_main_window,
            enter_annotation_mode,
            exit_annotation_mode,
            show_annotation,
            hide_annotation,
            toggle_annotation,
            toggle_annotation_capture,
            collapse_toolbar,
            resize_toolbar,
            save_toolbar_position,

            raise_toolbar,
            send_key,
            // 悬浮工具栏渲染方案评估命令
            toolbar_eval::commands::run_benchmark,
            toolbar_eval::commands::get_benchmark_report,
            toolbar_eval::commands::make_decision,
            toolbar_eval::commands::get_decision_doc,
            toolbar_eval::commands::set_render_backend,
            toolbar_eval::commands::switch_render_backend,
            toolbar_eval::commands::get_render_backend_status,
            // 🎯 远程电源管理
            wol_send_magic_packet,
            remote_power_off,
            remote_restart,
            remote_sleep,
            local_shutdown,
            local_restart,
            local_sleep,
            get_power_action_history,
            batch_power_action,
        ])
        .setup(move |app| {
            // 初始化 PTZ 设备管理器
            let _manager = app.state::<PtzDeviceManager>();
            let app_handle = app.handle().clone();

            // 初始化桌面工具栏状态（内嵌模式）
            app.manage(pipe_server::ToolbarPipeState::default());
            println!("[Main] 桌面工具栏状态已初始化（内嵌模式）");

            // 初始化悬浮工具栏渲染方案 FallbackController
            app.manage(toolbar_eval::fallback_controller::FallbackController::new());
            let backend = toolbar_eval::config::read_backend_config(app.handle());
            if let Some(fc) = app.try_state::<toolbar_eval::fallback_controller::FallbackController>() {
                fc.set_active(backend);
            }
            println!("[Main] 悬浮工具栏渲染后端已初始化: {}", backend);

            // 方案B D2DContextState 已移除（当前使用 Vue 前端）
            // #[cfg(windows)]
            // {
            //     app.manage(toolbar_d2d::D2DContextState::new());
            //     println!("[Main] 方案B D2DContextState 已注册");
            // }
            tauri::async_runtime::spawn(async move {
                let manager = app_handle.state::<PtzDeviceManager>();
                manager.register_vendor_defaults().await;
            });

            // 初始化 AI 跟踪器
            let ptz_manager = Arc::new(app.state::<PtzDeviceManager>().inner().clone());
            let ai_tracker = app.state::<AiTracker>().inner();
            ai_tracker.set_ptz_manager(ptz_manager);
            println!("[Main] ✅ AI 跟踪器初始化成功");

            // 🎯 加载打点标记数据
            let marker_manager = app.state::<MarkerManager>();
            if let Err(e) = marker_manager.load_markers_from_disk() {
                eprintln!("[Main] 加载打点标记失败: {}", e);
            } else {
                println!("[Main] ✅ 打点标记数据已加载");
            }

            // 创建帧数据广播通道：替代 Tauri event 的高频率帧传输
            let (frame_tx, frame_rx) = broadcast::channel::<String>(64);
            app.manage(frame_tx);

            // 帧数据处理器：接收 low_latency_player 发送的帧并传递给 AI 跟踪器
            let app_handle_for_frame = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let ai_tracker_clone = app_handle_for_frame.state::<AiTracker>().clone();
                let mut receiver = frame_rx;
                let mut frame_recv_count: u64 = 0;
                loop {
                    let payload = match receiver.recv().await {
                        Ok(p) => p,
                        Err(broadcast::error::RecvError::Lagged(n)) => {
                            log::warn!("[Main] 帧消费者: 接收延迟, 跳过 {} 帧 (已接收 {} 帧)", n, frame_recv_count);
                            continue;
                        }
                        Err(broadcast::error::RecvError::Closed) => {
                            log::warn!("[Main] 帧消费者: broadcast channel 已关闭, 共接收 {} 帧", frame_recv_count);
                            break;
                        }
                    };
                    frame_recv_count += 1;
                    // 🎯 诊断日志：每30帧输出一次，确认帧数据是否正在流入
                    if frame_recv_count % 30 == 1 {
                        log::info!("[Main] 帧消费者: 已接收 {} 帧, 模型已加载={}, 跟踪已启用={}",
                            frame_recv_count,
                            ai_tracker_clone.inner().is_model_loaded(),
                            ai_tracker_clone.inner().is_tracking_enabled()
                        );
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

                    let jpeg_data = match base64::decode(base64_data) {
                        Ok(d) => d,
                        Err(e) => {
                            log::error!("[Main] 解码 base64 帧数据失败: {}", e);
                            continue;
                        }
                    };

                    // ===== 锁定模式 vs 自由模式 =====
                    let is_locked = ai_tracker_clone.inner().is_target_locked();

                    if is_locked {
                        // 锁定模式：获取所有检测结果，匹配锁定目标后跟随
                        let all_detections = ai_tracker_clone.inner().process_jpeg_frame_all(&jpeg_data);
                        if all_detections.is_empty() {
                            // 没有检测到任何目标 → 停止 PTZ，累计丢失计数
                            let device_id = ai_tracker_clone.inner().get_target_device_id();
                            if !device_id.is_empty() && ai_tracker_clone.inner().is_tracking_enabled() {
                                if let Some(manager) = ai_tracker_clone.inner().get_ptz_manager() {
                                    let _ = manager.stop(&device_id).await;
                                }
                            }
                        } else {
                            if frame_recv_count % 30 == 1 {
                                log::info!(
                                    "[Main] 帧{} 锁定模式: 检测到{}个目标",
                                    frame_recv_count,
                                    all_detections.len()
                                );
                            }
                            let decision = ai_tracker_clone.inner().track_locked(&all_detections, width, height).await;
                            if let crate::ai_tracker::TrackingDecision::Stop = decision {
                                let device_id = ai_tracker_clone.inner().get_target_device_id();
                                if !device_id.is_empty() {
                                    if let Some(manager) = ai_tracker_clone.inner().get_ptz_manager() {
                                        let _ = manager.stop(&device_id).await;
                                    }
                                }
                            }
                        }
                    } else {
                        // 自由模式：只检测不跟踪，必须先锁定目标才能跟踪
                        if let Some(detection) = ai_tracker_clone.inner().process_jpeg_frame(&jpeg_data) {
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
                            // 不下发 PTZ 指令，等待用户锁定目标
                        }
                    }
                }
                // 🎯 诊断日志：广播通道关闭时输出
                log::warn!("[Main] 帧消费者: broadcast channel 已关闭, 共接收 {} 帧", frame_recv_count);
            });

            // 🎯 关键修复：窗口启动时自动最大化到工作区域
            // 这确保窗口完全适应屏幕工作区域，排除任务栏
            if let Some(main_window) = app.get_webview_window("main") {
                let _ = main_window.maximize();

                // 根据启动参数设置初始URL
                if start_as_receiver {
                    println!("[Main] 📡 以接收端模式启动...");
                    // 接收端：创建无边框全屏窗口 + 托盘，但默认隐藏（后台运行）
                    let app_handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        // 初始化系统托盘
                        if let Err(e) = receiver_commands::init_receiver_tray(&app_handle) {
                            eprintln!("[接收端] 托盘初始化失败: {}", e);
                        }
                        // 创建接收端主窗口（但默认隐藏，后台运行）
                        if let Err(e) = receiver_commands::create_receiver_main_window(&app_handle) {
                            eprintln!("[接收端] 主窗口创建失败: {}", e);
                        }
                        // 立即隐藏窗口到托盘，等待直播信号再显示
                        receiver_commands::hide_receiver_window(&app_handle);
                        println!("[接收端] 已启动并隐藏到托盘，等待教师端直播信号...");
                        // 隐藏默认的main窗口
                        if let Some(main) = app_handle.get_webview_window("main") {
                            let _ = main.hide();
                        }
                    });
                } else if start_as_student {
                    println!("[Main] 🎓 以学生端模式启动...");
                    let _ = main_window.eval(&format!("window.location.hash = '#/student'"));
                    let _ = main_window.set_title("实训教学实践系统 - 学生端");
                } else if start_as_server {
                    println!("[Main] 🖥️ 以服务端模式启动...");
                    let _ = main_window.eval(&format!("window.location.hash = '#/server'"));
                    let _ = main_window.set_title("实训教学实践系统 - 服务端");
                } else if start_as_license {
                    println!("[Main] 🔑 以授权管理模式启动...");
                    let _ = main_window.eval(&format!("window.location.hash = '#/license'"));
                    let _ = main_window.set_title("实训教学实践系统 - 授权管理");
                } else {
                    println!("[Main] 👨🏫 以教师端模式启动...");
                    let _ = main_window.eval(&format!("window.location.hash = '#/teacher'"));
                    let _ = main_window.set_title("实训教学实践系统 - 教师端");

                    // 教师端启动 UDP 广播，让接收端能自动发现
                    let broadcast_handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        // 获取本机 IP（非回环）
                        let local_ip = get_local_ip_address().unwrap_or_else(|| "127.0.0.1".to_string());
                        println!("[Main] 教师端本机 IP: {}", local_ip);
                        if let Err(e) = udp_discovery::start_teacher_broadcast(local_ip, 8080).await {
                            eprintln!("[Main] UDP 广播启动失败: {}", e);
                        }
                    });

                    // 教师端启动时：工具栏窗口已预定义，在点击"切换桌面"时自动显示
                    println!("[Main] 桌面工具栏已就绪（内嵌模式）");
                }
            } else {
                println!("[Main] ⚠️ 未找到主窗口，跳过窗口配置");
            }

            // 🎯 初始化摄像机数据库
            println!("[Main] 初始化网络摄像机数据库...");
            let db = CameraDatabase::new(None).map_err(|e| {
                eprintln!("[Main] ❌ 数据库初始化失败: {}", e);
                e.to_string()
            })?;
            app.manage(db);
            println!("[Main] ✅ 网络摄像机数据库初始化成功");

            // 🎯 自动启动 Python 推理服务（视觉分析后台）
            println!("[Main] 启动 Python 推理服务...");
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                // 异步启动，不阻塞窗口显示
                match start_python_inference(app_handle).await {
                    Ok(pid) => println!("[Main] ✅ Python 推理服务已启动, PID={}", pid),
                    Err(e) => println!("[Main] ⚠️ Python 推理服务启动失败: {} (将使用降级模式)", e),
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // 处理窗口关闭事件，清理 Python 推理服务
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                println!("[Main] 窗口关闭，清理资源...");
                let app_handle = window.app_handle();
                python_inference_manager::cleanup_on_exit(app_handle);
                // 隐藏工具栏窗口
                if let Some(toolbar) = app_handle.get_webview_window("toolbar") {
                    let _ = toolbar.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
