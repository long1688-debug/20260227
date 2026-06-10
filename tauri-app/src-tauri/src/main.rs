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

mod ai_tracker;
mod platform_detector;
mod ptz;
mod ptz_commands;
mod recording_manager;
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

use audio_capture::*;
use audio_device::*;
use capture_device::*;
use commands::*;
use document_converter::*;
use fire_detection::*;
use license::*;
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

fn main() {
    // 初始化日志系统
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();

    // 解析命令行参数
    let args: Vec<String> = std::env::args().collect();
    let mut start_as_student = false;
    let mut start_as_server = false;
    let mut start_as_license = false;

    // 检查是否有 --student/-s、--server 或 --license 参数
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
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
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
            // 系统相关
            get_system_info,
            check_port_available,
            // 文件操作
            read_file,
            write_file,
            file_exists,
            create_dir,
            // 模型管理
            list_models,
            download_model,
            delete_model,
            clear_model_cache,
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
            ptz_zoom_to_region,
            ptz_relative_move,
            ptz_continuous_move,
            ptz_stop,
            ptz_goto_preset,
            ptz_register_device,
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
            try_common_rtsp_templates, // 🎯 新增：通用RTSP模板备选方案
            probe_rtsp_connection,     // 🎯 新增：轻量级RTSP探测（使用OPTIONS请求）
            detect_onvif_services,     // 🎯 新增：ONVIF服务路径检测
            test_onvif_connection,
            diagnose_onvif_flow, // 🎯 ONVIF完整流程诊断
            test_tcp_connection, // 🎯 新增：TCP连接测试
            // 🎯 巡航控制命令
            ptz_get_current_position,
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
            // 🎯 调试工具命令
            ptz_get_debug_info,
            ptz_get_all_debug_info,
            ptz_download_logs,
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
            // discover_rtsp_address,  // 函数未定义，暂时注释
            // get_camera_stream_uri,  // 函数未定义，暂时注释
            // probe_camera_streams,   // 函数未定义，暂时注释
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
        ])
        .setup(move |app| {
            // 初始化 PTZ 设备管理器
            let _manager = app.state::<PtzDeviceManager>();
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let manager = app_handle.state::<PtzDeviceManager>();
                // manager.register_vendor_defaults().await; // 方法不存在，待实现
            });

            // 初始化 AI 跟踪器
            let ptz_manager = Arc::new(app.state::<PtzDeviceManager>().inner().clone());
            let ai_tracker = app.state::<AiTracker>().inner();
            ai_tracker.set_ptz_manager(ptz_manager);
            println!("[Main] ✅ AI 跟踪器初始化成功");

            // 创建帧数据广播通道：替代 Tauri event 的高频率帧传输
            let (frame_tx, frame_rx) = broadcast::channel::<String>(64);
            app.manage(frame_tx);

            // 帧数据处理器：接收 low_latency_player 发送的帧并传递给 AI 跟踪器
            let app_handle_for_frame = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let ai_tracker_clone = app_handle_for_frame.state::<AiTracker>().clone();
                let mut receiver = frame_rx;
                while let Ok(payload) = receiver.recv().await {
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

                    if let Some(detection) = ai_tracker_clone.inner().process_jpeg_frame(&jpeg_data) {
                        ai_tracker_clone.inner().track_target(&detection, width, height).await;
                    }
                }
            });

            // 🎯 关键修复：窗口启动时自动最大化到工作区域
            // 这确保窗口完全适应屏幕工作区域，排除任务栏
            let main_window = app.get_webview_window("main").unwrap();
            let _ = main_window.maximize();

            // 根据启动参数设置初始URL
            if start_as_student {
                println!("[Main] 🎓 以学生端模式启动...");
                main_window.eval(&format!("window.location.hash = '#/student'"))?;
                main_window.set_title("实训教学实践系统 - 学生端").unwrap();
            } else if start_as_server {
                println!("[Main] 🖥️ 以服务端模式启动...");
                main_window.eval(&format!("window.location.hash = '#/server'"))?;
                main_window.set_title("实训教学实践系统 - 服务端").unwrap();
            } else if start_as_license {
                println!("[Main] 🔑 以授权管理模式启动...");
                main_window.eval(&format!("window.location.hash = '#/license'"))?;
                main_window.set_title("实训教学实践系统 - 授权管理").unwrap();
            } else {
                println!("[Main] 👨🏫 以教师端模式启动...");
                main_window.eval(&format!("window.location.hash = '#/teacher'"))?;
                main_window.set_title("实训教学实践系统 - 教师端").unwrap();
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
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
