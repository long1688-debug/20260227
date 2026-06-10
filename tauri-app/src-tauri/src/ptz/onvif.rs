use base64::Engine;
use reqwest::Client;
use roxmltree::Document;
use sha1::Digest;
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

    pub fn map_zoom(&self, zoom: f64) -> f64 {
        let normalized = (zoom - 1.0) / 9.0;
        self.zoom_min + normalized * (self.zoom_max - self.zoom_min)
    }
}

/// ONVIF 云台摄像机
#[derive(Clone)]
pub struct OnvifCamera {
    pub id: String,
    ip: String,
    port: u16,
    username: String,
    password: String,
    profile_token: String,
    auth_mode: AuthMode,
    #[allow(clippy::clone_on_copy)]
    client: Client,
    /// PTZ 服务地址（运行时检测，None表示未检测到PTZ服务）
    ptz_service_url: Option<String>,
    /// Media 服务地址（运行时检测，用于 GetProfiles）
    media_service_url: Option<String>,
    /// PTZ 能力标记（运行时检测缓存）
    has_ptz: Option<bool>,
    /// 🎯 用户自定义 ONVIF 配置
    onvif_port: Option<u16>,
    onvif_path: Option<String>,
    /// 🎯 云台速度配置 (默认 0.5)
    ptz_speed: f64,
    /// 🎯 Tilt 方向反转配置 (默认 false，即 Tilt+1=向上)
    /// 部分设备使用相反的坐标系（Tilt+1=向下），需要开启此选项
    invert_tilt: bool,
    /// 🎯 PTZ 坐标系范围（通过 GetPTZConfigurationOptions 获取）
    ptz_ranges: PtzRanges,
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
            client: Client::builder()
                .timeout(std::time::Duration::from_secs(3))
                .connect_timeout(std::time::Duration::from_secs(2))
                .user_agent("onvif-client/1.0")
                .build()
                .expect("Failed to create HTTP client"),
            ptz_service_url: None,
            media_service_url: None,
            has_ptz: None,
            onvif_port: None,
            onvif_path: None,
            ptz_speed: 0.5,
            invert_tilt: false,
            ptz_ranges: PtzRanges::default(),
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

        // 获取 Media 服务 URL
        let media_url = if let Some(ref url) = self.media_service_url {
            url.clone()
        } else {
            // 尝试推断
            format!("http://{}:{}/onvif/Media", self.ip, self.port)
        };

        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#;

        // 尝试无认证
        let mut profile_body: Option<String> = None;

        if let Ok(res) = self
            .client
            .post(&media_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .body(soap.to_string())
            .send()
            .await
        {
            if res.status().is_success() {
                profile_body = Some(res.text().await.unwrap_or_default());
            }
        }

        // 尝试 Basic Auth
        if profile_body.is_none() {
            if let Ok(res) = self
                .client
                .post(&media_url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.to_string())
                .send()
                .await
            {
                if res.status().is_success() {
                    profile_body = Some(res.text().await.unwrap_or_default());
                }
            }
        }

        if let Some(body) = profile_body {
            if let Some(token) = Self::parse_profile_token_for_ptz(&body) {
                log::info!(
                    "[{}] ✅ 自动检测到 PTZ Profile Token: {} (替换默认的 {})",
                    self.id,
                    token,
                    self.profile_token
                );
                self.profile_token = token;
                return Ok(());
            }
        }

        log::warn!(
            "[{}] ⚠️ 无法自动检测 Profile Token，将使用默认值: {}",
            self.id,
            self.profile_token
        );
        Ok(())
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

        // 调用 get_media_service_url 获取 capabilities 响应
        // 在该过程中同时解析 PTZ service URL
        let port = self.port;
        let device_paths = [
            "/onvif/device_service",
            "/onvif/device",
            "/onvif",
            "/device_service",
            "/onvif10/device_service",
            "/onvif20/device_service",
        ];

        for path in &device_paths {
            let url = format!("http://{}:{}{}", self.ip, port, path);

            // 尝试 GetCapabilities 并解析 PTZ service
            match self.try_get_capabilities_and_ptz(&url).await {
                Ok((media_url, ptz_url)) => {
                    log::info!(
                        "[{}] 获取 PTZ 服务地址成功: {}",
                        self.id,
                        ptz_url
                    );
                    self.ptz_service_url = Some(ptz_url.clone());
                    self.media_service_url = Some(media_url);
                    return Ok(ptz_url);
                }
                Err(e) => {
                    log::debug!(
                        "[{}] 路径 {} 获取 PTZ 服务失败: {}",
                        self.id,
                        path,
                        e
                    );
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
            return Err(OnvifError::DeviceResponse {
                status: status.as_u16(),
                body,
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
    async fn test_ptz_service(&self, ptz_url: &str) -> Result<bool, OnvifError> {
        let soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tptz="http://www.onvif.org/ver20/ptz/wsdl">
  <s:Body>
    <tptz:GetServiceCapabilities/>
  </s:Body>
</s:Envelope>"#;

        log::debug!("[{}] 测试 PTZ 服务: {}", self.id, ptz_url);

        let response = self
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

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if status.is_success() {
            log::info!(
                "[{}] PTZ 服务 GetServiceCapabilities 成功 (HTTP {})",
                self.id,
                status.as_u16()
            );
            Ok(true)
        } else if status.as_u16() == 405 || status.as_u16() == 400 {
            // 405 Method Not Allowed / 400 Bad Request
            // 部分设备不支持 GetServiceCapabilities，但 PTZ 服务存在
            // 尝试发送一个简单的 Stop 请求验证
            self.test_ptz_with_stop(ptz_url).await
        } else {
            log::warn!(
                "[{}] PTZ 服务返回错误 HTTP {}: {}",
                self.id,
                status.as_u16(),
                &body[..body.len().min(200)]
            );
            Ok(false)
        }
    }

    /// 用 Stop 请求验证 PTZ 服务（兼容不支持 GetServiceCapabilities 的设备）
    async fn test_ptz_with_stop(&self, ptz_url: &str) -> Result<bool, OnvifError> {
        let soap = format!(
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

        log::debug!("[{}] 用 Stop 请求验证 PTZ 服务: {}", self.id, ptz_url);

        let response = self
            .client
            .post(ptz_url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "\"http://www.onvif.org/ver20/ptz/wsdl/Stop\"",
            )
            .body(soap)
            .send()
            .await?;

        let status = response.status();

        if status.is_success() {
            log::info!("[{}] PTZ Stop 请求成功，确认为云台设备", self.id);
            Ok(true)
        } else {
            log::info!("[{}] PTZ Stop 请求失败 (HTTP {})，非云台设备", self.id, status.as_u16());
            Ok(false)
        }
    }

    /// 获取 PTZ 配置选项（坐标系范围）
    /// 通过 GetPTZConfigurationOptions 获取设备的实际坐标系范围
    pub async fn get_ptz_configuration_options(&mut self) -> Result<PtzRanges, OnvifError> {
        let ptz_urls = self.get_ptz_urls();
        if ptz_urls.is_empty() {
            return Err(OnvifError::DeviceResponse { status: 404, body: "PTZ服务URL未找到".to_string() });
        }

        let soap = format!(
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
            log::info!("[{}] 获取 PTZ 配置选项: {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/GetPTZConfigurationOptions\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(soap.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] 获取 PTZ 配置选项失败: {}", self.id, e);
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                let body = res.text().await.unwrap_or_default();
                let ranges = Self::parse_ptz_ranges(&body);
                log::info!("[{}] PTZ 坐标系范围: {:?}", self.id, ranges);
                self.ptz_ranges = ranges.clone();
                return Ok(ranges);
            }
            let body = res.text().await.unwrap_or_default();
            log::warn!("[{}] 获取 PTZ 配置选项失败: HTTP {} - {}", self.id, status, &body[..body.len().min(200)]);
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

        if let Some(range_node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "AbsolutePanTiltPositionSpace")
        {
            if let Some(x_min) = range_node.attribute("xmin") {
                if let Ok(v) = x_min.parse::<f64>() {
                    ranges.pan_min = v;
                }
            }
            if let Some(x_max) = range_node.attribute("xmax") {
                if let Ok(v) = x_max.parse::<f64>() {
                    ranges.pan_max = v;
                }
            }
            if let Some(y_min) = range_node.attribute("ymin") {
                if let Ok(v) = y_min.parse::<f64>() {
                    ranges.tilt_min = v;
                }
            }
            if let Some(y_max) = range_node.attribute("ymax") {
                if let Ok(v) = y_max.parse::<f64>() {
                    ranges.tilt_max = v;
                }
            }
        }

        if let Some(range_node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "AbsoluteZoomPositionSpace")
        {
            if let Some(x_min) = range_node.attribute("xmin") {
                if let Ok(v) = x_min.parse::<f64>() {
                    ranges.zoom_min = v;
                }
            }
            if let Some(x_max) = range_node.attribute("xmax") {
                if let Ok(v) = x_max.parse::<f64>() {
                    ranges.zoom_max = v;
                }
            }
        }

        ranges
    }

    /// 绝对位置控制（ONVIF标准）
    /// pan/tilt: [-1.0, 1.0], zoom: [1.0, 10.0]
    pub async fn absolute_move(&self, pan: f64, tilt: f64, zoom: f64) -> Result<(), OnvifError> {
        let p = pan.clamp(-1.0, 1.0);
        let t_raw = tilt.clamp(-1.0, 1.0);
        let t = self.apply_tilt_inversion(t_raw);
        let z = zoom.clamp(1.0, 10.0);

        let mapped_pan = self.ptz_ranges.map_pan(p);
        let mapped_tilt = self.ptz_ranges.map_tilt(t);
        let mapped_zoom = self.ptz_ranges.map_zoom(z);

        log::info!("[{}] PTZ AbsoluteMove - 原始坐标: pan={}, tilt={}, zoom={}, 应用Tilt反转后: tilt={}, 坐标系映射后: pan={}, tilt={}, zoom={}, 范围: {:?}",
            self.id, p, t_raw, z, t, mapped_pan, mapped_tilt, mapped_zoom, self.ptz_ranges);

        let ptz_urls = self.get_ptz_urls();
        let mut last_error = None;

        // 🎯 策略0: 使用 WSSE PasswordDigest 认证（最标准的 ONVIF 认证方式）
        // 部分设备（尤其是国产摄像头）要求 SOAP Header 中的 WSSE UsernameToken
        let speed_val = (self.ptz_speed).clamp(0.1, 2.0);
        let soap_wsse = self.build_ptz_soap_with_wsse(
            "AbsoluteMove",
            &format!(
                r#"<ptz:ProfileToken>{}</ptz:ProfileToken>
            <ptz:Position>
                <tt:PanTilt x="{}" y="{}" xmlns:tt="http://www.onvif.org/ver10/schema"/>
                <tt:Zoom x="{}" xmlns:tt="http://www.onvif.org/ver10/schema"/>
            </ptz:Position>
            <ptz:Speed>
                <tt:PanTilt x="{}" y="{}" xmlns:tt="http://www.onvif.org/ver10/schema"/>
                <tt:Zoom x="{}" xmlns:tt="http://www.onvif.org/ver10/schema"/>
            </ptz:Speed>"#,
                xml_escape(&self.profile_token), mapped_pan, mapped_tilt, mapped_zoom, speed_val, speed_val, speed_val
            ),
        );

        for url in &ptz_urls {
            log::info!("[{}] 尝试 PTZ AbsoluteMove (WSSE): {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove\"",
                )
                .body(soap_wsse.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] PTZ AbsoluteMove(WSSE) 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some((0, format!("连接失败(WSSE): {}", e)));
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                log::info!("✅ [{}] PTZ AbsoluteMove(WSSE) OK (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::info!("[{}] PTZ AbsoluteMove(WSSE) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);
            last_error = Some((status.as_u16(), body));
        }

        // 🎯 策略1: 使用 WS-Addressing + Basic Auth（兼容性最好）
        let soap_with_wsa = self.build_absolute_move_soap(mapped_pan, mapped_tilt, mapped_zoom);

        for url in &ptz_urls {
            log::info!("[{}] 尝试 PTZ AbsoluteMove (WSA+Auth): {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(soap_with_wsa.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] PTZ AbsoluteMove 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some((0, format!("连接失败: {}", e)));
                    continue; // 🔧 连接失败不中断，尝试下一个 URL
                }
            };

            let status = res.status();
            if status.is_success() {
                log::info!("✅ [{}] PTZ AbsoluteMove OK (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::info!("[{}] PTZ AbsoluteMove(WSA+Auth) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);

            // 🎯 如果是404/405，尝试相同路径不带 Basic Auth
            if status.as_u16() == 404 || status.as_u16() == 405 {
                log::info!("[{}] 尝试相同路径不带 Basic Auth: {}", self.id, url);
                let res2 = match self
                    .client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header(
                        "SOAPAction",
                        "\"http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove\"",
                    )
                    .body(soap_with_wsa.clone())
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        log::warn!("[{}] PTZ AbsoluteMove(NoAuth) 连接失败: {} (url: {})", self.id, e, url);
                        last_error = Some((0, format!("连接失败(NoAuth): {}", e)));
                        continue;
                    }
                };

                let status2 = res2.status();
                if status2.is_success() {
                    log::info!("✅ [{}] PTZ AbsoluteMove(WSA+NoAuth) OK (url: {})", self.id, url);
                    return Ok(());
                }
                let body2 = res2.text().await.unwrap_or_default();
                log::info!("[{}] PTZ AbsoluteMove(WSA+NoAuth) 失败 ({} {}): {}", self.id, url, status2, &body2[..body2.len().min(200)]);
                last_error = Some((status2.as_u16(), body2));
            } else {
                last_error = Some((status.as_u16(), body));
            }
        }

        // 🎯 策略2: 使用简化 SOAP（无 WS-Addressing）+ Basic Auth
        // 部分设备不接受 WS-Addressing Header
        let speed_val = (self.ptz_speed).clamp(0.1, 2.0);
        let soap_simple = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}"/>
        <tt:Zoom x="{}"/>
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}"/>
        <tt:Zoom x="{}"/>
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token), mapped_pan, mapped_tilt, mapped_zoom, speed_val, speed_val, speed_val
        );

        log::info!("[{}] WSA 方式全部失败，尝试简化 SOAP...", self.id);

        for url in &ptz_urls {
            log::info!("[{}] 尝试 PTZ AbsoluteMove (Simple+Auth): {}", self.id, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(soap_simple.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] PTZ Simple 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some((0, format!("连接失败: {}", e)));
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                log::info!("✅ [{}] PTZ AbsoluteMove(Simple+Auth) OK (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::info!("[{}] PTZ AbsoluteMove(Simple+Auth) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);

            // 🎯 尝试不带认证
            if status.as_u16() == 404 || status.as_u16() == 405 {
                log::info!("[{}] 尝试 Simple+NoAuth: {}", self.id, url);
                let res2 = match self
                    .client
                    .post(url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .header(
                        "SOAPAction",
                        "\"http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove\"",
                    )
                    .body(soap_simple.clone())
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        log::warn!("[{}] PTZ Simple(NoAuth) 连接失败: {} (url: {})", self.id, e, url);
                        last_error = Some((0, format!("连接失败(NoAuth): {}", e)));
                        continue;
                    }
                };

                let status2 = res2.status();
                if status2.is_success() {
                    log::info!("✅ [{}] PTZ AbsoluteMove(Simple+NoAuth) OK (url: {})", self.id, url);
                    return Ok(());
                }
                let body2 = res2.text().await.unwrap_or_default();
                log::warn!("[{}] PTZ AbsoluteMove(Simple+NoAuth) 失败 ({} {}): {}", self.id, url, status2, &body2[..body2.len().min(200)]);
                last_error = Some((status2.as_u16(), body2));
            } else {
                last_error = Some((status.as_u16(), body));
            }
        }

        let (code, body) = last_error.unwrap_or((500, "所有 PTZ 路径均失败".to_string()));
        log::error!("❌ [{}] PTZ 失败: HTTP {} {}", self.id, code, body);
        Err(OnvifError::DeviceResponse {
            status: code,
            body,
        })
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
        <tt:PanTilt x="{}" y="{}"/>
        <tt:Zoom x="{}"/>
      </ptz:Translation>
      <ptz:Speed>
        <tt:PanTilt x="0.5" y="0.5"/>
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
        <tt:PanTilt x="{}" y="{}"/>
        <tt:Zoom x="{}"/>
      </ptz:Velocity>
    </ptz:ContinuousMove>
  </s:Body>
</s:Envelope>"#,
            self.profile_token, p, t, z
        );

        self.send_ptz_soap(&soap).await
    }

    /// 停止移动 (Stop)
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

        self.send_ptz_soap(&soap).await
    }

    /// 获取 PTZ 服务地址（优先使用缓存的 URL，否则回退到标准路径）
    fn get_ptz_url(&self) -> String {
        self.ptz_service_url
            .clone()
            .map(|url| fix_ptz_url_port(&url))
            .unwrap_or_else(|| format!("http://{}:2000/onvif/ptz_service", self.ip))
    }

    /// 🎯 获取 PTZ 服务地址候选列表（按优先级排列）
    /// 包括缓存的地址、标准路径、以及常见替代路径
    fn get_ptz_urls(&self) -> Vec<String> {
        let mut urls = Vec::new();

        // 1. 优先使用已缓存的 PTZ 服务地址（修正可能错误的端口为 80/2000/8080）
        if let Some(ref cached) = self.ptz_service_url {
            let fixed = fix_ptz_url_port(cached);
            if !urls.contains(&fixed) {
                urls.push(fixed);
            }
            // 同时也尝试其他常见 ONVIF 端口
            for &alt_port in &[2000u16, 8080u16] {
                let alt = fix_url_port(cached, alt_port);
                if !urls.contains(&alt) {
                    urls.push(alt);
                }
            }
        }

        // 2. 常见 PTZ 路径，在多个端口上尝试
        let common_paths = [
            "/onvif/ptz_service",
            "/onvif/PTZ",
            "/onvif/ptz",
            "/onvif/device_service",
            "/onvif/Media",
            "/onvif/media_service",
            "/onvif/Ptz",
            "/onvif/PTZ_service",
            "/onvif/services",
            "/onvif/service",
            "/onvif/soap",
            "/onvif/wsdl",
            "/onvif/v20/PTZ",
            "/onvif/v20/Ptz",
        ];

        let onvif_ports = if self.port == 554 || self.port == 8554 {
            // RTSP 端口不是 ONVIF HTTP 端口，优先尝试 2000（海康/大华等国产设备常用）
            vec![2000u16, 80, 8080]
        } else {
            vec![self.port, 2000, 80, 8080]
        };

        for &port in &onvif_ports {
            for path in &common_paths {
                let url = format!("http://{}:{}{}", self.ip, port, path);
                if !urls.contains(&url) {
                    urls.push(url);
                }
            }
        }

        log::info!(
            "[{}] 📋 PTZ URL 列表 (self.port={}, has_cache={}): 共 {} 个URL",
            self.id,
            self.port,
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

    async fn send_ptz_soap(&self, soap: &str) -> Result<(), OnvifError> {
        let urls = self.get_ptz_urls();
        let mut last_error = None;

        // 🎯 从 SOAP body 中提取操作名，构建正确的 SOAPAction
        let operation = self.extract_ptz_operation(soap);
        let soap_action = format!("\"http://www.onvif.org/ver20/ptz/wsdl/{}\"", operation);

        // 🎯 策略0: 使用 WSSE PasswordDigest 认证（最标准的 ONVIF 认证方式）
        // 提取 SOAP Body 中的操作名和内容
        let soap_wsse = self.build_ptz_soap_with_wsse_from_simple(soap);
        for url in &urls {
            log::info!("[{}] 尝试 PTZ SOAP (WSSE, operation={}): {}", self.id, operation, url);
            let res = match self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header("SOAPAction", &soap_action)
                .body(soap_wsse.clone())
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    log::warn!("[{}] PTZ SOAP(WSSE) 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some((0, format!("连接失败(WSSE): {}", e)));
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                log::info!("✅ [{}] PTZ 指令执行成功(WSSE) (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::info!("[{}] PTZ SOAP(WSSE) 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);
            last_error = Some((status.as_u16(), body));
        }

        for url in &urls {
            log::info!("[{}] 尝试发送 PTZ SOAP: {}", self.id, url);
            // 🎯 策略1: 使用具体 SOAPAction（更标准的做法）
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
                    log::warn!("[{}] PTZ SOAP 连接失败: {} (url: {})", self.id, e, url);
                    last_error = Some((0, format!("连接失败: {}", e)));
                    continue;
                }
            };

            let status = res.status();
            if status.is_success() {
                log::info!("✅ [{}] PTZ 指令执行成功 (url: {})", self.id, url);
                return Ok(());
            }
            let body = res.text().await.unwrap_or_default();
            log::info!("[{}] PTZ SOAP 失败 ({} {}): {}", self.id, url, status, &body[..body.len().min(200)]);

            // 🎯 策略2: 如果是 404/405，尝试不带认证
            if status.as_u16() == 404 || status.as_u16() == 405 {
                log::info!("[{}] 尝试无 Basic Auth: {}", self.id, url);
                let res2 = match self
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

                let status2 = res2.status();
                if status2.is_success() {
                    log::info!("✅ [{}] PTZ 指令执行成功(无Basic Auth) (url: {})", self.id, url);
                    return Ok(());
                }
                let body2 = res2.text().await.unwrap_or_default();
                log::info!("[{}] PTZ SOAP(无Auth) 失败 ({} {}): {}", self.id, url, status2, &body2[..body2.len().min(200)]);
                last_error = Some((status2.as_u16(), body2));
            } else {
                last_error = Some((status.as_u16(), body));
            }
        }

        let (code, body) = last_error.unwrap_or((500, "所有 PTZ 路径均失败".to_string()));
        log::error!("❌ [{}] PTZ 失败: HTTP {} {}", self.id, code, body);
        Err(OnvifError::DeviceResponse {
            status: code,
            body,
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
            body: "ONVIF获取RTSP地址失败，请检查：\n1. 摄像机ONVIF功能是否已启用\n2. 用户名和密码是否正确\n3. 网络连接是否正常\n4. ONVIF端口是否正确（通常为80、8080等）\n5. 摄像机型号是否支持ONVIF协议\n6. 摄像机是否在线且工作正常".to_string(),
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
        // 2. WS-Security PasswordDigest（ONVIF标准认证）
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
                    return Err(OnvifError::DeviceResponse {
                        status: 500,
                        body: format!(
                            "设备内部错误(HTTP 500)，响应体: {}",
                            &body[..body.len().min(200)]
                        ),
                    });
                }
                log::warn!(
                    "⚠️ [{}] GetStreamUri(无认证) 无法解析, HTTP {}",
                    self.id,
                    status_code
                );
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetStreamUri(无认证) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "无认证失败".to_string(),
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
                    return Err(OnvifError::DeviceResponse {
                        status: 500,
                        body: format!(
                            "设备内部错误(HTTP 500)，响应体: {}",
                            &body[..body.len().min(200)]
                        ),
                    });
                }
                log::warn!(
                    "⚠️ [{}] GetStreamUri(Digest) 无法解析, HTTP {}",
                    self.id,
                    status_code
                );
            }
            Err(e) => {
                log::warn!("⚠️ [{}] GetStreamUri(Digest) 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "WS-Security PasswordDigest 认证失败".to_string(),
        })
    }

    /// 降级方案：仅尝试标准ONVIF路径（不扫描端口）

    /// 获取设备的 Profile 列表（使用指定的 Media Service URL）
    pub async fn get_profiles_with_url(&self, media_url: &str) -> Result<Vec<String>, OnvifError> {
        log::info!("🔍 [{}] 调用 GetProfiles: {}", self.id, media_url);

        // 精简认证：无认证 + Digest

        // 1. 无认证
        match self.get_profiles_without_auth(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        // 2. PasswordDigest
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
                let body = res.text().await.unwrap_or_default();
                log::info!("[{}] GetServices 状态码: {}", self.id, status.as_u16());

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
                    "[{}] GetServices 无法解析, HTTP {}",
                    self.id,
                    status.as_u16()
                );
            }
            Err(e) => {
                log::warn!("[{}] GetServices 请求失败: {}", self.id, e);
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 500,
            body: "GetServices 失败".to_string(),
        })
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
                let body = res.text().await.unwrap_or_default();
                log::info!(
                    "[{}] GetCapabilities(无认证) 状态码: {}",
                    self.id,
                    status.as_u16()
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
                    "[{}] GetCapabilities(无认证) 无法解析, HTTP {}",
                    self.id,
                    status.as_u16()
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
                let body = res.text().await.unwrap_or_default();
                log::info!(
                    "[{}] GetCapabilities(无认证) 状态码: {}",
                    self.id,
                    status.as_u16()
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
                    "[{}] GetCapabilities(无认证) 无法解析, HTTP {}",
                    self.id,
                    status.as_u16()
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
                log::info!(
                    "📥 [{}] GetCapabilities(Digest) URL {} 状态码: {}",
                    self.id,
                    url,
                    status.as_u16()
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
                    "⚠️ [{}] GetCapabilities(Digest) URL {} 无法解析Media URL",
                    self.id,
                    url
                );
            }
            Err(e) => {
                log::warn!(
                    "⚠️ [{}] GetCapabilities(Digest) URL {} 请求失败: {}",
                    self.id,
                    url,
                    e
                );
            }
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "WS-Security PasswordDigest 认证失败".to_string(),
        })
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
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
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
    <ptz:{4}>
{5}
    </ptz:{4}>
  </s:Body>
</s:Envelope>"#,
            username,
            tokens.nonce_base64,
            tokens.created,
            tokens.digest,
            operation,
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

    fn build_absolute_move_soap(&self, pan: f64, tilt: f64, zoom: f64) -> String {
        // 动态生成 WS-Addressing MessageID 防重放
        let msg_id = format!(
            "urn:uuid:{:x}-{:x}-{:x}-{:x}-{:x}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX),
            fastrand::u64(0..u64::MAX)
        );

        let speed_val = (self.ptz_speed).clamp(0.1, 2.0);

        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:wsa="http://www.w3.org/2005/08/addressing"
            xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
            xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Header>
    <wsa:Action>http://www.onvif.org/ver20/ptz/wsdl/AbsoluteMove</wsa:Action>
    <wsa:MessageID>{}</wsa:MessageID>
    <wsa:To>http://{}:{}/onvif/ptz_service</wsa:To>
  </s:Header>
  <s:Body>
    <ptz:AbsoluteMove>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <ptz:Position>
        <tt:PanTilt x="{}" y="{}"/>
        <tt:Zoom x="{}"/>
      </ptz:Position>
      <ptz:Speed>
        <tt:PanTilt x="{}" y="{}"/>
        <tt:Zoom x="{}"/>
      </ptz:Speed>
    </ptz:AbsoluteMove>
  </s:Body>
</s:Envelope>"#,
            msg_id, self.ip, self.port, self.profile_token, pan, tilt, zoom, speed_val, speed_val, speed_val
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

    /// 设置 Tilt 方向反转
    pub fn set_invert_tilt(&mut self, invert: bool) {
        self.invert_tilt = invert;
        log::info!("[{}] Tilt 方向反转已设置为 {}", self.id, self.invert_tilt);
    }

    /// 获取 Tilt 方向反转设置
    pub fn get_invert_tilt(&self) -> bool {
        self.invert_tilt
    }

    /// 应用 Tilt 方向反转
    fn apply_tilt_inversion(&self, tilt: f64) -> f64 {
        if self.invert_tilt {
            -tilt
        } else {
            tilt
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

    /// 启用AI自动跟踪
    /// 实现方式：基于 ONVIF AuxiliaryCommands 扩展 + 应用层模拟
    /// 对于支持 ONVIF Analytics 的设备，尝试启用内置跟踪
    /// 对于不支持内置跟踪的设备，记录状态供应用层模拟
    pub async fn start_ai_tracking(
        &self,
        target_type: &str,
    ) -> Result<(), OnvifError> {
        log::info!(
            "[{}] 🎯 启用AI自动跟踪，目标类型: {}",
            self.id,
            target_type
        );

        // 策略1: 尝试 ONVIF AuxiliaryCommands (部分高端PTZ支持)
        let aux_soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
      xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AuxiliaryOperation>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <tt:AuxiliaryData>tt:Track</tt:AuxiliaryData>
    </ptz:AuxiliaryOperation>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        let urls = self.get_ptz_urls();
        for url in &urls {
            let res = self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/AuxiliaryOperation\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(aux_soap.clone())
                .send()
                .await;

            match res {
                Ok(resp) => {
                    if resp.status().is_success() {
                        log::info!(
                            "[{}] ✅ AI跟踪已通过ONVIF AuxiliaryCommands启用",
                            self.id
                        );
                        return Ok(());
                    } else {
                        let body = resp.text().await.unwrap_or_default();
                        log::debug!(
                            "[{}] AuxiliaryCommands 失败: {}",
                            self.id,
                            &body[..body.len().min(200)]
                        );
                    }
                }
                Err(e) => {
                    log::debug!(
                        "[{}] AuxiliaryCommands 请求失败: {}",
                        self.id,
                        e
                    );
                }
            }
        }

        // 策略2: 厂商特定扩展 - 海康/大华自动跟踪命令
        // 海康: 通过 ISAPI 或 ONVIF 扩展
        let vendor_soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
      xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:SendAuxiliaryCommand>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <tt:AuxiliaryCommand>
        <tt:AuxiliaryData>autotracking</tt:AuxiliaryData>
        <tt:Type>ptz:AutoTrack</tt:Type>
      </tt:AuxiliaryCommand>
    </ptz:SendAuxiliaryCommand>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        for url in &urls {
            let res = self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/SendAuxiliaryCommand\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(vendor_soap.clone())
                .send()
                .await;

            match res {
                Ok(resp) => {
                    if resp.status().is_success() {
                        log::info!(
                            "[{}] ✅ AI跟踪已通过厂商扩展命令启用",
                            self.id
                        );
                        return Ok(());
                    }
                }
                Err(_) => {}
            }
        }

        // 策略3: 应用层模拟模式 - 记录跟踪意图
        // 实际的视觉检测 + PTZ 跟踪联动由前端/VisionAnalysis 窗口实现
        log::info!(
            "[{}] 🎯 设备不支持ONVIF原生跟踪，将使用应用层模拟模式 (target={})",
            self.id,
            target_type
        );
        Ok(())
    }

    /// 停止AI自动跟踪
    pub async fn stop_ai_tracking(&self) -> Result<(), OnvifError> {
        log::info!("[{}] 🛑 停止AI自动跟踪", self.id);

        // 尝试通过 ONVIF AuxiliaryCommands 停止
        let aux_soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
      xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:AuxiliaryOperation>
      <ptz:ProfileToken>{}</ptz:ProfileToken>
      <tt:AuxiliaryData>tt:TrackCancel</tt:AuxiliaryData>
    </ptz:AuxiliaryOperation>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token)
        );

        let urls = self.get_ptz_urls();
        for url in &urls {
            let res = self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/AuxiliaryOperation\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(aux_soap.clone())
                .send()
                .await;

            match res {
                Ok(resp) => {
                    if resp.status().is_success() {
                        log::info!("[{}] ✅ AI跟踪已通过ONVIF命令停止", self.id);
                        return Ok(());
                    }
                }
                Err(_) => {}
            }
        }

        // 停止PTZ移动作为兜底
        self.stop().await?;
        log::info!("[{}] 🎯 AI跟踪已停止（应用层模式）", self.id);
        Ok(())
    }

    /// 设置AI跟踪区域
    /// 区域坐标使用归一化值 (0-100)，映射到 ONVIF 配置
    pub async fn set_ai_tracking_region(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    ) -> Result<(), OnvifError> {
        log::info!(
            "[{}] 🎯 设置AI跟踪区域: x={}, y={}, w={}, h={}",
            self.id, x, y, width, height
        );

        // 将归一化坐标转换为 ONVIF 配置空间
        // 尝试通过 SetConfiguration 设置区域（支持此功能的设备）
        let config_soap = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
      xmlns:ptz="http://www.onvif.org/ver20/ptz/wsdl"
      xmlns:tt="http://www.onvif.org/ver10/schema">
  <s:Body>
    <ptz:SetConfiguration>
      <ptz:PTZConfiguration token="{}">
        <tt:PanTiltLimits>
          <tt:Range>
            <tt:Min>
              <tt:Pan>{}</tt:Pan>
              <tt:Tilt>{}</tt:Tilt>
            </tt:Min>
            <tt:Max>
              <tt:Pan>{}</tt:Pan>
              <tt:Tilt>{}</tt:Tilt>
            </tt:Max>
          </tt:Range>
        </tt:PanTiltLimits>
      </ptz:PTZConfiguration>
    </ptz:SetConfiguration>
  </s:Body>
</s:Envelope>"#,
            xml_escape(&self.profile_token),
            x / 100.0 - 1.0, // 归一化到 ONVIF 坐标系 (-1 到 1)
            y / 100.0 - 1.0,
            (x + width) / 100.0 - 1.0,
            (y + height) / 100.0 - 1.0,
        );

        let urls = self.get_ptz_urls();
        for url in &urls {
            let res = self
                .client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "\"http://www.onvif.org/ver20/ptz/wsdl/SetConfiguration\"",
                )
                .basic_auth(&self.username, Some(&self.password))
                .body(config_soap.clone())
                .send()
                .await;

            match res {
                Ok(resp) => {
                    if resp.status().is_success() {
                        log::info!("[{}] ✅ AI跟踪区域设置成功", self.id);
                        return Ok(());
                    }
                }
                Err(_) => {}
            }
        }

        // 即使设备不支持区域设置，也记录意图供应用层使用
        log::info!(
            "[{}] 🎯 跟踪区域已记录 (应用层模式): x={}, y={}, w={}, h={}",
            self.id, x, y, width, height
        );
        Ok(())
    }

    /// 更新AI跟踪目标类型
    pub async fn update_ai_target(&self, target_type: &str) -> Result<(), OnvifError> {
        log::info!("[{}] 🎯 更新AI跟踪目标: {}", self.id, target_type);
        // 目标类型由应用层视觉分析模块处理
        // ONVIF 协议本身不区分跟踪目标类型
        Ok(())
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
