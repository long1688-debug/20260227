// Whisper 语音识别模块
// 使用 whisper-rs (Rust 绑定 whisper.cpp) 进行语音识别
// 支持条件编译：whisper-feature 启用时使用真实 Whisper，否则使用存根

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Emitter;
use tauri::Manager;
use tokio::sync::Mutex;

// ==================== 数据结构 ====================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperConfig {
    #[serde(default = "default_model_type")]
    pub model_type: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub translate: bool,
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    #[serde(default)]
    pub model_path: Option<String>,
}

fn default_model_type() -> String {
    "base".to_string()
}
fn default_language() -> String {
    "zh".to_string()
}
fn default_sample_rate() -> u32 {
    16000
}

impl Default for WhisperConfig {
    fn default() -> Self {
        Self {
            model_type: "base".to_string(),
            language: "zh".to_string(),
            translate: false,
            sample_rate: 16000,
            model_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperResultSegment {
    pub text: String,
    pub start: f32,
    pub end: f32,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperResult {
    pub segments: Vec<WhisperResultSegment>,
    pub full_text: String,
    pub processing_time_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub model_id: String,
    pub progress: u32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_kbps: f64,
    pub eta_seconds: u32,
    pub status: String,
    pub error: Option<String>,
}

// ==================== Whisper 识别器 ====================

#[cfg(feature = "whisper-feature")]
mod real_whisper {
    use super::*;
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    pub struct RealWhisperRecognizer {
        ctx: WhisperContext,
        config: WhisperConfig,
    }

    impl RealWhisperRecognizer {
        /// 创建 Whisper 识别器
        pub fn new(config: WhisperConfig) -> Result<Self, String> {
            let model_path = Self::resolve_model_path(&config)?;

            if !std::path::Path::new(&model_path).exists() {
                return Err(format!("模型文件不存在: {}", model_path));
            }

            let ctx_params = WhisperContextParameters::default();

            let ctx = WhisperContext::new_with_params(model_path.as_str(), ctx_params)
                .map_err(|e| format!("加载 Whisper 模型失败: {}", e))?;

            println!("[Whisper] ✅ 模型已加载: {}", model_path);

            Ok(RealWhisperRecognizer { ctx, config })
        }

        /// 解析模型路径
        fn resolve_model_path(config: &WhisperConfig) -> Result<String, String> {
            if let Some(ref path) = config.model_path {
                let p = PathBuf::from(path);
                if p.exists() {
                    return Ok(p.to_string_lossy().to_string());
                }
            }

            // 默认模型路径
            let exe_dir = std::env::current_exe()
                .map_err(|e| format!("获取可执行文件路径失败: {}", e))?;
            let exe_parent = exe_dir.parent().unwrap_or(&exe_dir);

            // 尝试多个可能的路径
            let candidates = vec![
                exe_parent.join("models").join(format!("ggml-{}.bin", config.model_type)),
                exe_parent.join(format!("ggml-{}.bin", config.model_type)),
                // 开发模式路径
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .unwrap_or(&std::path::Path::new("."))
                    .join("models")
                    .join(format!("ggml-{}.bin", config.model_type)),
                PathBuf::from("models").join(format!("ggml-{}.bin", config.model_type)),
            ];

            for candidate in &candidates {
                if candidate.exists() {
                    return Ok(candidate.to_string_lossy().to_string());
                }
            }

            Err(format!(
                "找不到模型文件 ggml-{}.bin，请确保模型已下载到正确位置",
                config.model_type
            ))
        }

        /// 处理音频数据并返回识别结果
        pub fn process_audio(&self, audio_data: &[f32]) -> Result<WhisperResult, String> {
            let start_time = std::time::Instant::now();

            // 创建 Whisper 状态
            let mut state = self
                .ctx
                .create_state()
                .map_err(|e| format!("创建 Whisper 状态失败: {}", e))?;

            // 配置参数
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some(&self.config.language));
            params.set_translate(self.config.translate);
            params.set_print_special(false);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_single_segment(false);
            params.set_max_len(1); // 最大文本长度（0=无限）

            // 执行识别
            state
                .full(params, audio_data)
                .map_err(|e| format!("Whisper 识别失败: {}", e))?;

            // 提取结果（使用 WhisperSegment 迭代器）
            let mut segments = Vec::new();
            let mut full_text = String::new();

            for segment in state.as_iter() {
                // to_str_lossy 返回 Result<Cow<'a, str>, WhisperError>
                let text = match segment.to_str_lossy() {
                    Ok(cow) => cow.into_owned(),
                    Err(_) => continue, // 跳过损坏的段
                };
                // start_timestamp 和 end_timestamp 单位是厘秒 (centiseconds)，转换为秒
                let start = (segment.start_timestamp() as f32) / 100.0;
                let end = (segment.end_timestamp() as f32) / 100.0;

                let text_trimmed = text.trim().to_string();
                if !text_trimmed.is_empty() {
                    segments.push(WhisperResultSegment {
                        text: text_trimmed.clone(),
                        start,
                        end,
                        confidence: 0.8,
                    });
                    if !full_text.is_empty() {
                        full_text.push(' ');
                    }
                    full_text.push_str(&text_trimmed);
                }
            }

            let processing_time_ms = start_time.elapsed().as_millis() as u64;

            Ok(WhisperResult {
                segments,
                full_text,
                processing_time_ms,
            })
        }

        pub fn get_sample_rate(&self) -> u32 {
            self.config.sample_rate
        }
    }
}

#[cfg(not(feature = "whisper-feature"))]
mod real_whisper {
    use super::*;

    pub struct RealWhisperRecognizer;

    impl RealWhisperRecognizer {
        pub fn new(_config: WhisperConfig) -> Result<Self, String> {
            Err("Whisper 功能未启用（编译时未启用 whisper-feature）".to_string())
        }

        pub fn process_audio(&self, _audio_data: &[f32]) -> Result<WhisperResult, String> {
            Err("Whisper 功能未启用".to_string())
        }

        pub fn get_sample_rate(&self) -> u32 {
            16000
        }
    }
}

use real_whisper::RealWhisperRecognizer;

// ==================== 全局状态 ====================

#[derive(Clone)]
pub struct WhisperState {
    pub recognizer: Arc<Mutex<Option<RealWhisperRecognizer>>>,
    pub config: Arc<Mutex<Option<WhisperConfig>>>,
}

impl WhisperState {
    pub fn new() -> Self {
        WhisperState {
            recognizer: Arc::new(Mutex::new(None)),
            config: Arc::new(Mutex::new(None)),
        }
    }
}

/// 使用新配置重新初始化识别器（供 update_recognition_settings 热重载调用）
/// 先保存配置，再尝试创建新识别器；若创建失败，旧识别器保持不变，但配置已保存
pub async fn reinit_with_config(state: &WhisperState, config: WhisperConfig) -> Result<(), String> {
    // 1. 保存配置
    {
        let mut config_guard = state.config.lock().await;
        *config_guard = Some(config.clone());
    }

    // 2. 创建新识别器（失败时旧识别器保留，配置已保存）
    let new_recognizer = RealWhisperRecognizer::new(config)?;

    // 3. 替换识别器
    let mut recognizer_guard = state.recognizer.lock().await;
    *recognizer_guard = Some(new_recognizer);
    println!("[Whisper] ✅ 识别器已热重载");
    Ok(())
}

// ==================== Tauri 命令 ====================

/// 初始化 Whisper 识别器
#[tauri::command]
pub async fn init_whisper(
    config: WhisperConfig,
    state: tauri::State<'_, WhisperState>,
) -> Result<(), String> {
    let mut recognizer_guard = state.recognizer.lock().await;

    // 如果已经初始化，先释放旧的
    if recognizer_guard.is_some() {
        *recognizer_guard = None;
    }

    let recognizer = RealWhisperRecognizer::new(config.clone())?;

    *recognizer_guard = Some(recognizer);

    // 保存配置
    let mut config_guard = state.config.lock().await;
    *config_guard = Some(config);

    println!("[Whisper] ✅ 初始化成功");
    Ok(())
}

/// 识别音频数据
#[tauri::command]
pub async fn recognize_audio(
    audio_data: Vec<f32>,
    state: tauri::State<'_, WhisperState>,
) -> Result<WhisperResult, String> {
    let mut guard = state.recognizer.lock().await;
    let recognizer = guard
        .as_ref()
        .ok_or_else(|| "Whisper 未初始化，请先调用 init_whisper".to_string())?;

    recognizer.process_audio(&audio_data)
}

/// 清理 Whisper 识别器
#[tauri::command]
pub async fn cleanup_whisper(
    state: tauri::State<'_, WhisperState>,
) -> Result<(), String> {
    let mut guard = state.recognizer.lock().await;
    *guard = None;

    let mut config_guard = state.config.lock().await;
    *config_guard = None;

    println!("[Whisper] 🗑️ 已清理");
    Ok(())
}

/// 获取 Whisper 状态
#[tauri::command]
pub async fn get_whisper_status(
    state: tauri::State<'_, WhisperState>,
) -> Result<serde_json::Value, String> {
    let guard = state.recognizer.lock().await;
    let initialized = guard.is_some();

    Ok(serde_json::json!({
        "initialized": initialized,
        "disabled": false
    }))
}

/// 下载 Whisper 模型（从 HuggingFace）
#[tauri::command]
pub async fn download_whisper_model(
    model_id: String,
    app_handle: tauri::AppHandle,
) -> Result<DownloadProgress, String> {
    let models_dir = get_models_dir(&app_handle)?;
    let filename = format!("ggml-{}.bin", model_id);
    let file_path = models_dir.join(&filename);

    if file_path.exists() {
        return Ok(DownloadProgress {
            model_id: model_id.clone(),
            progress: 100,
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_kbps: 0.0,
            eta_seconds: 0,
            status: "completed".to_string(),
            error: None,
        });
    }

    // 使用 reqwest 下载模型文件
    let url = format!(
        "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{}.bin",
        model_id
    );

    println!("[Whisper] 开始下载模型: {} -> {}", url, file_path.display());

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("下载请求失败: {}", e))?;

    let total_bytes = response.content_length().unwrap_or(0);
    let mut downloaded_bytes: u64 = 0;
    let mut bytes_stream = response.bytes_stream();

    use futures::StreamExt;
    use std::io::Write;

    // 确保目录存在
    std::fs::create_dir_all(&models_dir)
        .map_err(|e| format!("创建目录失败: {}", e))?;

    let mut file = std::fs::File::create(&file_path)
        .map_err(|e| format!("创建文件失败: {}", e))?;

    let start_time = std::time::Instant::now();

    while let Some(chunk) = bytes_stream.next().await {
        let chunk = chunk.map_err(|e| format!("下载数据失败: {}", e))?;
        file.write_all(&chunk)
            .map_err(|e| format!("写入文件失败: {}", e))?;
        downloaded_bytes += chunk.len() as u64;

        let elapsed = start_time.elapsed().as_secs_f64();
        let speed_kbps = if elapsed > 0.0 {
            (downloaded_bytes as f64 / 1024.0) / elapsed
        } else {
            0.0
        };

        let progress = if total_bytes > 0 {
            ((downloaded_bytes as f64 / total_bytes as f64) * 100.0) as u32
        } else {
            0
        };

        let eta_seconds = if speed_kbps > 0.0 && total_bytes > 0 {
            ((total_bytes - downloaded_bytes) as f64 / 1024.0 / speed_kbps) as u32
        } else {
            0
        };

        // 发送下载进度到前端
        let _ = app_handle.emit(
            "whisper-model-download-progress",
            DownloadProgress {
                model_id: model_id.clone(),
                progress,
                downloaded_bytes,
                total_bytes,
                speed_kbps,
                eta_seconds,
                status: "downloading".to_string(),
                error: None,
            },
        );
    }

    println!("[Whisper] ✅ 模型下载完成: {}", file_path.display());

    Ok(DownloadProgress {
        model_id,
        progress: 100,
        downloaded_bytes,
        total_bytes,
        speed_kbps: 0.0,
        eta_seconds: 0,
        status: "completed".to_string(),
        error: None,
    })
}

/// 删除 Whisper 模型
#[tauri::command]
pub async fn delete_whisper_model(model_id: String) -> Result<String, String> {
    // 获取可能的模型路径
    let filename = format!("ggml-{}.bin", model_id);

    // 尝试在多个位置查找并删除
    let candidates = vec![
        PathBuf::from("models").join(&filename),
        PathBuf::from(&filename),
    ];

    for path in &candidates {
        if path.exists() {
            std::fs::remove_file(path)
                .map_err(|e| format!("删除模型文件失败: {}", e))?;
            return Ok(format!("模型 {} 已删除", model_id));
        }
    }

    Err(format!("未找到模型文件: {}", model_id))
}

/// 检查 Whisper 模型是否存在
#[tauri::command]
pub async fn check_whisper_model_exists(model_id: String) -> Result<serde_json::Value, String> {
    let filename = format!("ggml-{}.bin", model_id);

    let candidates = vec![
        PathBuf::from("models").join(&filename),
        PathBuf::from(&filename),
    ];

    for path in &candidates {
        if path.exists() {
            return Ok(serde_json::json!({
                "exists": true,
                "path": path.to_string_lossy().to_string(),
                "disabled": false
            }));
        }
    }

    Ok(serde_json::json!({
        "exists": false,
        "disabled": false
    }))
}

// ==================== 辅助函数 ====================

fn get_models_dir(app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    // 优先使用应用数据目录
    if let Ok(app_data_dir) = app_handle.path().app_data_dir() {
        let models_dir = app_data_dir.join("models");
        std::fs::create_dir_all(&models_dir).ok();
        return Ok(models_dir);
    }

    // 回退到可执行文件所在目录
    let exe_dir = std::env::current_exe()
        .map_err(|e| format!("获取可执行文件路径失败: {}", e))?
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    Ok(exe_dir.join("models"))
}
