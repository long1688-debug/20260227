// AI 人像分割 - Rust 后端推理模块
// 使用 ONNX Runtime (ort v2 crate) + DirectML 实现 GPU 加速
// 替代前端 onnxruntime-web WASM 推理，解决画布卡顿问题

// base64 和 PNG 编码已不再需要（segment_image 改用 Vec<u8> 直传）
// base64 crate 仍被其他模块（ONVIF 等）使用，保留 Cargo.toml 依赖
use ort::execution_providers::DirectMLExecutionProvider;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Shape;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

// ImageNet 归一化参数
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];
const MODEL_INPUT_SIZE: usize = 512;
const MODEL_INPUT_NAME: &str = "input";
const MODEL_OUTPUT_NAME: &str = "output";

/// 分割结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SegmentationResult {
    /// 掩码数据（原始灰度字节，255=人物，0=背景，长度=width*height）
    #[serde(with = "serde_bytes")]
    pub mask_data: Vec<u8>,
    /// 掩码宽度
    pub width: u32,
    /// 掩码高度
    pub height: u32,
    /// 使用的执行提供者
    pub execution_provider: String,
    /// 推理耗时（毫秒）
    pub inference_time_ms: f64,
}

/// 全局会话状态（懒加载）
/// Arc<Mutex> 允许在 spawn_blocking 中 clone Arc 后 lock 并获取 &mut Session
pub struct SegmentationState {
    session: Arc<Mutex<Option<Session>>>,
    model_path: Mutex<Option<String>>,
}

impl SegmentationState {
    pub fn new() -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            model_path: Mutex::new(None),
        }
    }
}

impl Default for SegmentationState {
    fn default() -> Self {
        Self::new()
    }
}

// ==================== Tauri 命令 ====================

/// 初始化人像分割模型
/// 首次调用时加载模型到 GPU（DirectML）
#[tauri::command]
pub async fn init_segmentation_model(
    app_handle: AppHandle,
    state: tauri::State<'_, SegmentationState>,
) -> Result<String, String> {
    // 检查是否已加载
    {
        let session_guard = state.session.lock().map_err(|e| e.to_string())?;
        if session_guard.is_some() {
            return Ok("模型已加载".to_string());
        }
    }

    // 获取模型路径
    let model_path = get_model_path(&app_handle).await?;
    println!("[BackgroundSegmentation] 加载模型: {}", model_path);

    // 初始化 ort 全局环境（必须在创建会话前调用）
    #[cfg(target_os = "windows")]
    {
        ort::init()
            .with_execution_providers([
                DirectMLExecutionProvider::default().build()
            ])
            .commit();
    }
    #[cfg(not(target_os = "windows"))]
    {
        ort::init().commit();
    }

    // 创建 ONNX Runtime 会话
    let model_path_clone = model_path.clone();
    let session = tokio::task::spawn_blocking(move || {
        let mut builder = Session::builder()
            .map_err(|e| format!("创建 SessionBuilder 失败: {}", e))?;

        // 配置优化级别
        builder = builder
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("配置优化级别失败: {}", e))?;

        // 加载模型
        let session = builder
            .commit_from_file(&model_path_clone)
            .map_err(|e| format!("加载 ONNX 模型失败: {}", e))?;

        println!("[BackgroundSegmentation] 模型加载完成");
        println!("  输入名称: {}", MODEL_INPUT_NAME);
        println!("  输出名称: {}", MODEL_OUTPUT_NAME);

        Ok::<Session, String>(session)
    })
    .await
    .map_err(|e| format!("任务执行失败: {}", e))?;

    let session = session?;

    // 保存到全局状态
    {
        let mut session_guard = state.session.lock().map_err(|e| e.to_string())?;
        let mut path_guard = state.model_path.lock().map_err(|e| e.to_string())?;
        *session_guard = Some(session);
        *path_guard = Some(model_path);
    }

    Ok("模型加载成功".to_string())
}

/// 检查模型是否已加载
#[tauri::command]
pub fn is_segmentation_ready(
    state: tauri::State<'_, SegmentationState>,
) -> Result<bool, String> {
    let session_guard = state.session.lock().map_err(|e| e.to_string())?;
    Ok(session_guard.is_some())
}

/// 释放分割模型（释放 GPU 内存）
#[tauri::command]
pub fn release_segmentation_model(
    state: tauri::State<'_, SegmentationState>,
) -> Result<(), String> {
    let mut session_guard = state.session.lock().map_err(|e| e.to_string())?;
    let mut path_guard = state.model_path.lock().map_err(|e| e.to_string())?;
    *session_guard = None;
    *path_guard = None;
    println!("[BackgroundSegmentation] 模型已释放");
    Ok(())
}

/// 对图像进行人像分割（核心推理命令）
/// 输入: 原始 RGBA 像素数据（Vec<u8>，长度 = width * height * 4）
/// 输出: 原始灰度 mask 数据（Vec<u8>，长度 = width * height，255=人物，0=背景）
#[tauri::command]
pub async fn segment_image(
    state: tauri::State<'_, SegmentationState>,
    image_data: Vec<u8>,
    width: u32,
    height: u32,
    original_width: Option<u32>,
    original_height: Option<u32>,
) -> Result<SegmentationResult, String> {
    let start_time = std::time::Instant::now();

    // 检查模型是否已加载 & 克隆 Arc 用于 spawn_blocking
    let session_arc = state.session.clone();

    // 预处理：归一化，转 NCHW（直接使用前端已降采样的RGBA字节）
    let (tensor_data, tensor_shape) = preprocess_image(&image_data, width, height)?;

    // GPU 推理 - 在 spawn_blocking 中获取 Mutex 锁并执行推理
    let mask_bytes = tokio::task::spawn_blocking(move || {
        let mut session_guard = session_arc.lock().map_err(|e| format!("获取会话锁失败: {}", e))?;

        let session = session_guard.as_mut()
            .ok_or_else(|| "模型未加载，请先调用 init_segmentation_model".to_string())?;

        // 构造输入值 - 使用 (shape, data) 元组方式创建 Tensor
        let input_value = ort::value::Tensor::from_array(
            (tensor_shape, tensor_data)
        )
            .map_err(|e| format!("创建输入张量失败: {}", e))?;

        // 执行推理
        let results = session
            .run(ort::inputs! {
                MODEL_INPUT_NAME => input_value
            })
            .map_err(|e| format!("推理失败: {}", e))?;

        // 获取输出
        let (output_shape, output_data) = results[MODEL_OUTPUT_NAME]
            .try_extract_tensor::<i64>()
            .map_err(|e| format!("提取输出张量失败: {}", e))?;

        // 转换为 mask（返回原始灰度字节，不再编码 PNG）
        let mask = output_to_mask(output_data, &output_shape, width, height)?;

        Ok::<Vec<u8>, String>(mask)
    })
    .await
    .map_err(|e| format!("推理任务失败: {}", e))?;

    let mask_bytes = mask_bytes?;

    let inference_time = start_time.elapsed().as_secs_f64() * 1000.0;

    let ep_name = if cfg!(target_os = "windows") {
        "DirectML"
    } else {
        "CPU"
    };

    Ok(SegmentationResult {
        mask_data: mask_bytes,
        width: original_width.unwrap_or(width),
        height: original_height.unwrap_or(height),
        execution_provider: ep_name.to_string(),
        inference_time_ms: inference_time,
    })
}

/// 获取当前使用的执行提供者信息
#[tauri::command]
pub fn get_segmentation_ep() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        Ok("DirectML (GPU)".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("CPU".to_string())
    }
}

// ==================== 内部辅助函数 ====================

/// 获取模型路径（优先查找项目目录，其次 app_data_dir）
async fn get_model_path(app_handle: &AppHandle) -> Result<String, String> {
    // 1. 尝试从项目目录查找
    if let Some(project_path) = find_project_model_path() {
        let model_path = project_path.join("peoplesemsegformer.onnx");
        if model_path.exists() {
            println!("[模型路径] 使用项目目录模型: {:?}", model_path);
            return Ok(model_path.to_string_lossy().to_string());
        }
    }

    // 2. 从 app_data_dir 查找
    let app_data_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;
    let model_path = app_data_dir.join("models").join("peoplesemsegformer.onnx");

    if model_path.exists() {
        println!("[模型路径] 使用应用数据目录模型: {:?}", model_path);
        return Ok(model_path.to_string_lossy().to_string());
    }

    Err("未找到 peoplesemsegformer.onnx 模型文件。请先下载模型。".to_string())
}

/// 从可执行文件路径向上遍历查找 models/ 目录
fn find_project_model_path() -> Option<std::path::PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;

    for _ in 0..8 {
        let candidate = dir.join("models").join("peoplesemsegformer.onnx");
        if candidate.exists() {
            let meta = std::fs::metadata(&candidate).ok()?;
            if meta.len() > 1_000_000 {
                return Some(dir.join("models"));
            }
        }
        dir = dir.parent()?;
    }
    None
}

/// 预处理图像：RGBA -> RGB, ImageNet normalize, NCHW
/// 输入已经是512x512尺寸（前端已降采样）
/// 返回 (flat_data, shape) 元组，用于直接构造 ort Tensor
fn preprocess_image(
    rgba_data: &[u8],
    width: u32,
    height: u32,
) -> Result<(Vec<f32>, Vec<usize>), String> {
    // 验证输入尺寸是否符合要求
    if width != MODEL_INPUT_SIZE as u32 || height != MODEL_INPUT_SIZE as u32 {
        return Err(format!(
            "输入尺寸必须为{}x{}，实际为{}x{}",
            MODEL_INPUT_SIZE, MODEL_INPUT_SIZE, width, height
        ));
    }

    // 1. RGBA -> RGB
    let mut rgb_data = Vec::with_capacity((width * height * 3) as usize);
    for i in 0..(width * height) as usize {
        let idx = i * 4;
        if idx + 3 < rgba_data.len() {
            rgb_data.push(rgba_data[idx]); // R
            rgb_data.push(rgba_data[idx + 1]); // G
            rgb_data.push(rgba_data[idx + 2]); // B
        }
    }

    // 2. 归一化 + NCHW 排列
    let pixel_count = MODEL_INPUT_SIZE * MODEL_INPUT_SIZE;
    let mut tensor_data = vec![0.0f32; 3 * pixel_count];

    for i in 0..pixel_count {
        let x = (i % MODEL_INPUT_SIZE) as u32;
        let y = (i / MODEL_INPUT_SIZE) as u32;
        let pixel_idx = (y * width + x) as usize * 3;
        if pixel_idx + 2 < rgb_data.len() {
            let r = rgb_data[pixel_idx] as f32 / 255.0;
            let g = rgb_data[pixel_idx + 1] as f32 / 255.0;
            let b = rgb_data[pixel_idx + 2] as f32 / 255.0;

            tensor_data[i] = (r - MEAN[0]) / STD[0]; // R channel
            tensor_data[pixel_count + i] = (g - MEAN[1]) / STD[1]; // G channel
            tensor_data[2 * pixel_count + i] = (b - MEAN[2]) / STD[2]; // B channel
        }
    }

    // 3. 返回 (flat_data, shape) 元组
    let shape = vec![1usize, 3, MODEL_INPUT_SIZE, MODEL_INPUT_SIZE];
    Ok((tensor_data, shape))
}

/// 将模型输出转换为原始灰度 mask（255=人物，0=背景）
/// 返回 Vec<u8>，长度 = orig_width * orig_height
fn output_to_mask(
    output_data: &[i64],
    output_shape: &Shape,
    orig_width: u32,
    orig_height: u32,
) -> Result<Vec<u8>, String> {
    // 将 Shape 转换为 Vec<i64>（ort v2 Shape 的维度是 i64）
    let shape_dims: Vec<i64> = output_shape.iter().copied().collect();

    // 检查输出形状
    if shape_dims.len() != 4 || shape_dims[0] != 1 || shape_dims[1] != 1 {
        return Err(format!(
            "意外的输出形状: {:?}，期望 (1, 1, H, W)",
            shape_dims
        ));
    }

    let output_h = shape_dims[2] as usize;
    let output_w = shape_dims[3] as usize;

    // 创建 512x512 的灰度掩码
    let mut mask_512 = vec![0u8; output_h * output_w];
    for i in 0..output_h {
        for j in 0..output_w {
            let idx = i * output_w + j;
            if idx < output_data.len() {
                let label = output_data[idx];
                mask_512[idx] = if label == 1 { 255 } else { 0 };
            }
        }
    }

    // resize 回原始尺寸
    let mask_img = image::GrayImage::from_raw(output_w as u32, output_h as u32, mask_512)
        .ok_or("创建掩码图像失败")?;

    let resized_mask =
        if orig_width as usize != output_w || orig_height as usize != output_h {
            image::imageops::resize(
                &mask_img,
                orig_width,
                orig_height,
                image::imageops::FilterType::Nearest,
            )
        } else {
            mask_img
        };

    // 直接返回原始灰度字节，不再编码 PNG
    Ok(resized_mask.into_raw())
}
