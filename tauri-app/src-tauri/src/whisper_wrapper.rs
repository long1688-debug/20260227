// Whisper 语音识别模块 - 原生 whisper.cpp Rust 绑定
// 直接加载 ggml-base.bin 模型，无需 Python 依赖
// 基于 whisper-rs (whisper.cpp 的 Rust 封装)

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use std::path::PathBuf;
use tauri::Emitter;
use whisper_rs::{WhisperContext, WhisperContextParameters, FullParams, SamplingStrategy};
use std::io::Write;

/// Whisper 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperConfig {
    /// 模型类型: tiny, base, small, medium, large
    #[serde(default = "default_model_type")]
    pub model_type: String,

    /// 语言代码: zh, en, ja, ko 等
    #[serde(default = "default_language")]
    pub language: String,

    /// 是否翻译为英文
    #[serde(default)]
    pub translate: bool,

    /// 采样率（固定为 16000）
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,

    /// 本地模型文件路径（可选，优先于 model_type）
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

/// Whisper 识别结果片段
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperResultSegment {
    /// 文本内容
    pub text: String,
    /// 开始时间（秒）
    pub start: f32,
    /// 结束时间（秒）
    pub end: f32,
    /// 置信度（0-1）
    pub confidence: f32,
}

/// 完整识别结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperResult {
    /// 所有片段
    pub segments: Vec<WhisperResultSegment>,
    /// 完整文本
    pub full_text: String,
    /// 处理耗时（毫秒）
    pub processing_time_ms: u64,
}

/// Whisper 识别器（原生 whisper.cpp）
pub struct WhisperRecognizer {
    config: WhisperConfig,
    context: WhisperContext,
    initialized: bool,
}

impl WhisperRecognizer {
    /// 创建新的识别器，加载模型
    pub fn new(config: WhisperConfig) -> Result<Self, String> {
        // 查找模型路径
        let model_path = if let Some(ref path) = config.model_path {
            PathBuf::from(path)
        } else {
            find_model_path(&config.model_type)
                .ok_or_else(|| format!("找不到 Whisper 模型文件: ggml-{}.bin", config.model_type))?
        };

        if !model_path.exists() {
            return Err(format!("模型文件不存在: {:?}", model_path));
        }

        log::info!("🎤 [Whisper] 正在加载模型: {:?}", model_path);

        // 加载 whisper.cpp 模型
        let ctx_params = WhisperContextParameters::default();
        let context = WhisperContext::new_with_params(
            model_path.to_string_lossy().as_ref(),
            ctx_params
        ).map_err(|e| format!("加载 Whisper 模型失败: {}（路径: {:?}）", e, model_path))?;

        log::info!("✅ [Whisper] 模型加载成功 - 类型: {}, 语言: {}",
                   config.model_type, config.language);

        Ok(WhisperRecognizer {
            config,
            context,
            initialized: true,
        })
    }

    /// 处理音频数据（PCM f32 格式，16kHz 单声道）
    pub fn process_audio(&self, audio_data: &[f32]) -> Result<WhisperResult, String> {
        if !self.initialized {
            return Err("Whisper 识别器未初始化".to_string());
        }

        if audio_data.is_empty() {
            return Ok(WhisperResult {
                segments: vec![],
                full_text: String::new(),
                processing_time_ms: 0,
            });
        }

        let start_time = std::time::Instant::now();

        // 创建状态
        let mut state = self.context.create_state()
            .map_err(|e| format!("创建 Whisper 状态失败: {}", e))?;

        // 配置推理参数
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(&self.config.language));
        params.set_translate(self.config.translate);
        params.set_print_progress(false);
        params.set_print_timestamps(false);
        params.set_print_special(false);
        params.set_single_segment(false);
        params.set_token_timestamps(true);

        // 执行推理
        state.full(params, audio_data)
            .map_err(|e| format!("Whisper 推理失败: {}", e))?;

        // 解析结果
        let num_segments = state.full_n_segments();

        let mut segments = Vec::new();
        let mut full_text = String::new();

        for i in 0..num_segments {
            let seg = match state.get_segment(i) {
                Some(s) => s,
                None => continue,
            };

            let text = match seg.to_str_lossy() {
                Ok(t) => t.to_string(),
                Err(_) => continue,
            };

            // 转换时间：whisper.cpp 返回的是百毫秒单位
            let start_sec = seg.start_timestamp() as f32 / 100.0;
            let end_sec = seg.end_timestamp() as f32 / 100.0;

            let trimmed_text = text.trim().to_string();
            if !trimmed_text.is_empty() {
                full_text.push_str(&trimmed_text);
                full_text.push(' ');

                segments.push(WhisperResultSegment {
                    text: trimmed_text,
                    start: start_sec,
                    end: end_sec,
                    confidence: 0.0,
                });
            }
        }

        let processing_time = start_time.elapsed().as_millis() as u64;
        let full_text = full_text.trim().to_string();

        log::info!("✅ [Whisper] 识别完成 - 耗时: {}ms, 片段数: {}, 文本长度: {}",
                   processing_time, segments.len(), full_text.len());

        Ok(WhisperResult {
            segments,
            full_text,
            processing_time_ms: processing_time,
        })
    }

    /// 获取采样率
    pub fn get_sample_rate(&self) -> u32 {
        self.config.sample_rate
    }
}

/// Whisper 状态管理
#[derive(Clone)]
pub struct WhisperState {
    pub recognizer: Arc<Mutex<Option<WhisperRecognizer>>>,
}

impl WhisperState {
    pub fn new() -> Self {
        WhisperState {
            recognizer: Arc::new(Mutex::new(None)),
        }
    }
}

// ==================== Tauri Commands ====================

/// 初始化 Whisper 识别器
#[tauri::command]
pub async fn init_whisper(
    mut config: WhisperConfig,
    state: tauri::State<'_, WhisperState>
) -> Result<(), String> {
    log::info!("🚀 [Whisper] 正在初始化... 模型: {}", config.model_type);

    // 如果没有指定 model_path，自动查找本地模型
    if config.model_path.is_none() {
        if let Some(local_path) = find_model_path(&config.model_type) {
            log::info!("📁 [Whisper] 使用本地模型: {:?}", local_path);
            config.model_path = Some(local_path.to_string_lossy().to_string());
        }
    }

    let recognizer = WhisperRecognizer::new(config)?;
    let mut guard = state.recognizer.lock().await;
    *guard = Some(recognizer);

    log::info!("✅ [Whisper] 初始化成功");
    Ok(())
}

/// 识别音频数据
#[tauri::command]
pub async fn recognize_audio(
    audio_data: Vec<f32>,
    state: tauri::State<'_, WhisperState>
) -> Result<WhisperResult, String> {
    let mut guard = state.recognizer.lock().await;
    let recognizer = guard.as_mut().ok_or("Whisper 识别器未初始化")?;

    recognizer.process_audio(&audio_data)
}

/// 释放 Whisper 识别器
#[tauri::command]
pub async fn cleanup_whisper(
    state: tauri::State<'_, WhisperState>
) -> Result<(), String> {
    let mut guard = state.recognizer.lock().await;
    *guard = None;
    log::info!("🗑️ [Whisper] 已清理");
    Ok(())
}

/// 检查 Whisper 状态
#[tauri::command]
pub async fn get_whisper_status(
    state: tauri::State<'_, WhisperState>
) -> Result<serde_json::Value, String> {
    let guard = state.recognizer.lock().await;
    let is_initialized = guard.is_some();

    Ok(serde_json::json!({
        "initialized": is_initialized
    }))
}

// ==================== 📥 模型下载功能 ====================

/// 模型下载进度
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub model_id: String,
    pub progress: u32,  // 0-100
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_kbps: f64,
    pub eta_seconds: u32,
    pub status: String,  // "downloading", "completed", "error"
    pub error: Option<String>,
}

/// 下载 Whisper 模型
#[tauri::command]
pub async fn download_whisper_model(
    model_id: String,
    app_handle: tauri::AppHandle
) -> Result<DownloadProgress, String> {
    use std::fs;

    log::info!("📥 [Whisper] 开始下载模型: {}", model_id);

    // 验证模型 ID
    let valid_models = ["tiny", "base", "small", "medium", "large"];
    if !valid_models.contains(&model_id.as_str()) {
        return Err(format!("不支持的模型: {}", model_id));
    }

    // 优先检查本地预置模型
    if let Some(local_path) = find_model_path(&model_id) {
        log::info!("✅ [Whisper] 本地预置模型已存在: {:?}", local_path);
        let file_size = fs::metadata(&local_path).map_err(|e| format!("获取文件元数据失败: {}", e))?.len();
        return Ok(DownloadProgress {
            model_id,
            progress: 100,
            downloaded_bytes: file_size,
            total_bytes: file_size,
            speed_kbps: 0.0,
            eta_seconds: 0,
            status: "completed".to_string(),
            error: None,
        });
    }

    // 获取缓存目录
    let cache_dir = get_whisper_cache_dir()?;
    let model_filename = format!("ggml-{}.bin", model_id);
    let model_path = cache_dir.join(&model_filename);

    // 检查缓存目录是否已下载
    if model_path.exists() {
        log::info!("✅ [Whisper] 缓存模型已存在: {:?}", model_path);
        let file_size = fs::metadata(&model_path).map_err(|e| format!("获取文件元数据失败: {}", e))?.len();
        return Ok(DownloadProgress {
            model_id,
            progress: 100,
            downloaded_bytes: file_size,
            total_bytes: file_size,
            speed_kbps: 0.0,
            eta_seconds: 0,
            status: "completed".to_string(),
            error: None,
        });
    }

    // 构建下载 URL
    let download_url = format!(
        "https://openaipublic.blob.core.windows.net/whisper/{}",
        model_filename
    );

    log::info!("🌐 [Whisper] 下载 URL: {}", download_url);

    // 创建 HTTP 客户端
    let client = reqwest::Client::new();

    // 发送请求
    let response = client.get(&download_url)
        .send()
        .await
        .map_err(|e| format!("请求失败: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("HTTP 错误: {}", response.status()));
    }

    // 获取总大小
    let total_size = response.content_length().unwrap_or(0);
    log::info!("📊 [Whisper] 模型大小: {} bytes", total_size);

    // 创建临时文件
    let temp_path = model_path.with_extension("tmp");
    let mut file = fs::File::create(&temp_path)
        .map_err(|e| format!("创建文件失败: {}", e))?;

    // 下载并写入文件
    let mut downloaded: u64 = 0;
    let start_time = std::time::Instant::now();

    use futures_util::StreamExt;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("下载错误: {}", e))?;

        file.write_all(&chunk)
            .map_err(|e| format!("写入文件失败: {}", e))?;

        downloaded += chunk.len() as u64;

        // 计算进度
        let progress = if total_size > 0 {
            ((downloaded as f64 / total_size as f64) * 100.0) as u32
        } else {
            0
        };

        // 计算速度和预计时间
        let elapsed = start_time.elapsed().as_secs_f64();
        let speed_kbps = if elapsed > 0.0 {
            downloaded as f64 / elapsed / 1024.0
        } else {
            0.0
        };

        let remaining_bytes = total_size.saturating_sub(downloaded);
        let eta_seconds = if speed_kbps > 0.0 {
            (remaining_bytes as f64 / (speed_kbps * 1024.0)) as u32
        } else {
            0
        };

        // 发送进度事件到前端
        let progress_data = DownloadProgress {
            model_id: model_id.clone(),
            progress,
            downloaded_bytes: downloaded,
            total_bytes: total_size,
            speed_kbps,
            eta_seconds,
            status: "downloading".to_string(),
            error: None,
        };

        // 通过 emit 发送进度更新
        let _ = app_handle.emit("whisper-download-progress", &progress_data);

        log::debug!(
            "📥 [Whisper] 进度: {}% ({}/{} bytes), 速度: {:.1} KB/s, 剩余: {}s",
            progress, downloaded, total_size, speed_kbps, eta_seconds
        );
    }

    // 重命名临时文件为正式文件
    fs::rename(&temp_path, &model_path)
        .map_err(|e| format!("重命名文件失败: {}", e))?;

    log::info!("✅ [Whisper] 模型下载完成: {:?}", model_path);

    Ok(DownloadProgress {
        model_id,
        progress: 100,
        downloaded_bytes: downloaded,
        total_bytes: downloaded,
        speed_kbps: 0.0,
        eta_seconds: 0,
        status: "completed".to_string(),
        error: None,
    })
}

/// 获取 Whisper 缓存目录
fn get_whisper_cache_dir() -> Result<PathBuf, String> {
    // 使用系统标准缓存目录
    #[cfg(target_os = "windows")]
    let base_dir = std::env::var("USERPROFILE")
        .map(|p| PathBuf::from(p).join(".cache"))
        .unwrap_or_else(|_| PathBuf::from("C:\\Users\\Default\\.cache"));

    #[cfg(target_os = "macos")]
    let base_dir = dirs::home_dir()
        .map(|p| p.join(".cache"))
        .unwrap_or_else(|| PathBuf::from("/Users/default/.cache"));

    #[cfg(target_os = "linux")]
    let base_dir = dirs::home_dir()
        .map(|p| p.join(".cache"))
        .unwrap_or_else(|| PathBuf::from("/home/default/.cache"));

    let whisper_dir = base_dir.join("whisper");

    // 创建目录
    std::fs::create_dir_all(&whisper_dir)
        .map_err(|e| format!("创建目录失败: {}", e))?;

    Ok(whisper_dir)
}

/// 获取本地预置模型目录（项目根目录下的 models/）
fn get_local_models_dir() -> Option<PathBuf> {
    // 尝试从可执行文件所在目录向上查找 models/ 目录
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            // 开发模式：可执行文件在 src-tauri/target/debug/ 或 release/
            // 向上查找到项目根目录
            let mut dir = exe_dir;
            for _ in 0..5 {
                let models_dir = dir.join("models");
                if models_dir.exists() {
                    let model_file = models_dir.join("ggml-base.bin");
                    if model_file.exists() {
                        log::info!("📁 [Whisper] 找到本地模型目录: {:?}", models_dir);
                        return Some(models_dir);
                    }
                }
                if let Some(parent) = dir.parent() {
                    dir = parent;
                } else {
                    break;
                }
            }
        }
    }

    // 尝试当前工作目录
    if let Ok(cwd) = std::env::current_dir() {
        let models_dir = cwd.join("models");
        if models_dir.exists() {
            let model_file = models_dir.join("ggml-base.bin");
            if model_file.exists() {
                log::info!("📁 [Whisper] 在工作目录找到本地模型: {:?}", models_dir);
                return Some(models_dir);
            }
        }
    }

    None
}

/// 查找模型文件路径（优先本地预置，其次缓存目录）
fn find_model_path(model_id: &str) -> Option<PathBuf> {
    let model_filename = format!("ggml-{}.bin", model_id);

    // 1. 优先查找本地预置模型目录
    if let Some(local_dir) = get_local_models_dir() {
        let local_path = local_dir.join(&model_filename);
        if local_path.exists() {
            log::info!("✅ [Whisper] 使用本地预置模型: {:?}", local_path);
            return Some(local_path);
        }
    }

    // 2. 查找缓存目录
    if let Ok(cache_dir) = get_whisper_cache_dir() {
        let cache_path = cache_dir.join(&model_filename);
        if cache_path.exists() {
            log::info!("✅ [Whisper] 使用缓存模型: {:?}", cache_path);
            return Some(cache_path);
        }
    }

    None
}

/// 删除已下载的模型（不允许删除本地预置模型）
#[tauri::command]
pub async fn delete_whisper_model(
    model_id: String
) -> Result<String, String> {

    log::info!("🗑️ [Whisper] 删除模型: {}", model_id);

    // 检查是否为本地预置模型
    if let Some(local_dir) = get_local_models_dir() {
        let model_filename = format!("ggml-{}.bin", model_id);
        let local_path = local_dir.join(&model_filename);
        if local_path.exists() {
            return Err(format!("模型 {} 为本地预置模型，不允许删除。路径: {:?}", model_id, local_path));
        }
    }

    // 只删除缓存目录中的模型
    let cache_dir = get_whisper_cache_dir()?;
    let model_filename = format!("ggml-{}.bin", model_id);
    let model_path = cache_dir.join(&model_filename);

    if !model_path.exists() {
        return Err(format!("模型文件不存在: {:?}", model_path));
    }

    std::fs::remove_file(&model_path)
        .map_err(|e| format!("删除文件失败: {}", e))?;

    log::info!("✅ [Whisper] 模型删除成功: {:?}", model_path);

    Ok(format!("模型 {} 已删除", model_id))
}

/// 检查模型是否存在
#[tauri::command]
pub async fn check_whisper_model_exists(
    model_id: String
) -> Result<serde_json::Value, String> {

    // 优先查找本地预置模型，其次查找缓存目录
    let model_path = find_model_path(&model_id);

    let exists = model_path.is_some();
    let path = model_path.unwrap_or_else(|| {
        // 如果都不存在，返回预期的缓存路径
        let cache_dir = get_whisper_cache_dir().unwrap_or_else(|_| PathBuf::from("."));
        let model_filename = format!("ggml-{}.bin", model_id);
        cache_dir.join(&model_filename)
    });
    let size = if exists {
        std::fs::metadata(&path).ok().map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };

    Ok(serde_json::json!({
        "model_id": model_id,
        "exists": exists,
        "size_bytes": size,
        "size_mb": size as f64 / 1024.0 / 1024.0,
        "path": path.to_string_lossy()
    }))
}
