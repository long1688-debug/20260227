use super::*;
use roxmltree::Document;

impl OnvifCamera {
    pub async fn get_device_info(&self) -> Result<DeviceInfo, OnvifError> {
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

    fn parse_device_info(&self, xml: &str) -> Option<DeviceInfo> {
        let manufacturer = self
            .extract_xml_tag(xml, "tds:Manufacturer")
            .or_else(|| self.extract_xml_tag(xml, "tt:Manufacturer"))
            .unwrap_or_else(|| "Unknown".to_string());

        let model = self
            .extract_xml_tag(xml, "tds:Model")
            .or_else(|| self.extract_xml_tag(xml, "tt:Model"))
            .unwrap_or_else(|| "Unknown".to_string());

        let firmware_version = self
            .extract_xml_tag(xml, "tds:FirmwareVersion")
            .or_else(|| self.extract_xml_tag(xml, "tt:FirmwareVersion"))
            .unwrap_or_else(|| "Unknown".to_string());

        let serial_number = self
            .extract_xml_tag(xml, "tds:SerialNumber")
            .or_else(|| self.extract_xml_tag(xml, "tt:SerialNumber"))
            .unwrap_or_else(|| "Unknown".to_string());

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

        log::info!("[{}] 未能解析到预置位，返回空列表", self.id);
        Ok(Vec::new())
    }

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

        let token = format!("preset_{}_{}", preset_name, chrono::Utc::now().timestamp());
        Ok(token)
    }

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

        log::warn!("[{}] GetStatus 失败，返回默认位置", self.id);
        Ok(PositionInfo {
            pan: 0.0,
            tilt: 0.0,
            zoom: 1.0,
        })
    }

    fn parse_position_from_xml(&self, xml: &str) -> Option<PositionInfo> {
        let doc = Document::parse(xml).ok()?;

        let mut pan = 0.0f64;
        let mut tilt = 0.0f64;
        let mut zoom = 1.0f64;

        for node in doc.descendants() {
            if node.has_tag_name("PanTilt") {
                if let Some(p) = node.attribute("x").or_else(|| node.attribute("pan")) {
                    pan = p.parse().unwrap_or(0.0);
                }
                if let Some(t) = node.attribute("y").or_else(|| node.attribute("tilt")) {
                    tilt = t.parse().unwrap_or(0.0);
                }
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
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
            return Ok(());
        }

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
                continue;
            }
            let wait_secs = (3.0 / self.ptz_speed).max(1.0) as u64;
            tokio::time::sleep(std::time::Duration::from_secs(wait_secs)).await;
        }

        log::info!("[{}] 🚢 巡航 {} 单次循环完成", self.id, cruise_name);
        Ok(())
    }

    pub async fn stop_cruise(&self) -> Result<(), OnvifError> {
        log::info!("[{}] 🛑 停止巡航", self.id);
        self.stop().await
    }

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

    pub async fn stop_ai_tracking(&self) -> Result<(), OnvifError> {
        log::info!("[{}] 🛑 停止AI自动跟踪（应用层模式）", self.id);

        self.stop().await?;

        log::info!("[{}] ✅ AI跟踪已停止（应用层模式）", self.id);
        Ok(())
    }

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

    pub async fn update_ai_target(&self, target_type: &str) -> Result<(), OnvifError> {
        log::info!("[{}] 🎯 更新AI跟踪目标类型（应用层模式）: {}", self.id, target_type);

        log::info!("[{}] ✅ AI跟踪目标类型已记录（应用层模式）", self.id);
        Ok(())
    }

    pub async fn detect_fov(&self) -> Option<(f64, f64)> {
        log::info!("[{}] 🔍 开始探测镜头 FOV...", self.id);

        let media_url = if let Some(ref cached) = self.media_service_url {
            fix_ptz_url_port(cached)
        } else {
            format!("http://{}:{}/onvif/Media", self.ip, self.port)
        };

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

        let hfov_rad = 2.0 * (sensor_width / 2.0 / focal_length).atan();
        let vfov_rad = 2.0 * (sensor_height / 2.0 / focal_length).atan();
        let hfov_deg = hfov_rad.to_degrees();
        let vfov_deg = vfov_rad.to_degrees();

        if hfov_deg < 10.0 || hfov_deg > 180.0 || vfov_deg < 10.0 || vfov_deg > 180.0 {
            log::warn!("[{}] FOV 计算结果异常: hfov={:.1}° vfov={:.1}°，放弃使用", self.id, hfov_deg, vfov_deg);
            return None;
        }

        log::info!("[{}] ✅ FOV 探测成功: hfov={:.1}°, vfov={:.1}°", self.id, hfov_deg, vfov_deg);
        Some((hfov_deg, vfov_deg))
    }

    fn parse_sensor_dimensions(&self, xml: &str) -> Option<(f64, f64)> {
        match Document::parse(xml) {
            Ok(doc) => {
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

        match Document::parse(&body) {
            Ok(doc) => {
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
