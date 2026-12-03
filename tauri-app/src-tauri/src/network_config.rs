use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use serde::Serialize;

#[cfg(feature = "ptz")]
use crate::camera_discovery::get_local_ip as get_local_ip_from_camera;

/// 全局网络配置
#[derive(Debug, Clone, Serialize)]
pub struct NetworkConfig {
    pub host_ip: String,
    pub hostname: String,
    pub mode: String,
    pub server: ServerConfig,
    pub license: LicenseConfig,
    pub zlmediakit: ZLMediaKitConfig,
    pub frontend: FrontendConfig,
    pub teacher: TeacherConfig,
    pub tcp_mjpeg: TcpMjpegConfig,
    pub low_latency_player: LowLatencyPlayerConfig,
    pub inference: InferenceConfig,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerConfig {
    pub http_port: u16,
    pub https_port: u16,
    pub ws_port: u16,
    pub public_host: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LicenseConfig {
    pub port: u16,
    pub public_host: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ZLMediaKitConfig {
    pub http_port: u16,
    pub rtmp_port: u16,
    pub rtsp_port: u16,
    pub api_secret: String,
    pub host: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FrontendConfig {
    pub vite_port: u16,
    pub vite_host: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TeacherConfig {
    pub public_host: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TcpMjpegConfig {
    pub port_range_start: u16,
    pub port_range_end: u16,
    pub ip_strategy: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LowLatencyPlayerConfig {
    pub http_port: u16,
    pub host: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InferenceConfig {
    pub port: u16,
    pub host: String,
}

static CONFIG_CACHE: Mutex<Option<NetworkConfig>> = Mutex::new(None);

/// 解析 INI 文件
fn parse_ini(content: &str) -> HashMap<String, HashMap<String, String>> {
    let mut result = HashMap::new();
    let mut current_section = String::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            current_section = line[1..line.len() - 1].to_string();
            result
                .entry(current_section.clone())
                .or_insert_with(HashMap::new);
        } else if let Some(eq_pos) = line.find('=') {
            let key = line[..eq_pos].trim().to_string();
            let value = line[eq_pos + 1..].trim().to_string();
            result
                .entry(current_section.clone())
                .or_insert_with(HashMap::new)
                .insert(key, value);
        }
    }

    result
}

/// 获取本机局域网 IPv4 地址
/// - 有 ptz feature 时复用 camera_discovery 的成熟实现（虚拟网卡过滤 + 无线优先）
/// - 无 ptz feature 时用 if_addrs 进行基础过滤兜底
pub fn get_local_ip() -> String {
    #[cfg(feature = "ptz")]
    {
        return get_local_ip_from_camera().unwrap_or_else(|| "127.0.0.1".to_string());
    }

    #[cfg(not(feature = "ptz"))]
    {
        match if_addrs::get_if_addrs() {
            Ok(interfaces) => {
                const VIRTUAL_KEYWORDS: &[&str] = &[
                    "vmware",
                    "virtual",
                    "docker",
                    "hyper-v",
                    "vbox",
                    "loopback",
                    "tun",
                    "tap",
                    "vethernet",
                    "default switch",
                    "hyperv",
                    "nat",
                ];
                const WIRELESS_KEYWORDS: &[&str] = &["wi-fi", "wifi", "wireless", "wlan", "802.11"];
                fn is_skip_subnet(ip: std::net::Ipv4Addr) -> bool {
                    let o = ip.octets();
                    (o[0] == 169 && o[1] == 254) || (o[0] == 172 && o[1] >= 17 && o[1] <= 31)
                }
                let mut candidates: Vec<(String, std::net::Ipv4Addr, bool)> = Vec::new();
                for iface in &interfaces {
                    if iface.is_loopback() {
                        continue;
                    }
                    let name_lower = iface.name.to_lowercase();
                    if VIRTUAL_KEYWORDS.iter().any(|k| name_lower.contains(k)) {
                        continue;
                    }
                    if let std::net::IpAddr::V4(ip) = iface.ip() {
                        if ip.octets()[0] == 127 || is_skip_subnet(ip) {
                            continue;
                        }
                        let is_wireless = WIRELESS_KEYWORDS.iter().any(|k| name_lower.contains(k));
                        candidates.push((iface.name.clone(), ip, is_wireless));
                    }
                }
                candidates.sort_by(|a, b| b.2.cmp(&a.2));
                if let Some((_, ip, _)) = candidates.first() {
                    return ip.to_string();
                }
                for iface in &interfaces {
                    if !iface.is_loopback() {
                        if let std::net::IpAddr::V4(ip) = iface.ip() {
                            return ip.to_string();
                        }
                    }
                }
                "127.0.0.1".to_string()
            }
            Err(_) => "127.0.0.1".to_string(),
        }
    }
}

/// 生成随机 ZLMediaKit API secret（32 字符 hex）
/// 每台机器首次启动时生成独立 secret，避免硬编码泄露
fn generate_random_secret() -> String {
    let mut bytes = [0u8; 16];
    for i in 0..16 {
        bytes[i] = fastrand::u8(..);
    }
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// 确保 network.ini 中存在 api_secret，不存在则随机生成并写入
fn ensure_zlm_secret_in_ini(config_path: &str) -> String {
    let content = fs::read_to_string(config_path).unwrap_or_default();
    let ini = parse_ini(&content);

    if let Some(zlm) = ini.get("zlmediakit") {
        if let Some(secret) = zlm.get("api_secret") {
            if !secret.is_empty() {
                return secret.clone();
            }
        }
    }

    let new_secret = generate_random_secret();
    log::info!("[network_config] 首次启动：生成随机 ZLMediaKit API secret");

    let mut updated_lines: Vec<String> = Vec::new();
    let mut in_zlm_section = false;
    let mut secret_written = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_zlm_section = trimmed == "[zlmediakit]";
            updated_lines.push(line.to_string());
            continue;
        }
        if in_zlm_section && trimmed.starts_with("api_secret") && trimmed.contains('=') {
            updated_lines.push(format!("api_secret = {}", new_secret));
            secret_written = true;
            continue;
        }
        updated_lines.push(line.to_string());
    }

    if !secret_written {
        if !content.contains("[zlmediakit]") {
            if !updated_lines.is_empty() && !updated_lines.last().unwrap().is_empty() {
                updated_lines.push(String::new());
            }
            updated_lines.push("[zlmediakit]".to_string());
        }
        updated_lines.push(format!("api_secret = {}", new_secret));
    }

    let updated = updated_lines.join("\n");

    if let Err(e) = fs::write(config_path, updated) {
        log::warn!("[network_config] 写入随机 secret 到 {} 失败: {}", config_path, e);
    }

    new_secret
}

/// 构建默认配置（硬编码默认值兜底）
fn default_config() -> NetworkConfig {
    let local_ip = get_local_ip();
    let zlm_secret = ensure_zlm_secret_in_ini(CONFIG_PATH);
    NetworkConfig {
        host_ip: local_ip.clone(),
        hostname: local_ip.clone(),
        mode: "prod".to_string(),
        server: ServerConfig {
            http_port: 8080,
            https_port: 8443,
            ws_port: 8082,
            public_host: local_ip.clone(),
        },
        license: LicenseConfig {
            port: 8083,
            public_host: local_ip.clone(),
        },
        zlmediakit: ZLMediaKitConfig {
            http_port: 801,
            rtmp_port: 1935,
            rtsp_port: 554,
            api_secret: zlm_secret,
            host: "127.0.0.1".to_string(),
        },
        frontend: FrontendConfig {
            vite_port: 5182,
            vite_host: "127.0.0.1".to_string(),
        },
        teacher: TeacherConfig {
            public_host: local_ip.clone(),
        },
        tcp_mjpeg: TcpMjpegConfig {
            port_range_start: 19000,
            port_range_end: 19099,
            ip_strategy: "auto".to_string(),
        },
        low_latency_player: LowLatencyPlayerConfig {
            http_port: 18200,
            host: "127.0.0.1".to_string(),
        },
        inference: InferenceConfig {
            port: 8000,
            host: "127.0.0.1".to_string(),
        },
    }
}

const CONFIG_PATH: &str = "../../config/network.ini";

/// 加载网络配置（INI 配置 > 硬编码默认值，环境变量 HOST_IP/MODE 覆盖）
pub fn load_network_config() -> NetworkConfig {
    // 检查缓存
    if let Ok(cache) = CONFIG_CACHE.lock() {
        if let Some(config) = cache.clone() {
            return config;
        }
    }

    let mut config = default_config();

    // 读取 INI 文件，失败时使用默认配置
    let content = match fs::read_to_string(Path::new(CONFIG_PATH)) {
        Ok(c) => c,
        Err(e) => {
            log::warn!(
                "[network_config] 读取 {} 失败: {}，使用默认配置",
                CONFIG_PATH,
                e
            );
            return config;
        }
    };

    let ini = parse_ini(&content);

    // 解析通用配置
    let mut host_ip = String::new();
    let mut hostname = String::new();
    if let Some(general) = ini.get("general") {
        host_ip = general.get("host_ip").cloned().unwrap_or_default();
        hostname = general.get("hostname").cloned().unwrap_or_default();
        config.mode = general
            .get("mode")
            .cloned()
            .unwrap_or_else(|| "prod".to_string());
    }

    // 环境变量覆盖（优先级最高）
    if let Ok(env_ip) = std::env::var("HOST_IP") {
        if !env_ip.is_empty() {
            host_ip = env_ip;
        }
    }
    if let Ok(env_mode) = std::env::var("MODE") {
        if !env_mode.is_empty() {
            config.mode = env_mode;
        }
    }

    // 解析 auto
    if host_ip == "auto" || host_ip.is_empty() {
        host_ip = get_local_ip();
    }
    config.host_ip = host_ip.clone();
    config.hostname = if hostname.is_empty() {
        host_ip.clone()
    } else {
        hostname
    };

    // 解析服务器配置
    if let Some(server) = ini.get("server") {
        if let Some(v) = server.get("http_port") {
            if let Ok(p) = v.parse() {
                config.server.http_port = p;
            }
        }
        if let Some(v) = server.get("https_port") {
            if let Ok(p) = v.parse() {
                config.server.https_port = p;
            }
        }
        if let Some(v) = server.get("ws_port") {
            if let Ok(p) = v.parse() {
                config.server.ws_port = p;
            }
        }
        if let Some(v) = server.get("public_host") {
            config.server.public_host = v.clone();
        }
    }
    if config.server.public_host == "auto" {
        config.server.public_host = host_ip.clone();
    }

    // 解析许可证配置
    if let Some(license) = ini.get("license") {
        if let Some(v) = license.get("port") {
            if let Ok(p) = v.parse() {
                config.license.port = p;
            }
        }
        if let Some(v) = license.get("public_host") {
            config.license.public_host = v.clone();
        }
    }
    if config.license.public_host == "auto" {
        config.license.public_host = host_ip.clone();
    }

    // 解析 ZLMediaKit 配置
    if let Some(zlm) = ini.get("zlmediakit") {
        if let Some(v) = zlm.get("http_port") {
            if let Ok(p) = v.parse() {
                config.zlmediakit.http_port = p;
            }
        }
        if let Some(v) = zlm.get("rtmp_port") {
            if let Ok(p) = v.parse() {
                config.zlmediakit.rtmp_port = p;
            }
        }
        if let Some(v) = zlm.get("rtsp_port") {
            if let Ok(p) = v.parse() {
                config.zlmediakit.rtsp_port = p;
            }
        }
        if let Some(v) = zlm.get("api_secret") {
            config.zlmediakit.api_secret = v.clone();
        }
        if let Some(v) = zlm.get("host") {
            config.zlmediakit.host = v.clone();
        }
    }

    // 解析前端配置
    if let Some(frontend) = ini.get("frontend") {
        if let Some(v) = frontend.get("vite_port") {
            if let Ok(p) = v.parse() {
                config.frontend.vite_port = p;
            }
        }
        if let Some(v) = frontend.get("vite_host") {
            config.frontend.vite_host = v.clone();
        }
    }

    // 解析教师端配置
    if let Some(teacher) = ini.get("teacher") {
        if let Some(v) = teacher.get("public_host") {
            config.teacher.public_host = v.clone();
        }
    }
    if config.teacher.public_host == "auto" {
        config.teacher.public_host = host_ip.clone();
    }

    // 解析 TCP MJPEG 配置
    if let Some(tcp_mjpeg) = ini.get("tcp_mjpeg") {
        if let Some(v) = tcp_mjpeg.get("port_range_start") {
            if let Ok(p) = v.parse() {
                config.tcp_mjpeg.port_range_start = p;
            }
        }
        if let Some(v) = tcp_mjpeg.get("port_range_end") {
            if let Ok(p) = v.parse() {
                config.tcp_mjpeg.port_range_end = p;
            }
        }
        if let Some(v) = tcp_mjpeg.get("ip_strategy") {
            config.tcp_mjpeg.ip_strategy = v.clone();
        }
    }

    // 解析低延迟播放器配置
    if let Some(llp) = ini.get("low_latency_player") {
        if let Some(v) = llp.get("http_port") {
            if let Ok(p) = v.parse() {
                config.low_latency_player.http_port = p;
            }
        }
        if let Some(v) = llp.get("host") {
            config.low_latency_player.host = v.clone();
        }
    }

    // 解析推理服务配置
    if let Some(inference) = ini.get("inference") {
        if let Some(v) = inference.get("port") {
            if let Ok(p) = v.parse() {
                config.inference.port = p;
            }
        }
        if let Some(v) = inference.get("host") {
            config.inference.host = v.clone();
        }
    }

    // 缓存配置
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        *cache = Some(config.clone());
    }

    config
}

/// 获取配置（带缓存）
pub fn get_config() -> NetworkConfig {
    load_network_config()
}

/// 清除配置缓存
pub fn clear_config_cache() {
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        *cache = None;
    }
}

/// 获取对外服务地址
pub fn get_public_host(service: &str) -> String {
    let config = get_config();
    match service {
        "server" => config.server.public_host,
        "license" => config.license.public_host,
        "teacher" => config.teacher.public_host,
        _ => config.host_ip,
    }
}

/// 获取服务 URL
pub fn get_service_url(service: &str, protocol: &str) -> String {
    let config = get_config();
    match service {
        "server" => format!(
            "{}://{}:{}",
            protocol, config.server.public_host, config.server.http_port
        ),
        "server-https" => format!(
            "https://{}:{}",
            config.server.public_host, config.server.https_port
        ),
        "license" => format!(
            "{}://{}:{}",
            protocol, config.license.public_host, config.license.port
        ),
        "zlmediakit" => format!(
            "{}://{}:{}",
            protocol, config.zlmediakit.host, config.zlmediakit.http_port
        ),
        "websocket" => format!(
            "ws://{}:{}",
            config.server.public_host, config.server.ws_port
        ),
        _ => format!("{}://{}", protocol, config.host_ip),
    }
}

/// 检查是否是生产模式
pub fn is_prod() -> bool {
    get_config().mode == "prod"
}

/// 检查是否是开发模式
pub fn is_dev() -> bool {
    get_config().mode == "dev"
}

/// Tauri 命令：获取网络配置（供前端调用）
#[tauri::command]
pub fn get_network_config() -> NetworkConfig {
    get_config()
}

/// Tauri 命令：刷新网络配置缓存
#[tauri::command]
pub fn refresh_network_config() -> NetworkConfig {
    clear_config_cache();
    load_network_config()
}
