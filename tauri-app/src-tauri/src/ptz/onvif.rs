use reqwest::Client;
use std::sync::Arc;
use std::time::Duration;

pub mod types;
pub mod utils;
pub mod ptz_ops;
pub mod stream;
pub mod imaging;
pub mod device;

pub use types::*;
pub use utils::*;

#[derive(Clone)]
pub struct OnvifCamera {
    pub id: String,
    ip: String,
    port: u16,
    username: String,
    password: String,
    profile_token: String,
    auth_mode: AuthMode,
    client: Arc<Client>,
    ptz_service_url: Option<String>,
    media_service_url: Option<String>,
    has_ptz: Option<bool>,
    onvif_port: Option<u16>,
    onvif_path: Option<String>,
    cached_position: std::sync::Arc<std::sync::Mutex<PtzPosition>>,
    ptz_speed: f64,
    invert_tilt: bool,
    invert_pan: bool,
    ptz_ranges: PtzRanges,
    imaging_service_url: Option<String>,
    video_source_token: Option<String>,
    ai_tracking_region: Option<AiTrackingRegion>,
    ai_tracking_enabled: bool,
    ai_target_type: String,
    hfov: f64,
    vfov: f64,
}

impl OnvifCamera {
    pub fn new(
        id: &str,
        ip: &str,
        port: u16,
        username: &str,
        password: &str,
        profile_token: &str,
    ) -> Self {
        Self {
            id: id.into(),
            ip: ip.into(),
            port,
            username: username.into(),
            password: password.into(),
            profile_token: profile_token.into(),
            auth_mode: AuthMode::default(),
            client: Arc::new(Client::builder()
                .timeout(std::time::Duration::from_secs(3))
                .connect_timeout(std::time::Duration::from_secs(2))
                .user_agent("onvif-client/1.0")
                .build()
                .expect("Failed to create HTTP client")),
            ptz_service_url: None,
            media_service_url: None,
            has_ptz: None,
            onvif_port: None,
            onvif_path: None,
            cached_position: std::sync::Arc::new(std::sync::Mutex::new(PtzPosition { pan: 0.0, tilt: 0.0, zoom: 1.0 })),
            ptz_speed: 0.5,
            invert_tilt: false,
            invert_pan: false,
            ptz_ranges: PtzRanges::default(),
            imaging_service_url: None,
            video_source_token: None,
            ai_tracking_region: None,
            ai_tracking_enabled: false,
            ai_target_type: "person".to_string(),
            hfov: 60.0,
            vfov: 34.0,
        }
    }

    pub fn ip(&self) -> &str {
        &self.ip
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    pub fn profile_token(&self) -> &str {
        &self.profile_token
    }

    pub fn hfov(&self) -> f64 {
        self.hfov
    }

    pub fn vfov(&self) -> f64 {
        self.vfov
    }

    pub fn set_fov(&mut self, h: f64, v: f64) {
        self.hfov = h.clamp(10.0, 180.0);
        self.vfov = v.clamp(10.0, 180.0);
        log::info!("[{}] FOV已更新: hfov={:.1}°, vfov={:.1}°", self.id, self.hfov, self.vfov);
    }

    pub fn cached_position_lock(&self) -> std::sync::MutexGuard<'_, PtzPosition> {
        self.cached_position.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn normalize_rtsp_uri(&self, uri: &str) -> String {
        let mut result = uri.to_string();

        if result.starts_with("rtsp://") {
            let parts: Vec<&str> = result.split('/').collect();
            if parts.len() >= 3 {
                let host_part = parts[2];
                let host_without_auth = if host_part.contains('@') {
                    host_part.split('@').nth(1).unwrap_or(host_part)
                } else {
                    host_part
                };
                if !host_without_auth.contains(':') && !host_without_auth.is_empty() {
                    result = result.replace(
                        &format!("rtsp://{}/", host_part),
                        &format!("rtsp://{}:554/", host_part),
                    );
                }
            }
        }

        result = result.replace("rtsp://0.0.0.0:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://0.0.0.0/", &format!("rtsp://{}/", self.ip));
        result = result.replace("rtsp://localhost:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://localhost/", &format!("rtsp://{}/", self.ip));
        result = result.replace("rtsp://127.0.0.1:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://127.0.0.1/", &format!("rtsp://{}/", self.ip));
        result = result.replace("rtsp://[::1]:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://[::1]/", &format!("rtsp://{}/", self.ip));

        result
    }

    pub async fn detect_ptz_capability(&mut self) -> bool {
        if let Some(cached) = self.has_ptz {
            return cached;
        }

        if let Err(e) = self.get_ptz_service_url().await {
            log::info!("[{}] 获取 PTZ 服务地址失败: {}, 标记为非云台设备", self.id, e);
            self.has_ptz = Some(false);
            return false;
        }

        let ptz_url = match &self.ptz_service_url {
            Some(url) => url.clone(),
            None => {
                let default_url = format!("http://{}:{}/onvif/ptz_service", self.ip, self.port);
                log::debug!(
                    "[{}] 未找到 PTZ 服务地址，尝试标准路径: {}",
                    self.id,
                    default_url
                );
                default_url
            }
        };

        let has_ptz = match self.test_ptz_service(&ptz_url).await {
            Ok(true) => {
                log::info!("[{}] ✅ PTZ 服务可用，确认为云台摄像机", self.id);
                self.ptz_service_url = Some(ptz_url);
                true
            }
            Ok(false) => {
                log::info!("[{}] ❌ PTZ 服务不可用，非云台摄像机", self.id);
                self.ptz_service_url = None;
                false
            }
            Err(e) => {
                log::warn!("[{}] ⚠️ PTZ 服务检测失败: {}，假定为非云台设备", self.id, e);
                false
            }
        };

        self.has_ptz = Some(has_ptz);
        has_ptz
    }

    pub fn has_ptz_capability(&self) -> Option<bool> {
        self.has_ptz
    }

    pub fn ptz_service_url(&self) -> Option<&String> {
        self.ptz_service_url.as_ref()
    }

    pub fn set_ptz_service_url(&mut self, url: String) {
        self.ptz_service_url = Some(url);
        self.has_ptz = Some(true);
    }

    pub fn set_ptz_speed(&mut self, speed: f64) {
        self.ptz_speed = speed.clamp(0.1, 2.0);
        log::info!("[{}] PTZ 速度已设置为 {}", self.id, self.ptz_speed);
    }

    pub fn get_ptz_speed(&self) -> f64 {
        self.ptz_speed
    }

    pub fn get_ptz_ranges(&self) -> &PtzRanges {
        &self.ptz_ranges
    }

    pub fn get_ai_tracking_region(&self) -> Option<AiTrackingRegion> {
        self.ai_tracking_region.clone()
    }

    pub fn is_ai_tracking_enabled(&self) -> bool {
        self.ai_tracking_enabled
    }

    pub fn get_ai_target_type(&self) -> &str {
        &self.ai_target_type
    }

    pub fn set_invert_tilt(&mut self, invert: bool) {
        self.invert_tilt = invert;
        log::info!("[{}] Tilt 方向反转已设置为 {}", self.id, self.invert_tilt);
    }

    pub fn set_invert_pan(&mut self, invert: bool) {
        self.invert_pan = invert;
        log::info!("[{}] Pan 方向反转已设置为 {}", self.id, self.invert_pan);
    }

    pub fn set_ptz_ranges(&mut self, pan_min: f64, pan_max: f64, tilt_min: f64, tilt_max: f64, zoom_min: f64, zoom_max: f64, pan_tilt_space_uri: Option<String>, zoom_space_uri: Option<String>) {
        self.ptz_ranges = PtzRanges {
            pan_min,
            pan_max,
            tilt_min,
            tilt_max,
            zoom_min,
            zoom_max,
            pan_tilt_space_uri: pan_tilt_space_uri.unwrap_or_else(|| self.ptz_ranges.pan_tilt_space_uri.clone()),
            zoom_space_uri: zoom_space_uri.unwrap_or_else(|| self.ptz_ranges.zoom_space_uri.clone()),
        };
        log::info!("[{}] PTZ 坐标系范围已手动设置: pan=[{}, {}], tilt=[{}, {}], zoom=[{}, {}], pan_tilt_uri={}, zoom_uri={}",
            self.id, pan_min, pan_max, tilt_min, tilt_max, zoom_min, zoom_max,
            self.ptz_ranges.pan_tilt_space_uri, self.ptz_ranges.zoom_space_uri);
    }

    pub fn get_invert_tilt(&self) -> bool {
        self.invert_tilt
    }

    pub fn get_invert_pan(&self) -> bool {
        self.invert_pan
    }

    fn apply_tilt_inversion(&self, tilt: f64) -> f64 {
        if self.invert_tilt {
            -tilt
        } else {
            tilt
        }
    }

    fn apply_pan_inversion(&self, pan: f64) -> f64 {
        if self.invert_pan {
            -pan
        } else {
            pan
        }
    }

    pub fn set_imaging_url(&mut self, url: Option<String>) {
        self.imaging_service_url = url;
    }

    pub fn set_video_source_token(&mut self, token: Option<String>) {
        self.video_source_token = token;
    }
}
