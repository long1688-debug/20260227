#[cfg(feature = "ptz-ai-track")]
use crate::ai_tracker::AiTracker;
use crate::ptz::discovery::DiscoveredOnvifDevice;
use crate::ptz::onvif::{OnvifCamera, StreamUri};
use crate::ptz::PtzDeviceManager;
use crate::rtsp_resolver::{resolve_rtsp, RtspResolveRequest};
use roxmltree::Document;
use std::time::Duration;
// Manager 仅 pt-ai-track 相关命令中通过 app_handle.path() 使用（teacher 组合）
#[cfg(feature = "ptz-ai-track")]
use tauri::Manager;
#[cfg(feature = "ptz-ai-track")]
use tauri::Emitter;
use tauri::State;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// 绝对位置移动（点击画面控制 / 划框变倍）
/// pan: 水平位置/偏移，范围 [-1.0, 1.0]，-1为最左，1为最右
/// tilt: 垂直位置/偏移，范围 [-1.0, 1.0]，1为最上，-1为最下
/// zoom: 变焦倍数，范围 [1.0, 10.0]
/// is_frame_zoom: 是否为划框变倍模式（true=划框变倍，false=点击移动）
#[tauri::command]
pub async fn ptz_move_absolute(
    device_id: String,
    pan: f64,
    tilt: f64,
    zoom: f64,
    hfov: Option<f64>,
    vfov: Option<f64>,
    is_frame_zoom: Option<bool>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let frame_zoom = is_frame_zoom.unwrap_or(false);
    log::info!("[ptz_move_absolute] 设备={} pan={:.4} tilt={:.4} zoom={:.2} is_frame_zoom={:?} -> 实际={}",
        device_id, pan, tilt, zoom, is_frame_zoom, frame_zoom);
    match manager.absolute_move_with_fov(&device_id, pan, tilt, zoom, hfov, vfov, frame_zoom).await {
        Ok(_) => Ok(serde_json::json!({
            "success": true,
            "message": "云台已响应",
            "pan": pan,
            "tilt": tilt,
            "zoom": zoom,
            "isFrameZoom": frame_zoom
        })),
        Err(e) => {
            log::error!("PTZ绝对移动失败: {} - {}", device_id, e);
            Err(format!("PTZ控制失败: {}", e))
        }
    }
}

/// 点击画面移动（带自动降级）
/// 前端已完成 FOV 补偿计算，传入的 pan/tilt 是增量式绝对目标位置
/// 优先尝试 AbsoluteMove，若设备不支持则自动降级为 RelativeMove
/// current_pan/tilt/zoom: 前端缓存的当前位置（用于计算相对偏移量）
#[tauri::command]
pub async fn ptz_move_click(
    device_id: String,
    pan: f64,
    tilt: f64,
    zoom: f64,
    current_pan: Option<f64>,
    current_tilt: Option<f64>,
    current_zoom: Option<f64>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let cur_pan = current_pan.unwrap_or(0.0);
    let cur_tilt = current_tilt.unwrap_or(0.0);
    let cur_zoom = current_zoom.unwrap_or(1.0);

    match manager
        .absolute_move_with_fallback(&device_id, pan, tilt, zoom, cur_pan, cur_tilt, cur_zoom)
        .await
    {
        Ok(method) => Ok(serde_json::json!({
            "success": true,
            "method": method,
            "message": if method == "absolute" { "绝对移动成功" } else { "降级为相对移动成功" },
            "pan": pan,
            "tilt": tilt,
            "zoom": zoom
        })),
        Err(e) => {
            log::error!("PTZ点击移动失败: {} - {}", device_id, e);
            Err(format!("PTZ控制失败: {}", e))
        }
    }
}

/// 画框区域变焦（拖动选择区域后自动计算目标位置和变焦倍数）
/// pan: 水平位置，范围 [-1.0, 1.0]，-1为最左，1为最右
/// tilt: 垂直位置，范围 [-1.0, 1.0]，1为最上，-1为最下
/// zoom: 归一化变焦值，范围 [0.0, 1.0]，0为最小，1为最大
#[tauri::command]
pub async fn ptz_zoom_to_region(
    device_id: String,
    pan: f64,
    tilt: f64,
    zoom: f64,
    hfov: Option<f64>,
    vfov: Option<f64>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let normalized_zoom = zoom.clamp(0.0, 1.0);

    // 🎯 使用设备实际 zoom 范围映射，不再硬编码 [1, 10]
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| "设备未注册".to_string())?;
    let ranges = cam.get_ptz_ranges();
    let zoom_min = ranges.zoom_min;
    let zoom_max = ranges.zoom_max;
    drop(cam);

    let zoom_value = zoom_min + normalized_zoom * (zoom_max - zoom_min);
    log::info!(
        "[{}] 画框变焦: normalized={}, device_zoom_range=[{}, {}], target_zoom={}",
        device_id, normalized_zoom, zoom_min, zoom_max, zoom_value
    );

    manager
        .absolute_move_with_fov(&device_id, pan, tilt, zoom_value, hfov, vfov, false)
        .await
        .map(|_| format!("云台已变焦到 {:.1}x", zoom_value))
        .map_err(|e| format!("PTZ变焦失败: {}", e))
}

/// 纯变焦控制（保持当前 pan/tilt 位置，仅改变 zoom）
/// zoom: 用户空间变焦值，使用设备实际 zoom 范围限制
#[tauri::command]
pub async fn ptz_absolute_zoom(
    device_id: String,
    zoom: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    // 先获取设备的 zoom 范围
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| format!("设备未注册: {}", device_id))?;
    let ranges = cam.get_ptz_ranges();
    let zoom_min = ranges.zoom_min;
    let zoom_max = ranges.zoom_max;
    drop(cam);

    // 将 zoom 限制到设备的实际范围
    let zoom_clamped = zoom.clamp(zoom_min, zoom_max);

    // 获取当前位置
    let position = manager
        .get_current_position(&device_id)
        .await
        .map_err(|e| format!("获取当前位置失败: {}", e))?;

    manager
        .absolute_move(&device_id, position.pan, position.tilt, zoom_clamped)
        .await
        .map(|_| {
            serde_json::json!({
                "success": true,
                "message": format!("已变焦到 {}", zoom_clamped),
                "pan": position.pan,
                "tilt": position.tilt,
                "zoom": zoom_clamped
            })
        })
        .map_err(|e| format!("变焦失败: {}", e))
}

/// 相对移动
#[tauri::command]
pub async fn ptz_relative_move(
    device_id: String,
    pan: f64,
    tilt: f64,
    zoom: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| "设备未注册".to_string())?;

    cam.relative_move(pan, tilt, zoom)
        .await
        .map(|_| "相对移动指令已发送".into())
        .map_err(|e| format!("相对移动失败: {}", e))
}

/// 连续移动
#[tauri::command]
pub async fn ptz_continuous_move(
    device_id: String,
    pan: f64,
    tilt: f64,
    zoom: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| "设备未注册".to_string())?;

    cam.continuous_move(pan, tilt, zoom)
        .await
        .map(|_| "连续移动指令已发送".into())
        .map_err(|e| format!("连续移动失败: {}", e))
}

/// 停止移动
#[tauri::command]
pub async fn ptz_stop(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| "设备未注册".to_string())?;

    cam.stop()
        .await
        .map(|_| "云台已停止".into())
        .map_err(|e| format!("停止失败: {}", e))
}

/// 预置位调用
#[tauri::command]
pub async fn ptz_goto_preset(
    device_id: String,
    preset_token: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| "设备未注册".to_string())?;

    cam.goto_preset(&preset_token)
        .await
        .map(|_| format!("已切换到预置位: {}", preset_token))
        .map_err(|e| format!("预置位调用失败: {}", e))
}

/// 局域网 ONVIF 设备发现
#[tauri::command]
pub async fn onvif_discover_devices(
    timeout_secs: u64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<Vec<DiscoveredOnvifDevice>, String> {
    let devs = manager.discover(timeout_secs).await;
    Ok(devs)
}

/// 注册发现的设备
#[tauri::command]
pub async fn ptz_register_device(
    ip: String,
    username: String,
    password: String,
    name: Option<String>,
    port: Option<u16>,
    path: Option<String>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let onvif_port = port.unwrap_or(2000);
    let onvif_path = path.unwrap_or_else(|| "/onvif/device_service".to_string());
    let dev = DiscoveredOnvifDevice {
        ip: ip.clone(),
        xaddr: format!("http://{}:{}{}", ip, onvif_port, onvif_path),
        name: name.unwrap_or_else(|| format!("ONVIF_{}", ip)),
        hardware_id: "Generic".to_string(),
    };

    manager
        .register_discovered(&dev, &username, &password, port, None)
        .await
}

/// 获取指定设备的预置位列表
#[tauri::command]
pub async fn ptz_get_presets(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<Vec<crate::ptz::onvif::PresetInfo>, String> {
    manager
        .get_presets(&device_id)
        .await
        .map_err(|e| format!("获取预置位失败: {}", e))
}

/// 设置预置位
#[tauri::command]
pub async fn ptz_set_preset(
    device_id: String,
    preset_name: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .set_preset(&device_id, &preset_name)
        .await
        .map_err(|e| format!("设置预置位失败: {}", e))
}

/// 删除预置位
#[tauri::command]
pub async fn ptz_remove_preset(
    device_id: String,
    preset_token: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .remove_preset(&device_id, &preset_token)
        .await
        .map(|_| format!("删除预置位成功: {}", preset_token))
        .map_err(|e| format!("删除预置位失败: {}", e))
}

/// 设置云台速度
#[tauri::command]
pub async fn ptz_set_speed(
    device_id: String,
    speed: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .set_ptz_speed(&device_id, speed)
        .await
        .map(|_| format!("云台速度已设置为 {}", speed))
        .map_err(|e| format!("设置云台速度失败: {}", e))
}

/// 设置 Tilt 方向反转
/// 部分设备的 Tilt 坐标系与标准相反，需要开启此选项
#[tauri::command]
pub async fn ptz_set_invert_tilt(
    device_id: String,
    invert: bool,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .set_invert_tilt(&device_id, invert)
        .await
        .map(|_| format!("Tilt方向反转已设置为 {}", invert))
        .map_err(|e| format!("设置Tilt方向反转失败: {}", e))
}

/// 设置 Pan 方向反转
/// 部分设备的 Pan 坐标系与标准相反，需要开启此选项
#[tauri::command]
pub async fn ptz_set_invert_pan(
    device_id: String,
    invert: bool,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .set_invert_pan(&device_id, invert)
        .await
        .map(|_| format!("Pan方向反转已设置为 {}", invert))
        .map_err(|e| format!("设置Pan方向反转失败: {}", e))
}

#[tauri::command]
pub async fn ptz_set_ptz_ranges(
    device_id: String,
    pan_min: f64,
    pan_max: f64,
    tilt_min: f64,
    tilt_max: f64,
    zoom_min: f64,
    zoom_max: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .set_ptz_ranges(&device_id, pan_min, pan_max, tilt_min, tilt_max, zoom_min, zoom_max, None, None)
        .await
        .map(|_| format!("PTZ坐标系范围已设置: pan=[{}, {}], tilt=[{}, {}], zoom=[{}, {}]",
            pan_min, pan_max, tilt_min, tilt_max, zoom_min, zoom_max))
        .map_err(|e| format!("设置PTZ坐标系范围失败: {}", e))
}

/// 列出所有已注册设备
#[tauri::command]
pub async fn ptz_list_devices(manager: State<'_, PtzDeviceManager>) -> Result<Vec<String>, String> {
    Ok(manager.list_devices().await)
}

/// 获取 PTZ 设备的详细状态和范围信息（调试用）
#[tauri::command]
pub async fn ptz_get_device_info(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| format!("设备未注册: {}", device_id))?;

    let status = cam.get_status().await.unwrap_or(crate::ptz::onvif::PtzPosition { pan: 0.0, tilt: 0.0, zoom: 1.0 });
    let ranges = cam.get_ptz_ranges();

    // 🎯 自动检测并校正 zoom 范围：设备返回 [0,1] 范围的 zoom，但配置仍是默认 [1,10]
    let (zoom_min, zoom_max) = if status.zoom >= 0.0 && status.zoom <= 1.0 && ranges.is_zoom_range_default() {
        log::warn!("[{}] 🔄 自动校正 zoom 范围: 设备返回 zoom={}，配置为默认 [1,10]，校正为 [0,1]",
            device_id, status.zoom);
        let _ = manager.set_ptz_ranges(&device_id,
            ranges.pan_min, ranges.pan_max,
            ranges.tilt_min, ranges.tilt_max,
            0.0, 1.0,
            None, None).await;
        (0.0, 1.0)
    } else {
        (ranges.zoom_min, ranges.zoom_max)
    };

    Ok(serde_json::json!({
        "device_id": device_id,
        "current_pan": status.pan,
        "current_tilt": status.tilt,
        "current_zoom": status.zoom,
        "pan_min": ranges.pan_min,
        "pan_max": ranges.pan_max,
        "tilt_min": ranges.tilt_min,
        "tilt_max": ranges.tilt_max,
        "zoom_min": zoom_min,
        "zoom_max": zoom_max,
        "pan_range": ranges.pan_max - ranges.pan_min,
        "tilt_range": ranges.tilt_max - ranges.tilt_min,
    }))
}

/// 检测设备是否支持 PTZ 云台功能
/// 返回 { device_id, has_ptz: bool, ptz_service_url?: string }
#[tauri::command]
pub async fn check_ptz_capability(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let has_ptz = manager
        .check_ptz_capability(&device_id)
        .await
        .map_err(|e| format!("PTZ 能力检测失败: {}", e))?;

    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| format!("设备未注册: {}", device_id))?;

    let ptz_url = cam
        .ptz_service_url()
        .cloned();

    Ok(serde_json::json!({
        "device_id": device_id,
        "has_ptz": has_ptz,
        "ptz_service_url": ptz_url,
    }))
}

/// 🎯 更新摄像机配置参数（支持注册新设备或更新已注册设备）
#[tauri::command]
pub async fn update_camera_config(
    device_id: String,
    name: Option<String>,
    username: Option<String>,
    password: Option<String>,
    ip: Option<String>,
    port: Option<u16>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    log::info!("🔧 更新/注册设备配置: {}", device_id);

    // 尝试获取现有设备
    let existing_camera = manager.get(&device_id).await;

    if let Some(camera) = existing_camera {
        // 情况 1：设备已存在，执行更新逻辑
        let new_ip = ip.unwrap_or_else(|| camera.ip().to_string());
        let new_port = port.unwrap_or(camera.port());
        let new_username = username.unwrap_or_else(|| camera.username().to_string());
        let new_password = password.unwrap_or_else(|| camera.password().to_string());
        let new_name = name.unwrap_or_else(|| camera.id.clone());

        let preserved_rtsp_url = manager.get_rtsp_url(&device_id).await;

        // 注销旧设备
        manager.unregister(&device_id).await;

        // 注册新设备
        let new_camera = OnvifCamera::new(
            &new_name,
            &new_ip,
            new_port,
            &new_username,
            &new_password,
            camera.profile_token(),
        );

        let new_id = new_camera.id.clone();
        manager.register(new_camera).await;

        if let Some(rtsp_url) = preserved_rtsp_url {
            let _ = manager.set_rtsp_url(&new_id, rtsp_url).await;
        }

        log::info!("✅ 设备配置已更新: {} -> {}", device_id, new_id);
        Ok(format!("设备配置已更新，新ID: {}", new_id))
    } else {
        // 情况 2：设备不存在，尝试作为新设备注册
        let new_ip = ip.ok_or("注册新设备时必须提供 IP 地址")?;
        let new_username = username.ok_or("注册新设备时必须提供用户名")?;
        let new_password = password.ok_or("注册新设备时必须提供密码")?;
        let new_port = port.unwrap_or(80);
        let new_name = name.unwrap_or_else(|| device_id.clone());

        let new_camera = OnvifCamera::new(
            &new_name,
            &new_ip,
            new_port,
            &new_username,
            &new_password,
            "",
        );

        let new_id = new_camera.id.clone();
        manager.register(new_camera).await;

        log::info!("✅ 新设备已注册: {}", new_id);
        Ok(format!("新设备已成功注册，ID: {}", new_id))
    }
}

/// 🎯 设置设备的 ONVIF 配置（更新已注册设备或注册新设备）
/// config 为 JSON 对象，可包含字段: username, password, ip, port, name
/// 复用 update_camera_config 的注册/更新逻辑
#[tauri::command]
pub async fn set_device_onvif_config(
    device_id: String,
    config: serde_json::Value,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    log::info!("[set_device_onvif_config] 更新设备 ONVIF 配置: {}", device_id);

    // 从 config JSON 中提取可选字段
    let name = config.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
    let username = config.get("username").and_then(|v| v.as_str()).map(|s| s.to_string());
    let password = config.get("password").and_then(|v| v.as_str()).map(|s| s.to_string());
    let ip = config.get("ip").and_then(|v| v.as_str()).map(|s| s.to_string());
    let port = config.get("port").and_then(|v| v.as_u64()).map(|p| p as u16);

    // 复用 update_camera_config 的注册/更新逻辑
    let existing_camera = manager.get(&device_id).await;

    if let Some(camera) = existing_camera {
        // 情况 1：设备已存在，执行更新
        let new_ip = ip.unwrap_or_else(|| camera.ip().to_string());
        let new_port = port.unwrap_or(camera.port());
        let new_username = username.unwrap_or_else(|| camera.username().to_string());
        let new_password = password.unwrap_or_else(|| camera.password().to_string());
        let new_name = name.unwrap_or_else(|| camera.id.clone());

        let preserved_rtsp_url = manager.get_rtsp_url(&device_id).await;

        // 注销旧设备
        manager.unregister(&device_id).await;

        // 注册新设备（保留原有 profile_token）
        let new_camera = OnvifCamera::new(
            &new_name,
            &new_ip,
            new_port,
            &new_username,
            &new_password,
            camera.profile_token(),
        );

        let new_id = new_camera.id.clone();
        manager.register(new_camera).await;

        if let Some(rtsp_url) = preserved_rtsp_url {
            let _ = manager.set_rtsp_url(&new_id, rtsp_url).await;
        }

        log::info!("✅ 设备 ONVIF 配置已更新: {} -> {}", device_id, new_id);
        Ok(format!("设备 ONVIF 配置已更新，新ID: {}", new_id))
    } else {
        // 情况 2：设备不存在，作为新设备注册
        let new_ip = ip.ok_or("注册新设备时 config 中必须提供 ip")?;
        let new_username = username.ok_or("注册新设备时 config 中必须提供 username")?;
        let new_password = password.ok_or("注册新设备时 config 中必须提供 password")?;
        let new_port = port.unwrap_or(80);
        let new_name = name.unwrap_or_else(|| device_id.clone());

        let new_camera = OnvifCamera::new(
            &new_name,
            &new_ip,
            new_port,
            &new_username,
            &new_password,
            "",
        );

        let new_id = new_camera.id.clone();
        manager.register(new_camera).await;

        log::info!("✅ 新设备已通过 ONVIF 配置注册: {}", new_id);
        Ok(format!("新设备已成功注册，ID: {}", new_id))
    }
}

/// 解析 ONVIF 设备 URL，返回 (ip, port)
/// 例: "http://192.168.1.100:80/onvif/device_service" -> ("192.168.1.100", 80)
fn parse_onvif_device_url(device_url: &str) -> Result<(String, u16), String> {
    let parsed = url::Url::parse(device_url)
        .map_err(|e| format!("无效的设备 URL: {}", e))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "设备 URL 缺少主机地址".to_string())?
        .to_string();
    let port = parsed.port_or_known_default().unwrap_or(80);
    Ok((host, port))
}

/// 根据 URL 获取摄像机实例
/// 优先复用已注册设备（避免重复探测 Profile Token），否则构造临时实例并探测
async fn get_onvif_camera_by_url(
    manager: &PtzDeviceManager,
    ip: &str,
    port: u16,
    username: &str,
    password: &str,
) -> Result<OnvifCamera, String> {
    // 1. 优先在已注册设备中按 IP 匹配（复用已探测的 Profile Token）
    for id in manager.list_devices().await {
        if let Some(cam) = manager.get(&id).await {
            if cam.ip() == ip {
                return Ok(cam);
            }
        }
    }

    // 2. 未注册：构造临时实例并最佳努力探测 Profile Token
    log::info!(
        "[onvif_ptz] 设备 {}:{} 未注册，构造临时实例并探测 Profile Token",
        ip,
        port
    );
    let mut camera = OnvifCamera::new(ip, ip, port, username, password, "");
    match camera.detect_and_set_profile_token().await {
        Ok(()) => Ok(camera),
        Err(e) => {
            log::warn!(
                "[onvif_ptz] Profile Token 探测失败({})，将使用空 token 继续尝试",
                e
            );
            Ok(camera)
        }
    }
}

/// 🎯 ONVIF PTZ 控制（按设备 URL 直接控制，无需预先注册）
/// action 支持: left / right / up / down / zoom_in / zoom_out / stop
/// speed 为移动速度 [0.0, 1.0]，默认 0.5
#[tauri::command]
pub async fn onvif_ptz(
    device_url: String,
    username: String,
    password: String,
    action: String,
    speed: Option<f64>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let (ip, port) = parse_onvif_device_url(&device_url)?;
    let speed = speed.unwrap_or(0.5).clamp(0.0, 1.0);
    let action_lower = action.to_lowercase();

    // 获取摄像机实例（优先复用已注册设备）
    let camera = get_onvif_camera_by_url(&manager, &ip, port, &username, &password).await?;

    // stop 动作：直接停止
    if action_lower == "stop" {
        return camera
            .stop()
            .await
            .map(|_| {
                serde_json::json!({
                    "success": true,
                    "action": "stop",
                    "device_url": device_url
                })
            })
            .map_err(|e| format!("ONVIF PTZ 停止失败: {}", e));
    }

    // 根据动作计算 pan/tilt/zoom 速度向量
    let (pan, tilt, zoom) = match action_lower.as_str() {
        "left" => (-speed, 0.0, 0.0),
        "right" => (speed, 0.0, 0.0),
        "up" => (0.0, speed, 0.0),
        "down" => (0.0, -speed, 0.0),
        "zoom_in" | "zoomin" => (0.0, 0.0, speed),
        "zoom_out" | "zoomout" => (0.0, 0.0, -speed),
        other => {
            return Err(format!(
                "不支持的 PTZ 动作: {}（支持: left/right/up/down/zoom_in/zoom_out/stop）",
                other
            ));
        }
    };

    // 转发到已有 PTZ 连续移动控制逻辑
    camera
        .continuous_move(pan, tilt, zoom)
        .await
        .map(|_| {
            serde_json::json!({
                "success": true,
                "action": action,
                "speed": speed,
                "pan": pan,
                "tilt": tilt,
                "zoom": zoom,
                "device_url": device_url
            })
        })
        .map_err(|e| format!("ONVIF PTZ 控制失败: {}", e))
}

/// 🎯 停止 ONVIF PTZ 移动（按设备 URL 直接控制）
#[tauri::command]
pub async fn onvif_ptz_stop(
    device_url: String,
    username: String,
    password: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let (ip, port) = parse_onvif_device_url(&device_url)?;

    let camera = get_onvif_camera_by_url(&manager, &ip, port, &username, &password).await?;

    camera
        .stop()
        .await
        .map(|_| {
            serde_json::json!({
                "success": true,
                "action": "stop",
                "device_url": device_url
            })
        })
        .map_err(|e| format!("ONVIF PTZ 停止失败: {}", e))
}

/// 🎯 ONVIF 获取预置位列表（按设备 URL 直接查询，无需预先注册）
#[tauri::command]
pub async fn onvif_get_presets(
    device_url: String,
    username: String,
    password: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<Vec<String>, String> {
    let (ip, port) = parse_onvif_device_url(&device_url)?;
    let camera = get_onvif_camera_by_url(&manager, &ip, port, &username, &password).await?;

    let presets = camera
        .get_presets()
        .await
        .map_err(|e| format!("获取预置位失败: {}", e))?;

    Ok(presets.iter().map(|p| p.token.clone()).collect())
}

/// 🎯 ONVIF 跳转到预置位（按设备 URL 直接控制，无需预先注册）
#[tauri::command]
pub async fn onvif_goto_preset(
    device_url: String,
    username: String,
    password: String,
    preset_token: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let (ip, port) = parse_onvif_device_url(&device_url)?;
    let camera = get_onvif_camera_by_url(&manager, &ip, port, &username, &password).await?;

    camera
        .goto_preset(&preset_token)
        .await
        .map(|_| format!("已跳转到预置位: {}", preset_token))
        .map_err(|e| format!("跳转预置位失败: {}", e))
}

/// 🎯 删除已注册的摄像机
#[tauri::command]
pub async fn remove_camera_device(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    log::info!("🗑️ 删除设备: {}", device_id);

    manager.unregister(&device_id).await;
    Ok(format!("设备已删除: {}", device_id))
}

/// 🎯 获取设备详细信息
#[tauri::command]
pub async fn get_camera_details(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let camera = manager
        .get(&device_id)
        .await
        .ok_or_else(|| format!("设备未找到: {}", device_id))?;

    let rtsp_url = manager.get_rtsp_url(&device_id).await;

    Ok(serde_json::json!({
        "id": camera.id,
        "ip": camera.ip(),
        "port": camera.port(),
        "username": camera.username(),
        "profile_token": camera.profile_token(),
        "xaddr": format!("http://{}:{}/onvif/device_service", camera.ip(), camera.port()),
        "rtsp_url": rtsp_url
    }))
}

/// 扫描网络摄像机（端口扫描）
#[tauri::command]
pub async fn scan_network_cameras(
    ips: Vec<String>,
    ports: Vec<u16>,
    timeout_secs: u64,
) -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let result = discovery.scan_ports(ips, ports, timeout_secs).await;
    Ok(result)
}

/// 自动扫描本地子网（使用优化后的并发扫描）
#[tauri::command]
pub async fn scan_local_subnet(
    timeout_secs: u64,
) -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    log::info!("开始自动子网扫描，超时时间: {}秒", timeout_secs);

    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let result = discovery.scan_local_subnet(timeout_secs).await;

    log::info!("子网扫描完成，发现 {} 个设备", result.len());
    Ok(result)
}

/// ONVIF WS-Discovery 多播发现（仅 ONVIF 协议，速度快）
#[tauri::command]
pub async fn discover_onvif(
    timeout_secs: u64,
) -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    log::info!("开始 ONVIF WS-Discovery，超时时间: {}秒", timeout_secs);

    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let cameras = discovery.discover_onvif(timeout_secs).await;

    log::info!("ONVIF 发现完成，共发现 {} 个设备", cameras.len());
    Ok(cameras)
}

/// 综合发现（ONVIF + SSDP + 子网扫描）
#[tauri::command]
pub async fn discover_all_cameras(
    timeout_secs: u64,
) -> Result<crate::camera_discovery::ScanResult, String> {
    log::info!("开始综合设备发现，超时时间: {}秒", timeout_secs);

    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let result = discovery.discover_all(timeout_secs).await;

    log::info!("综合发现完成，共发现 {} 个设备", result.cameras.len());
    Ok(result)
}

/// 获取本地 IP 地址
#[tauri::command]
pub fn get_local_ip() -> Result<String, String> {
    crate::camera_discovery::get_local_ip().ok_or_else(|| "Failed to get local IP".to_string())
}

/// 局域网 IP 候选项（供前端选择）
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct LanIpCandidate {
    pub ip: String,
    pub name: String,
    pub is_wireless: bool,
}

/// 获取本机所有可用局域网 IP 候选（WLAN 优先），供手机投屏时用户选择
#[tauri::command]
pub fn get_lan_ip_candidates() -> Vec<LanIpCandidate> {
    #[cfg(target_os = "windows")]
    {
        return get_lan_ip_candidates_windows();
    }
    #[cfg(not(target_os = "windows"))]
    {
        return Vec::new();
    }
}

#[cfg(target_os = "windows")]
fn get_lan_ip_candidates_windows() -> Vec<LanIpCandidate> {
    let ps = "Get-NetAdapter | Where-Object {$_.Status -eq 'Up' -and $_.InterfaceType -ne 'Loopback' -and $_.Name -notmatch 'vEthernet|vmware|docker|virtual|vbox|Default Switch|Hyper-V'} | ForEach-Object { $a=$_; (Get-NetIPAddress -InterfaceIndex $_.ifIndex -AddressFamily IPv4 -ErrorAction SilentlyContinue) | ForEach-Object { [PSCustomObject]@{ip=$_.IPAddress;name=$a.Name;is_wireless=($a.InterfaceType -eq 71 -or $a.PhysicalMediaType -eq 'Native 802.11' -or $a.Name -match 'WLAN|Wi-Fi|无线')} } } | ConvertTo-Json -Compress";
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps]);
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let output = match cmd.output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        return Vec::new();
    }
    // ConvertTo-Json 单对象时返回 {} 而非数组，统一包装成数组
    let json = if s.starts_with('[') { s } else { format!("[{}]", s) };
    let mut list = match serde_json::from_str::<Vec<LanIpCandidate>>(&json) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    // 过滤 link-local(169.254.) 与 docker/内部虚拟网段(172.17-31.)
    list.retain(|c| {
        if c.ip.starts_with("169.254.") {
            return false;
        }
        let parts: Vec<&str> = c.ip.split('.').collect();
        if parts.len() >= 2 && parts[0] == "172" {
            if let Ok(b) = parts[1].parse::<u8>() {
                if (17..=31).contains(&b) {
                    return false;
                }
            }
        }
        true
    });
    // WLAN 优先（is_wireless=true 排前）
    list.sort_by(|a, b| b.is_wireless.cmp(&a.is_wireless));
    list
}

/// 扫描本地子网（带实时进度）
#[tauri::command]
pub async fn scan_local_subnet_with_progress(
    timeout_secs: u64,
    app_handle: tauri::AppHandle,
) -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    log::info!("开始带进度的子网扫描，超时时间: {}秒", timeout_secs);

    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let result = discovery
        .scan_local_subnet_with_progress(timeout_secs, &app_handle)
        .await;

    log::info!("子网扫描完成，发现 {} 个设备", result.len());
    Ok(result)
}

/// 扫描所有网络接口（多网卡支持）
#[tauri::command]
pub async fn scan_all_network_interfaces(
    timeout_secs: u64,
    app_handle: tauri::AppHandle,
) -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    log::info!("🔍 开始扫描所有网络接口，超时时间: {}秒", timeout_secs);

    use tauri::Emitter;

    // 获取所有网络接口信息
    let interfaces = crate::camera_discovery::get_all_network_interfaces();

    log::info!("📡 检测到 {} 个有效网络接口:", interfaces.len());
    for iface in &interfaces {
        log::info!(
            "   - {}: {} ({}) [主网卡: {}]",
            iface.name,
            iface.ip,
            iface.subnet,
            iface.is_primary
        );
    }

    if interfaces.is_empty() {
        log::warn!("⚠️ 未找到有效的网络接口！请检查网络连接");
        return Err("未找到有效的网络接口".to_string());
    }

    // 发送接口列表到前端
    let _ = app_handle.emit(
        "network-interfaces",
        serde_json::json!({
            "interfaces": interfaces.iter().map(|iface| {
                serde_json::json!({
                    "name": iface.name,
                    "ip": iface.ip,
                    "subnet": iface.subnet,
                    "is_primary": iface.is_primary
                })
            }).collect::<Vec<_>>(),
            "count": interfaces.len()
        }),
    );

    log::info!("🚀 开始并发扫描所有网卡...");
    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let result = discovery.scan_all_interfaces(timeout_secs).await;

    log::info!("✅ 所有网络接口扫描完成，共发现 {} 个设备", result.len());
    Ok(result)
}

/// 🎯 扫描指定的网段列表（跨网段扫描）
#[tauri::command]
pub async fn scan_specific_subnets(
    subnets: Vec<String>,
    timeout_secs: u64,
) -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    log::info!(
        "🚀 开始扫描指定网段，数量: {}, 超时时间: {}秒",
        subnets.len(),
        timeout_secs
    );

    if subnets.is_empty() {
        return Err("请提供至少一个目标网段".to_string());
    }

    for subnet in &subnets {
        log::info!("   - 目标网段: {}", subnet);
    }

    let discovery = crate::camera_discovery::CameraDiscovery::new();
    let result = discovery.scan_specific_subnets(subnets, timeout_secs).await;

    log::info!("✅ 跨网段扫描完成，共发现 {} 个设备", result.len());
    Ok(result)
}

// 🎯 删除：GB/T 28181和厂商私有协议发现命令
// 现在只使用ONVIF标准协议

// 🎯 RTSP 流管理命令

/// 获取所有网络接口信息（仅用于调试）
#[tauri::command]
pub fn get_network_interfaces_info() -> Result<serde_json::Value, String> {
    let interfaces = crate::camera_discovery::get_all_network_interfaces();

    log::info!("📡 网络接口信息:");
    for iface in &interfaces {
        log::info!(
            "   - {}: {} ({}) [主网卡: {}]",
            iface.name,
            iface.ip,
            iface.subnet,
            iface.is_primary
        );
    }

    Ok(serde_json::json!({
        "interfaces": interfaces.iter().map(|iface| {
            serde_json::json!({
                "name": iface.name,
                "ip": iface.ip,
                "subnet": iface.subnet,
                "is_primary": iface.is_primary
            })
        }).collect::<Vec<_>>(),
        "count": interfaces.len()
    }))
}

/// 启动 RTSP 流转换（RTSP → HTTP-MJPEG）
#[tauri::command]
pub async fn start_rtsp_stream(
    rtsp_url: String,
    username: Option<String>,
    password: Option<String>,
) -> Result<serde_json::Value, String> {
    use crate::rtsp_stream::RtspStreamManager;

    let manager = RtspStreamManager::new();
    let (session_id, stream_url) = manager
        .start_rtsp_stream(rtsp_url, username, password)
        .await?;

    Ok(serde_json::json!({
        "sessionId": session_id,
        "streamUrl": stream_url,
        "status": "running"
    }))
}

/// 停止 RTSP 流
#[tauri::command]
pub async fn stop_rtsp_stream(session_id: String) -> Result<String, String> {
    use crate::rtsp_stream::RtspStreamManager;

    let manager = RtspStreamManager::new();
    manager.stop_rtsp_stream(&session_id).await?;

    Ok("流已停止".to_string())
}

/// 获取所有活跃的 RTSP 流会话
#[tauri::command]
pub fn get_active_rtsp_sessions() -> Vec<serde_json::Value> {
    use crate::rtsp_stream::RtspStreamManager;

    let manager = RtspStreamManager::new();
    manager
        .get_active_sessions()
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": s.id,
                "rtspUrl": s.rtsp_url,
                "streamUrl": s.output_path,
                "port": s.http_port,
                "status": format!("{:?}", s.status),
                "startTime": s.start_time.to_rfc3339()
            })
        })
        .collect()
}

/// 🎯 通过 ONVIF 协议获取摄像机的 RTSP 流地址
/// 支持两种模式：
/// 1. 设备模式：通过device_id使用已注册的设备
/// 2. 直接模式：通过ip、port、username、password直接连接
#[tauri::command]
pub async fn get_onvif_stream_uri(
    device_id: Option<String>,
    ip: Option<String>,
    port: Option<u16>,
    username: Option<String>,
    password: Option<String>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<StreamUri, String> {
    if let Some(device_id) = device_id {
        // 设备模式：使用已注册的设备
        log::info!("🚀 [设备模式] 尝试获取设备 {} 的 RTSP 地址", device_id);

        // 从设备管理器获取已注册的设备
        let camera = manager
            .get(&device_id)
            .await
            .ok_or_else(|| format!("设备未注册: {}", device_id))?;

        // 使用设备内部的IP、端口、用户名和密码信息
        log::info!(
            "🔍 [设备模式] 使用设备信息 - IP: {}, 端口: {}, 用户名: {}",
            camera.ip(),
            camera.port(),
            camera.username()
        );

        // 直接调用设备的get_stream_uri方法
        match camera.get_stream_uri().await {
            Ok(mut uri) => {
                // 标准化URI，确保IP和端口正确
                uri.uri = camera.normalize_rtsp_uri(&uri.uri);

                log::info!("✅ [设备模式] 成功获取RTSP地址: {}", uri.uri);
                Ok(uri)
            }
            Err(e) => {
                log::error!("❌ [设备模式] 获取RTSP地址失败: {}", e);
                log::info!("🔄 尝试使用 RTSP 解析备选方案...");

                let resolve_req = RtspResolveRequest {
                    manufacturer: "".to_string(),
                    host: camera.ip().to_string(),
                    port: camera.port(),
                    username: camera.username().to_string(),
                    password: camera.password().to_string(),
                    onvif_uri: None,
                    onvif_port: Some(camera.port()),
                    scan_mode: false,
                };

                match resolve_rtsp(resolve_req).await {
                    Ok(resolved) => {
                        let resolved_uri = camera.normalize_rtsp_uri(&resolved.uri);
                        log::info!(
                            "✅ [设备模式] ONVIF 失败，RTSP 解析备选成功: {}",
                            resolved_uri
                        );
                        Ok(StreamUri {
                            uri: resolved_uri,
                            protocol: "rtsp".to_string(),
                            timeout: "0".to_string(),
                            media_urls: resolved.media_urls,
                        })
                    }
                    Err(resolve_err) => {
                        log::error!("❌ [设备模式] RTSP 解析备选方案失败: {}", resolve_err);
                        Err(format!(
                            "获取RTSP地址失败: {}; 备选解析失败: {}",
                            e, resolve_err
                        ))
                    }
                }
            }
        }
    } else if let (Some(ip), Some(port), Some(username), Some(password)) =
        (ip, port, username, password)
    {
        // 直接模式：使用提供的IP和端口直接连接
        log::info!("🚀 [直接模式] 尝试获取 {}:{} 的 RTSP 地址", ip, port);

        // 创建临时OnvifCamera实例
        let camera = OnvifCamera::new(
            &format!("temp_{}", ip),
            &ip,
            port,
            &username,
            &password,
            &"default", // 使用默认profile token
        );

        match camera.get_stream_uri().await {
            Ok(uri) => {
                log::info!("✅ [直接模式] 成功获取RTSP地址: {}", uri.uri);
                Ok(uri)
            }
            Err(e) => {
                log::error!("❌ [直接模式] 获取RTSP地址失败: {}", e);
                log::info!("🔄 尝试使用 RTSP 解析备选方案...");

                let resolve_req = RtspResolveRequest {
                    manufacturer: "".to_string(),
                    host: ip,
                    port,
                    username,
                    password,
                    onvif_uri: None,
                    onvif_port: Some(port),
                    scan_mode: false,
                };

                match resolve_rtsp(resolve_req).await {
                    Ok(resolved) => {
                        log::info!(
                            "✅ [直接模式] ONVIF 失败，RTSP 解析备选成功: {}",
                            resolved.uri
                        );
                        Ok(StreamUri {
                            uri: resolved.uri,
                            protocol: "rtsp".to_string(),
                            timeout: "0".to_string(),
                            media_urls: resolved.media_urls,
                        })
                    }
                    Err(resolve_err) => {
                        log::error!("❌ [直接模式] RTSP 解析备选方案失败: {}", resolve_err);
                        Err(format!(
                            "获取RTSP地址失败: {}; 备选解析失败: {}",
                            e, resolve_err
                        ))
                    }
                }
            }
        }
    } else {
        // 参数错误
        Err("参数错误：必须提供device_id，或者同时提供ip、port、username和password".to_string())
    }
}

/// 🎯 尝试使用通用RTSP模板获取流地址（当ONVIF失败时的备选方案）
#[tauri::command]
pub async fn try_common_rtsp_templates(
    ip: String,
    port: u16,
    username: String,
    password: String,
    brand: Option<String>,
) -> Result<Option<String>, String> {
    log::info!("🎬 尝试通用RTSP模板: {}:{}, 品牌: {:?}", ip, port, brand);

    // 根据品牌和端口生成常见的RTSP URL模板
    let templates = generate_rtsp_templates(&ip, port, &brand, &username, &password);

    for template in templates {
        log::info!("🔄 尝试RTSP模板: {}", template);

        // 简单测试RTSP连接（这里只是返回第一个有效的模板）
        // 在实际实现中，可以添加TCP连接测试
        if test_rtsp_connection_simple(&template).await {
            log::info!("✅ RTSP模板验证成功: {}", template);
            return Ok(Some(template));
        }
    }

    log::warn!("⚠️ 所有RTSP模板均失败");
    Ok(None)
}

/// 生成常见的RTSP URL模板
fn generate_rtsp_templates(
    ip: &str,
    port: u16,
    _brand: &Option<String>,
    username: &str,
    password: &str,
) -> Vec<String> {
    let mut templates = Vec::new();

    // 🎯 优先尝试已验证的成功格式 (参考 192.168.5.165)
    templates.push(format!("rtsp://{}:{}/live/av0", ip, port));
    templates.push(format!("rtsp://{}:554/live/av0", ip));

    // 尝试多个常见 RTSP 端口
    let ports_to_try = if port != 554 && port != 2000 && port != 8554 {
        vec![port, 554, 2000, 8554]
    } else if port == 2000 {
        vec![2000, 554, 8554, port]
    } else {
        vec![port, 2000, 554, 8554]
    };

    for &try_port in &ports_to_try {
        // 🎯 基础通用模板
        templates.push(format!("rtsp://{}:{}/stream1", ip, try_port));
        templates.push(format!("rtsp://{}:{}/stream2", ip, try_port));
        templates.push(format!("rtsp://{}:{}/h264", ip, try_port));
        templates.push(format!("rtsp://{}:{}/video.mp4", ip, try_port));

        //  海康威视 (Hikvision)
        templates.push(format!(
            "rtsp://{}:{}/h264/ch1/main/av_stream",
            ip, try_port
        ));
        templates.push(format!("rtsp://{}:{}/Streaming/Channels/101", ip, try_port));
        templates.push(format!("rtsp://{}:{}/Streaming/Channels/102", ip, try_port)); // 子码流

        // 🎯 大华 (Dahua)
        templates.push(format!(
            "rtsp://{}:{}/cam/realmonitor?channel=1&subtype=0",
            ip, try_port
        ));
        templates.push(format!(
            "rtsp://{}:{}/cam/realmonitor?channel=1&subtype=1",
            ip, try_port
        )); // 子码流
        templates.push(format!(
            "rtsp://{}:{}/cgi-bin/mjpeg?channel=1&subtype=0",
            ip, try_port
        ));

        // 🎯 宇视 (Uniview)
        templates.push(format!("rtsp://{}:{}/media/video1", ip, try_port));
        templates.push(format!("rtsp://{}:{}/live/main", ip, try_port));

        // 🎯 Axis
        templates.push(format!("rtsp://{}:{}/axis-media/media.amp", ip, try_port));
        templates.push(format!(
            "rtsp://{}:{}/axis-media/media.amp?videocodec=h264",
            ip, try_port
        ));

        // 🎯 其他常见格式
        templates.push(format!("rtsp://{}:{}/mpeg4", ip, try_port));
        templates.push(format!("rtsp://{}:{}/h264", ip, try_port));
    }

    // 添加带认证的URL（如果需要）
    if !username.is_empty() && !password.is_empty() {
        let mut auth_templates = Vec::new();
        for template in &templates {
            if !template.contains('@') {
                auth_templates.push(
                    template.replace("rtsp://", &format!("rtsp://{}:{}@", username, password)),
                );
            }
        }
        templates.extend(auth_templates);
    }

    // 去重
    templates.sort();
    templates.dedup();

    templates
}

/// 简单的RTSP连接测试 - 尝试建立TCP连接验证地址是否有效
async fn test_rtsp_connection_simple(url: &str) -> bool {
    // 简单的字符串解析，避免对 url crate 的依赖
    let url_lower = url.to_lowercase();

    // 提取主机和端口
    let (host, port) = if let Some(rest) = url_lower.strip_prefix("rtsp://") {
        let parts: Vec<&str> = rest.split('/').next().unwrap_or("").split(':').collect();
        let host = parts.first().unwrap_or(&"").to_string();
        let port = parts
            .get(1)
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(554);
        (host, port)
    } else {
        // 不合法的URL，返回 false
        log::warn!("⚠️ RTSP URL格式不正确: {}", url);
        return false;
    };

    if host.is_empty() {
        log::warn!("⚠️ 无法从RTSP URL中提取主机: {}", url);
        return false;
    }

    //  关键修复：先验证RTSP端口是否开放（只检查554、8554等标准RTSP端口）
    // 如果端口是2000（ONVIF HTTP端口），直接跳过，因为HTTP端口不会响应RTSP协议
    if port == 2000 || port == 80 || port == 443 || port == 8080 {
        log::info!(
            "ℹ️ 跳过非RTSP端口: {}:{} (HTTP端口不响应RTSP协议)",
            host,
            port
        );
        return false;
    }

    // 尝试TCP连接
    match tokio::net::TcpStream::connect((&host[..], port)).await {
        Ok(_) => {
            log::info!("✅ RTSP连接测试成功: {}:{}", host, port);
            true
        }
        Err(e) => {
            log::warn!("⚠️ RTSP连接测试失败: {}:{} - {}", host, port, e);
            false
        }
    }
}

/// 🎯 轻量级 RTSP 探测 - 使用 OPTIONS 请求验证连接
/// 这是一个轻量级的验证方式，不会真正拉流，只是验证地址是否有效
#[tauri::command]
pub async fn probe_rtsp_connection(uri: String, timeout: Option<f64>) -> Result<bool, String> {
    let timeout_duration = Duration::from_secs_f64(timeout.unwrap_or(3.0));

    log::info!(
        "🔍 开始 RTSP 探测: {}, 超时: {}s",
        uri,
        timeout_duration.as_secs_f64()
    );

    // 解析 URL
    let url_lower = uri.to_lowercase();
    let (host, port) = if let Some(rest) = url_lower.strip_prefix("rtsp://") {
        let parts: Vec<&str> = rest.split('/').next().unwrap_or("").split(':').collect();
        let host = parts.first().unwrap_or(&"").to_string();
        let port = parts
            .get(1)
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(554);
        (host, port)
    } else {
        return Err("无效的 RTSP URL，必须以 rtsp:// 开头".to_string());
    };

    if host.is_empty() {
        return Err("无法从 URL 中提取主机地址".to_string());
    }

    let result = tokio::time::timeout(timeout_duration, async {
        // 建立 TCP 连接
        let mut stream = match tokio::net::TcpStream::connect((&host[..], port)).await {
            Ok(s) => s,
            Err(e) => {
                log::warn!("❌ TCP 连接失败: {}", e);
                return false;
            }
        };

        // 发送 OPTIONS 请求
        let request = format!(
            "OPTIONS rtsp://{}/ RTSP/1.0\r\n\
             CSeq: 1\r\n\
             User-Agent: VideoCapture\r\n\
             \r\n",
            host
        );

        if let Err(e) = stream.write_all(request.as_bytes()).await {
            log::warn!("❌ 发送 OPTIONS 请求失败: {}", e);
            return false;
        }

        // 读取响应
        let mut buf = [0u8; 512];
        let n = match stream.read(&mut buf).await {
            Ok(n) => n,
            Err(e) => {
                log::warn!("❌ 读取响应失败: {}", e);
                return false;
            }
        };

        if n == 0 {
            log::warn!("❌ 响应为空");
            return false;
        }

        let response = String::from_utf8_lossy(&buf[..n]);
        log::debug!("📨 RTSP 响应: {}", response.trim());

        // 检查是否包含 RTSP 200 OK 响应
        if response.contains("RTSP/1.0 200") {
            log::info!("✅ RTSP OPTIONS 验证成功");
            true
        } else if response.contains("RTSP/1.0 401") {
            // 401 表示需要认证，但至少说明设备存在
            log::info!("✅ RTSP OPTIONS 验证成功（需要认证）");
            true
        } else {
            log::warn!("❌ RTSP 响应不是 200 或 401");
            false
        }
    })
    .await;

    match result {
        Ok(success) => Ok(success),
        Err(_) => {
            log::warn!("❌ RTSP 探测超时");
            Ok(false)
        }
    }
}

/// 🎯 ONVIF 设备完整配置信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnvifDeviceConfig {
    pub ip: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub device_info: Option<OnvifDeviceInfo>, // 🎯 新增：设备信息
    pub device_service_url: Option<String>,
    pub media_service_url: Option<String>,
    pub profiles: Vec<String>,
    pub rtsp_stream_url: Option<String>,
    pub service_tests: Vec<OnvifServiceTestResult>,
    pub recommended_config: OnvifRecommendedConfig,
}

/// 🎯 ONVIF 设备信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnvifDeviceInfo {
    pub manufacturer: String,
    pub model: String,
    pub firmware_version: String,
    pub serial_number: String,
    pub hardware_id: String,
}

/// 🎯 ONVIF 服务路径检测结果
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnvifServiceTestResult {
    pub path: String,
    pub protocol: String, // "http" or "https"
    pub status: String,   // "success", "failed", "timeout"
    pub status_code: Option<u16>,
    pub response_time_ms: u64,
    pub is_device_service: bool,
    pub is_media_service: bool,
    pub error_message: Option<String>,
}

/// 🎯 推荐的ONVIF配置
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnvifRecommendedConfig {
    pub device_service_path: String,
    pub media_service_path: String,
    pub profile_token: String,
    pub confidence: String, // "high", "medium", "low"
}

/// 🎯 检测并测试所有ONVIF服务路径
/// 返回完整的ONVIF设备配置信息，包括所有可用的服务路径和推荐配置
#[tauri::command]
pub async fn detect_onvif_services(
    ip: String,
    port: u16,
    username: String,
    password: String,
) -> Result<OnvifDeviceConfig, String> {
    use std::time::Instant;

    log::info!("🔍 [ONVIF检测] 开始检测设备 {}:{}", ip, port);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| format!("创建HTTP客户端失败: {}", e))?;

    // 🎯 步骤1: GetDeviceInfo - 验证设备可达性和认证
    log::info!("🔍 [ONVIF检测] 步骤1: 获取设备信息...");
    let device_info = get_device_info(&client, &ip, port, &username, &password).await;

    if let Some(ref info) = device_info {
        log::info!(
            "✅ [ONVIF检测] 设备验证成功: {} {}",
            info.manufacturer,
            info.model
        );
    } else {
        log::warn!("⚠️ [ONVIF检测] 设备验证失败，继续尝试后续步骤");
    }

    let mut service_tests = Vec::new();
    let mut device_service_url: Option<String> = None;
    let mut media_service_url: Option<String> = None;
    let mut profiles: Vec<String> = Vec::new();
    let mut rtsp_stream_url: Option<String> = None;

    // 定义要测试的路径列表
    let protocols = vec!["http", "https"];
    let device_paths = vec![
        "/onvif/device_service",
        "/onvif/device",
        "/cgi-bin/onvif/device_service",
        "/device_service",
        "/onvif/services",
        "/onvif/soap/service",
        "/soap/device_service",
        "/onvif",
        "/",
    ];

    let media_paths = vec![
        "/onvif/Media",
        "/onvif/media",
        "/onvif/media_service",
        "/cgi-bin/onvif/media_service",
        "/media_service",
        "/onvif/media2_service",
        "/onvif/device_service",
        "/onvif/PTZ",
        "/wsdl",
        "/",
        "/onvif",
        "/onvif/services",
        "/onvif/service",
        "/onvif/api",
        "/api/onvif",
        "/onvif/v1",
        "/onvif/v2",
        "/onvif/wsdl",
        "/onvif/soap",
    ];

    // 测试所有设备服务路径
    log::info!("🔍 [ONVIF检测] 测试设备服务路径...");
    for protocol in &protocols {
        for path in &device_paths {
            let url = format!("{}://{}:{}{}", protocol, ip, port, path);
            let start = Instant::now();

            // 当用户名为空时不添加认证头
            let soap = if username.is_empty() {
                r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#
                    .to_string()
            } else {
                format!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#,
                    username, password
                )
            };

            match client
                .post(&url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver10/device/wsdl/GetCapabilities\"",
                )
                .body(soap.clone())
                .send()
                .await
            {
                Ok(res) => {
                    let elapsed = start.elapsed().as_millis() as u64;
                    let status = res.status().as_u16();

                    if status == 200 {
                        let body = res.text().await.unwrap_or_default();
                        log::info!("✅ [ONVIF检测] 设备服务路径成功: {} ({}ms)", path, elapsed);

                        // 尝试解析Media服务地址
                        if let Some(media_url) = parse_media_service_url_from_xml(&body) {
                            log::info!("📍 [ONVIF检测] 从响应中解析到Media服务地址: {}", media_url);
                            if media_service_url.is_none() {
                                media_service_url = Some(media_url.clone());
                            }
                        }

                        if device_service_url.is_none() {
                            device_service_url = Some(url.clone());
                        }

                        service_tests.push(OnvifServiceTestResult {
                            path: path.to_string(),
                            protocol: protocol.to_string(),
                            status: "success".to_string(),
                            status_code: Some(status),
                            response_time_ms: elapsed,
                            is_device_service: true,
                            is_media_service: false,
                            error_message: None,
                        });
                    } else {
                        let elapsed = start.elapsed().as_millis() as u64;
                        log::debug!("⚠️ [ONVIF检测] 路径 {} 返回状态 {}", path, status);

                        service_tests.push(OnvifServiceTestResult {
                            path: path.to_string(),
                            protocol: protocol.to_string(),
                            status: "failed".to_string(),
                            status_code: Some(status),
                            response_time_ms: elapsed,
                            is_device_service: true,
                            is_media_service: false,
                            error_message: Some(format!("HTTP {}", status)),
                        });
                    }
                }
                Err(e) => {
                    let elapsed = start.elapsed().as_millis() as u64;
                    log::debug!("⚠️ [ONVIF检测] 路径 {} 请求失败: {}", path, e);

                    service_tests.push(OnvifServiceTestResult {
                        path: path.to_string(),
                        protocol: protocol.to_string(),
                        status: if e.is_timeout() {
                            "timeout".to_string()
                        } else {
                            "failed".to_string()
                        },
                        status_code: None,
                        response_time_ms: elapsed,
                        is_device_service: true,
                        is_media_service: false,
                        error_message: Some(e.to_string()),
                    });
                }
            }
        }
    }

    // 测试所有媒体服务路径（如果还没有找到）
    if media_service_url.is_none() {
        log::info!("🔍 [ONVIF检测] 测试媒体服务路径...");
        for protocol in &protocols {
            for path in &media_paths {
                let url = format!("{}://{}:{}{}", protocol, ip, port, path);
                let start = Instant::now();

                // 当用户名为空时不添加认证头
                let soap = if username.is_empty() {
                    r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles />
  </s:Body>
</s:Envelope>"#
                        .to_string()
                } else {
                    format!(
                        r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <trt:GetProfiles />
  </s:Body>
</s:Envelope>"#,
                        username, password
                    )
                };

                match client
                    .post(&url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header(
                        "SOAPAction",
                        "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"",
                    )
                    .body(soap.clone())
                    .send()
                    .await
                {
                    Ok(res) => {
                        let elapsed = start.elapsed().as_millis() as u64;
                        let status = res.status().as_u16();

                        if status == 200 {
                            let body = res.text().await.unwrap_or_default();
                            log::info!("✅ [ONVIF检测] 媒体服务路径成功: {} ({}ms)", path, elapsed);

                            // 解析Profile tokens
                            let parsed_profiles = parse_profile_tokens_from_xml(&body);
                            if !parsed_profiles.is_empty() {
                                profiles = parsed_profiles;
                                log::info!(
                                    "📋 [ONVIF检测] 解析到 {} 个Profile: {:?}",
                                    profiles.len(),
                                    profiles
                                );
                            }

                            if media_service_url.is_none() {
                                media_service_url = Some(url.clone());
                            }

                            service_tests.push(OnvifServiceTestResult {
                                path: path.to_string(),
                                protocol: protocol.to_string(),
                                status: "success".to_string(),
                                status_code: Some(status),
                                response_time_ms: elapsed,
                                is_device_service: false,
                                is_media_service: true,
                                error_message: None,
                            });
                        } else {
                            let elapsed = start.elapsed().as_millis() as u64;
                            service_tests.push(OnvifServiceTestResult {
                                path: path.to_string(),
                                protocol: protocol.to_string(),
                                status: "failed".to_string(),
                                status_code: Some(status),
                                response_time_ms: elapsed,
                                is_device_service: false,
                                is_media_service: true,
                                error_message: Some(format!("HTTP {}", status)),
                            });
                        }
                    }
                    Err(e) => {
                        let elapsed = start.elapsed().as_millis() as u64;
                        service_tests.push(OnvifServiceTestResult {
                            path: path.to_string(),
                            protocol: protocol.to_string(),
                            status: if e.is_timeout() {
                                "timeout".to_string()
                            } else {
                                "failed".to_string()
                            },
                            status_code: None,
                            response_time_ms: elapsed,
                            is_device_service: false,
                            is_media_service: true,
                            error_message: Some(e.to_string()),
                        });
                    }
                }
            }
        }
    }

    // 尝试获取RTSP流地址
    if let Some(media_url) = &media_service_url {
        if !profiles.is_empty() {
            log::info!("🔍 [ONVIF检测] 尝试获取RTSP流地址...");

            let camera = OnvifCamera::new(
                "temp_detection",
                &ip,
                port,
                &username,
                &password,
                &profiles[0],
            );

            match camera
                .get_stream_uri_with_url(media_url, &profiles[0])
                .await
            {
                Ok(stream_uri) => {
                    log::info!("✅ [ONVIF检测] 成功获取RTSP流地址: {}", stream_uri.uri);
                    rtsp_stream_url = Some(stream_uri.uri);
                }
                Err(e) => {
                    log::warn!("⚠️ [ONVIF检测] 获取RTSP流地址失败: {}", e);
                }
            }
        }
    }

    // 确定推荐配置
    let recommended_config = determine_recommended_config(
        &device_service_url,
        &media_service_url,
        &profiles,
        &service_tests,
    );

    // 如果 ONVIF 没有获取到 RTSP 地址，直接尝试常见 RTSP 模板
    if rtsp_stream_url.is_none() {
        log::info!("🔍 [ONVIF检测] ONVIF未获取到RTSP地址，直接尝试常见模板...");

        // 先尝试不指定品牌，遍历所有模板
        let templates = generate_rtsp_templates(&ip, port, &None, &username, &password);

        for template in templates {
            if test_rtsp_connection_simple(&template).await {
                log::info!("✅ [ONVIF检测] 找到可用RTSP地址: {}", template);
                rtsp_stream_url = Some(template);
                break;
            }
        }
    }

    let config = OnvifDeviceConfig {
        ip,
        port,
        username,
        password,
        device_info, // 🎯 新增：包含设备信息
        device_service_url,
        media_service_url,
        profiles,
        rtsp_stream_url,
        service_tests,
        recommended_config,
    };

    log::info!("✅ [ONVIF检测] 检测完成");
    Ok(config)
}

/// 从XML响应中解析Media服务地址
/// 🎯 使用 roxmltree 解析 Media Service URL，正确处理命名空间
fn parse_media_service_url_from_xml(xml: &str) -> Option<String> {
    log::debug!("🔍 解析 Media Service URL，响应长度: {}", xml.len());

    match Document::parse(xml) {
        Ok(doc) => {
            // 查找任意命名空间的 Media 元素
            if let Some(media) = doc.descendants().find(|n| n.has_tag_name("Media")) {
                // 在 Media 元素下查找任意命名空间的 XAddr 元素
                if let Some(xaddr) = media.descendants().find(|n| n.has_tag_name("XAddr")) {
                    if let Some(url) = xaddr.text() {
                        let url_trimmed = url.trim();
                        if !url_trimmed.is_empty() && url_trimmed.starts_with("http") {
                            log::info!("✅ 成功解析 Media 服务地址: {}", url_trimmed);
                            return Some(url_trimmed.to_string());
                        }
                    }
                }
            }

            // 备选：直接查找所有 XAddr 元素
            for node in doc.descendants() {
                if node.has_tag_name("XAddr") {
                    if let Some(url) = node.text() {
                        let url_trimmed = url.trim();
                        if !url_trimmed.is_empty() && url_trimmed.starts_with("http") {
                            log::info!("✅ 通过全局查找解析到 Media 服务地址: {}", url_trimmed);
                            return Some(url_trimmed.to_string());
                        }
                    }
                }
            }

            None
        }
        Err(e) => {
            log::warn!("⚠️ roxmltree 解析失败: {}，使用备用方法", e);
            parse_media_service_url_from_xml_fallback(xml)
        }
    }
}

/// 备用解析方法（当 roxmltree 失败时使用）
fn parse_media_service_url_from_xml_fallback(xml: &str) -> Option<String> {
    let namespace_prefixes = ["tt", "trt", "wsnt", "ns1", "ns2", "tan", "tas", ""];

    for prefix in &namespace_prefixes {
        let media_start_tag = if prefix.is_empty() {
            "<Media>".to_string()
        } else {
            format!("<{}:Media>", prefix)
        };
        let media_end_tag = if prefix.is_empty() {
            "</Media>".to_string()
        } else {
            format!("</{}:Media>", prefix)
        };
        let xaddr_start_tag = if prefix.is_empty() {
            "<XAddr>".to_string()
        } else {
            format!("<{}:XAddr>", prefix)
        };
        let xaddr_end_tag = if prefix.is_empty() {
            "</XAddr>".to_string()
        } else {
            format!("</{}:XAddr>", prefix)
        };

        if let Some(media_start) = xml.find(&media_start_tag) {
            if let Some(media_end) = xml[media_start..].find(&media_end_tag) {
                let media_block = &xml[media_start..media_start + media_end + media_end_tag.len()];

                if let Some(xaddr_start) = media_block.find(&xaddr_start_tag) {
                    if let Some(xaddr_end) = media_block[xaddr_start..].find(&xaddr_end_tag) {
                        let url = media_block
                            [xaddr_start + xaddr_start_tag.len()..xaddr_start + xaddr_end]
                            .trim();
                        if !url.is_empty() && url.starts_with("http") {
                            return Some(url.to_string());
                        }
                    }
                }
            }
        }
    }

    None
}

/// 🎯 从XML响应中解析Profile Tokens（使用 roxmltree）
fn parse_profile_tokens_from_xml(xml: &str) -> Vec<String> {
    log::debug!("🔍 解析 Profile Tokens，响应长度: {}", xml.len());

    match Document::parse(xml) {
        Ok(doc) => {
            let mut tokens = Vec::new();

            // 查找所有 Profile 元素，获取 token 属性
            for node in doc.descendants() {
                if node.has_tag_name("Profile") {
                    if let Some(token) = node.attribute("token") {
                        let token_str = token.trim().to_string();
                        if !token_str.is_empty() && !tokens.contains(&token_str) {
                            tokens.push(token_str);
                        }
                    }
                }
            }

            // 备选：查找 ProfileToken 标签
            if tokens.is_empty() {
                for node in doc.descendants() {
                    if node.has_tag_name("ProfileToken") {
                        if let Some(token) = node.text() {
                            let token_str = token.trim().to_string();
                            if !token_str.is_empty() && !tokens.contains(&token_str) {
                                tokens.push(token_str);
                            }
                        }
                    }
                }
            }

            log::info!("✅ 解析到 {} 个 Profile Tokens: {:?}", tokens.len(), tokens);
            tokens
        }
        Err(e) => {
            log::warn!("⚠️ roxmltree 解析失败: {}，使用备用方法", e);
            parse_profile_tokens_from_xml_fallback(xml)
        }
    }
}

/// 备用解析方法（当 roxmltree 失败时使用）
fn parse_profile_tokens_from_xml_fallback(xml: &str) -> Vec<String> {
    let mut tokens = Vec::new();

    // 尝试匹配 token 属性
    let pattern = regex::Regex::new(r#"(?i)token\s*=\s*["']([^"']+)["']"#).unwrap();
    for cap in pattern.captures_iter(xml) {
        if let Some(token) = cap.get(1) {
            let t = token.as_str().to_string();
            if !t.is_empty() && !tokens.contains(&t) {
                tokens.push(t);
            }
        }
    }

    // 备选：匹配 ProfileToken 标签
    if tokens.is_empty() {
        let tag_pattern =
            regex::Regex::new(r"<[^>]*:ProfileToken[^>]*>([^<]+)</[^>]*:ProfileToken>").unwrap();
        for cap in tag_pattern.captures_iter(xml) {
            if let Some(t) = cap.get(1) {
                let token = t.as_str().to_string();
                if !token.is_empty() && !tokens.contains(&token) {
                    tokens.push(token);
                }
            }
        }
    }

    tokens
}

/// 确定推荐的ONVIF配置
fn determine_recommended_config(
    device_service_url: &Option<String>,
    media_service_url: &Option<String>,
    profiles: &[String],
    _service_tests: &[OnvifServiceTestResult],
) -> OnvifRecommendedConfig {
    // 提取路径
    let device_path = device_service_url
        .as_ref()
        .map(|url| {
            url.split(&format!(
                "{}:{}",
                url.split("://")
                    .nth(1)
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or(""),
                url.split("://")
                    .nth(1)
                    .unwrap_or("")
                    .split(':')
                    .nth(1)
                    .unwrap_or("80")
            ))
            .nth(1)
            .unwrap_or("/onvif/device_service")
            .to_string()
        })
        .unwrap_or_else(|| "/onvif/device_service".to_string());

    let media_path = media_service_url
        .as_ref()
        .map(|url| {
            url.split(&format!(
                "{}:{}",
                url.split("://")
                    .nth(1)
                    .unwrap_or("")
                    .split(':')
                    .next()
                    .unwrap_or(""),
                url.split("://")
                    .nth(1)
                    .unwrap_or("")
                    .split(':')
                    .nth(1)
                    .unwrap_or("80")
            ))
            .nth(1)
            .unwrap_or("/onvif/Media")
            .to_string()
        })
        .unwrap_or_else(|| "/onvif/Media".to_string());

    let profile_token = profiles
        .first()
        .cloned()
        .unwrap_or_else(|| "Profile_1".to_string());

    // 确定置信度
    let confidence =
        if device_service_url.is_some() && media_service_url.is_some() && !profiles.is_empty() {
            "high".to_string()
        } else if device_service_url.is_some() || media_service_url.is_some() {
            "medium".to_string()
        } else {
            "low".to_string()
        };

    OnvifRecommendedConfig {
        device_service_path: device_path,
        media_service_path: media_path,
        profile_token,
        confidence,
    }
}

/// 向诊断结果中添加步骤记录（独立函数，避免闭包借用冲突）
fn push_diagnostic_step(diagnostics: &mut serde_json::Value, step: serde_json::Value) {
    if let Some(arr) = diagnostics["steps"].as_array_mut() {
        arr.push(step);
    }
}

/// 🎯 ONVIF 完整流程诊断命令
/// 按标准 ONVIF 流程逐步执行：GetCapabilities -> GetProfiles -> GetStreamUri
/// 输出每一步的详细日志，帮助定位问题
#[tauri::command]
pub async fn diagnose_onvif_flow(
    ip: String,
    port: u16,
    username: String,
    password: String,
) -> Result<serde_json::Value, String> {
    log::info!("{}", "=".repeat(60));
    log::info!("🔍 [ONVIF诊断] 开始诊断 {}:{}", ip, port);
    log::info!("{}", "=".repeat(60));

    let mut diagnostics = serde_json::json!({
        "ip": ip,
        "port": port,
        "username": if username.is_empty() { "空(无认证)" } else { &username },
        "steps": []
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("创建HTTP客户端失败: {}", e))?;

    // ========== 步骤 1: GetCapabilities ==========
    log::info!("\n📋 [步骤1/4] GetCapabilities - 获取设备服务地址");
    let _step1 = serde_json::json!({
        "step": 1,
        "name": "GetCapabilities",
        "description": "获取设备服务地址",
        "request_url": format!("http://{}:{}/onvif/device_service", ip, port),
        "success": false,
        "response": null,
        "error": null
    });

    let device_url = format!("http://{}:{}/onvif/device_service", ip, port);

    // 构建带认证的 SOAP 请求
    let soap_with_auth = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#,
        username, password
    );

    match client
        .post(&device_url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "\"http://www.onvif.org/ver10/device/wsdl/GetCapabilities\"",
        )
        .body(soap_with_auth)
        .send()
        .await
    {
        Ok(res) => {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();

            log::info!("📥 [步骤1] 响应状态: {}", status.as_u16());
            log::info!(
                "📄 [步骤1] 响应内容 (前1000字符):\n{}",
                &body[..body.len().min(1000)]
            );

            if status.is_success() {
                // 尝试解析 Media URL
                let media_url = parse_media_service_url_from_xml(&body);
                if let Some(url) = media_url {
                    log::info!("✅ [步骤1] 成功解析 Media URL: {}", url);
                    push_diagnostic_step(&mut diagnostics, serde_json::json!({
                        "step": 1,
                        "name": "GetCapabilities",
                        "success": true,
                        "media_service_url": url
                    }));
                    diagnostics["media_service_url"] = serde_json::json!(url);

                    // 继续步骤 2
                    // ========== 步骤 2: GetProfiles ==========
                    log::info!("\n📋 [步骤2/4] GetProfiles - 获取媒体配置");
                    match client
                        .post(&url)
                        .header("Content-Type", "application/soap+xml; charset=utf-8")
                        .header("SOAPAction", "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"")
                        .body(format!(
                            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#,
                            username, password
                        ))
                        .send()
                        .await
                    {
                        Ok(profiles_res) => {
                            let profiles_status = profiles_res.status();
                            let profiles_body = profiles_res.text().await.unwrap_or_default();

                            log::info!("📥 [步骤2] 响应状态: {}", profiles_status.as_u16());

                            if profiles_status.is_success() {
                                // 解析 Profile Tokens
                                let tokens = parse_profile_tokens_from_xml(&profiles_body);
                                log::info!("📋 [步骤2] 找到 Profile Tokens: {:?}", tokens);

                                if !tokens.is_empty() {
                                    push_diagnostic_step(&mut diagnostics, serde_json::json!({
                                        "step": 2,
                                        "name": "GetProfiles",
                                        "success": true,
                                        "profile_tokens": tokens
                                    }));

                                    // 继续步骤 3
                                    // ========== 步骤 3: GetStreamUri ==========
                                    for token in &tokens {
                                        log::info!("\n📋 [步骤3/4] GetStreamUri - 获取RTSP地址 (Profile: {})", token);

                                        match client
                                            .post(&url)
                                            .header("Content-Type", "application/soap+xml; charset=utf-8")
                                            .header("SOAPAction", "\"http://www.onvif.org/ver10/media/wsdl/GetStreamUri\"")
                                            .body(format!(
                                                r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <trt:GetStreamUri>
      <trt:StreamSetup>
        <tt:Stream>RTP-Unicast</tt:Stream>
        <tt:Transport>
          <tt:Protocol>RTSP</tt:Protocol>
        </tt:Transport>
      </trt:StreamSetup>
      <trt:ProfileToken>{}</trt:ProfileToken>
    </trt:GetStreamUri>
  </s:Body>
</s:Envelope>"#,
                                                username, password, token
                                            ))
                                            .send()
                                            .await
                                        {
                                            Ok(uri_res) => {
                                                let uri_status = uri_res.status();
                                                let uri_body = uri_res.text().await.unwrap_or_default();

                                                log::info!("📥 [步骤3] 响应状态: {}", uri_status.as_u16());

                                                if uri_status.is_success() {
                                                    // 解析 RTSP URI
                                                    if let Some(rtsp_uri) = parse_stream_uri_from_xml(&uri_body) {
                                                        log::info!("✅ [步骤3] 成功获取 RTSP 地址: {}", rtsp_uri);
                                                        push_diagnostic_step(&mut diagnostics, serde_json::json!({
                                                            "step": 3,
                                                            "name": "GetStreamUri",
                                                            "success": true,
                                                            "profile_token": token,
                                                            "rtsp_uri": rtsp_uri
                                                        }));
                                                        diagnostics["rtsp_uri"] = serde_json::json!(rtsp_uri);
                                                        diagnostics["success"] = serde_json::json!(true);

                                                        log::info!("{}", "=".repeat(60));
                                                        log::info!("🎉 [ONVIF诊断] 完整流程成功！");
                                                        log::info!("📹 RTSP 地址: {}", rtsp_uri);
                                                        log::info!("{}", "=".repeat(60));

                                                        return Ok(diagnostics);
                                                    } else {
                                                        log::warn!("⚠️ [步骤3] 无法解析 RTSP URI");
                                                    }
                                                } else {
                                                    log::warn!("⚠️ [步骤3] GetStreamUri 返回错误: {}", uri_status.as_u16());
                                                }
                                            }
                                            Err(e) => {
                                                log::warn!("⚠️ [步骤3] 请求失败: {}", e);
                                            }
                                        }
                                    }
                                } else {
                                    log::warn!("⚠️ [步骤2] 无法解析 Profile Tokens");
                                    push_diagnostic_step(&mut diagnostics, serde_json::json!({
                                        "step": 2,
                                        "name": "GetProfiles",
                                        "success": false,
                                        "error": "无法解析 Profile Tokens"
                                    }));
                                }
                            } else {
                                log::warn!("⚠️ [步骤2] GetProfiles 返回错误: {}", profiles_status.as_u16());
                                push_diagnostic_step(&mut diagnostics, serde_json::json!({
                                    "step": 2,
                                    "name": "GetProfiles",
                                    "success": false,
                                    "error": format!("HTTP {}", profiles_status.as_u16())
                                }));
                            }
                        }
                        Err(e) => {
                            log::warn!("⚠️ [步骤2] 请求失败: {}", e);
                            push_diagnostic_step(&mut diagnostics, serde_json::json!({
                                "step": 2,
                                "name": "GetProfiles",
                                "success": false,
                                "error": e.to_string()
                            }));
                        }
                    }
                } else {
                    log::warn!("⚠️ [步骤1] 无法解析 Media URL");
                    push_diagnostic_step(&mut diagnostics, serde_json::json!({
                        "step": 1,
                        "name": "GetCapabilities",
                        "success": false,
                        "error": "无法解析 Media URL"
                    }));
                }
            } else {
                log::warn!("⚠️ [步骤1] GetCapabilities 返回错误: {}", status.as_u16());
                push_diagnostic_step(&mut diagnostics, serde_json::json!({
                    "step": 1,
                    "name": "GetCapabilities",
                    "success": false,
                    "error": format!("HTTP {}", status.as_u16())
                }));
            }
        }
        Err(e) => {
            log::error!("❌ [步骤1] 请求失败: {}", e);
            push_diagnostic_step(&mut diagnostics, serde_json::json!({
                "step": 1,
                "name": "GetCapabilities",
                "success": false,
                "error": e.to_string()
            }));
        }
    }

    diagnostics["success"] = serde_json::json!(false);
    log::info!("{}", "=".repeat(60));
    log::info!("❌ [ONVIF诊断] 流程失败");
    log::info!("{}", "=".repeat(60));

    Err(format!("ONVIF 流程失败，请检查日志"))
}

/// 🎯 解析 RTSP URI（使用 roxmltree）
fn parse_stream_uri_from_xml(xml: &str) -> Option<String> {
    log::debug!("🔍 解析 Stream URI，响应长度: {}", xml.len());

    match Document::parse(xml) {
        Ok(doc) => {
            // 查找任意命名空间的 Uri 元素
            for node in doc.descendants() {
                if node.has_tag_name("Uri") {
                    if let Some(uri_str) = node.text() {
                        let uri = uri_str.trim().to_string();
                        if !uri.is_empty()
                            && (uri.starts_with("rtsp://") || uri.starts_with("rtsps://"))
                        {
                            log::info!("✅ 成功解析 Stream URI: {}", uri);
                            return Some(uri);
                        }
                    }
                }
            }

            None
        }
        Err(e) => {
            log::warn!("⚠️ roxmltree 解析失败: {}，使用备用方法", e);
            parse_stream_uri_from_xml_fallback(xml)
        }
    }
}

/// 备用解析方法（当 roxmltree 失败时使用）
fn parse_stream_uri_from_xml_fallback(xml: &str) -> Option<String> {
    let patterns = [
        r"<tt:Uri>([^<]+)</tt:Uri>",
        r"<trt:Uri>([^<]+)</trt:Uri>",
        r"<Uri>([^<]+)</Uri>",
    ];

    for pattern in &patterns {
        if let Ok(re) = regex::Regex::new(pattern) {
            if let Some(cap) = re.captures(xml).and_then(|c| c.get(1)) {
                let uri = cap.as_str().trim().to_string();
                if uri.starts_with("rtsp://") || uri.starts_with("rtsps://") {
                    return Some(uri);
                }
            }
        }
    }

    if let Some(start) = xml.find("rtsp://") {
        let end = xml[start..]
            .find(|c| c == '"' || c == '<' || c == ' ' || c == '\n')
            .unwrap_or(xml.len() - start);
        let uri = xml[start..start + end].trim().to_string();
        if uri.starts_with("rtsp://") {
            return Some(uri);
        }
    }

    None
}

#[tauri::command]
pub async fn test_onvif_connection(
    ip: String,
    port: u16,
    username: String,
    password: String,
) -> Result<String, String> {
    log::info!("🔍 测试 ONVIF 连接: {}:{}", ip, port);
    log::info!(
        "🔐 认证信息: username='{}', password='{}'",
        if username.is_empty() { "空" } else { "***" },
        if password.is_empty() { "空" } else { "***" }
    );

    // 尝试直接发送HTTP请求测试连接
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(|e| format!("创建HTTP客户端失败: {}", e))?;

    let url = format!("http://{}:{}/onvif/device_service", ip, port);
    log::info!("📡 发送请求到: {}", url);

    let soap = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#
    );

    match client
        .post(&url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "\"http://www.onvif.org/ver10/device/wsdl/GetCapabilities\"",
        )
        .body(soap)
        .send()
        .await
    {
        Ok(res) => {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            log::info!(
                "📥 收到响应: 状态码={}, 长度={}",
                status.as_u16(),
                body.len()
            );
            log::info!("📄 响应内容: {}", &body[..body.len().min(500)]);

            Ok(format!(
                "状态码: {}\n响应: {}",
                status.as_u16(),
                &body[..body.len().min(1000)]
            ))
        }
        Err(e) => {
            log::error!("❌ 连接失败: {}", e);
            Err(format!("连接失败: {}", e))
        }
    }
}

/// 🎯 测试 TCP 连接（用于验证 RTSP 地址是否可达）
#[tauri::command]
pub async fn test_tcp_connection(
    host: String,
    port: u16,
    timeout: Option<u64>,
) -> Result<serde_json::Value, String> {
    let timeout_secs = timeout.unwrap_or(2); // 默认2秒超时

    log::info!("🔍 测试 TCP 连接: {}:{}", host, port);

    match tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        tokio::net::TcpStream::connect(format!("{}:{}", host, port)),
    )
    .await
    {
        Ok(Ok(_stream)) => {
            log::info!("✅ TCP 连接成功: {}:{}", host, port);
            Ok(serde_json::json!({
                "success": true,
                "message": format!("连接到 {}:{} 成功", host, port)
            }))
        }
        Ok(Err(e)) => {
            log::warn!("❌ TCP 连接失败: {}:{}, 错误: {}", host, port, e);
            Ok(serde_json::json!({
                "success": false,
                "message": format!("连接到 {}:{} 失败: {}", host, port, e)
            }))
        }
        Err(_) => {
            log::warn!("⏱️ TCP 连接超时: {}:{}", host, port);
            Ok(serde_json::json!({
                "success": false,
                "message": format!("连接到 {}:{} 超时 ({}秒)", host, port, timeout_secs)
            }))
        }
    }
}

/// 🎯 获取ONVIF设备信息 (GetDeviceInfo)
async fn get_device_info(
    client: &reqwest::Client,
    ip: &str,
    port: u16,
    username: &str,
    password: &str,
) -> Option<OnvifDeviceInfo> {
    let device_paths = [
        "/onvif/device_service",
        "/onvif/device",
        "/cgi-bin/onvif/device_service",
        "/device_service",
        "/onvif/services",
    ];

    for path in &device_paths {
        let url = format!("http://{}:{}{}", ip, port, path);

        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <tds:GetDeviceInformation/>
  </s:Body>
</s:Envelope>"#,
            username, password
        );

        match client
            .post(&url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/device/wsdl/GetDeviceInformation\"",
            )
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                if res.status().is_success() {
                    if let Ok(body) = res.text().await {
                        if let Some(device_info) = parse_device_info_from_xml(&body) {
                            return Some(device_info);
                        }
                    }
                }
            }
            Err(_) => {
                // 继续尝试下一个路径
            }
        }
    }

    None
}

/// 从 XML 响应中解析设备信息
fn parse_device_info_from_xml(xml: &str) -> Option<OnvifDeviceInfo> {
    let manufacturer = extract_xml_tag(xml, "tds:Manufacturer")
        .or_else(|| extract_xml_tag(xml, "tt:Manufacturer"))
        .unwrap_or_else(|| "Unknown".to_string());

    let model = extract_xml_tag(xml, "tds:Model")
        .or_else(|| extract_xml_tag(xml, "tt:Model"))
        .unwrap_or_else(|| "Unknown".to_string());

    let firmware_version = extract_xml_tag(xml, "tds:FirmwareVersion")
        .or_else(|| extract_xml_tag(xml, "tt:FirmwareVersion"))
        .unwrap_or_else(|| "Unknown".to_string());

    let serial_number = extract_xml_tag(xml, "tds:SerialNumber")
        .or_else(|| extract_xml_tag(xml, "tt:SerialNumber"))
        .unwrap_or_else(|| "Unknown".to_string());

    let hardware_id = extract_xml_tag(xml, "tds:HardwareId")
        .or_else(|| extract_xml_tag(xml, "tt:HardwareId"))
        .unwrap_or_else(|| "Unknown".to_string());

    Some(OnvifDeviceInfo {
        manufacturer,
        model,
        firmware_version,
        serial_number,
        hardware_id,
    })
}

/// 辅助方法：从 XML 中提取标签内容
fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open_tag = format!("<{}>", tag);
    let close_tag = format!("</{}>", tag);

    if let Some(start) = xml.find(&open_tag) {
        if let Some(end) = xml[start..].find(&close_tag) {
            let value = xml[start + open_tag.len()..start + end].trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// 🎯 设备RTSP流地址管理命令
/// 允许为已注册的ONVIF设备手动设置RTSP流地址
#[tauri::command]
pub async fn set_device_rtsp_url(
    device_id: String,
    rtsp_url: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    // 验证设备是否存在
    if manager.get(&device_id).await.is_none() {
        return Err(format!("设备未注册: {}", device_id));
    }

    // 验证RTSP URL格式
    if !rtsp_url.starts_with("rtsp://") {
        return Err("RTSP地址必须以 rtsp:// 开头".to_string());
    }

    log::info!("🎯 设置设备 {} 的RTSP地址: {}", device_id, rtsp_url);

    manager
        .set_rtsp_url(&device_id, rtsp_url.clone())
        .await
        .map_err(|e| format!("设置RTSP地址失败: {}", e))?;

    Ok(rtsp_url)
}

/// 🎯 获取设备的RTSP流地址（如果已设置）
#[tauri::command]
pub async fn get_device_rtsp_url(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    // 验证设备是否存在
    if manager.get(&device_id).await.is_none() {
        return Err(format!("设备未注册: {}", device_id));
    }

    if let Some(rtsp_url) = manager.get_rtsp_url(&device_id).await {
        Ok(rtsp_url)
    } else {
        Err("未找到预设的RTSP地址，请使用 get_onvif_stream_uri 获取或手动配置".to_string())
    }
}

/// 该命令会同时完成设备注册和RTSP地址获取，解决前端PTZ控制与RTSP流分离的问题
#[tauri::command]
pub async fn register_onvif_device_with_rtsp(
    device_name: String,
    ip: String,
    port: u16,
    username: String,
    password: String,
    profile_token: Option<String>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    log::info!(
        "🚀 开始注册ONVIF设备并获取RTSP地址: {} ({})",
        device_name,
        ip
    );

    // 🎯 先验证端口可达性，避免用不可达端口注册设备
    let port_open = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        tokio::net::TcpStream::connect((&ip[..], port)),
    )
    .await;

    match port_open {
        Ok(Ok(_stream)) => {
            log::info!("✅ 端口 {} 可达 ({}), 继续注册", port, ip);
        }
        Ok(Err(e)) => {
            log::warn!("❌ 端口 {} 不可达 ({}): {}", port, ip, e);
            return Err(format!(
                "端口 {} 不可达 ({}): {}，请检查 ONVIF 端口配置",
                port, ip, e
            ));
        }
        Err(_) => {
            log::warn!("❌ 端口 {} 连接超时 ({})", port, ip);
            return Err(format!(
                "端口 {} 连接超时 ({})，请检查 ONVIF 端口配置",
                port, ip
            ));
        }
    }

    // 创建ONVIF相机实例
    let profile_token = profile_token.unwrap_or_else(|| "profile_1".to_string());
    let mut camera = OnvifCamera::new(
        &device_name,
        &ip,
        port,
        &username,
        &password,
        &profile_token,
    );

    let device_id = camera.id.clone();

    // 首先测试连接 - 使用 GetDeviceInfo 更通用地验证设备可达性（部分设备不支持 PTZ stop 测试）
    match camera.get_device_info().await {
        Ok(info) => {
            log::info!("✅ ONVIF 设备信息获取成功: {:?}", info);
        }
        Err(e) => {
            // 仅记录警告，不阻塞注册流程。后续会尝试通过 ONVIF/GetStreamUri 或 RTSP 解析获取流地址。
            log::warn!(
                "⚠️ ONVIF 设备信息获取失败: {}（继续注册，后续尝试获取RTSP地址）",
                e
            );
        }
    }

    // 🎯 注册前先获取 PTZ 服务地址，确保后续 PTZ 命令能定位到正确端点
    match camera.get_ptz_service_url().await {
        Ok(ptz_url) => {
            log::info!("✅ [{}] 获取到 PTZ 服务地址: {}", device_name, ptz_url);
        }
        Err(e) => {
            log::warn!("⚠️ [{}] 获取 PTZ 服务地址失败: {}（将使用标准路径猜测）", device_name, e);
        }
    }

    // 🎯 自动检测并设置正确的 Profile Token
    // 关键：设备的 Profile Token 通常不是 "profile_1"，必须通过 GetProfiles 获取
    match camera.detect_and_set_profile_token().await {
        Ok(()) => {
            log::info!("✅ [{}] Profile Token: {}", device_name, camera.profile_token());
        }
        Err(e) => {
            log::warn!("⚠️ [{}] Profile Token 检测失败: {}（使用默认值 {}）", device_name, e, camera.profile_token());
        }
    }

    // 🎯 获取 PTZ 坐标系范围（用于正确映射点击坐标到设备实际位置）
    match camera.get_ptz_configuration_options().await {
        Ok(ranges) => {
            log::info!(
                "✅ [{}] 已获取 PTZ 坐标系范围: pan=[{}, {}], tilt=[{}, {}], zoom=[{}, {}]",
                device_name,
                ranges.pan_min, ranges.pan_max,
                ranges.tilt_min, ranges.tilt_max,
                ranges.zoom_min, ranges.zoom_max
            );
        }
        Err(e) => {
            log::warn!(
                "⚠️ [{}] 获取 PTZ 坐标系范围失败（使用默认值 [-1,1]）: {}",
                device_name, e
            );
        }
    }

    // 注册设备到管理器
    manager.register(camera).await;

    // 尝试通过ONVIF协议获取RTSP流地址
    let rtsp_result = match manager.get(&device_id).await {
        Some(camera_ref) => {
            match camera_ref.get_stream_uri().await {
                Ok(stream_uri) => {
                    let normalized_uri = camera_ref.normalize_rtsp_uri(&stream_uri.uri);

                    // 保存RTSP地址到管理器
                    if let Err(e) = manager
                        .set_rtsp_url(&device_id, normalized_uri.clone())
                        .await
                    {
                        log::warn!("⚠️ 保存RTSP地址失败: {}", e);
                    }

                    log::info!("✅ 成功获取RTSP地址: {}", normalized_uri);
                    Some(normalized_uri)
                }
                Err(e) => {
                    log::warn!("⚠️ 通过ONVIF获取RTSP地址失败: {}", e);

                    // 尝试使用RTSP解析备选方案
                    let resolve_req = RtspResolveRequest {
                        manufacturer: "".to_string(),
                        host: ip.clone(),
                        port,
                        username: username.clone(),
                        password: password.clone(),
                        onvif_uri: None,
                        onvif_port: Some(port),
                        scan_mode: false,
                    };

                    match resolve_rtsp(resolve_req).await {
                        Ok(resolved) => {
                            let normalized_uri = camera_ref.normalize_rtsp_uri(&resolved.uri);

                            // 保存RTSP地址到管理器
                            if let Err(e) = manager
                                .set_rtsp_url(&device_id, normalized_uri.clone())
                                .await
                            {
                                log::warn!("⚠️ 保存RTSP地址失败: {}", e);
                            }

                            log::info!("✅ 通过RTSP解析备选方案获取地址: {}", normalized_uri);
                            Some(normalized_uri)
                        }
                        Err(resolve_err) => {
                            log::warn!("⚠️ RTSP解析备选方案也失败: {}", resolve_err);
                            None
                        }
                    }
                }
            }
        }
        None => {
            log::error!("❌ 获取已注册设备失败");
            None
        }
    };

    // 返回包含设备ID和RTSP地址的JSON对象
    Ok(serde_json::json!({
        "device_id": device_id,
        "registered": true,
        "rtsp_url": rtsp_result,
        "connection_test": "success",
        "rtsp_resolution_status": if rtsp_result.is_some() { "success" } else { "failed" },
        "message": format!("设备 {} 已成功注册{}", device_name,
            if rtsp_result.is_some() { "并获取了RTSP地址" } else { "但未能获取RTSP地址" })
    }))
}

// ========== 巡航控制命令 ==========

/// 获取当前云台位置
#[tauri::command]
pub async fn ptz_get_current_position(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let pos = manager
        .get_current_position(&device_id)
        .await
        .map_err(|e| format!("获取位置失败: {}", e))?;

    Ok(serde_json::json!({
        "pan": pos.pan,
        "tilt": pos.tilt,
        "zoom": pos.zoom
    }))
}

/// 开始巡航
#[tauri::command]
pub async fn ptz_start_cruise(
    device_id: String,
    cruise_name: String,
    cruise_path: Vec<String>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .start_cruise(&device_id, &cruise_name, &cruise_path)
        .await
        .map(|_| format!("巡航 '{}' 已开始", cruise_name))
        .map_err(|e| format!("开始巡航失败: {}", e))
}

/// 停止巡航
#[tauri::command]
pub async fn ptz_stop_cruise(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .stop_cruise(&device_id)
        .await
        .map(|_| "巡航已停止".into())
        .map_err(|e| format!("停止巡航失败: {}", e))
}

// ========== AI 自动跟踪命令 ==========

/// 启用AI自动跟踪
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ptz_start_ai_tracking(
    device_id: String,
    target_type: String,
    manager: State<'_, PtzDeviceManager>,
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    // 🎯 修复：同时设置 AiTracker 的设备ID和目标类型，确保帧处理时能下发PTZ命令
    tracker.set_target_device(&device_id);
    tracker.set_target_type(&target_type);
    tracker.set_tracking_enabled(true);
    log::info!(
        "[ptz_start_ai_tracking] 启用AI跟踪，设备={}, 目标={}, 同时设置AiTracker状态",
        device_id, target_type
    );

    manager
        .start_ai_tracking(&device_id, &target_type)
        .await
        .map(|_| format!("AI跟踪已启用，目标类型: {}", target_type))
        .map_err(|e| format!("启用AI跟踪失败: {}", e))
}

/// 停止AI自动跟踪
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ptz_stop_ai_tracking(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    // 🎯 修复：同时停止 AiTracker 的跟踪
    tracker.set_tracking_enabled(false);
    log::info!("[ptz_stop_ai_tracking] 停止AI跟踪，设备={}", device_id);

    manager
        .stop_ai_tracking(&device_id)
        .await
        .map(|_| "AI跟踪已停止".into())
        .map_err(|e| format!("停止AI跟踪失败: {}", e))
}

/// 设置AI跟踪区域
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ptz_set_ai_tracking_region(
    device_id: String,
    region: serde_json::Value,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    let x = region.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let y = region.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let width = region.get("width").and_then(|v| v.as_f64()).unwrap_or(100.0);
    let height = region.get("height").and_then(|v| v.as_f64()).unwrap_or(100.0);

    manager
        .set_ai_tracking_region(&device_id, x, y, width, height)
        .await
        .map(|_| "跟踪区域已设置".into())
        .map_err(|e| format!("设置跟踪区域失败: {}", e))
}

/// 更新AI跟踪目标类型
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ptz_update_ai_target(
    device_id: String,
    target_type: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .update_ai_target(&device_id, &target_type)
        .await
        .map(|_| format!("跟踪目标已更新为: {}", target_type))
        .map_err(|e| format!("更新跟踪目标失败: {}", e))
}

// ========== 调试工具命令 ==========

/// 获取PTZ设备调试信息
#[tauri::command]
pub async fn ptz_get_debug_info(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let cam = manager
        .get(&device_id)
        .await
        .ok_or_else(|| "设备未注册".to_string())?;

    Ok(serde_json::json!({
        "device_id": cam.id,
        "ip": cam.ip(),
        "port": cam.port(),
        "username": cam.username(),
        "profile_token": cam.profile_token(),
        "ptz_speed": cam.get_ptz_speed(),
    }))
}

/// 获取所有PTZ设备诊断摘要
#[tauri::command]
pub async fn ptz_get_all_debug_info(
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let devices = manager.list_devices().await;
    let mut device_infos = Vec::new();

    for device_id in &devices {
        if let Some(cam) = manager.get(device_id).await {
            device_infos.push(serde_json::json!({
                "device_id": cam.id,
                "ip": cam.ip(),
                "port": cam.port(),
                "username": cam.username(),
                "profile_token": cam.profile_token(),
                "ptz_speed": cam.get_ptz_speed(),
            }));
        }
    }

    Ok(serde_json::json!({
        "total_devices": devices.len(),
        "devices": device_infos
    }))
}

/// 下载日志文件
#[tauri::command]
pub async fn ptz_download_logs() -> Result<serde_json::Value, String> {
    let log_path = std::path::Path::new("logs/tauri_app.log");

    if !log_path.exists() {
        return Ok(serde_json::json!({
            "exists": false,
            "message": "日志文件不存在"
        }));
    }

    match std::fs::read_to_string(log_path) {
        Ok(content) => {
            // 返回最后 5000 行日志（避免过大）
            let lines: Vec<&str> = content.lines().rev().take(5000).collect();
            let trimmed: String = lines.into_iter().rev().collect::<Vec<&str>>().join("\n");

            Ok(serde_json::json!({
                "exists": true,
                "size_bytes": content.len(),
                "lines_returned": trimmed.lines().count(),
                "content": trimmed
            }))
        }
        Err(e) => Err(format!("读取日志文件失败: {}", e)),
    }
}

/// 获取PTZ系统诊断报告
#[tauri::command]
pub async fn ptz_system_diagnostic(
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let devices = manager.list_devices().await;
    let mut diagnostics = Vec::new();

    for device_id in &devices {
        let mut diag = serde_json::json!({
            "device_id": device_id,
        });

        // 检查PTZ能力
        match manager.check_ptz_capability(device_id).await {
            Ok(has_ptz) => {
                diag["ptz_capability"] = serde_json::json!(has_ptz);
            }
            Err(e) => {
                diag["ptz_capability"] = serde_json::json!({
                    "error": format!("{}", e)
                });
            }
        }

        // 检查RTSP地址
        if let Some(rtsp_url) = manager.get_rtsp_url(device_id).await {
            diag["rtsp_url"] = serde_json::json!(rtsp_url);
        } else {
            diag["rtsp_url"] = serde_json::Value::Null;
        }

        diagnostics.push(diag);
    }

    let success = !devices.is_empty();

    Ok(serde_json::json!({
        "success": success,
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "total_devices": devices.len(),
        "device_diagnostics": diagnostics,
        "system_info": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
        }
    }))
}

#[tauri::command]
pub async fn run_ptz_diagnostic(
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    ptz_system_diagnostic(manager).await
}

#[tauri::command]
pub async fn download_ptz_logs() -> Result<serde_json::Value, String> {
    ptz_download_logs().await
}

#[tauri::command]
pub async fn get_ptz_debug_info(
    device_id: Option<String>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    match device_id {
        Some(id) => ptz_get_debug_info(id, manager).await,
        None => ptz_get_all_debug_info(manager).await,
    }
}

// ========== 应用层 AI 跟踪命令（VisionAI）==========

/// 加载AI目标检测模型
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_load_model(
    app_handle: tauri::AppHandle,
    model_path: String,
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    let gpu_type = crate::gpu_detector::get_gpu_type_from_handle(&app_handle);
    tracker.load_model(&model_path, gpu_type).await
}

/// 热重载 AI 跟踪模型（微调后无缝切换）
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn reload_tracker_model(
    app_handle: tauri::AppHandle,
    model_path: String,
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    log::info!("[AI跟踪] 开始热重载模型: {}", model_path);
    let gpu_type = crate::gpu_detector::get_gpu_type_from_handle(&app_handle);
    let result = tracker.load_model(&model_path, gpu_type).await?;
    let _ = app_handle.emit("model-reloaded", serde_json::json!({
        "model": "tracker",
        "model_path": model_path,
        "timestamp": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    }));
    Ok(result)
}

/// 设置 AI 跟踪置信度阈值（自适应参数）
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub fn set_tracker_conf_threshold(
    threshold: f32,
    tracker: State<'_, AiTracker>,
) -> Result<(), String> {
    tracker.set_conf_threshold(threshold);
    Ok(())
}

/// 自动查找并加载 YOLOv8 模型（无需用户选择路径）
/// 查找顺序：1) Tauri 资源目录（打包后）
///           2) 从可执行文件路径向上遍历 models/ 目录
///           3) tauri-app/models/ 目录（开发环境）
///           4) app_data_dir/models/
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_auto_load_model(
    app_handle: tauri::AppHandle,
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    const MODEL_NAME: &str = "yolox_s.onnx";
    let gpu_type = crate::gpu_detector::get_gpu_type_from_handle(&app_handle);

    // 1. 从 Tauri 资源目录查找（打包后使用）
    if let Ok(resource_path) = app_handle.path().resource_dir() {
        let model_path = resource_path.join(MODEL_NAME);
        if model_path.exists() {
            let path = model_path.to_string_lossy().to_string();
            log::info!("[AI跟踪] 使用 Tauri 资源目录模型: {}", path);
            return tracker.load_model(&path, gpu_type).await;
        }
    }

    // 2. 从可执行文件路径向上遍历查找 models/ 目录
    if let Some(path) = find_yolo_model_path(MODEL_NAME) {
        log::info!("[AI跟踪] 使用项目目录模型: {}", path);
        return tracker.load_model(&path, gpu_type).await;
    }

    // 3. 从 tauri-app/models/ 目录查找（开发环境）
    if let Some(path) = find_tauri_app_models(MODEL_NAME) {
        log::info!("[AI跟踪] 使用 tauri-app 目录模型: {}", path);
        return tracker.load_model(&path, gpu_type).await;
    }

    // 4. 从 app_data_dir/models/ 查找
    if let Ok(app_data) = app_handle.path().app_data_dir() {
        let candidate = app_data.join("models").join(MODEL_NAME);
        if candidate.exists() {
            let path = candidate.to_string_lossy().to_string();
            log::info!("[AI跟踪] 使用应用数据目录模型: {}", path);
            return tracker.load_model(&path, gpu_type).await;
        }
    }

    Err(format!(
        "未找到 {} 模型文件。请将模型放入 tauri-app/models/ 目录下。",
        MODEL_NAME
    ))
}

/// 从可执行文件路径向上遍历查找 models/ 目录中的指定模型
fn find_yolo_model_path(model_name: &str) -> Option<String> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;

    for _ in 0..8 {
        let candidate = dir.join("models").join(model_name);
        if candidate.exists() {
            let meta = std::fs::metadata(&candidate).ok()?;
            if meta.len() > 100_000 {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
        dir = dir.parent()?;
    }
    None
}

/// 查找 tauri-app/models/ 目录中的模型（开发环境使用）
fn find_tauri_app_models(model_name: &str) -> Option<String> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;

    for _ in 0..10 {
        let candidate = dir.join("tauri-app").join("models").join(model_name);
        if candidate.exists() {
            let meta = std::fs::metadata(&candidate).ok()?;
            if meta.len() > 100_000 {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
        let candidate = dir.join("models").join(model_name);
        if candidate.exists() {
            let meta = std::fs::metadata(&candidate).ok()?;
            if meta.len() > 100_000 {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
        dir = dir.parent()?;
    }
    None
}

/// 启用应用层AI跟踪（基于视频帧分析）
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_start_tracking(
    device_id: String,
    target_type: String,
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    tracker.set_target_device(&device_id);
    tracker.set_target_type(&target_type);
    tracker.set_tracking_enabled(true);
    Ok(format!("应用层AI跟踪已启用，目标类型: {}, 设备: {}", target_type, device_id))
}

/// 停止应用层AI跟踪
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_stop_tracking(
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    tracker.set_tracking_enabled(false);
    Ok("应用层AI跟踪已停止".to_string())
}

/// 获取AI跟踪状态
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_get_tracking_status(
    tracker: State<'_, AiTracker>,
) -> Result<serde_json::Value, String> {
    let status = tracker.get_status();
    Ok(serde_json::json!({
        "is_tracking": status.is_tracking,
        "target_label": status.target_label,
        "target_confidence": status.target_confidence,
        "frame_count": status.frame_count,
        "detection_count": status.detection_count,
        "model_loaded": tracker.is_model_loaded(),
        "is_locked": status.is_locked,
        "locked_lost_count": status.locked_lost_count,
        "visible_count": status.visible_count
    }))
}

/// 锁定当前检测到的目标（最高置信度目标）
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_lock_target(
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    if !tracker.is_tracking_enabled() {
        return Err("请先开始AI跟踪再锁定目标".to_string());
    }
    if tracker.lock_current_target() {
        Ok("已锁定当前目标".to_string())
    } else {
        Err("未检测到目标，无法锁定。请确保画面中有人物".to_string())
    }
}

/// 解除锁定
#[cfg(feature = "ptz-ai-track")]
#[tauri::command]
pub async fn ai_unlock_target(
    tracker: State<'_, AiTracker>,
) -> Result<String, String> {
    tracker.unlock_target();
    Ok("锁定已解除".to_string())
}

// ========== 聚焦控制命令 ==========

/// 开始连续聚焦
/// speed: [-1.0, 1.0]，正=远焦(Far)，负=近焦(Near)
#[tauri::command]
pub async fn ptz_start_focus(
    device_id: String,
    speed: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .start_focus(&device_id, speed)
        .await
        .map(|_| "聚焦指令已发送".into())
        .map_err(|e| format!("聚焦失败: {}", e))
}

/// 停止聚焦
#[tauri::command]
pub async fn ptz_stop_focus(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .stop_focus(&device_id)
        .await
        .map(|_| "聚焦已停止".into())
        .map_err(|e| format!("停止聚焦失败: {}", e))
}

/// 设置自动/手动聚焦模式
/// auto_mode: true=自动聚焦, false=手动聚焦
#[tauri::command]
pub async fn ptz_set_auto_focus(
    device_id: String,
    auto_mode: bool,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .set_auto_focus(&device_id, auto_mode)
        .await
        .map(|_| format!("已切换为{}聚焦", if auto_mode { "自动" } else { "手动" }))
        .map_err(|e| format!("设置聚焦模式失败: {}", e))
}

// ========== 标准复位命令 ==========

/// GotoHomePosition（标准 ONVIF 复位命令）
#[tauri::command]
pub async fn ptz_goto_home(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<String, String> {
    manager
        .goto_home_position(&device_id)
        .await
        .map(|_| "云台已复位到初始位置".into())
        .map_err(|e| format!("复位失败: {}", e))
}

// ========== 快速注册 ==========

/// 一键快速注册 ONVIF 云台设备
/// 只需提供 IP + 用户名 + 密码，自动探测端口/ProfileToken/PTZ服务地址/RTSP流地址
#[tauri::command]
pub async fn ptz_quick_register(
    ip: String,
    username: String,
    password: String,
    name: Option<String>,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let device_name = name.unwrap_or_else(|| format!("ONVIF_{}", ip));
    log::info!("🚀 快速注册开始: {} ({})", device_name, ip);

    // 第1步：并行探测多个常见端口的可达性
    let common_ports: Vec<u16> = vec![2000, 80, 8080, 8000];
    let mut port_handles = Vec::new();
    for &p in &common_ports {
        let ip_clone = ip.clone();
        port_handles.push(tokio::spawn(async move {
            let result = tokio::time::timeout(
                std::time::Duration::from_millis(1500),
                tokio::net::TcpStream::connect((&ip_clone[..], p)),
            ).await;
            (p, matches!(result, Ok(Ok(_))))
        }));
    }

    let mut reachable_ports = Vec::new();
    for handle in port_handles {
        if let Ok((port, ok)) = handle.await {
            if ok {
                log::info!("✅ 端口 {} 可达 ({})", port, ip);
                reachable_ports.push(port);
            }
        }
    }

    if reachable_ports.is_empty() {
        return Err(format!(
            "所有常见端口均不可达 ({})，请检查：\n1. 设备是否在线\n2. ONVIF 是否已启用\n3. 网络是否连通",
            ip
        ));
    }

    // 第2步：在每个可达端口上验证 ONVIF 服务
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .connect_timeout(std::time::Duration::from_secs(2))
        .build()
        .map_err(|e| format!("创建HTTP客户端失败: {}", e))?;

    let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#;

    let mut verified_port: Option<u16> = None;
    let mut detected_ptz_url: Option<String> = None;
    let mut detected_media_url: Option<String>;
    let mut detected_imaging_url: Option<String> = None;

    for &p in &reachable_ports {
        let test_urls = [
            format!("http://{}:{}/onvif/device_service", ip, p),
            format!("http://{}:{}/onvif/device", ip, p),
        ];

        for url in &test_urls {
            match client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .body(soap.to_string())
                .send()
                .await
            {
                Ok(res) if res.status().is_success() => {
                    let body = res.text().await.unwrap_or_default();
                    detected_ptz_url = PtzDeviceManager::parse_xaddr_from_xml(&body, "PTZ");
                    detected_media_url = PtzDeviceManager::parse_xaddr_from_xml(&body, "Media");
                    detected_imaging_url = PtzDeviceManager::parse_xaddr_from_xml(&body, "Imaging");
                    verified_port = Some(p);
                    log::info!("✅ ONVIF 服务验证成功: {}:{} (ptz={:?}, media={:?})", ip, p, detected_ptz_url.is_some(), detected_media_url.is_some());
                    break;
                }
                _ => {}
            }
        }
        if verified_port.is_some() {
            break;
        }
    }

    let onvif_port = verified_port.ok_or_else(|| {
        format!("端口 {:?} 上未检测到 ONVIF 服务 ({})", reachable_ports, ip)
    })?;

    // 第3步：创建相机实例
    let id = format!("onvif_{}", ip.replace('.', "_"));
    let mut camera = OnvifCamera::new(&id, &ip, onvif_port, &username, &password, "profile_1");

    // 第4步：设置缓存的 PTZ 服务地址（避免后续重新探测）
    if let Some(ref ptz_url) = detected_ptz_url {
        let fixed = if ptz_url.contains(":554/") || ptz_url.contains(":8554/") {
            ptz_url.replacen(":554/", &format!(":{}/", onvif_port), 1)
                .replacen(":8554/", &format!(":{}/", onvif_port), 1)
        } else {
            ptz_url.clone()
        };
        camera.set_ptz_service_url(fixed);
    }

    // 第5步：自动检测 ProfileToken（优先选含 PTZConfiguration 的 Profile）
    match camera.detect_and_set_profile_token().await {
        Ok(()) => log::info!("✅ ProfileToken: {}", camera.profile_token()),
        Err(e) => log::warn!("⚠️ ProfileToken 检测失败: {}（使用默认值）", e),
    }

    // 第6步：获取 PTZ 坐标系范围
    match camera.get_ptz_configuration_options().await {
        Ok(ranges) => log::info!("✅ PTZ 范围: pan=[{},{}], tilt=[{},{}], zoom=[{},{}]",
            ranges.pan_min, ranges.pan_max, ranges.tilt_min, ranges.tilt_max,
            ranges.zoom_min, ranges.zoom_max),
        Err(e) => log::warn!("⚠️ PTZ 范围获取失败（使用默认值）: {}", e),
    }

    // 第7步：设置 Imaging 服务地址缓存
    if let Some(ref imaging_url) = detected_imaging_url {
        camera.set_imaging_url(Some(imaging_url.clone()));
    }

    // 第8步：注册到管理器
    let device_id = camera.id.clone();
    manager.register(camera).await;
    log::info!("✅ 设备注册成功: {} (port={})", device_id, onvif_port);

    // 第8.5步：自动探测 FOV
    match manager.detect_and_set_fov(&device_id).await {
        Some((hfov, vfov)) => {
            log::info!("✅ FOV 自动探测成功: {} -> hfov={:.1}°, vfov={:.1}°", device_id, hfov, vfov);
        }
        None => {
            log::info!("⚠️ FOV 自动探测失败: {}，使用默认值 hfov=60°, vfov=34°（可通过校准向导调整）", device_id);
        }
    }

    // 第9步：获取 RTSP 流地址
    let rtsp_url = match manager.get(&device_id).await {
        Some(cam) => {
            match cam.get_stream_uri().await {
                Ok(stream_uri) => {
                    let normalized = cam.normalize_rtsp_uri(&stream_uri.uri);
                    let _ = manager.set_rtsp_url(&device_id, normalized.clone()).await;
                    log::info!("✅ RTSP 地址: {}", normalized);
                    Some(normalized)
                }
                Err(e) => {
                    log::warn!("⚠️ 获取 RTSP 地址失败: {}", e);
                    None
                }
            }
        }
        None => None,
    };

    Ok(serde_json::json!({
        "device_id": device_id,
        "registered": true,
        "rtsp_url": rtsp_url,
        "onvif_port": onvif_port,
        "message": format!("设备 {} 已注册 (端口 {}){}", device_name, onvif_port,
            if rtsp_url.is_some() { "并获取了RTSP地址" } else { "" })
    }))
}

// ============================================================
// 🎯 FOV (视场角) 管理命令
// ============================================================

/// 获取设备 FOV 参数
#[tauri::command]
pub async fn ptz_get_device_fov(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    match manager.get_device_fov(&device_id).await {
        Some((hfov, vfov)) => Ok(serde_json::json!({
            "hfov": hfov,
            "vfov": vfov,
            "source": "device_config"
        })),
        None => Err("设备未注册或FOV不可用".to_string()),
    }
}

/// 手动设置设备 FOV 参数（用于校准或手动输入）
#[tauri::command]
pub async fn ptz_set_device_fov(
    device_id: String,
    hfov: f64,
    vfov: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    match manager.set_device_fov(&device_id, hfov, vfov).await {
        Ok(_) => {
            log::info!("✅ FOV 已手动设置: {} -> hfov={:.1}°, vfov={:.1}°", device_id, hfov, vfov);
            Ok(serde_json::json!({
                "success": true,
                "hfov": hfov,
                "vfov": vfov,
                "source": "manual"
            }))
        }
        Err(e) => Err(e),
    }
}

/// 自动探测设备 FOV（通过 ONVIF GetVideoSourceConfigurations）
/// 探测成功后自动更新到设备实例
#[tauri::command]
pub async fn ptz_detect_device_fov(
    device_id: String,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    match manager.detect_and_set_fov(&device_id).await {
        Some((hfov, vfov)) => {
            log::info!("✅ FOV 自动探测成功: {} -> hfov={:.1}°, vfov={:.1}°", device_id, hfov, vfov);
            Ok(serde_json::json!({
                "success": true,
                "hfov": hfov,
                "vfov": vfov,
                "source": "auto_detect"
            }))
        }
        None => {
            log::info!("⚠️ FOV 自动探测失败: {}，保持默认值", device_id);
            Ok(serde_json::json!({
                "success": false,
                "message": "设备不支持FOV自动探测，请手动设置或使用校准向导",
                "source": "auto_detect"
            }))
        }
    }
}

/// 🎯 FOV 校准向导命令
/// 原理：用户点击画面边缘的已知位置 → 摄像机移动 → 对比预期角度与实际位移 → 反推 FOV
///
/// 校准流程：
/// 1. 前端让用户点击画面最右边缘中心点（normX=1.0, normY=0.5）
/// 2. 后端记录点击前的 pan 位置，用当前 FOV 计算偏移并执行 AbsoluteMove
/// 3. 等待移动完成后获取新 pan 位置
/// 4. 实际 pan 位移 / 预期 pan 位移 = 当前 FOV / 实际 FOV
/// 5. 反推实际 FOV 并更新
#[tauri::command]
pub async fn ptz_calibrate_fov(
    device_id: String,
    // 用户点击的归一化坐标 (x=水平[-1,1], y=垂直[-1,1])
    click_x: f64,
    click_y: f64,
    manager: State<'_, PtzDeviceManager>,
) -> Result<serde_json::Value, String> {
    let cam = manager.get(&device_id).await
        .ok_or_else(|| "设备未注册".to_string())?;

    // 当前 FOV
    let current_hfov = cam.hfov();
    let current_vfov = cam.vfov();
    let ptz_ranges = cam.get_ptz_ranges().clone();
    let before_position = {
        let cached = cam.cached_position_lock();
        cached.clone()
    };
    let before_pan = before_position.pan;
    let before_tilt = before_position.tilt;

    drop(cam);

    // 用当前 FOV 计算预期偏移并执行移动（与 absolute_move_with_fov 逻辑一致）
    // 点击点距画面中心的归一化偏移: p = click_x
    // 预期偏移角度 = p * (current_fov / 2)
    // 归一化坐标偏移 = 偏移角度 / 全景角度 * 全景范围
    let pan_full_range = ptz_ranges.pan_max - ptz_ranges.pan_min;
    let tilt_full_range = ptz_ranges.tilt_max - ptz_ranges.tilt_min;

    // 全景角度假设：归一化设备通常对应 360° 水平、180° 垂直
    let pan_full_deg = 360.0;
    let tilt_full_deg = 180.0;

    let expected_pan_offset = click_x * (current_hfov / 2.0) / pan_full_deg * pan_full_range;
    let expected_tilt_offset = click_y * (current_vfov / 2.0) / tilt_full_deg * tilt_full_range;

    // 执行移动
    manager.absolute_move_with_fov(
        &device_id,
        click_x,
        click_y,
        0.0, // 不变焦
        Some(current_hfov),
        Some(current_vfov),
        false, // 点击移动模式
    ).await.map_err(|e| format!("校准移动失败: {}", e))?;

    // 等待摄像机移动完成
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    // 获取移动后位置
    let after_cam = manager.get(&device_id).await
        .ok_or_else(|| "设备未注册".to_string())?;
    let after_position = {
        let cached = after_cam.cached_position_lock();
        cached.clone()
    };
    drop(after_cam);

    let actual_pan_delta = (after_position.pan - before_pan).abs();
    let actual_tilt_delta = (after_position.tilt - before_tilt).abs();

    log::info!(
        "[FOV校准] {} 预期偏移: pan={:.6}, tilt={:.6} | 实际偏移: pan={:.6}, tilt={:.6}",
        device_id, expected_pan_offset, expected_tilt_offset, actual_pan_delta, actual_tilt_delta
    );

    // 反推实际 FOV
    // actual_delta / expected_delta = actual_fov / current_fov
    // actual_fov = current_fov * actual_delta / expected_delta
    let mut calibrated_hfov = current_hfov;
    let mut calibrated_vfov = current_vfov;
    let mut calibrated = false;

    if expected_pan_offset.abs() > 0.001 && actual_pan_delta > 0.001 {
        let ratio = actual_pan_delta / expected_pan_offset;
        // 限制合理范围
        if ratio > 0.1 && ratio < 10.0 {
            calibrated_hfov = (current_hfov * ratio).clamp(10.0, 180.0);
            calibrated = true;
        }
    }

    if expected_tilt_offset.abs() > 0.001 && actual_tilt_delta > 0.001 {
        let ratio = actual_tilt_delta / expected_tilt_offset;
        if ratio > 0.1 && ratio < 10.0 {
            calibrated_vfov = (current_vfov * ratio).clamp(10.0, 180.0);
            calibrated = true;
        }
    }

    if calibrated {
        manager.set_device_fov(&device_id, calibrated_hfov, calibrated_vfov).await
            .map_err(|e| e)?;

        log::info!(
            "[FOV校准] {} ✅ 校准完成: hfov {:.1}° -> {:.1}°, vfov {:.1}° -> {:.1}°",
            device_id, current_hfov, calibrated_hfov, current_vfov, calibrated_vfov
        );

        Ok(serde_json::json!({
            "success": true,
            "calibrated": true,
            "previous_hfov": current_hfov,
            "previous_vfov": current_vfov,
            "hfov": calibrated_hfov,
            "vfov": calibrated_vfov,
            "source": "calibration",
            "click_point": { "x": click_x, "y": click_y },
            "actual_pan_delta": actual_pan_delta,
            "actual_tilt_delta": actual_tilt_delta,
            "expected_pan_offset": expected_pan_offset,
            "expected_tilt_offset": expected_tilt_offset
        }))
    } else {
        Ok(serde_json::json!({
            "success": true,
            "calibrated": false,
            "message": "位移量过小或设备未响应，请尝试点击画面更边缘的位置",
            "hfov": current_hfov,
            "vfov": current_vfov,
            "actual_pan_delta": actual_pan_delta,
            "actual_tilt_delta": actual_tilt_delta
        }))
    }
}

/// 🎯 获取缓存的摄像机列表
#[tauri::command]
pub fn get_cached_cameras() -> Result<Vec<crate::camera_discovery::DiscoveredCamera>, String> {
    let discovery = crate::camera_discovery::CameraDiscovery::new();
    match discovery.get_cache_file_path() {
        Ok(cache_file) => {
            if std::path::Path::new(&cache_file).exists() {
                match std::fs::read_to_string(&cache_file) {
                    Ok(content) => {
                        match serde_json::from_str::<crate::camera_discovery::CameraCache>(&content) {
                            Ok(cache) => {
                                if cache.is_valid() {
                                    log::info!("✅ 使用缓存数据，共 {} 个设备", cache.cameras.len());
                                    Ok(cache.cameras)
                                } else {
                                    log::info!("⚠️ 缓存已过期");
                                    Ok(Vec::new())
                                }
                            }
                            Err(e) => {
                                log::warn!("❌ 解析缓存文件失败: {}", e);
                                Ok(Vec::new())
                            }
                        }
                    }
                    Err(e) => {
                        log::warn!("❌ 读取缓存文件失败: {}", e);
                        Ok(Vec::new())
                    }
                }
            } else {
                log::info!("⚠️ 缓存文件不存在");
                Ok(Vec::new())
            }
        }
        Err(e) => {
            log::warn!("❌ 获取缓存文件路径失败: {}", e);
            Ok(Vec::new())
        }
    }
}

/// 🎯 保存摄像机列表到缓存
#[tauri::command]
pub fn save_cameras_cache(
    cameras: Vec<crate::camera_discovery::DiscoveredCamera>,
) -> Result<(), String> {
    let discovery = crate::camera_discovery::CameraDiscovery::new();
    discovery.save_cache(&cameras)?;
    log::info!("✅ 缓存已保存，共 {} 个设备", cameras.len());
    Ok(())
}

/// 🎯 清除摄像机缓存
#[tauri::command]
pub fn clear_cameras_cache() -> Result<(), String> {
    let discovery = crate::camera_discovery::CameraDiscovery::new();
    match discovery.get_cache_file_path() {
        Ok(cache_file) => {
            if std::path::Path::new(&cache_file).exists() {
                std::fs::remove_file(&cache_file)
                    .map_err(|e| format!("删除缓存文件失败: {}", e))?;
                log::info!("✅ 缓存已清除");
            } else {
                log::info!("⚠️ 缓存文件不存在，无需清除");
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// 🎯 测试摄像机连接
#[tauri::command]
pub async fn test_camera_connection(
    address: String,
    port: u16,
    username: String,
    password: String,
) -> Result<bool, String> {
    use tokio::net::TcpStream;
    use std::time::Duration;

    log::info!("测试摄像机连接: {}:{}", address, port);

    // 尝试 TCP 连接
    match tokio::time::timeout(
        Duration::from_secs(3),
        TcpStream::connect(format!("{}:{}", address, port)),
    )
    .await
    {
        Ok(Ok(_)) => {
            log::info!("✅ 摄像机 {}:{} 连接成功", address, port);
            Ok(true)
        }
        Ok(Err(e)) => {
            log::warn!("❌ 摄像机 {}:{} 连接失败: {}", address, port, e);
            Ok(false)
        }
        Err(_) => {
            log::warn!("❌ 摄像机 {}:{} 连接超时", address, port);
            Ok(false)
        }
    }
}

/// 🎯 设置 ONVIF 设备参数
#[tauri::command]
pub async fn set_onvif_device_params(
    address: String,
    port: u16,
    username: String,
    password: String,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    log::info!("设置 ONVIF 设备参数: {}:{}", address, port);
    log::info!("参数: {:?}", params);

    // 构建 ONVIF 设备服务 URL
    let onvif_url = format!("http://{}:{}/onvif/device_service", address, port);

    // 🎯 导入 ONVIF 相关函数
    use crate::onvif_discovery::{fetch_video_encoder_configuration, set_video_encoder_configuration, VideoEncoderConfiguration};

    // 1. 首先获取当前的视频编码配置
    log::info!("[ONVIF] 获取当前视频编码配置...");
    let configs = fetch_video_encoder_configuration(
        &onvif_url,
        &username,
        &password,
        None
    ).await
    .map_err(|e| format!("获取视频编码配置失败: {}", e))?;

    if configs.is_empty() {
        return Err("未找到视频编码配置".into());
    }

    // 获取第一个配置（通常只有一个主码流配置）
    let mut config = configs[0].clone();

    // 2. 根据用户提供的参数修改配置
    let params_obj = params.as_object().ok_or("参数格式错误")?;

    // 解析分辨率
    if let Some(resolution) = params_obj.get("resolution").and_then(|v| v.as_str()) {
        if !resolution.is_empty() {
            if let Some((width, height)) = parse_resolution_str(resolution) {
                config.width = width;
                config.height = height;
                log::info!("[ONVIF] 设置分辨率: {}x{}", width, height);
            }
        }
    }

    // 解析帧率
    if let Some(frame_rate) = params_obj.get("frameRate").and_then(|v| v.as_str()) {
        if !frame_rate.is_empty() {
            if let Ok(fps) = frame_rate.parse::<u32>() {
                config.framerate = fps;
                log::info!("[ONVIF] 设置帧率: {}fps", fps);
            }
        }
    }

    // 解析码率
    if let Some(bitrate) = params_obj.get("bitrate").and_then(|v| v.as_str()) {
        if !bitrate.is_empty() {
            if let Ok(br) = bitrate.parse::<u32>() {
                config.bitrate = br;
                log::info!("[ONVIF] 设置码率: {}kbps", br);
            }
        }
    }

    // 解析视频编码
    if let Some(video_codec) = params_obj.get("videoCodec").and_then(|v| v.as_str()) {
        if !video_codec.is_empty() {
            config.encoding = video_codec.to_string();
            log::info!("[ONVIF] 设置视频编码: {}", video_codec);
        }
    }

    // 解析码流类型
    if let Some(stream_type) = params_obj.get("streamType").and_then(|v| v.as_str()) {
        if !stream_type.is_empty() {
            log::info!("[ONVIF] 设置码流类型: {}", stream_type);
            // 码流类型通常用于选择不同的配置 token
            // 这里可以根据 stream_type 选择不同的配置
        }
    }

    // 解析音频开关
    if let Some(audio_enable) = params_obj.get("audioEnable").and_then(|v| v.as_bool()) {
        log::info!("[ONVIF] 设置音频: {}", if audio_enable { "开启" } else { "关闭" });
        // 音频设置需要额外的 ONVIF 命令
    }

    // 3. 调用 SetVideoEncoderConfiguration 设置新配置
    log::info!("[ONVIF] 应用参数到设备...");
    match set_video_encoder_configuration(
        &onvif_url,
        &username,
        &password,
        &config
    ).await {
        Ok(true) => {
            log::info!("[ONVIF] ✅ 参数已成功应用到摄像机");

            // 返回成功响应
            Ok(serde_json::json!({
                "success": true,
                "message": "参数已应用到摄像机",
                "applied_params": {
                    "resolution": format!("{}x{}", config.width, config.height),
                    "frame_rate": config.framerate,
                    "bitrate": config.bitrate,
                    "video_codec": config.encoding,
                    "stream_type": "main",
                    "quality": config.quality
                }
            }))
        }
        Ok(false) => {
            Err("设备返回失败响应".into())
        }
        Err(e) => {
            log::error!("[ONVIF] ❌ 设置参数失败: {}", e);
            Err(format!("设置参数失败: {}", e))
        }
    }
}

/// 🎯 解析分辨率字符串
fn parse_resolution_str(resolution: &str) -> Option<(u32, u32)> {
    let parts: Vec<&str> = resolution.split('x').collect();
    if parts.len() != 2 {
        return None;
    }

    let width = parts[0].parse::<u32>().ok()?;
    let height = parts[1].parse::<u32>().ok()?;

    if width > 0 && height > 0 {
        Some((width, height))
    } else {
        None
    }
}
