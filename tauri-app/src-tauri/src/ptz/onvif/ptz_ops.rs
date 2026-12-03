use super::*;
use roxmltree::Document;
use std::time::{Duration, SystemTime};

impl OnvifCamera {
    pub async fn detect_and_set_profile_token(&mut self) -> Result<(), OnvifError> {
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

    pub async fn get_ptz_service_url(&mut self) -> Result<String, OnvifError> {
        if let Some(ref url) = self.ptz_service_url {
            return Ok(url.clone());
        }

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

                match self.try_get_capabilities_and_ptz(&url).await {
                    Ok((media_url, ptz_url)) => {
                        log::info!(
                            "[{}] 获取 PTZ 服务地址成功: {} (端口 {})",
                            self.id,
                            ptz_url,
                            port
                        );

                        let verified_ptz_url = if self.verify_ptz_url(&ptz_url).await {
                            ptz_url.clone()
                        } else {
                            log::warn!(
                                "[{}] 设备返回的 PTZ 地址 {} 不可用，尝试用配置端口替换",
                                self.id,
                                ptz_url
                            );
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

        let media_url = self
            .parse_media_service_url(&body)
            .or_else(|| self.parse_media_service_url_fallback(&body))
            .ok_or_else(|| OnvifError::DeviceResponse {
                status: 500,
                body: "无法解析 Media 服务地址".to_string(),
            })?;

        let ptz_url = self
            .parse_ptz_service_url(&body)
            .unwrap_or_else(|| {
                let corrected_media_url = fix_ptz_url_port(&media_url);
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

    async fn fix_ptz_url_port_and_verify(&self, ptz_url: &str, new_port: u16) -> Option<String> {
        let fixed_url = fix_url_port(ptz_url, new_port);
        if self.verify_ptz_url(&fixed_url).await {
            Some(fixed_url)
        } else {
            None
        }
    }

    fn parse_ptz_service_url(&self, xml: &str) -> Option<String> {
        match Document::parse(xml) {
            Ok(doc) => {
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
                self.parse_ptz_service_url_fallback(xml)
            }
        }
    }

    fn parse_ptz_service_url_fallback(&self, xml: &str) -> Option<String> {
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

    pub(super) async fn test_ptz_service(&self, ptz_url: &str) -> Result<bool, OnvifError> {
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

    async fn test_ptz_with_stop(&self, ptz_url: &str) -> Result<bool, OnvifError> {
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
            if status.as_u16() == 400 {
                log::debug!("[{}] ver20 Stop 返回 400，尝试 ver10 命名空间", self.id);
            } else {
                log::info!("[{}] PTZ Stop(ver20+BasicAuth) 失败 (HTTP {})", self.id, status.as_u16());
            }
        }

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
            if let Some(uri_node) = range_node.descendants().find(|n| n.tag_name().name() == "URI") {
                if let Some(text) = uri_node.text() {
                    ranges.pan_tilt_space_uri = text.trim().to_string();
                    log::info!("[parse_ptz_ranges] 解析到 PanTilt Space URI: {}", ranges.pan_tilt_space_uri);
                }
            }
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

        if let Some(range_node) = doc
            .descendants()
            .find(|n| n.tag_name().name() == "AbsoluteZoomPositionSpace")
        {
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

    pub async fn absolute_move(&self, pan: f64, tilt: f64, zoom: f64) -> Result<(), OnvifError> {
        self.absolute_move_with_fov(pan, tilt, zoom, None, None, false).await
    }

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

        let cached = self.cached_position.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let remote_status = self.get_status().await.unwrap_or(cached.clone());
        let current_status = PtzPosition {
            pan: remote_status.pan,
            tilt: remote_status.tilt,
            zoom: cached.zoom,
        };
        log::info!("[{}] PTZ当前位置(缓存zoom): pan={}, tilt={}, zoom={}",
            self.id, current_status.pan, current_status.tilt, current_status.zoom);

        let zoom_min = self.ptz_ranges.zoom_min;
        let zoom_max = self.ptz_ranges.zoom_max;
        let zoom_in_range = zoom >= zoom_min && zoom <= zoom_max;

        let target_zoom = if zoom_in_range {
            zoom.clamp(zoom_min, zoom_max)
        } else {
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

        let speed_val = (self.ptz_speed).clamp(0.1, 2.0);
        let zoom_speed_val = (self.ptz_speed * 0.5).clamp(0.1, 1.0);
        let pan_tilt_velocity_space = derive_velocity_space_uri(&self.ptz_ranges.pan_tilt_space_uri);
        let zoom_velocity_space = self.ptz_ranges.get_zoom_velocity_space();

        if is_normalized {
            let current_zoom_val = current_status.zoom.max(if self.ptz_ranges.is_zoom_normalized() { 0.0 } else { 1.0 });

        let max_hfov = hfov.or(Some(self.hfov)).unwrap_or(60.0);
        let max_vfov = vfov.or(Some(self.vfov)).unwrap_or(34.0);

            let zoom_for_fov = if is_frame_zoom && need_zoom_change {
                target_zoom
            } else {
                current_zoom_val
            };

            let zoom_multiplier = if self.ptz_ranges.is_zoom_normalized() {
                let max_mult = if self.ptz_ranges.zoom_max > 1.0 { self.ptz_ranges.zoom_max } else { 10.0 };
                1.0 + zoom_for_fov * (max_mult - 1.0)
            } else {
                zoom_for_fov.max(1.0)
            };

            let current_fov_h = max_hfov / zoom_multiplier;
            let current_fov_v = max_vfov / zoom_multiplier;

            let pan_full_range = self.ptz_ranges.pan_max - self.ptz_ranges.pan_min;
            let tilt_full_range = self.ptz_ranges.tilt_max - self.ptz_ranges.tilt_min;

            let pan_delta = p * (current_fov_h / 2.0) / 360.0 * pan_full_range;
            let tilt_delta = t * (current_fov_v / 2.0) / 180.0 * tilt_full_range;

            let target_pan = (current_status.pan + pan_delta).clamp(self.ptz_ranges.pan_min, self.ptz_ranges.pan_max);
            let target_tilt = (current_status.tilt + tilt_delta).clamp(self.ptz_ranges.tilt_min, self.ptz_ranges.tilt_max);

            let zoom_xml = if need_zoom_change {
                let zoom_str = format!("<tt:Zoom x=\"{}\" space=\"{}\"/>", target_zoom, self.ptz_ranges.zoom_space_uri);
                log::info!("[{}] 构造Zoom XML: {}", self.id, zoom_str);
                zoom_str
            } else {
                log::info!("[{}] 跳过Zoom XML: need_zoom_change={}, target_zoom={}, current_zoom={}",
                    self.id, need_zoom_change, target_zoom, current_status.zoom);
                String::new()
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
                                let cached_zoom = self.cached_position.lock().unwrap_or_else(|e| e.into_inner()).zoom;
                                let zoom_delta = target_zoom - cached_zoom;
                                log::info!("[{}] 🔄 使用 RelativeMove 控制 zoom: target={}, cached={}, delta={}",
                                    self.id, target_zoom, cached_zoom, zoom_delta);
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
            let _pan_full_range = self.ptz_ranges.pan_max - self.ptz_ranges.pan_min;
            let _tilt_full_range = self.ptz_ranges.tilt_max - self.ptz_ranges.tilt_min;

            let max_hfov = hfov.or(Some(self.hfov)).unwrap_or(60.0);
            let max_vfov = vfov.or(Some(self.vfov)).unwrap_or(34.0);

            let zoom_for_fov = if is_frame_zoom && need_zoom_change {
                target_zoom
            } else {
                current_status.zoom
            };
            let zoom_multiplier = zoom_for_fov.max(1.0);
            let current_fov_h = max_hfov / zoom_multiplier;
            let current_fov_v = max_vfov / zoom_multiplier;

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
                                let cached_zoom = self.cached_position.lock().unwrap_or_else(|e| e.into_inner()).zoom;
                                let zoom_delta = target_zoom - cached_zoom;
                                log::info!("[{}] 🔄 使用 RelativeMove 控制 zoom: target={}, cached={}, delta={}",
                                    self.id, target_zoom, cached_zoom, zoom_delta);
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

    pub async fn absolute_move_with_fallback(
        &self,
        pan: f64,
        tilt: f64,
        zoom: f64,
        current_pan: f64,
        current_tilt: f64,
        current_zoom: f64,
    ) -> Result<String, OnvifError> {
        match self.absolute_move(pan, tilt, zoom).await {
            Ok(_) => Ok("absolute".to_string()),
            Err(e) => {
                let err_msg = format!("{}", e);
                log::warn!(
                    "[{}] AbsoluteMove 失败: {}，尝试降级为 RelativeMove",
                    self.id,
                    err_msg
                );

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
                if body.contains("<s:Fault") || body.contains(":Fault") {
                    log::warn!("[{}] GetStatus 收到 SOAP Fault: {}", self.id, &body[..body.len().min(300)]);
                    continue;
                }
                let pos = Self::parse_ptz_status(&body);
                log::info!("[{}] ✅ PTZ 状态(Basic Auth): pan={}, tilt={}, zoom={}", self.id, pos.pan, pos.tilt, pos.zoom);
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

        match self.send_ptz_soap(&soap).await {
            Ok(()) => {
                log::info!("[{}] ✅ PTZ Stop 成功", self.id);
                return Ok(());
            }
            Err(e) => {
                log::warn!("[{}] ⚠️ PTZ Stop 失败({}), 降级为 ContinuousMove(0,0,0)", self.id, e);
            }
        }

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

    fn get_ptz_url(&self) -> String {
        if let Some(ref cached) = self.ptz_service_url {
            fix_ptz_url_port(cached)
        } else {
            format!("http://{}:{}/onvif/PTZ", self.ip, self.port)
        }
    }

    pub(super) fn get_ptz_urls(&self) -> Vec<String> {
        let mut urls = Vec::new();

        let user_configured_port = self.port;

        if let Some(ref cached) = self.ptz_service_url {
            let user_port_cached = fix_url_port(cached, user_configured_port);
            if !urls.contains(&user_port_cached) {
                urls.push(user_port_cached);
            }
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

    fn check_soap_fault(&self, body: &str) -> Result<(), OnvifError> {
        if body.contains("<s:Fault") || body.contains("<SOAP-ENV:Fault") || body.contains(":Fault") {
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

    fn extract_xml_text(xml: &str, tag: &str) -> Option<String> {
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
                let content_start = after_tag.find('>').map(|i| i + 1)?;
                let content = &after_tag[content_start..];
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

    pub(super) async fn send_ptz_soap(&self, soap: &str) -> Result<(), OnvifError> {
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

    fn build_ptz_soap_with_wsse(&self, operation: &str, body_xml: &str) -> String {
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

    fn build_ptz_soap_with_wsse_from_simple(&self, soap: &str) -> String {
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

        self.build_ptz_soap_with_wsse(&operation, &body_content)
    }

    fn build_ptz_soap_with_wsse_text(&self, operation: &str, body_xml: &str) -> String {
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
}
