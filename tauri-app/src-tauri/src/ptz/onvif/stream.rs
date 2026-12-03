use super::*;
use roxmltree::Document;
use std::time::Duration;

impl OnvifCamera {
    pub async fn get_stream_uri(&self) -> Result<StreamUri, OnvifError> {
        log::info!(
            "[{}] 开始 ONVIF RTSP 地址获取 - IP: {}, 端口: {}, 用户名: {}",
            self.id,
            self.ip,
            self.port,
            self.username
        );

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

    async fn try_standard_onvif_flow(&self) -> Result<StreamUri, OnvifError> {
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

        match self
            .try_get_stream_uri_no_auth(media_url, profile_token)
            .await
        {
            Ok(uri) => return Ok(uri),
            Err(_) => {}
        }
        match self
            .try_get_stream_uri_with_basic_auth(media_url, profile_token)
            .await
        {
            Ok(uri) => return Ok(uri),
            Err(_) => {}
        }
        self.try_get_stream_uri_with_ws_digest(media_url, profile_token)
            .await
    }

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

    pub async fn get_profiles_with_url(&self, media_url: &str) -> Result<Vec<String>, OnvifError> {
        log::info!("🔍 [{}] 调用 GetProfiles: {}", self.id, media_url);

        match self.get_profiles_without_auth(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        match self.get_profiles_with_basic_auth(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        match self.try_get_profiles_with_digest(media_url).await {
            Ok(tokens) if !tokens.is_empty() => return Ok(tokens),
            _ => {}
        }

        Err(OnvifError::DeviceResponse {
            status: 401,
            body: "认证失败".to_string(),
        })
    }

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

    async fn get_profiles(&self) -> Result<Vec<String>, OnvifError> {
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

    pub(super) fn build_get_capabilities_soap_no_auth(&self) -> String {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"
            xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
  <s:Body>
    <tds:GetCapabilities/>
  </s:Body>
</s:Envelope>"#
            .to_string()
    }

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

    pub async fn get_media_service_url(&self) -> Result<String, OnvifError> {
        let port = self.port;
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

            match self.try_get_services(&url).await {
                Ok(media_url) => {
                    log::info!("[{}] GetServices成功: {}", self.id, media_url);
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] GetServices失败: {}", self.id, e),
            }

            match self.try_get_capabilities_no_auth(&url).await {
                Ok(media_url) => {
                    log::info!("[{}] GetCapabilities(无认证)成功: {}", self.id, media_url);
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] GetCapabilities(无认证)失败: {}", self.id, e),
            }
            match self.try_get_capabilities_with_ws_digest(&url).await {
                Ok(media_url) => {
                    log::info!("[{}] GetCapabilities(Digest)成功: {}", self.id, media_url);
                    return Ok(media_url);
                }
                Err(e) => log::debug!("[{}] GetCapabilities(Digest)失败: {}", self.id, e),
            }
        }

        log::info!("[{}] HTTP路径全部失败，尝试HTTPS", self.id);
        for path in &device_paths[..5] {
            let url = format!("https://{}:{}{}", self.ip, port, path);
            log::info!("[{}] 尝试HTTPS路径: {}", self.id, url);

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

    pub(super) fn parse_media_service_url(&self, xml: &str) -> Option<String> {
        log::debug!(
            "🔍 [{}] 尝试解析 Media URL，响应长度: {}",
            self.id,
            xml.len()
        );

        match Document::parse(xml) {
            Ok(doc) => {
                let media = doc.descendants().find(|n| n.has_tag_name("Media"));

                if let Some(media_elem) = media {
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
                self.parse_media_service_url_fallback(xml)
            }
        }
    }

    pub(super) fn parse_media_service_url_fallback(&self, xml: &str) -> Option<String> {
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

    fn parse_stream_uri(&self, xml: &str) -> Result<String, OnvifError> {
        log::info!(
            "🔍 [{}] 开始解析流地址响应，响应长度: {}",
            self.id,
            xml.len()
        );

        match Document::parse(xml) {
            Ok(doc) => {
                for node in doc.descendants() {
                    if node.has_tag_name("Uri") {
                        if let Some(uri_str) = node.text() {
                            let mut uri = uri_str.trim().to_string();
                            if !uri.is_empty()
                                && (uri.starts_with("rtsp://") || uri.starts_with("rtsps://"))
                            {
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

    fn parse_stream_uri_fallback(&self, xml: &str) -> Result<String, OnvifError> {
        log::debug!("🔍 [{}] 使用备用解析方法", self.id);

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

        if let Some(rtsp_start) = xml.find("rtsp://") {
            let uri_end = xml[rtsp_start..]
                .find(|c: char| c == '"' || c == '<' || c == ' ' || c == '\n')
                .unwrap_or(xml.len() - rtsp_start);
            let mut uri = xml[rtsp_start..rtsp_start + uri_end].trim().to_string();
            uri = self.normalize_rtsp_uri(&uri);

            if !uri.is_empty() {
                log::info!("✅ [{}] 通过 RTSP 关键字匹配找到流地址: {}", self.id, uri);
                return Ok(uri);
            }
        }

        if let Some(rtsp_start) = xml.find("rtsps://") {
            let uri_end = xml[rtsp_start..]
                .find(|c: char| c == '"' || c == '<' || c == ' ' || c == '\n')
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

    fn parse_profile_tokens(&self, xml: &str) -> Vec<String> {
        let mut tokens = Vec::new();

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
}
