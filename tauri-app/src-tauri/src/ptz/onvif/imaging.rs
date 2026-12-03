use super::*;
use roxmltree::Document;
use std::time::SystemTime;

impl OnvifCamera {
    pub(super) async fn get_imaging_url(&self) -> Result<String, OnvifError> {
        if let Some(ref cached) = self.imaging_service_url {
            return Ok(fix_ptz_url_port(cached));
        }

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

        let imaging_url = self.parse_imaging_service_url(&body).unwrap_or_else(|| {
            format!("http://{}:{}/onvif/Imaging", self.ip, self.port)
        });

        log::info!("[{}] 🔍 Imaging 服务地址: {}", self.id, imaging_url);
        Ok(imaging_url)
    }

    fn parse_imaging_service_url(&self, xml: &str) -> Option<String> {
        match Document::parse(xml) {
            Ok(doc) => {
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

    pub(super) async fn get_video_source_token(&self) -> Result<String, OnvifError> {
        if let Some(ref token) = self.video_source_token {
            return Ok(token.clone());
        }

        let media_url = if let Some(ref cached) = self.media_service_url {
            fix_ptz_url_port(cached)
        } else {
            format!("http://{}:{}/onvif/Media", self.ip, self.port)
        };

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

        log::info!("[{}] ⚠️ GetVideoSources 失败，尝试从 GetProfiles 获取 VideoSourceToken", self.id);
        if let Some(token) = self.get_video_source_token_from_profiles().await {
            return Ok(token);
        }

        log::warn!("[{}] ⚠️ 无法获取 VideoSource token，使用默认值", self.id);
        Ok("0".to_string())
    }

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

    async fn send_imaging_soap(&self, soap: &str) -> Result<(), OnvifError> {
        let imaging_url = self.get_imaging_url().await?;
        let urls = vec![
            imaging_url.clone(),
            format!("http://{}:{}/onvif/Imaging", self.ip, self.port),
            format!("http://{}:{}/onvif/imaging", self.ip, self.port),
        ];

        let mut last_error = None;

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

    fn build_imaging_soap_with_wsse_from_simple(&self, soap: &str) -> String {
        let tokens = generate_onvif_auth_tokens(&self.password);
        let username = xml_escape(&self.username);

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

    pub async fn stop_focus(&self) -> Result<(), OnvifError> {
        let video_source_token = self.get_video_source_token().await?;

        log::info!("[{}] 🔍 StopFocus - videoSourceToken={}", self.id, video_source_token);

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

    pub async fn set_auto_focus(&self, auto_mode: bool) -> Result<(), OnvifError> {
        let video_source_token = self.get_video_source_token().await?;

        log::info!("[{}] 🔍 SetAutoFocus - auto={}, videoSourceToken={}", self.id, auto_mode, video_source_token);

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
                self.absolute_move(0.0, 0.0, 1.0).await
            }
        }
    }
}
