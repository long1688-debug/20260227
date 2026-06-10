use base64::Engine;
use reqwest::Client;
use roxmltree::Document;
use sha1::Digest;
use std::time::{Duration, SystemTime};
use thiserror::Error;

/// XML 杞箟鍑芥暟 - 闃叉鐢ㄦ埛鍚?瀵嗙爜涓殑鐗规畩瀛楃鐮村潖 SOAP 璇锋眰
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// 馃幆 淇 URL 涓殑绔彛鍙凤紙璁惧鍙兘杩斿洖 RTSP 绔彛 554锛岄渶瑕佹浛鎹负姝ｇ‘鐨?ONVIF 绔彛锛?fn fix_url_port(url: &str, correct_port: u16) -> String {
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

/// 馃幆 淇 PTZ URL 涓殑绔彛锛氬鏋滅鍙ｆ槸 RTSP 绔彛锛?54/8554锛夛紝鏇挎崲涓?2000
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

/// 馃幆 鐢熸垚 ONVIF WS-Security PasswordDigest
/// ONVIF瑙勮寖: digest = Base64(SHA1(nonce_raw_bytes + created + password))
/// 娉ㄦ剰: nonce 鍙備笌SHA1璁＄畻鏃跺繀椤讳娇鐢ㄥ師濮嬪瓧鑺傦紝鑰岄潪Base64缂栫爜鍚庣殑瀛楃涓?struct OnvifAuthTokens {
    nonce_base64: String, // Base64缂栫爜鐨刵once锛堢敤浜嶴OAP璇锋眰锛?    created: String,      // ISO 8601鏃堕棿鎴?    digest: String,       // Base64缂栫爜鐨凷HA1鎽樿
}

fn generate_onvif_auth_tokens(password: &str) -> OnvifAuthTokens {
    let engine = base64::engine::general_purpose::STANDARD;

    // 1. 鐢熸垚16瀛楄妭闅忔満nonce
    let nonce_raw: [u8; 16] = rand::random();
    let nonce_base64 = engine.encode(nonce_raw);

    // 2. 鐢熸垚UTC鏃堕棿鎴?    let created = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S.000Z")
        .to_string();

    // 3. 璁＄畻digest = Base64(SHA1(nonce_raw + created + password))
    // 馃幆 鍏抽敭: nonce蹇呴』浣跨敤鍘熷瀛楄妭锛屼笉鏄疊ase64瀛楃涓?    let mut hasher = sha1::Sha1::new();
    sha1::Digest::update(&mut hasher, &nonce_raw); // 鍘熷瀛楄妭!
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

/// ONVIF 璁よ瘉妯″紡
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    /// 鏃犺璇?+ WS-Security Digest锛堣鐩?9%璁惧锛?    PreferDigest,
}

impl Default for AuthMode {
    fn default() -> Self {
        AuthMode::PreferDigest
    }
}

#[derive(Debug, Error)]
pub enum OnvifError {
    #[error("HTTP璇锋眰澶辫触: {0}")]
    Request(#[from] reqwest::Error),
    #[error("璁惧杩斿洖閿欒: HTTP {status} - {body}")]
    DeviceResponse { status: u16, body: String },
    #[error("璁惧鏈敞鍐?)]
    DeviceNotFound,
}

/// ONVIF 娴?URI 淇℃伅
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamUri {
    /// 涓荤爜娴?RTSP 鍦板潃
    pub uri: String,
    /// 鍗忚绫诲瀷
    pub protocol: String,
    /// 瓒呮椂
    pub timeout: String,
    /// 鎵€鏈夌爜娴佸湴鍧€锛堜富鐮佹祦+瀛愮爜娴侊紝閫楀彿鍒嗛殧锛?    pub media_urls: String,
}

/// 馃幆 ONVIF 璁惧淇℃伅
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeviceInfo {
    pub manufacturer: String,
    pub model: String,
    pub firmware_version: String,
    pub serial_number: String,
    pub hardware_id: String,
}

/// ONVIF 浜戝彴鎽勫儚鏈?#[derive(Clone)]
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
    /// PTZ 鏈嶅姟鍦板潃锛堣繍琛屾椂妫€娴嬶紝None琛ㄧず鏈娴嬪埌PTZ鏈嶅姟锛?    ptz_service_url: Option<String>,
    /// PTZ 鑳藉姏鏍囪锛堣繍琛屾椂妫€娴嬬紦瀛橈級
    has_ptz: Option<bool>,
    /// 馃幆 鐢ㄦ埛鑷畾涔?ONVIF 閰嶇疆
    onvif_port: Option<u16>,
    onvif_path: Option<String>,
    /// 馃幆 浜戝彴閫熷害閰嶇疆 (榛樿 0.5)
    ptz_speed: f64,
}

impl OnvifCamera {
    /// 鍒涘缓鏂扮殑 ONVIF 鎽勫儚鏈哄疄渚?    pub fn new(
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
            has_ptz: None,
        }
    }

    /// 鑾峰彇 IP 鍦板潃
    pub fn ip(&self) -> &str {
        &self.ip
    }

    /// 鑾峰彇绔彛
    pub fn port(&self) -> u16 {
        self.port
    }

    /// 鑾峰彇鐢ㄦ埛鍚?    pub fn username(&self) -> &str {
        &self.username
