use base64::Engine;
use reqwest::Client;
use roxmltree::Document;
use sha1::Digest;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use thiserror::Error;

/// XML 转义函数 - 防止用户名/密码中的特殊字符破坏 SOAP 请求
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// 🎯 修正 URL 中的端口号（设备可能返回 RTSP 端口 554，需要替换为正确的 ONVIF 端口）
fn fix_url_port(url: &str, correct_port: u16) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        if let Some(slash_pos) = rest.find('/') {
            let host_port = &rest[..slash_pos];
            let path = &rest[slash_pos..];
            if let Some(colon_pos) = host_port.rfind(':') {
                let host = &host_port[..colon_pos];
                return format!("http://{}:{}{}", host, correct_port, path);
            }
            return format!("http://{}:{}{}", host_port, correct_port, path);
        }
    }
    url.to_string()
}

/// 🎯 修正 PTZ URL 中的端口：如果端口是 RTSP 端口（554/8554），替换为 2000
fn fix_ptz_url_port(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("http://") {
        if let Some(slash_pos) = rest.find('/') {
            let host_port = &rest[..slash_pos];
            let path = &rest[slash_pos..];
            if let Some(colon_pos) = host_port.rfind(':') {
                let host = &host_port[..colon_pos];
                let port_str = &host_port[colon_pos + 1..];
                if let Ok(port) = port_str.parse::<u16>() {
                    if port == 554 || port == 8554 {
                        return format!("http://{}:2000{}", host, path);
                    }
                }
                return format!("http://{}:{}{}", host, port_str, path);
            }
            return format!("http://{}:2000{}", host_port, path);
        }
    }
    url.to_string()
}

/// 🎯 生成 ONVIF WS-Security PasswordDigest
/// ONVIF规范: digest = Base64(SHA1(nonce_raw_bytes + created + password))
/// 注意: nonce 参与SHA1计算时必须使用原始字节，而非Base64编码后的字符串
struct OnvifAuthTokens {
    nonce_base64: String, // Base64编码的nonce（用于SOAP请求）
    created: String,      // ISO 8601时间戳
    digest: String,       // Base64编码的SHA1摘要
}

fn generate_onvif_auth_tokens(password: &str) -> OnvifAuthTokens {
    let engine = base64::engine::general_purpose::STANDARD;

    // 1. 生成16字节随机nonce
    let nonce_raw: [u8; 16] = rand::random();
    let nonce_base64 = engine.encode(nonce_raw);

    // 2. 生成UTC时间戳
    let created = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S.000Z")
        .to_string();

    // 3. 计算digest = Base64(SHA1(nonce_raw + created + password))
    // 🎯 关键: nonce必须使用原始字节，不是Base64字符串
    let mut hasher = sha1::Sha1::new();
    sha1::Digest::update(&mut hasher, &nonce_raw); // 原始字节!
    sha1::Digest::update(&mut hasher, created.as_bytes());
    sha1::Digest::update(&mut hasher, password.as_bytes());
    let result = sha1::Digest::finalize(hasher);
    let digest = engine.encode(result);

    OnvifAuthTokens {
        nonce_base64,
        created,
        digest,
    }
}

/// ONVIF 认证模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    /// 无认证 + WS-Security Digest（覆盖99%设备）
    PreferDigest,
}

impl Default for AuthMode {
    fn default() -> Self {
        AuthMode::PreferDigest
    }
}

#[derive(Debug, Error)]
pub enum OnvifError {
    #[error("HTTP请求失败: {0}")]
    Request(#[from] reqwest::Error),
    #[error("设备返回错误: HTTP {status} - {body}")]
    DeviceResponse { status: u16, body: String },
    #[error("设备未注册")]
    DeviceNotFound,
    #[error("ProfileToken无效，请重新检测")]
    NoProfile,
}

/// ONVIF 流 URI 信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamUri {
    /// 主码流 RTSP 地址
    pub uri: String,
    /// 协议类型
    pub protocol: String,
    /// 超时
    pub timeout: String,
    /// 所有码流地址（主码流+子码流，逗号分隔）
    pub media_urls: String,
}

/// 🎯 ONVIF 设备信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeviceInfo {
    pub manufacturer: String,
    pub model: String,
    pub firmware_version: String,
    pub serial_number: String,
    pub hardware_id: String,
}

/// PTZ 坐标系范围
/// 不同设备可能使用不同的坐标范围，需要通过 GetPTZConfigurationOptions 获取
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

#[derive(Clone)]
pub struct PtzPosition {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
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
    /// 将标准坐标 [-1, 1] 映射到设备实际坐标范围
    pub fn map_pan(&self, pan: f64) -> f64 {
        let normalized = (pan + 1.0) / 2.0;
        self.pan_min + normalized * (self.pan_max - self.pan_min)
    }

    pub fn map_tilt(&self, tilt: f64) -> f64 {
        let normalized = (tilt + 1.0) / 2.0;
        self.tilt_min + normalized * (self.tilt_max - self.tilt_min)
    }

    /// 判断变焦是否为归一化空间（[0, 1]）
    /// 部分 ONVIF 设备使用归一化变焦，部分使用实际倍数（如 [1, 10]）
    pub fn is_zoom_normalized(&self) -> bool {
        self.zoom_max <= 1.0 && self.zoom_min >= 0.0
    }

    /// 将用户传入的变焦值映射到设备坐标空间
    /// 前端的 zoom 值范围取决于 ptz_get_device_info 返回的设备 zoom 范围：
    ///   - 如果设备报 [0, 1]，前端在 [0, 1] 范围内计算 zoom
    ///   - 如果设备报 [1, 10]，前端在 [1, 10] 范围内计算 zoom
    /// 因此，这里的 zoom 值应该已经在设备坐标空间中，只需 clamp 即可
    pub fn map_zoom(&self, zoom: f64) -> f64 {
        // 直接限制到设备的 zoom 范围
        zoom.clamp(self.zoom_min, self.zoom_max)
    }

    /// 将设备坐标空间的 zoom 值转换回用户空间倍数
    pub fn unmap_zoom(&self, device_zoom: f64) -> f64 {
        if self.is_zoom_normalized() {
            // 设备 [0, 1] → 用户倍数 [1, ?]
            // device_zoom=0 → 用户 1.0x
            // device_zoom=1 → 用户 zoom_max_x
            let z = device_zoom.clamp(0.0, 1.0);
            // 使用 zoom_max 作为用户的最大倍数（如果已被用户空间值覆盖）
            let max_user = if self.zoom_max > 1.0 { self.zoom_max } else { 10.0 };
            1.0 + z * (max_user - 1.0)
        } else {
            device_zoom
        }
    }

    /// 检查是否仍在使用默认的 zoom 范围（未被 GetPTZConfigurationOptions 更新）
    pub fn is_zoom_range_default(&self) -> bool {
        self.zoom_min == 1.0 && self.zoom_max == 10.0
    }

    /// 获取速度空间 URI（从位置空间 URI 派生，兼容不同 URI 格式）
    pub fn get_zoom_velocity_space(&self) -> String {
        // 尝试多种替换方式
        let uri = &self.zoom_space_uri;
        if uri.contains("PositionGenericSpace") {
            uri.replace("PositionGenericSpace", "VelocityGenericSpace")
        } else if uri.contains("PositionGeneric1XSpace") {
            uri.replace("PositionGeneric1XSpace", "VelocityGeneric1XSpace")
        } else if uri.contains("PositionDeviceSpace") {
            uri.replace("PositionDeviceSpace", "VelocityDeviceSpace")
        } else {
            // 无法识别的格式，使用默认
            "http://www.onvif.org/ver10/tptz/ZoomSpaces/VelocityGenericSpace".to_string()
        }
    }
}

/// 从位置空间 URI 派生速度空间 URI
/// 兼容多种 ONVIF 空间 URI 格式
pub fn derive_velocity_space_uri(position_uri: &str) -> String {
    if position_uri.contains("PositionGenericSpace") {
        position_uri.replace("PositionGenericSpace", "VelocityGenericSpace")
    } else if position_uri.contains("PositionGeneric1XSpace") {
        position_uri.replace("PositionGeneric1XSpace", "VelocityGeneric1XSpace")
    } else if position_uri.contains("PositionDeviceSpace") {
        position_uri.replace("PositionDeviceSpace", "VelocityDeviceSpace")
    } else if position_uri.contains("Position") {
        position_uri.replace("Position", "Velocity")
    } else {
        // 无法识别的格式，使用默认 PanTilt 速度空间
        "http://www.onvif.org/ver10/tptz/PanTiltSpaces/VelocityGenericSpace".to_string()
    }
}

/// ONVIF 云台摄像机
/// AI 跟踪区域（归一化百分比坐标）
#[derive(Debug, Clone, Copy)]
pub struct AiTrackingRegion {
    pub x: f64,      // 左上角 x 坐标 [0, 100]
    pub y: f64,      // 左上角 y 坐标 [0, 100]
    pub width: f64,  // 区域宽度 [0, 100]
    pub height: f64, // 区域高度 [0, 100]
}

impl AiTrackingRegion {
    /// 检查目标中心是否在区域内
    pub fn contains(&self, cx: f32, cy: f32) -> bool {
        let min_x = self.x / 100.0;
        let max_x = (self.x + self.width) / 100.0;
        let min_y = self.y / 100.0;
        let max_y = (self.y + self.height) / 100.0;
        let cx_f64 = cx as f64;
        let cy_f64 = cy as f64;
        cx_f64 >= min_x && cx_f64 <= max_x && cy_f64 >= min_y && cy_f64 <= max_y
    }

    /// 计算区域内中心点（归一化坐标）
    pub fn center_normalized(&self) -> (f64, f64) {
        let cx = (self.x + self.width / 2.0) / 100.0;
        let cy = (self.y + self.height / 2.0) / 100.0;
        (cx, cy)
    }
}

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
    /// PTZ 服务地址（运行时检测，None表示未检测到PTZ服务）
    ptz_service_url: Option<String>,
    /// Media 服务地址（运行时检测，用于 GetProfiles）
    media_service_url: Option<String>,
    /// PTZ 能力标记（运行时检测缓存）
    has_ptz: Option<bool>,
    /// 🎯 用户自定义 ONVIF 配置
    onvif_port: Option<u16>,
    onvif_path: Option<String>,
    /// 🎯 位置缓存（部分设备 GetStatus 不可靠，本地维护位置）
    cached_position: std::sync::Arc<std::sync::Mutex<PtzPosition>>,
    /// 🎯 云台速度配置 (默认 0.5)
    ptz_speed: f64,
    /// 🎯 Tilt 方向反转配置 (默认 false，即 Tilt+1=向上)
    /// 部分设备使用相反的坐标系（Tilt+1=向下），需要开启此选项
    invert_tilt: bool,
    /// 🎯 Pan 方向反转配置 (默认 false，即 Pan+1=向右)
    /// 部分设备使用相反的坐标系（Pan+1=向左），需要开启此选项
    invert_pan: bool,
    /// 🎯 PTZ 坐标系范围（通过 GetPTZConfigurationOptions 获取）
    ptz_ranges: PtzRanges,
    /// 🎯 Imaging 服务地址（运行时检测，用于聚焦控制）
    imaging_service_url: Option<String>,
    /// 🎯 视频源 token（用于聚焦控制）
    video_source_token: Option<String>,
    /// 🎯 AI 跟踪区域（应用层模式使用）
    ai_tracking_region: Option<AiTrackingRegion>,
    /// 🎯 AI 跟踪启用状态
    ai_tracking_enabled: bool,
    /// 🎯 AI 跟踪目标类型
    ai_target_type: String,
    /// 🎯 镜头视场角 - 水平最大FOV（度），用于点击画面定位计算
    hfov: f64,
    /// 🎯 镜头视场角 - 垂直最大FOV（度），用于点击画面定位计算
    vfov: f64,
}

impl OnvifCamera {
    /// 创建新的 ONVIF 摄像机实例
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
            // 🎯 默认FOV参数（16:9摄像机典型广角端FOV，实际值通过ONVIF探测或校准获得）
            hfov: 60.0,
            vfov: 34.0,
        }
    }

    /// 获取 IP 地址
    pub fn ip(&self) -> &str {
        &self.ip
    }

    /// 获取端口
    pub fn port(&self) -> u16 {
        self.port
    }

    /// 获取用户名
    pub fn username(&self) -> &str {
        &self.username
    }

    /// 获取密码
    pub fn password(&self) -> &str {
        &self.password
    }

    /// 获取 Profile Token
    pub fn profile_token(&self) -> &str {
        &self.profile_token
    }

    /// 获取水平视场角
    pub fn hfov(&self) -> f64 {
        self.hfov
    }
    /// 获取垂直视场角
    pub fn vfov(&self) -> f64 {
        self.vfov
    }
    /// 设置视场角（用于校准或ONVIF探测后更新）
    pub fn set_fov(&mut self, h: f64, v: f64) {
        self.hfov = h.clamp(10.0, 180.0);
        self.vfov = v.clamp(10.0, 180.0);
        log::info!("[{}] FOV已更新: hfov={:.1}°, vfov={:.1}°", self.id, self.hfov, self.vfov);
    }

    /// 获取位置缓存的锁（供外部读取/修改缓存位置）
    pub fn cached_position_lock(&self) -> std::sync::MutexGuard<'_, PtzPosition> {
        self.cached_position.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 🎯 规范化 RTSP URI
    /// - 补全缺失的端口（默认 554）
    /// - 替换 0.0.0.0 或 localhost 为设备实际 IP
    /// - 注意：不自动添加认证信息，保持原始URI格式
    pub fn normalize_rtsp_uri(&self, uri: &str) -> String {
        let mut result = uri.to_string();

        // 补全缺失的端口
        if result.starts_with("rtsp://") {
            let parts: Vec<&str> = result.split('/').collect();
            if parts.len() >= 3 {
                let host_part = parts[2];
                // 检查是否包含认证信息和端口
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

        // 替换 0.0.0.0 / localhost / 127.0.0.1 / [::1] 为设备实际 IP
        result = result.replace("rtsp://0.0.0.0:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://0.0.0.0/", &format!("rtsp://{}/", self.ip));
        result = result.replace("rtsp://localhost:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://localhost/", &format!("rtsp://{}/", self.ip));
        result = result.replace("rtsp://127.0.0.1:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://127.0.0.1/", &format!("rtsp://{}/", self.ip));
        result = result.replace("rtsp://[::1]:", &format!("rtsp://{}:", self.ip));
        result = result.replace("rtsp://[::1]/", &format!("rtsp://{}/", self.ip));

        // 不自动添加认证信息，保持原始URI格式
        // 认证信息应由调用方根据需要自行添加

        result
    }

    /// 检测设备是否支持 PTZ 功能
    /// 通过向 PTZ service 发送简单请求（GetServiceCapabilities）来验证
    /// 同时缓存结果到 has_ptz 字段
    pub async fn detect_ptz_capability(&mut self) -> bool {
        // 如果已经检测过，直接返回缓存结果
        if let Some(cached) = self.has_ptz {
            return cached;
        }

        // 首先尝试获取 PTZ service URL
        if let Err(e) = self.get_ptz_service_url().await {
            log::info!("[{}] 获取 PTZ 服务地址失败: {}, 标记为非云台设备", self.id, e);
            self.has_ptz = Some(false);
            return false;
        }

        let ptz_url = match &self.ptz_service_url {
            Some(url) => url.clone(),
            None => {
                // 没有找到 PTZ service URL，尝试标准路径
                let default_url = format!("http://{}:{}/onvif/ptz_service", self.ip, self.port);
                log::debug!(
                    "[{}] 未找到 PTZ 服务地址，尝试标准路径: {}",
                    self.id,
                    default_url
                );
                default_url
            }
        };

        // 发送 GetServiceCapabilities 请求验证 PTZ 服务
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

    /// 检查是否已确认有 PTZ 能力（仅返回缓存值，不发起网络请求）
    pub fn has_ptz_capability(&self) -> Option<bool> {
        self.has_ptz
    }

    /// 获取缓存的 PTZ 服务地址
    pub fn ptz_service_url(&self) -> Option<&String> {
        self.ptz_service_url.as_ref()
    }

    /// 设置 PTZ 服务地址（外部检测结果注入，避免重复探测）
    pub fn set_ptz_service_url(&mut self, url: String) {
        self.ptz_service_url = Some(url);
        self.has_ptz = Some(true);
    }

    /// 🎯 自动检测并设置正确的 Profile Token
    /// 通过 GetProfiles 获取设备支持的所有 Profile，优先选择带 PTZConfiguration 的
    /// 这是 PTZ 控制成功的关键——设备可能不支持默认的 "profile_1"
    pub async fn detect_and_set_profile_token(&mut self) -> Result<(), OnvifError> {
        // 如果已经有非默认的 token，跳过检测
        if self.profile_token != "profile_1" && !self.profile_token.is_empty() {
            log::debug!(
                "[{}] Profile Token 已为非默认值: {}，跳过检测",
                self.id,
                self.profile_token
            );
            return Ok(());
        }

        if let Some(token) = self.detect_profile_token().await {
            log::info!(
                "[{}] ✅ 自动检测到 PTZ Profile Token: {} (替换默认的 {})",
                self.id,
                token,
                self.profile_token
            );
            self.profile_token = token;
            return Ok(());
        }

        Err(OnvifError::DeviceResponse {
            status: 404,
            body: "未检测到 Profile Token".to_string(),
        })
    }

    pub async fn detect_profile_token(&self) -> Option<String> {

        let mut media_urls: Vec<String> = Vec::new();

        if let Some(ref url) = self.media_service_url {
            media_urls.push(url.clone());
        }

        let common_paths = [
            "/onvif/Media",
            "/onvif/media_service",
            "/onvif/media",
            "/onvif/device_service",
        ];

        for path in &common_paths {
            let url = format!("http://{}:{}{}", self.ip, self.port, path);
            if !media_urls.contains(&url) {
                media_urls.push(url);
            }
        }

        log::info!("[{}] 📋 Media URL 列表: 共 {} 个URL", self.id, media_urls.len());
        for (i, u) in media_urls.iter().enumerate() {
            log::info!("[{}]   [{}] {}", self.id, i, u);
        }

        let soap_simple = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#;

        let soap_action = "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"";
        let mut last_error = None;

        for media_url in &media_urls {
            log::info!("[{}] 尝试 GetProfiles (Basic Auth): {}", self.id, media_url);
            if let Ok(res) = self
                .client
                .post(media_url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", soap_action)
                .basic_auth(&self.username, Some(&self.password))
                .body(soap_simple.to_string())
                .send()
                .await
            {
                let status = res.status();
                let body = res.text().await.unwrap_or_default();
                if status.is_success() {
                    if let Some(token) = Self::parse_profile_token_for_ptz(&body) {
                        log::info!(
                            "[{}] ✅ 自动检测到 PTZ Profile Token(Basic Auth): {} (替换默认的 {})",
                            self.id,
                            token,
                            self.profile_token
                        );
                        return Some(token);
                    }
                }
                last_error = Some((status.as_u16(), body));

                if status.as_u16() == 401 {
                    let soap_wsse = self.build_get_profiles_soap_wsse_digest();
                    log::info!("[{}] 尝试 GetProfiles (WSSE PasswordDigest): {}", self.id, media_url);
                    if let Ok(wsse_res) = self
                        .client
                        .post(media_url)
                        .header("Content-Type", "application/soap+xml; charset=utf-8")
                        .header("SOAPAction", soap_action)
                        .body(soap_wsse)
                        .send()
                        .await
                    {
                        let wsse_status = wsse_res.status();
                        let wsse_body = wsse_res.text().await.unwrap_or_default();
                        if wsse_status.is_success() {
                            if let Some(token) = Self::parse_profile_token_for_ptz(&wsse_body) {
                                log::info!(
                                    "[{}] ✅ 自动检测到 PTZ Profile Token(WSSE): {}",
                                    self.id,
                                    token
                                );
                                return Some(token);
                            }
                        }
                        last_error = Some((wsse_status.as_u16(), wsse_body));

                        let soap_wsse_text = self.build_get_profiles_soap_wsse_text();
                        log::info!("[{}] 尝试 GetProfiles (WSSE PasswordText): {}", self.id, media_url);
                        if let Ok(wsse_text_res) = self
                            .client
                            .post(media_url)
                            .header("Content-Type", "application/soap+xml; charset=utf-8")
                            .header("SOAPAction", soap_action)
                            .body(soap_wsse_text)
                            .send()
                            .await
                        {
                            let wsse_text_status = wsse_text_res.status();
                            let wsse_text_body = wsse_text_res.text().await.unwrap_or_default();
                            if wsse_text_status.is_success() {
                                if let Some(token) = Self::parse_profile_token_for_ptz(&wsse_text_body) {
                                    log::info!(
                                        "[{}] ✅ 自动检测到 PTZ Profile Token(WSSE-PasswordText): {}",
                                        self.id,
                                        token
                                    );
                                    return Some(token);
                                }
                            }
                            last_error = Some((wsse_text_status.as_u16(), wsse_text_body));
                        }
                    }
                }
            }
        }

        let last_code = last_error.as_ref().map(|(c, _)| *c).unwrap_or(0);
        if last_code == 401 || last_code == 404 || last_code == 405 {
            for media_url in &media_urls {
                log::info!("[{}] 尝试 GetProfiles (无Auth): {}", self.id, media_url);
                if let Ok(res) = self
                    .client
                    .post(media_url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .body(soap_simple.to_string())
                    .send()
                    .await
                {
                    if res.status().is_success() {
                        let body = res.text().await.unwrap_or_default();
                        if let Some(token) = Self::parse_profile_token_for_ptz(&body) {
                            log::info!(
                            "[{}] ✅ 自动检测到 PTZ Profile Token(无Auth): {}",
                            self.id,
                            token
                        );
                            return Some(token);
                        }
                    }
                }
            }
        }

        log::warn!(
            "[{}] ⚠️ 无法自动检测 Profile Token，将使用默认值: {}",
            self.id,
            self.profile_token
        );
        None
    }

    /// 构建 GetProfiles WSSE PasswordDigest SOAP 请求
    fn build_get_profiles_soap_wsse_digest(&self) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let username = xml_escape(&self.username);
        let msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX)
        );
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"
            xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing">
  <s:Header>
    <wsa:MessageID>{}</wsa:MessageID>
    <wsa:To s:mustUnderstand="1">http://www.onvif.org/ver10/media/wsdl</wsa:To>
    <wsa:Action s:mustUnderstand="1">http://www.onvif.org/ver10/media/wsdl/GetProfiles</wsa:Action>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{1}</wsse:Username>
        <wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{2}</wsse:Nonce>
        <wsu:Created>{3}</wsu:Created>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{4}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#,
            msg_id,
            username,
            tokens.nonce_base64,
            tokens.created,
            tokens.digest
        )
    }

    /// 构建 GetProfiles WSSE PasswordText SOAP 请求
    fn build_get_profiles_soap_wsse_text(&self) -> String {
        let username = xml_escape(&self.username);
        let password = xml_escape(&self.password);
        let msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX)
        );
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"
            xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing">
  <s:Header>
    <wsa:MessageID>{}</wsa:MessageID>
    <wsa:To s:mustUnderstand="1">http://www.onvif.org/ver10/media/wsdl</wsa:To>
    <wsa:Action s:mustUnderstand="1">http://www.onvif.org/ver10/media/wsdl/GetProfiles</wsa:Action>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{1}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{2}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#,
            msg_id,
            username,
            password
        )
    }

    /// 从 GetProfiles XML 中提取带 PTZ 能力的 Profile Token
    fn parse_profile_token_for_ptz(xml: &str) -> Option<String> {
        if let Ok(doc) = roxmltree::Document::parse(xml) {
            let mut first_token: Option<String> = None;
            let mut ptz_token: Option<String> = None;

            for node in doc.descendants() {
                if node.has_tag_name("Profiles") || node.has_tag_name("Profile") {
                    if let Some(token) = node.attribute("token") {
                        if !token.is_empty() {
                            if first_token.is_none() {
                                first_token = Some(token.to_string());
                            }

                            let has_ptz = node.descendants().any(|child| {
                                child.has_tag_name("PTZConfiguration")
                                    || child.has_tag_name("tt:PTZConfiguration")
                            });

                            if has_ptz && ptz_token.is_none() {
                                ptz_token = Some(token.to_string());
                            }
                        }
                    }
                }
            }

            return ptz_token.or(first_token);
        }

        // 备用：正则
        if let Ok(re) = regex::Regex::new(r#"token="([^"]+)""#) {
            if let Some(caps) = re.captures(xml) {
                if let Some(m) = caps.get(1) {
                    let token = m.as_str();
                    if !token.is_empty() {
                        return Some(token.to_string());
                    }
                }
            }
        }

        None
    }

    /// 获取 PTZ 服务地址
    /// 先尝试从 GetCapabilities 响应中解析 PTZ service XAddr
    pub async fn get_ptz_service_url(&mut self) -> Result<String, OnvifError> {
        // 如果已经缓存了，直接返回
        if let Some(ref url) = self.ptz_service_url {
            return Ok(url.clone());
        }

        // 🎯 只使用用户配置的端口，不再尝试其他端口
        // 设备注册时已经验证过端口可用性，这里不需要再探测
        let ports_to_try = vec![self.port];

        let device_paths = [
            "/onvif/device_service",
            "/onvif/device",
            "/onvif",
            "/device_service",
            "/onvif10/device_service",
            "/onvif20/device_service",
        ];

        for &port in &ports_to_try {
            log::info!("[{}] 尝试在端口 {} 上获取 PTZ 服务地址", self.id, port);
            for path in &device_paths {
                let url = format!("http://{}:{}{}", self.ip, port, path);

                // 尝试 GetCapabilities 并解析 PTZ service
                match self.try_get_capabilities_and_ptz(&url).await {
                    Ok((media_url, ptz_url)) => {
                        log::info!(
                            "[{}] 获取 PTZ 服务地址成功: {} (端口 {})",
                            self.id,
                            ptz_url,
                            port
                        );

                        // 🎯 验证设备返回的 PTZ 服务地址是否真正可用
                        // 有些设备会返回错误的端口（如8080），但实际PTZ服务在其他端口（如2000）
                        // 优先使用用户配置的端口替换设备返回的端口
                        let verified_ptz_url = if self.verify_ptz_url(&ptz_url).await {
                            ptz_url.clone()
                        } else {
                            log::warn!(
                                "[{}] 设备返回的 PTZ 地址 {} 不可用，尝试用配置端口替换",
                                self.id,
                                ptz_url
                            );
                            // 用用户配置的端口替换PTZ URL中的端口
                            let fixed_url = fix_url_port(&ptz_url, port);
                            if self.verify_ptz_url(&fixed_url).await {
                                fixed_url
                            } else {
                                log::warn!(
                                    "[{}] 修正后的 PTZ 地址 {} 也不可用，继续尝试",
                                    self.id,
                                    fixed_url
                                );
                                continue;
                            }
                        };

                        self.ptz_service_url = Some(verified_ptz_url.clone());
                        self.media_service_url = Some(media_url);
                        return Ok(verified_ptz_url);
                    }
                    Err(e) => {
                        log::debug!(
                            "[{}] 端口 {} 路径 {} 获取 PTZ 服务失败: {}",
                            self.id,
                            port,
                            path,
                            e
                        );
                    }
                }
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 404,
            body: "无法获取 PTZ 服务地址".to_string(),
        })
    }

    /// 尝试 GetCapabilities 并同时解析 Media 和 PTZ 服务地址
    async fn try_get_capabilities_and_ptz(
        &self,
        url: &str,
    ) -> Result<(String, String), OnvifError> {
        let soap = self.build_get_capabilities_soap_no_auth();
        let response = self
            .client
            .post(url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .body(soap)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() || body.is_empty() {
            let error_body = if body.is_empty() {
                format!("GetCapabilities失败，设备返回空响应，HTTP状态码: {}", status.as_u16())
            } else {
                body
            };
            return Err(OnvifError::DeviceResponse {
                status: status.as_u16(),
                body: error_body,
            });
        }

        // 解析 Media URL
        let media_url = self
            .parse_media_service_url(&body)
            .or_else(|| self.parse_media_service_url_fallback(&body))
            .ok_or_else(|| OnvifError::DeviceResponse {
                status: 500,
                body: "无法解析 Media 服务地址".to_string(),
            })?;

        // 解析 PTZ URL - 从 GetCapabilities 响应中查找 PTZ service
        let ptz_url = self
            .parse_ptz_service_url(&body)
            .unwrap_or_else(|| {
                // 降级：根据 Media URL 推断 PTZ URL
                // 先修正 Media URL 中的端口（设备可能返回 RTSP 端口 554）
                let corrected_media_url = fix_ptz_url_port(&media_url);
                // 尝试多种常见的路径映射关系
                let candidates = [
                    ("media_service", "ptz_service"),
                    ("/Media", "/PTZ"),
                    ("/media", "/ptz"),
                    ("/media_service", "/ptz"),
                    ("/media_service", "/PTZ"),
                    ("/Media", "/ptz_service"),
                    ("/media", "/ptz_service"),
                ];
                for (from, to) in &candidates {
                    if corrected_media_url.contains(from) {
                        let candidate = corrected_media_url.replace(from, to);
                        log::debug!("[{}] PTZ URL 降级推断: {} -> {}", self.id, corrected_media_url, candidate);
                        return candidate;
                    }
                }
                // 最终回退：直接用正确端口拼接路径
                format!("http://{}:{}/onvif/ptz_service", self.ip, self.port)
            });

        log::debug!(
            "[{}] GetCapabilities: media={}, ptz={}",
            self.id,
            media_url,
            ptz_url
        );

        Ok((media_url, ptz_url))
    }

    /// 🎯 验证 PTZ 服务地址是否真正可用
    /// 通过发送一个简单的 PTZ SOAP 请求来验证地址的有效性
    async fn verify_ptz_url(&self, ptz_url: &str) -> bool {
        log::info!("[{}] 验证 PTZ 地址: {}", self.id, ptz_url);
        let soap = self.build_get_capabilities_soap_no_auth();

        match self.client.post(ptz_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .body(soap)
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
        {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    log::info!("[{}] ✅ PTZ 地址验证成功: {}", self.id, ptz_url);
                    return true;
                } else {
                    log::warn!("[{}] ❌ PTZ 地址验证失败 (状态码: {}): {}", self.id, status, ptz_url);
                    return false;
                }
            }
            Err(e) => {
                log::warn!("[{}] ❌ PTZ 地址验证失败 (连接错误): {} - {}", self.id, ptz_url, e);
                return false;
            }
        }
    }

    /// 🎯 尝试用指定端口替换 PTZ URL 中的端口并验证
    async fn fix_ptz_url_port_and_verify(&self, ptz_url: &str, new_port: u16) -> Option<String> {
        let fixed_url = fix_url_port(ptz_url, new_port);
        if self.verify_ptz_url(&fixed_url).await {
            Some(fixed_url)
        } else {
            None
        }
    }

    /// 从 GetCapabilities/GetServices 响应中解析 PTZ 服务地址
    fn parse_ptz_service_url(&self, xml: &str) -> Option<String> {
        match Document::parse(xml) {
            Ok(doc) => {
                // 查找 PTZ 元素
                let ptz = doc.descendants().find(|n| n.has_tag_name("PTZ"));
                if let Some(ptz_elem) = ptz {
                    let xaddr = ptz_elem.descendants().find(|n| n.has_tag_name("XAddr"));
                    if let Some(xaddr_elem) = xaddr {
                        if let Some(url) = xaddr_elem.text() {
                            let url_trimmed = url.trim();
                            if !url_trimmed.is_empty() && url_trimmed.starts_with("http") {
                                log::info!(
                                    "[{}] ✅ 解析到 PTZ 服务地址: {}",
                                    self.id,
                                    url_trimmed
                                );
                                return Some(url_trimmed.to_string());
                            }
                        }
                    }
                }
                None
            }
            Err(_) => {
                // 降级：手工解析
                self.parse_ptz_service_url_fallback(xml)
            }
        }
    }

    /// 备用解析 PTZ 服务地址
    fn parse_ptz_service_url_fallback(&self, xml: &str) -> Option<String> {
        // 查找 <PTZ> 和 <XAddr> 标签
        let ptz_start = xml.find("<PTZ>")
            .or_else(|| xml.find("<tt:PTZ>"))
            .or_else(|| xml.find("<trt:PTZ>"))
            .or_else(|| xml.find("<tptz:PTZ>"))?;

        let xaddr_start = xml[ptz_start..].find("<XAddr>")
            .or_else(|| xml[ptz_start..].find("<tt:XAddr>"))
            .or_else(|| xml[ptz_start..].find("<trt:XAddr>"))?;

        let content_start = ptz_start + xaddr_start + "<XAddr>".len();
        let xaddr_end = xml[content_start..].find("</XAddr>")?;

        let url = xml[content_start..content_start + xaddr_end].trim().to_string();

        if !url.is_empty() && url.starts_with("http") {
            log::info!("[{}] ✅ 备用解析到 PTZ 服务地址: {}", self.id, url);
            Some(url)
        } else {
            None
        }
    }

    /// 测试 PTZ 服务是否可用（发送 GetServiceCapabilities 请求）
    /// 测试 PTZ 服务是否可用
    /// 使用 GetServiceCapabilities 探测，同时附带 Basic Auth 认证
    async fn test_ptz_service(&self, ptz_url: &str) -> Result<bool, OnvifError> {
        // 策略0: 带 Basic Auth 的 GetServiceCapabilities
        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <tptz:GetServiceCapabilities/>
  </s:Body>
</s:Envelope>"#;

        log::debug!("[{}] 测试 PTZ 服务 (Basic Auth): {}", self.id, ptz_url);

        let response = self
            .client
            .post(ptz_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver20/ptz/wsdl/GetServiceCapabilities\"",
            )
            .basic_auth(&self.username, Some(&self.password))
            .body(soap.to_string())
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if status.is_success() {
            log::info!(
                "[{}] PTZ 服务 GetServiceCapabilities 成功 (HTTP {})",
                self.id,
                status.as_u16()
            );
            return Ok(true);
        }

        // 如果返回 401，尝试不带 Basic Auth（设备可能用 WSSE 或不需要认证）
        if status.as_u16() == 401 {
            log::debug!("[{}] PTZ 服务返回 401，尝试不带认证", self.id);
            let response2 = self
                .client
                .post(ptz_url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/GetServiceCapabilities\"",
                )
                .body(soap.to_string())
                .send()
                .await?;
            if response2.status().is_success() {
                log::info!("[{}] PTZ 服务 GetServiceCapabilities 成功 (无认证)", self.id);
                return Ok(true);
            }
        }

        // 405/400: 设备可能不支持 GetServiceCapabilities，但 PTZ 服务存在
        if status.as_u16() == 405 || status.as_u16() == 400 {
            log::debug!("[{}] GetServiceCapabilities 不支持 ({}), 降级用 Stop 验证", self.id, status.as_u16());
            return self.test_ptz_with_stop(ptz_url).await;
        }

        log::warn!(
            "[{}] PTZ 服务返回错误 HTTP {}: {}",
            self.id,
            status.as_u16(),
            &body[..body.len().min(200)]
        );
        Ok(false)
    }

    /// 用 Stop 请求验证 PTZ 服务（兼容不支持 GetServiceCapabilities 的设备）
    /// 同时尝试 ver10 和 ver20 命名空间
    async fn test_ptz_with_stop(&self, ptz_url: &str) -> Result<bool, OnvifError> {
        // 策略1: ver20 + Basic Auth
        let soap_v20 = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <tptz:Stop>
      <tptz:ProfileToken>{}</tptz:ProfileToken>
      <tptz:PanTilt>true</tptz:PanTilt>
      <tptz:Zoom>true</tptz:Zoom>
    </tptz:Stop>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        log::debug!("[{}] 用 Stop(ver20+BasicAuth) 验证 PTZ 服务: {}", self.id, ptz_url);

        let res_v20 = self
            .client
            .post(ptz_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", "\"http://www.onvif.org/ver20/ptz/wsdl/Stop\"")
            .basic_auth(&self.username, Some(&self.password))
            .body(soap_v20)
            .send()
            .await;

        if let Ok(resp) = res_v20 {
            let status = resp.status();
            if status.is_success() {
                log::info!("[{}] PTZ Stop(ver20+BasicAuth) 成功，确认为云台设备", self.id);
                return Ok(true);
            }
            // 如果 ver20 返回 400，尝试 ver10
            if status.as_u16() == 400 {
                log::debug!("[{}] ver20 Stop 返回 400，尝试 ver10 命名空间", self.id);
            } else {
                log::info!("[{}] PTZ Stop(ver20+BasicAuth) 失败 (HTTP {})", self.id, status.as_u16());
            }
        }

        // 策略2: ver10 + Basic Auth（兼容早期国产设备）
        let soap_v10 = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tptz="http://www.onvif.org/ver10/ptz/wsdl">
  <s:Body>
    <tptz:Stop>
      <tptz:ProfileToken>{}</tptz:ProfileToken>
      <tptz:PanTilt>true</tptz:PanTilt>
      <tptz:Zoom>true</tptz:Zoom>
    </tptz:Stop>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        log::debug!("[{}] 用 Stop(ver10+BasicAuth) 验证 PTZ 服务: {}", self.id, ptz_url);

        let res_v10 = self
            .client
            .post(ptz_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", "\"http://www.onvif.org/ver10/ptz/wsdl/Stop\"")
            .basic_auth(&self.username, Some(&self.password))
            .body(soap_v10)
            .send()
            .await;

        if let Ok(resp) = res_v10 {
            let status = resp.status();
            if status.is_success() {
                log::info!("[{}] PTZ Stop(ver10+BasicAuth) 成功，确认为云台设备", self.id);
                return Ok(true);
            }
            log::info!("[{}] PTZ Stop(ver10+BasicAuth) 失败 (HTTP {})", self.id, status.as_u16());
        }

        // 策略3: 不带认证（仅当需要时）
        log::debug!("[{}] 尝试 Stop 无认证", self.id);
        let soap_noauth = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <tptz:Stop>
      <tptz:ProfileToken>{}</tptz:ProfileToken>
      <tptz:PanTilt>true</tptz:PanTilt>
      <tptz:Zoom>true</tptz:Zoom>
    </tptz:Stop>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        let res_noauth = self
            .client
            .post(ptz_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", "\"http://www.onvif.org/ver20/ptz/wsdl/Stop\"")
            .body(soap_noauth)
            .send()
            .await;

        if let Ok(resp) = res_noauth {
            let status = resp.status();
            if status.is_success() {
                log::info!("[{}] PTZ Stop(无认证) 成功，确认为云台设备", self.id);
                return Ok(true);
            }
        }

        log::warn!("[{}] 所有 PTZ Stop 尝试均失败，标记为非云台设备", self.id);
        Ok(false)
    }

    /// 获取 PTZ 配置选项（坐标系范围）
    /// 通过 GetPTZConfigurationOptions 获取设备的实际坐标系范围
    /// 使用 WSSE 认证（与 PTZ 控制指令相同的认证方式），Basic Auth 作为降级
    pub async fn get_ptz_configuration_options(&mut self) -> Result<PtzRanges, OnvifError> {
        let ptz_urls = self.get_ptz_urls();
        if ptz_urls.is_empty() {
            return Err(OnvifError::DeviceResponse { status: 404, body: "PTZ服务URL未找到".to_string() });
        }

        let soap_body = format!(
            r#"<ptz:GetPTZConfigurationOptions>
      <ptz:ConfigurationToken>{}</ptz:ConfigurationToken>
    </ptz:GetPTZConfigurationOptions>"#,
            xml_escape(&self.profile_token)
        );

        // 策略0: WSSE PasswordDigest 认证（最标准，国产设备必须）
        let soap_wsse = self.build_ptz_soap_with_wsse("GetPTZConfigurationOptions", &soap_body);

        for url in &ptz_urls {
            log::info!("[{}] 获取 PTZ 配置选项 (WSSE): {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/GetPTZConfigurationOptions\"",
                )
                .body(soap_wsse.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] 获取 PTZ 配置选项(WSSE) 连接失败: {}", self.id, e);
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                let body = res.text().await.unwrap_or_default();
                let ranges = Self::parse_ptz_ranges(&body);
                log::info!("[{}] ✅ PTZ 坐标系范围(WSSE): {:?}", self.id, ranges);
                self.ptz_ranges = ranges.clone();
                return Ok(ranges);
            }
            let body = res.text().await.unwrap_or_default();
            log::warn!("[{}] 获取 PTZ 配置选项(WSSE) 失败: HTTP {} - {}", self.id, status, &body[..body.len().min(200)]);
        }

        // 策略1: Basic Auth 降级
        let soap_simple = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:GetPTZConfigurationOptions>
      <ptz:ConfigurationToken>{}</ptz:ConfigurationToken>
    </ptz:GetPTZConfigurationOptions>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        for url in &ptz_urls {
            log::info!("[{}] 获取 PTZ 配置选项 (BasicAuth): {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/GetPTZConfigurationOptions\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(soap_simple.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] 获取 PTZ 配置选项(BasicAuth) 连接失败: {}", self.id, e);
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                let body = res.text().await.unwrap_or_default();
                let ranges = Self::parse_ptz_ranges(&body);
                log::info!("[{}] ✅ PTZ 坐标系范围(BasicAuth): {:?}", self.id, ranges);
                self.ptz_ranges = ranges.clone();
                return Ok(ranges);
            }
            let body = res.text().await.unwrap_or_default();
            log::warn!("[{}] 获取 PTZ 配置选项(BasicAuth) 失败: HTTP {} - {}", self.id, status, &body[..body.len().min(200)]);
        }

        Err(OnvifError::DeviceResponse { status: 404, body: "无法获取PTZ配置选项".to_string() })
    }

    /// 解析 GetPTZConfigurationOptions 响应，提取坐标系范围
    fn parse_ptz_ranges(xml: &str) -> PtzRanges {
        let doc = match roxmltree::Document::parse(xml) {
            Ok(d) => d,
            Err(e) => {
                log::warn!("解析 PTZ 配置选项失败: {}", e);
                return PtzRanges::default();
            }
        };

        let mut ranges = PtzRanges::default();

        // 🎯 查找 AbsolutePanTiltPositionSpace 节点
        if let Some(range_node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "AbsolutePanTiltPositionSpace")
        {
            // 解析 space URI
            if let Some(uri_node) = range_node.descendants().find(|n| n.tag_name().name() == "URI") {
                if let Some(text) = uri_node.text() {
                    ranges.pan_tilt_space_uri = text.trim().to_string();
                    log::info!("[parse_ptz_ranges] 解析到 PanTilt Space URI: {}", ranges.pan_tilt_space_uri);
                }
            }
            // 解析 Pan (X) 范围
            for child in range_node.descendants() {
                if child.tag_name().name() == "XRange" {
                    for sub_child in child.descendants() {
                        if sub_child.tag_name().name() == "Min" {
                            if let Some(text) = sub_child.text() {
                                if let Ok(v) = text.trim().parse::<f64>() {
                                    ranges.pan_min = v;
                                }
                            }
                        }
                        if sub_child.tag_name().name() == "Max" {
                            if let Some(text) = sub_child.text() {
                                if let Ok(v) = text.trim().parse::<f64>() {
                                    ranges.pan_max = v;
                                }
                            }
                        }
                    }
                }
                // 解析 Tilt (Y) 范围
                if child.tag_name().name() == "YRange" {
                    for sub_child in child.descendants() {
                        if sub_child.tag_name().name() == "Min" {
                            if let Some(text) = sub_child.text() {
                                if let Ok(v) = text.trim().parse::<f64>() {
                                    ranges.tilt_min = v;
                                }
                            }
                        }
                        if sub_child.tag_name().name() == "Max" {
                            if let Some(text) = sub_child.text() {
                                if let Ok(v) = text.trim().parse::<f64>() {
                                    ranges.tilt_max = v;
                                }
                            }
                        }
                    }
                }
            }
            log::info!(
                "[parse_ptz_ranges] 解析到 PTZ PanTilt 范围: pan=[{}, {}], tilt=[{}, {}]",
                ranges.pan_min, ranges.pan_max, ranges.tilt_min, ranges.tilt_max
            );
        } else {
            log::warn!("[parse_ptz_ranges] 未找到 AbsolutePanTiltPositionSpace 节点，使用默认值");
        }

        // 解析 Zoom 范围
        if let Some(range_node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "AbsoluteZoomPositionSpace")
        {
            // 解析 zoom space URI
            if let Some(uri_node) = range_node.descendants().find(|n| n.tag_name().name() == "URI") {
                if let Some(text) = uri_node.text() {
                    ranges.zoom_space_uri = text.trim().to_string();
                    log::info!("[parse_ptz_ranges] 解析到 Zoom Space URI: {}", ranges.zoom_space_uri);
                }
            }
            for child in range_node.descendants() {
                if child.tag_name().name() == "XRange" {
                    for sub_child in child.descendants() {
                        if sub_child.tag_name().name() == "Min" {
                            if let Some(text) = sub_child.text() {
                                if let Ok(v) = text.trim().parse::<f64>() {
                                    ranges.zoom_min = v;
                                }
                            }
                        }
                        if sub_child.tag_name().name() == "Max" {
                            if let Some(text) = sub_child.text() {
                                if let Ok(v) = text.trim().parse::<f64>() {
                                    ranges.zoom_max = v;
                                }
                            }
                        }
                    }
                }
            }
            log::info!(
                "[parse_ptz_ranges] 解析到 PTZ Zoom 范围: zoom=[{}, {}]",
                ranges.zoom_min, ranges.zoom_max
            );
        }

        ranges
    }

    /// 绝对位置控制（点击画面控制）— 不带 FOV 的兼容入口
    /// pan/tilt: [-1.0, 1.0] 表示画面上的归一化点击位置（-1=左/下边缘，0=中心，1=右/上边缘）
    /// zoom: [zoom_min, zoom_max] 变焦倍数，<=0 时保持当前 zoom
    pub async fn absolute_move(&self, pan: f64, tilt: f64, zoom: f64) -> Result<(), OnvifError> {
        self.absolute_move_with_fov(pan, tilt, zoom, None, None, false).await
    }

    /// 带 FOV 参数的绝对位置控制（点击画面控制 / 划框变倍）
    /// pan/tilt: [-1.0, 1.0]
    ///   - 点击移动模式：表示画面上的归一化点击位置（-1=左/下边缘，0=中心，1=右/上边缘）
    ///   - 划框变倍模式：表示框选中心相对画面中心的偏移（0=中心，±1=边缘）
    /// zoom: 设备空间中的变焦值 [zoom_min, zoom_max]
    ///   - 传入有效范围内的值（包括 0）：执行变焦
    ///   - 传入特别小的值（如 -1.0 或更小）：保持当前 zoom
    /// hfov/vfov: 摄像机最大水平/垂直视场角（度），用于归一化设备按 FOV 缩放偏移量
    /// is_frame_zoom: 是否为划框变倍模式（true=划框变倍，false=点击移动）
    ///
    /// 行为分两种坐标系：
    /// - 归一化设备 (range < 10)：使用 AbsoluteMove
    ///   - 点击移动：偏移量按当前 FOV / 全景范围的比例缩放
    ///   - 划框变倍：直接使用前端传入的偏移量（已按 FOV 计算好）
    /// - 角度设备 (range >= 10)：用 AbsoluteMove 直接设目标角度
    pub async fn absolute_move_with_fov(
        &self,
        pan: f64,
        tilt: f64,
        zoom: f64,
        hfov: Option<f64>,
        vfov: Option<f64>,
        is_frame_zoom: bool,
    ) -> Result<(), OnvifError> {
        let p = pan.clamp(-1.0, 1.0);
        let t_raw = tilt.clamp(-1.0, 1.0);
        let t = self.apply_tilt_inversion(t_raw);

        log::info!("[{}] 🎯 absolute_move_with_fov 入口: is_frame_zoom={}, 输入 zoom={:.2}",
            self.id, is_frame_zoom, zoom);

        // 优先使用 GetStatus 的 pan/tilt（设备实际位置），zoom 永远用缓存
        // 原因：部分设备 GetStatus 不返回 Zoom 节点，解析器默认返回 1.0（而非 0.0），
        //       会覆盖缓存中正确的 zoom 值，导致连续变倍和缩小失效。
        let cached = self.cached_position.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let remote_status = self.get_status().await.unwrap_or(cached.clone());
        // pan/tilt 从 GetStatus 获取（可靠），zoom 永远用缓存
        let current_status = PtzPosition {
            pan: remote_status.pan,
            tilt: remote_status.tilt,
            zoom: cached.zoom,
        };
        log::info!("[{}] PTZ当前位置(缓存zoom): pan={}, tilt={}, zoom={}",
            self.id, current_status.pan, current_status.tilt, current_status.zoom);

        // 计算目标变焦值
        // 前端传入的 zoom 已经是设备空间值，直接使用或保持当前 zoom
        // 判断逻辑：如果 zoom 在有效范围内（zoom_min 到 zoom_max），则使用该值
        // 否则保持当前 zoom（用于纯定位操作）
        // 注意：zoom=0 不在有效范围内（归一化设备 zoom_min=0 时除外）
        let zoom_min = self.ptz_ranges.zoom_min;
        let zoom_max = self.ptz_ranges.zoom_max;
        let zoom_in_range = zoom >= zoom_min && zoom <= zoom_max;

        let target_zoom = if zoom_in_range {
            // zoom 在有效范围内，直接使用并 clamp
            zoom.clamp(zoom_min, zoom_max)
        } else {
            // zoom 超出范围，保持当前变焦
            current_status.zoom.clamp(zoom_min, zoom_max)
        };

        let need_zoom_change = (target_zoom - current_status.zoom).abs() > 0.001;

        log::info!("[{}] PTZ变焦 - 输入zoom={}, 目标zoom={}, 当前zoom={}, 需要改变={}, 范围=[{}, {}]",
            self.id, zoom, target_zoom, current_status.zoom, need_zoom_change,
            zoom_min, zoom_max);

        let pan_range = self.ptz_ranges.pan_max - self.ptz_ranges.pan_min;
        let is_normalized = pan_range < 10.0;

        log::info!("[{}] PTZ设备类型判断: pan_range={:.2}, is_normalized={}, zoom_range=[{}, {}]",
            self.id, pan_range, is_normalized, self.ptz_ranges.zoom_min, self.ptz_ranges.zoom_max);

        // 公共变量：速度值和空间 URI
        let speed_val = (self.ptz_speed).clamp(0.1, 2.0);
        let zoom_speed_val = (self.ptz_speed * 0.5).clamp(0.1, 1.0);
        let pan_tilt_velocity_space = derive_velocity_space_uri(&self.ptz_ranges.pan_tilt_space_uri);
        let zoom_velocity_space = self.ptz_ranges.get_zoom_velocity_space();

        if is_normalized {
            // ====== 归一化坐标设备：使用 AbsoluteMove ======
            // 策略：将点击位置作为"画面上的偏移"转换为设备坐标偏移
            //
            // 前端 p/t 含义：点击位置相对画面中心的偏移（0=中心, ±1=边缘）
            // 转换思路：点击点距画面中心 p% → 设备需要移动 p * (FOV/全景) 的比例
            //
            // 全景范围推导：ptz_ranges 的 pan∈[min,max] 就是设备支持的全范围
            //   pan_full_range = pan_max - pan_min（对 [-1,1] 设备 = 2.0）
            // 当前 FOV 占全景比例 = current_fov_deg / pan_full_deg
            // 但因为我们不知道实际全景角度，用另一种方式：
            //   直接把前端偏移按 FOV/全景 比例缩放后加到当前位置上

            let current_zoom_val = current_status.zoom.max(if self.ptz_ranges.is_zoom_normalized() { 0.0 } else { 1.0 });

            // 计算当前 FOV（度）
        let max_hfov = hfov.or(Some(self.hfov)).unwrap_or(60.0);
        let max_vfov = vfov.or(Some(self.vfov)).unwrap_or(34.0);

            // 🎯 框选变倍时用目标 zoom 的 FOV 计算偏移，点击移动用当前 zoom 的 FOV
            // 因为放大后画面变窄，框选中心在放大后的画面中对应的角度更小
            let zoom_for_fov = if is_frame_zoom && need_zoom_change {
                target_zoom
            } else {
                current_zoom_val
            };

            // 对于归一化设备（zoom ∈ [0, 1]），需要将 zoom 转换为倍数后再计算 FOV
            // 倍数 = 1 + zoom * (max_multiplier - 1)，其中 max_multiplier 是最大变焦倍数
            // 使用设备报告的 zoom_max（如果 > 1 则作为倍数上限，否则使用默认 10x）
            let zoom_multiplier = if self.ptz_ranges.is_zoom_normalized() {
                let max_mult = if self.ptz_ranges.zoom_max > 1.0 { self.ptz_ranges.zoom_max } else { 10.0 };
                1.0 + zoom_for_fov * (max_mult - 1.0)
            } else {
                zoom_for_fov.max(1.0)
            };

            let current_fov_h = max_hfov / zoom_multiplier;
            let current_fov_v = max_vfov / zoom_multiplier;

            // 设备的全景范围（归一化坐标空间中的范围）
            // pan ∈ [pan_min, pan_max], 例如 [-1, 1] → 全范围 = 2.0
            let pan_full_range = self.ptz_ranges.pan_max - self.ptz_ranges.pan_min; // 通常 2.0
            let tilt_full_range = self.ptz_ranges.tilt_max - self.ptz_ranges.tilt_min; // 通常 2.0

            // 将画面位置转为设备坐标
            // p ∈ [-1, 1]：表示目标点相对画面中心的偏移（0=中心，±1=边缘）
            // 无论是点击移动还是框选变焦，都使用相同的 FOV 缩放偏移计算
            // 唯一区别是 zoom 值是否改变（由 zoom > 0.0 控制）
            //
            // 偏移角度 = p * (当前FOV/2)，因为画面边缘距中心的角度就是FOV的一半
            // 归一化坐标偏移 = 偏移角度 / 全景角度 * 全景范围
            let pan_delta = p * (current_fov_h / 2.0) / 360.0 * pan_full_range;
            let tilt_delta = t * (current_fov_v / 2.0) / 180.0 * tilt_full_range;

            let target_pan = (current_status.pan + pan_delta).clamp(self.ptz_ranges.pan_min, self.ptz_ranges.pan_max);
            let target_tilt = (current_status.tilt + tilt_delta).clamp(self.ptz_ranges.tilt_min, self.ptz_ranges.tilt_max);

            // 使用前面已计算好的 need_zoom_change（基于 zoom 是否在有效范围内判断）
            // 省略 Zoom 元素表示设备保持当前变焦

            let zoom_xml = if need_zoom_change {
                let zoom_str = format!("<tt:Zoom x=\"{}\" space=\"{}\"/>", target_zoom, self.ptz_ranges.zoom_space_uri);
                log::info!("[{}] 构造Zoom XML: {}", self.id, zoom_str);
                zoom_str
            } else {
                log::info!("[{}] 跳过Zoom XML: need_zoom_change={}, target_zoom={}, current_zoom={}",
                    self.id, need_zoom_change, target_zoom, current_status.zoom);
                String::new() // 省略 Zoom，设备保持当前变焦
            };
            let zoom_speed_xml = if need_zoom_change {
                format!("<tt:Zoom x=\"{}\" space=\"{}\"/>", zoom_speed_val, zoom_velocity_space)
            } else {
                String::new()
            };

            let mode_str = if is_frame_zoom { "划框变倍" } else { "点击移动" };
            log::info!("[{}] PTZ AbsoluteMove(归一化设备, {}) - 偏移: pan={}, tilt={}", self.id, mode_str, p, t_raw);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备, {}) - 当前zoom={}, FOV: H={:.1}° V={:.1}°",
                self.id, mode_str, current_zoom_val, current_fov_h, current_fov_v);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备, {}) - 全景范围: pan={}, tilt={}", self.id, mode_str, pan_full_range, tilt_full_range);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备, {}) - 输入偏移: p={:.6}, t={:.6}", self.id, mode_str, p, t);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备, {}) - 当前位置: pan={}, tilt={}, zoom={}", self.id, mode_str, current_status.pan, current_status.tilt, current_status.zoom);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备, {}) - 目标位置: pan={}, tilt={}, zoom={}, need_zoom_change={}",
                self.id, mode_str, target_pan, target_tilt, target_zoom, need_zoom_change);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备) - 范围: pan=[{}, {}], tilt=[{}, {}], zoom=[{}, {}]",
                self.id, self.ptz_ranges.pan_min, self.ptz_ranges.pan_max,
                self.ptz_ranges.tilt_min, self.ptz_ranges.tilt_max,
                self.ptz_ranges.zoom_min, self.ptz_ranges.zoom_max);
            log::info!("[{}] PTZ AbsoluteMove(归一化设备) - Space URI: pan_tilt={}, zoom={}, pan_tilt_vel={}, zoom_vel={}",
                self.id, self.ptz_ranges.pan_tilt_space_uri, self.ptz_ranges.zoom_space_uri,
                pan_tilt_velocity_space, zoom_velocity_space);

            let soap = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
        {}
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
        {}
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
                xml_escape(&self.profile_token), target_pan, target_tilt, self.ptz_ranges.pan_tilt_space_uri, zoom_xml,
                speed_val, speed_val, pan_tilt_velocity_space, zoom_speed_xml
            );

            log::debug!("[{}] PTZ AbsoluteMove SOAP: {}", self.id, soap);
            let result = self.send_ptz_soap(&soap).await;

            match &result {
                Ok(_) => {
                    log::info!("[{}] ✅ PTZ AbsoluteMove(归一化) 执行成功", self.id);

                    let new_pos = PtzPosition {
                        pan: target_pan,
                        tilt: target_tilt,
                        zoom: if need_zoom_change { target_zoom } else { current_status.zoom },
                    };
                    log::info!("[{}] 📍 位置缓存已更新: pan={}, tilt={}, zoom={}", self.id, new_pos.pan, new_pos.tilt, new_pos.zoom);
                    *self.cached_position.lock().unwrap_or_else(|e| e.into_inner()) = new_pos;
                }
                Err(e) => {
                    log::warn!("[{}] ❌ PTZ AbsoluteMove(归一化) 执行失败: {}", self.id, e);
                    // 回退：先尝试不带 zoom 的 pan/tilt，成功后单独发送 zoom
                    if need_zoom_change {
                        log::warn!("[{}] 🔄 尝试不带 zoom 回退模式...", self.id);
                        let fallback_soap = format!(
                            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
                            xml_escape(&self.profile_token), target_pan, target_tilt, self.ptz_ranges.pan_tilt_space_uri,
                            speed_val, speed_val, pan_tilt_velocity_space
                        );
                        let fallback_result = self.send_ptz_soap(&fallback_soap).await;
                        match &fallback_result {
                            Ok(_) => {
                                log::info!("[{}] ✅ 回退模式（仅 pan/tilt）执行成功", self.id);
                                // pan/tilt 成功后，使用 RelativeMove 单独发送 zoom 命令
                                // 很多 ONVIF 设备在 AbsoluteMove 中不支持 Zoom，
                                // 但在 RelativeMove 中支持 Zoom 的相对位移控制
                                // 使用缓存的 zoom 值（而非 current_status.zoom），因为缓存更可靠
                                let cached_zoom = self.cached_position.lock().unwrap_or_else(|e| e.into_inner()).zoom;
                                let zoom_delta = target_zoom - cached_zoom;
                                log::info!("[{}] 🔄 使用 RelativeMove 控制 zoom: target={}, cached={}, delta={}",
                                    self.id, target_zoom, cached_zoom, zoom_delta);
                                // RelativeMove 的 Zoom 必须使用 TranslationGenericSpace
                                let zoom_translation_space = "http://www.onvif.org/ver10/tptz/ZoomSpaces/TranslationGenericSpace";
                                let zoom_soap = format!(
                                    r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:RelativeMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Translation>
        <tt:Zoom x="{}" space="{}"/>
      </ptz:Translation>
      <ptz:Speed>
        <tt:Zoom x="{}" space="{}"/>
      </ptz:Speed>
    </ptz:RelativeMove>
  </s:Body>
</s:Envelope>"#,
                                    xml_escape(&self.profile_token),
                                    zoom_delta, zoom_translation_space,
                                    zoom_speed_val, zoom_translation_space
                                );
                                match self.send_ptz_soap(&zoom_soap).await {
                                    Ok(_) => {
                                        log::info!("[{}] ✅ Zoom 命令执行成功", self.id);
                                    }
                                    Err(ze) => {
                                        log::warn!("[{}] ⚠️ Zoom 命令失败: {}（pan/tilt 已成功）", self.id, ze);
                                    }
                                }
                                let new_pos = PtzPosition {
                                    pan: target_pan,
                                    tilt: target_tilt,
                                    zoom: target_zoom,
                                };
                                *self.cached_position.lock().unwrap_or_else(|e| e.into_inner()) = new_pos;
                            }
                            Err(e) => {
                                log::error!("[{}] ❌ 回退模式也失败: {}", self.id, e);
                            }
                        }
                        return fallback_result;
                    }
                }
            }
            result
        } else {
            // ====== 角度坐标设备：使用 AbsoluteMove ======
            // 角度设备的 pan/tilt 以实际角度值表示（如 -180° 到 180°）
            // 与归一化设备相同，使用 FOV 缩放偏移计算
            let _pan_full_range = self.ptz_ranges.pan_max - self.ptz_ranges.pan_min;
            let _tilt_full_range = self.ptz_ranges.tilt_max - self.ptz_ranges.tilt_min;

            // 计算 FOV（度）
            let max_hfov = hfov.or(Some(self.hfov)).unwrap_or(60.0);
            let max_vfov = vfov.or(Some(self.vfov)).unwrap_or(34.0);

            // 🎯 框选变倍时用目标 zoom 的 FOV 计算偏移，点击移动用当前 zoom 的 FOV
            // 因为放大后画面变窄，框选中心在放大后的画面中对应的角度更小
            let zoom_for_fov = if is_frame_zoom && need_zoom_change {
                target_zoom
            } else {
                current_status.zoom
            };
            let zoom_multiplier = zoom_for_fov.max(1.0);
            let current_fov_h = max_hfov / zoom_multiplier;
            let current_fov_v = max_vfov / zoom_multiplier;

            // FOV 缩放偏移：p * (当前FOV/2) 就是实际角度偏移
            // 因为画面边缘距中心的角度就是 FOV 的一半
            let pan_delta = p * (current_fov_h / 2.0);
            let tilt_delta = t * (current_fov_v / 2.0);

            let target_pan = (current_status.pan + pan_delta).clamp(self.ptz_ranges.pan_min, self.ptz_ranges.pan_max);
            let target_tilt = (current_status.tilt + tilt_delta).clamp(self.ptz_ranges.tilt_min, self.ptz_ranges.tilt_max);

            log::info!("[{}] PTZ AbsoluteMove(角度设备) - 点击位置: pan={}, tilt={}", self.id, p, t_raw);
            log::info!("[{}] PTZ AbsoluteMove(角度设备) - 当前位置: pan={}, tilt={}, zoom={}", self.id, current_status.pan, current_status.tilt, current_status.zoom);
            log::info!("[{}] PTZ AbsoluteMove(角度设备) - 范围: pan=[{}, {}], tilt=[{}, {}]",
                self.id, self.ptz_ranges.pan_min, self.ptz_ranges.pan_max,
                self.ptz_ranges.tilt_min, self.ptz_ranges.tilt_max);
            log::info!("[{}] PTZ AbsoluteMove(角度设备) - 目标位置: pan={}, tilt={}, zoom={}",
                self.id, target_pan, target_tilt, target_zoom);

            // 使用前面已计算好的 need_zoom_change

            let zoom_xml = if need_zoom_change {
                format!("<tt:Zoom x=\"{}\" space=\"{}\"/>", target_zoom, self.ptz_ranges.zoom_space_uri)
            } else {
                String::new()
            };
            let zoom_speed_xml = if need_zoom_change {
                format!("<tt:Zoom x=\"{}\" space=\"{}\"/>", zoom_speed_val, zoom_velocity_space)
            } else {
                String::new()
            };

            log::info!("[{}] PTZ AbsoluteMove(角度设备) - Space URI: pan_tilt={}, zoom={}, pan_tilt_vel={}, zoom_vel={}",
                self.id, self.ptz_ranges.pan_tilt_space_uri, self.ptz_ranges.zoom_space_uri,
                pan_tilt_velocity_space, zoom_velocity_space);

            let soap = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
        {}
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
        {}
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
                xml_escape(&self.profile_token), target_pan, target_tilt, self.ptz_ranges.pan_tilt_space_uri, zoom_xml,
                speed_val, speed_val, pan_tilt_velocity_space, zoom_speed_xml
            );

            log::debug!("[{}] PTZ AbsoluteMove SOAP: {}", self.id, soap);
            let result = self.send_ptz_soap(&soap).await;
            match &result {
                Ok(_) => {
                    log::info!("[{}] ✅ PTZ AbsoluteMove(角度设备) 执行成功", self.id);

                    let new_pos = PtzPosition {
                        pan: target_pan,
                        tilt: target_tilt,
                        zoom: if need_zoom_change { target_zoom } else { current_status.zoom },
                    };
                    *self.cached_position.lock().unwrap_or_else(|e| e.into_inner()) = new_pos;
                }
                Err(e) => {
                    log::warn!("[{}] ❌ PTZ AbsoluteMove(角度设备) 执行失败: {}", self.id, e);
                    // 回退：先尝试不带 zoom 的 pan/tilt，成功后单独发送 zoom
                    if need_zoom_change {
                        log::warn!("[{}] 🔄 尝试不带 zoom 回退模式...", self.id);
                        let fallback_soap = format!(
                            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}" space="{}"/>
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
                            xml_escape(&self.profile_token), target_pan, target_tilt, self.ptz_ranges.pan_tilt_space_uri,
                            speed_val, speed_val, pan_tilt_velocity_space
                        );
                        let fallback_result = self.send_ptz_soap(&fallback_soap).await;
                        match &fallback_result {
                            Ok(_) => {
                                log::info!("[{}] ✅ 回退模式（仅 pan/tilt）执行成功", self.id);
                                // pan/tilt 成功后，使用 RelativeMove 单独发送 zoom 命令
                                // 很多 ONVIF 设备在 AbsoluteMove 中不支持 Zoom，
                                // 但在 RelativeMove 中支持 Zoom 的相对位移控制
                                // 使用缓存的 zoom 值（而非 current_status.zoom），因为缓存更可靠
                                let cached_zoom = self.cached_position.lock().unwrap_or_else(|e| e.into_inner()).zoom;
                                let zoom_delta = target_zoom - cached_zoom;
                                log::info!("[{}] 🔄 使用 RelativeMove 控制 zoom: target={}, cached={}, delta={}",
                                    self.id, target_zoom, cached_zoom, zoom_delta);
                                // RelativeMove 的 Zoom 必须使用 TranslationGenericSpace
                                let zoom_translation_space = "http://www.onvif.org/ver10/tptz/ZoomSpaces/TranslationGenericSpace";
                                let zoom_soap = format!(
                                    r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:RelativeMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Translation>
        <tt:Zoom x="{}" space="{}"/>
      </ptz:Translation>
      <ptz:Speed>
        <tt:Zoom x="{}" space="{}"/>
      </ptz:Speed>
    </ptz:RelativeMove>
  </s:Body>
</s:Envelope>"#,
                                    xml_escape(&self.profile_token),
                                    zoom_delta, zoom_translation_space,
                                    zoom_speed_val, zoom_translation_space
                                );
                                match self.send_ptz_soap(&zoom_soap).await {
                                    Ok(_) => {
                                        log::info!("[{}] ✅ Zoom 命令执行成功", self.id);
                                    }
                                    Err(ze) => {
                                        log::warn!("[{}] ⚠️ Zoom 命令失败: {}（pan/tilt 已成功）", self.id, ze);
                                    }
                                }
                                let new_pos = PtzPosition {
                                    pan: target_pan,
                                    tilt: target_tilt,
                                    zoom: target_zoom,
                                };
                                *self.cached_position.lock().unwrap_or_else(|e| e.into_inner()) = new_pos;
                            }
                            Err(e) => {
                                log::error!("[{}] ❌ 回退模式也失败: {}", self.id, e);
                            }
                        }
                        return fallback_result;
                    }
                }
            }
            result
        }
    }

    /// 带自动降级的绝对移动
    /// 优先尝试 AbsoluteMove，若设备不支持则自动降级为 RelativeMove
    /// current_pan/tilt/zoom: 当前位置（用于计算相对偏移量）
    pub async fn absolute_move_with_fallback(
        &self,
        pan: f64,
        tilt: f64,
        zoom: f64,
        current_pan: f64,
        current_tilt: f64,
        current_zoom: f64,
    ) -> Result<String, OnvifError> {
        // 先尝试绝对移动
        match self.absolute_move(pan, tilt, zoom).await {
            Ok(_) => Ok("absolute".to_string()),
            Err(e) => {
                let err_msg = format!("{}", e);
                log::warn!(
                    "[{}] AbsoluteMove 失败: {}，尝试降级为 RelativeMove",
                    self.id,
                    err_msg
                );

                // 计算相对偏移量：目标位置 - 当前位置
                let rel_pan = (pan - current_pan).clamp(-1.0, 1.0);
                let rel_tilt = (tilt - current_tilt).clamp(-1.0, 1.0);
                let rel_zoom = (zoom - current_zoom).clamp(-1.0, 1.0);

                log::info!(
                    "[{}] RelativeMove 降级: 相对偏移 pan={}, tilt={}, zoom={} (当前: pan={}, tilt={}, zoom={}, 目标: pan={}, tilt={}, zoom={})",
                    self.id, rel_pan, rel_tilt, rel_zoom,
                    current_pan, current_tilt, current_zoom,
                    pan, tilt, zoom
                );

                self.relative_move(rel_pan, rel_tilt, rel_zoom)
                    .await
                    .map(|_| "relative".to_string())
            }
        }
    }

    /// 相对移动 (RelativeMove)
    /// pan/tilt/zoom: [-1.0, 1.0] 表示相对位移比例
    pub async fn relative_move(&self, pan: f64, tilt: f64, zoom: f64) -> Result<(), OnvifError> {
        let p = pan.clamp(-1.0, 1.0);
        let t_raw = tilt.clamp(-1.0, 1.0);
        let t = self.apply_tilt_inversion(t_raw);
        let z = zoom.clamp(-1.0, 1.0);

        log::info!("[{}] PTZ RelativeMove - 原始坐标: pan={}, tilt={}, zoom={}, 应用Tilt反转后: tilt={}",
            self.id, p, t_raw, z, t);

        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:RelativeMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Translation>
        <tt:PanTilt x="{}" y="{}" space="http://www.onvif.org/ver10/tptz/PanTiltSpaces/TranslationGenericSpace"/>
        <tt:Zoom x="{}" space="http://www.onvif.org/ver10/tptz/ZoomSpaces/TranslationGenericSpace"/>
      </ptz:Translation>
      <ptz:Speed>
        <tt:PanTilt x="1.0" y="1.0"/>
        <tt:Zoom x="0.5"/>
      </ptz:Speed>
    </ptz:RelativeMove>
  </s:Body>
</s:Envelope>"#,
            self.profile_token, p, t, z
        );

        self.send_ptz_soap(&soap).await
    }

    /// 预置位调用 (GotoPreset)
    pub async fn goto_preset(&self, preset_token: &str) -> Result<(), OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:GotoPreset>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:PresetToken>{}</ptz:PresetToken>
    </ptz:GotoPreset>
  </s:Body>
</s:Envelope>"#,
            self.profile_token, preset_token
        );

        self.send_ptz_soap(&soap).await
    }

    /// 连续移动 (ContinuousMove)
    pub async fn get_status(&self) -> Result<PtzPosition, OnvifError> {
        let ptz_urls = self.get_ptz_urls();
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:GetStatus>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
    </ptz:GetStatus>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        let soap_action = "\"http://www.onvif.org/ver20/ptz/wsdl/GetStatus\"";

        for url in &ptz_urls {
            log::info!("[{}] 获取 PTZ 状态: {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", soap_action)
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] 获取 PTZ 状态(Basic Auth) 连接失败: {}", self.id, e);
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                let body = res.text().await.unwrap_or_default();
                log::info!("[{}] GetStatus 原始响应(Basic Auth): {}", self.id, &body[..body.len().min(800)]);
                // 检查 SOAP Fault
                if body.contains("<s:Fault") || body.contains(":Fault") {
                    log::warn!("[{}] GetStatus 收到 SOAP Fault: {}", self.id, &body[..body.len().min(300)]);
                    continue;
                }
                let pos = Self::parse_ptz_status(&body);
                log::info!("[{}] ✅ PTZ 状态(Basic Auth): pan={}, tilt={}, zoom={}", self.id, pos.pan, pos.tilt, pos.zoom);
                // 🎯 自动校正 zoom 范围：如果设备返回 [0,1] 范围内的 zoom，但配置仍是默认 [1,10]，
                // 说明 GetPTZConfigurationOptions 失败或未返回正确范围，自动修正为 [0,1]
                if pos.zoom >= 0.0 && pos.zoom <= 1.0 && self.ptz_ranges.is_zoom_range_default() {
                    log::warn!("[{}] ⚠️ zoom 范围可能需要校正: 设备返回 zoom={}，但配置为默认 [1,10]。请通过 set_ptz_ranges 手动校正。",
                        self.id, pos.zoom);
                }
                return Ok(pos);
            }

            if status.as_u16() == 401 {
                let soap_wsse = self.build_ptz_soap_with_wsse_from_simple(&soap);
                if let Ok(wsse_res) = self
                    .client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header("SOAPAction", soap_action)
                    .body(soap_wsse)
                    .send()
                    .await
                {
                    let wsse_status = wsse_res.status();
                    if wsse_status.is_success() {
                        let body = wsse_res.text().await.unwrap_or_default();
                        log::info!("[{}] GetStatus 原始响应(WSSE): {}", self.id, &body[..body.len().min(800)]);
                        if body.contains("<s:Fault") || body.contains(":Fault") {
                            log::warn!("[{}] GetStatus(WSSE) 收到 SOAP Fault: {}", self.id, &body[..body.len().min(300)]);
                            continue;
                        }
                        let pos = Self::parse_ptz_status(&body);
                        log::info!("[{}] ✅ PTZ 状态(WSSE): pan={}, tilt={}, zoom={}", self.id, pos.pan, pos.tilt, pos.zoom);
                        // 🎯 自动校正 zoom 范围（WSSE 路径）
                        if pos.zoom >= 0.0 && pos.zoom <= 1.0 && self.ptz_ranges.is_zoom_range_default() {
                            log::warn!("[{}] ⚠️ zoom 范围可能需要校正(WSSE): 设备返回 zoom={}，但配置为默认 [1,10]。请通过 set_ptz_ranges 手动校正。",
                                self.id, pos.zoom);
                        }
                        return Ok(pos);
                    }
                }
            }
        }

        log::warn!("[{}] 获取 PTZ 状态失败，返回默认位置", self.id);
        Ok(PtzPosition { pan: 0.0, tilt: 0.0, zoom: 1.0 })
    }

    fn parse_ptz_status(xml: &str) -> PtzPosition {
        let doc = match roxmltree::Document::parse(xml) {
            Ok(d) => d,
            Err(e) => {
                log::warn!("解析 PTZ 状态失败: {}", e);
                return PtzPosition { pan: 0.0, tilt: 0.0, zoom: 1.0 };
            }
        };

        let mut pos = PtzPosition { pan: 0.0, tilt: 0.0, zoom: 1.0 };

        if let Some(node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "PanTilt")
        {
            log::info!("[parse_ptz_status] 找到 PanTilt 节点, 属性: x={:?}, y={:?}", node.attribute("x"), node.attribute("y"));
            if let Some(x) = node.attribute("x") {
                if let Ok(v) = x.parse::<f64>() {
                    pos.pan = v;
                }
            }
            if let Some(y) = node.attribute("y") {
                if let Ok(v) = y.parse::<f64>() {
                    pos.tilt = v;
                }
            }
        } else {
            log::warn!("[parse_ptz_status] 未找到 PanTilt 节点!");
        }

        if let Some(node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "Zoom")
        {
            log::info!("[parse_ptz_status] 找到 Zoom 节点, 属性: x={:?}", node.attribute("x"));
            if let Some(x) = node.attribute("x") {
                if let Ok(v) = x.parse::<f64>() {
                    pos.zoom = v;
                }
            }
        } else {
            log::warn!("[parse_ptz_status] 未找到 Zoom 节点!");
        }

        pos
    }

    pub async fn continuous_move(&self, pan: f64, tilt: f64, zoom: f64) -> Result<(), OnvifError> {
        let p = pan.clamp(-1.0, 1.0);
        let t_raw = tilt.clamp(-1.0, 1.0);
        let t = self.apply_tilt_inversion(t_raw);
        let z = zoom.clamp(-1.0, 1.0);

        log::info!("[{}] PTZ ContinuousMove - 原始坐标: pan={}, tilt={}, zoom={}, 应用Tilt反转后: tilt={}",
            self.id, p, t_raw, z, t);

        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:ContinuousMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Velocity>
        <tt:PanTilt x="{}" y="{}" space="http://www.onvif.org/ver10/tptz/PanTiltSpaces/VelocityGenericSpace"/>
        <tt:Zoom x="{}" space="http://www.onvif.org/ver10/tptz/ZoomSpaces/VelocityGenericSpace"/>
      </ptz:Velocity>
    </ptz:ContinuousMove>
  </s:Body>
</s:Envelope>"#,
            self.profile_token, p, t, z
        );

        self.send_ptz_soap(&soap).await
    }

    /// 停止移动 (Stop)
    /// 优先尝试 ONVIF Stop 命令，失败则降级为零速度 ContinuousMove（部分设备不支持 Stop）
    pub async fn stop(&self) -> Result<(), OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:Stop>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:PanTilt>true</ptz:PanTilt>
      <ptz:Zoom>true</ptz:Zoom>
    </ptz:Stop>
  </s:Body>
</s:Envelope>"#,
            self.profile_token
        );

        // 策略1: 发送标准 ONVIF Stop 命令
        match self.send_ptz_soap(&soap).await {
            Ok(()) => {
                log::info!("[{}] ✅ PTZ Stop 成功", self.id);
                return Ok(());
            }
            Err(e) => {
                log::warn!("[{}] ⚠️ PTZ Stop 失败({}), 降级为 ContinuousMove(0,0,0)", self.id, e);
            }
        }

        // 策略2: 降级为零速度 ContinuousMove（很多国产设备只支持这种方式停止）
        let fallback_soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:ContinuousMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Velocity>
        <tt:PanTilt x="0" y="0"/>
        <tt:Zoom x="0"/>
      </ptz:Velocity>
    </ptz:ContinuousMove>
  </s:Body>
</s:Envelope>"#,
            self.profile_token
        );

        match self.send_ptz_soap(&fallback_soap).await {
            Ok(()) => {
                log::info!("[{}] ✅ PTZ Stop 降级成功 (ContinuousMove 0,0,0)", self.id);
                Ok(())
            }
            Err(e) => {
                log::error!("[{}] ❌ PTZ Stop 降级也失败: {}", self.id, e);
                Err(e)
            }
        }
    }

    /// 获取 PTZ 服务地址（优先使用缓存的 URL，否则使用用户配置的端口）
    fn get_ptz_url(&self) -> String {
        // 🎯 优先使用缓存的PTZ服务地址（通过GetCapabilities获取，包含正确的路径）
        if let Some(ref cached) = self.ptz_service_url {
            fix_ptz_url_port(cached)
        } else {
            // 🎯 没有缓存时，使用用户配置的端口和标准路径
            format!("http://{}:{}/onvif/PTZ", self.ip, self.port)
        }
    }

    /// 🎯 获取 PTZ 服务地址候选列表（按优先级排列）
    /// 包括缓存的地址、标准路径、以及常见替代路径
    fn get_ptz_urls(&self) -> Vec<String> {
        let mut urls = Vec::new();

        let user_configured_port = self.port;

        // 🎯 如果有缓存的 PTZ 服务地址，优先使用它（使用用户配置的端口）
        if let Some(ref cached) = self.ptz_service_url {
            // 优先使用用户配置的端口替换缓存地址中的端口
            let user_port_cached = fix_url_port(cached, user_configured_port);
            if !urls.contains(&user_port_cached) {
                urls.push(user_port_cached);
            }
            // 然后尝试原始缓存地址（仅当端口与用户配置相同时）
            let fixed = fix_ptz_url_port(cached);
            if !urls.contains(&fixed) {
                urls.push(fixed);
            }

            log::info!(
                "[{}] 📋 PTZ URL 列表 (用户端口={}, 使用缓存地址): 共 {} 个URL",
                self.id,
                user_configured_port,
                urls.len()
            );
            for (i, u) in urls.iter().enumerate() {
                log::info!("[{}]   [{}] {}", self.id, i, u);
            }

            return urls;
        }

        // 🎯 没有缓存时，只使用用户配置的端口
        // 不再添加其他端口作为备选，避免发送到错误的端口
        let common_paths = [
            "/onvif/PTZ",
            "/onvif/ptz_service",
            "/onvif/ptz",
            "/onvif/device_service",
        ];

        for path in &common_paths {
            let url = format!("http://{}:{}{}", self.ip, user_configured_port, path);
            if !urls.contains(&url) {
                urls.push(url);
            }
        }

        log::info!(
            "[{}] 📋 PTZ URL 列表 (用户端口={}, has_cache={}): 共 {} 个URL",
            self.id,
            user_configured_port,
            self.ptz_service_url.is_some(),
            urls.len()
        );
        for (i, u) in urls.iter().enumerate() {
            log::info!("[{}]   [{}] {}", self.id, i, u);
        }

        urls
    }

    /// 统一 SOAP 发送与响应处理（支持多路径重试 + 认证降级）
    /// 从 SOAP 请求体中提取 PTZ 操作名（如 "ContinuousMove", "Stop", "RelativeMove"）
    fn extract_ptz_operation(&self, soap: &str) -> String {
        if let Some(tag_start) = soap.find("<ptz:") {
            let after_ns = &soap[tag_start + 5..];
            if let Some(tag_end) = after_ns.find(|c: char| c == '>' || c == ' ' || c == '/') {
                after_ns[..tag_end].to_string()
            } else {
                "Stop".to_string()
            }
        } else {
            "Stop".to_string()
        }
    }

    /// 检查 SOAP 响应体中是否包含 Fault
    /// ONVIF 设备经常返回 HTTP 200 + SOAP Fault，不检查会导致"假成功"
    fn check_soap_fault(&self, body: &str) -> Result<(), OnvifError> {
        if body.contains("<s:Fault") || body.contains("<SOAP-ENV:Fault") || body.contains(":Fault") {
            // 提取 faultcode 和 faulttext 用于日志
            let fault_code = Self::extract_xml_text(body, "faultcode")
                .or_else(|| Self::extract_xml_text(body, "s:faultcode"))
                .unwrap_or_else(|| "Unknown".to_string());
            let fault_text = Self::extract_xml_text(body, "faultstring")
                .or_else(|| Self::extract_xml_text(body, "s:faultstring"))
                .unwrap_or_else(|| "Unknown fault".to_string());

            log::error!("❌ [{}] PTZ SOAP Fault: code={}, text={}", self.id, fault_code, fault_text);

            if fault_text.contains("NoProfile") || body.contains("ter:NoProfile") {
                return Err(OnvifError::NoProfile);
            }

            return Err(OnvifError::DeviceResponse {
                status: 200,
                body: format!("SOAP Fault: {} - {}", fault_code, fault_text),
            });
        }
        Ok(())
    }

    /// 从 XML 中提取指定标签的文本内容（简单实现，不依赖完整 XML 解析）
    fn extract_xml_text(xml: &str, tag: &str) -> Option<String> {
        // 支持带命名空间前缀的标签，如 s:faultcode 或 faultcode
        let patterns = [
            format!("<{}>", tag),
            format!("<{} ", tag),
            format!("<s:{}>", tag),
            format!("<s:{} ", tag),
            format!("<SOAP-ENV:{}>", tag),
            format!("<SOAP-ENV:{} ", tag),
            format!("<soap:{}>", tag),
            format!("<soap:{} ", tag),
            format!("<ter:{}>", tag),
            format!("<ter:{} ", tag),
        ];

        for pattern in &patterns {
            if let Some(start) = xml.find(pattern) {
                let after_tag = &xml[start + pattern.len()..];
                // 跳过属性到 '>'
                let content_start = after_tag.find('>').map(|i| i + 1)?;
                let content = &after_tag[content_start..];
                // 找到对应的结束标签
                let end_patterns = [
                    format!("</{}>", tag),
                    format!("</s:{}>", tag),
                    format!("</SOAP-ENV:{}>", tag),
                    format!("</soap:{}>", tag),
                    format!("</ter:{}>", tag),
                ];
                for end_pattern in &end_patterns {
                    if let Some(end) = content.find(end_pattern) {
                        return Some(content[..end].trim().to_string());
                    }
                }
            }
        }
        None
    }

    async fn send_ptz_soap(&self, soap: &str) -> Result<(), OnvifError> {
        let urls = self.get_ptz_urls();
        let mut last_error = None;

        let operation = self.extract_ptz_operation(soap);
        let soap_action = format!("\"http://www.onvif.org/ver20/ptz/wsdl/{}\"", operation);

        for url in &urls {
            log::info!("[{}] 尝试 PTZ SOAP (Basic Auth, operation={}): {}", self.id, operation, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", &soap_action)
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.to_string())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] PTZ SOAP(Basic Auth) 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some((0, format!("连接失败(Basic Auth): {}", e)));
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                let body = res.text().await.unwrap_or_default();
                // 检查 SOAP Fault（ONVIF 设备常返回 HTTP 200 + Fault）
                if let Err(e) = self.check_soap_fault(&body) {
                    log::warn!("[{}] PTZ SOAP(Basic Auth) HTTP 200 但包含 Fault", self.id);
                    last_error = Some((200, format!("{:?}", e)));
                    continue;
                }
                log::info!("✅ [{}] PTZ 指令执行成功(Basic Auth) (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::error!("[{}] ❌ PTZ SOAP(Basic Auth) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(500)]);
            log::error!("[{}] ❌ PTZ SOAP 请求体: {}", self.id, soap);

            if status.as_u16() == 401 || status.as_u16() == 400 {
                let soap_wsse = self.build_ptz_soap_with_wsse_from_simple(soap);
                log::info!("[{}] 尝试 PTZ SOAP (WSSE, operation={}): {}", self.id, operation, url);
                if let Ok(wsse_res) = self
                    .client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header("SOAPAction", &soap_action)
                    .body(soap_wsse)
                    .send()
                    .await
                {
                    let wsse_status = wsse_res.status();
                    if wsse_status.is_success() {
                        let wsse_body = wsse_res.text().await.unwrap_or_default();
                        if let Err(e) = self.check_soap_fault(&wsse_body) {
                            log::warn!("[{}] PTZ SOAP(WSSE) HTTP 200 但包含 Fault", self.id);
                            last_error = Some((200, format!("{:?}", e)));
                            continue;
                        }
                        log::info!("✅ [{}] PTZ 指令执行成功(WSSE) (url: {})", self.id, url);
                        return Ok(());
                    }
                    let wsse_body = wsse_res.text().await.unwrap_or_default();
                    log::error!("[{}] ❌ PTZ SOAP(WSSE) 失败 ({} {}): {}", self.id, url, wsse_status, &wsse_body[..wsse_body.len().min(500)]);
                    last_error = Some((wsse_status.as_u16(), wsse_body));
                }

                let soap_wsse_text = self.build_ptz_soap_with_wsse_text_from_simple(soap);
                log::info!("[{}] 尝试 PTZ SOAP (WSSE-PasswordText): {}", self.id, url);
                if let Ok(wsse_text_res) = self
                    .client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header("SOAPAction", &soap_action)
                    .body(soap_wsse_text)
                    .send()
                    .await
                {
                    let wsse_text_status = wsse_text_res.status();
                    if wsse_text_status.is_success() {
                        let wsse_text_body = wsse_text_res.text().await.unwrap_or_default();
                        if let Err(e) = self.check_soap_fault(&wsse_text_body) {
                            log::warn!("[{}] PTZ SOAP(WSSE-PasswordText) HTTP 200 但包含 Fault", self.id);
                            last_error = Some((200, format!("{:?}", e)));
                            continue;
                        }
                        log::info!("✅ [{}] PTZ 指令执行成功(WSSE-PasswordText) (url: {})", self.id, url);
                        return Ok(());
                    }
                    let wsse_text_body = wsse_text_res.text().await.unwrap_or_default();
                    log::error!("[{}] ❌ PTZ SOAP(WSSE-PasswordText) 失败 ({} {}): {}", self.id, url, wsse_text_status, &wsse_text_body[..wsse_text_body.len().min(500)]);
                    last_error = Some((wsse_text_status.as_u16(), wsse_text_body));
                }
            } else {
                last_error = Some((status.as_u16(), body));
            }
        }

        let last_code = if let Some((code, _)) = &last_error { *code } else { 0 };
        if last_code == 400 || last_code == 401 || last_code == 404 || last_code == 405 {
            for url in &urls {
                log::info!("[{}] 尝试发送 PTZ SOAP(无Auth): {}", self.id, url);
                let res = match self
                    .client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header("SOAPAction", &soap_action)
                    .body(soap.to_string())
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        log::warn!("[{}] PTZ SOAP(无Auth) 连接失败: {} (url: {})", self.id, e, url);
                        last_error = Some((0, format!("连接失败(NoAuth): {}", e)));
                        continue;
                    }
                };

                let status = res.status();
                if status.is_success() {
                    let body = res.text().await.unwrap_or_default();
                    if let Err(e) = self.check_soap_fault(&body) {
                        log::warn!("[{}] PTZ SOAP(无Auth) HTTP 200 但包含 Fault", self.id);
                        last_error = Some((200, format!("{:?}", e)));
                        continue;
                    }
                    log::info!("✅ [{}] PTZ 指令执行成功(无Auth) (url: {})", self.id, url);
                    return Ok(());
                }
                let body = res.text().await.unwrap_or_default();
                log::info!("[{}] PTZ SOAP(无Auth) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);
                last_error = Some((status.as_u16(), body));
            }
        }

        let (code, body) = last_error.unwrap_or((500, "所有 PTZ 路径均失败".to_string()));

        if code == 400 && body.contains("ter:NoProfile") {
            return Err(OnvifError::NoProfile);
        }

        // 处理空错误消息的情况
        let error_body = if body.trim().is_empty() {
            format!("PTZ操作失败，设备返回HTTP状态码: {}", code)
        } else {
            body
        };

        log::error!("❌ [{}] PTZ 失败: HTTP {} {}", self.id, code, error_body);
        Err(OnvifError::DeviceResponse {
            status: code,
            body: error_body,
        })
    }

    /// 获取 ONVIF 设备的 RTSP 流地址
    /// 🎯 增强版：多策略探测 + 智能降级 + 详细日志
    pub async fn get_stream_uri(&self) -> Result<StreamUri, OnvifError> {
        log::info!(
            "[{}] 开始 ONVIF RTSP 地址获取 - IP: {}, 端口: {}, 用户名: {}",
            self.id,
            self.ip,
            self.port,
            self.username
        );

        // 标准 ONVIF 流程: GetCapabilities -> GetProfiles -> GetStreamUri
        match self.try_standard_onvif_flow().await {
            Ok(uri) => {
                log::info!("[{}] RTSP地址获取成功: {}", self.id, uri.uri);
                return Ok(uri);
            }
            Err(e) => log::warn!("[{}] 标准流程失败: {}", self.id, e),
        }

        log::error!("[{}] ONVIF RTSP地址获取失败", self.id);
        Err(OnvifError::DeviceResponse {
            status: 500,
            body: "ONVIF获取RTSP地址失败，请检查：\n1. 摄像机ONVIF功能是否已启用\n2. 用户名和密码是否正确\n3. 网络连接是否正常\n4. ONVIF端口是否正确（国产设备通常为2000，其他设备通常为80、8080等）\n5. 摄像机型号是否支持ONVIF协议\n6. 摄像机是否在线且工作正常".to_string(),
        })
    }

    /// 🎯 策略1: 标准 ONVIF 流程
    async fn try_standard_onvif_flow(&self) -> Result<StreamUri, OnvifError> {
        // 步骤1: 获取 Media Service URL
        let media_url =
            tokio::time::timeout(Duration::from_secs(2), self.get_media_service_url()).await;

        let final_media_url = match media_url {
            Ok(Ok(url)) => {
                log::info!("✅ [{}] 成功获取 Media URL: {}", self.id, url);
                url
            }
            _ => {
                log::warn!("⚠️ [{}] 获取 Media URL 失败/超时", self.id);
                return Err(OnvifError::DeviceResponse {
                    status: 500,
                    body: "无法获取Media Service URL".to_string(),
                });
            }
        };

        // 步骤2: 获取 Profile Token 列表
        let profiles = tokio::time::timeout(
            Duration::from_secs(2),
            self.get_profiles_with_url(&final_media_url),
        )
        .await;

        let profile_tokens = match profiles {
            Ok(Ok(tokens)) if !tokens.is_empty() => {
                log::info!(
                    "✅ [{}] 获取到 {} 个Profile Token: {:?}",
                    self.id,
                    tokens.len(),
                    tokens
                );
                tokens
            }
            _ => {
                log::warn!("⚠️ [{}] 获取 Profile Token 失败，使用默认Token", self.id);
                vec!["Profile_1".to_string()]
            }
        };

        // 步骤3: 收集所有 Profile Token 的 RTSP 地址
        let mut all_uris: Vec<String> = Vec::new();
        let mut first_uri: Option<StreamUri> = None;

        for token in &profile_tokens {
            log::info!("[{}] 尝试 Profile Token: {}", self.id, token);
            match tokio::time::timeout(
                Duration::from_secs(2),
                self.get_stream_uri_with_url(&final_media_url, token),
            )
            .await
            {
                Ok(Ok(uri)) => {
                    all_uris.push(uri.uri.clone());
                    if first_uri.is_none() {
                        first_uri = Some(uri);
                    }
                }
                Ok(Err(e)) => log::warn!("[{}] Token {} 失败: {}", self.id, token, e),
                Err(_) => log::warn!("[{}] Token {} 超时", self.id, token),
            }
        }

        if let Some(mut uri) = first_uri {
            uri.media_urls = all_uris.join(",");
            log::info!(
                "[{}] 获取到 {} 个码流: {}",
                self.id,
                all_uris.len(),
                uri.media_urls
            );
            return Ok(uri);
        }

        Err(OnvifError::DeviceResponse {
            status: 500,
            body: "标准ONVIF流程失败".to_string(),
        })
    }

    /// 🎯 使用指定的 Media Service URL 和 Profile Token 获取流地址
    pub async fn get_stream_uri_with_url(
        &self,
        media_url: &str,
        profile_token: &str,
    ) -> Result<StreamUri, OnvifError> {
        log::info!(
            "[{}] GetStreamUri - URL: {}, Token: {}",
            self.id,
            media_url,
            profile_token
        );

        // 1. 无认证
        match self
            .try_get_stream_uri_no_auth(media_url, profile_token)
            .await
        {
            Ok(uri) => return Ok(uri),
            Err(_) => {}
        }
        // 2. Basic Auth
        match self
            .try_get_stream_uri_with_basic_auth(media_url, profile_token)
            .await
        {
            Ok(uri) => return Ok(uri),
            Err(_) => {}
        }
        // 3. WS-Security PasswordDigest（ONVIF标准认证）
        self.try_get_stream_uri_with_ws_digest(media_url, profile_token)
            .await
    }

    /// 无认证尝试 GetStreamUri
    async fn try_get_stream_uri_no_auth(
        &self,
        media_url: &str,
        profile_token: &str,
    ) -> Result<StreamUri, OnvifError> {
        let soap = self.build_get_stream_uri_soap_no_auth(profile_token);

        log::debug!("📄 [{}] GetStreamUri(无认证) 请求", self.id);

        match self
            .client
            .post(media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetStreamUri\"",
            )
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                let status_code = status.as_u16();
                log::info!(
                    "📥 [{}] GetStreamUri(无认证) 响应状态码: {}",
                    self.id,
                    status_code
                );

                let body = res.text().await.unwrap_or_default();

                // 🎯 增强日志：记录 HTTP 500 错误详情
                if status_code == 500 {
                    log::error!(
                        "❌ [{}] GetStreamUri(无认证) 设备返回 HTTP 500 错误!",
                        self.id
                    );
                    log::error!(
                        "❌ [{}] 响应体（前1000字符）: {}",
                        self.id,
                        &body[..body.len().min(1000)]
                    );
                } else if !status.is_success() {
                    log::warn!(
                        "⚠️ [{}] GetStreamUri(无认证) 状态码: {}, 响应体: {}",
                        self.id,
                        status_code,
                        &body[..body.len().min(500)]
                    );
                }

                // 🎯 即使HTTP非200，也尝试解析响应体
                if !body.is_empty() && !body.contains("Sender") {
                    if let Ok(uri) = self.parse_stream_uri(&body) {
                        log::info!("✅ [{}] 获取流地址成功（无认证）", self.id);
                        return Ok(StreamUri {
                            uri: uri.clone(),
                            protocol: "RTSP".to_string(),
                            timeout: "60".to_string(),
                            media_urls: uri,
                        });
                    }
                }

                if status_code == 500 {
                    let error_body = if body.trim().is_empty() {
                        format!("设备内部错误(HTTP 500)，响应体为空")
                    } else {
                        format!(
                            "设备内部错误(HTTP 500)，响应体: {}",
                            &body[..body.len().min(200)]
                        )
                    };
                    return Err(OnvifError::DeviceResponse {
                        status: 500,
                        body: error_body,
                    });
                }
                log::warn!(
                    "[{}] GetStreamUri(无认证) 无法解析, HTTP {}, 响应体(前500字符): {}",
                    self.id,
                    status_code,
                    &body[..body.len().min(500)]
                );
            }
            Err(e) => {
                log::warn!("[{}] GetStreamUri(无认证) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 500,
            body: "GetStreamUri 无认证失败".to_string(),
        })
    }

    /// 使用 Basic Auth 认证尝试 GetStreamUri
    async fn try_get_stream_uri_with_basic_auth(
        &self,
        media_url: &str,
        profile_token: &str,
    ) -> Result<StreamUri, OnvifError> {
        let soap = self.build_get_stream_uri_soap_no_auth(profile_token);

        log::debug!("📄 [{}] GetStreamUri(Basic Auth) 请求", self.id);

        match self
            .client
            .post(media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetStreamUri\"",
            )
            .basic_auth(&self.username, Some(&self.password))
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                if status.is_success() {
                    let body = res.text().await.unwrap_or_default();
                    log::info!("✅ [{}] GetStreamUri(Basic Auth) 成功", self.id);
                    if let Ok(uri) = self.parse_stream_uri(&body) {
                        return Ok(StreamUri {
                            uri: uri.clone(),
                            protocol: "RTSP".to_string(),
                            timeout: "PT30S".to_string(),
                            media_urls: uri,
                        });
                    }
                } else {
                    let body = res.text().await.unwrap_or_default();
                    log::warn!(
                        "⚠️ [{}] GetStreamUri(Basic Auth) 返回错误 {}: {}",
                        self.id,
                        status.as_u16(),
                        &body[..body.len().min(500)]
                    );
                }
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetStreamUri(Basic Auth) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "GetStreamUri Basic Auth 认证失败".to_string(),
        })
    }

    /// 使用 WS-Security PasswordDigest 认证尝试 GetStreamUri（ONVIF标准认证）
    async fn try_get_stream_uri_with_ws_digest(
        &self,
        media_url: &str,
        profile_token: &str,
    ) -> Result<StreamUri, OnvifError> {
        let soap = self.build_get_stream_uri_soap_ws_digest(profile_token);

        log::debug!(
            "📄 [{}] GetStreamUri(Digest) 请求 SOAP（前500字符）: {}",
            self.id,
            &soap[..soap.len().min(500)]
        );

        match self
            .client
            .post(media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetStreamUri\"",
            )
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                let status_code = status.as_u16();
                log::info!(
                    "📥 [{}] GetStreamUri(Digest) 响应状态码: {}",
                    self.id,
                    status_code
                );

                let body = res.text().await.unwrap_or_default();

                // 🎯 增强日志：记录 HTTP 500 错误详情
                if status_code == 500 {
                    log::error!(
                        "❌ [{}] GetStreamUri(Digest) 设备返回 HTTP 500 错误!",
                        self.id
                    );
                    log::error!(
                        "❌ [{}] 响应体（前1000字符）: {}",
                        self.id,
                        &body[..body.len().min(1000)]
                    );
                } else if !status.is_success() {
                    log::warn!(
                        "⚠️ [{}] GetStreamUri(Digest) 状态码: {}, 响应体: {}",
                        self.id,
                        status_code,
                        &body[..body.len().min(500)]
                    );
                }

                // 🎯 即使HTTP非200，也尝试解析响应体
                if !body.is_empty() && !body.contains("Sender") {
                    if let Ok(uri) = self.parse_stream_uri(&body) {
                        log::info!("✅ [{}] 获取流地址成功（PasswordDigest）", self.id);
                        return Ok(StreamUri {
                            uri: uri.clone(),
                            protocol: "RTSP".to_string(),
                            timeout: "60".to_string(),
                            media_urls: uri,
                        });
                    }
                }

                if status_code == 500 {
                    let error_body = if body.trim().is_empty() {
                        format!("设备内部错误(HTTP 500)，响应体为空")
                    } else {
                        format!(
                            "设备内部错误(HTTP 500)，响应体: {}",
                            &body[..body.len().min(200)]
                        )
                    };
                    return Err(OnvifError::DeviceResponse {
                        status: 500,
                        body: error_body,
                    });
                }
                log::warn!(
                    "[{}] GetCapabilities(无认证) 无法解析, HTTP {}, 响应体(前500字符): {}",
                    self.id,
                    status.as_u16(),
                    &body[..body.len().min(500)]
                );
            }
            Err(e) => {
                log::warn!("[{}] GetCapabilities(无认证) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 500,
            body: "GetCapabilities 无认证失败".to_string(),
        })
    }

    /// 降级方案：仅尝试标准ONVIF路径（不扫描端口）

    /// 获取设备的 Profile 列表（使用指定的 Media Service URL）
    pub async fn get_profiles_with_url(&self, media_url: &str) -> Result<Vec<String>, OnvifError> {
        log::info!("🔍 [{}] 调用 GetProfiles: {}", self.id, media_url);

        // 认证方式：无认证 → Basic Auth → PasswordDigest

        // 1. 无认证
        match self.get_profiles_without_auth(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        // 2. Basic Auth
        match self.get_profiles_with_basic_auth(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        // 3. PasswordDigest
        match self.try_get_profiles_with_digest(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "认证失败".to_string(),
        })
    }

    /// 使用 WS-Security PasswordDigest 获取 Profile 列表
    async fn try_get_profiles_with_digest(
        &self,
        media_url: &str,
    ) -> Result<Vec<String>, OnvifError> {
        let soap = self.build_get_profiles_soap_ws_digest();

        log::info!(
            "🔍 [{}] 调用 GetProfiles (PasswordDigest): {}",
            self.id,
            media_url
        );

        match self
            .client
            .post(media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"",
            )
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                if status.is_success() {
                    let body = res.text().await?;
                    log::info!("✅ [{}] GetProfiles (PasswordDigest) 成功", self.id);
                    return Ok(self.parse_profile_tokens(&body));
                } else {
                    let body = res.text().await.unwrap_or_default();
                    log::warn!(
                        "⚠️ [{}] GetProfiles(Digest) 返回错误 {}: {}",
                        self.id,
                        status.as_u16(),
                        &body[..body.len().min(200)]
                    );
                }
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetProfiles(Digest) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "PasswordDigest 认证失败".to_string(),
        })
    }

    /// 使用 WS-Security PasswordText 获取 Profile 列表

    /// 使用 Basic Auth 获取 Profile 列表
    async fn get_profiles_with_basic_auth(&self, media_url: &str) -> Result<Vec<String>, OnvifError> {
        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles />
  </s:Body>
</s:Envelope>"#;

        log::info!("🔍 [{}] 调用 GetProfiles (Basic Auth): {}", self.id, media_url);

        match self
            .client
            .post(media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"",
            )
            .basic_auth(&self.username, Some(&self.password))
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                if status.is_success() {
                    let body = res.text().await?;
                    log::info!("✅ [{}] GetProfiles (Basic Auth) 成功", self.id);
                    return Ok(self.parse_profile_tokens(&body));
                } else {
                    let body = res.text().await.unwrap_or_default();
                    log::warn!(
                        "⚠️ [{}] GetProfiles (Basic Auth) 返回错误 {}: {}",
                        self.id,
                        status.as_u16(),
                        &body[..body.len().min(200)]
                    );
                }
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetProfiles (Basic Auth) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "Basic Auth 认证失败".to_string(),
        })
    }

    /// 不带认证获取 Profile 列表（降级方案）
    async fn get_profiles_without_auth(&self, media_url: &str) -> Result<Vec<String>, OnvifError> {
        let soap_no_auth = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles />
  </s:Body>
</s:Envelope>"#;

        log::info!("🔍 [{}] 调用 GetProfiles (无认证): {}", self.id, media_url);

        match self
            .client
            .post(media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"",
            )
            .body(soap_no_auth)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                if status.is_success() {
                    let body = res.text().await?;
                    log::info!("✅ [{}] GetProfiles (无认证) 成功", self.id);
                    log::info!(
                        "📄 [{}] Profile 响应: {}",
                        self.id,
                        &body[..body.len().min(500)]
                    );
                    return Ok(self.parse_profile_tokens(&body));
                } else {
                    let body = res.text().await.unwrap_or_default();
                    log::warn!(
                        "⚠️ [{}] GetProfiles (无认证) 返回错误 {}: {}",
                        self.id,
                        status.as_u16(),
                        &body[..body.len().min(200)]
                    );
                }
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetProfiles (无认证) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 404,
            body: "GetProfiles 失败".to_string(),
        })
    }

    /// 获取设备的 Profile 列表（旧方法，保留用于兼容性）
    /// 标准 ONVIF 流程：先通过 GetCapabilities 获取 Media 服务地址
    async fn get_profiles(&self) -> Result<Vec<String>, OnvifError> {
        // 步骤 1: 通过 GetCapabilities 获取 Media 服务地址
        let media_url = match self.get_media_service_url().await {
            Ok(url) => {
                log::info!("✅ [{}] 获取到 Media 服务地址: {}", self.id, url);
                url
            }
            Err(e) => {
                log::warn!(
                    "⚠️ [{}] 无法获取 Media 服务地址: {}，尝试使用默认路径",
                    self.id,
                    e
                );
                format!("http://{}:{}/onvif/media_service", self.ip, self.port)
            }
        };

        // 步骤 2: 使用获取到的地址调用 GetProfiles
        //  使用 WS-Security 认证（ONVIF 标准）
        let soap = format!(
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
            self.username, self.password
        );

        log::info!("🔍 [{}] 尝试 GetProfiles: {}", self.id, media_url);

        match self
            .client
            .post(&media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"",
            )
            .body(soap)
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                if status.is_success() {
                    let body = res.text().await?;
                    log::info!("✅ [{}] GetProfiles 成功", self.id);
                    log::info!(
                        "📄 [{}] Profile 响应: {}",
                        self.id,
                        &body[..body.len().min(500)]
                    );
                    return Ok(self.parse_profile_tokens(&body));
                } else {
                    let body = res.text().await.unwrap_or_default();
                    log::warn!(
                        "⚠️ [{}] GetProfiles 返回错误 {}: {}",
                        self.id,
                        status.as_u16(),
                        &body[..body.len().min(200)]
                    );
                }
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetProfiles 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 404,
            body: "GetProfiles 失败".to_string(),
        })
    }

    /// 🎯 步骤1: 获取设备信息 (GetDeviceInfo)
    /// 验证设备可达性和认证信息
    pub async fn get_device_info(&self) -> Result<DeviceInfo, OnvifError> {
        // 尝试多个可能的路径和协议
        let protocols = ["http", "https"];
        let device_paths = [
            "/onvif/device_service",
            "/onvif/device",
            "/cgi-bin/onvif/device_service",
            "/device_service",
            "/onvif/services",
            "/onvif/soap/service",
            "/soap/device_service",
        ];

        for protocol in &protocols {
            for path in &device_paths {
                let url = format!("{}://{}:{}{}", protocol, self.ip, self.port, path);

                // 构建 GetDeviceInfo SOAP 请求（使用 WS-Security 认证）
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
                    xml_escape(&self.username),
                    xml_escape(&self.password)
                );

                match self
                    .client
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
                            let body = res.text().await?;
                            log::debug!(
                                "📄 [{}] GetDeviceInfo 响应: {}",
                                self.id,
                                &body[..body.len().min(500)]
                            );

                            // 解析 XML 提取设备信息
                            if let Some(device_info) = self.parse_device_info(&body) {
                                return Ok(device_info);
                            }
                        } else {
                            log::debug!(
                                "⚠️ [{}] GetDeviceInfo URL {} 返回状态: {}",
                                self.id,
                                url,
                                res.status()
                            );
                        }
                    }
                    Err(e) => {
                        log::debug!("⚠️ [{}] GetDeviceInfo URL {} 请求失败: {}", self.id, url, e);
                    }
                }
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 404,
            body: "无法获取设备信息".to_string(),
        })
    }

    /// 从 GetDeviceInfo 响应中解析设备信息
    fn parse_device_info(&self, xml: &str) -> Option<DeviceInfo> {
        // 查找 <tds:Manufacturer>
        let manufacturer = self
            .extract_xml_tag(xml, "tds:Manufacturer")
            .or_else(|| self.extract_xml_tag(xml, "tt:Manufacturer"))
            .unwrap_or_else(|| "Unknown".to_string());

        // 查找 <tds:Model>
        let model = self
            .extract_xml_tag(xml, "tds:Model")
            .or_else(|| self.extract_xml_tag(xml, "tt:Model"))
            .unwrap_or_else(|| "Unknown".to_string());

        // 查找 <tds:FirmwareVersion>
        let firmware_version = self
            .extract_xml_tag(xml, "tds:FirmwareVersion")
            .or_else(|| self.extract_xml_tag(xml, "tt:FirmwareVersion"))
            .unwrap_or_else(|| "Unknown".to_string());

        // 查找 <tds:SerialNumber>
        let serial_number = self
            .extract_xml_tag(xml, "tds:SerialNumber")
            .or_else(|| self.extract_xml_tag(xml, "tt:SerialNumber"))
            .unwrap_or_else(|| "Unknown".to_string());

        // 查找 <tds:HardwareId>
        let hardware_id = self
            .extract_xml_tag(xml, "tds:HardwareId")
            .or_else(|| self.extract_xml_tag(xml, "tt:HardwareId"))
            .unwrap_or_else(|| "Unknown".to_string());

        Some(DeviceInfo {
            manufacturer,
            model,
            firmware_version,
            serial_number,
            hardware_id,
        })
    }

    /// 辅助方法：从 XML 中提取标签内容
    fn extract_xml_tag(&self, xml: &str, tag: &str) -> Option<String> {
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

    /// 构建 GetCapabilities SOAP 请求（WS-Security）

    /// 构建 GetCapabilities SOAP 请求（无认证）
    fn build_get_capabilities_soap_no_auth(&self) -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#
            .to_string()
    }

    /// 构建 GetStreamUri SOAP 请求（WS-Security）
    /// 构建 GetStreamUri SOAP 请求（WS-Security PasswordDigest - ONVIF标准认证）
    fn build_get_stream_uri_soap_ws_digest(&self, profile_token: &str) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let nonce = tokens.nonce_base64;
        let created = tokens.created;
        let digest = tokens.digest;

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{}</wsse:Nonce>
        <wsu:Created>{}</wsu:Created>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{}</wsse:Password>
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
            xml_escape(&self.username),
            nonce,
            created,
            digest,
            profile_token
        )
    }

    /// 构建 GetProfiles SOAP 请求（WS-Security PasswordDigest）
    fn build_get_profiles_soap_ws_digest(&self) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let nonce = tokens.nonce_base64;
        let created = tokens.created;
        let digest = tokens.digest;

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{}</wsse:Nonce>
        <wsu:Created>{}</wsu:Created>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.username),
            nonce,
            created,
            digest
        )
    }

    /// 构建 GetCapabilities SOAP 请求（WS-Security PasswordDigest）
    fn build_get_capabilities_soap_ws_digest(&self) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let nonce = tokens.nonce_base64;
        let created = tokens.created;
        let digest = tokens.digest;

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{}</wsse:Nonce>
        <wsu:Created>{}</wsu:Created>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <tds:GetCapabilities>
      <tds:Category>All</tds:Category>
    </tds:GetCapabilities>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.username),
            nonce,
            created,
            digest
        )
    }

    /// 构建 GetStreamUri SOAP 请求（无认证）
    fn build_get_stream_uri_soap_no_auth(&self, profile_token: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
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
            profile_token
        )
    }

    /// 构建 GetProfiles SOAP 请求（无认证）
    fn build_get_profiles_soap_no_auth(&self) -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#
            .to_string()
    }

    /// 获取 Media 服务地址（优化版：先GetServices再GetCapabilities，减少组合爆炸）
    pub async fn get_media_service_url(&self) -> Result<String, OnvifError> {
        let port = self.port;
        // 🎯 扩展ONVIF路径列表，覆盖更多设备
        let device_paths = [
            "/onvif/device_service",
            "/onvif/device",
            "/onvif",
            "/onvif/services",
            "/onvif/soap",
            "/device_service",
            "/soap/device_service",
            "/axis-cgi/onvif/services",
            "/ISAPI/onvif/deviceService",
            "/onvif10/device_service",
            "/onvif20/device_service",
        ];

        for path in &device_paths {
            let url = format!("http://{}:{}{}", self.ip, port, path);
            log::info!("[{}] 尝试路径: {}", self.id, url);

            // 1. 先尝试 GetServices (ONVIF 2.0+，更高效)
            match self.try_get_services(&url).await {
                Ok(media_url) => {
                    log::info!("[{}] GetServices成功: {}", self.id, media_url);
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] GetServices失败: {}", self.id, e),
            }

            // 2. 再尝试 GetCapabilities (ONVIF 1.x)
            // 先无认证
            match self.try_get_capabilities_no_auth(&url).await {
                Ok(media_url) => {
                    log::info!("[{}] GetCapabilities(无认证)成功: {}", self.id, media_url);
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] GetCapabilities(无认证)失败: {}", self.id, e),
            }
            // 再Digest认证
            match self.try_get_capabilities_with_ws_digest(&url).await {
                Ok(media_url) => {
                    log::info!("[{}] GetCapabilities(Digest)成功: {}", self.id, media_url);
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] GetCapabilities(Digest)失败: {}", self.id, e),
            }
        }

        // 🎯 尝试HTTPS连接（部分设备强制HTTPS）
        log::info!("[{}] HTTP路径全部失败，尝试HTTPS", self.id);
        for path in &device_paths[..5] {
            // 只尝试前5个常见路径
            let url = format!("https://{}:{}{}", self.ip, port, path);
            log::info!("[{}] 尝试HTTPS路径: {}", self.id, url);

            // 创建不验证证书的客户端（部分设备使用自签名证书）
            let https_client = reqwest::Client::builder()
                .danger_accept_invalid_certs(true)
                .build()
                .map_err(|e| OnvifError::DeviceResponse {
                    status: 500,
                    body: format!("创建HTTPS客户端失败: {}", e),
                })?;

            match self
                .try_get_capabilities_no_auth_with_client(&url, &https_client)
                .await
            {
                Ok(media_url) => {
                    log::info!(
                        "[{}] HTTPS GetCapabilities(无认证)成功: {}",
                        self.id,
                        media_url
                    );
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] HTTPS GetCapabilities(无认证)失败: {}", self.id, e),
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 404,
            body: "无法获取 Media 服务地址".to_string(),
        })
    }

    /// 通过 GetServices 获取 Media 服务地址（ONVIF 2.0+，比GetCapabilities更高效）
    async fn try_get_services(&self, url: &str) -> Result<String, OnvifError> {
        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
  <s:Body>
    <tds:GetServices/>
  </s:Body>
</s:Envelope>"#;

        log::info!("[{}] GetServices 尝试: {}", self.id, url);

        match self
            .client
            .post(url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver10/device/wsdl/GetServices\"",
            )
            .body(soap.to_string())
            .send()
            .await
        {
            Ok(res) => {
                let status = res.status();
                let status_code = status.as_u16();
                let body = res.text().await.unwrap_or_default();
                log::info!("[{}] GetServices 状态码: {}", self.id, status_code);

                if !body.is_empty() {
                    // 尝试解析 Media Service XAddr
                    if let Some(media_url) = self.parse_media_service_url(&body) {
                        log::info!("[{}] GetServices 成功: {}", self.id, media_url);
                        return Ok(media_url);
                    }
                    if let Some(media_url) = self.parse_media_service_url_fallback(&body) {
                        log::info!("[{}] GetServices 备用解析成功: {}", self.id, media_url);
                        return Ok(media_url);
                    }
                }

                log::warn!(
                    "[{}] GetServices 无法解析, HTTP {}, 响应体(前500字符): {}",
                    self.id,
                    status_code,
                    &body[..body.len().min(500)]
                );

                let error_body = if body.trim().is_empty() {
                    format!("GetServices 失败: HTTP {}，设备返回空响应", status_code)
                } else {
                    format!("GetServices 失败: HTTP {}，响应体: {}", status_code, &body[..body.len().min(200)])
                };
                Err(OnvifError::DeviceResponse {
                    status: status_code,
                    body: error_body,
                })
            }
            Err(e) => {
                log::warn!("[{}] GetServices 请求失败: {}", self.id, e);
                Err(OnvifError::DeviceResponse {
                    status: 0,
                    body: format!("请求失败: {}", e),
                })
            }
        }
    }

    /// 无认证尝试 GetCapabilities（很多摄像机不需要认证）
    async fn try_get_capabilities_no_auth(&self, url: &str) -> Result<String, OnvifError> {
        let soap = self.build_get_capabilities_soap_no_auth();

        log::info!("[{}] GetCapabilities(无认证) URL: {}", self.id, url);

        match self
            .client
            .post(url)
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
                let status_code = status.as_u16();
                let body = res.text().await.unwrap_or_default();
                log::info!(
                    "[{}] GetCapabilities(无认证) 状态码: {}",
                    self.id,
                    status_code
                );

                if !body.is_empty() {
                    if let Some(media_url) = self.parse_media_service_url(&body) {
                        log::info!("[{}] GetCapabilities(无认证) 成功: {}", self.id, media_url);
                        return Ok(media_url);
                    }
                    if let Some(media_url) = self.parse_media_service_url_fallback(&body) {
                        log::info!(
                            "[{}] GetCapabilities(无认证) 备用解析成功: {}",
                            self.id,
                            media_url
                        );
                        return Ok(media_url);
                    }
                }

                log::warn!(
                    "[{}] GetCapabilities(无认证) 无法解析, HTTP {}, 响应体(前500字符): {}",
                    self.id,
                    status_code,
                    &body[..body.len().min(500)]
                );

                let error_body = if body.trim().is_empty() {
                    format!("GetCapabilities(无认证) 失败: HTTP {}，设备返回空响应", status_code)
                } else {
                    format!("GetCapabilities(无认证) 失败: HTTP {}，响应体: {}", status_code, &body[..body.len().min(200)])
                };
                Err(OnvifError::DeviceResponse {
                    status: status_code,
                    body: error_body,
                })
            }
            Err(e) => {
                log::warn!("[{}] GetCapabilities(无认证) 请求失败: {}", self.id, e);
                Err(OnvifError::DeviceResponse {
                    status: 0,
                    body: format!("请求失败: {}", e),
                })
            }
        }
    }

    /// 无认证尝试 GetCapabilities（使用自定义客户端，用于HTTPS）
    async fn try_get_capabilities_no_auth_with_client(
        &self,
        url: &str,
        client: &reqwest::Client,
    ) -> Result<String, OnvifError> {
        let soap = self.build_get_capabilities_soap_no_auth();

        log::info!("[{}] GetCapabilities(无认证) URL: {}", self.id, url);

        match client
            .post(url)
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
                let status_code = status.as_u16();
                let body = res.text().await.unwrap_or_default();
                log::info!(
                    "[{}] GetCapabilities(无认证) 状态码: {}",
                    self.id,
                    status_code
                );

                if !body.is_empty() {
                    if let Some(media_url) = self.parse_media_service_url(&body) {
                        log::info!("[{}] GetCapabilities(无认证) 成功: {}", self.id, media_url);
                        return Ok(media_url);
                    }
                    if let Some(media_url) = self.parse_media_service_url_fallback(&body) {
                        log::info!(
                            "[{}] GetCapabilities(无认证) 备用解析成功: {}",
                            self.id,
                            media_url
                        );
                        return Ok(media_url);
                    }
                }

                log::warn!(
                    "[{}] GetCapabilities(无认证) 无法解析, HTTP {}, 响应体(前500字符): {}",
                    self.id,
                    status_code,
                    &body[..body.len().min(500)]
                );

                let error_body = if body.trim().is_empty() {
                    format!("GetCapabilities(无认证) 失败: HTTP {}，设备返回空响应", status_code)
                } else {
                    format!("GetCapabilities(无认证) 失败: HTTP {}，响应体: {}", status_code, &body[..body.len().min(200)])
                };
                Err(OnvifError::DeviceResponse {
                    status: status_code,
                    body: error_body,
                })
            }
            Err(e) => {
                log::warn!("[{}] GetCapabilities(无认证) 请求失败: {}", self.id, e);
                Err(OnvifError::DeviceResponse {
                    status: 0,
                    body: format!("请求失败: {}", e),
                })
            }
        }
    }

    /// 使用 WS-Security PasswordDigest 认证尝试 GetCapabilities
    async fn try_get_capabilities_with_ws_digest(&self, url: &str) -> Result<String, OnvifError> {
        let soap = self.build_get_capabilities_soap_ws_digest();

        match self
            .client
            .post(url)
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
                let status_code = status.as_u16();
                log::info!(
                    "📥 [{}] GetCapabilities(Digest) URL {} 状态码: {}",
                    self.id,
                    url,
                    status_code
                );

                // 🎯 即使HTTP状态码非200，也尝试解析SOAP响应体
                if !body.is_empty() {
                    if body.contains("Fault") && body.contains("Sender") && !body.contains("XAddr")
                    {
                        log::warn!("⚠️ [{}] GetCapabilities(Digest) 收到SOAP Fault", self.id);
                    } else {
                        if let Some(media_url) = self.parse_media_service_url(&body) {
                            log::info!(
                                "✅ [{}] GetCapabilities(Digest) 成功解析Media URL: {}",
                                self.id,
                                media_url
                            );
                            return Ok(media_url);
                        }
                        if let Some(media_url) = self.parse_media_service_url_fallback(&body) {
                            log::info!(
                                "✅ [{}] GetCapabilities(Digest) 备用解析成功: {}",
                                self.id,
                                media_url
                            );
                            return Ok(media_url);
                        }
                    }
                }

                log::warn!(
                    "⚠️ [{}] GetCapabilities(Digest) URL {} 无法解析Media URL, HTTP {}, 响应体(前500字符): {}",
                    self.id,
                    url,
                    status_code,
                    &body[..body.len().min(500)]
                );

                let error_body = if body.trim().is_empty() {
                    format!("GetCapabilities(Digest) 失败: HTTP {}，设备返回空响应", status_code)
                } else {
                    format!("GetCapabilities(Digest) 失败: HTTP {}，响应体: {}", status_code, &body[..body.len().min(200)])
                };
                Err(OnvifError::DeviceResponse {
                    status: status_code,
                    body: error_body,
                })
            }
            Err(e) => {
                log::warn!(
                    "⚠️ [{}] GetCapabilities(Digest) URL {} 请求失败: {}",
                    self.id,
                    url,
                    e
                );
                Err(OnvifError::DeviceResponse {
                    status: 0,
                    body: format!("请求失败: {}", e),
                })
            }
        }
    }

    /// 使用 WS-Security PasswordText 认证尝试 GetCapabilities

    /// 从 GetCapabilities 响应中解析 Media 服务地址
    /// 🎯 使用 roxmltree 正确处理命名空间，避免手工解析的脆弱性
    fn parse_media_service_url(&self, xml: &str) -> Option<String> {
        log::debug!(
            "🔍 [{}] 尝试解析 Media URL，响应长度: {}",
            self.id,
            xml.len()
        );

        // 使用 roxmltree 解析 XML，正确处理命名空间
        match Document::parse(xml) {
            Ok(doc) => {
                // 查找任意命名空间的 Media 元素
                let media = doc.descendants().find(|n| n.has_tag_name("Media"));

                if let Some(media_elem) = media {
                    // 在 Media 元素下查找任意命名空间的 XAddr 元素
                    let xaddr = media_elem.descendants().find(|n| n.has_tag_name("XAddr"));

                    if let Some(xaddr_elem) = xaddr {
                        if let Some(url) = xaddr_elem.text() {
                            let url_trimmed = url.trim();
                            if !url_trimmed.is_empty() && url_trimmed.starts_with("http") {
                                log::info!(
                                    "📍 [{}] ✅ 成功解析 Media 服务地址: {}",
                                    self.id,
                                    url_trimmed
                                );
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
                                log::info!(
                                    "📍 [{}] ✅ 通过全局查找解析到 Media 服务地址: {}",
                                    self.id,
                                    url_trimmed
                                );
                                return Some(url_trimmed.to_string());
                            }
                        }
                    }
                }

                log::warn!(
                    "⚠️ [{}] 未能找到 Media 服务地址，XML 结构可能不标准",
                    self.id
                );
                None
            }
            Err(e) => {
                log::error!("❌ [{}] XML 解析失败: {}", self.id, e);
                // 降级到手工解析作为备选
                self.parse_media_service_url_fallback(xml)
            }
        }
    }

    /// 备用解析方法（当 roxmltree 失败时使用）
    fn parse_media_service_url_fallback(&self, xml: &str) -> Option<String> {
        log::debug!("🔍 [{}] 使用备用解析方法", self.id);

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
                    let media_block =
                        &xml[media_start..media_start + media_end + media_end_tag.len()];

                    if let Some(xaddr_start) = media_block.find(&xaddr_start_tag) {
                        if let Some(xaddr_end) = media_block[xaddr_start..].find(&xaddr_end_tag) {
                            let url = media_block
                                [xaddr_start + xaddr_start_tag.len()..xaddr_start + xaddr_end]
                                .trim();
                            if !url.is_empty() && url.starts_with("http") {
                                log::info!(
                                    "📍 [{}] 通过备用方案解析到 Media 服务地址: {}",
                                    self.id,
                                    url
                                );
                                return Some(url.to_string());
                            }
                        }
                    }
                }
            }
        }

        None
    }

    /// 解析 XML 响应提取流 URI
    /// 🎯 使用 roxmltree 正确处理命名空间，避免手工解析的脆弱性
    fn parse_stream_uri(&self, xml: &str) -> Result<String, OnvifError> {
        log::info!(
            "🔍 [{}] 开始解析流地址响应，响应长度: {}",
            self.id,
            xml.len()
        );

        // 🎯 使用 roxmltree 解析 XML，正确处理命名空间
        match Document::parse(xml) {
            Ok(doc) => {
                // 查找任意命名空间的 Uri 元素
                for node in doc.descendants() {
                    if node.has_tag_name("Uri") {
                        if let Some(uri_str) = node.text() {
                            let mut uri = uri_str.trim().to_string();
                            if !uri.is_empty()
                                && (uri.starts_with("rtsp://") || uri.starts_with("rtsps://"))
                            {
                                // 处理地址
                                uri = self.normalize_rtsp_uri(&uri);
                                log::info!(
                                    "✅ [{}] ✅ 使用 roxmltree 解析到流地址: {}",
                                    self.id,
                                    uri
                                );
                                return Ok(uri);
                            }
                        }
                    }
                }

                // 备选：查找 StreamUri 元素下的内容
                for node in doc.descendants() {
                    if node.has_tag_name("StreamUri") {
                        if let Some(uri_str) = node.text() {
                            let mut uri = uri_str.trim().to_string();
                            if !uri.is_empty()
                                && (uri.starts_with("rtsp://") || uri.starts_with("rtsps://"))
                            {
                                uri = self.normalize_rtsp_uri(&uri);
                                log::info!(
                                    "✅ [{}] ✅ 通过 StreamUri 元素解析到流地址: {}",
                                    self.id,
                                    uri
                                );
                                return Ok(uri);
                            }
                        }
                    }
                }

                log::warn!("⚠️ [{}] roxmltree 未找到 URI，尝试备用方法", self.id);
                self.parse_stream_uri_fallback(xml)
            }
            Err(e) => {
                log::error!("❌ [{}] roxmltree 解析失败: {}，使用备用方法", self.id, e);
                self.parse_stream_uri_fallback(xml)
            }
        }
    }

    /// 备用解析方法（当 roxmltree 失败时使用）
    fn parse_stream_uri_fallback(&self, xml: &str) -> Result<String, OnvifError> {
        log::debug!("🔍 [{}] 使用备用解析方法", self.id);

        // 尝试多种可能的标签格式
        let namespace_prefixes = ["tt", "trt", "ns1", "ns2", "tan", "tas", "wsnt", ""];
        let base_patterns = ["Uri>", "StreamUri>"];

        for prefix in &namespace_prefixes {
            for base in &base_patterns {
                let pattern = if prefix.is_empty() {
                    format!("<{}>", base)
                } else {
                    format!("<{}:{}>", prefix, base)
                };
                if let Some(start) = xml.find(&pattern) {
                    let end_tag = if prefix.is_empty() {
                        format!("</{}>", base)
                    } else {
                        format!("</{}:{}>", prefix, base)
                    };
                    if let Some(end) = xml[start..].find(&end_tag) {
                        let mut uri = xml[start + pattern.len()..start + end].trim().to_string();

                        if !uri.is_empty()
                            && (uri.starts_with("rtsp://") || uri.starts_with("rtsps://"))
                        {
                            uri = self.normalize_rtsp_uri(&uri);
                            log::info!(
                                "✅ [{}] 使用模式 '{}' 解析到流地址: {}",
                                self.id,
                                pattern,
                                uri
                            );
                            return Ok(uri);
                        }
                    }
                }
            }
        }

        // 如果常规解析失败，尝试查找 rtsp:// 开头的 URL
        if let Some(rtsp_start) = xml.find("rtsp://") {
            let uri_end = xml[rtsp_start..]
                .find(|c| c == '"' || c == '<' || c == ' ' || c == '\n')
                .unwrap_or(xml.len() - rtsp_start);
            let mut uri = xml[rtsp_start..rtsp_start + uri_end].trim().to_string();
            uri = self.normalize_rtsp_uri(&uri);

            if !uri.is_empty() {
                log::info!("✅ [{}] 通过 RTSP 关键字匹配找到流地址: {}", self.id, uri);
                return Ok(uri);
            }
        }

        // 尝试查找 rtsps://
        if let Some(rtsp_start) = xml.find("rtsps://") {
            let uri_end = xml[rtsp_start..]
                .find(|c| c == '"' || c == '<' || c == ' ' || c == '\n')
                .unwrap_or(xml.len() - rtsp_start);
            let uri = xml[rtsp_start..rtsp_start + uri_end].trim().to_string();
            if !uri.is_empty() {
                log::info!("✅ [{}] 通过 RTSPS 关键字匹配找到流地址: {}", self.id, uri);
                return Ok(uri);
            }
        }

        log::error!(
            "❌ [{}] 无法从响应中解析流地址。响应内容（前500字符）: {}",
            self.id,
            &xml[..xml.len().min(500)]
        );

        Err(OnvifError::DeviceResponse {
            status: 500,
            body: "无法从响应中解析流地址".to_string(),
        })
    }

    /// 解析 XML 响应提取 Profile Token 列表
    fn parse_profile_tokens(&self, xml: &str) -> Vec<String> {
        let mut tokens = Vec::new();

        // 查找所有 <tt:ProfileToken> 标签
        let mut search_start = 0;
        while let Some(start) = xml[search_start..].find("<tt:ProfileToken>") {
            let abs_start = search_start + start;
            if let Some(end) = xml[abs_start..].find("</tt:ProfileToken>") {
                let token = xml[abs_start + 17..abs_start + end].trim().to_string();
                if !token.is_empty() {
                    tokens.push(token);
                }
                search_start = abs_start + end;
            } else {
                break;
            }
        }

        log::info!(
            "📋 [{}] 找到 {} 个 Profile: {:?}",
            self.id,
            tokens.len(),
            tokens
        );
        tokens
    }

    /// 构建绝对移动 SOAP 请求
    /// 构建带 WSSE PasswordDigest 认证的 PTZ SOAP 请求
    /// 用于 AbsoluteMove / RelativeMove / Stop 等 PTZ 命令
    fn build_ptz_soap_with_wsse(&self, operation: &str, body_xml: &str) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let username = xml_escape(&self.username);

        // 生成 WS-Addressing MessageID
        let msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX)
        );

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"
            xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing">
  <s:Header>
    <wsa:MessageID>{}</wsa:MessageID>
    <wsa:To s:mustUnderstand="1">http://www.onvif.org/ver20/ptz/wsdl</wsa:To>
    <wsa:Action s:mustUnderstand="1">http://www.onvif.org/ver20/ptz/wsdl/{1}</wsa:Action>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{2}</wsse:Username>
        <wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{3}</wsse:Nonce>
        <wsu:Created>{4}</wsu:Created>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{5}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <ptz:{1}>
{6}
    </ptz:{1}>
  </s:Body>
</s:Envelope>"#,
            msg_id,
            operation,
            username,
            tokens.nonce_base64,
            tokens.created,
            tokens.digest,
            body_xml
        )
    }

    /// 从简单 SOAP 请求中提取操作名和 Body 内容，构建 WSSE 版本
    /// 解析 <s:Body><ptz:OperationName>...</ptz:OperationName></s:Body>
    fn build_ptz_soap_with_wsse_from_simple(&self, soap: &str) -> String {
        // 提取操作名（第一个 <ptz:XXX> 标签）
        let operation = if let Some(tag_start) = soap.find("<ptz:") {
            let after_ptz = &soap[tag_start + 5..];
            if let Some(tag_end) = after_ptz.find(|c: char| c == '>' || c == ' ' || c == '/') {
                after_ptz[..tag_end].to_string()
            } else {
                "Unknown".to_string()
            }
        } else {
            "Unknown".to_string()
        };

        // 提取 Body 内容（<s:Body> 和 </s:Body> 之间的所有内容，去掉缩进）
        let body_content = if let Some(body_start) = soap.find("<s:Body>") {
            let after_body = &soap[body_start + 8..];
            if let Some(body_end) = after_body.find("</s:Body>") {
                after_body[..body_end]
                    .trim()
                    .lines()
                    .map(|l| l.trim())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        self.build_ptz_soap_with_wsse(&operation, &body_content)
    }

    /// 🎯 WSSE PasswordText认证（明文密码，某些设备支持）
    fn build_ptz_soap_with_wsse_text(&self, operation: &str, body_xml: &str) -> String {
        let username = xml_escape(&self.username);
        let password = xml_escape(&self.password);

        // 生成 WS-Addressing MessageID
        let msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX)
        );

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"
            xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing">
  <s:Header>
    <wsa:MessageID>{}</wsa:MessageID>
    <wsa:To s:mustUnderstand="1">http://www.onvif.org/ver20/ptz/wsdl</wsa:To>
    <wsa:Action s:mustUnderstand="1">http://www.onvif.org/ver20/ptz/wsdl/{1}</wsa:Action>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{2}</wsse:Username>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordText">{3}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <ptz:{1}>
{4}
    </ptz:{1}>
  </s:Body>
</s:Envelope>"#,
            msg_id,
            operation,
            username,
            password,
            body_xml
        )
    }

    /// 从简单 SOAP 请求构建 WSSE PasswordText 版本
    fn build_ptz_soap_with_wsse_text_from_simple(&self, soap: &str) -> String {
        let operation = if let Some(tag_start) = soap.find("<ptz:") {
            let after_ptz = &soap[tag_start + 5..];
            if let Some(tag_end) = after_ptz.find(|c: char| c == '>' || c == ' ' || c == '/') {
                after_ptz[..tag_end].to_string()
            } else {
                "Unknown".to_string()
            }
        } else {
            "Unknown".to_string()
        };

        let body_content = if let Some(body_start) = soap.find("<s:Body>") {
            let after_body = &soap[body_start + 8..];
            if let Some(body_end) = after_body.find("</s:Body>") {
                after_body[..body_end]
                    .trim()
                    .lines()
                    .map(|l| l.trim())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        self.build_ptz_soap_with_wsse_text(&operation, &body_content)
    }

    fn build_absolute_move_soap(&self, pan: f64, tilt: f64, zoom: f64) -> String {
        // 动态生成 WS-Addressing MessageID 防重放
        let msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX)
        );

        let speed_val = (self.ptz_speed).clamp(0.1, 2.0);

        // wsa:To 使用实际 PTZ 服务地址（而非硬编码 /onvif/ptz_service）
        let ptz_to_url = self.get_ptz_url();

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:wsa="http://www.w3.org/2005/08/addressing"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Header>
    <wsa:Action>http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove</wsa:Action>
    <wsa:MessageID>{}</wsa:MessageID>
    <wsa:To>{}</wsa:To>
  </s:Header>
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}" space="http://www.onvif.org/ver10/tptz/PanTiltSpaces/PositionGenericSpace"/>
        <tt:Zoom x="{}" space="http://www.onvif.org/ver10/tptz/ZoomSpaces/PositionGenericSpace"/>
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}" space="http://www.onvif.org/ver10/tptz/PanTiltSpaces/VelocityGenericSpace"/>
        <tt:Zoom x="{}" space="http://www.onvif.org/ver10/tptz/ZoomSpaces/VelocityGenericSpace"/>
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
            msg_id, ptz_to_url, xml_escape(&self.profile_token), pan, tilt, zoom, speed_val, speed_val, speed_val
        )
    }

    /// 获取所有预置位列表 (GetPresets)
    pub async fn get_presets(&self) -> Result<Vec<PresetInfo>, OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:GetPresets>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
    </ptz:GetPresets>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        // 发送请求并尝试解析响应（更可靠）
        let urls = self.get_ptz_urls();
        let mut results: Vec<PresetInfo> = Vec::new();

        for url in &urls {
            log::info!("[{}] 发送 GetPresets 到 {}", self.id, url);
            let res = self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", "\"http://www.onvif.org/ver20/ptz/wsdl/GetPresets\"")
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.clone())
                .send()
                .await;

            match res {
                Ok(resp) => {
                    if resp.status().is_success() {
                        let body = resp.text().await.unwrap_or_default();
                        // 解析简单的 Preset 列表
                        let doc = Document::parse(&body).ok();
                        if let Some(doc) = doc {
                            for node in doc.descendants().filter(|n| n.has_tag_name("Preset")) {
                                let token = node
                                    .descendants()
                                    .find(|n| n.has_tag_name("Token") || n.has_tag_name("presetToken"))
                                    .and_then(|n| n.text())
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_else(|| "".to_string());

                                let name = node
                                    .descendants()
                                    .find(|n| n.has_tag_name("Name") || n.has_tag_name("presetName"))
                                    .and_then(|n| n.text())
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_else(|| token.clone());

                                // 位置解析（可选）
                                let pan = node
                                    .descendants()
                                    .find(|n| n.has_tag_name("Pan") || n.has_tag_name("pan"))
                                    .and_then(|n| n.text())
                                    .and_then(|s| s.parse::<f64>().ok())
                                    .unwrap_or(0.0);
                                let tilt = node
                                    .descendants()
                                    .find(|n| n.has_tag_name("Tilt") || n.has_tag_name("tilt"))
                                    .and_then(|n| n.text())
                                    .and_then(|s| s.parse::<f64>().ok())
                                    .unwrap_or(0.0);
                                let zoom = node
                                    .descendants()
                                    .find(|n| n.has_tag_name("Zoom") || n.has_tag_name("zoom"))
                                    .and_then(|n| n.text())
                                    .and_then(|s| s.parse::<f64>().ok())
                                    .unwrap_or(1.0);

                                if !token.is_empty() {
                                    results.push(PresetInfo {
                                        token,
                                        name,
                                        pan,
                                        tilt,
                                        zoom,
                                    });
                                }
                            }
                        }

                        if !results.is_empty() {
                            log::info!("[{}] 解析到 {} 个预置位", self.id, results.len());
                            return Ok(results);
                        }
                    }
                }
                Err(e) => {
                    log::debug!("[{}] GetPresets 请求到 {} 失败: {}", self.id, url, e);
                }
            }
        }

        // 如果所有尝试都没有解析到预置位，返回空列表但不报错
        log::info!("[{}] 未能解析到预置位，返回空列表", self.id);
        Ok(Vec::new())
    }

    /// 设置预置位 (SetPreset)
    pub async fn set_preset(&self, preset_name: &str) -> Result<String, OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:SetPreset>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:PresetName>{}</ptz:PresetName>
    </ptz:SetPreset>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token),
            xml_escape(preset_name)
        );

        self.send_ptz_soap(&soap).await?;
        log::info!("[{}] SetPreset 请求已发送: {}", self.id, preset_name);

        // 尝试使用当前时间戳生成唯一 token（部分设备会返回真实 token，但多数返回空）
        let token = format!("preset_{}_{}", preset_name, chrono::Utc::now().timestamp());
        Ok(token)
    }

    /// 删除预置位 (RemovePreset)
    pub async fn remove_preset(&self, preset_token: &str) -> Result<(), OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:RemovePreset>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:PresetToken>{}</ptz:PresetToken>
    </ptz:RemovePreset>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token),
            xml_escape(preset_token)
        );

        self.send_ptz_soap(&soap).await
    }

    /// 设置/更新云台速度 (ptz_speed 单位为相对速度，范围 0.1 - 2.0)
    pub fn set_ptz_speed(&mut self, speed: f64) {
        self.ptz_speed = speed.clamp(0.1, 2.0);
        log::info!("[{}] PTZ 速度已设置为 {}", self.id, self.ptz_speed);
    }

    /// 获取当前云台速度
    pub fn get_ptz_speed(&self) -> f64 {
        self.ptz_speed
    }

    pub fn get_ptz_ranges(&self) -> &PtzRanges {
        &self.ptz_ranges
    }

    /// 获取 AI 跟踪区域
    pub fn get_ai_tracking_region(&self) -> Option<AiTrackingRegion> {
        self.ai_tracking_region
    }

    /// 获取 AI 跟踪是否启用
    pub fn is_ai_tracking_enabled(&self) -> bool {
        self.ai_tracking_enabled
    }

    /// 获取 AI 跟踪目标类型
    pub fn get_ai_target_type(&self) -> &str {
        &self.ai_target_type
    }

    /// 设置 Tilt 方向反转
    pub fn set_invert_tilt(&mut self, invert: bool) {
        self.invert_tilt = invert;
        log::info!("[{}] Tilt 方向反转已设置为 {}", self.id, self.invert_tilt);
    }

    /// 设置 Pan 方向反转
    pub fn set_invert_pan(&mut self, invert: bool) {
        self.invert_pan = invert;
        log::info!("[{}] Pan 方向反转已设置为 {}", self.id, self.invert_pan);
    }

    /// 设置 PTZ 坐标系范围
    /// pan_min/max: 水平角度范围（如 -170.0 ~ 170.0）
    /// tilt_min/max: 垂直角度范围（如 -60.0 ~ 60.0）
    /// zoom_min/max: 变焦范围（如 1.0 ~ 20.0）
    /// pan_tilt_space_uri: AbsolutePanTiltPositionSpace 的 URI
    /// zoom_space_uri: AbsoluteZoomPositionSpace 的 URI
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

    /// 获取 Tilt 方向反转设置
    pub fn get_invert_tilt(&self) -> bool {
        self.invert_tilt
    }

    /// 获取 Pan 方向反转设置
    pub fn get_invert_pan(&self) -> bool {
        self.invert_pan
    }

    /// 应用 Tilt 方向反转
    fn apply_tilt_inversion(&self, tilt: f64) -> f64 {
        if self.invert_tilt {
            -tilt
        } else {
            tilt
        }
    }

    /// 应用 Pan 方向反转
    fn apply_pan_inversion(&self, pan: f64) -> f64 {
        if self.invert_pan {
            -pan
        } else {
            pan
        }
    }

    // ========== 巡航功能 ==========

    /// 获取当前位置 (GetStatus)
    pub async fn get_current_position(&self) -> Result<PositionInfo, OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:GetStatus>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
    </ptz:GetStatus>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        let urls = self.get_ptz_urls();
        for url in &urls {
            log::debug!("[{}] 发送 GetStatus 到 {}", self.id, url);
            let res = self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", "\"http://www.onvif.org/ver20/ptz/wsdl/GetStatus\"")
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.clone())
                .send()
                .await;

            match res {
                Ok(resp) => {
                    if resp.status().is_success() {
                        let body = resp.text().await.unwrap_or_default();
                        if let Some(pos) = self.parse_position_from_xml(&body) {
                            return Ok(pos);
                        }
                    }
                }
                Err(e) => {
                    log::debug!("[{}] GetStatus 请求到 {} 失败: {}", self.id, url, e);
                }
            }
        }

        // 如果 GetStatus 失败，返回默认位置
        log::warn!("[{}] GetStatus 失败，返回默认位置", self.id);
        Ok(PositionInfo {
            pan: 0.0,
            tilt: 0.0,
            zoom: 1.0,
        })
    }

    /// 解析 GetStatus 响应中的位置信息
    fn parse_position_from_xml(&self, xml: &str) -> Option<PositionInfo> {
        let doc = Document::parse(xml).ok()?;

        let mut pan = 0.0f64;
        let mut tilt = 0.0f64;
        let mut zoom = 1.0f64;

        // 查找 PAN-TILT 位置
        for node in doc.descendants() {
            if node.has_tag_name("PanTilt") {
                if let Some(p) = node.attribute("x").or_else(|| node.attribute("pan")) {
                    pan = p.parse().unwrap_or(0.0);
                }
                if let Some(t) = node.attribute("y").or_else(|| node.attribute("tilt")) {
                    tilt = t.parse().unwrap_or(0.0);
                }
                // 尝试从子元素获取
                for child in node.descendants() {
                    if child.has_tag_name("x") || child.has_tag_name("Pan") {
                        if let Some(v) = child.text().and_then(|t| t.parse::<f64>().ok()) {
                            pan = v;
                        }
                    }
                    if child.has_tag_name("y") || child.has_tag_name("Tilt") {
                        if let Some(v) = child.text().and_then(|t| t.parse::<f64>().ok()) {
                            tilt = v;
                        }
                    }
                }
            }
            if node.has_tag_name("Zoom") {
                if let Some(z) = node.attribute("x").or_else(|| node.attribute("zoom")) {
                    zoom = z.parse().unwrap_or(1.0);
                }
                if let Some(z) = node.text().and_then(|t| t.parse::<f64>().ok()) {
                    zoom = z;
                }
            }
        }

        Some(PositionInfo { pan, tilt, zoom })
    }

    /// 开始巡航 - 基于 ONVIF GotoPreset 序列实现
    /// 巡航原理：按预设路径中的预置位序列，依次调用 GotoPreset 移动到每个点
    pub async fn start_cruise(
        &self,
        cruise_name: &str,
        cruise_path: &[String],
    ) -> Result<(), OnvifError> {
        log::info!(
            "[{}] 🚢 开始巡航: {}，路径点数: {}",
            self.id,
            cruise_name,
            cruise_path.len()
        );

        // 如果路径为空，尝试使用已有的预置位
        if cruise_path.is_empty() {
            let presets = self.get_presets().await?;
            if presets.is_empty() {
                return Err(OnvifError::DeviceResponse {
                    status: 400,
                    body: "没有可用的预置位用于巡航".to_string(),
                });
            }
            log::info!("[{}] 巡航路径为空，使用所有 {} 个预置位", self.id, presets.len());
            for preset in &presets {
                if let Err(e) = self.goto_preset(&preset.token).await {
                    log::warn!("[{}] 巡航跳过预置位 {}: {}", self.id, preset.token, e);
                }
                // 等待移动完成
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
            return Ok(());
        }

        // 按路径中指定的预置位依次移动
        for (i, preset_token) in cruise_path.iter().enumerate() {
            log::info!(
                "[{}] 巡航步骤 {}/{}: 移动到预置位 {}",
                self.id,
                i + 1,
                cruise_path.len(),
                preset_token
            );
            if let Err(e) = self.goto_preset(preset_token).await {
                log::warn!(
                    "[{}] 巡航步骤 {} 失败 (预置位 {}): {}",
                    self.id,
                    i + 1,
                    preset_token,
                    e
                );
                // 继续下一个点而不是中断
                continue;
            }
            // 等待移动到位（根据速度调整等待时间）
            let wait_secs = (3.0 / self.ptz_speed).max(1.0) as u64;
            tokio::time::sleep(std::time::Duration::from_secs(wait_secs)).await;
        }

        log::info!("[{}] 🚢 巡航 {} 单次循环完成", self.id, cruise_name);
        Ok(())
    }

    /// 停止巡航 - 调用 PTZ Stop 即可中断当前移动
    pub async fn stop_cruise(&self) -> Result<(), OnvifError> {
        log::info!("[{}] 🛑 停止巡航", self.id);
        self.stop().await
    }

    // ========== AI 自动跟踪功能 ==========

    /// 启用AI自动跟踪（应用层模式）
    /// 实现方式：标记跟踪状态 + 停止PTZ移动
    /// 实际的视觉检测和PTZ控制由应用层的 AiTracker 模块完成
    /// 状态管理由 PtzDeviceManager 的 ai_states 处理
    pub async fn start_ai_tracking(
        &self,
        target_type: &str,
    ) -> Result<(), OnvifError> {
        log::info!(
            "[{}] 🎯 启用AI自动跟踪（应用层模式），目标类型: {}",
            self.id,
            target_type
        );

        self.stop().await?;

        log::info!("[{}] ✅ AI跟踪已启用（应用层模式）", self.id);
        Ok(())
    }

    /// 停止AI自动跟踪（应用层模式）
    /// 实现方式：标记跟踪状态 + 停止PTZ移动
    /// 状态管理由 PtzDeviceManager 的 ai_states 处理
    pub async fn stop_ai_tracking(&self) -> Result<(), OnvifError> {
        log::info!("[{}] 🛑 停止AI自动跟踪（应用层模式）", self.id);

        self.stop().await?;

        log::info!("[{}] ✅ AI跟踪已停止（应用层模式）", self.id);
        Ok(())
    }

    /// 设置AI跟踪区域（应用层模式）
    /// 区域坐标使用归一化值 (0-100)
    /// 仅记录区域到设备配置，不再发送 ONVIF SetConfiguration
    /// 状态管理由 PtzDeviceManager 的 ai_states 处理
    pub async fn set_ai_tracking_region(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Result<(), OnvifError> {
        log::info!(
            "[{}] 🎯 设置AI跟踪区域（应用层模式）: x={}, y={}, w={}, h={}",
            self.id, x, y, width, height
        );

        log::info!(
            "[{}] ✅ AI跟踪区域已记录（应用层模式）",
            self.id
        );
        Ok(())
    }

    /// 更新AI跟踪目标类型（应用层模式）
    /// 仅记录目标类型到设备配置
    /// 状态管理由 PtzDeviceManager 的 ai_states 处理
    pub async fn update_ai_target(&self, target_type: &str) -> Result<(), OnvifError> {
        log::info!("[{}] 🎯 更新AI跟踪目标类型（应用层模式）: {}", self.id, target_type);

        log::info!("[{}] ✅ AI跟踪目标类型已记录（应用层模式）", self.id);
        Ok(())
    }

    // ========== 聚焦控制 (Imaging 服务) ==========

    /// 获取 Imaging 服务地址
    /// 优先使用缓存，否则通过 GetCapabilities 检测
    async fn get_imaging_url(&self) -> Result<String, OnvifError> {
        if let Some(ref cached) = self.imaging_service_url {
            return Ok(fix_ptz_url_port(cached));
        }

        // 通过 GetCapabilities 检测 Imaging 服务地址
        let device_url = format!("http://{}:{}{}", self.ip, self.port,
            self.onvif_path.as_deref().unwrap_or("/onvif/device_service"));

        let soap = self.build_get_capabilities_soap_no_auth();
        let response = self.client
            .post(&device_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .body(soap)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() {
            let error_body = if body.trim().is_empty() {
                format!("GetCapabilities 失败: HTTP {}，设备返回空响应", status)
            } else {
                format!("GetCapabilities 失败: HTTP {}，响应体: {}", status, &body[..body.len().min(200)])
            };
            return Err(OnvifError::DeviceResponse {
                status: status.as_u16(),
                body: error_body,
            });
        }

        // 解析 Imaging 服务地址
        let imaging_url = self.parse_imaging_service_url(&body).unwrap_or_else(|| {
            // 降级：使用设备地址拼接标准 Imaging 路径
            format!("http://{}:{}/onvif/Imaging", self.ip, self.port)
        });

        log::info!("[{}] 🔍 Imaging 服务地址: {}", self.id, imaging_url);
        Ok(imaging_url)
    }

    /// 从 GetCapabilities 响应中解析 Imaging 服务地址
    fn parse_imaging_service_url(&self, xml: &str) -> Option<String> {
        match Document::parse(xml) {
            Ok(doc) => {
                // 查找 Imaging 元素
                let imaging = doc.descendants().find(|n| n.has_tag_name("Imaging"));
                if let Some(imaging_elem) = imaging {
                    let xaddr = imaging_elem.descendants().find(|n| n.has_tag_name("XAddr"));
                    if let Some(xaddr_elem) = xaddr {
                        if let Some(url) = xaddr_elem.text() {
                            let url_trimmed = url.trim();
                            if !url_trimmed.is_empty() && url_trimmed.starts_with("http") {
                                log::info!("[{}] ✅ 解析到 Imaging 服务地址: {}", self.id, url_trimmed);
                                return Some(url_trimmed.to_string());
                            }
                        }
                    }
                }
                None
            }
            Err(_) => {
                // 降级：手工解析
                let imaging_start = xml.find("<Imaging>")
                    .or_else(|| xml.find("<tt:Imaging>"))
                    .or_else(|| xml.find("<trt:Imaging>"))?;
                let xaddr_start = xml[imaging_start..].find("<XAddr>")
                    .or_else(|| xml[imaging_start..].find("<tt:XAddr>"))?;
                let content_start = imaging_start + xaddr_start + "<XAddr>".len();
                let xaddr_end = xml[content_start..].find("</XAddr>")?;
                let url = xml[content_start..content_start + xaddr_end].trim().to_string();
                if !url.is_empty() && url.starts_with("http") {
                    log::info!("[{}] ✅ 备用解析到 Imaging 服务地址: {}", self.id, url);
                    Some(url)
                } else {
                    None
                }
            }
        }
    }

    /// 获取 Video Source Token
    /// 通过 GetVideoSources 获取第一个视频源的 token
    async fn get_video_source_token(&self) -> Result<String, OnvifError> {
        if let Some(ref token) = self.video_source_token {
            return Ok(token.clone());
        }

        let media_url = if let Some(ref cached) = self.media_service_url {
            fix_ptz_url_port(cached)
        } else {
            format!("http://{}:{}/onvif/Media", self.ip, self.port)
        };

        // 方法1: 尝试 GetVideoSources
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetVideoSources/>
  </s:Body>
</s:Envelope>"#
        );

        let soap_action = "\"http://www.onvif.org/ver10/media/wsdl/GetVideoSources\"";

        let response = self.client
            .post(&media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", soap_action)
            .basic_auth(&self.username, Some(&self.password))
            .body(soap)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if status.is_success() {
            if let Some(token) = self.parse_video_source_token(&body) {
                log::info!("[{}] ✅ 获取到 VideoSource token: {}", self.id, token);
                return Ok(token);
            }
        }

        // 方法2: 从 GetProfiles 中提取 VideoSourceToken
        // Profile -> VideoSourceConfiguration -> SourceToken (这才是正确的 VideoSourceToken)
        log::info!("[{}] ⚠️ GetVideoSources 失败，尝试从 GetProfiles 获取 VideoSourceToken", self.id);
        if let Some(token) = self.get_video_source_token_from_profiles().await {
            return Ok(token);
        }

        // 方法3: 使用通用默认值
        log::warn!("[{}] ⚠️ 无法获取 VideoSource token，使用默认值", self.id);
        Ok("0".to_string())
    }

    /// 从 GetVideoSources 响应中解析 VideoSource token
    fn parse_video_source_token(&self, xml: &str) -> Option<String> {
        match Document::parse(xml) {
            Ok(doc) => {
                let source = doc.descendants().find(|n| n.has_tag_name("VideoSource"))?;
                if let Some(token) = source.attribute("token") {
                    if !token.is_empty() {
                        return Some(token.to_string());
                    }
                }
                None
            }
            Err(_) => {
                // 降级：手工解析 token 属性
                let source_start = xml.find("<VideoSource")
                    .or_else(|| xml.find("<tt:VideoSource"))?;
                let after = &xml[source_start..];
                let token_start = after.find("token=\"")?;
                let token_content_start = source_start + token_start + "token=\"".len();
                let token_end = xml[token_content_start..].find('"')?;
                let token = xml[token_content_start..token_content_start + token_end].to_string();
                if !token.is_empty() {
                    Some(token)
                } else {
                    None
                }
            }
        }
    }

    /// 从 GetProfiles 响应中提取 VideoSourceToken
    async fn get_video_source_token_from_profiles(&self) -> Option<String> {
        let media_url = if let Some(ref cached) = self.media_service_url {
            fix_ptz_url_port(cached)
        } else {
            format!("http://{}:{}/onvif/Media", self.ip, self.port)
        };

        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#;

        let soap_action = "\"http://www.onvif.org/ver10/media/wsdl/GetProfiles\"";

        if let Ok(response) = self.client
            .post(&media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", soap_action)
            .basic_auth(&self.username, Some(&self.password))
            .body(soap.to_string())
            .send()
            .await
        {
            if response.status().is_success() {
                if let Ok(body) = response.text().await {
                    if let Some(token) = self.parse_video_source_token_from_profiles(&body) {
                        log::info!("[{}] ✅ 从 GetProfiles 获取到 VideoSourceToken: {}", self.id, token);
                        return Some(token);
                    }
                }
            }
        }

        None
    }

    /// 从 GetProfiles XML 中解析 VideoSourceToken
    fn parse_video_source_token_from_profiles(&self, xml: &str) -> Option<String> {
        match roxmltree::Document::parse(xml) {
            Ok(doc) => {
                for node in doc.descendants() {
                    if node.has_tag_name("VideoSourceConfiguration") || node.has_tag_name("tt:VideoSourceConfiguration") {
                        for child in node.descendants() {
                            if child.has_tag_name("SourceToken") || child.has_tag_name("tt:SourceToken") {
                                if let Some(token) = child.text() {
                                    let trimmed = token.trim();
                                    if !trimmed.is_empty() {
                                        return Some(trimmed.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
                None
            }
            Err(_) => {
                if let Ok(re) = regex::Regex::new(r#"<VideoSourceConfiguration[^>]*>.*?<SourceToken[^>]*>([^<]+)</SourceToken>"#) {
                    if let Some(caps) = re.captures(xml) {
                        if let Some(m) = caps.get(1) {
                            let token = m.as_str().trim();
                            if !token.is_empty() {
                                return Some(token.to_string());
                            }
                        }
                    }
                }
                None
            }
        }
    }

    /// 发送 Imaging 服务 SOAP 请求（支持多路径重试 + 认证降级）
    async fn send_imaging_soap(&self, soap: &str) -> Result<(), OnvifError> {
        let imaging_url = self.get_imaging_url().await?;
        let urls = vec![
            imaging_url.clone(),
            format!("http://{}:{}/onvif/Imaging", self.ip, self.port),
            format!("http://{}:{}/onvif/imaging", self.ip, self.port),
        ];

        let mut last_error = None;

        // 从 SOAP 中提取操作名
        let operation = if let Some(tag_start) = soap.find("<timg:") {
            let after_ns = &soap[tag_start + 6..];
            if let Some(tag_end) = after_ns.find(|c: char| c == '>' || c == ' ' || c == '/') {
                after_ns[..tag_end].to_string()
            } else {
                "Unknown".to_string()
            }
        } else {
            "Unknown".to_string()
        };

        let soap_action = format!("\"http://www.onvif.org/ver20/imaging/wsdl/{}\"", operation);

        for url in &urls {
            // 策略1: Basic Auth
            log::info!("[{}] 尝试 Imaging SOAP (Basic Auth, operation={}): {}", self.id, operation, url);
            let res = match self.client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", &soap_action)
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.to_string())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] Imaging SOAP(Basic Auth) 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some(format!("连接失败(Basic Auth): {}", e));
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                log::info!("✅ [{}] Imaging 指令执行成功(Basic Auth) (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::info!("[{}] Imaging SOAP(Basic Auth) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);
            last_error = Some(body);

            // 策略2: WSSE PasswordDigest (401 时)
            if status.as_u16() == 401 {
                let wsse_soap = self.build_imaging_soap_with_wsse_from_simple(soap);
                log::info!("[{}] 尝试 Imaging SOAP (WSSE): {}", self.id, url);
                if let Ok(wsse_res) = self.client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header("SOAPAction", &soap_action)
                    .body(wsse_soap)
                    .send()
                    .await
                {
                    let wsse_status = wsse_res.status();
                    if wsse_status.is_success() {
                        log::info!("✅ [{}] Imaging 指令执行成功(WSSE) (url: {})", self.id, url);
                        return Ok(());
                    }
                    let wsse_body = wsse_res.text().await.unwrap_or_default();
                    log::info!("[{}] Imaging SOAP(WSSE) 失败 ({}): {}", self.id, wsse_status, &wsse_body[..wsse_body.len().min(200)]);
                    last_error = Some(wsse_body);
                }
            }
        }

        let body = last_error.unwrap_or_else(|| "所有 Imaging 路径均失败".to_string());

        // 处理空错误消息的情况
        let error_body = if body.trim().is_empty() {
            "Imaging操作失败，设备返回空响应".to_string()
        } else {
            body
        };

        log::error!("❌ [{}] Imaging 失败: {}", self.id, error_body);
        Err(OnvifError::DeviceResponse {
            status: 500,
            body: error_body,
        })
    }

    /// 构建带 WSSE PasswordDigest 认证的 Imaging SOAP 请求
    fn build_imaging_soap_with_wsse_from_simple(&self, soap: &str) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let username = xml_escape(&self.username);

        // 提取操作名
        let operation = if let Some(tag_start) = soap.find("<timg:") {
            let after = &soap[tag_start + 6..];
            if let Some(end) = after.find(|c: char| c == '>' || c == ' ' || c == '/') {
                after[..end].to_string()
            } else {
                "Unknown".to_string()
            }
        } else {
            "Unknown".to_string()
        };

        // 提取 Body 内容
        let body_content = if let Some(body_start) = soap.find("<s:Body>") {
            let after = &soap[body_start + 8..];
            if let Some(body_end) = after.find("</s:Body>") {
                after[..body_end].trim().lines().map(|l| l.trim()).collect::<Vec<_>>().join("\n")
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let _msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs(),
            fastrand::u64(0..u64::MAX), fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX), fastrand::u64(0..u64::MAX)
        );

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema"
            xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd"
            xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">
  <s:Header>
    <wsse:Security s:mustUnderstand="1">
      <wsse:UsernameToken>
        <wsse:Username>{}</wsse:Username>
        <wsse:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{}</wsse:Nonce>
        <wsu:Created>{}</wsu:Created>
        <wsse:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{}</wsse:Password>
      </wsse:UsernameToken>
    </wsse:Security>
  </s:Header>
  <s:Body>
    <timg:{}>
{}
    </timg:{}>
  </s:Body>
</s:Envelope>"#,
            username, tokens.nonce_base64, tokens.created, tokens.digest,
            operation, body_content, operation
        )
    }

    /// 连续聚焦 (Imaging ContinuousFocus)
    /// speed: [-1.0, 1.0]，正=远焦(Far)，负=近焦(Near)
    pub async fn start_focus(&self, speed: f64) -> Result<(), OnvifError> {
        let s = speed.clamp(-1.0, 1.0);
        let video_source_token = self.get_video_source_token().await?;

        log::info!("[{}] 🔍 StartFocus - speed={}, videoSourceToken={}", self.id, s, video_source_token);

        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <timg:Move>
      <timg:VideoSourceToken>{}</timg:VideoSourceToken>
      <timg:Focus>
        <tt:Continuous>
          <tt:Speed>{}</tt:Speed>
        </tt:Continuous>
      </timg:Focus>
    </timg:Move>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&video_source_token), s
        );

        self.send_imaging_soap(&soap).await
    }

    /// 停止聚焦
    pub async fn stop_focus(&self) -> Result<(), OnvifError> {
        let video_source_token = self.get_video_source_token().await?;

        log::info!("[{}] 🔍 StopFocus - videoSourceToken={}", self.id, video_source_token);

        // 发送速度为 0 的 Move 命令来停止聚焦
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <timg:Move>
      <timg:VideoSourceToken>{}</timg:VideoSourceToken>
      <timg:Focus>
        <tt:Continuous>
          <tt:Speed>0</tt:Speed>
        </tt:Continuous>
      </timg:Focus>
    </timg:Move>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&video_source_token)
        );

        self.send_imaging_soap(&soap).await
    }

    /// 设置自动/手动聚焦模式
    /// auto_mode: true=自动聚焦, false=手动聚焦
    pub async fn set_auto_focus(&self, auto_mode: bool) -> Result<(), OnvifError> {
        let video_source_token = self.get_video_source_token().await?;

        log::info!("[{}] 🔍 SetAutoFocus - auto={}, videoSourceToken={}", self.id, auto_mode, video_source_token);

        // 通过 SetImagingSettings 设置 AutoFocusMode
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <timg:SetImagingSettings>
      <timg:VideoSourceToken>{}</timg:VideoSourceToken>
      <timg:ImagingSettings>
        <tt:Focus>
          <tt:AutoFocusMode>{}</tt:AutoFocusMode>
        </tt:Focus>
      </timg:ImagingSettings>
    </timg:SetImagingSettings>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&video_source_token),
            if auto_mode { "AUTO" } else { "MANUAL" }
        );

        self.send_imaging_soap(&soap).await
    }

    // ========== 标准 GotoHomePosition ==========

    /// 标准 ONVIF GotoHomePosition
    /// 优先尝试标准 GotoHomePosition 命令，失败则降级为 AbsoluteMove(0,0,1)
    pub async fn goto_home_position(&self) -> Result<(), OnvifError> {
        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <ptz:GotoHomePosition>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
    </ptz:GotoHomePosition>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        log::info!("[{}] 🏠 GotoHomePosition 尝试标准命令", self.id);

        match self.send_ptz_soap(&soap).await {
            Ok(()) => {
                log::info!("[{}] ✅ GotoHomePosition 成功", self.id);
                Ok(())
            }
            Err(e) => {
                log::warn!("[{}] ⚠️ GotoHomePosition 失败({}), 降级为 AbsoluteMove(0,0,1)", self.id, e);
                // 降级为 AbsoluteMove(0, 0, 1.0)
                self.absolute_move(0.0, 0.0, 1.0).await
            }
        }
    }

    /// 设置 Imaging 服务地址（外部调用设置缓存）
    pub fn set_imaging_url(&mut self, url: Option<String>) {
        self.imaging_service_url = url;
    }

    /// 设置 Video Source Token（外部调用设置缓存）
    pub fn set_video_source_token(&mut self, token: Option<String>) {
        self.video_source_token = token;
    }

    /// 🎯 自动探测镜头视场角 (FOV)
    /// 通过 ONVIF GetVideoSourceConfigurations 获取传感器尺寸和焦距，计算 FOV
    /// FOV = 2 * arctan(sensor_size / 2 / focal_length)
    /// 探测失败时返回 None，调用方使用默认值
    pub async fn detect_fov(&self) -> Option<(f64, f64)> {
        log::info!("[{}] 🔍 开始探测镜头 FOV...", self.id);

        let media_url = if let Some(ref cached) = self.media_service_url {
            fix_ptz_url_port(cached)
        } else {
            format!("http://{}:{}/onvif/Media", self.ip, self.port)
        };

        // 调用 GetVideoSourceConfigurations
        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetVideoSourceConfigurations/>
  </s:Body>
</s:Envelope>"#;

        let soap_action = "\"http://www.onvif.org/ver10/media/wsdl/GetVideoSourceConfigurations\"";

        let response = match self.client
            .post(&media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", soap_action)
            .basic_auth(&self.username, Some(&self.password))
            .body(soap.to_string())
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                log::warn!("[{}] GetVideoSourceConfigurations 请求失败: {}", self.id, e);
                return None;
            }
        };

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() {
            log::warn!("[{}] GetVideoSourceConfigurations HTTP {} ({} bytes)", self.id, status, body.len());
            return None;
        }

        // 尝试从响应中解析传感器尺寸
        let (sensor_width, sensor_height) = match self.parse_sensor_dimensions(&body) {
            Some(dims) => {
                log::info!("[{}] ✅ 解析到传感器尺寸: {}x{} um", self.id, dims.0, dims.1);
                dims
            }
            None => {
                log::info!("[{}] GetVideoSourceConfigurations 未包含传感器尺寸信息", self.id);
                return None;
            }
        };

        // 尝试获取焦距 (通过 GetImagingSettings)
        let focal_length = match self.get_focal_length().await {
            Some(fl) => {
                log::info!("[{}] ✅ 获取到焦距: {} um", self.id, fl);
                fl
            }
            None => {
                log::info!("[{}] 无法获取焦距，FOV 探测失败", self.id);
                return None;
            }
        };

        // FOV = 2 * arctan(sensor_dim / 2 / focal_length) * (180 / PI)
        let hfov_rad = 2.0 * (sensor_width / 2.0 / focal_length).atan();
        let vfov_rad = 2.0 * (sensor_height / 2.0 / focal_length).atan();
        let hfov_deg = hfov_rad.to_degrees();
        let vfov_deg = vfov_rad.to_degrees();

        // 合理性校验：FOV 应在 10°~180° 之间
        if hfov_deg < 10.0 || hfov_deg > 180.0 || vfov_deg < 10.0 || vfov_deg > 180.0 {
            log::warn!("[{}] FOV 计算结果异常: hfov={:.1}° vfov={:.1}°，放弃使用", self.id, hfov_deg, vfov_deg);
            return None;
        }

        log::info!("[{}] ✅ FOV 探测成功: hfov={:.1}°, vfov={:.1}°", self.id, hfov_deg, vfov_deg);
        Some((hfov_deg, vfov_deg))
    }

    /// 从 GetVideoSourceConfigurations 响应中解析传感器尺寸 (单位: um)
    /// ONVIF VideoSourceConfiguration 可包含 SensorDimension 元素
    fn parse_sensor_dimensions(&self, xml: &str) -> Option<(f64, f64)> {
        match Document::parse(xml) {
            Ok(doc) => {
                // 查找 SensorDimension 节点 (ONVIF Profile S 扩展)
                let sensor = doc.descendants()
                    .find(|n| n.has_tag_name("SensorDimension") || n.has_tag_name("tt:SensorDimension"));

                if let Some(sensor_node) = sensor {
                    let width = sensor_node.attribute("Width")
                        .and_then(|v| v.parse::<f64>().ok());
                    let height = sensor_node.attribute("Height")
                        .and_then(|v| v.parse::<f64>().ok());

                    if let (Some(w), Some(h)) = (width, height) {
                        if w > 0.0 && h > 0.0 {
                            return Some((w, h));
                        }
                    }
                }

                // 备选：查找 Bounds 元素
                let bounds = doc.descendants()
                    .find(|n| n.has_tag_name("Bounds") || n.has_tag_name("tt:Bounds"));

                if let Some(bounds_node) = bounds {
                    let width = bounds_node.attribute("width")
                        .or_else(|| bounds_node.attribute("Width"))
                        .and_then(|v| v.parse::<f64>().ok());
                    let height = bounds_node.attribute("height")
                        .or_else(|| bounds_node.attribute("Height"))
                        .and_then(|v| v.parse::<f64>().ok());

                    if let (Some(w), Some(h)) = (width, height) {
                        if w > 0.0 && h > 0.0 {
                            return Some((w, h));
                        }
                    }
                }

                None
            }
            Err(_) => {
                // 降级：正则解析
                if let Ok(re) = regex::Regex::new(
                    r#"SensorDimension[^>]*Width="([0-9.]+)"[^>]*Height="([0-9.]+)""#
                ) {
                    if let Some(caps) = re.captures(xml) {
                        if let (Some(w), Some(h)) = (caps.get(1), caps.get(2)) {
                            if let (Ok(w_val), Ok(h_val)) = (w.as_str().parse::<f64>(), h.as_str().parse::<f64>()) {
                                if w_val > 0.0 && h_val > 0.0 {
                                    return Some((w_val, h_val));
                                }
                            }
                        }
                    }
                }
                None
            }
        }
    }

    /// 通过 GetImagingSettings 获取焦距 (单位: um)
    /// 注意：大多数 ONVIF 设备不返回焦距信息，此方法成功率有限
    async fn get_focal_length(&self) -> Option<f64> {
        let video_source_token = self.get_video_source_token().await.ok()?;

        let imaging_url = self.get_imaging_url().await.ok()?;

        let soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:timg="http://www.onvif.org/ver20/imaging/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <timg:GetImagingSettings>
      <timg:VideoSourceToken>{}</timg:VideoSourceToken>
    </timg:GetImagingSettings>
  </s:Body>
</s:Envelope>"#,
            video_source_token
        );

        let soap_action = "\"http://www.onvif.org/ver20/imaging/wsdl/GetImagingSettings\"";

        let response = self.client
            .post(&imaging_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header("SOAPAction", soap_action)
            .basic_auth(&self.username, Some(&self.password))
            .body(soap)
            .send()
            .await
            .ok()?;

        if !response.status().is_success() {
            return None;
        }

        let body = response.text().await.unwrap_or_default();

        // 尝试从响应中解析焦距
        match Document::parse(&body) {
            Ok(doc) => {
                // 查找 FocalLength 或 FocalLengthInMicron
                for node in doc.descendants() {
                    let tag = node.tag_name().name();
                    if tag == "FocalLength" || tag == "FocalLengthInMicron" {
                        if let Some(text) = node.text() {
                            if let Ok(val) = text.trim().parse::<f64>() {
                                if val > 0.0 {
                                    return Some(val);
                                }
                            }
                        }
                    }
                }
                None
            }
            Err(_) => {
                // 降级：正则
                if let Ok(re) = regex::Regex::new(r"<(?:tt:)?FocalLength[^>]*>([0-9.]+)</(?:tt:)?FocalLength>") {
                    if let Some(caps) = re.captures(&body) {
                        if let Some(m) = caps.get(1) {
                            if let Ok(val) = m.as_str().trim().parse::<f64>() {
                                if val > 0.0 {
                                    return Some(val);
                                }
                            }
                        }
                    }
                }
                None
            }
        }
    }
}

/// 预置位信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PresetInfo {
    pub token: String,
    pub name: String,
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}

/// 🎯 位置信息 (从 GetStatus 获取)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PositionInfo {
    pub pan: f64,
    pub tilt: f64,
    pub zoom: f64,
}
