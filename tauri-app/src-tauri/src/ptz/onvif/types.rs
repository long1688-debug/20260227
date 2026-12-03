use base64::Engine;

#[derive(Debug, thiserror::Error)]
pub enum OnvifError {
    #[error("HTTP请求失败: {0}")]
    Request(#[from] reqwest::Error),
    #[error("设备返回错误: HTTP {status} - {body}")]
    DeviceResponse { status: u16, body: String },
    #[error("设备未注册")]
    DeviceNotFound,
    #[error("ProfileToken无效，请重新检测")]
    NoProfile,
    #[error("解析错误: {0}")]
    ParseError(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamUri {
    pub uri: String,
    pub protocol: String,
    pub timeout: String,
    pub media_urls: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeviceInfo {
    pub manufacturer: String,
    pub model: String,
    pub firmware_version: String,
    pub serial_number: String,
    pub hardware_id: String,
}

#[derive(Clone, Debug)]
pub struct PtzRanges {
    pub pan_min: f64,
    pub pan_max: f64,
    pub tilt_min: f64,
    pub tilt_max: f64,
    pub zoom_min: f64,
    pub zoom_max: f64,
    pub pan_tilt_space_uri: String,
    pub zoom_space_uri: String,
}

impl Default for PtzRanges {
    fn default() -> Self {
        Self {
            pan_min: -1.0,
            pan_max: 1.0,
            tilt_min: -1.0,
            tilt_max: 1.0,
            zoom_min: 1.0,
            zoom_max: 10.0,
            pan_tilt_space_uri: "http://www.onvif.org/ver10/tptz/PanTiltSpaces/PositionGenericSpace".to_string(),
            zoom_space_uri: "http://www.onvif.org/ver10/tptz/ZoomSpaces/PositionGenericSpace".to_string(),
        }
    }
}

impl PtzRanges {
    pub fn map_pan(&self, pan: f64) -> f64 {
        let normalized = (pan + 1.0) / 2.0;
        self.pan_min + normalized * (self.pan_max - self.pan_min)
    }

    pub fn map_tilt(&self, tilt: f64) -> f64 {
        let normalized = (tilt + 1.0) / 2.0;
        self.tilt_min + normalized * (self.tilt_max - self.tilt_min)
    }

    pub fn is_zoom_normalized(&self) -> bool {
        self.zoom_max <= 1.0 && self.zoom_min >= 0.0
    }

    pub fn map_zoom(&self, zoom: f64) -> f64 {
        zoom.clamp(self.zoom_min, self.zoom_max)
    }

    pub fn unmap_zoom(&self, device_zoom: f64) -> f64 {
        if self.is_zoom_normalized() {
            let z = device_zoom.clamp(0.0, 1.0);
            let max_user = if self.zoom_max > 1.0 { self.zoom_max } else { 10.0 };
            1.0 + z * (max_user - 1.0)
        } else {
            device_zoom
        }
    }

    pub fn is_zoom_range_default(&self) -> bool {
        self.zoom_min == 1.0 && self.zoom_max == 10.0
    }

    pub fn get_zoom_velocity_space(&self) -> String {
        let uri = &self.zoom_space_uri;
        if uri.contains("PositionGenericSpace") {
            uri.replace("PositionGenericSpace", "VelocityGenericSpace")
        } else if uri.contains("PositionGeneric1XSpace") {
            uri.replace("PositionGeneric1XSpace", "VelocityGeneric1XSpace")
        } else if uri.contains("PositionDeviceSpace") {
            uri.replace("PositionDeviceSpace", "VelocityDeviceSpace")
        } else {
            "http://www.onvif.org/ver10/tptz/ZoomSpaces/VelocityGenericSpace".to_string()
        }
    }
}

#[derive(Clone, Debug)]
pub struct PtzPosition {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone)]
pub enum AuthMode {
    None,
    Basic,
    PreferDigest,
    WsText,
}

impl Default for AuthMode {
    fn default() -> Self {
        AuthMode::PreferDigest
    }
}

#[derive(Debug, Clone)]
pub struct PresetInfo {
    pub token: String,
    pub name: String,
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone)]
pub struct PositionInfo {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone)]
pub struct AiTrackingRegion {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl AiTrackingRegion {
    pub fn contains(&self, cx: f32, cy: f32) -> bool {
        let min_x = self.x / 100.0;
        let max_x = (self.x + self.width) / 100.0;
        let min_y = self.y / 100.0;
        let max_y = (self.y + self.height) / 100.0;
        let cx_f64 = cx as f64;
        let cy_f64 = cy as f64;
        cx_f64 >= min_x && cx_f64 <= max_x && cy_f64 >= min_y && cy_f64 <= max_y
    }

    pub fn center_normalized(&self) -> (f64, f64) {
        let cx = (self.x + self.width / 2.0) / 100.0;
        let cy = (self.y + self.height / 2.0) / 100.0;
        (cx, cy)
    }
}
