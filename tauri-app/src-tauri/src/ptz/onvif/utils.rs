use base64::Engine;
use sha1::Digest;

/// XML 转义函数 - 防止用户名/密码中的特殊字符破坏 SOAP 请求
pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// 修正 URL 中的端口号（设备可能返回 RTSP 端口 554，需要替换为正确的 ONVIF 端口）
pub fn fix_url_port(url: &str, correct_port: u16) -> String {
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

/// 修正 PTZ URL 中的端口：如果端口是 RTSP 端口（554/8554），替换为 2000
pub fn fix_ptz_url_port(url: &str) -> String {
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

/// ONVIF WS-Security PasswordDigest 认证令牌
pub struct OnvifAuthTokens {
    pub nonce_base64: String,
    pub created: String,
    pub digest: String,
}

/// 生成 ONVIF WS-Security PasswordDigest
/// ONVIF规范: digest = Base64(SHA1(nonce_raw_bytes + created + password))
pub fn generate_onvif_auth_tokens(password: &str) -> OnvifAuthTokens {
    let engine = base64::engine::general_purpose::STANDARD;

    let nonce_raw: [u8; 16] = rand::random();
    let nonce_base64 = engine.encode(nonce_raw);

    let created = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S.000Z")
        .to_string();

    let mut hasher = sha1::Sha1::new();
    sha1::Digest::update(&mut hasher, &nonce_raw);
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

/// 从位置空间 URI 派生速度空间 URI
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
        "http://www.onvif.org/ver10/tptz/PanTiltSpaces/VelocityGenericSpace".to_string()
    }
}
