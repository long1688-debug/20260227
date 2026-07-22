// AI 人像分割 - Rust 后端推理模块
// 使用 ONNX Runtime (ort v2 crate) + DirectML 实现 GPU 加速
// 替代前端 onnxruntime-web WASM 推理，解决画布卡顿问题
//
// 当前模型: IS-Net (BRIA RMBG-1.4)
// - 输入: [1, 3, 1024, 1024] float32, RGB, [0,1] 范围（无需 ImageNet 归一化）
// - 输出: [1, 1, 1024, 1024] float32, sigmoid 概率 (0=背景, 1=人物)

// base64 和 PNG 编码已不再需要（segment_image 改用 Vec<u8> 直传）
// base64 crate 仍被其他模块（ONVIF 等）使用，保留 Cargo.toml 依赖
use ort::execution_providers::DirectMLExecutionProvider;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Shape;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

// IS-Net 模型输入尺寸（1024x1024）
const MODEL_INPUT_SIZE: usize = 1024;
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
/// model_name: 可选模型文件名，如 "isnet_rmbg.onnx" 或 "mobilenet_seg.onnx"
#[tauri::command]
pub async fn init_segmentation_model(
    app_handle: AppHandle,
    state: tauri::State<'_, SegmentationState>,
    model_name: Option<String>,
) -> Result<String, String> {
    // 检查是否已加载
    {
        let session_guard = state.session.lock().map_err(|e| e.to_string())?;
        if session_guard.is_some() {
            return Ok("模型已加载".to_string());
        }
    }

    // 获取模型路径
    let model_path = get_model_path(&app_handle, model_name.as_deref()).await?;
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

    // 计算 mask 输出的目标尺寸（优先使用原始尺寸）
    let (mask_target_w, mask_target_h) = match (original_width, original_height) {
        (Some(ow), Some(oh)) => (ow, oh),
        _ => (width, height),
    };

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

        // 获取输出 - IS-Net 输出 float32 sigmoid 概率，形状为 (1, 1, H, W)
        // 概率值 > 0.5 为人物（255），否则为背景（0）
        let (output_shape, output_data) = results[MODEL_OUTPUT_NAME]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("提取 f32 输出张量失败: {}（IS-Net 模型应输出 f32 sigmoid 概率）", e))?;

        println!("[BackgroundSegmentation] f32 输出格式 (IS-Net)");
        let mask = output_to_mask_from_sigmoid(&output_data, &output_shape, mask_target_w, mask_target_h)?;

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
        width: mask_target_w,
        height: mask_target_h,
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
/// model_name: 模型文件名，默认 "isnet_rmbg.onnx"
async fn get_model_path(app_handle: &AppHandle, model_name: Option<&str>) -> Result<String, String> {
    let model_file = model_name.unwrap_or("isnet_rmbg.onnx");

    // 1. 尝试从项目目录查找
    if let Some(project_path) = find_project_model_path(model_file) {
        let model_path = project_path.join(model_file);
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
    let model_path = app_data_dir.join("models").join(model_file);

    if model_path.exists() {
        println!("[模型路径] 使用应用数据目录模型: {:?}", model_path);
        return Ok(model_path.to_string_lossy().to_string());
    }

    Err(format!("未找到 {} 模型文件。请先下载模型。", model_file))
}

/// 从可执行文件路径向上遍历查找包含指定模型的 models/ 目录
fn find_project_model_path(model_file: &str) -> Option<std::path::PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;

    for _ in 0..8 {
        let candidate = dir.join("models").join(model_file);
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

/// 预处理图像：RGBA -> RGB, [0,1] 归一化, NCHW
/// IS-Net 模型不需要 ImageNet 归一化，只需将像素值缩放到 [0,1] 范围
/// 输入应为 MODEL_INPUT_SIZE x MODEL_INPUT_SIZE 尺寸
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

    // 1. RGBA -> RGB + [0,1] 归一化 + NCHW 排列
    let pixel_count = MODEL_INPUT_SIZE * MODEL_INPUT_SIZE;
    let mut tensor_data = vec![0.0f32; 3 * pixel_count];

    for i in 0..pixel_count {
        let idx = i * 4;
        if idx + 2 < rgba_data.len() {
            // IS-Net: 只需 / 255.0，不需要 ImageNet mean/std
            tensor_data[i] = rgba_data[idx] as f32 / 255.0; // R channel
            tensor_data[pixel_count + i] = rgba_data[idx + 1] as f32 / 255.0; // G channel
            tensor_data[2 * pixel_count + i] = rgba_data[idx + 2] as f32 / 255.0; // B channel
        }
    }

    // 2. 返回 (flat_data, shape) 元组
    let shape = vec![1usize, 3, MODEL_INPUT_SIZE, MODEL_INPUT_SIZE];
    Ok((tensor_data, shape))
}

/// 将 IS-Net sigmoid 概率输出转换为灰度 mask（255=人物，0=背景）
/// IS-Net 输出 float32 概率值 (0~1)，形状为 (1, 1, H, W)
/// 概率 > 0.5 的像素为人物（255），否则为背景（0）
/// 为了保留边缘平滑度，概率值也会被映射到 0-255 灰度
fn output_to_mask_from_sigmoid(
    output_data: &[f32],
    output_shape: &Shape,
    orig_width: u32,
    orig_height: u32,
) -> Result<Vec<u8>, String> {
    let shape_dims: Vec<i64> = output_shape.iter().copied().collect();

    if shape_dims.len() != 4 || shape_dims[0] != 1 {
        return Err(format!(
            "意外的输出形状: {:?}，期望 (1, C, H, W)",
            shape_dims
        ));
    }

    let num_channels = shape_dims[1] as usize;
    let output_h = shape_dims[2] as usize;
    let output_w = shape_dims[3] as usize;
    let spatial_size = output_h * output_w;

    println!(
        "[BackgroundSegmentation] sigmoid 输出形状: {:?} (channels={}, H={}, W={})",
        shape_dims, num_channels, output_h, output_w
    );

    let mut mask = vec![0u8; spatial_size];

    if num_channels == 1 {
        // 单通道 sigmoid 输出：直接映射概率到灰度值
        for i in 0..spatial_size {
            if i < output_data.len() {
                let prob = output_data[i];
                // 概率值直接映射到 0-255，保留边缘平滑度
                mask[i] = (prob * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    } else {
        // 多通道输出：取第一个通道作为人物概率
        for i in 0..spatial_size {
            if i < output_data.len() {
                let prob = output_data[i];
                mask[i] = (prob * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }

    // resize 回原始尺寸（使用 Triangle 双线性插值，消除锯齿）
    let mask_img = image::GrayImage::from_raw(output_w as u32, output_h as u32, mask)
        .ok_or("创建掩码图像失败")?;

    let resized_mask =
        if orig_width as usize != output_w || orig_height as usize != output_h {
            image::imageops::resize(
                &mask_img,
                orig_width,
                orig_height,
                image::imageops::FilterType::Triangle,
            )
        } else {
            mask_img
        };

    Ok(resized_mask.into_raw())
}
