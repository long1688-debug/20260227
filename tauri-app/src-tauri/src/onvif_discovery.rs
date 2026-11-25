//! ONVIF 设备发现和流地址探索模块
//! 提供类似 ONVIF Device Manager 的功能，包括：
//! - 设备信息获取
//! - 流配置文件查询
//! - RTSP 流地址自动发现
//! - 网络扫描功能

use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

/// ONVIF 设备信息
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OnvifDeviceInfo {
    pub manufacturer: String,
    pub model: String,
    pub firmware_version: String,
    pub serial_number: String,
    pub hardware_id: String,
    pub name: String,
    // 🎯 新增：真实设备参数（通过 ONVIF 协议获取）
    pub resolution: Option<String>,      // 分辨率，如 "1920x1080"
    pub frame_rate: Option<u32>,         // 帧率，如 25
    pub bit_rate: Option<u32>,           // 码率（Kbps），如 2048
    pub video_codec: Option<String>,     // 视频编码，如 "H.264"
    pub stream_type: Option<String>,     // 码流类型，如 "main"（主码流）
    pub encoding_interval: Option<u32>,  // 编码间隔，如 1
    pub quality: Option<u32>,            // 图像质量，如 1-100
}

/// ONVIF 流配置文件
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OnvifProfile {
    pub name: String,
    pub token: String,
    pub uri: Option<String>,
    pub encoding: Option<String>,
    pub resolution: Option<String>,
    pub frame_rate: Option<f32>,
    pub bit_rate: Option<u32>,
}

/// RTSP 测试结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RtspTestResult {
    pub success: bool,
    pub latency: Option<u64>,
    pub error: Option<String>,
}

/// 获取 ONVIF 设备信息
#[tauri::command]
pub async fn get_onvif_device_info(
    ip: String,
    port: u16,
    username: String,
    password: String,
) -> Result<OnvifDeviceInfo, String> {
    log::info!("[ONVIF] 获取设备信息: {}:{}", ip, port);

    let url = format!("http://{}:{}/onvif/device_service", ip, port);

    // 🎯 并行获取设备信息和视频配置
    let device_info_future = fetch_onvif_device_info(&url, &username, &password);
    let video_sources_future = fetch_video_sources(&url, &username, &password);
    let encoder_config_future = fetch_video_encoder_configuration(&url, &username, &password, None);

    let (device_info_result, video_sources_result, encoder_config_result) =
        tokio::join!(device_info_future, video_sources_future, encoder_config_future);

    // 解析设备信息
    let mut device_info = match device_info_result {
        Ok(info) => {
            log::info!(
                "[ONVIF] ✅ 获取设备信息成功: {} - {}",
                info.manufacturer,
                info.model
            );
            info
        }
        Err(e) => {
            log::error!("[ONVIF] ❌ 获取设备信息失败: {}", e);
            return Err(e);
        }
    };

    // 解析视频源配置（获取分辨率）
    if let Ok(sources) = video_sources_result {
        if let Some(source) = sources.first() {
            log::info!(
                "[ONVIF] ✅ 获取视频源配置成功: {}x{}",
                source.width,
                source.height
            );
            device_info.resolution = Some(format!("{}x{}", source.width, source.height));
        }
    }

    // 解析视频编码配置（获取码率、帧率、编码格式等）
    if let Ok(configs) = encoder_config_result {
        if let Some(config) = configs.first() {
            log::info!(
                "[ONVIF] ✅ 获取视频编码配置成功: {} {}x{} {}fps {}kbps",
                config.encoding,
                config.width,
                config.height,
                config.framerate,
                config.bitrate
            );

            // 如果视频源配置没有提供分辨率，使用编码配置的分辨率
            if device_info.resolution.is_none() {
                device_info.resolution = Some(format!("{}x{}", config.width, config.height));
            }

            device_info.frame_rate = Some(config.framerate);
            device_info.bit_rate = Some(config.bitrate);
            device_info.video_codec = Some(config.encoding.clone());
            device_info.stream_type = Some("main".to_string());
            device_info.encoding_interval = Some(config.encoding_interval);
            device_info.quality = Some(config.quality);
        }
    }

    // 如果仍然没有获取到分辨率，使用默认值
    if device_info.resolution.is_none() {
        device_info.resolution = Some("1920x1080".to_string());
        log::warn!("[ONVIF] ⚠️ 无法获取真实分辨率，使用默认值 1920x1080");
    }

    Ok(device_info)
}

/// 获取 ONVIF 流配置文件列表
#[tauri::command]
pub async fn get_onvif_profiles(
    ip: String,
    port: u16,
    username: String,
    password: String,
) -> Result<Vec<OnvifProfile>, String> {
    log::info!("[ONVIF] 获取流配置文件: {}:{}", ip, port);

    let url = format!("http://{}:{}/onvif/device_service", ip, port);

    let profiles = fetch_onvif_profiles(&url, &username, &password).await;

    match profiles {
        Ok(list) => {
            log::info!("[ONVIF] ✅ 获取流配置文件成功，共 {} 个", list.len());
            Ok(list)
        }
        Err(e) => {
            log::error!("[ONVIF] ❌ 获取流配置文件失败: {}", e);
            Err(e)
        }
    }
}

/// 测试 RTSP 连接
#[tauri::command]
pub async fn test_rtsp_connection(rtsp_url: String, timeout_ms: Option<u64>) -> RtspTestResult {
    let timeout_dur = Duration::from_millis(timeout_ms.unwrap_or(5000));

    log::info!("[RTSP] 测试连接: {}", rtsp_url);

    let start = std::time::Instant::now();

    let result = probe_rtsp(&rtsp_url, timeout_dur).await;

    let latency = start.elapsed().as_millis() as u64;

    match result {
        Ok(true) => {
            log::info!("[RTSP] ✅ 连接成功，延迟: {}ms", latency);
            RtspTestResult {
                success: true,
                latency: Some(latency),
                error: None,
            }
        }
        Ok(false) => {
            log::warn!("[RTSP] ❌ 连接失败");
            RtspTestResult {
                success: false,
                latency: Some(latency),
                error: Some("RTSP连接失败".into()),
            }
        }
        Err(e) => {
            log::error!("[RTSP] ❌ 测试异常: {}", e);
            RtspTestResult {
                success: false,
                latency: Some(latency),
                error: Some(e),
            }
        }
    }
}

/// 异步获取 ONVIF 设备信息
async fn fetch_onvif_device_info(
    url: &str,
    username: &str,
    password: &str,
) -> Result<OnvifDeviceInfo, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())?;

    let body = r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:tds="http://www.onvif.org/ver10/device/wsdl">
    <soap:Body>
        <tds:GetDeviceInformation />
    </soap:Body>
</soap:Envelope>"#;

    let response = client
        .post(url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "http://www.onvif.org/ver10/device/wsdl/GetDeviceInformation",
        )
        .basic_auth(username, Some(password))
        .body(body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("HTTP错误: {}", response.status()));
    }

    let text = response
        .text()
        .await
        .map_err(|e| format!("读取响应失败: {}", e))?;

    parse_onvif_device_info(&text)
}

/// 解析 ONVIF 设备信息响应
fn parse_onvif_device_info(xml: &str) -> Result<OnvifDeviceInfo, String> {
    // 使用简单的字符串匹配解析（避免引入复杂的 XML 解析库）
    let get_tag_content = |tag: &str| -> String {
        let start_tag = format!("<{}", tag);
        let end_tag = format!("</{}>", tag);

        if let Some(start) = xml.find(&start_tag) {
            if let Some(content_start) = xml[start..].find('>') {
                let content_start = start + content_start + 1;
                if let Some(end) = xml[content_start..].find(&end_tag) {
                    return xml[content_start..content_start + end].trim().to_string();
                }
            }
        }
        "".to_string()
    };

    let manufacturer = get_tag_content("tds:Manufacturer");
    let model = get_tag_content("tds:Model");
    let firmware_version = get_tag_content("tds:FirmwareVersion");
    let serial_number = get_tag_content("tds:SerialNumber");
    let hardware_id = get_tag_content("tds:HardwareId");
    let name = get_tag_content("tds:Name");

    if manufacturer.is_empty() && model.is_empty() {
        return Err("无法解析设备信息".into());
    }

    Ok(OnvifDeviceInfo {
        manufacturer: if manufacturer.is_empty() {
            "Unknown".into()
        } else {
            manufacturer
        },
        model: if model.is_empty() {
            "Unknown".into()
        } else {
            model
        },
        firmware_version,
        serial_number,
        hardware_id,
        name: if name.is_empty() {
            "Camera".into()
        } else {
            name
        },
        resolution: None,
        frame_rate: None,
        bit_rate: None,
        video_codec: None,
        stream_type: None,
        encoding_interval: None,
        quality: None,
    })
}

/// 异步获取 ONVIF 流配置文件
async fn fetch_onvif_profiles(
    url: &str,
    username: &str,
    password: &str,
) -> Result<Vec<OnvifProfile>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())?;

    let body = r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:tds="http://www.onvif.org/ver10/media/wsdl">
    <soap:Body>
        <tds:GetProfiles />
    </soap:Body>
</soap:Envelope>"#;

    // 尝试媒体服务端点
    let media_url = url.replace("/device_service", "/media_service");

    let response = client
        .post(&media_url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "http://www.onvif.org/ver10/media/wsdl/GetProfiles",
        )
        .basic_auth(username, Some(password))
        .body(body)
        .send()
        .await;

    let response = match response {
        Ok(r) => r,
        Err(_) => {
            // 回退到设备服务端点
            client
                .post(url)
                .header("Content-Type", "application/soap+xml; charset=utf-8")
                .header(
                    "SOAPAction",
                    "http://www.onvif.org/ver10/media/wsdl/GetProfiles",
                )
                .basic_auth(username, Some(password))
                .body(body)
                .send()
                .await
                .map_err(|e| format!("请求失败: {}", e))?
        }
    };

    if !response.status().is_success() {
        return Err(format!("HTTP错误: {}", response.status()));
    }

    let text = response
        .text()
        .await
        .map_err(|e| format!("读取响应失败: {}", e))?;

    parse_onvif_profiles(&text)
}

/// 解析 ONVIF 流配置文件响应
fn parse_onvif_profiles(xml: &str) -> Result<Vec<OnvifProfile>, String> {
    let mut profiles = Vec::new();

    // 查找所有 Profile 块
    let profile_start = "<tds:Profile";
    let profile_end = "</tds:Profile>";

    let mut xml_copy = xml;

    while let Some(start) = xml_copy.find(profile_start) {
        xml_copy = &xml_copy[start..];

        if let Some(end) = xml_copy.find(profile_end) {
            let profile_xml = &xml_copy[..end + profile_end.len()];

            let get_tag_content = |tag: &str| -> String {
                let start_tag = format!("<{}", tag);
                let end_tag = format!("</{}>", tag);

                if let Some(s) = profile_xml.find(&start_tag) {
                    if let Some(content_start) = profile_xml[s..].find('>') {
                        let content_start = s + content_start + 1;
                        if let Some(e) = profile_xml[content_start..].find(&end_tag) {
                            return profile_xml[content_start..content_start + e]
                                .trim()
                                .to_string();
                        }
                    }
                }
                "".to_string()
            };

            let name = get_tag_content("tds:Name");
            let token = get_tag_content("tt:token");

            // 尝试获取流 URI
            let mut uri = None;
            if let Some(stream_start) = profile_xml.find("<tt:Uri>") {
                if let Some(content_start) = profile_xml[stream_start..].find('>') {
                    let content_start = stream_start + content_start + 1;
                    if let Some(end) = profile_xml[content_start..].find("</tt:Uri>") {
                        uri = Some(
                            profile_xml[content_start..content_start + end]
                                .trim()
                                .to_string(),
                        );
                    }
                }
            }

            if !name.is_empty() || !token.is_empty() {
                profiles.push(OnvifProfile {
                    name: if name.is_empty() {
                        format!("Profile {}", profiles.len() + 1)
                    } else {
                        name
                    },
                    token,
                    uri,
                    encoding: None,
                    resolution: None,
                    frame_rate: None,
                    bit_rate: None,
                });
            }

            xml_copy = &xml_copy[end + profile_end.len()..];
        } else {
            break;
        }
    }

    Ok(profiles)
}

/// 轻量级 RTSP 探针
async fn probe_rtsp(uri: &str, timeout_dur: Duration) -> Result<bool, String> {
    use tokio::net::TcpStream;
    use url::Url;

    let parsed = Url::parse(uri).map_err(|e| format!("无效的URI: {}", e))?;

    let host = parsed
        .host_str()
        .ok_or_else(|| "缺少主机地址".to_string())?;
    let port = parsed.port().unwrap_or(554);

    log::debug!("[RTSP探针] 连接到 {}:{}", host, port);

    let connect_res = timeout(timeout_dur, TcpStream::connect((host, port))).await;

    let mut stream = match connect_res {
        Ok(Ok(s)) => s,
        Ok(Err(_e)) => {
            return Ok(false);
        }
        Err(_) => {
            return Ok(false);
        }
    };

    // 发送 RTSP OPTIONS 请求
    let request = format!(
        "OPTIONS {} RTSP/1.0\r\nCSeq: 1\r\nUser-Agent: TauriONVIF/1.0\r\n\r\n",
        uri
    );

    if stream.write_all(request.as_bytes()).await.is_err() {
        return Ok(false);
    }

    // 读取响应
    let mut buf = [0u8; 512];
    let read_res = timeout(timeout_dur, stream.read(&mut buf)).await;

    let n = match read_res {
        Ok(Ok(n)) => n,
        Ok(Err(_)) => return Ok(false),
        Err(_) => return Ok(false),
    };

    let resp = String::from_utf8_lossy(&buf[..n]);

    // 接受 200 OK 或 401 Unauthorized（需要认证）
    let is_valid = resp.starts_with("RTSP/1.0 200") || resp.starts_with("RTSP/1.0 401");

    Ok(is_valid)
}

/// 🎯 视频源信息结构体
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoSourceInfo {
    pub token: String,
    pub width: u32,
    pub height: u32,
    pub framerate: Option<u32>,
    pub imaging: Option<String>,
}

/// 🎯 视频编码配置结构体
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VideoEncoderConfiguration {
    pub token: String,
    pub name: String,
    pub encoding: String,           // H.264, H.265, MJPEG
    pub width: u32,
    pub height: u32,
    pub framerate: u32,
    pub bitrate: u32,               // Kbps
    pub encoding_interval: u32,
    pub quality: u32,               // 1-100
    pub govroup_length: Option<u32>,
}

/// 🎯 获取视频源配置（GetVideoSources）
/// 返回摄像机的分辨率信息
async fn fetch_video_sources(
    url: &str,
    username: &str,
    password: &str,
) -> Result<Vec<VideoSourceInfo>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())?;

    let body = r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
    <soap:Body>
        <trt:GetVideoSources />
    </soap:Body>
</soap:Envelope>"#;

    let response = client
        .post(url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "http://www.onvif.org/ver10/media/wsdl/GetVideoSources",
        )
        .basic_auth(username, Some(password))
        .body(body)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("HTTP错误: {}", response.status()));
    }

    let text = response
        .text()
        .await
        .map_err(|e| format!("读取响应失败: {}", e))?;

    parse_video_sources(&text)
}

/// 🎯 解析视频源配置响应
fn parse_video_sources(xml: &str) -> Result<Vec<VideoSourceInfo>, String> {
    let mut sources = Vec::new();
    let xml_lower = xml.to_lowercase();

    // 检查是否为有效的 ONVIF 响应
    // 有些设备返回非标准 SOAP 响应，但仍包含有用的配置信息
    // 所以这里只记录警告，不直接返回错误
    if !xml_lower.contains("<envelope") || !xml_lower.contains("<body") {
        log::warn!("[ONVIF] ⚠️ 响应不是标准 SOAP 消息，尝试解析视频源...");
    }

    // 查找所有 VideoSource 块
    let source_start = "<trt:videosource";
    let source_end = "</trt:videosource>";

    let mut xml_copy = xml;
    while let Some(start) = xml_copy.find(source_start) {
        if let Some(end) = xml_copy[start..].find(source_end) {
            let source_xml = &xml_copy[start..end + source_end.len()];

            // 解析 token
            let token = if let Some(start) = source_xml.find("token=") {
                let after = &xml[start + 6..];
                let end_quote = after.find('"').unwrap_or(after.len());
                after[..end_quote].to_string()
            } else {
                "".to_string()
            };

            // 解析分辨率
            let (width, height) = parse_resolution(source_xml);

            if width > 0 && height > 0 {
                sources.push(VideoSourceInfo {
                    token: if token.is_empty() { format!("source_{}", sources.len()) } else { token },
                    width,
                    height,
                    framerate: None,
                    imaging: None,
                });
            }

            xml_copy = &xml_copy[end + source_end.len()..];
        } else {
            break;
        }
    }

    if sources.is_empty() {
        // 尝试使用简化的解析方式
        let (w, h) = parse_resolution(xml);
        if w > 0 && h > 0 {
            sources.push(VideoSourceInfo {
                token: "source_0".to_string(),
                width: w,
                height: h,
                framerate: None,
                imaging: None,
            });
        }
    }

    Ok(sources)
}

/// 🎯 解析分辨率（从 XML 中提取 Width 和 Height）
fn parse_resolution(xml: &str) -> (u32, u32) {
    let mut width = 0;
    let mut height = 0;

    let xml_lower = xml.to_lowercase();

    // 查找 Width
    if let Some(start) = xml_lower.find("<width>") {
        if let Some(end) = xml[start..].find("</width>") {
            if let Ok(w) = xml[start + 7..start + end].trim().parse::<u32>() {
                width = w;
            }
        }
    }

    // 查找 Height
    if let Some(start) = xml_lower.find("<height>") {
        if let Some(end) = xml[start..].find("</height>") {
            if let Ok(h) = xml[start + 8..start + end].trim().parse::<u32>() {
                height = h;
            }
        }
    }

    (width, height)
}

/// 🎯 获取视频编码配置（GetVideoEncoderConfiguration）
/// 返回摄像机的编码参数（分辨率、码率、帧率、编码格式等）
pub async fn fetch_video_encoder_configuration(
    url: &str,
    username: &str,
    password: &str,
    profile_token: Option<&str>,
) -> Result<Vec<VideoEncoderConfiguration>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())?;

    // 构建 SOAP 请求
    let body = if let Some(token) = profile_token {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
    <soap:Body>
        <trt:GetVideoEncoderConfiguration>
            <trt:ConfigurationToken>{}</trt:ConfigurationToken>
        </trt:GetVideoEncoderConfiguration>
    </soap:Body>
</soap:Envelope>"#,
            token
        )
    } else {
        r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
    <soap:Body>
        <trt:GetVideoEncoderConfigurations />
    </soap:Body>
</soap:Envelope>"#.to_string()
    };

    // 使用媒体服务端点
    let media_url = url.replace("/device_service", "/media_service");

    let response = client
        .post(&media_url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "http://www.onvif.org/ver10/media/wsdl/GetVideoEncoderConfigurations",
        )
        .basic_auth(username, Some(password))
        .body(body.clone())
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        // 回退到设备服务端点
        let response = client
            .post(url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "http://www.onvif.org/ver10/media/wsdl/GetVideoEncoderConfigurations",
            )
            .basic_auth(username, Some(password))
            .body(body)
            .send()
            .await
            .map_err(|e| format!("请求失败: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("HTTP错误: {}", response.status()));
        }

        let text = response
            .text()
            .await
            .map_err(|e| format!("读取响应失败: {}", e))?;

        parse_video_encoder_configurations(&text)
    } else {
        let text = response
            .text()
            .await
            .map_err(|e| format!("读取响应失败: {}", e))?;

        parse_video_encoder_configurations(&text)
    }
}

/// 🎯 解析视频编码配置响应
fn parse_video_encoder_configurations(xml: &str) -> Result<Vec<VideoEncoderConfiguration>, String> {
    let mut configs = Vec::new();
    let xml_lower = xml.to_lowercase();

    // 检查是否为有效的 ONVIF 响应
    // 有些设备返回非标准 SOAP 响应，但仍包含有用的配置信息
    // 所以这里只记录警告，不直接返回错误
    if !xml_lower.contains("<envelope") || !xml_lower.contains("<body") {
        log::warn!("[ONVIF] ⚠️ 响应不是标准 SOAP 消息，尝试解析配置...");
    }

    // 查找所有 Configuration 块 - 支持多种格式
    let config_patterns = [
        "<trt:configuration",
        "<tt:configuration",
        "<configuration",
    ];

    let mut xml_copy = xml;
    for pattern in &config_patterns {
        while let Some(start) = xml_copy.find(pattern) {
            // 找到对应的结束标签
            let end_pattern = format!("</{}>", pattern.split(':').last().unwrap_or("configuration"));
            if let Some(end) = xml_copy[start..].find(&end_pattern) {
                let config_xml = &xml_copy[start..end + end_pattern.len()];

                // 解析配置信息
                let config = parse_single_encoder_config(config_xml);
                if config.width > 0 && config.height > 0 {
                    configs.push(config);
                }

                xml_copy = &xml_copy[end + end_pattern.len()..];
            } else {
                break;
            }
        }
        if !configs.is_empty() {
            break;
        }
        xml_copy = xml;
    }

    // 如果没有找到配置块，尝试简化解析
    if configs.is_empty() {
        let config = parse_single_encoder_config(xml);
        if config.width > 0 && config.height > 0 {
            configs.push(config);
        }
    }

    // 如果仍然没有找到配置，尝试从整个响应中提取信息
    if configs.is_empty() {
        log::warn!("[ONVIF] ⚠️ 未找到标准配置块，尝试从整个响应中提取信息...");
        let config = parse_single_encoder_config_from_full_response(xml);
        if config.width > 0 && config.height > 0 {
            configs.push(config);
        }
    }

    // 如果仍然没有找到配置，返回错误
    if configs.is_empty() {
        return Err("无法解析视频编码配置".into());
    }

    Ok(configs)
}

/// 🎯 解析单个视频编码配置
fn parse_single_encoder_config(xml: &str) -> VideoEncoderConfiguration {
    let xml_lower = xml.to_lowercase();

    // 解析 token
    let token = if let Some(start) = xml_lower.find("token=") {
        let after = &xml[start + 6..];
        let end_quote = after.find('"').unwrap_or(after.len());
        after[..end_quote].to_string()
    } else {
        "config_0".to_string()
    };

    // 解析名称
    let name = if let Some(start) = xml_lower.find("<name>") {
        if let Some(end) = xml[start..].find("</name>") {
            xml[start + 6..start + end].trim().to_string()
        } else {
            "Default".to_string()
        }
    } else {
        "Default".to_string()
    };

    // 解析编码格式 - 支持多种格式：<encoding>, <tt:encoding>, <trt:encoding>
    let encoding = if let Some(start) = xml_lower.find("<encoding>") {
        if let Some(end) = xml[start..].find("</encoding>") {
            xml[start + 10..start + end].trim().to_string()
        } else {
            "H.264".to_string()
        }
    } else if let Some(start) = xml_lower.find("tt:encoding") {
        if let Some(end) = xml[start..].find("</tt:encoding>") {
            xml[start + 12..start + end].trim().to_string()
        } else {
            "H.264".to_string()
        }
    } else {
        "H.264".to_string()
    };

    // 解析分辨率
    let (width, height) = parse_resolution(xml);

    // 解析帧率 - 支持多种格式：<framerate>, <tt:framerate>, <trt:framerate>
    let framerate = if let Some(start) = xml_lower.find("<framerate>") {
        if let Some(end) = xml[start..].find("</framerate>") {
            xml[start + 11..start + end].trim().parse::<u32>().unwrap_or(25)
        } else {
            25
        }
    } else if let Some(start) = xml_lower.find("tt:framerate") {
        if let Some(end) = xml[start..].find("</tt:framerate>") {
            xml[start + 13..start + end].trim().parse::<u32>().unwrap_or(25)
        } else {
            25
        }
    } else {
        25
    };

    // 解析码率 - 支持多种格式：<bitrate>, <tt:bitrate>, <trt:bitrate>
    let bitrate = if let Some(start) = xml_lower.find("<bitrate>") {
        if let Some(end) = xml[start..].find("</bitrate>") {
            xml[start + 9..start + end].trim().parse::<u32>().unwrap_or(2048)
        } else {
            2048
        }
    } else if let Some(start) = xml_lower.find("tt:bitrate") {
        if let Some(end) = xml[start..].find("</tt:bitrate>") {
            xml[start + 11..start + end].trim().parse::<u32>().unwrap_or(2048)
        } else {
            2048
        }
    } else {
        2048
    };

    // 解析编码间隔 - 支持多种格式
    let encoding_interval = if let Some(start) = xml_lower.find("<encodinginterval>") {
        if let Some(end) = xml[start..].find("</encodinginterval>") {
            xml[start + 18..start + end].trim().parse::<u32>().unwrap_or(1)
        } else {
            1
        }
    } else if let Some(start) = xml_lower.find("tt:encodinginterval") {
        if let Some(end) = xml[start..].find("</tt:encodinginterval>") {
            xml[start + 20..start + end].trim().parse::<u32>().unwrap_or(1)
        } else {
            1
        }
    } else {
        1
    };

    // 解析质量 - 支持多种格式：<quality>, <tt:quality>, <trt:quality>
    let quality = if let Some(start) = xml_lower.find("<quality>") {
        if let Some(end) = xml[start..].find("</quality>") {
            xml[start + 9..start + end].trim().parse::<u32>().unwrap_or(50)
        } else {
            50
        }
    } else if let Some(start) = xml_lower.find("tt:quality") {
        if let Some(end) = xml[start..].find("</tt:quality>") {
            xml[start + 11..start + end].trim().parse::<u32>().unwrap_or(50)
        } else {
            50
        }
    } else {
        50
    };

    VideoEncoderConfiguration {
        token,
        name,
        encoding,
        width,
        height,
        framerate,
        bitrate,
        encoding_interval,
        quality,
        govroup_length: None,
    }
}

/// 🎯 从完整响应中提取视频编码配置（兜底解析）
fn parse_single_encoder_config_from_full_response(xml: &str) -> VideoEncoderConfiguration {
    let xml_lower = xml.to_lowercase();

    // 解析 token
    let token = if let Some(start) = xml_lower.find("token=") {
        let after = &xml[start + 6..];
        let end_quote = after.find('"').unwrap_or(after.len());
        after[..end_quote].to_string()
    } else {
        "config_0".to_string()
    };

    // 解析名称
    let name = if let Some(start) = xml_lower.find("<name>") {
        if let Some(end) = xml[start..].find("</name>") {
            xml[start + 6..start + end].trim().to_string()
        } else {
            "Default".to_string()
        }
    } else {
        "Default".to_string()
    };

    // 解析编码格式 - 支持多种格式
    let encoding = if let Some(start) = xml_lower.find("<encoding>") {
        if let Some(end) = xml[start..].find("</encoding>") {
            xml[start + 10..start + end].trim().to_string()
        } else {
            "H.264".to_string()
        }
    } else if let Some(start) = xml_lower.find("tt:encoding") {
        if let Some(end) = xml[start..].find("</tt:encoding>") {
            xml[start + 12..start + end].trim().to_string()
        } else {
            "H.264".to_string()
        }
    } else {
        "H.264".to_string()
    };

    // 解析分辨率 - 支持多种格式
    let (width, height) = parse_resolution(xml);

    // 如果分辨率仍然为0，尝试从其他格式提取
    let (width, height) = if width == 0 || height == 0 {
        parse_resolution_from_full_response(xml)
    } else {
        (width, height)
    };

    // 解析帧率 - 支持多种格式
    let framerate = if let Some(start) = xml_lower.find("<framerate>") {
        if let Some(end) = xml[start..].find("</framerate>") {
            xml[start + 11..start + end].trim().parse::<u32>().unwrap_or(25)
        } else {
            25
        }
    } else if let Some(start) = xml_lower.find("tt:framerate") {
        if let Some(end) = xml[start..].find("</tt:framerate>") {
            xml[start + 13..start + end].trim().parse::<u32>().unwrap_or(25)
        } else {
            25
        }
    } else {
        25
    };

    // 解析码率 - 支持多种格式
    let bitrate = if let Some(start) = xml_lower.find("<bitrate>") {
        if let Some(end) = xml[start..].find("</bitrate>") {
            xml[start + 9..start + end].trim().parse::<u32>().unwrap_or(2048)
        } else {
            2048
        }
    } else if let Some(start) = xml_lower.find("tt:bitrate") {
        if let Some(end) = xml[start..].find("</tt:bitrate>") {
            xml[start + 11..start + end].trim().parse::<u32>().unwrap_or(2048)
        } else {
            2048
        }
    } else {
        2048
    };

    // 解析编码间隔 - 支持多种格式
    let encoding_interval = if let Some(start) = xml_lower.find("<encodinginterval>") {
        if let Some(end) = xml[start..].find("</encodinginterval>") {
            xml[start + 18..start + end].trim().parse::<u32>().unwrap_or(1)
        } else {
            1
        }
    } else if let Some(start) = xml_lower.find("tt:encodinginterval") {
        if let Some(end) = xml[start..].find("</tt:encodinginterval>") {
            xml[start + 20..start + end].trim().parse::<u32>().unwrap_or(1)
        } else {
            1
        }
    } else {
        1
    };

    // 解析质量 - 支持多种格式
    let quality = if let Some(start) = xml_lower.find("<quality>") {
        if let Some(end) = xml[start..].find("</quality>") {
            xml[start + 9..start + end].trim().parse::<u32>().unwrap_or(50)
        } else {
            50
        }
    } else if let Some(start) = xml_lower.find("tt:quality") {
        if let Some(end) = xml[start..].find("</tt:quality>") {
            xml[start + 11..start + end].trim().parse::<u32>().unwrap_or(50)
        } else {
            50
        }
    } else {
        50
    };

    VideoEncoderConfiguration {
        token,
        name,
        encoding,
        width,
        height,
        framerate,
        bitrate,
        encoding_interval,
        quality,
        govroup_length: None,
    }
}

/// 🎯 从完整响应中提取分辨率（兜底解析）
fn parse_resolution_from_full_response(xml: &str) -> (u32, u32) {
    let mut width = 0;
    let mut height = 0;
    let xml_lower = xml.to_lowercase();

    // 查找 Width - 支持多种格式
    let width_patterns = [
        "<tt:width>",
        "<trt:width>",
        "<width>",
    ];
    for pattern in &width_patterns {
        if let Some(start) = xml_lower.find(pattern) {
            if let Some(end) = xml[start..].find("</width>") {
                if let Ok(w) = xml[start + pattern.len()..start + end].trim().parse::<u32>() {
                    width = w;
                    break;
                }
            }
        }
    }

    // 查找 Height - 支持多种格式
    let height_patterns = [
        "<tt:height>",
        "<trt:height>",
        "<height>",
    ];
    for pattern in &height_patterns {
        if let Some(start) = xml_lower.find(pattern) {
            if let Some(end) = xml[start..].find("</height>") {
                if let Ok(h) = xml[start + pattern.len()..start + end].trim().parse::<u32>() {
                    height = h;
                    break;
                }
            }
        }
    }

    (width, height)
}

/// 🎯 设置视频编码配置（SetVideoEncoderConfiguration）
/// 真正通过 ONVIF 协议设置设备参数
pub async fn set_video_encoder_configuration(
    url: &str,
    username: &str,
    password: &str,
    config: &VideoEncoderConfiguration,
) -> Result<bool, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())?;

    // 构建 SOAP 请求
    let body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:trt="http://www.onvif.org/ver10/media/wsdl">
    <soap:Body>
        <trt:SetVideoEncoderConfiguration>
            <trt:Configuration>
                <trt:Token>{}</trt:Token>
                <trt:Name>{}</trt:Name>
                <trt:UseCount>1</trt:UseCount>
                <trt:Encoding>{}</trt:Encoding>
                <trt:Resolution>
                    <tt:Width>{}</tt:Width>
                    <tt:Height>{}</tt:Height>
                </trt:Resolution>
                <trt:Quality>{}</trt:Quality>
                <trt:FrameRate>{}</trt:FrameRate>
                <trt:Bitrate>{}</trt:Bitrate>
                <trt:EncodingInterval>{}</trt:EncodingInterval>
            </trt:Configuration>
            <trt:ForcePersistence>true</trt:ForcePersistence>
        </trt:SetVideoEncoderConfiguration>
    </soap:Body>
</soap:Envelope>"#,
        config.token,
        config.name,
        config.encoding,
        config.width,
        config.height,
        config.quality,
        config.framerate,
        config.bitrate,
        config.encoding_interval
    );

    // 使用媒体服务端点
    let media_url = url.replace("/device_service", "/media_service");

    let response = client
        .post(&media_url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .header(
            "SOAPAction",
            "http://www.onvif.org/ver10/media/wsdl/SetVideoEncoderConfiguration",
        )
        .basic_auth(username, Some(password))
        .body(body.clone())
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        // 回退到设备服务端点
        let response = client
            .post(url)
            .header("Content-Type", "application/soap+xml; charset=utf-8")
            .header(
                "SOAPAction",
                "http://www.onvif.org/ver10/media/wsdl/SetVideoEncoderConfiguration",
            )
            .basic_auth(username, Some(password))
            .body(body)
            .send()
            .await
            .map_err(|e| format!("请求失败: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("HTTP错误: {}", response.status()));
        }

        let text = response
            .text()
            .await
            .map_err(|e| format!("读取响应失败: {}", e))?;

        check_set_config_response(&text)
    } else {
        let text = response
            .text()
            .await
            .map_err(|e| format!("读取响应失败: {}", e))?;

        check_set_config_response(&text)
    }
}

/// 🎯 检查设置配置的响应
fn check_set_config_response(xml: &str) -> Result<bool, String> {
    let xml_lower = xml.to_lowercase();

    // 检查是否包含成功响应
    if xml_lower.contains("<setvideoencoderconfiguration>") || xml_lower.contains("<trt:setvideoencoderconfiguration>") {
        return Ok(true);
    }

    // 检查是否有错误
    if xml_lower.contains("<fault") || xml_lower.contains("<error") {
        return Err("设备返回错误响应".into());
    }

    // 如果响应包含 envelope 和 body，但没有错误，认为成功
    if xml_lower.contains("<envelope") && xml_lower.contains("<body") {
        return Ok(true);
    }

    // 有些设备返回非标准 SOAP 响应，但仍包含有用的配置信息
    // 如果响应包含配置信息，认为成功
    if xml_lower.contains("<configuration") || xml_lower.contains("<trt:configuration") {
        log::warn!("[ONVIF] ⚠️ 响应不是标准 SOAP 消息，但包含配置信息，认为成功");
        return Ok(true);
    }

    Err("无法解析响应".into())
}
