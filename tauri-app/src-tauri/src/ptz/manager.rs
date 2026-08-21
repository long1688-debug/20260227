use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;

use crate::ptz::discovery::DiscoveredOnvifDevice;
use crate::ptz::onvif::{AiTrackingRegion, OnvifCamera, OnvifError, PositionInfo, PresetInfo};

/// AI 设备状态（按 device_id 独立存储，与 OnvifCamera 解耦）
#[derive(Clone, Debug, Default)]
pub struct AiDeviceState {
    pub tracking_enabled: bool,
    pub region: Option<AiTrackingRegion>,
    pub target_type: String,
}

#[derive(Clone)]
pub struct PtzDeviceManager {
    // 存放设备实例
    devices: Arc<RwLock<HashMap<String, OnvifCamera>>>,
    // 保存每个设备的 RTSP 地址缓存
    rtsp_cache: Arc<RwLock<HashMap<String, String>>>,
    // 🎯 AI 跟踪状态存储（按 device_id 独立存储，与 OnvifCamera 解耦）
    ai_states: Arc<RwLock<HashMap<String, AiDeviceState>>>,
    // 🎯 厂商默认配置（品牌 -> 默认凭据/端口）
    vendor_defaults: Arc<RwLock<Vec<VendorDefault>>>,
}

/// 厂商默认设备配置
#[derive(Clone, Debug)]
pub struct VendorDefault {
    pub brand: String,
    pub default_port: u16,
    pub default_username: String,
    pub default_password: String,
    pub onvif_path: String,
}

impl PtzDeviceManager {
    pub fn new() -> Self {
        Self {
            devices: Arc::new(RwLock::new(HashMap::new())),
            rtsp_cache: Arc::new(RwLock::new(HashMap::new())),
            ai_states: Arc::new(RwLock::new(HashMap::new())),
            vendor_defaults: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// 注册常见厂商默认配置
    /// 包含海康威视、大华、宇视等主流品牌的默认 ONVIF 端口和凭据
    pub async fn register_vendor_defaults(&self) {
        let defaults = vec![
            VendorDefault {
                brand: "Hikvision".into(),
                default_port: 80,
                default_username: "admin".into(),
                default_password: "admin12345".into(),
                onvif_path: "/onvif/device_service".into(),
            },
            VendorDefault {
                brand: "Dahua".into(),
                default_port: 80,
                default_username: "admin".into(),
                default_password: "admin".into(),
                onvif_path: "/onvif/device_service".into(),
            },
            VendorDefault {
                brand: "Uniview".into(),
                default_port: 80,
                default_username: "admin".into(),
                default_password: "123456".into(),
                onvif_path: "/onvif/device_service".into(),
            },
            VendorDefault {
                brand: "General".into(),
                default_port: 80,
                default_username: "admin".into(),
                default_password: "admin".into(),
                onvif_path: "/onvif/device_service".into(),
            },
        ];

        let mut store = self.vendor_defaults.write().await;
        *store = defaults.clone();
        drop(store);

        println!("[PtzDeviceManager] ✅ 已注册 {} 个厂商默认配置", defaults.len());
        for d in &defaults {
            println!("  - {} (端口:{}, 用户:{})", d.brand, d.default_port, d.default_username);
        }
    }

    /// 获取厂商默认配置列表
    pub async fn get_vendor_defaults(&self) -> Vec<VendorDefault> {
        self.vendor_defaults.read().await.clone()
    }

    pub async fn register(&self, cam: OnvifCamera) {
        let id = cam.id.clone();
        let mut map = self.devices.write().await;
        map.insert(id, cam);
    }

    pub async fn register_discovered(
        &self,
        dev: &DiscoveredOnvifDevice,
        username: &str,
        password: &str,
        port: Option<u16>,
        profile_token: Option<&str>,
    ) -> Result<String, String> {
        let id = format!("onvif_{}", dev.ip.replace('.', "_"));
        let onvif_port = port.unwrap_or(2000);
        let token = profile_token.unwrap_or("profile_1");

        let mut detected_profile_token: Option<String> = None;
        let mut detected_ptz_url: Option<String> = None;

        let wsdl_url = format!("http://{}:{}/onvif/device_service", dev.ip, onvif_port);
        let wsdl_content = match reqwest::get(&wsdl_url).await {
            Ok(res) => res.text().await.ok(),
            Err(_) => None,
        };

        if let Some(ref content) = wsdl_content {
            if let Some(token) = Self::extract_profile_token_for_ptz(content) {
                log::info!(
                    "[register_discovered] 检测到 PTZ Profile Token: {}",
                    token
                );
                detected_profile_token = Some(token);
            }
        }

        let final_token = detected_profile_token.as_deref().unwrap_or(token);
        let mut cam = OnvifCamera::new(&id, &dev.ip, onvif_port, username, password, final_token);

        if let Some(ref ptz_url) = detected_ptz_url {
            let fixed_ptz_url = if ptz_url.contains(":554/") || ptz_url.contains(":8554/") {
                let result = ptz_url.replacen(":554/", &format!(":{}/", onvif_port), 1);
                result.replacen(":8554/", &format!(":{}/", onvif_port), 1)
            } else {
                ptz_url.clone()
            };
            log::info!(
                "[register_discovered] 缓存 PTZ 服务地址: {}",
                fixed_ptz_url
            );
            cam.set_ptz_service_url(fixed_ptz_url);
        }

        let mut cam = cam;
        match cam.get_ptz_configuration_options().await {
            Ok(ranges) => {
                log::info!(
            "[register_discovered] ✅ 已获取 PTZ 坐标系范围: pan=[{}, {}], tilt=[{}, {}], zoom=[{}, {}], pan_tilt_uri={}, zoom_uri={}",
            ranges.pan_min, ranges.pan_max, ranges.tilt_min, ranges.tilt_max, ranges.zoom_min, ranges.zoom_max,
            ranges.pan_tilt_space_uri, ranges.zoom_space_uri
                );
            }
            Err(e) => {
                log::warn!(
                    "[register_discovered] ⚠️ 获取 PTZ 坐标系范围失败（使用默认值 [-1,1]）: {}",
                    e
                );
            }
        }

        match cam.detect_and_set_profile_token().await {
            Ok(()) => {
                log::info!(
                    "[register_discovered] ✅ Profile Token 已自动检测: {}",
                    cam.profile_token()
                );
            }
            Err(e) => {
                log::warn!(
                    "[register_discovered] ⚠️ Profile Token 检测失败（使用默认值 {}）: {}",
                    cam.profile_token(),
                    e
                );
            }
        }

        self.register(cam).await;
        log::info!(
            "[register_discovered] ✅ 设备注册成功: {} (port={}, ptz={})",
            id, onvif_port, "auto"
        );

        // 🎯 自动探测 FOV
        match self.detect_and_set_fov(&id).await {
            Some((hfov, vfov)) => {
                log::info!(
                    "[register_discovered] ✅ FOV 自动探测成功: {} -> hfov={:.1}°, vfov={:.1}°",
                    id, hfov, vfov
                );
            }
            None => {
                log::info!(
                    "[register_discovered] ⚠️ FOV 自动探测失败: {}，使用默认值（可通过校准向导调整）",
                    id
                );
            }
        }
        Ok(id)
    }

    pub async fn unregister(&self, id: &str) {
        let mut map = self.devices.write().await;
        map.remove(id);
        self.remove_ai_state(id).await;
    }

    pub async fn exists(&self, id: &str) -> bool {
        let map = self.devices.read().await;
        map.contains_key(id)
    }

    pub async fn list(&self) -> Vec<String> {
        let map = self.devices.read().await;
        map.keys().cloned().collect()
    }

    pub async fn list_devices(&self) -> Vec<String> {
        self.list().await
    }

    pub async fn get(&self, id: &str) -> Option<OnvifCamera> {
        let map = self.devices.read().await;
        map.get(id).cloned()
    }

    pub async fn get_mut(&self, id: &str) -> Option<tokio::sync::RwLockWriteGuard<'_, HashMap<String, OnvifCamera>>> {
        let map = self.devices.write().await;
        if map.contains_key(id) {
            Some(map)
        } else {
            None
        }
    }

    async fn get_or_create_ai_state(&self, id: &str) -> AiDeviceState {
        let states = self.ai_states.read().await;
        if let Some(state) = states.get(id) {
            return state.clone();
        }
        drop(states);
        let mut states = self.ai_states.write().await;
        let state = AiDeviceState::default();
        states.insert(id.to_string(), state.clone());
        state
    }

    async fn update_ai_state<F>(&self, id: &str, f: F)
    where
        F: FnOnce(&mut AiDeviceState),
    {
        let mut states = self.ai_states.write().await;
        let state = states.entry(id.to_string()).or_insert_with(AiDeviceState::default);
        f(state);
    }

    async fn remove_ai_state(&self, id: &str) {
        let mut states = self.ai_states.write().await;
        states.remove(id);
    }

    pub async fn absolute_move(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        self.absolute_move_with_fov(id, pan, tilt, zoom, None, None, false).await
    }

    /// 带 FOV 参数的绝对移动（用于点击画面控制时按 FOV 缩放偏移量）
    pub async fn get_device_fov(&self, id: &str) -> Option<(f64, f64)> {
        let cam = self.get(id).await?;
        Some((cam.hfov(), cam.vfov()))
    }

    pub async fn set_device_fov(&self, id: &str, hfov: f64, vfov: f64) -> Result<(), String> {
        if let Some(mut map) = self.get_mut(id).await {
            if let Some(cam) = map.get_mut(id) {
                cam.set_fov(hfov, vfov);
                Ok(())
            } else {
                Err("设备未注册".to_string())
            }
        } else {
            Err("设备未注册".to_string())
        }
    }

    /// 🎯 自动探测设备 FOV 并更新到摄像机实例
    /// 探测成功返回 Some((hfov, vfov))，失败返回 None
    pub async fn detect_and_set_fov(&self, id: &str) -> Option<(f64, f64)> {
        let cam = self.get(id).await?;
        let result = cam.detect_fov().await;
        if let Some((hfov, vfov)) = result {
            drop(cam);
            self.set_device_fov(id, hfov, vfov).await.ok();
            Some((hfov, vfov))
        } else {
            None
        }
    }

    pub async fn absolute_move_with_fov(
        &self,
        id: &str,
        pan: f64,
        tilt: f64,
        zoom: f64,
        hfov: Option<f64>,
        vfov: Option<f64>,
        is_frame_zoom: bool,
    ) -> Result<(), String> {
        let mut cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        let mut zoom = zoom;

        // 🎯 自动校正 zoom 范围：检测设备实际使用 [0,1] 但配置仍为默认 [1,10]
        {
            let ranges = cam.get_ptz_ranges();
            if ranges.is_zoom_range_default() {
                if let Ok(status) = cam.get_status().await {
                    if status.zoom >= 0.0 && status.zoom <= 1.0 {
                        log::warn!("[{}] 🔄 zoom 范围自动校正: 设备返回 zoom={:.2}，范围从 [1,10] 修正为 [0,1]",
                            id, status.zoom);

                        // 持久化校正到 Manager 存储的摄像机实例
                        if let Some(mut map) = self.get_mut(id).await {
                            if let Some(cam_mut) = map.get_mut(id) {
                                cam_mut.set_ptz_ranges(
                                    ranges.pan_min, ranges.pan_max,
                                    ranges.tilt_min, ranges.tilt_max,
                                    0.0, 1.0,
                                    None, None,
                                );
                            }
                        }
                        cam.set_ptz_ranges(
                            ranges.pan_min, ranges.pan_max,
                            ranges.tilt_min, ranges.tilt_max,
                            0.0, 1.0,
                            None, None,
                        );

                        // 重映射前端发送的 zoom 值（可能基于错误的 [1,10] 范围）
                        if zoom > 1.0 {
                            zoom = ((zoom - 1.0) / 9.0).clamp(0.0, 1.0);
                            log::info!("[{}] zoom 值已重映射到 [0,1] 范围: {:.4}", id, zoom);
                        }

                        // 修正缓存 zoom（Arc<Mutex> 共享，修改对所有 clone 可见）
                        {
                            let mut cached = cam.cached_position_lock();
                            if cached.zoom > 1.0 {
                                let old_zoom = cached.zoom;
                                cached.zoom = ((old_zoom - 1.0) / 9.0).clamp(0.0, 1.0);
                                log::info!("[{}] 缓存 zoom 已从 {:.2} 重映射为 {:.4}",
                                    id, old_zoom, cached.zoom);
                            }
                        }
                    }
                }
            }
        }

        match cam.absolute_move_with_fov(pan, tilt, zoom, hfov, vfov, is_frame_zoom).await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.absolute_move_with_fov(pan, tilt, zoom, hfov, vfov, is_frame_zoom).await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn absolute_move_with_fallback(
        &self,
        id: &str,
        pan: f64,
        tilt: f64,
        zoom: f64,
        current_pan: f64,
        current_tilt: f64,
        current_zoom: f64,
    ) -> Result<String, String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.absolute_move_with_fallback(pan, tilt, zoom, current_pan, current_tilt, current_zoom).await {
            Ok(method) => Ok(method),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.absolute_move_with_fallback(pan, tilt, zoom, current_pan, current_tilt, current_zoom)
                                .await
                                .map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn relative_move(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.relative_move(pan, tilt, zoom).await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.relative_move(pan, tilt, zoom).await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn continuous_move(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.continuous_move(pan, tilt, zoom).await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.continuous_move(pan, tilt, zoom).await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn move_absolute(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.absolute_move(pan, tilt, zoom).await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.absolute_move(pan, tilt, zoom).await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn get_ai_tracking_region_async(&self, id: &str) -> Option<AiTrackingRegion> {
        let states = self.ai_states.read().await;
        states.get(id).and_then(|s| s.region.clone())
    }

    // ⚠️ 仅用于非 async 上下文（如 main.rs 的同步块），不要在 async 函数中使用
    pub fn get_ai_tracking_region_sync(&self, id: &str) -> Option<AiTrackingRegion> {
        let states = self.ai_states.blocking_read();
        states.get(id).and_then(|s| s.region.clone())
    }

    pub async fn stop(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.stop().await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.stop().await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn goto_preset(&self, id: &str, token: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.goto_preset(token).await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] PTZ操作失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.goto_preset(token).await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }

    pub async fn get_presets(&self, id: &str) -> Result<Vec<PresetInfo>, String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.get_presets().await.map_err(|e| format!("{}", e))
    }

    pub async fn set_preset(&self, id: &str, name: &str) -> Result<String, String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.set_preset(name).await.map_err(|e| format!("{}", e))
    }

    pub async fn remove_preset(&self, id: &str, token: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.remove_preset(token).await.map_err(|e| format!("{}", e))
    }

    pub async fn discover(&self, timeout_secs: u64) -> Vec<DiscoveredOnvifDevice> {
        crate::ptz::discovery::discover_onvif_lan(timeout_secs).await
    }

    pub async fn check_ptz_capability(&self, id: &str) -> Result<bool, OnvifError> {
        let mut map = self.devices.write().await;
        if let Some(cam) = map.get_mut(id) {
            let res = cam.detect_ptz_capability().await;
            return Ok(res);
        }
        Err(OnvifError::DeviceNotFound)
    }

    pub async fn get_rtsp_url(&self, id: &str) -> Option<String> {
        let cache = self.rtsp_cache.read().await;
        cache.get(id).cloned()
    }

    pub async fn set_rtsp_url(&self, id: &str, url: String) -> Result<(), String> {
        let mut cache = self.rtsp_cache.write().await;
        cache.insert(id.to_string(), url);
        Ok(())
    }

    pub async fn set_ptz_speed(&self, id: &str, speed: f64) -> Result<(), String> {
        let mut map = self.devices.write().await;
        if let Some(cam) = map.get_mut(id) {
            cam.set_ptz_speed(speed);
            Ok(())
        } else {
            Err("设备未注册".to_string())
        }
    }

    pub async fn set_invert_tilt(&self, id: &str, invert: bool) -> Result<(), String> {
        let mut map = self.devices.write().await;
        if let Some(cam) = map.get_mut(id) {
            cam.set_invert_tilt(invert);
            Ok(())
        } else {
            Err("设备未注册".to_string())
        }
    }

    pub async fn set_ptz_ranges(&self, id: &str, pan_min: f64, pan_max: f64, tilt_min: f64, tilt_max: f64, zoom_min: f64, zoom_max: f64, pan_tilt_space_uri: Option<String>, zoom_space_uri: Option<String>) -> Result<(), String> {
        let mut map = self.devices.write().await;
        if let Some(cam) = map.get_mut(id) {
            cam.set_ptz_ranges(pan_min, pan_max, tilt_min, tilt_max, zoom_min, zoom_max, pan_tilt_space_uri, zoom_space_uri);
            Ok(())
        } else {
            Err("设备未注册".to_string())
        }
    }

    pub async fn get_current_position(&self, id: &str) -> Result<PositionInfo, String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.get_current_position().await.map_err(|e| format!("{}", e))
    }

    pub async fn start_cruise(&self, id: &str, cruise_name: &str, cruise_path: &[String]) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.start_cruise(cruise_name, cruise_path).await.map_err(|e| format!("{}", e))
    }

    pub async fn stop_cruise(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.stop_cruise().await.map_err(|e| format!("{}", e))
    }

    pub async fn start_ai_tracking(&self, id: &str, target_type: &str) -> Result<(), String> {
        self.update_ai_state(id, |state| {
            state.tracking_enabled = true;
            state.target_type = target_type.to_string();
        }).await;

        let state = self.get_or_create_ai_state(id).await;
        if let Some(region) = state.region {
            let (cx, cy) = region.center_normalized();
            log::info!(
                "[PtzDeviceManager] [{}] 🎯 AI跟踪启用，移动到区域中心: pan={}, tilt={}",
                id, cx, cy
            );
            let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
            if let Err(e) = cam.absolute_move(cx, cy, 1.0).await {
                log::warn!(
                    "[PtzDeviceManager] [{}] 初始移动到区域中心失败: {}，继续启用跟踪",
                    id, e
                );
            }
        } else {
            log::info!(
                "[PtzDeviceManager] [{}] 🎯 AI跟踪已启用（无区域限制，全屏跟踪）",
                id
            );
        }

        Ok(())
    }

    pub async fn stop_ai_tracking(&self, id: &str) -> Result<(), String> {
        self.update_ai_state(id, |state| {
            state.tracking_enabled = false;
        }).await;

        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.stop().await.map_err(|e| format!("{}", e))?;
        log::info!("[PtzDeviceManager] [{}] 🛑 AI跟踪已停止", id);
        Ok(())
    }

    pub async fn set_ai_tracking_region(&self, id: &str, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
        let region = AiTrackingRegion { x, y, width, height };
        self.update_ai_state(id, |state| {
            state.region = Some(region);
        }).await;
        log::info!(
            "[PtzDeviceManager] [{}] 🎯 AI跟踪区域已设置: x={}, y={}, w={}, h={}",
            id, x, y, width, height
        );
        Ok(())
    }

    pub async fn update_ai_target(&self, id: &str, target_type: &str) -> Result<(), String> {
        self.update_ai_state(id, |state| {
            state.target_type = target_type.to_string();
        }).await;
        log::info!(
            "[PtzDeviceManager] [{}] 🎯 AI跟踪目标类型已更新: {}",
            id, target_type
        );
        Ok(())
    }

    pub async fn get_ai_state(&self, id: &str) -> Option<AiDeviceState> {
        let states = self.ai_states.read().await;
        states.get(id).cloned()
    }

    pub async fn start_focus(&self, id: &str, speed: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.start_focus(speed).await.map_err(|e| format!("{}", e))
    }

    pub async fn stop_focus(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.stop_focus().await.map_err(|e| format!("{}", e))
    }

    pub async fn set_auto_focus(&self, id: &str, auto_mode: bool) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.set_auto_focus(auto_mode).await.map_err(|e| format!("{}", e))
    }

    pub async fn goto_home_position(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        match cam.goto_home_position().await {
            Ok(_) => Ok(()),
            Err(OnvifError::NoProfile) => {
                log::info!("[{}] GotoHomePosition失败: ProfileToken无效，尝试重新检测", id);
                if let Some(mut map) = self.get_mut(id).await {
                    if let Some(cam_mut) = map.get_mut(id) {
                        if cam_mut.detect_and_set_profile_token().await.is_ok() {
                            log::info!("[{}] ProfileToken重新检测成功: {}", id, cam_mut.profile_token());
                            return cam_mut.goto_home_position().await.map_err(|e| format!("{}", e));
                        }
                    }
                    Err("ProfileToken检测失败".to_string())
                } else {
                    Err("设备未注册".to_string())
                }
            }
            Err(e) => Err(format!("{}", e)),
        }
    }
}

fn reqwest_get(_url: &str) -> Option<String> {
    None
}

impl PtzDeviceManager {
    fn extract_profile_token_for_ptz(xml_content: &str) -> Option<String> {
        if let Ok(doc) = roxmltree::Document::parse(xml_content) {
            for node in doc.descendants().filter(|n| n.tag_name().name() == "Profile") {
                for child in node.children() {
                    if child.tag_name().name() == "token" {
                        return Some(child.text().unwrap_or_default().to_string());
                    }
                }
            }
        }
        None
    }

    pub fn parse_xaddr_from_xml(xml_content: &str, service_type: &str) -> Option<String> {
        if let Ok(doc) = roxmltree::Document::parse(xml_content) {
            for node in doc.descendants().filter(|n| n.tag_name().name() == "XAddr") {
                if let Some(parent) = node.parent() {
                    for child in parent.children() {
                        if child.tag_name().name() == "Type" {
                            if let Some(typ) = child.text() {
                                if typ.contains(service_type) {
                                    return node.text().map(|s| s.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }
}
