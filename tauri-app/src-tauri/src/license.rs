// 授权管理模块 - 迁移自 license-integration-v2.js
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

const PUBKEY_V1: &[u8; 32] = include_bytes!("../keys/license_pubkey_v1.bin");

static LICENSE_PUBLIC_KEYS: &[(&str, &[u8; 32])] = &[("v1", PUBKEY_V1)];

fn lookup_public_key(key_id: &str) -> Option<&'static [u8; 32]> {
    LICENSE_PUBLIC_KEYS
        .iter()
        .find(|(id, _)| *id == key_id)
        .map(|(_, pk)| *pk)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LicenseType {
    Permanent,
    Temporary,
    Trial,
}

impl LicenseType {
    pub fn as_str(&self) -> &'static str {
        match self {
            LicenseType::Permanent => "permanent",
            LicenseType::Temporary => "temporary",
            LicenseType::Trial => "trial",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "permanent" => Some(LicenseType::Permanent),
            "temporary" => Some(LicenseType::Temporary),
            "trial" => Some(LicenseType::Trial),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LicenseHeader {
    pub prefix: String,
    pub license_type_tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    pub machine_id: String,
    pub license_type: String,
    pub expiry_date: Option<String>,
    pub max_devices: u32,
    pub issued_at: String,
    pub key_id: String,
    // 适用产品（teacher=教师端 / vms=视频管理系统）；缺省为通用码，任何产品可用
    #[serde(default)]
    pub product: Option<String>,
}

impl Payload {
    pub fn to_json_bytes(&self) -> Vec<u8> {
        let mut ordered = serde_json::json!({
            "machine_id": self.machine_id,
            "license_type": self.license_type,
            "expiry_date": self.expiry_date,
            "max_devices": self.max_devices,
            "issued_at": self.issued_at,
            "key_id": self.key_id,
        });
        // 与服务端一致：通用码不带 product 字段
        if let Some(p) = &self.product {
            ordered["product"] = serde_json::Value::String(p.clone());
        }
        serde_json::to_vec(&ordered).unwrap_or_default()
    }

    pub fn to_base64(&self) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(self.to_json_bytes())
    }
}

#[derive(Debug, Clone)]
pub struct SignatureBytes(pub [u8; 64]);

impl SignatureBytes {
    pub fn to_base64(&self) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(self.0)
    }

    pub fn from_base64(s: &str) -> Option<Self> {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(s).ok()?;
        if bytes.len() != 64 {
            return None;
        }
        let mut arr = [0u8; 64];
        arr.copy_from_slice(&bytes);
        Some(SignatureBytes(arr))
    }
}

#[derive(Debug)]
pub enum ParseError {
    InvalidFormat,
    InvalidBase64,
    InvalidJson,
    InvalidSignatureLength,
    LegacyCode,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::InvalidFormat => write!(f, "授权码格式无效"),
            ParseError::InvalidBase64 => write!(f, "Base64 解码失败"),
            ParseError::InvalidJson => write!(f, "载荷 JSON 解析失败"),
            ParseError::InvalidSignatureLength => write!(f, "签名长度无效"),
            ParseError::LegacyCode => write!(f, "旧版授权码格式"),
        }
    }
}

pub fn parse_license_code(code: &str) -> Result<(LicenseHeader, Payload, Vec<u8>), ParseError> {
    use base64::Engine;
    let parts: Vec<&str> = code.split('-').collect();
    if parts.len() < 4 {
        return Err(ParseError::InvalidFormat);
    }

    let prefix = parts[0].to_string();
    let license_type_tag = parts[1].to_string();
    let payload_b64 = parts[parts.len() - 2];
    let signature_b64 = parts[parts.len() - 1];

    let payload_bytes = base64::engine::general_purpose::STANDARD
        .decode(payload_b64)
        .map_err(|_| ParseError::InvalidBase64)?;

    let payload: Payload = serde_json::from_slice(&payload_bytes)
        .map_err(|_| ParseError::InvalidJson)?;

    let signature_bytes = base64::engine::general_purpose::STANDARD
        .decode(signature_b64)
        .map_err(|_| ParseError::InvalidBase64)?;
    if signature_bytes.len() != 64 {
        return Err(ParseError::InvalidSignatureLength);
    }

    Ok((
        LicenseHeader { prefix, license_type_tag },
        payload,
        signature_bytes,
    ))
}

/// 取授权码内 payload 的原始 Base64 文本。
/// 验签必须针对签发时的原始字节：serde_json 默认按键名排序输出字段，
/// 与服务端 JSON.stringify 的字段顺序不同，重新序列化后再验签必然失败。
pub fn payload_raw_b64(code: &str) -> Option<&str> {
    let parts: Vec<&str> = code.split('-').collect();
    if parts.len() < 4 {
        return None;
    }
    Some(parts[parts.len() - 2])
}

pub fn is_legacy_code(code: &str) -> bool {
    let parts: Vec<&str> = code.split('-').collect();
    if parts.len() != 4 && parts.len() != 5 {
        return false;
    }
    if parts[1] != "PRO" && parts[1] != "TRL" {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        if i == 1 {
            continue;
        }
        if !part.chars().all(|c| c.is_alphanumeric()) {
            return false;
        }
    }
    true
}

pub fn verify_signature(payload_bytes: &[u8], signature: &[u8], public_key: &[u8; 32]) -> bool {
    use ed25519_dalek::{VerifyingKey, Signature};
    let pk = match VerifyingKey::from_bytes(public_key) {
        Ok(pk) => pk,
        Err(_) => return false,
    };
    if signature.len() != 64 {
        return false;
    }
    let sig = match Signature::from_slice(signature) {
        Ok(s) => s,
        Err(_) => return false,
    };
    pk.verify_strict(payload_bytes, &sig).is_ok()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RegistrationInfo {
    pub activated: bool,
    pub machine_code: String,
    pub registration_code: Option<String>,
    pub user_name: String,
    pub license_type: String, // "permanent" or "temporary"
    pub trial_months: Option<u32>,
    pub register_date: Option<String>,
    pub expiry_date: Option<String>,
    pub device_count: u32,
    #[serde(default)]
    pub signature: Option<String>,
    #[serde(default)]
    pub payload: Option<String>,
    #[serde(default)]
    pub key_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegistrationStatus {
    pub activated: bool,
    pub info: Option<RegistrationInfo>,
    pub machine_code: String,
    pub trial: Option<TrialInfo>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TrialInfo {
    pub start_time: u64,
    pub end_time: u64,
    pub remaining: u64,
}

const TRIAL_MINUTES: u64 = 30;

// ==================== 授权服务器配置 ====================
// 授权服务器地址从 config/network.ini 的 [license] 段读取
// 默认使用本机 IP:8083（由 network_config::default_config() 设置）
// 上线部署时在 network.ini 中配置 public_host 为公网授权服务器地址
// 教师端激活注册码时若未显式填写服务器地址，将使用此默认值

/// 从全局网络配置读取授权服务器默认地址（config/network.ini 的 [license] 段）
pub fn default_auth_server_url() -> String {
    crate::network_config::get_service_url("license", "http")
}

pub fn generate_machine_code() -> String {
    if let Some(serial) = get_baseboard_serial() {
        let machine_data = format!("{}|{}|{}", serial, std::env::consts::OS, std::env::consts::ARCH);
        return hash_to_machine_code(&machine_data);
    }

    let mac = get_mac_address();
    if !mac.is_empty() {
        let machine_data = format!("{}|{}|{}", mac, std::env::consts::OS, std::env::consts::ARCH);
        return hash_to_machine_code(&machine_data);
    }

    use sysinfo::System;
    let sys = System::new_all();
    let cpu_info = sys.cpus().first().map(|cpu| cpu.brand()).unwrap_or("unknown");
    let hostname = System::host_name().unwrap_or_default();
    let fallback_data = format!("{}|{}|{}", cpu_info, hostname, std::env::consts::ARCH);
    hash_to_machine_code(&fallback_data)
}

#[cfg(target_os = "windows")]
fn get_baseboard_serial() -> Option<String> {
    let mut cmd = std::process::Command::new("wmic");
    cmd.args(["baseboard", "get", "serialnumber", "/value"]);
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let output = cmd.output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Some(value) = line.strip_prefix("SerialNumber=") {
            let serial = value.trim();
            if !serial.is_empty()
                && !serial.contains("To be filled")
                && !serial.contains("O.E.M")
                && serial != "0"
                && serial != "1"
            {
                return Some(serial.to_string());
            }
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn get_baseboard_serial() -> Option<String> {
    None
}

fn get_mac_address() -> String {
    // 简单实现：使用网络接口获取 MAC
    // 在生产环境中可能需要更完善的实现
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let mut cmd = Command::new("getmac");
        cmd.arg("/NH")
            .arg("/FO")
            .arg("CSV");
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let output = cmd.output().ok();

        if let Some(output) = output {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split(',').collect();
                if parts.len() > 0 {
                    let mac = parts[0].trim().replace("-", ":");
                    if mac.len() == 17 {
                        return mac.to_uppercase();
                    }
                }
            }
        }
    }

    String::new()
}

fn hash_to_machine_code(data: &str) -> String {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    hasher.update(data.as_bytes());
    let hash = hasher.finalize();
    let hash_hex = format!("{:x}", hash);

    // 格式化为 XXXX-XXXX-XXXX-XXXX
    let chars: Vec<char> = hash_hex.to_uppercase().chars().collect();
    format!(
        "{}-{}-{}-{}",
        chars[0..4].iter().collect::<String>(),
        chars[4..8].iter().collect::<String>(),
        chars[8..12].iter().collect::<String>(),
        chars[12..16].iter().collect::<String>()
    )
}

// 获取注册数据文件路径
fn get_registration_data_dir(app_data_dir: PathBuf) -> PathBuf {
    app_data_dir.join("registration")
}

fn get_db_file(app_data_dir: PathBuf) -> PathBuf {
    get_registration_data_dir(app_data_dir).join("codes.json")
}

fn get_registration_file(app_data_dir: PathBuf) -> PathBuf {
    get_registration_data_dir(app_data_dir).join("registration.json")
}

// 初始化注册码数据库（如果不存在）
fn init_codes_db(app_data_dir: &PathBuf) -> Result<(), String> {
    let codes_file = get_db_file(app_data_dir.clone());

    if codes_file.exists() {
        return Ok(());
    }

    // 创建注册数据目录
    let data_dir = get_registration_data_dir(app_data_dir.clone());
    fs::create_dir_all(&data_dir).map_err(|e| format!("创建目录失败: {}", e))?;

    // 创建初始注册码数据库
    let default_codes = serde_json::json!([
        {
            "code": "DEMO-PRO-2024-0001",
            "status": "active",
            "licenseType": "permanent",
            "trialMonths": null,
            "maxDevices": 1,
            "usedMachineCodes": [],
            "createdAt": Utc::now().to_rfc3339(),
            "createdBy": "system"
        },
        {
            "code": "DEMO-TRL-2024-0001",
            "status": "active",
            "licenseType": "temporary",
            "trialMonths": 3,
            "maxDevices": 1,
            "usedMachineCodes": [],
            "createdAt": Utc::now().to_rfc3339(),
            "createdBy": "system"
        }
    ]);

    write_json_file(&codes_file, &default_codes)
        .map_err(|e| format!("初始化注册码数据库失败: {}", e))
}

// 读取 JSON 数据
fn read_json_file<T: serde::de::DeserializeOwned>(path: &PathBuf) -> Option<T> {
    if path.exists() {
        let content = fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    } else {
        None
    }
}

// 写入 JSON 数据
fn write_json_file<T: Serialize>(path: &PathBuf, data: &T) -> Result<(), String> {
    let content = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    fs::write(path, content).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_machine_code() -> String {
    generate_machine_code()
}

#[tauri::command]
pub fn get_registration_status(app_handle: tauri::AppHandle) -> Result<RegistrationStatus, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    let machine_code = generate_machine_code();
    let registration_file = get_registration_file(app_data_dir.clone());

    // 尝试加载注册信息
    if let Some(registration) = read_json_file::<RegistrationInfo>(&registration_file) {
        if registration.activated {
            if let (Some(sig_b64), Some(payload_b64), Some(key_id)) =
                (&registration.signature, &registration.payload, &registration.key_id)
            {
                use base64::Engine;
                let revalid = (|| -> Option<bool> {
                    let public_key = lookup_public_key(key_id)?;
                    let sig_bytes = base64::engine::general_purpose::STANDARD.decode(sig_b64).ok()?;
                    let payload_bytes = base64::engine::general_purpose::STANDARD.decode(payload_b64).ok()?;
                    if !verify_signature(&payload_bytes, &sig_bytes, public_key) {
                        return Some(false);
                    }
                    let payload: Payload = serde_json::from_slice(&payload_bytes).ok()?;
                    // machine_id 为空 = 未绑定码（激活时未回填机器码的历史数据），不做机器匹配
                    if !payload.machine_id.is_empty() && payload.machine_id != machine_code {
                        return Some(false);
                    }
                    if let Some(ref expiry_str) = payload.expiry_date {
                        if let Ok(expiry_date) = expiry_str.parse::<DateTime<Utc>>() {
                            if expiry_date < Utc::now() {
                                return Some(false);
                            }
                        }
                    }
                    Some(true)
                })();
                if revalid != Some(true) {
                    let _ = fs::remove_file(&registration_file);
                    return start_trial(&registration_file);
                }
            } else {
                let _ = fs::remove_file(&registration_file);
                return start_trial(&registration_file);
            }

            // 检查是否过期
            if registration.license_type == "temporary" || registration.license_type == "trial" {
                if let Some(expiry_str) = &registration.expiry_date {
                    if let Ok(expiry_date) = expiry_str.parse::<DateTime<Utc>>() {
                        if expiry_date < Utc::now() {
                            // 已过期，删除注册信息
                            let _ = fs::remove_file(&registration_file);
                            return start_trial(&registration_file);
                        }
                    }
                }
            }

            return Ok(RegistrationStatus {
                activated: true,
                info: Some(registration),
                machine_code,
                trial: None,
            });
        } else if registration.license_type == "trial" {
            // 未激活的试用记录：每次启动教师端都重新发放 30 分钟试用
            // （产品策略：不因上次到期而锁死；激活后走 activated 分支，不受影响）
            return start_trial(&registration_file);
        }
    }

    // 无任何记录，开始新试用
    start_trial(&registration_file)
}

fn start_trial(registration_file: &PathBuf) -> Result<RegistrationStatus, String> {
    let now = Utc::now();
    let trial_end = now + chrono::Duration::minutes(TRIAL_MINUTES as i64);
    let now_millis = now.timestamp_millis() as u64;
    let end_millis = trial_end.timestamp_millis() as u64;

    let trial_info = TrialInfo {
        start_time: now_millis,
        end_time: end_millis,
        remaining: end_millis.saturating_sub(now_millis),
    };

    // 使用统一的 RegistrationInfo 结构保存试用信息
    let trial_registration = RegistrationInfo {
        activated: false,
        machine_code: generate_machine_code(),
        registration_code: None,
        user_name: "试用用户".to_string(),
        license_type: "trial".to_string(),
        trial_months: None,
        register_date: Some(now.to_rfc3339()),
        expiry_date: Some(trial_end.to_rfc3339()),
        device_count: 1,
        signature: None,
        payload: None,
        key_id: None,
    };

    let _ = write_json_file(registration_file, &trial_registration);

    Ok(RegistrationStatus {
        activated: false,
        info: None,
        machine_code: generate_machine_code(),
        trial: Some(trial_info),
    })
}

// 说明：试用状态由 check_registration_status 决定——未激活时每次启动都重新发放
// TRIAL_MINUTES 分钟试用，不再复用或锁死旧试用记录。

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivateRequest {
    pub registration_code: String,
    pub user_name: String,
    pub server_url: Option<String>,
    // 产品分类（teacher=教师端 / vms=视频管理系统），缺省按教师端处理
    pub product: Option<String>,
}

// 教师端激活默认绑定的产品分类
const DEFAULT_ACTIVATE_PRODUCT: &str = "teacher";

// 产品名称（用于提示文案）
fn product_display_name(product: &str) -> &'static str {
    match product {
        "teacher" => "教师端",
        "vms" => "视频管理系统",
        _ => "指定产品",
    }
}

// 码内 product 与本客户端不符时拒绝激活/校验
// （product 进签名 payload 即按产品隔离；不带 product 的存量码任何产品可用）
fn product_mismatch(product: &Option<String>) -> bool {
    matches!(product.as_deref(), Some(p) if p != DEFAULT_ACTIVATE_PRODUCT)
}

#[tauri::command]
pub async fn activate_registration(
    app_handle: tauri::AppHandle,
    request: ActivateRequest,
) -> Result<ActivationResult, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    // 初始化注册码数据库（如果不存在）
    let _ = init_codes_db(&app_data_dir);

    let machine_code = generate_machine_code();
    use base64::Engine;

    // 服务器地址：未绑定码必须联网完成绑定；旧格式码的在线验证复用同一地址
    // （兼容用户按旧格式填写 http://host:8083/api 的情况，剥离尾部 /api）
    let server_url = request
        .server_url
        .clone()
        .unwrap_or_else(default_auth_server_url);
    let server_url = server_url.trim_end_matches('/').to_string();
    let server_url = if server_url.ends_with("/api") {
        server_url[..server_url.len() - "/api".len()].to_string()
    } else {
        server_url
    };

    if let Ok((_header, payload, signature)) = parse_license_code(&request.registration_code) {
        let public_key = match lookup_public_key(&payload.key_id) {
            Some(pk) => pk,
            None => {
                return Ok(ActivationResult {
                    success: false,
                    message: "授权码使用的密钥版本未知，请更新教师端或联系销售".to_string(),
                    info: None,
                    error_code: Some("LICENSE_KEY_ID_UNKNOWN".to_string()),
                });
            }
        };
        // 按码内原始字节验签：serde_json 重新序列化会按字段名排序，与签发时的字节不一致
        let payload_b64 = payload_raw_b64(&request.registration_code)
            .unwrap_or_default()
            .to_string();
        let payload_bytes = match base64::engine::general_purpose::STANDARD.decode(&payload_b64) {
            Ok(bytes) => bytes,
            Err(_) => payload.to_json_bytes(),
        };
        if !verify_signature(&payload_bytes, &signature, public_key) {
            return Ok(ActivationResult {
                success: false,
                message: "授权码无效或已被篡改".to_string(),
                info: None,
                error_code: Some("LICENSE_SIGNATURE_INVALID".to_string()),
            });
        }
        // 产品隔离：签名有效后比对码内 product，非教师端的码不得在本产品激活
        if product_mismatch(&payload.product) {
            let name = product_display_name(payload.product.as_deref().unwrap_or_default());
            return Ok(ActivationResult {
                success: false,
                message: format!("该授权码仅限{}使用，无法在教师端激活", name),
                info: None,
                error_code: Some("LICENSE_PRODUCT_MISMATCH".to_string()),
            });
        }

        // 未绑定码（签发时机器码留空）：必须联网到许可证服务器完成绑定。
        // 服务器校验该码尚未被占用后回填本机机器码并重签一张绑定码，
        // 绑定结果同时写入服务器审计，控制台的签发记录里可以看到绑定到了哪台机器。
        // 记录该码是否本就是绑定码：未绑定码在下方联网绑定时已写入服务器审计，
        // 已绑定码（可离线激活）则靠 report_activation_online 回传控制台
        let was_already_bound = !payload.machine_id.is_empty();
        let (payload, signature, payload_b64, effective_code) = if payload.machine_id.is_empty() {
            let bound_code = match bind_license_online(
                &request.registration_code,
                &machine_code,
                &server_url,
                &request.user_name,
            )
            .await
            {
                Ok(code) => code,
                Err((msg, code)) => {
                    return Ok(ActivationResult {
                        success: false,
                        message: msg,
                        info: None,
                        error_code: Some(code),
                    });
                }
            };
            match parse_license_code(&bound_code) {
                Ok((_header, bound_payload, bound_signature)) => {
                    let bound_b64 = payload_raw_b64(&bound_code).unwrap_or_default().to_string();
                    let bound_pk = match lookup_public_key(&bound_payload.key_id) {
                        Some(pk) => pk,
                        None => {
                            return Ok(ActivationResult {
                                success: false,
                                message: "授权码使用的密钥版本未知，请更新教师端或联系销售".to_string(),
                                info: None,
                                error_code: Some("LICENSE_KEY_ID_UNKNOWN".to_string()),
                            });
                        }
                    };
                    let bound_bytes = match base64::engine::general_purpose::STANDARD.decode(&bound_b64)
                    {
                        Ok(bytes) => bytes,
                        Err(_) => bound_payload.to_json_bytes(),
                    };
                    if !verify_signature(&bound_bytes, &bound_signature, bound_pk) {
                        return Ok(ActivationResult {
                            success: false,
                            message: "服务器返回的绑定码校验失败，请重试或联系管理员".to_string(),
                            info: None,
                            error_code: Some("LICENSE_SIGNATURE_INVALID".to_string()),
                        });
                    }
                    if bound_payload.machine_id != machine_code {
                        return Ok(ActivationResult {
                            success: false,
                            message: "服务器返回的绑定码与本机不符，请重试或联系管理员".to_string(),
                            info: None,
                            error_code: Some("LICENSE_MACHINE_MISMATCH".to_string()),
                        });
                    }
                    (bound_payload, bound_signature, bound_b64, bound_code)
                }
                Err(_) => {
                    return Ok(ActivationResult {
                        success: false,
                        message: "服务器返回的绑定码格式无效，请重试或联系管理员".to_string(),
                        info: None,
                        error_code: Some("LICENSE_SIGNATURE_INVALID".to_string()),
                    });
                }
            }
        } else {
            (payload, signature, payload_b64, request.registration_code.clone())
        };

        if payload.machine_id != machine_code {
            return Ok(ActivationResult {
                success: false,
                message: "授权码与当前机器不匹配，请使用本机机器码重新申请".to_string(),
                info: None,
                error_code: Some("LICENSE_MACHINE_MISMATCH".to_string()),
            });
        }
        if let Some(ref expiry_str) = payload.expiry_date {
            if let Ok(expiry_date) = expiry_str.parse::<DateTime<Utc>>() {
                if expiry_date < Utc::now() {
                    return Ok(ActivationResult {
                        success: false,
                        message: "授权码已过期，请续期或重新申请".to_string(),
                        info: None,
                        error_code: Some("LICENSE_EXPIRED".to_string()),
                    });
                }
            }
        }
        let now = Utc::now();
        let registration_info = RegistrationInfo {
            activated: true,
            machine_code: machine_code.clone(),
            registration_code: Some(effective_code),
            user_name: request.user_name.clone(),
            license_type: payload.license_type.clone(),
            trial_months: None,
            register_date: Some(now.to_rfc3339()),
            expiry_date: payload.expiry_date.clone(),
            device_count: payload.max_devices,
            signature: Some(base64::engine::general_purpose::STANDARD.encode(&signature)),
            // 保存码内原始 payload 字节，启动复核时按同样的字节验签
            payload: Some(payload_b64),
            key_id: Some(payload.key_id.clone()),
        };
        let registration_file = get_registration_file(app_data_dir.clone());
        if write_json_file(&registration_file, &registration_info).is_err() {
            return Ok(ActivationResult {
                success: false,
                message: "授权信息缓存写入失败".to_string(),
                info: None,
                error_code: Some("LICENSE_CACHE_WRITE_FAILED".to_string()),
            });
        }
        // 已绑定码：激活成功后尽力回传控制台（写激活审计、同步激活页填的用户名为学校名称）。
        // 离线或失败一律不影响本地激活结果
        if was_already_bound {
            let report_code = registration_info
                .registration_code
                .clone()
                .unwrap_or_default();
            report_activation_online(&server_url, &report_code, &machine_code, &request.user_name)
                .await;
        }
        return Ok(ActivationResult {
            success: true,
            message: "激活成功".to_string(),
            info: Some(registration_info),
            error_code: None,
        });
    }

    // SN 短码在线激活：16 位纯字母数字（无 - 分隔）走 /api/activate-by-sn 查表，
    // 含 - 分隔的长签名码走上方 parse_license_code 路径离线/在线验签
    if is_sn_code(&request.registration_code) {
        let sn_product = request
            .product
            .clone()
            .unwrap_or_else(|| DEFAULT_ACTIVATE_PRODUCT.to_string());
        return activate_by_sn_online(
            &request.registration_code,
            &request.user_name,
            &machine_code,
            &sn_product,
            &server_url,
        )
        .await;
    }

    if is_legacy_code(&request.registration_code) {
        return Ok(ActivationResult {
            success: false,
            message: "该授权码为旧格式，请联系销售换取新版授权码".to_string(),
            info: None,
            error_code: Some("LICENSE_LEGACY_CODE".to_string()),
        });
    }

    // 验证注册码格式
    if !is_valid_registration_code(&request.registration_code) {
        return Ok(ActivationResult {
            success: false,
            message: "注册码格式不正确".to_string(),
            info: None,
            error_code: None,
        });
    }

    // 尝试本地验证（离线模式）
    let codes_file = get_db_file(app_data_dir.clone());
    if let Ok(codes) = fs::read_to_string(&codes_file) {
        if let Ok(codes_array) = serde_json::from_str::<serde_json::Value>(&codes) {
            if let Some(codes) = codes_array.as_array() {
                for code in codes {
                    if let Some(code_str) = code.get("code").and_then(|v| v.as_str()) {
                        if code_str == request.registration_code {
                            if let Some(status) = code.get("status").and_then(|v| v.as_str()) {
                                if status == "active" || status == "used" {
                                    // 找到有效注册码（active 或已使用但允许多设备）
                                    return activate_locally(
                                        &app_data_dir,
                                        code,
                                        &request.registration_code,
                                        &request.user_name,
                                        &machine_code,
                                    )
                                    .await;
                                } else if status == "revoked" {
                                    return Ok(ActivationResult {
                                        success: false,
                                        message: "该注册码已被吊销".to_string(),
                                        info: None,
                                        error_code: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 尝试在线验证（统一授权管理端，地址已在函数开头统一解析）
    let product = request
        .product
        .clone()
        .unwrap_or_else(|| DEFAULT_ACTIVATE_PRODUCT.to_string());
    activate_online(
        &request.registration_code,
        &request.user_name,
        &machine_code,
        &product,
        &server_url,
    )
    .await
}

fn is_valid_registration_code(code: &str) -> bool {
    // 格式：兼容服务端生成的 5 段码（XXXX-PRO/TRL-XXXX-XXXX-XXXX）与历史 4 段码（XXXX-PRO/TRL-XXXX-XXXX）
    let parts: Vec<&str> = code.split('-').collect();
    if parts.len() != 4 && parts.len() != 5 {
        return false;
    }

    // 检查第二部分是否为 PRO 或 TRL
    if parts[1] != "PRO" && parts[1] != "TRL" {
        return false;
    }

    // 检查其他部分是否为字母数字
    for (i, part) in parts.iter().enumerate() {
        if i == 1 {
            continue;
        }
        if !part.chars().all(|c| c.is_alphanumeric()) {
            return false;
        }
    }

    true
}

async fn activate_locally(
    app_data_dir: &PathBuf,
    code: &serde_json::Value,
    registration_code: &str,
    user_name: &str,
    machine_code: &str,
) -> Result<ActivationResult, String> {
    let license_type = code
        .get("licenseType")
        .and_then(|v| v.as_str())
        .unwrap_or("temporary")
        .to_string();

    let trial_months = code
        .get("trialMonths")
        .and_then(|v| v.as_u64())
        .map(|m| m as u32);

    let max_devices = code
        .get("maxDevices")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u32;

    // 设备绑定检查
    let codes_file = get_db_file(app_data_dir.clone());
    let mut codes_list: Vec<RegistrationCodeEntry> = read_json_file(&codes_file).unwrap_or_default();

    if let Some(entry) = codes_list.iter_mut().find(|c| c.code == registration_code) {
        if entry.status == "revoked" {
            return Ok(ActivationResult {
                success: false,
                message: "该注册码已被吊销".to_string(),
                info: None,
                error_code: None,
            });
        }

        let already_bound = entry.used_machine_codes.iter().any(|m| m == machine_code);
        if !already_bound {
            if entry.used_machine_codes.len() as u32 >= entry.max_devices {
                return Ok(ActivationResult {
                    success: false,
                    message: format!(
                        "该注册码已达到最大设备数限制（{}台）",
                        entry.max_devices
                    ),
                    info: None,
                    error_code: None,
                });
            }
            entry.used_machine_codes.push(machine_code.to_string());
        }

        if entry.used_machine_codes.len() as u32 >= entry.max_devices {
            entry.status = "used".to_string();
        }

        write_json_file(&codes_file, &codes_list)
            .map_err(|e| format!("更新注册码状态失败: {}", e))?;
    }

    let expiry_date = if license_type == "permanent" {
        None
    } else {
        let months = trial_months.unwrap_or(1);
        let expiry = Utc::now() + chrono::Duration::days((months * 30) as i64);
        Some(expiry.to_rfc3339())
    };

    let registration_info = RegistrationInfo {
        activated: true,
        machine_code: machine_code.to_string(),
        registration_code: Some(registration_code.to_string()),
        user_name: user_name.to_string(),
        license_type,
        trial_months,
        register_date: Some(Utc::now().to_rfc3339()),
        expiry_date,
        device_count: max_devices,
        signature: None,
        payload: None,
        key_id: None,
    };

    // 保存注册信息
    let registration_file = get_registration_file(app_data_dir.clone());
    write_json_file(&registration_file, &registration_info)?;

    Ok(ActivationResult {
        success: true,
        message: "激活成功".to_string(),
        info: Some(registration_info),
        error_code: None,
    })
}

/// 未绑定码（签发时机器码留空）必须联网绑定：
/// 把本机机器码回传许可证服务器，由服务器校验该码未被占用后回填并重签一张绑定码。
/// 返回 (提示语, 错误码)
async fn bind_license_online(
    registration_code: &str,
    machine_code: &str,
    server_url: &str,
    user_name: &str,
) -> Result<String, (String, String)> {
    if server_url.trim().is_empty() {
        return Err((
            "该授权码为未绑定码，必须联网激活：请填写许可证服务器地址".to_string(),
            "LICENSE_BIND_REQUIRED".to_string(),
        ));
    }

    let body = serde_json::json!({
        "code": registration_code,
        "machine_id": machine_code,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        // 激活页填写的用户名（选填）：服务器写入绑定审计，控制台"学校"列自动同步
        "user_name": user_name,
    });

    match send_online_request(server_url, "/api/bind-license", &body).await {
        Ok(response) => {
            if response.get("success").and_then(|v| v.as_bool()) == Some(true) {
                if let Some(bound_code) = response.get("code").and_then(|v| v.as_str()) {
                    return Ok(bound_code.to_string());
                }
                return Err((
                    "服务器未返回绑定后的授权码，请重试或联系管理员".to_string(),
                    "LICENSE_BIND_REQUIRED".to_string(),
                ));
            }

            let err = response
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match err {
                "ALREADY_BOUND" => Err((
                    "该授权码已绑定到其它设备，无法在本机重复激活".to_string(),
                    "LICENSE_ALREADY_BOUND".to_string(),
                )),
                "EXPIRED" => Err((
                    "授权码已过期，请续期或重新申请".to_string(),
                    "LICENSE_EXPIRED".to_string(),
                )),
                "CODE_SIGNATURE_INVALID" | "CODE_FORMAT_INVALID" | "CODE_PAYLOAD_INVALID" => Err((
                    "授权码无效或已被篡改".to_string(),
                    "LICENSE_SIGNATURE_INVALID".to_string(),
                )),
                "MACHINE_ID_REQUIRED" | "CODE_REQUIRED" => Err((
                    "服务器拒绝绑定：缺少机器码".to_string(),
                    "LICENSE_BIND_REQUIRED".to_string(),
                )),
                other if !other.is_empty() => Err((
                    format!("服务器拒绝绑定：{}", other),
                    "LICENSE_BIND_REQUIRED".to_string(),
                )),
                _ => Err((
                    response
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("绑定失败")
                        .to_string(),
                    "LICENSE_BIND_REQUIRED".to_string(),
                )),
            }
        }
        Err(e) => Err((
            format!("该授权码需联网激活，无法连接许可证服务器（{}）", e),
            "LICENSE_BIND_REQUIRED".to_string(),
        )),
    }
}

async fn activate_online(
    registration_code: &str,
    user_name: &str,
    machine_code: &str,
    product: &str,
    server_url: &str,
) -> Result<ActivationResult, String> {
    // 在线验证逻辑
    // 使用传入的服务器地址或默认地址

    // 构建请求体（含本机 MAC 地址，服务器审计记录机器码+MAC）
    let mac_address = get_mac_address();
    let request_body = serde_json::json!({
        "registrationCode": registration_code,
        "machineCode": machine_code,
        "userName": user_name,
        "product": product,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "timestamp": chrono::Utc::now().timestamp(),
        "mac_address": mac_address
    });

    // 发送在线验证请求（授权管理端激活端点）
    match send_online_request(server_url, "/api/activate-code", &request_body).await {
        Ok(response) => {
            // 解析服务器响应
            if let Some(success) = response.get("success").and_then(|v| v.as_bool()) {
                if success {
                    // 激活成功，提取许可证信息
                    let license_type = response
                        .get("licenseType")
                        .and_then(|v| v.as_str())
                        .unwrap_or("temporary")
                        .to_string();

                    let trial_months = response
                        .get("trialMonths")
                        .and_then(|v| v.as_u64())
                        .map(|m| m as u32);

                    let expiry_date = if license_type == "permanent" {
                        None
                    } else {
                        response
                            .get("expiresAt")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                            .or_else(|| {
                                // 如果服务器没有返回到期日期，根据试用月数计算
                                trial_months.map(|months| {
                                    let expiry = chrono::Utc::now()
                                        + chrono::Duration::days((months as i64) * 30);
                                    expiry.to_rfc3339()
                                })
                            })
                    };

                    // 构建立即信息
                    let registration_info = RegistrationInfo {
                        activated: true,
                        machine_code: machine_code.to_string(),
                        registration_code: Some(registration_code.to_string()),
                        user_name: user_name.to_string(),
                        license_type,
                        trial_months,
                        register_date: Some(chrono::Utc::now().to_rfc3339()),
                        expiry_date,
                        device_count: 1,
                        signature: None,
                        payload: None,
                        key_id: None,
                    };

                    return Ok(ActivationResult {
                        success: true,
                        message: response
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("激活成功")
                            .to_string(),
                        info: Some(registration_info),
                        error_code: None,
                    });
                } else {
                    // 激活失败
                    return Ok(ActivationResult {
                        success: false,
                        message: response
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("激活失败")
                            .to_string(),
                        info: None,
                        error_code: None,
                    });
                }
            }

            // 响应格式不正确
            Ok(ActivationResult {
                success: false,
                message: "服务器响应格式错误".to_string(),
                info: None,
                error_code: None,
            })
        }
        Err(e) => {
            // 网络请求失败
            Ok(ActivationResult {
                success: false,
                message: format!("网络连接失败: {} - 请检查网络或使用离线注册码", e),
                info: None,
                error_code: None,
            })
        }
    }
}

/// 判断是否为 SN 短码：16 位纯字母数字（无 - 分隔），与长签名码（含 -）区分
fn is_sn_code(code: &str) -> bool {
    code.len() == 16 && code.chars().all(|c| c.is_ascii_alphanumeric())
}

/// SN 短码在线激活：16 位纯随机 SN 查服务端 signed-codes.json 表，
/// 服务器校验未激活/已绑定本机/未过期/产品匹配后回填绑定信息。
/// 与长码离线验签并存：用户输入 16 位纯字母数字走本函数，含 - 分隔走长码路径。
async fn activate_by_sn_online(
    sn: &str,
    user_name: &str,
    machine_code: &str,
    product: &str,
    server_url: &str,
) -> Result<ActivationResult, String> {
    let mac_address = get_mac_address();
    let request_body = serde_json::json!({
        "sn": sn,
        "machine_id": machine_code,
        "mac_address": mac_address,
        "product": product
    });

    match send_online_request(server_url, "/api/activate-by-sn", &request_body).await {
        Ok(response) => {
            if let Some(success) = response.get("success").and_then(|v| v.as_bool()) {
                if success {
                    let license_type = response
                        .get("license_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("temporary")
                        .to_string();
                    let expiry_date = if license_type == "permanent" {
                        None
                    } else {
                        response
                            .get("expiry_date")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                    };
                    let registration_info = RegistrationInfo {
                        activated: true,
                        machine_code: machine_code.to_string(),
                        registration_code: Some(sn.to_string()),
                        user_name: user_name.to_string(),
                        license_type,
                        trial_months: None,
                        register_date: Some(chrono::Utc::now().to_rfc3339()),
                        expiry_date,
                        device_count: 1,
                        signature: None,
                        payload: None,
                        key_id: None,
                    };
                    return Ok(ActivationResult {
                        success: true,
                        message: "激活成功".to_string(),
                        info: Some(registration_info),
                        error_code: None,
                    });
                } else {
                    let error_code = response
                        .get("error")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    let message = match error_code.as_deref() {
                        Some("ALREADY_BOUND") => {
                            let bound = response
                                .get("bound_machine_id")
                                .and_then(|v| v.as_str())
                                .unwrap_or("未知");
                            format!("该授权码已绑定其他机器: {}", bound)
                        }
                        Some("SN_NOT_FOUND") => "授权码(SN)不存在".to_string(),
                        Some("EXPIRED") => "授权码已过期，请续期或重新申请".to_string(),
                        Some("PRODUCT_MISMATCH") => response
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("产品不匹配")
                            .to_string(),
                        _ => response
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("激活失败")
                            .to_string(),
                    };
                    return Ok(ActivationResult {
                        success: false,
                        message,
                        info: None,
                        error_code,
                    });
                }
            }
            Ok(ActivationResult {
                success: false,
                message: "服务器响应格式错误".to_string(),
                info: None,
                error_code: None,
            })
        }
        Err(e) => Ok(ActivationResult {
            success: false,
            message: format!("网络连接失败: {} - 请检查网络或使用离线注册码", e),
            info: None,
            error_code: None,
        }),
    }
}

/// 激活成功后尽力把激活结果回传许可证服务器，写入控制台审计（action:'activate'）。
/// 激活页填写的用户名作为学校名称同步过去；离线或失败一律静默忽略，不影响本地激活结果。
async fn report_activation_online(
    server_url: &str,
    code: &str,
    machine_code: &str,
    user_name: &str,
) {
    if server_url.trim().is_empty() || code.trim().is_empty() {
        return;
    }
    let body = serde_json::json!({
        "code": code,
        "machine_code": machine_code,
        "user_name": user_name,
    });
    if let Err(e) = send_online_request(server_url, "/api/activation-report", &body).await {
        println!("[License] 激活结果回传未成功（不影响本地激活）: {}", e);
    }
}

/// 发送HTTP请求到注册服务器
async fn send_online_request(
    base_url: &str,
    endpoint: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    use std::time::Duration;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("{}{}", base_url.trim_end_matches('/'), endpoint);

    let response = client.post(&url).json(body).send().await.map_err(|e| {
        if e.is_connect() {
            "无法连接到注册服务器".to_string()
        } else if e.is_timeout() {
            "连接超时".to_string()
        } else {
            e.to_string()
        }
    })?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("服务器返回错误: {}", status));
    }

    response
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("解析响应失败: {}", e))
}

#[derive(Debug, Serialize)]
pub struct ActivationResult {
    pub success: bool,
    pub message: String,
    pub info: Option<RegistrationInfo>,
    pub error_code: Option<String>,
}

#[tauri::command]
pub fn deactivate_registration(app_handle: tauri::AppHandle) -> Result<bool, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    let registration_file = get_registration_file(app_data_dir);

    if registration_file.exists() {
        fs::remove_file(&registration_file).map_err(|e| e.to_string())?;
    }

    Ok(true)
}

#[derive(Debug, Serialize)]
pub struct PayloadSummary {
    pub license_type: String,
    pub expiry_date: Option<String>,
    pub max_devices: u32,
    pub key_id: String,
    pub machine_id_bound: String,
}

#[derive(Debug, Serialize)]
pub struct VerifyResult {
    pub valid: bool,
    pub error_code: Option<String>,
    pub payload: Option<PayloadSummary>,
}

#[tauri::command]
pub fn verify_license_offline(registration_code: String) -> Result<VerifyResult, String> {
    use base64::Engine;
    match parse_license_code(&registration_code) {
        Ok((_header, payload, signature)) => {
            let public_key = match lookup_public_key(&payload.key_id) {
                Some(pk) => pk,
                None => {
                    return Ok(VerifyResult {
                        valid: false,
                        error_code: Some("LICENSE_KEY_ID_UNKNOWN".to_string()),
                        payload: None,
                    });
                }
            };
            let payload_bytes = match payload_raw_b64(&registration_code)
                .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok())
            {
                Some(bytes) => bytes,
                None => payload.to_json_bytes(),
            };
            if !verify_signature(&payload_bytes, &signature, public_key) {
                return Ok(VerifyResult {
                    valid: false,
                    error_code: Some("LICENSE_SIGNATURE_INVALID".to_string()),
                    payload: None,
                });
            }
            // 产品隔离：非教师端的码在本产品同样判为无效
            if product_mismatch(&payload.product) {
                return Ok(VerifyResult {
                    valid: false,
                    error_code: Some("LICENSE_PRODUCT_MISMATCH".to_string()),
                    payload: None,
                });
            }
            Ok(VerifyResult {
                valid: true,
                error_code: None,
                payload: Some(PayloadSummary {
                    license_type: payload.license_type,
                    expiry_date: payload.expiry_date,
                    max_devices: payload.max_devices,
                    key_id: payload.key_id,
                    machine_id_bound: payload.machine_id,
                }),
            })
        }
        Err(_) => {
            if is_legacy_code(&registration_code) {
                Ok(VerifyResult {
                    valid: false,
                    error_code: Some("LICENSE_LEGACY_CODE".to_string()),
                    payload: None,
                })
            } else {
                Ok(VerifyResult {
                    valid: false,
                    error_code: Some("LICENSE_INVALID_FORMAT".to_string()),
                    payload: None,
                })
            }
        }
    }
}

// ==================== 注册码管理 ====================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RegistrationCodeEntry {
    pub code: String,
    pub status: String,
    pub license_type: String,
    pub trial_months: Option<u32>,
    pub max_devices: u32,
    pub used_machine_codes: Vec<String>,
    pub created_at: Option<String>,
    pub created_by: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct GenerateCodesRequest {
    pub count: u32,
    pub license_type: String,
    pub trial_months: Option<u32>,
    pub max_devices: Option<u32>,
    pub prefix: Option<String>,
}

fn generate_random_code(license_type: &str, prefix: Option<&str>) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let type_part = match license_type {
        "permanent" => "PRO",
        _ => "TRL",
    };

    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);

    let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut rand = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as u32
    };

    let p = prefix.unwrap_or("DEMO");
    let _part1: String = (0..4).map(|_| {
        let n = rand() % 36;
        if n < 10 { (b'0' + n as u8) as char } else { (b'A' + (n - 10) as u8) as char }
    }).collect();
    let part3: String = (0..4).map(|_| {
        let n = rand() % 36;
        if n < 10 { (b'0' + n as u8) as char } else { (b'A' + (n - 10) as u8) as char }
    }).collect();
    let part4: String = (0..4).map(|_| {
        let n = rand() % 36;
        if n < 10 { (b'0' + n as u8) as char } else { (b'A' + (n - 10) as u8) as char }
    }).collect();

    format!("{}-{}-{}-{}", p, type_part, part3, part4)
}

#[tauri::command]
pub fn generate_registration_codes(
    app_handle: tauri::AppHandle,
    request: GenerateCodesRequest,
) -> Result<Vec<RegistrationCodeEntry>, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    let _ = init_codes_db(&app_data_dir);
    let codes_file = get_db_file(app_data_dir.clone());

    let mut codes: Vec<RegistrationCodeEntry> = read_json_file(&codes_file).unwrap_or_default();

    let max_devices = request.max_devices.unwrap_or(1);
    let now = Utc::now().to_rfc3339();
    let prefix = request.prefix.as_deref();

    let mut new_codes = Vec::new();
    for _ in 0..request.count {
        let code = generate_random_code(&request.license_type, prefix);
        let entry = RegistrationCodeEntry {
            code: code.clone(),
            status: "active".to_string(),
            license_type: request.license_type.clone(),
            trial_months: request.trial_months,
            max_devices,
            used_machine_codes: Vec::new(),
            created_at: Some(now.clone()),
            created_by: Some("admin".to_string()),
        };
        new_codes.push(entry.clone());
        codes.push(entry);
    }

    write_json_file(&codes_file, &codes).map_err(|e| format!("保存注册码失败: {}", e))?;

    Ok(new_codes)
}

#[tauri::command]
pub fn list_registration_codes(
    app_handle: tauri::AppHandle,
) -> Result<Vec<RegistrationCodeEntry>, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    let _ = init_codes_db(&app_data_dir);
    let codes_file = get_db_file(app_data_dir);

    let codes: Vec<RegistrationCodeEntry> = read_json_file(&codes_file).unwrap_or_default();
    Ok(codes)
}

#[tauri::command]
pub fn revoke_registration_code(
    app_handle: tauri::AppHandle,
    code: String,
) -> Result<bool, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    let codes_file = get_db_file(app_data_dir);
    let mut codes: Vec<RegistrationCodeEntry> = read_json_file(&codes_file)
        .ok_or("注册码数据库不存在")?;

    let found = codes.iter_mut().find(|c| c.code == code);
    match found {
        Some(entry) => {
            entry.status = "revoked".to_string();
            write_json_file(&codes_file, &codes).map_err(|e| format!("保存失败: {}", e))?;
            Ok(true)
        }
        None => Err("注册码不存在".to_string()),
    }
}

#[tauri::command]
pub fn import_registration_codes(
    app_handle: tauri::AppHandle,
    codes: Vec<RegistrationCodeEntry>,
) -> Result<u32, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .to_path_buf();

    let _ = init_codes_db(&app_data_dir);
    let codes_file = get_db_file(app_data_dir.clone());
    let mut existing: Vec<RegistrationCodeEntry> = read_json_file(&codes_file).unwrap_or_default();

    let existing_codes: std::collections::HashSet<String> =
        existing.iter().map(|c| c.code.clone()).collect();

    let mut added = 0u32;
    for entry in codes {
        if !existing_codes.contains(&entry.code) {
            existing.push(entry);
            added += 1;
        }
    }

    write_json_file(&codes_file, &existing).map_err(|e| format!("保存失败: {}", e))?;
    Ok(added)
}

#[tauri::command]
pub fn export_registration_codes(
    app_handle: tauri::AppHandle,
) -> Result<Vec<RegistrationCodeEntry>, String> {
    list_registration_codes(app_handle)
}


#[cfg(test)]
mod signed_code_tests {
    use super::*;
    use base64::Engine;

    // 由 server/license-final-server.js 实际签发：machine_id 为空的未绑定码
    const UNBOUND_CODE: &str = "TTS-TRL-eyJtYWNoaW5lX2lkIjoiIiwibGljZW5zZV90eXBlIjoidHJpYWwiLCJleHBpcnlfZGF0ZSI6IjIwMjYtMTItMzFUMTA6MDA6MDAuMDAwWiIsIm1heF9kZXZpY2VzIjoxLCJpc3N1ZWRfYXQiOiIyMDI2LTA5LTIyVDA0OjQ5OjAzLjM1MloiLCJrZXlfaWQiOiJ2MSJ9-LpTwZjgXXUJ48f7hCx5gcRsvoMzhATLmvEvPUuoJ3LFb36oU8r6HGeuZ5exLSln2aZ1zcQXYKclLvX3npcALDA==";
    // 同一张码经 /api/bind-license 绑定到 TEST-BIND-MACHINE-01 后服务器重签的绑定码
    const BOUND_CODE: &str = "TTS-TRL-eyJtYWNoaW5lX2lkIjoiVEVTVC1CSU5ELU1BQ0hJTkUtMDEiLCJsaWNlbnNlX3R5cGUiOiJ0cmlhbCIsImV4cGlyeV9kYXRlIjoiMjAyNi0xMi0zMVQxMDowMDowMC4wMDBaIiwibWF4X2RldmljZXMiOjEsImlzc3VlZF9hdCI6IjIwMjYtMDktMjJUMDQ6NDk6MDMuMzUyWiIsImtleV9pZCI6InYxIn0=-mvmGcNWJEtyEXRJpodWS35GPD1rZ8NPRqEKe74qwDoLSkyXjcXWHHVqgp9pILRl2E/5mSQPAXIQddvlf8A4BCA==";
    // /api/admin/issue-signed 签发时指定 product='vms'：产品分类进签名 payload
    const VMS_CODE: &str = "TTS-TRL-eyJtYWNoaW5lX2lkIjoiIiwibGljZW5zZV90eXBlIjoidHJpYWwiLCJleHBpcnlfZGF0ZSI6IjIwMjYtMTAtMjJUMDc6MTE6MzkuOTg0WiIsIm1heF9kZXZpY2VzIjoxLCJpc3N1ZWRfYXQiOiIyMDI2LTA5LTIyVDA3OjExOjQwLjUzMVoiLCJrZXlfaWQiOiJ2MSIsInByb2R1Y3QiOiJ2bXMifQ==-rUBC3R9LaQd4R3w6L3WJ5BarNyFTykxQ7Xw0iLNP8wKDJ1XyFqugqCfegMq/stYc1h/reGdYj2ettXF/pluNDg==";

    fn verify_code(code: &str) -> Payload {
        let (_header, payload, signature) = parse_license_code(code).expect("授权码解析失败");
        let public_key = lookup_public_key(&payload.key_id).expect("未知密钥");
        let raw_b64 = payload_raw_b64(code).expect("缺少 payload 段");
        let raw_bytes = base64::engine::general_purpose::STANDARD
            .decode(raw_b64)
            .expect("payload 解码失败");
        assert!(
            verify_signature(&raw_bytes, &signature, public_key),
            "按码内原始字节验签必须通过"
        );
        payload
    }

    #[test]
    fn server_issued_codes_verify_with_raw_payload_bytes() {
        let unbound = verify_code(UNBOUND_CODE);
        assert!(unbound.machine_id.is_empty(), "签发时机器码留空即未绑定码");
        assert_eq!(unbound.license_type, "trial");

        let bound = verify_code(BOUND_CODE);
        assert_eq!(bound.machine_id, "TEST-BIND-MACHINE-01", "绑定后机器码被回填");
    }

    #[test]
    fn product_is_signed_and_gates_the_client() {
        // 产品隔离：product 进签名 payload，教师端拒收 vms 码
        let vms = verify_code(VMS_CODE);
        assert_eq!(vms.product.as_deref(), Some("vms"), "码内 product 必须参与签名并被解析");
        assert!(product_mismatch(&vms.product), "教师端必须拒收 vms 码");

        // 不带 product 的存量码仍是通用码，任何产品可用
        let generic = verify_code(UNBOUND_CODE);
        assert!(generic.product.is_none(), "通用码不带 product 字段");
        assert!(!product_mismatch(&generic.product), "通用码不触发产品隔离");
    }

    #[test]
    fn re_serialized_payload_differs_from_signed_bytes() {
        // 回归防线：serde_json 不带 preserve_order 时按键名排序输出，
        // 与服务端 JSON.stringify 的字段顺序不同。历史上曾用重新序列化的字节验签，
        // 导致所有签名码验签失败，因此这里断言两者必须不相等（验签只能用原始字节）。
        let (_h, payload, _sig) = parse_license_code(BOUND_CODE).expect("解析失败");
        let raw = payload_raw_b64(BOUND_CODE).expect("缺少 payload 段");
        let raw_bytes = base64::engine::general_purpose::STANDARD.decode(raw).expect("解码失败");
        assert_ne!(
            payload.to_json_bytes(),
            raw_bytes,
            "重新序列化的字节与签发字节不同，验签必须使用原始字节"
        );
    }
}
