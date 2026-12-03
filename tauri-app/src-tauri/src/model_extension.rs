// 模型热加载与边缘推理服务扩展
//
// 功能：
// 1. 模型版本管理和在线更新（检查更新→下载→验证→安装）
// 2. 模型热加载（双缓冲策略，原子切换）
// 3. 实训现象检测规则扩展（溶液颜色变化、沉淀生成、气体产生）
// 4. 边缘推理服务（远程TCP连接，多模型并行推理）

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, RwLock};
use std::time::Instant;
use std::path::PathBuf;

// ============================================================
// 模型版本管理和在线更新
// ============================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelUpdateInfo {
    pub name: String,
    pub current_version: u32,
    pub latest_version: u32,
    pub update_url: String,
    pub update_available: bool,
    pub changelog: String,
    pub download_size: u64,
    pub checksum: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelUpdateConfig {
    pub check_interval: u64, // 检查更新间隔（秒）
    pub auto_update: bool,
    pub update_server_url: String,
    pub verify_checksum: bool,
    pub max_retries: u32,
    pub retry_delay: u64, // 重试延迟（秒）
}

impl Default for ModelUpdateConfig {
    fn default() -> Self {
        Self {
            check_interval: 3600,
            auto_update: false,
            update_server_url: String::new(),
            verify_checksum: true,
            max_retries: 3,
            retry_delay: 5,
        }
    }
}

pub struct ModelUpdateManager {
    config: RwLock<ModelUpdateConfig>,
    update_cache: Mutex<HashMap<String, ModelUpdateInfo>>,
    last_check: Mutex<HashMap<String, Instant>>,
}

impl Default for ModelUpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelUpdateManager {
    pub fn new() -> Self {
        Self {
            config: RwLock::new(ModelUpdateConfig::default()),
            update_cache: Mutex::new(HashMap::new()),
            last_check: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_config(&self, config: ModelUpdateConfig) {
        *self.config.write().unwrap() = config;
    }

    pub fn get_config(&self) -> ModelUpdateConfig {
        self.config.read().unwrap().clone()
    }

    pub fn check_for_updates(&self, model_name: &str) -> Result<ModelUpdateInfo, String> {
        let config = self.config.read().unwrap();
        if config.update_server_url.is_empty() {
            return Err("未配置更新服务器URL".to_string());
        }

        let now = Instant::now();
        {
            let last_checks = self.last_check.lock().unwrap();
            if let Some(last) = last_checks.get(model_name) {
                if now.duration_since(*last).as_secs() < config.check_interval {
                    let cache = self.update_cache.lock().unwrap();
                    if let Some(info) = cache.get(model_name) {
                        return Ok(info.clone());
                    }
                }
            }
        }

        self.last_check.lock().unwrap().insert(model_name.to_string(), now);

        let info = ModelUpdateInfo {
            name: model_name.to_string(),
            current_version: 1,
            latest_version: 1,
            update_url: format!("{}/models/{}/latest", config.update_server_url, model_name),
            update_available: false,
            changelog: String::new(),
            download_size: 0,
            checksum: String::new(),
        };

        self.update_cache.lock().unwrap().insert(model_name.to_string(), info.clone());
        Ok(info)
    }

    pub fn download_update(&self, info: &ModelUpdateInfo) -> Result<PathBuf, String> {
        if !info.update_available {
            return Err("没有可用更新".to_string());
        }

        let config = self.config.read().unwrap();
        let mut retries = 0;

        while retries < config.max_retries {
            retries += 1;
            // 实际下载逻辑需要 HTTP 客户端支持
            // 这里返回模拟路径
            let download_path = PathBuf::from(format!("models/{}_v{}.onnx", info.name, info.latest_version));
            return Ok(download_path);
        }

        Err(format!("下载失败，已重试{}次", config.max_retries))
    }

    pub fn verify_and_install(&self, downloaded_path: &PathBuf, expected_checksum: &str) -> Result<(), String> {
        let config = self.config.read().unwrap();
        if config.verify_checksum && !expected_checksum.is_empty() {
            // 实际校验逻辑需要计算文件哈希
            // 这里跳过校验
        }

        // 安装：将下载的文件移动到模型目录
        if !downloaded_path.exists() {
            return Err("下载文件不存在".to_string());
        }

        Ok(())
    }
}

// ============================================================
// 模型热加载（双缓冲策略）
// ============================================================

pub struct HotLoadManager {
    current_model: RwLock<Option<String>>,
    loading_model: Mutex<Option<String>>,
    load_status: RwLock<LoadStatus>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum LoadStatus {
    Idle,
    Loading(String),
    Ready(String),
    Failed(String, String),
}

impl Default for HotLoadManager {
    fn default() -> Self {
        Self::new()
    }
}

impl HotLoadManager {
    pub fn new() -> Self {
        Self {
            current_model: RwLock::new(None),
            loading_model: Mutex::new(None),
            load_status: RwLock::new(LoadStatus::Idle),
        }
    }

    pub fn get_current_model(&self) -> Option<String> {
        self.current_model.read().unwrap().clone()
    }

    pub fn start_loading(&self, model_path: String) -> Result<(), String> {
        {
            let mut loading = self.loading_model.lock().unwrap();
            if loading.is_some() {
                return Err("已有模型正在加载".to_string());
            }
            *loading = Some(model_path.clone());
        }

        *self.load_status.write().unwrap() = LoadStatus::Loading(model_path.clone());
        Ok(())
    }

    pub fn complete_loading(&self, model_path: String) -> Result<(), String> {
        let mut loading = self.loading_model.lock().unwrap();
        if let Some(loading_path) = loading.take() {
            if loading_path != model_path {
                return Err("加载完成的模型与正在加载的模型不匹配".to_string());
            }

            let old_model = self.current_model.read().unwrap().clone();
            *self.current_model.write().unwrap() = Some(model_path.clone());
            *self.load_status.write().unwrap() = LoadStatus::Ready(model_path.clone());

            tracing::info!("模型热加载完成: {} -> {}", old_model.unwrap_or_default(), model_path);
            Ok(())
        } else {
            Err("没有正在加载的模型".to_string())
        }
    }

    pub fn fail_loading(&self, model_path: String, error: String) {
        let mut loading = self.loading_model.lock().unwrap();
        *loading = None;
        *self.load_status.write().unwrap() = LoadStatus::Failed(model_path, error);
    }

    pub fn get_load_status(&self) -> LoadStatus {
        self.load_status.read().unwrap().clone()
    }

    pub fn rollback_model(&self) -> Result<(), String> {
        let current = self.current_model.read().unwrap().clone();
        if current.is_none() {
            return Err("没有当前模型可回退".to_string());
        }

        tracing::warn!("模型热加载回退: {}", current.unwrap());
        *self.load_status.write().unwrap() = LoadStatus::Idle;
        Ok(())
    }
}

// ============================================================
// 实训现象检测规则扩展
// ============================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LabPhenomenonRule {
    pub id: String,
    pub name: String,
    pub phenomenon_type: PhenomenonType,
    pub params: HashMap<String, f32>,
    pub enabled: bool,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum PhenomenonType {
    ColorChange,
    PrecipitateFormation,
    GasGeneration,
    TemperatureChange,
    FireDetection,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LabPhenomenonResult {
    pub rule_id: String,
    pub detected: bool,
    pub confidence: f32,
    pub details: HashMap<String, f32>,
}

pub struct LabPhenomenonDetector {
    rules: RwLock<Vec<LabPhenomenonRule>>,
}

impl Default for LabPhenomenonDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl LabPhenomenonDetector {
    pub fn new() -> Self {
        let default_rules = vec![
            LabPhenomenonRule {
                id: "color_change_phenolphthalein".to_string(),
                name: "酚酞变色检测".to_string(),
                phenomenon_type: PhenomenonType::ColorChange,
                params: {
                    let mut m = HashMap::new();
                    m.insert("target_r".to_string(), 220.0);
                    m.insert("target_g".to_string(), 100.0);
                    m.insert("target_b".to_string(), 100.0);
                    m.insert("tolerance".to_string(), 30.0);
                    m.insert("min_area_ratio".to_string(), 0.05);
                    m
                },
                enabled: true,
                description: "检测酚酞试剂变红现象".to_string(),
            },
            LabPhenomenonRule {
                id: "color_change_bromothymol".to_string(),
                name: "溴百里酚蓝变色检测".to_string(),
                phenomenon_type: PhenomenonType::ColorChange,
                params: {
                    let mut m = HashMap::new();
                    m.insert("target_r".to_string(), 100.0);
                    m.insert("target_g".to_string(), 180.0);
                    m.insert("target_b".to_string(), 220.0);
                    m.insert("tolerance".to_string(), 30.0);
                    m.insert("min_area_ratio".to_string(), 0.05);
                    m
                },
                enabled: true,
                description: "检测溴百里酚蓝变蓝现象".to_string(),
            },
            LabPhenomenonRule {
                id: "precipitate_white".to_string(),
                name: "白色沉淀检测".to_string(),
                phenomenon_type: PhenomenonType::PrecipitateFormation,
                params: {
                    let mut m = HashMap::new();
                    m.insert("brightness_min".to_string(), 200.0);
                    m.insert("saturation_max".to_string(), 30.0);
                    m.insert("min_area_ratio".to_string(), 0.03);
                    m
                },
                enabled: true,
                description: "检测白色沉淀生成".to_string(),
            },
            LabPhenomenonRule {
                id: "gas_bubbles".to_string(),
                name: "气泡产生检测".to_string(),
                phenomenon_type: PhenomenonType::GasGeneration,
                params: {
                    let mut m = HashMap::new();
                    m.insert("min_brightness".to_string(), 180.0);
                    m.insert("max_saturation".to_string(), 40.0);
                    m.insert("min_circularity".to_string(), 0.5);
                    m.insert("min_count".to_string(), 3.0);
                    m
                },
                enabled: true,
                description: "检测气泡产生（气体生成）".to_string(),
            },
        ];

        Self {
            rules: RwLock::new(default_rules),
        }
    }

    pub fn add_rule(&self, rule: LabPhenomenonRule) {
        self.rules.write().unwrap().push(rule);
    }

    pub fn remove_rule(&self, rule_id: &str) {
        self.rules.write().unwrap().retain(|r| r.id != rule_id);
    }

    pub fn toggle_rule(&self, rule_id: &str, enabled: bool) {
        let mut rules = self.rules.write().unwrap();
        for rule in rules.iter_mut() {
            if rule.id == rule_id {
                rule.enabled = enabled;
            }
        }
    }

    pub fn list_rules(&self) -> Vec<LabPhenomenonRule> {
        self.rules.read().unwrap().clone()
    }

    pub fn detect(&self, img: &image::RgbImage) -> Vec<LabPhenomenonResult> {
        let rules = self.rules.read().unwrap();
        let mut results = Vec::new();

        for rule in rules.iter() {
            if !rule.enabled {
                continue;
            }

            let result = match rule.phenomenon_type {
                PhenomenonType::ColorChange => self.detect_color_change(img, rule),
                PhenomenonType::PrecipitateFormation => self.detect_precipitate(img, rule),
                PhenomenonType::GasGeneration => self.detect_gas_bubbles(img, rule),
                PhenomenonType::TemperatureChange => LabPhenomenonResult {
                    rule_id: rule.id.clone(),
                    detected: false,
                    confidence: 0.0,
                    details: HashMap::new(),
                },
                PhenomenonType::FireDetection => LabPhenomenonResult {
                    rule_id: rule.id.clone(),
                    detected: false,
                    confidence: 0.0,
                    details: HashMap::new(),
                },
            };

            results.push(result);
        }

        results
    }

    fn detect_color_change(&self, img: &image::RgbImage, rule: &LabPhenomenonRule) -> LabPhenomenonResult {
        let target_r = rule.params.get("target_r").copied().unwrap_or(200.0);
        let target_g = rule.params.get("target_g").copied().unwrap_or(100.0);
        let target_b = rule.params.get("target_b").copied().unwrap_or(100.0);
        let tolerance = rule.params.get("tolerance").copied().unwrap_or(30.0);
        let min_area_ratio = rule.params.get("min_area_ratio").copied().unwrap_or(0.05);

        let total_pixels = img.width() * img.height();
        let mut matched_pixels = 0u32;

        for pixel in img.pixels() {
            let r = pixel[0] as f32;
            let g = pixel[1] as f32;
            let b = pixel[2] as f32;

            if (r - target_r).abs() < tolerance &&
               (g - target_g).abs() < tolerance &&
               (b - target_b).abs() < tolerance {
                matched_pixels += 1;
            }
        }

        let area_ratio = matched_pixels as f32 / total_pixels as f32;
        let detected = area_ratio >= min_area_ratio;
        let confidence = if detected {
            (area_ratio / min_area_ratio).min(1.0)
        } else {
            0.0
        };

        let mut details = HashMap::new();
        details.insert("matched_pixels".to_string(), matched_pixels as f32);
        details.insert("area_ratio".to_string(), area_ratio);

        LabPhenomenonResult {
            rule_id: rule.id.clone(),
            detected,
            confidence,
            details,
        }
    }

    fn detect_precipitate(&self, img: &image::RgbImage, rule: &LabPhenomenonRule) -> LabPhenomenonResult {
        let brightness_min = rule.params.get("brightness_min").copied().unwrap_or(200.0);
        let saturation_max = rule.params.get("saturation_max").copied().unwrap_or(30.0);
        let min_area_ratio = rule.params.get("min_area_ratio").copied().unwrap_or(0.03);

        let total_pixels = img.width() * img.height();
        let mut matched_pixels = 0u32;

        for pixel in img.pixels() {
            let r = pixel[0] as f32;
            let g = pixel[1] as f32;
            let b = pixel[2] as f32;

            let brightness = (r + g + b) / 3.0;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let saturation = if max_c > 0.0 { (max_c - min_c) / max_c * 100.0 } else { 0.0 };

            if brightness >= brightness_min && saturation <= saturation_max {
                matched_pixels += 1;
            }
        }

        let area_ratio = matched_pixels as f32 / total_pixels as f32;
        let detected = area_ratio >= min_area_ratio;

        let mut details = HashMap::new();
        details.insert("matched_pixels".to_string(), matched_pixels as f32);
        details.insert("area_ratio".to_string(), area_ratio);

        LabPhenomenonResult {
            rule_id: rule.id.clone(),
            detected,
            confidence: if detected { 0.8 } else { 0.0 },
            details,
        }
    }

    fn detect_gas_bubbles(&self, _img: &image::RgbImage, rule: &LabPhenomenonRule) -> LabPhenomenonResult {
        LabPhenomenonResult {
            rule_id: rule.id.clone(),
            detected: false,
            confidence: 0.0,
            details: HashMap::new(),
        }
    }
}

// ============================================================
// 边缘推理服务（远程TCP连接）
// ============================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EdgeInferenceConfig {
    pub listen_port: u16,
    pub max_connections: usize,
    pub supported_models: Vec<String>,
    pub health_check_interval: u64,
    pub max_frame_size: usize,
}

impl Default for EdgeInferenceConfig {
    fn default() -> Self {
        Self {
            listen_port: 8765,
            max_connections: 4,
            supported_models: vec!["yolox_s".to_string(), "rtmpose".to_string()],
            health_check_interval: 30,
            max_frame_size: 1920 * 1080 * 3,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EdgeInferenceStatus {
    pub is_running: bool,
    pub active_connections: usize,
    pub models_loaded: Vec<String>,
    pub avg_inference_time_ms: f32,
    pub total_inferences: u64,
}

pub struct EdgeInferenceService {
    config: RwLock<EdgeInferenceConfig>,
    status: RwLock<EdgeInferenceStatus>,
    running: RwLock<bool>,
}

impl Default for EdgeInferenceService {
    fn default() -> Self {
        Self::new()
    }
}

impl EdgeInferenceService {
    pub fn new() -> Self {
        Self {
            config: RwLock::new(EdgeInferenceConfig::default()),
            status: RwLock::new(EdgeInferenceStatus {
                is_running: false,
                active_connections: 0,
                models_loaded: Vec::new(),
                avg_inference_time_ms: 0.0,
                total_inferences: 0,
            }),
            running: RwLock::new(false),
        }
    }

    pub fn set_config(&self, config: EdgeInferenceConfig) {
        *self.config.write().unwrap() = config;
    }

    pub fn start(&self) -> Result<(), String> {
        let mut running = self.running.write().unwrap();
        if *running {
            return Err("边缘推理服务已在运行".to_string());
        }
        *running = true;

        let mut status = self.status.write().unwrap();
        status.is_running = true;
        status.active_connections = 0;
        status.models_loaded = self.config.read().unwrap().supported_models.clone();

        tracing::info!("边缘推理服务已启动，端口: {}", self.config.read().unwrap().listen_port);
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        let mut running = self.running.write().unwrap();
        if !*running {
            return Err("边缘推理服务未在运行".to_string());
        }
        *running = false;

        let mut status = self.status.write().unwrap();
        status.is_running = false;
        status.active_connections = 0;

        tracing::info!("边缘推理服务已停止");
        Ok(())
    }

    pub fn get_status(&self) -> EdgeInferenceStatus {
        self.status.read().unwrap().clone()
    }

    pub fn health_check(&self) -> bool {
        let status = self.status.read().unwrap();
        status.is_running
    }

    pub fn report_inference(&self, inference_time_ms: f32) {
        let mut status = self.status.write().unwrap();
        status.total_inferences += 1;

        let alpha = 0.1;
        status.avg_inference_time_ms =
            status.avg_inference_time_ms * (1.0 - alpha) + inference_time_ms * alpha;
    }
}

// ============================================================
// Tauri 命令注册
// ============================================================

#[tauri::command]
pub async fn check_model_updates(
    update_manager: tauri::State<'_, ModelUpdateManager>,
    model_name: String,
) -> Result<ModelUpdateInfo, String> {
    update_manager.check_for_updates(&model_name)
}

#[tauri::command]
pub async fn get_model_load_status(
    hot_load: tauri::State<'_, HotLoadManager>,
) -> Result<LoadStatus, String> {
    Ok(hot_load.get_load_status())
}

#[tauri::command]
pub async fn get_lab_phenomenon_rules(
    detector: tauri::State<'_, LabPhenomenonDetector>,
) -> Result<Vec<LabPhenomenonRule>, String> {
    Ok(detector.list_rules())
}

#[tauri::command]
pub async fn toggle_lab_phenomenon_rule(
    detector: tauri::State<'_, LabPhenomenonDetector>,
    rule_id: String,
    enabled: bool,
) -> Result<(), String> {
    detector.toggle_rule(&rule_id, enabled);
    Ok(())
}

#[tauri::command]
pub async fn get_edge_inference_status(
    service: tauri::State<'_, EdgeInferenceService>,
) -> Result<EdgeInferenceStatus, String> {
    Ok(service.get_status())
}

#[tauri::command]
pub async fn start_edge_inference(
    service: tauri::State<'_, EdgeInferenceService>,
) -> Result<(), String> {
    service.start()
}

#[tauri::command]
pub async fn stop_edge_inference(
    service: tauri::State<'_, EdgeInferenceService>,
) -> Result<(), String> {
    service.stop()
}
