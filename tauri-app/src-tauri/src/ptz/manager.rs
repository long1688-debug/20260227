use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;

use crate::ptz::discovery::DiscoveredOnvifDevice;
use crate::ptz::onvif::{OnvifCamera, OnvifError, PositionInfo, PresetInfo};

#[derive(Clone)]
pub struct PtzDeviceManager {
    // 存放设备实例
    devices: Arc<RwLock<HashMap<String, OnvifCamera>>>,
    // 保存每个设备的 RTSP 地址缓存
    rtsp_cache: Arc<RwLock<HashMap<String, String>>>,
}

impl PtzDeviceManager {
    pub fn new() -> Self {
        Self {
            devices: Arc::new(RwLock::new(HashMap::new())),
            rtsp_cache: Arc::new(RwLock::new(HashMap::new())),
        }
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
        let onvif_port = port.unwrap_or(2000);
        let token = profile_token.unwrap_or("profile_1");

        // 🎯 验证端口可达性：先做 TCP 连接测试，避免用不可达端口注册设备
        let port_open = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            tokio::net::TcpStream::connect((&dev.ip[..], onvif_port)),
        )
        .await;

        match port_open {
            Ok(Ok(_stream)) => {
                log::info!(
                    "[register_discovered] ✅ 端口 {} 可达，继续注册 {}",
                    onvif_port,
                    dev.ip
                );
            }
            Ok(Err(e)) => {
                log::warn!(
                    "[register_discovered] ❌ 端口 {} 不可达 ({}): {}，跳过注册",
                    onvif_port,
                    dev.ip,
                    e
                );
                return Err(format!(
                    "端口 {} 不可达 ({}): {}，请检查 ONVIF 端口配置",
                    onvif_port, dev.ip, e
                ));
            }
            Err(_) => {
                log::warn!(
                    "[register_discovered] ❌ 端口 {} 连接超时 ({})，跳过注册",
                    onvif_port,
                    dev.ip
                );
                return Err(format!(
                    "端口 {} 连接超时 ({})，请检查 ONVIF 端口配置",
                    onvif_port, dev.ip
                ));
            }
        }

        // 🎯 验证 ONVIF 服务可用性：发送 GetCapabilities 请求确认端口上运行的是 ONVIF 服务
        let test_urls = [
            format!("http://{}:{}/onvif/device_service", dev.ip, onvif_port),
            format!("http://{}:{}/onvif/device", dev.ip, onvif_port),
            format!("http://{}:{}/onvif", dev.ip, onvif_port),
        ];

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

        let mut onvif_verified = false;
        let mut detected_ptz_url: Option<String> = None;
        let mut detected_media_url: Option<String> = None;
        let mut detected_profile_token: Option<String> = None;

        for url in &test_urls {
            match client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .body(soap.to_string())
                .send()
                .await
            {
                Ok(res) => {
                    if res.status().is_success() {
                        let body = res.text().await.unwrap_or_default();

                        // 解析 PTZ 服务地址
                        if let Some(ptz_url) = Self::parse_xaddr_from_xml(&body, "PTZ") {
                            log::info!(
                                "[register_discovered] 检测到 PTZ 服务: {}",
                                ptz_url
                            );
                            detected_ptz_url = Some(ptz_url);
                        }

                        // 解析 Media 服务地址
                        if let Some(media_url) = Self::parse_xaddr_from_xml(&body, "Media") {
                            log::info!(
                                "[register_discovered] 检测到 Media 服务: {}",
                                media_url
                            );
                            detected_media_url = Some(media_url);
                        }

                        onvif_verified = true;
                        break;
                    }
                }
                Err(e) => {
                    log::debug!(
                        "[register_discovered] ONVIF 验证请求失败 ({}): {}",
                        url,
                        e
                    );
                }
            }
        }

        if !onvif_verified {
            log::warn!(
                "[register_discovered] ❌ 端口 {} 上未检测到 ONVIF 服务 ({})",
                onvif_port,
                dev.ip
            );
            return Err(format!(
                "端口 {} 上未检测到 ONVIF 服务 ({})，请确认端口号是否正确",
                onvif_port, dev.ip
            ));
        }

        let id = format!("onvif_{}", dev.ip.replace('.', "_"));

        // 🎯 尝试获取 Profile Token（优先使用检测到的）
        // 先尝试无认证，再尝试 Basic Auth
        if detected_profile_token.is_none() && detected_media_url.is_some() {
            let media_url = detected_media_url.as_ref().unwrap();
            let profiles_soap = r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
  <s:Body>
    <trt:GetProfiles/>
  </s:Body>
</s:Envelope>"#;

            // 尝试1: 无认证
            let mut profile_body = None;
            if let Ok(res) = client
                .post(media_url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .body(profiles_soap.to_string())
                .send()
                .await
            {
                if res.status().is_success() {
                    profile_body = Some(res.text().await.unwrap_or_default());
                }
            }

            // 尝试2: Basic Auth（部分设备要求认证才能获取 Profiles）
            if profile_body.is_none() {
                if let Ok(res) = client
                    .post(media_url)
                    .header("Content-Type", "application/soap+xml; charset=utf-8")
                    .basic_auth(username, Some(password))
                    .body(profiles_soap.to_string())
                    .send()
                    .await
                {
                    if res.status().is_success() {
                        profile_body = Some(res.text().await.unwrap_or_default());
                    }
                }
            }

            if let Some(body) = profile_body {
                // 优先选择带 PTZ 能力的 Profile Token
                if let Some(token) = Self::extract_profile_token_for_ptz(&body) {
                    log::info!(
                        "[register_discovered] 检测到 PTZ Profile Token: {}",
                        token
                    );
                    detected_profile_token = Some(token);
                }
            }
        }

        let final_token = detected_profile_token.as_deref().unwrap_or(token);
        let mut cam = OnvifCamera::new(&id, &dev.ip, onvif_port, username, password, final_token);

        // 🎯 设置检测到的 PTZ 服务 URL 缓存（避免后续 PTZ 操作时重新探测）
        if let Some(ref ptz_url) = detected_ptz_url {
            // 修正 PTZ URL 中的端口（设备可能返回错误的端口）
            let fixed_ptz_url = if ptz_url.contains(":554/") || ptz_url.contains(":8554/") {
                // RTSP 端口不是 ONVIF HTTP 端口，替换为注册时使用的端口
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

        self.register(cam).await;
        log::info!(
            "[register_discovered] ✅ 设备注册成功: {} (port={}, ptz={})",
            id,
            onvif_port,
            detected_ptz_url.is_some()
        );
        Ok(id)
    }

    /// 从 XML 中解析指定服务名称的 XAddr
    fn parse_xaddr_from_xml(xml: &str, service_name: &str) -> Option<String> {
        // 使用 roxmltree 解析
        if let Ok(doc) = roxmltree::Document::parse(xml) {
            // 查找服务名称对应的元素
            let service_elem = doc.descendants().find(|n| n.has_tag_name(service_name));
            if let Some(elem) = service_elem {
                let xaddr = elem.descendants().find(|n| n.has_tag_name("XAddr"));
                if let Some(xaddr_elem) = xaddr {
                    if let Some(url) = xaddr_elem.text() {
                        let trimmed = url.trim();
                        if !trimmed.is_empty() && trimmed.starts_with("http") {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
        }

        // 备用：正则匹配
        let pattern = format!(
            r"<[^>]*{}[^>]*>.*?<[^>]*XAddr[^>]*>([^<]+)</[^>]*XAddr[^>]*>",
            service_name
        );
        if let Ok(re) = regex::Regex::new(&pattern) {
            if let Some(caps) = re.captures(xml) {
                if let Some(m) = caps.get(1) {
                    let url = m.as_str().trim();
                    if !url.is_empty() && url.starts_with("http") {
                        return Some(url.to_string());
                    }
                }
            }
        }

        None
    }

    /// 从 GetProfiles 响应中提取第一个 Profile Token
    /// 从 GetProfiles 响应中提取 Profile Token
    /// 优先选择包含 PTZConfiguration 的 Profile（带云台能力的）
    /// 如果没有 PTZ Profile，则选择第一个 Profile
    fn extract_profile_token_for_ptz(xml: &str) -> Option<String> {
        if let Ok(doc) = roxmltree::Document::parse(xml) {
            let mut first_token: Option<String> = None;
            let mut ptz_token: Option<String> = None;

            for node in doc.descendants() {
                if node.has_tag_name("Profiles") || node.has_tag_name("Profile") {
                    if let Some(token) = node.attribute("token") {
                        if !token.is_empty() {
                            // 记录第一个 Profile token 作为兜底
                            if first_token.is_none() {
                                first_token = Some(token.to_string());
                            }

                            // 检查此 Profile 是否包含 PTZConfiguration
                            let has_ptz = node.descendants().any(|child| {
                                child.has_tag_name("PTZConfiguration")
                                    || child.has_tag_name("tt:PTZConfiguration")
                            });

                            if has_ptz && ptz_token.is_none() {
                                log::info!(
                                    "[extract_profile_token_for_ptz] 找到带 PTZ 的 Profile: {}",
                                    token
                                );
                                ptz_token = Some(token.to_string());
                            }
                        }
                    }
                }
            }

            // 优先返回带 PTZ 的 Profile，否则返回第一个
            return ptz_token.or(first_token);
        }

        // 备用：正则匹配 - 优先找 PTZConfiguration 附近或之前出现的 token
        // 简化处理：返回第一个 token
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

    pub async fn unregister(&self, id: &str) {
        let mut map = self.devices.write().await;
        map.remove(id);
        let mut cache = self.rtsp_cache.write().await;
        cache.remove(id);
    }

    pub async fn list_devices(&self) -> Vec<String> {
        let map = self.devices.read().await;
        map.keys().cloned().collect()
    }

    pub async fn get(&self, id: &str) -> Option<OnvifCamera> {
        let map = self.devices.read().await;
        map.get(id).cloned()
    }

    pub async fn absolute_move(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.absolute_move(pan, tilt, zoom).await.map_err(|e| format!("{}", e))
    }

    pub async fn relative_move(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.relative_move(pan, tilt, zoom).await.map_err(|e| format!("{}", e))
    }

    pub async fn continuous_move(&self, id: &str, pan: f64, tilt: f64, zoom: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.continuous_move(pan, tilt, zoom).await.map_err(|e| format!("{}", e))
    }

    pub async fn stop(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.stop().await.map_err(|e| format!("{}", e))
    }

    pub async fn goto_preset(&self, id: &str, token: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.goto_preset(token).await.map_err(|e| format!("{}", e))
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

    /// 设置 Tilt 方向反转
    pub async fn set_invert_tilt(&self, id: &str, invert: bool) -> Result<(), String> {
        let mut map = self.devices.write().await;
        if let Some(cam) = map.get_mut(id) {
            cam.set_invert_tilt(invert);
            Ok(())
        } else {
            Err("设备未注册".to_string())
        }
    }

    // ========== 巡航功能 ==========

    /// 获取当前位置
    pub async fn get_current_position(&self, id: &str) -> Result<PositionInfo, String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.get_current_position().await.map_err(|e| format!("{}", e))
    }

    /// 开始巡航
    pub async fn start_cruise(&self, id: &str, cruise_name: &str, cruise_path: &[String]) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.start_cruise(cruise_name, cruise_path).await.map_err(|e| format!("{}", e))
    }

    /// 停止巡航
    pub async fn stop_cruise(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.stop_cruise().await.map_err(|e| format!("{}", e))
    }

    // ========== AI 自动跟踪功能 ==========

    /// 启用AI自动跟踪
    pub async fn start_ai_tracking(&self, id: &str, target_type: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.start_ai_tracking(target_type).await.map_err(|e| format!("{}", e))
    }

    /// 停止AI自动跟踪
    pub async fn stop_ai_tracking(&self, id: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.stop_ai_tracking().await.map_err(|e| format!("{}", e))
    }

    /// 设置AI跟踪区域
    pub async fn set_ai_tracking_region(&self, id: &str, x: f64, y: f64, width: f64, height: f64) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.set_ai_tracking_region(x, y, width, height).await.map_err(|e| format!("{}", e))
    }

    /// 更新AI跟踪目标类型
    pub async fn update_ai_target(&self, id: &str, target_type: &str) -> Result<(), String> {
        let cam = self.get(id).await.ok_or_else(|| "设备未注册".to_string())?;
        cam.update_ai_target(target_type).await.map_err(|e| format!("{}", e))
    }
}

