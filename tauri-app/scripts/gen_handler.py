# -*- coding: utf-8 -*-
"""生成 main.rs 的 handler 部分：5 个 role 互斥分支。"""
import io

COMMON = [
    # UDP 自动发现
    "start_auto_discovery", "stop_auto_discovery", "get_discovered_servers", "get_best_server_address",
    # 窗口控制
    "minimize_window", "maximize_window", "close_window", "exit_application",
    # 设置
    "get_settings", "save_settings", "get_default_recording_path", "select_directory",
    # 注册授权
    "get_machine_code", "get_registration_status", "activate_registration", "deactivate_registration",
    "generate_registration_codes", "list_registration_codes", "revoke_registration_code",
    "import_registration_codes", "export_registration_codes",
    # 系统
    "get_system_info", "check_port_available",
    # 文件
    "read_file", "write_file", "write_binary_file", "file_exists", "create_dir",
    # 模型
    "list_models", "download_model", "download_segmentation_model", "delete_model", "clear_model_cache",
    "download_reid_model", "check_reid_model",
    # 音频
    "start_audio_capture", "stop_audio_capture", "get_audio_capture_status",
    "get_audio_devices", "get_input_devices",
    # 平台
    "get_platform_info", "is_touch_device", "get_linux_distro", "get_device_model", "check_gpu_acceleration",
    # 文档
    "convert_document_to_pdf",
    # 硬件
    "detect_hardware_acceleration",
    # 布局
    "save_layout", "load_layout", "list_saved_layouts", "delete_layout", "export_layout", "import_layout",
    # 通用
    "generate_video_filename_cmd",
    "start_file_share_server", "stop_file_share_server", "get_file_share_server_info",
    "get_app_version",
]

RECEIVER_UI = [
    "get_receiver_config", "save_receiver_config", "receiver_connected", "receiver_disconnected",
    "receiver_exit", "show_receiver", "hide_receiver",
]

SERVER_MANAGE = ["start_backend_server", "stop_backend_server", "check_backend_status"]

STREAMING_SERVER = [
    "start_zlmediakit", "stop_zlmediakit", "check_zlmediakit_status",
    "add_rtsp_proxy", "remove_rtsp_proxy", "proxy_local_video", "proxy_network_stream",
    "stop_stream_proxy", "control_stream_audio", "get_active_streams", "check_stream_status",
    "start_canvas_live_streaming", "stop_canvas_live_streaming", "get_live_stream_info", "get_all_live_streams",
    "validate_rtsp_address", "try_multiple_rtsp_templates_cmd",
    "start_tcp_live_streaming", "stop_tcp_live_streaming", "get_tcp_live_stream_info",
    "get_all_tcp_live_streams", "get_tcp_live_viewers", "connect_to_tcp_live", "test_tcp_live_connection",
]

CAMERA_DB = [
    "init_camera_database", "save_camera_config", "get_all_cameras", "get_camera_by_id",
    "delete_camera_config", "update_camera_status", "get_online_camera_count",
    "get_offline_camera_count", "start_camera_status_monitor",
]

WEBRTC = ["proxy_webrtc_push"]

CAPTURE_DEVICE = [
    "proxy_local_camera", "list_capture_devices", "start_capture_device", "stop_capture_device",
    "scanner_take_photo", "set_scanner_configuration", "list_recorded_videos",
    "delete_recorded_video", "get_cleanup_policy", "set_cleanup_policy",
]

MOBILE_SCREEN = [
    "proxy_mobile_screen", "register_mobile_connection", "mobile_heartbeat",
    "disconnect_mobile", "get_mobile_connections",
]

PTZ = [
    "ptz_move_absolute", "ptz_move_click", "ptz_zoom_to_region", "ptz_absolute_zoom",
    "ptz_relative_move", "ptz_continuous_move", "ptz_stop", "ptz_goto_preset",
    "ptz_register_device", "register_onvif_device_with_rtsp", "ptz_get_presets",
    "ptz_set_preset", "ptz_remove_preset", "ptz_set_speed", "ptz_list_devices",
    "check_ptz_capability", "get_camera_details", "update_camera_config",
    "remove_camera_device", "get_onvif_stream_uri", "get_device_rtsp_url",
    "set_device_rtsp_url", "try_common_rtsp_templates", "probe_rtsp_connection",
    "detect_onvif_services", "test_onvif_connection", "diagnose_onvif_flow",
    "test_tcp_connection", "ptz_get_current_position", "ptz_get_device_info",
    "ptz_start_cruise", "ptz_stop_cruise", "ptz_goto_home", "ptz_quick_register",
    "ptz_get_device_fov", "ptz_set_device_fov", "ptz_detect_device_fov",
    "ptz_calibrate_fov", "ptz_system_diagnostic",
    "ptz_start_focus", "ptz_stop_focus", "ptz_set_auto_focus",
    "scan_network_cameras", "scan_local_subnet", "scan_local_subnet_with_progress",
    "scan_all_network_interfaces", "scan_specific_subnets", "discover_all_cameras",
    "get_local_ip", "get_lan_ip_candidates", "get_network_interfaces_info",
    "resolve_rtsp", "probe_rtsp_candidates",
]

PTZ_AI_TRACK = [
    "ptz_start_ai_tracking", "ptz_stop_ai_tracking", "ptz_set_ai_tracking_region",
    "ptz_update_ai_target", "ai_load_model", "ai_auto_load_model", "ai_start_tracking",
    "ai_stop_tracking", "ai_get_tracking_status", "ai_lock_target", "ai_unlock_target",
]

FIRE_DETECTION = ["detect_fire_smoke", "quick_color_check"]

SPEECH = [
    "start_speech_recognition", "stop_speech_recognition", "get_speech_recognition_status",
    "init_whisper", "recognize_audio", "cleanup_whisper", "get_whisper_status",
    "download_whisper_model", "delete_whisper_model", "check_whisper_model_exists",
]

RECORDING = [
    "stop_recording", "pause_recording", "resume_recording", "get_active_recordings",
    "get_latest_preview_frame", "cleanup_preview_frames", "save_recording_template",
    "load_recording_templates", "delete_recording_template", "switch_active_camera",
    "start_multicam_recording", "start_rtmp_streaming", "stop_rtmp_streaming",
    "start_vr_recording",
    "start_frame_recording", "stop_frame_recording", "push_canvas_frame",
    "get_active_frame_sessions",
]

TTS = ["tts_speak", "tts_stop", "tts_is_available", "tts_get_voices"]

AIRPLAY = [
    "start_airplay_service", "stop_airplay_service", "get_airplay_status",
    "get_airplay_sessions", "disconnect_airplay_session",
]

POWER_CTRL = [
    "wol_send_magic_packet", "remote_power_off", "remote_restart", "remote_sleep",
    "local_shutdown", "local_restart", "local_sleep",
    "get_power_action_history", "batch_power_action",
]

POWER_RECEIVER = ["local_shutdown", "local_restart", "local_sleep"]

SUBTITLE = ["start_video_audio_capture", "stop_video_audio_capture"]

STREAMING_RECEIVE = ["start_rtsp_stream", "stop_rtsp_stream", "get_active_rtsp_sessions"]

LOW_LATENCY = [
    "llp_start_playback", "llp_stop_playback", "llp_pause_playback", "llp_resume_playback",
    "llp_get_session_info", "llp_get_active_sessions",
]

AI_VISION = [
    "set_coco_dataset_path", "get_coco_dataset_path", "validate_coco_dataset",
    "get_coco_dataset_stats", "search_coco_images_by_category", "coco_load_images",
    "coco_get_annotations", "coco_get_categories",
    "analyze_image", "get_analysis_history", "clear_analysis_history",
    "set_exam_config", "get_exam_config", "start_batch_test", "analyze_exam_results",
    "get_vision_service_status",
    "start_python_inference", "stop_python_inference", "check_python_inference_status",
    "restart_python_inference",
]

ROLES = {
    "role-teacher": (
        COMMON + SERVER_MANAGE + STREAMING_SERVER + CAMERA_DB + WEBRTC + CAPTURE_DEVICE
        + MOBILE_SCREEN + PTZ + PTZ_AI_TRACK + FIRE_DETECTION + SPEECH + RECORDING
        + TTS + AIRPLAY + POWER_CTRL + SUBTITLE + STREAMING_RECEIVE + AI_VISION
    ),
    "role-student": COMMON + SPEECH + STREAMING_RECEIVE + LOW_LATENCY + POWER_RECEIVER,
    "role-server": (
        COMMON + SERVER_MANAGE + STREAMING_SERVER + CAMERA_DB + CAPTURE_DEVICE
        + PTZ + STREAMING_RECEIVE + AI_VISION
    ),
    "role-receiver": (
        COMMON + RECEIVER_UI + SPEECH + STREAMING_RECEIVE + LOW_LATENCY
        + POWER_RECEIVER + RECORDING
    ),
    "role-license": COMMON,
}


def render(role: str, cmds):
    lines = [
        f"    // ===== 注册命令处理器（{role}，按需编译） =====",
        f'    #[cfg(feature = "{role}")]',
        "    let handler = tauri::generate_handler![",
    ]
    for c in cmds:
        lines.append(f"        {c},")
    lines.append("    ];")
    lines.append("")
    return "\n".join(lines)


def main():
    src_path = "src-tauri/src/main.rs"
    with io.open(src_path, "r", encoding="utf-8") as f:
        src = f.read()

    start_marker = "    // ===== 注册命令处理器"
    end_marker = "    // ===== 启动应用 ====="
    start = src.index(start_marker)
    # 找到起始标记往后的下一个空行前的行（注释行本身），从注释行起点替换
    start = src.rfind("    // ===== 注册命令处理器", 0, start + 1)
    end = src.index(end_marker)

    blocks = []
    for role, cmds in ROLES.items():
        blocks.append(render(role, cmds))
    new_handler = "\n".join(blocks)

    new_src = src[:start] + new_handler + "\n" + src[end:]
    with io.open(src_path, "w", encoding="utf-8", newline="") as f:
        f.write(new_src)
    print("handler 已替换，共生成 %d 个分支" % len(ROLES))


if __name__ == "__main__":
    main()