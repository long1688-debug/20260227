// 模型管理模块
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{Emitter, Manager};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelInfo {
    pub filename: String,
    pub path: String,
    pub size: u64,
    pub downloaded_at: String,
    pub model_type: String,
}

#[tauri::command]
pub fn list_models(app_handle: tauri::AppHandle) -> Result<Vec<ModelInfo>, String> {
    let models_dir = get_models_dir(&app_handle)?;

    if !models_dir.exists() {
        return Ok(Vec::new());
    }

    let mut models = Vec::new();

    let entries =
        fs::read_dir(&models_dir).map_err(|e| format!("Failed to read models directory: {}", e))?;

    for entry in entries {
        if let Ok(entry) = entry {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension() {
                    if ext == "onnx" || ext == "bin" || ext == "json" {
                        if let Ok(metadata) = fs::metadata(&path) {
                            let model_type = match ext.to_str() {
                                Some("onnx") => "model",
                                Some("bin") => "weights",
                                Some("json") => "config",
                                _ => "unknown",
                            }
                            .to_string();

                            models.push(ModelInfo {
                                filename: path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                                path: path.to_string_lossy().to_string(),
                                size: metadata.len(),
                                downloaded_at: metadata
                                    .modified()
                                    .map(|t| {
                                        t.duration_since(std::time::UNIX_EPOCH)
                                            .unwrap_or_default()
                                            .as_millis()
                                            .to_string()
                                    })
                                    .unwrap_or_default(),
                                model_type,
                            });
                        }
                    }
                }
            }
        }
    }

    Ok(models)
}

#[tauri::command]
pub async fn download_model(
    app_handle: tauri::AppHandle,
    url: String,
    filename: String,
) -> Result<ModelInfo, String> {
    let models_dir = get_models_dir(&app_handle)?;

    if !models_dir.exists() {
        fs::create_dir_all(&models_dir)
            .map_err(|e| format!("Failed to create models directory: {}", e))?;
    }

    let model_path = models_dir.join(&filename);

    // 下载文件
    let response = reqwest::get(&url)
        .await
        .map_err(|e| format!("Failed to download model: {}", e))?;

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response: {}", e))?;

    fs::write(&model_path, &bytes).map_err(|e| format!("Failed to save model: {}", e))?;

    let metadata =
        fs::metadata(&model_path).map_err(|e| format!("Failed to get file metadata: {}", e))?;

    Ok(ModelInfo {
        filename: filename.clone(),
        path: model_path.to_string_lossy().to_string(),
        size: metadata.len(),
        downloaded_at: metadata
            .modified()
            .map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
                    .to_string()
            })
            .unwrap_or_default(),
        model_type: "model".to_string(),
    })
}

#[tauri::command]
pub fn delete_model(app_handle: tauri::AppHandle, filename: String) -> Result<bool, String> {
    let models_dir = get_models_dir(&app_handle)?;
    let model_path = models_dir.join(&filename);

    if model_path.exists() {
        fs::remove_file(&model_path).map_err(|e| format!("Failed to delete model: {}", e))?;
    }

    Ok(true)
}

#[tauri::command]
pub fn clear_model_cache(app_handle: tauri::AppHandle) -> Result<bool, String> {
    let models_dir = get_models_dir(&app_handle)?;

    if models_dir.exists() {
        fs::remove_dir_all(&models_dir)
            .map_err(|e| format!("Failed to clear model cache: {}", e))?;
    }

    // 重新创建空目录
    fs::create_dir_all(&models_dir)
        .map_err(|e| format!("Failed to recreate models directory: {}", e))?;

    Ok(true)
}

fn get_models_dir(app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    Ok(app_data_dir.join("models"))
}

/// PeopleSemSegFormer 模型文件名（用于 AI 人像分割抠像）
const PEOPLE_SEMSEG_MODEL_FILE: &str = "peoplesemsegformer.onnx";

/// PeopleSemSegFormer 模型下载 URL（使用国内镜像）
const PEOPLE_SEMSEG_MODEL_URL: &str = "https://hf-mirror.com/NVIDIA/PeopleSemSegFormer/resolve/main/peoplesemsegformer.onnx";

/// 备用下载 URL（使用 GitHub 镜像）
const PEOPLE_SEMSEG_MODEL_MIRROR_URL: &str = "https://raw.githubusercontent.com/NVIDIA/DeepLearningExamples/master/PyTorch/Segmentation/SegFormer/pretrained_models/peoplesemsegformer.onnx";

/// 下载 PeopleSemSegFormer 模型（绕过浏览器 CORS 限制）
/// 通过 Rust 后端下载到 app_data_dir/models/ 目录
#[tauri::command]
pub async fn download_peoplesemseg_model(app_handle: tauri::AppHandle) -> Result<String, String> {
    let models_dir = get_models_dir(&app_handle)?;

    if !models_dir.exists() {
        fs::create_dir_all(&models_dir)
            .map_err(|e| format!("Failed to create models directory: {}", e))?;
    }

    let model_path = models_dir.join(PEOPLE_SEMSEG_MODEL_FILE);

    // 如果文件已存在且非空，跳过下载
    if model_path.exists() {
        if let Ok(meta) = fs::metadata(&model_path) {
            if meta.len() > 1_000_000 {
                // 大于 1MB 视为有效
                let _ = app_handle.emit("peoplesemseg-download-progress", serde_json::json!({
                    "progress": 100,
                    "status": "completed",
                    "current_file": PEOPLE_SEMSEG_MODEL_FILE,
                }));
                return Ok(model_path.to_string_lossy().to_string());
            }
        }
    }

    let _ = app_handle.emit("peoplesemseg-download-progress", serde_json::json!({
        "progress": 0,
        "status": "downloading",
        "current_file": PEOPLE_SEMSEG_MODEL_FILE,
    }));

    // 尝试各镜像源下载
    let urls = [PEOPLE_SEMSEG_MODEL_MIRROR_URL, PEOPLE_SEMSEG_MODEL_URL];
    let mut errors = Vec::new();

    for url in &urls {
        let _ = app_handle.emit("peoplesemseg-download-progress", serde_json::json!({
            "progress": 10,
            "status": "downloading",
            "current_file": PEOPLE_SEMSEG_MODEL_FILE,
            "url": url,
        }));

        match reqwest::get(*url).await {
            Ok(response) => {
                if response.status().is_success() {
                    let _ = app_handle.emit("peoplesemseg-download-progress", serde_json::json!({
                        "progress": 50,
                        "status": "downloading",
                        "current_file": PEOPLE_SEMSEG_MODEL_FILE,
                    }));

                    match response.bytes().await {
                        Ok(bytes) => {
                            match fs::write(&model_path, &bytes) {
                                Ok(_) => {
                                    let _ = app_handle.emit("peoplesemseg-download-progress", serde_json::json!({
                                        "progress": 100,
                                        "status": "completed",
                                        "current_file": PEOPLE_SEMSEG_MODEL_FILE,
                                    }));
                                    return Ok(model_path.to_string_lossy().to_string());
                                }
                                Err(e) => {
                                    errors.push(format!("写入模型文件失败: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            errors.push(format!("读取模型响应失败: {}", e));
                        }
                    }
                } else {
                    errors.push(format!("下载返回状态 {}", response.status()));
                }
            }
            Err(e) => {
                errors.push(format!("连接下载失败: {}", e));
            }
        }
    }

    let _ = app_handle.emit("peoplesemseg-download-progress", serde_json::json!({
        "progress": 0,
        "status": "error",
        "error": format!("下载 {} 失败", PEOPLE_SEMSEG_MODEL_FILE),
    }));

    Err(format!("下载模型失败: {}", errors.join("; ")))
}

/// 从可执行文件路径向上遍历目录，查找包含模型文件的 models/ 目录
/// 支持任意深度的 CARGO_TARGET_DIR 配置（如 target/debug/ 或 target/teacher/debug/）
fn find_project_model_path() -> Option<std::path::PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;

    // 最多向上遍历 8 层目录
    for _ in 0..8 {
        let candidate = dir.join("models").join(PEOPLE_SEMSEG_MODEL_FILE);
        if candidate.exists() {
            if let Ok(meta) = fs::metadata(&candidate) {
                if meta.len() > 1_000_000 {
                    println!("[模型检查] 找到项目模型: {:?}", candidate);
                    return Some(dir.join("models"));
                }
            }
        }
        dir = dir.parent()?;
    }
    None
}

/// 检查 PeopleSemSegFormer 模型是否已下载完成
/// 同时检查项目根目录（向上遍历）和 app_data_dir
#[tauri::command]
pub fn check_peoplesemseg_model(app_handle: tauri::AppHandle) -> Result<bool, String> {
    // 1. 从 exe 路径向上遍历查找项目 models/ 目录（支持任意 CARGO_TARGET_DIR）
    if find_project_model_path().is_some() {
        return Ok(true);
    }

    // 2. 检查 app_data_dir/models/
    let models_dir = get_models_dir(&app_handle)?;
    let model_path = models_dir.join(PEOPLE_SEMSEG_MODEL_FILE);

    if model_path.exists() {
        if let Ok(meta) = fs::metadata(&model_path) {
            if meta.len() > 1_000_000 {
                println!("[模型检查] 找到应用数据目录模型: {:?}", model_path);
                return Ok(true);
            }
        }
    }

    Ok(false)
}

/// 获取 PeopleSemSegFormer 模型文件路径（前端用于通过 asset protocol 加载）
/// 优先查找项目根目录（向上遍历），其次查找 app_data_dir
#[tauri::command]
pub fn get_peoplesemseg_model_path(app_handle: tauri::AppHandle) -> Result<String, String> {
    // 1. 从 exe 路径向上遍历查找项目 models/ 目录
    if let Some(models_dir) = find_project_model_path() {
        let model_path = models_dir.join(PEOPLE_SEMSEG_MODEL_FILE);
        println!("[模型路径] 使用项目模型: {:?}", model_path);
        return Ok(model_path.to_string_lossy().to_string());
    }

    // 2. 检查 app_data_dir/models/
    let models_dir = get_models_dir(&app_handle)?;
    let model_path = models_dir.join(PEOPLE_SEMSEG_MODEL_FILE);

    if model_path.exists() {
        if let Ok(meta) = fs::metadata(&model_path) {
            if meta.len() > 1_000_000 {
                println!("[模型路径] 使用应用数据目录模型: {:?}", model_path);
                return Ok(model_path.to_string_lossy().to_string());
            }
        }
    }

    Err("PeopleSemSegFormer 模型尚未下载".to_string())
}

/// 读取 PeopleSemSegFormer 模型文件，返回 base64 编码
/// 前端解码后可通过 ArrayBuffer 直接加载 ONNX，避免 asset:// 协议问题
#[tauri::command]
pub fn read_peoplesemseg_model(app_handle: tauri::AppHandle) -> Result<String, String> {
    use std::io::Read;

    // 复用 get_peoplesemseg_model_path 的逻辑查找模型文件
    let model_path_str = get_peoplesemseg_model_path(app_handle.clone())?;
    let model_path = std::path::PathBuf::from(&model_path_str);

    let mut file = fs::File::open(&model_path)
        .map_err(|e| format!("无法打开模型文件 {:?}: {}", model_path, e))?;

    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)
        .map_err(|e| format!("无法读取模型文件: {}", e))?;

    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&buffer);
    Ok(encoded)
}
