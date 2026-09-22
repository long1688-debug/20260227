// AI 人像分割 - Rust 后端推理模块
// 使用 ONNX Runtime (ort v2 crate) + DirectML/CUDA 实现 GPU 加速
// 替代前端 onnxruntime-web WASM 推理，解决画布卡顿问题
//
// 当前模型: IS-Net (BRIA RMBG-1.4)
// - 推理输入: [1, 3, 1024, 1024] float32, RGB, [0,1] 范围（模型导出为静态形状，不可更改）
// - 输出: [1, 1, 1024, 1024] float32 概率 (0=背景, 1=人物)

// base64 和 PNG 编码已不再需要（segment_image 改用 Vec<u8> 直传）
// base64 crate 仍被其他模块（ONVIF 等）使用，保留 Cargo.toml 依赖
#[cfg(not(target_os = "windows"))]
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Shape;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Manager};

// IS-Net 模型输入尺寸（1024x1024，模型导出为静态形状，不可更改）
const MODEL_INPUT_SIZE: usize = 1024;
const MODEL_INPUT_NAME: &str = "input";
const MODEL_OUTPUT_NAME: &str = "output";
static OUTPUT_LOG_COUNTER: AtomicUsize = AtomicUsize::new(0);
/// 帧耗时分解日志计数器
static TIMING_LOG_COUNTER: AtomicUsize = AtomicUsize::new(0);

// ==================== ReID（重识别）模型常量 ====================
// OpenCV Zoo 官方 Youtu ReID Baseline：256x128 输入，768 维 embedding（需 L2 归一化后做余弦相似度）
const REID_MODEL_FILE: &str = "person_reid_youtu_2021nov.onnx";
const REID_INPUT_H: usize = 256;
const REID_INPUT_W: usize = 128;
const REID_INPUT_NAME: &str = "input";
const REID_OUTPUT_NAME: &str = "output";
/// ReID 余弦相似度匹配阈值（Youtu ReID 同人通常 >0.6，异人 <0.3；0.45 兼顾召回与精度）
const REID_MATCH_THRESHOLD: f32 = 0.45;
/// 空间 IoU 匹配阈值（ReID 节流间隔帧用 IoU 跟踪目标）
const SPATIAL_IOU_THRESHOLD: f32 = 0.3;
/// 目标丢失帧延续上限：超过后输出空 mask 并标记 lost
const MAX_LOST_FRAMES: u32 = 30;
/// 时域 EMA 平滑系数：越大越跟手，越小越稳定（防闪烁）
const MASK_EMA_ALPHA: f32 = 0.55;
/// ReID 外观匹配节流：每 N 帧做一次完整 ReID，间隔帧用空间 IoU 跟踪（省 GPU）
const REID_MATCH_INTERVAL: u32 = 2;

/// 分割结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SegmentationResult {
    /// 掩码数据（原始灰度字节，255=人物，0=背景，长度=width*height）
    /// 以 base64 字符串传输：JSON 数字数组会把 230KB 的 mask 撑成近 1MB 文本，
    /// 序列化 + 传输 + 反序列化单帧要多花上百毫秒，直接拖低 mask 刷新率。
    pub mask_data: String,
    /// 掩码宽度
    pub width: u32,
    /// 掩码高度
    pub height: u32,
    /// 使用的执行提供者
    pub execution_provider: String,
    /// 推理耗时（毫秒）
    pub inference_time_ms: f64,
}

/// 解码前端传来的 RGBA 帧载荷（base64 字符串）
/// 前端用 base64 而不是 JSON 数字数组，可把单帧 IPC 从 300ms+ 降到 50ms 以内
fn decode_frame_payload(image_data: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(image_data.as_bytes())
        .map_err(|e| format!("帧数据 base64 解码失败: {}", e))
}

/// 编码 mask 载荷为 base64 字符串返回给前端
fn encode_mask_payload(mask: Vec<u8>) -> String {
    base64::engine::general_purpose::STANDARD.encode(mask)
}

/// Arc<Mutex> 允许在 spawn_blocking 中 clone Arc 后 lock 并获取 &mut Session
pub struct SegmentationState {
    session: Arc<Mutex<Option<Session>>>,
    model_path: Mutex<Option<String>>,
    // ==================== 多维度目标跟踪 / 重识别状态 ====================
    // 外观维度：ReID（Youtu ReID Baseline）会话，用于提取人物 embedding 实现重识别
    reid_session: Arc<Mutex<Option<Session>>>,
    reid_model_path: Mutex<Option<String>>,
    // ReID 模型的动态元数据（不同 ONNX 导出的输入/输出名称与尺寸可能不同）
    reid_input_name: Mutex<Option<String>>,
    reid_output_name: Mutex<Option<String>>,
    reid_input_size: Mutex<Option<(usize, usize)>>, // (H, W)
    // 目标人物外观模板（归一化 embedding，仅锁定后为 Some）
    target_embedding: Mutex<Option<Vec<f32>>>,
    // 空间维度：最近一次匹配到的目标 bbox（原始像素坐标 [x, y, w, h]）
    target_bbox: Mutex<Option<[i32; 4]>>,
    // 时间维度：时域 EMA mask（浮点累积，抑制逐帧闪烁）
    ema_mask: Mutex<Option<Vec<f32>>>,
    // 最近一次成功匹配的目标 mask（丢失帧期间用于画面延续）
    prev_mask: Mutex<Option<Vec<u8>>>,
    // 连续丢失帧计数（达到阈值后进入重识别搜索模式）
    lost_count: Mutex<u32>,
    // 最近一次匹配置信度（0.0~1.0）
    last_confidence: Mutex<f32>,
    // ReID 推理节流计数（隔帧做外观匹配，间隔帧用空间 IoU 跟踪）
    reid_frame_counter: Mutex<u32>,
    /// 实际生效的 ExecutionProvider（init 时按 GPU 类型 + CUDA 运行库就绪性判定，
    /// 供 segment_image 如实上报；缺 cudnn64_9.dll 时 ort 会静默跳过 CUDA，实际为 DirectML）
    active_ep: Mutex<String>,
}

impl SegmentationState {
    pub fn new() -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            model_path: Mutex::new(None),
            reid_session: Arc::new(Mutex::new(None)),
            reid_model_path: Mutex::new(None),
            reid_input_name: Mutex::new(None),
            reid_output_name: Mutex::new(None),
            reid_input_size: Mutex::new(None),
            target_embedding: Mutex::new(None),
            target_bbox: Mutex::new(None),
            ema_mask: Mutex::new(None),
            prev_mask: Mutex::new(None),
            lost_count: Mutex::new(0),
            last_confidence: Mutex::new(0.0),
            reid_frame_counter: Mutex::new(0),
            active_ep: Mutex::new("CPU".to_string()),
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

    // 初始化 ort 全局环境（必须在创建会话前调用；ort 的全局环境只有第一次 commit 生效）
    //
    // ⚠️ ORT 1.24 实测约束：CUDA 与 DirectML 不能注册到同一 session（报
    //    "DML EP can only be used with CPU EPs"）。因此环境级**只 commit 纯 CPU 环境**，
    //    不注册任何 GPU EP；GPU EP 在每个 session 创建时按候选链单独注册并回退：
    //    NVIDIA → CUDA → DirectML → CPU；Intel/AMD/未知 → DirectML → CPU。
    //    （candidates + create_onnx_session_with_fallback 见 gpu_detector.rs）
    //
    // ⚠️ DirectML 必须显式指定 device_id：不指定时默认用 DXGI 序号 0，而多显卡机器上
    //    序号 0 通常是核显（实测同一模型：核显 909ms/帧、独显 RTX 3050 83ms/帧），
    //    虚拟抠像会因此慢一个数量级。device_id 由 gpu_detector 按「专用显存最大」选出。
    #[cfg(target_os = "windows")]
    {
        let gpu_info = app_handle
            .try_state::<crate::gpu_detector::GpuInfoCache>()
            .map(|c| c.get())
            .unwrap_or_default();
        let gpu_type = gpu_info.gpu_type;
        let dml_device_id = gpu_info.dxgi_adapter_index as i32;
        println!(
            "[BackgroundSegmentation] DirectML 目标适配器: \"{}\" (device_id={})",
            gpu_info.adapter_name, dml_device_id
        );

        // 环境级：纯 CPU（GPU EP 全部放到 session 级按序尝试，避免 CUDA+DML 混用冲突）
        ort::init().commit();

        // session 创建候选链（CUDA → DirectML → CPU）
        let ep_candidates = crate::gpu_detector::onnx_ep_candidates(gpu_type, dml_device_id);
        println!(
            "[BackgroundSegmentation] EP 候选链: {:?}",
            ep_candidates
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
        );

        let model_path_clone = model_path.clone();
        let (session, active_ep) = tokio::task::spawn_blocking(move || {
            crate::gpu_detector::create_onnx_session_with_fallback(
                &model_path_clone,
                &ep_candidates,
            )
        })
        .await
        .map_err(|e| format!("任务执行失败: {}", e))??;

        // 如实上报实际生效 EP（真实注册成功的那一个，而非猜测）
        *state.active_ep.lock().unwrap() = active_ep.to_string();
        println!("[BackgroundSegmentation] 实际生效 EP: {}", active_ep);

        println!("[BackgroundSegmentation] 模型加载完成");
        println!("  输入名称: {}", MODEL_INPUT_NAME);
        println!("  输出名称: {}", MODEL_OUTPUT_NAME);

        // 保存到全局状态
        {
            let mut session_guard = state.session.lock().map_err(|e| e.to_string())?;
            let mut path_guard = state.model_path.lock().map_err(|e| e.to_string())?;
            *session_guard = Some(session);
            *path_guard = Some(model_path);
        }

        return Ok("模型加载成功".to_string());
    }
    // 创建 ONNX Runtime 会话（非 Windows 走 CPU）
    #[cfg(not(target_os = "windows"))]
    {
        ort::init().commit();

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

        return Ok("模型加载成功".to_string());
    }

    // 两个平台分支均已 return，此处仅为类型收尾（实际不可达）
    #[allow(unreachable_code)]
    {
        unreachable!()
    }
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
/// 输入: base64 编码的原始 RGBA 像素（长度 = width * height * 4）
/// 输出: base64 编码的原始灰度 mask（长度 = width * height，255=人物，0=背景）
#[tauri::command]
pub async fn segment_image(
    state: tauri::State<'_, SegmentationState>,
    image_data: String,
    width: u32,
    height: u32,
    original_width: Option<u32>,
    original_height: Option<u32>,
) -> Result<SegmentationResult, String> {
    let start_time = std::time::Instant::now();

    // 载荷解码（base64 → RGBA 字节）
    let rgba = decode_frame_payload(&image_data)?;
    let decode_ms = start_time.elapsed().as_secs_f64() * 1000.0;
    let t_preprocess = std::time::Instant::now();

    // 检查模型是否已加载 & 克隆 Arc 用于 spawn_blocking
    let session_arc = state.session.clone();

    // 预处理：归一化，转 NCHW（直接使用前端已降采样的RGBA字节）
    let (tensor_data, tensor_shape) = preprocess_image(&rgba, width, height)?;
    let preprocess_ms = t_preprocess.elapsed().as_secs_f64() * 1000.0;

    // 计算 mask 输出的目标尺寸（优先使用原始尺寸）
    let (mask_target_w, mask_target_h) = match (original_width, original_height) {
        (Some(ow), Some(oh)) => (ow, oh),
        _ => (width, height),
    };

    // GPU 推理 - 在 spawn_blocking 中获取 Mutex 锁并执行推理
    let mask_bytes = run_segmentation(&session_arc, &tensor_data, &tensor_shape, mask_target_w, mask_target_h).await?;

    let inference_time = start_time.elapsed().as_secs_f64() * 1000.0;

    // 上报实际生效的 EP（init 时按 GPU 类型 + CUDA 运行库就绪性判定）
    let ep_name = state
        .active_ep
        .lock()
        .map(|ep| ep.clone())
        .unwrap_or_else(|_| "CPU".to_string());

    // 耗时分解日志：确认瓶颈究竟在 IPC / 预处理 / 推理 / 后处理
    let timing_index = TIMING_LOG_COUNTER.fetch_add(1, Ordering::Relaxed);
    if timing_index < 5 || timing_index % 120 == 0 {
        println!(
            "[BackgroundSegmentation] 帧#{} 总={:.0}ms | base64解码={:.1}ms | 预处理={:.1}ms | 推理+后处理={:.0}ms | EP={}",
            timing_index, inference_time, decode_ms, preprocess_ms,
            inference_time - decode_ms - preprocess_ms, ep_name
        );
    }

    Ok(SegmentationResult {
        mask_data: encode_mask_payload(mask_bytes),
        width: mask_target_w,
        height: mask_target_h,
        execution_provider: ep_name.to_string(),
        inference_time_ms: inference_time,
    })
}

/// 执行单帧分割推理（复用：普通抠像 / 目标跟踪都走这里）
async fn run_segmentation(
    session_arc: &Arc<Mutex<Option<Session>>>,
    tensor_data: &[f32],
    tensor_shape: &[usize],
    mask_target_w: u32,
    mask_target_h: u32,
) -> Result<Vec<u8>, String> {
    let session_arc = session_arc.clone();
    let tensor_data = tensor_data.to_vec();
    let tensor_shape = tensor_shape.to_vec();

    // GPU 推理 - 在 spawn_blocking 中获取 Mutex 锁并执行推理
    tokio::task::spawn_blocking(move || {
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

        // 获取输出 - IS-Net 输出 float32 logits（pre-sigmoid），形状为 (1, 1, H, W)
        let (output_shape, output_data) = results[MODEL_OUTPUT_NAME]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("提取 f32 输出张量失败: {}（IS-Net 模型应输出 f32 logits）", e))?;

        let mask = output_to_mask_from_sigmoid(&output_data, &output_shape, mask_target_w, mask_target_h)?;

        Ok::<Vec<u8>, String>(mask)
    })
    .await
    .map_err(|e| format!("推理任务失败: {}", e))?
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

// ==================== ReID 目标人锁定 / 重识别 ====================

/// 目标人匹配结果（多维度跟踪的输出）
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TargetMatchResult {
    /// 仅目标人物的 mask（255=目标人，0=其他人物/背景），base64 字符串传输（同 SegmentationResult）
    pub mask_data: String,
    /// mask 宽度
    pub width: u32,
    /// mask 高度
    pub height: u32,
    /// 目标 bbox（原始像素坐标 [x, y, w, h]），丢失时为 None
    pub bbox: Option<[i32; 4]>,
    /// 匹配置信度（0.0~1.0，ReID 余弦相似度 或 IoU）
    pub confidence: f32,
    /// 目标是否丢失（当前帧未匹配到目标）
    pub lost: bool,
    /// 目标是否已锁定
    pub locked: bool,
    /// 当前帧检测到的人物候选数
    pub candidate_count: usize,
}

/// 初始化 ReID（Youtu ReID Baseline）模型
/// 注意：ort::init 已在 init_segmentation_model 中提交过，这里不再重复初始化
#[tauri::command]
pub async fn init_reid_model(
    app_handle: AppHandle,
    state: tauri::State<'_, SegmentationState>,
    model_name: Option<String>,
) -> Result<String, String> {
    {
        let guard = state.reid_session.lock().map_err(|e| e.to_string())?;
        if guard.is_some() {
            return Ok("ReID模型已加载".to_string());
        }
    }

    let model_file = model_name.unwrap_or_else(|| REID_MODEL_FILE.to_string());
    let model_path = get_model_path(&app_handle, Some(&model_file)).await?;
    println!("[ReID] 加载模型: {}", model_path);

    // 与主分割模型一致：session 级按候选链尝试 GPU EP（CUDA → DirectML → CPU）。
    // 环境级已是纯 CPU（init_segmentation_model 中 commit），这里可直接按 EP 候选链创建。
    #[cfg(target_os = "windows")]
    let ep_candidates = {
        let gpu_info = app_handle
            .try_state::<crate::gpu_detector::GpuInfoCache>()
            .map(|c| c.get())
            .unwrap_or_default();
        let dml_device_id = gpu_info.dxgi_adapter_index as i32;
        crate::gpu_detector::onnx_ep_candidates(gpu_info.gpu_type, dml_device_id)
    };
    #[cfg(not(target_os = "windows"))]
    let ep_candidates: Vec<(&'static str, Vec<ort::execution_providers::ExecutionProviderDispatch>)> =
        Vec::new();

    let model_path_clone = model_path.clone();
    let (session, active_ep) = tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        {
            crate::gpu_detector::create_onnx_session_with_fallback(
                &model_path_clone,
                &ep_candidates,
            )
        }
        #[cfg(not(target_os = "windows"))]
        {
            // 非 Windows：直接 CPU 会话
            let mut builder = Session::builder()
                .map_err(|e| format!("创建SessionBuilder失败: {}", e))?;
            let session = builder
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(|e| format!("配置优化级别失败: {}", e))?
                .commit_from_file(&model_path_clone)
                .map_err(|e| format!("加载 ReID ONNX 模型失败: {}", e))?;
            Ok::<(Session, &'static str), String>((session, "CPU"))
        }
    })
    .await
    .map_err(|e| format!("ReID模型加载任务失败: {}", e))??;
    println!("[ReID] 实际生效 EP: {}", active_ep);
    // 读取模型输入/输出元数据（不同导出的名称与尺寸可能不同）
    let input_name = session
        .inputs()
        .first()
        .map(|i| i.name().to_string())
        .unwrap_or_else(|| REID_INPUT_NAME.to_string());
    let output_name = session
        .outputs()
        .first()
        .map(|o| o.name().to_string())
        .unwrap_or_else(|| REID_OUTPUT_NAME.to_string());
    // 从输入张量元数据推断 (H, W)，静态维度 256x128 是 Youtu ReID 标准
    let input_size = session
        .inputs()
        .first()
        .and_then(|i| match i.dtype() {
            ort::value::ValueType::Tensor { shape, .. } => {
                let dims: Vec<i64> = shape.iter().copied().collect();
                if dims.len() == 4 && dims[2] > 0 && dims[3] > 0 {
                    Some((dims[2] as usize, dims[3] as usize))
                } else {
                    None
                }
            }
            _ => None,
        })
        .unwrap_or((REID_INPUT_H, REID_INPUT_W));

    *state.reid_input_name.lock().map_err(|e| e.to_string())? = Some(input_name.clone());
    *state.reid_output_name.lock().map_err(|e| e.to_string())? = Some(output_name.clone());
    *state.reid_input_size.lock().map_err(|e| e.to_string())? = Some(input_size);
    *state.reid_session.lock().map_err(|e| e.to_string())? = Some(session);
    *state.reid_model_path.lock().map_err(|e| e.to_string())? = Some(model_path);
    println!("[ReID] Youtu ReID 模型加载完成: 输入={} 尺寸={:?} 输出={}", input_name, input_size, output_name);
    Ok("ReID模型加载成功".to_string())
}

/// 检查 ReID 模型是否已加载
#[tauri::command]
pub fn is_reid_ready(state: tauri::State<'_, SegmentationState>) -> Result<bool, String> {
    let guard = state.reid_session.lock().map_err(|e| e.to_string())?;
    Ok(guard.is_some())
}

/// 锁定目标人物：对当前帧做分割，提取点击点所在人物的 ReID embedding 作为外观模板，
/// 并记录其空间位置 bbox（多维度视角信息的"外观维度 + 空间维度"初始化）
/// 参数 x/y 为原始图像像素坐标
#[tauri::command]
pub async fn lock_segmentation_target(
    app_handle: AppHandle,
    state: tauri::State<'_, SegmentationState>,
    image_data: Vec<u8>,
    width: u32,
    height: u32,
    x: f32,
    y: f32,
) -> Result<serde_json::Value, String> {
    // 确保 ReID 模型可用（自动加载；模型缺失时降级为空间跟踪，不阻塞锁定）
    let reid_available = {
        let ready = state.reid_session.lock().map_err(|e| e.to_string())?.is_some();
        if !ready {
            match init_reid_model(app_handle.clone(), state.clone(), None).await {
                Ok(_) => true,
                Err(e) => {
                    println!("[ReID] 模型不可用，降级为空间跟踪: {}", e);
                    false
                }
            }
        } else {
            true
        }
    };

    // 1. 分割整帧，得到全图人物 mask
    let (tensor_data, tensor_shape) = preprocess_image(&image_data, width, height)?;
    let mask = run_segmentation(&state.session, &tensor_data, &tensor_shape, width, height).await?;

    // 2. 从 mask 提取所有人物候选 bbox（空间维度）
    let boxes = extract_person_boxes(&mask, width, height)?;
    if boxes.is_empty() {
        return Err("当前画面未检测到人物，无法锁定目标".to_string());
    }

    // 3. 选择包含点击点的人物；若点击在人物外，选面积最大者
    let px = x as i32;
    let py = y as i32;
    let target_box = boxes
        .iter()
        .copied()
        .find(|b| px >= b[0] && px <= b[0] + b[2] && py >= b[1] && py <= b[1] + b[3])
        .or_else(|| {
            boxes.iter().copied().max_by_key(|b| b[2] * b[3])
        })
        .ok_or_else(|| "无法确定目标人物".to_string())?;

    // 4. 裁剪目标区域并提取 ReID embedding（外观维度模板；模型不可用时用空模板，仅空间跟踪）
    let normalized = if reid_available {
        match extract_reid_embedding(&state, &image_data, width, height, target_box).await {
            Ok(emb) => Some(l2_normalize(&emb)),
            Err(e) => {
                println!("[ReID] embedding 提取失败，降级为空间跟踪: {}", e);
                None
            }
        }
    } else {
        None
    };

    // 5. 保存模板与时空状态
    *state.target_embedding.lock().map_err(|e| e.to_string())? = normalized;
    *state.target_bbox.lock().map_err(|e| e.to_string())? = Some(target_box);
    *state.prev_mask.lock().map_err(|e| e.to_string())? = Some(mask.clone());
    *state.ema_mask.lock().map_err(|e| e.to_string())? = Some(mask.iter().map(|&v| v as f32).collect());
    *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
    *state.last_confidence.lock().map_err(|e| e.to_string())? = 1.0;
    *state.reid_frame_counter.lock().map_err(|e| e.to_string())? = 0;

    println!("[ReID] 目标已锁定: bbox={:?}, 候选人物数={}", target_box, boxes.len());
    Ok(serde_json::json!({
        "success": true,
        "bbox": target_box,
        "candidate_count": boxes.len(),
    }))
}

/// 目标人物分割+跟踪（核心多维度处理命令）
/// 每帧调用：分割 → 人物候选 → 隔帧 ReID 外观匹配 / 空间 IoU 跟踪 →
/// 仅输出目标人物 mask（其他人被过滤）→ 时域 EMA 平滑 → 丢失帧延续
#[tauri::command]
pub async fn segment_target_person(
    state: tauri::State<'_, SegmentationState>,
    image_data: String,
    width: u32,
    height: u32,
    original_width: u32,
    original_height: u32,
) -> Result<TargetMatchResult, String> {
    // 前置检查：必须已锁定目标（bbox 存在即视为已锁定；降级模式下模板可为空）
    {
        let locked = state.target_bbox.lock().map_err(|e| e.to_string())?.is_some();
        if !locked {
            return Err("尚未锁定目标，请先调用 lock_segmentation_target".to_string());
        }
    }

    // 载荷解码（base64 → RGBA 字节）
    let image_data = decode_frame_payload(&image_data)?;

    // 1. 分割整帧（空间维度基础层）
    let (tensor_data, tensor_shape) = preprocess_image(&image_data, width, height)?;
    let full_mask = run_segmentation(&state.session, &tensor_data, &tensor_shape, original_width, original_height).await?;

    // 2. 提取人物候选 bbox
    let boxes = extract_person_boxes(&full_mask, original_width, original_height)?;

    // 3. 匹配目标：隔帧做 ReID（外观），间隔帧做空间 IoU（省 GPU）
    let counter = {
        let mut c = state.reid_frame_counter.lock().map_err(|e| e.to_string())?;
        *c += 1;
        *c
    };
    let do_reid = counter % REID_MATCH_INTERVAL == 0;
    let prev_bbox = *state.target_bbox.lock().map_err(|e| e.to_string())?;
    let template = state.target_embedding.lock().map_err(|e| e.to_string())?.clone();

    let (matched_box, confidence) = if boxes.is_empty() {
        (None, 0.0f32)
    } else if do_reid && template.is_some() {
        // 外观维度：ReID embedding 余弦相似度匹配（模型降级时 template 为 None，走空间跟踪）
        let tpl = template.unwrap();
        let mut best: Option<([i32; 4], f32)> = None;
        for b in &boxes {
            let emb = extract_reid_embedding(&state, &image_data, width, height, *b).await?;
            let sim = cosine_similarity(&tpl, &emb);
            if best.as_ref().map_or(true, |(_, bs)| sim > *bs) {
                best = Some((*b, sim));
            }
        }
        match best {
            Some((b, sim)) if sim >= REID_MATCH_THRESHOLD => (Some(b), sim),
            Some((_, sim)) => (None, sim),
            None => (None, 0.0),
        }
    } else if let Some(pb) = prev_bbox {
        // 空间维度：IoU 跟踪上一帧目标
        let mut best: Option<([i32; 4], f32)> = None;
        for b in &boxes {
            let iou = bbox_iou(*b, pb);
            if iou >= SPATIAL_IOU_THRESHOLD && best.as_ref().map_or(true, |(_, bs)| iou > *bs) {
                best = Some((*b, iou));
            }
        }
        (best.map(|(b, _)| b), best.map(|(_, iou)| iou).unwrap_or(0.0))
    } else {
        (None, 0.0)
    };

    // 4. 输出目标 mask：命中则只保留目标 bbox 内区域并 EMA 平滑；丢失则用上一帧延续
    let mask_len = (original_width as usize) * (original_height as usize);
    match matched_box {
        Some(b) => {
            let mut target_mask = vec![0u8; mask_len];
            let (bx, by, bw, bh) = (b[0], b[1], b[2], b[3]);
            for yy in by..(by + bh).min(original_height as i32) {
                for xx in bx..(bx + bw).min(original_width as i32) {
                    if yy < 0 || xx < 0 {
                        continue;
                    }
                    let i = (yy * original_width as i32 + xx) as usize;
                    if i < mask_len {
                        target_mask[i] = full_mask[i];
                    }
                }
            }
            // 时域 EMA 平滑（时间维度，抑制闪烁）
            let ema_mask = {
                let mut ema_guard = state.ema_mask.lock().map_err(|e| e.to_string())?;
                let prev_ema = ema_guard.take();
                let mut ema = match prev_ema {
                    Some(p) if p.len() == mask_len => p,
                    _ => vec![0.0f32; mask_len],
                };
                for i in 0..mask_len {
                    let cur = target_mask[i] as f32;
                    ema[i] = MASK_EMA_ALPHA * cur + (1.0 - MASK_EMA_ALPHA) * ema[i];
                }
                *ema_guard = Some(ema.clone());
                ema
            };
            let out_mask: Vec<u8> = ema_mask.iter().map(|&v| v.clamp(0.0, 255.0) as u8).collect();

            *state.prev_mask.lock().map_err(|e| e.to_string())? = Some(out_mask.clone());
            *state.target_bbox.lock().map_err(|e| e.to_string())? = Some(b);
            *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
            *state.last_confidence.lock().map_err(|e| e.to_string())? = confidence;

            Ok(TargetMatchResult {
                mask_data: encode_mask_payload(out_mask),
                width: original_width,
                height: original_height,
                bbox: Some(b),
                confidence,
                lost: false,
                locked: true,
                candidate_count: boxes.len(),
            })
        }
        None => {
            let mut lost = *state.lost_count.lock().map_err(|e| e.to_string())?;
            lost += 1;
            *state.lost_count.lock().map_err(|e| e.to_string())? = lost;
            if lost <= MAX_LOST_FRAMES {
                // 时间维度：丢失延续，用上一帧目标 mask 保持画面
                let prev = state.prev_mask.lock().map_err(|e| e.to_string())?.clone()
                    .unwrap_or_else(|| vec![0u8; mask_len]);
                Ok(TargetMatchResult {
                    mask_data: encode_mask_payload(prev),
                    width: original_width,
                    height: original_height,
                    bbox: prev_bbox,
                    confidence,
                    lost: true,
                    locked: true,
                    candidate_count: boxes.len(),
                })
            } else {
                // 丢失超时：输出空 mask
                *state.prev_mask.lock().map_err(|e| e.to_string())? = None;
                Ok(TargetMatchResult {
                    mask_data: encode_mask_payload(vec![0u8; mask_len]),
                    width: original_width,
                    height: original_height,
                    bbox: None,
                    confidence,
                    lost: true,
                    locked: true,
                    candidate_count: boxes.len(),
                })
            }
        }
    }
}

/// 解除目标锁定（清除外观模板与时空状态）
#[tauri::command]
pub fn unlock_segmentation_target(
    state: tauri::State<'_, SegmentationState>,
) -> Result<(), String> {
    *state.target_embedding.lock().map_err(|e| e.to_string())? = None;
    *state.target_bbox.lock().map_err(|e| e.to_string())? = None;
    *state.ema_mask.lock().map_err(|e| e.to_string())? = None;
    *state.prev_mask.lock().map_err(|e| e.to_string())? = None;
    *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
    *state.last_confidence.lock().map_err(|e| e.to_string())? = 0.0;
    *state.reid_frame_counter.lock().map_err(|e| e.to_string())? = 0;
    println!("[ReID] 目标已解锁");
    Ok(())
}

/// 获取目标跟踪状态（前端轮询显示锁定状态/置信度/丢失帧数）
#[tauri::command]
pub fn get_segmentation_tracking_status(
    state: tauri::State<'_, SegmentationState>,
) -> Result<serde_json::Value, String> {
    let locked = state.target_embedding.lock().map_err(|e| e.to_string())?.is_some();
    let bbox = *state.target_bbox.lock().map_err(|e| e.to_string())?;
    let lost = *state.lost_count.lock().map_err(|e| e.to_string())?;
    let confidence = *state.last_confidence.lock().map_err(|e| e.to_string())?;
    let reid_ready = state.reid_session.lock().map_err(|e| e.to_string())?.is_some();
    Ok(serde_json::json!({
        "locked": locked,
        "bbox": bbox,
        "lost_frames": lost,
        "confidence": confidence,
        "reid_ready": reid_ready,
    }))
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
/// BRIA RMBG-1.4 (IS-Net) 模型要求 ImageNet 标准化：
/// (pixel/255 - mean) / std，mean=[0.5,0.5,0.5], std=[1.0,1.0,1.0] (BRIA RMBG-1.4)
/// 若只做 /255 会把未标准化的数据喂给模型，导致输出垃圾（整帧被判为前景，背景去不掉）
/// 接受摄像机原始分辨率，直接 resize 到 MODEL_INPUT_SIZE x MODEL_INPUT_SIZE。
/// RMBG-1.4 官方预处理使用固定方形 resize；letterbox 会引入大块黑边并破坏模型输出。
/// 返回 (flat_data, shape) 元组，用于直接构造 ort Tensor
fn preprocess_image(
    rgba_data: &[u8],
    width: u32,
    height: u32,
) -> Result<(Vec<f32>, Vec<usize>), String> {
    // 如果输入已经是模型要求的尺寸，直接处理；否则按模型要求直接 resize。
    let processed_rgba: Vec<u8> = if width == MODEL_INPUT_SIZE as u32 && height == MODEL_INPUT_SIZE as u32 {
        rgba_data.to_vec()
    } else {
        let img = image::RgbaImage::from_raw(width, height, rgba_data.to_vec())
            .ok_or_else(|| format!("创建 ImageBuffer 失败: {}x{}", width, height))?;
        image::imageops::resize(
            &img,
            MODEL_INPUT_SIZE as u32,
            MODEL_INPUT_SIZE as u32,
            image::imageops::FilterType::Triangle,
        ).into_raw()
    };

    // RGBA -> RGB + ImageNet 标准化 + NCHW 排列
    let pixel_count = MODEL_INPUT_SIZE * MODEL_INPUT_SIZE;
    let mut tensor_data = vec![0.0f32; 3 * pixel_count];

    // BRIA RMBG-1.4 官方预处理：mean=[0.5,0.5,0.5], std=[1.0,1.0,1.0]（即 Scale_Neg05_05）
    const MEAN: [f32; 3] = [0.5, 0.5, 0.5];
    const STD: [f32; 3] = [1.0, 1.0, 1.0];

    // 每通道 256 项查找表：原来每个像素要做 3 次浮点除法 + 3 次减法，
    // 1024x1024 输入约 300 万次除法，是预处理耗时的主要来源，查表后可直接省掉。
    let mut norm_lut = [[0.0f32; 256]; 3];
    for ch in 0..3 {
        for (value, slot) in norm_lut[ch].iter_mut().enumerate() {
            *slot = (value as f32 / 255.0 - MEAN[ch]) / STD[ch];
        }
    }

    // 只处理完整 RGBA 像素（与原实现的逐像素边界检查等价，但少了每轮分支）
    let usable_pixels = (processed_rgba.len() / 4).min(pixel_count);
    for i in 0..usable_pixels {
        let idx = i * 4;
        tensor_data[i] = norm_lut[0][processed_rgba[idx] as usize];
        tensor_data[pixel_count + i] = norm_lut[1][processed_rgba[idx + 1] as usize];
        tensor_data[2 * pixel_count + i] = norm_lut[2][processed_rgba[idx + 2] as usize];
    }

    let shape = vec![1usize, 3, MODEL_INPUT_SIZE, MODEL_INPUT_SIZE];
    Ok((tensor_data, shape))
}

/// 将 IS-Net 输出转换为灰度 mask（255=人物，0=背景）
/// 本模型的 ONNX 导出已在计算图内置 Sigmoid，输出概率位于 [0,1]；
/// 为兼容其它可能输出 logits 的导出，这里按输出值范围自动判断是否需要应用 sigmoid
/// 形状为 (1, C, H, W)，取第一通道作为前景概率，映射到 0-255 灰度（保留边缘平滑度）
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

    // 统计输出值范围，用于判断是 logits 还是已 sigmoid 的概率
    // 采样统计（避免遍历全部 1024*1024 = 1M 个值拖慢推理）
    let sample_step = (spatial_size / 1024).max(1);
    let mut sample_min = f32::INFINITY;
    let mut sample_max = f32::NEG_INFINITY;
    let mut sample_sum = 0.0f32;
    let mut sample_count = 0usize;
    for i in (0..output_data.len()).step_by(sample_step) {
        let v = output_data[i];
        if v.is_finite() {
            if v < sample_min { sample_min = v; }
            if v > sample_max { sample_max = v; }
            sample_sum += v;
            sample_count += 1;
        }
    }
    let sample_mean = if sample_count > 0 { sample_sum / sample_count as f32 } else { 0.0 };

    // 判断输出类型：若值超出 [0, 1] 范围（容差 0.05），视为 logits，需应用 sigmoid
    // BRIA RMBG-1.4 官方实现要求对输出应用 sigmoid
    let needs_sigmoid = sample_min < -0.05 || sample_max > 1.05;

    let output_log_index = OUTPUT_LOG_COUNTER.fetch_add(1, Ordering::Relaxed);
    if output_log_index < 2 || output_log_index % 120 == 0 {
        println!(
            "[BackgroundSegmentation] 输出形状: {:?} (channels={}, H={}, W={}), 范围: [min={:.4}, max={:.4}, mean={:.4}], 类型: {}",
            shape_dims, num_channels, output_h, output_w,
            sample_min, sample_max, sample_mean,
            if needs_sigmoid { "logits → 应用 sigmoid" } else { "概率 (直接映射)" }
        );
    }

    let mut mask = vec![0u8; spatial_size];
    let mut probabilities = vec![0.0f32; spatial_size];
    let mut probability_min = f32::INFINITY;
    let mut probability_max = f32::NEG_INFINITY;

    // 单通道或多通道均取第一个通道作为人物前景概率。
    // ISNet/RMBG 的导出模型可能已经包含 sigmoid，但官方后处理仍会
    // 对每帧结果做 min-max 归一化；否则输出范围很小时整张 mask 会接近全透明。
    for i in 0..spatial_size {
        if i < output_data.len() {
            let raw = output_data[i];
            let prob = if needs_sigmoid {
                1.0 / (1.0 + (-raw).exp())
            } else {
                raw
            };
            probabilities[i] = prob;
            if prob < probability_min { probability_min = prob; }
            if prob > probability_max { probability_max = prob; }
        }
    }

    let probability_range = probability_max - probability_min;
    if probability_range > f32::EPSILON {
        for i in 0..spatial_size {
            let normalized = (probabilities[i] - probability_min) / probability_range;
            mask[i] = (normalized * 255.0).clamp(0.0, 255.0) as u8;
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

// ==================== ReID 辅助函数（多维度视角信息处理） ====================

/// 人物候选 bbox 结构 [x, y, w, h]（原始像素坐标）
#[derive(Debug, Clone, Copy)]
struct PersonBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    area: i32,
}

/// 从灰度 mask 中提取所有人物候选 bbox（空间维度：连通域分析）
/// 过滤过小区域（面积 < 0.2% 画面）降低噪声；同时合并过近的候选
fn extract_person_boxes(mask: &[u8], width: u32, height: u32) -> Result<Vec<[i32; 4]>, String> {
    let w = width as usize;
    let h = height as usize;
    if mask.len() != w * h {
        return Err(format!(
            "mask 尺寸不匹配: 期望 {}x{}={}, 实际 {}",
            width,
            height,
            w * h,
            mask.len()
        ));
    }

    // 二值化：>60 视为前景
    let mut visited = vec![false; w * h];
    let min_area = ((w * h) as f32 * 0.002) as usize; // 0.2% 画面面积
    let mut boxes: Vec<PersonBox> = Vec::new();
    let dirs: [(i32, i32); 8] = [
        (-1, -1), (0, -1), (1, -1),
        (-1, 0),          (1, 0),
        (-1, 1),  (0, 1),  (1, 1),
    ];

    for sy in 0..h {
        for sx in 0..w {
            let idx = sy * w + sx;
            if visited[idx] || mask[idx] <= 60 {
                continue;
            }
            // BFS 收集连通域
            let mut stack: Vec<(usize, usize)> = Vec::new();
            stack.push((sx, sy));
            visited[idx] = true;
            let mut count = 0usize;
            let mut min_x = sx as i32;
            let mut min_y = sy as i32;
            let mut max_x = sx as i32;
            let mut max_y = sy as i32;

            while let Some((cx, cy)) = stack.pop() {
                count += 1;
                if (cx as i32) < min_x { min_x = cx as i32; }
                if (cx as i32) > max_x { max_x = cx as i32; }
                if (cy as i32) < min_y { min_y = cy as i32; }
                if (cy as i32) > max_y { max_y = cy as i32; }

                for (dx, dy) in dirs {
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let ni = ny as usize * w + nx as usize;
                    if !visited[ni] && mask[ni] > 60 {
                        visited[ni] = true;
                        stack.push((nx as usize, ny as usize));
                    }
                }
            }

            if count >= min_area {
                let bw = max_x - min_x + 1;
                let bh = max_y - min_y + 1;
                boxes.push(PersonBox {
                    x: min_x,
                    y: min_y,
                    w: bw,
                    h: bh,
                    area: bw * bh,
                });
            }
        }
    }

    // 按面积降序
    boxes.sort_by(|a, b| b.area.cmp(&a.area));

    // 合并过近的候选（两个框中心距 < 30% 短框宽度视为同一人）
    let mut merged: Vec<PersonBox> = Vec::new();
    for b in boxes {
        let overlap = merged.iter().any(|m| {
            let cx1 = (b.x + b.w / 2) as f32;
            let cy1 = (b.y + b.h / 2) as f32;
            let cx2 = (m.x + m.w / 2) as f32;
            let cy2 = (m.y + m.h / 2) as f32;
            let dist = ((cx1 - cx2).powi(2) + (cy1 - cy2).powi(2)).sqrt();
            let short_w = (b.w.min(m.w) as f32).max(1.0);
            dist < short_w * 0.3
        });
        if !overlap {
            merged.push(b);
        }
    }

    Ok(merged.into_iter().map(|b| [b.x, b.y, b.w, b.h]).collect())
}

/// 裁剪图像指定 bbox 区域并 resize 到 ReID 输入尺寸（模型元数据指定的 HxW），ImageNet 归一化转 NCHW
/// 返回 (flat_data, shape)
fn preprocess_reid_crop(
    rgba_data: &[u8],
    width: u32,
    height: u32,
    bbox: [i32; 4],
    input_size: (usize, usize),
) -> Result<(Vec<f32>, Vec<usize>), String> {
    let (input_h, input_w) = input_size;
    let (bx, by, bw, bh) = (bbox[0], bbox[1], bbox[2], bbox[3]);
    if bw <= 0 || bh <= 0 {
        return Err("无效的 bbox".to_string());
    }

    // 裁剪到图像范围内
    let src = image::RgbaImage::from_raw(width, height, rgba_data.to_vec())
        .ok_or_else(|| format!("创建 ImageBuffer 失败: {}x{}", width, height))?;
    let crop_w = bw.min(width as i32) as u32;
    let crop_h = bh.min(height as i32) as u32;
    let crop_x = bx.max(0) as u32;
    let crop_y = by.max(0) as u32;
    let crop_x = crop_x.min(width - crop_w.max(1));
    let crop_y = crop_y.min(height - crop_h.max(1));

    let crop_img = image::imageops::crop_imm(&src, crop_x, crop_y, crop_w.max(1), crop_h.max(1)).to_image();
    let resized = image::imageops::resize(
        &crop_img,
        input_w as u32,
        input_h as u32,
        image::imageops::FilterType::Triangle,
    );

    // ImageNet 归一化（Youtu ReID 与 IS-Net 相同）
    const IMAGENET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
    const IMAGENET_STD: [f32; 3] = [0.229, 0.224, 0.225];

    let pixel_count = input_h * input_w;
    let mut tensor_data = vec![0.0f32; 3 * pixel_count];
    for (i, p) in resized.pixels().enumerate() {
        let r = p[0] as f32 / 255.0;
        let g = p[1] as f32 / 255.0;
        let b = p[2] as f32 / 255.0;
        tensor_data[i] = (r - IMAGENET_MEAN[0]) / IMAGENET_STD[0];
        tensor_data[pixel_count + i] = (g - IMAGENET_MEAN[1]) / IMAGENET_STD[1];
        tensor_data[2 * pixel_count + i] = (b - IMAGENET_MEAN[2]) / IMAGENET_STD[2];
    }

    let shape = vec![1usize, 3, input_h, input_w];
    Ok((tensor_data, shape))
}

/// 提取指定 bbox 区域的 ReID embedding（外观维度特征）
/// 返回 L2 归一化后的 embedding 向量
async fn extract_reid_embedding(
    state: &SegmentationState,
    image_data: &[u8],
    width: u32,
    height: u32,
    bbox: [i32; 4],
) -> Result<Vec<f32>, String> {
    let input_size = (*state.reid_input_size.lock().map_err(|e| e.to_string())?)
        .unwrap_or((REID_INPUT_H, REID_INPUT_W));
    let input_name = state.reid_input_name.lock().map_err(|e| e.to_string())?
        .clone().unwrap_or_else(|| REID_INPUT_NAME.to_string());
    let output_name = state.reid_output_name.lock().map_err(|e| e.to_string())?
        .clone().unwrap_or_else(|| REID_OUTPUT_NAME.to_string());

    let (tensor_data, tensor_shape) = preprocess_reid_crop(image_data, width, height, bbox, input_size)?;

    let session_arc = state.reid_session.clone();
    let tensor_data = tensor_data.to_vec();
    let tensor_shape = tensor_shape.to_vec();

    let embedding = tokio::task::spawn_blocking(move || {
        let mut session_guard = session_arc.lock().map_err(|e| format!("获取 ReID 会话锁失败: {}", e))?;
        let session = session_guard.as_mut()
            .ok_or_else(|| "ReID 模型未加载".to_string())?;

        let input_value = ort::value::Tensor::from_array((tensor_shape, tensor_data))
            .map_err(|e| format!("创建 ReID 输入张量失败: {}", e))?;

        let results = session
            .run(ort::inputs! {
                input_name.clone() => input_value
            })
            .map_err(|e| format!("ReID 推理失败: {}", e))?;

        let (_out_shape, out_data) = results[output_name.as_str()]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("提取 ReID 输出张量失败: {}", e))?;

        Ok::<Vec<f32>, String>(out_data.to_vec())
    })
    .await
    .map_err(|e| format!("ReID 推理任务失败: {}", e))??;

    Ok(l2_normalize(&embedding))
}

/// L2 归一化（Youtu ReID 输出的 embedding 需归一化后做余弦相似度）
fn l2_normalize(v: &[f32]) -> Vec<f32> {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-8);
    v.iter().map(|x| x / norm).collect()
}

/// 余弦相似度（输入需已 L2 归一化）
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// 两个 bbox 的 IoU（[x, y, w, h]）
fn bbox_iou(a: [i32; 4], b: [i32; 4]) -> f32 {
    let (ax1, ay1, ax2, ay2) = (a[0], a[1], a[0] + a[2], a[1] + a[3]);
    let (bx1, by1, bx2, by2) = (b[0], b[1], b[0] + b[2], b[1] + b[3]);
    let inter_w = (ax2.min(bx2) - ax1.max(bx1)).max(0);
    let inter_h = (ay2.min(by2) - ay1.max(by1)).max(0);
    let inter = inter_w * inter_h;
    let area_a = (ax2 - ax1) * (ay2 - ay1);
    let area_b = (bx2 - bx1) * (by2 - by1);
    let union = (area_a + area_b - inter).max(1) as f32;
    inter as f32 / union
}
