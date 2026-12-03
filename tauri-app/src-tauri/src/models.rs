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

/// 离线模式：检查模型是否已在本地，不存在则报错（不发起远程下载）
#[tauri::command]
pub async fn download_model(
    app_handle: tauri::AppHandle,
    url: String,
    filename: String,
) -> Result<ModelInfo, String> {
    let _ = url; // 离线模式忽略 url 参数
    let models_dir = get_models_dir(&app_handle)?;
    let model_path = models_dir.join(&filename);

    if model_path.exists() {
        let metadata =
            fs::metadata(&model_path).map_err(|e| format!("Failed to get file metadata: {}", e))?;
        println!("[模型] 本地模型已存在: {:?}", model_path);
        return Ok(ModelInfo {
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
        });
    }

    Err(format!(
        "离线模式：模型 {} 不存在。请将模型文件预装到 {} 目录后重试。",
        filename,
        models_dir.display()
    ))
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

/// 首选人像分割模型：RobustVideoMatting（官方 ONNX，GPL-3.0）
const SEGMENTATION_MODEL_FILE: &str = "rvm_mobilenetv3_fp32.onnx";
/// 兼容回退模型（单帧 IS-Net / BRIA RMBG-1.4，限制商用许可）
const LEGACY_SEGMENTATION_MODEL_FILE: &str = "isnet_rmbg.onnx";

/// 查找已预装的分割模型：优先 RVM，其次 IS-Net（项目目录 → app_data_dir）
fn find_installed_segmentation_model(app_handle: &tauri::AppHandle) -> Option<(PathBuf, &'static str)> {
    for file in [SEGMENTATION_MODEL_FILE, LEGACY_SEGMENTATION_MODEL_FILE] {
        if let Some(dir) = find_project_model_path(file) {
            let path = dir.join(file);
            if path.exists() {
                return Some((path, file));
            }
        }
        let path = get_models_dir(app_handle).ok()?.join(file);
        if path.exists() {
            if let Ok(meta) = fs::metadata(&path) {
                if meta.len() > 1_000_000 {
                    return Some((path, file));
                }
            }
        }
    }
    None
}

/// 检查人像分割模型（离线模式：仅检查本地预装）
#[tauri::command]
pub async fn download_segmentation_model(app_handle: tauri::AppHandle) -> Result<String, String> {
    let models_dir = get_models_dir(&app_handle)?;
    if !models_dir.exists() {
        fs::create_dir_all(&models_dir)
            .map_err(|e| format!("Failed to create models directory: {}", e))?;
    }

    if let Some((path, file)) = find_installed_segmentation_model(&app_handle) {
        let _ = app_handle.emit("segmentation-download-progress", serde_json::json!({
            "progress": 100,
            "status": "completed",
            "current_file": file,
        }));
        println!("[模型] 本地人像分割模型已存在: {:?}", path);
        return Ok(path.to_string_lossy().to_string());
    }

    let error = format!(
        "离线模式：未找到 {}（推荐）或 {}，请预装到 models/ 目录",
        SEGMENTATION_MODEL_FILE, LEGACY_SEGMENTATION_MODEL_FILE
    );
    let _ = app_handle.emit("segmentation-download-progress", serde_json::json!({
        "progress": 0,
        "status": "error",
        "error": error,
    }));
    Err(error)
}

/// 从可执行文件路径向上遍历目录，查找包含指定模型文件的 models/ 目录
/// 支持任意深度的 CARGO_TARGET_DIR 配置（如 target/debug/ 或 target/teacher/debug/）
fn find_project_model_path(model_file: &str) -> Option<std::path::PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;

    // 最多向上遍历 8 层目录
    for _ in 0..8 {
        let candidate = dir.join("models").join(model_file);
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

/// 检查人像分割模型是否已预装（RVM 优先，兼容 IS-Net）
#[tauri::command]
pub fn check_segmentation_model(app_handle: tauri::AppHandle) -> Result<bool, String> {
    Ok(find_installed_segmentation_model(&app_handle).is_some())
}

/// 获取人像分割模型文件路径（RVM 优先，兼容 IS-Net）
#[tauri::command]
pub fn get_segmentation_model_path(app_handle: tauri::AppHandle) -> Result<String, String> {
    match find_installed_segmentation_model(&app_handle) {
        Some((path, _)) => {
            println!("[模型路径] 使用人像分割模型: {:?}", path);
            Ok(path.to_string_lossy().to_string())
        }
        None => Err("人像分割模型尚未预装（需要 rvm_mobilenetv3_fp32.onnx）".to_string()),
    }
}

/// 读取 IS-Net 人像分割模型文件，返回 base64 编码
/// 前端解码后可通过 ArrayBuffer 直接加载 ONNX，避免 asset:// 协议问题
#[tauri::command]
pub fn read_segmentation_model(app_handle: tauri::AppHandle) -> Result<String, String> {
    use std::io::Read;

    // 复用 get_segmentation_model_path 的逻辑查找模型文件
    let model_path_str = get_segmentation_model_path(app_handle.clone())?;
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

// ==================== ReID（重识别）模型下载 ====================
// ⚠️ 已移除 person_reid_youtu_2021nov.onnx（许可证不明），改用传统颜色直方图算法
// 以下函数保留为兼容前端调用，实际不再需要下载模型

/// ReID 模型文件名（已废弃，改用传统算法）
// const REID_MODEL_FILE: &str = "person_reid_youtu_2021nov.onnx";

/// 下载 ReID 模型（已废弃，传统算法无需下载）
#[tauri::command]
pub async fn download_reid_model(_app_handle: tauri::AppHandle) -> Result<String, String> {
    println!("[模型] ReID 模型下载已废弃，使用传统颜色直方图算法");
    Ok("传统算法无需下载模型".to_string())
}

/// 检查 ReID 模型是否已下载（已废弃，传统算法始终可用）
#[tauri::command]
pub fn check_reid_model(_app_handle: tauri::AppHandle) -> Result<bool, String> {
    // 传统算法无需模型，始终返回 true
    Ok(true)
}
