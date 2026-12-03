// AI 人像分割 / 视频抠像 - Rust 后端推理模块
// 使用 ONNX Runtime (ort v2 crate) + DirectML/CUDA 实现 GPU 加速
//
// ⚠️ 商用分发注意：本原生 RVM 路径仅供本地开发实验，不随商用安装包分发。
//    商用构建使用内置 MediaPipe Selfie Segmentation (Apache-2.0)，
//    详见 docs/第三方许可证声明.md。
//
// 主模型: RobustVideoMatting (RVM, rvm_mobilenetv3_fp32.onnx)
//   - 原生循环网络（ConvGRU），自带时序记忆，不需要手写 EMA 平滑
//   - 输入: src [1,3,H,W] RGB 归一化到 [0,1]；r1i~r4i 循环状态；downsample_ratio [1]
//   - 输出: fgr, pha (soft alpha 0~1), r1o~r4o（作为下一帧的 rXi 回灌）
//   - 许可证: GPL-3.0（官方仓库 LICENSE），不是 MIT；商用闭源分发前请自行评估合规义务
//
// 兼容回退: IS-Net / BRIA RMBG-1.4 (isnet_rmbg.onnx)
//   - 单帧模型，无时序记忆；仅在未找到 RVM 模型时使用
//   - BRIA RMBG-1.4 为限制商用许可，不建议用于商业分发
//
// 重构要点（相对旧实现）:
//   1. 推理分辨率固定为长边 512（RVM 官方建议下采样到 256~512），不再放大到 1024
//   2. 直接输出软掩码（0~255 灰度保留 alpha 渐变），不再做阈值二值化 / min-max 拉伸
//   3. 删除 EMA 时域平滑、颜色直方图 ReID；目标人选择改用连通域最大面积

use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::{Shape, Tensor};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Manager};

// ==================== 模型常量 ====================

/// 首选模型：RVM MobileNetV3（官方 ONNX，opset 12，动态 H/W）
const RVM_MODEL_FILE: &str = "rvm_mobilenetv3_fp32.onnx";
/// 兼容回退模型（单帧 IS-Net）
const LEGACY_MODEL_FILE: &str = "isnet_rmbg.onnx";

/// RVM 推理输入长边上限；官方建议内部下采样分辨率落在 256~512
const RVM_INPUT_MAX_SIDE: usize = 512;
/// 输入长边 <= 512 时 RVM 的 downsample_ratio 取 1（官方表格）
const RVM_DOWNSAMPLE_RATIO: f32 = 1.0;

/// IS-Net 回退路径固定输入尺寸（模型导出为静态形状，不可更改）
/// 性能警告：1024×1024 推理显著慢于 RVM 的 512 长边（约 4-8 倍延迟）。
/// 此路径仅在本地开发且 RVM 模型不可用时作为回退使用，商用构建不分发该模型。
const ISNET_INPUT_SIZE: usize = 1024;

// 输入 / 输出张量名称
const RVM_INPUT_SRC: &str = "src";
const RVM_INPUT_R1I: &str = "r1i";
const RVM_INPUT_R2I: &str = "r2i";
const RVM_INPUT_R3I: &str = "r3i";
const RVM_INPUT_R4I: &str = "r4i";
const RVM_INPUT_DSR: &str = "downsample_ratio";
const RVM_OUTPUT_PHA: &str = "pha";
const RVM_OUTPUT_R1O: &str = "r1o";
const RVM_OUTPUT_R2O: &str = "r2o";
const RVM_OUTPUT_R3O: &str = "r3o";
const RVM_OUTPUT_R4O: &str = "r4o";

const ISNET_INPUT_NAME: &str = "input";
const ISNET_OUTPUT_NAME: &str = "output";

static OUTPUT_LOG_COUNTER: AtomicUsize = AtomicUsize::new(0);
static TIMING_LOG_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// 目标丢失后继续沿用上一帧 mask 的最大帧数（非 EMA，仅做画面延续）
const MAX_LOST_FRAMES: u32 = 30;

/// 当前生效的模型类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModelKind {
    Rvm,
    IsNet,
}

impl ModelKind {
    fn from_filename(name: &str) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("rvm") || lower.contains("matting") {
            ModelKind::Rvm
        } else {
            ModelKind::IsNet
        }
    }

    fn label(self) -> &'static str {
        match self {
            ModelKind::Rvm => "RVM",
            ModelKind::IsNet => "IS-Net (回退)",
        }
    }
}

/// 一个循环状态张量：形状 + FP32 数据
#[derive(Clone)]
struct RecurrentStateTensor {
    shape: Vec<usize>,
    data: Vec<f32>,
}

type RecurrentStates = [Option<RecurrentStateTensor>; 4];

fn empty_recurrent_states() -> RecurrentStates {
    [None, None, None, None]
}

/// 构造 RVM 循环状态输入；首帧用官方约定的零张量 [1,1,1,1]
fn recurrent_input(state: &Option<RecurrentStateTensor>) -> Result<Tensor<f32>, String> {
    match state {
        Some(s) => Tensor::from_array((s.shape.clone(), s.data.clone()))
            .map_err(|e| format!("构造循环状态输入失败: {}", e)),
        None => Tensor::from_array((vec![1usize, 1, 1, 1], vec![0.0f32]))
            .map_err(|e| format!("构造初始循环状态失败: {}", e)),
    }
}

/// 分割结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SegmentationResult {
    /// 掩码数据（灰度字节，0~255 软 alpha；255=前景，0=背景，长度=width*height）
    /// base64 字符串传输：避免 JSON 数字数组把 mask 撑大数倍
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
fn decode_frame_payload(image_data: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(image_data.as_bytes())
        .map_err(|e| format!("帧数据 base64 解码失败: {}", e))
}

/// 编码 mask 载荷为 base64 字符串返回给前端
fn encode_mask_payload(mask: Vec<u8>) -> String {
    base64::engine::general_purpose::STANDARD.encode(mask)
}

/// Arc<Mutex> 允许在 spawn_blocking 中 clone 后取得 &mut Session
pub struct SegmentationState {
    session: Arc<Mutex<Option<Session>>>,
    model_path: Mutex<Option<String>>,
    /// 当前模型类型（决定预处理 / 推理分支）
    model_kind: Mutex<ModelKind>,
    /// RVM 循环状态（r1o~r4o 回灌；首帧为零张量）
    recurrent_states: Arc<Mutex<RecurrentStates>>,
    /// 上一次推理输入的空间尺寸；变化时清空循环状态（不同分辨率状态不可复用）
    recurrent_input_size: Mutex<(usize, usize)>,
    // ==================== 目标人跟踪状态（连通域，无 ReID） ====================
    /// 最近一次锁定的目标 bbox（原始像素坐标 [x, y, w, h]）
    target_bbox: Mutex<Option<[i32; 4]>>,
    /// 最近一次成功输出的 mask（丢失帧期间用于画面延续，非 EMA）
    prev_mask: Mutex<Option<Vec<u8>>>,
    /// 连续丢失帧计数
    lost_count: Mutex<u32>,
    /// 最近一次匹配置信度（连通域 IoU）
    last_confidence: Mutex<f32>,
    /// 实际生效的 ExecutionProvider
    active_ep: Mutex<String>,
}

impl SegmentationState {
    pub fn new() -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            model_path: Mutex::new(None),
            model_kind: Mutex::new(ModelKind::Rvm),
            recurrent_states: Arc::new(Mutex::new(empty_recurrent_states())),
            recurrent_input_size: Mutex::new((0, 0)),
            target_bbox: Mutex::new(None),
            prev_mask: Mutex::new(None),
            lost_count: Mutex::new(0),
            last_confidence: Mutex::new(0.0),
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
/// 默认优先加载 RVM（MIT 之外的 GPL-3.0 模型，见文件头）；找不到时回退 IS-Net
/// model_name: 可选，显式指定模型文件名（含 "rvm" 走 RVM 分支，否则走 IS-Net 分支）
#[tauri::command]
pub async fn init_segmentation_model(
    app_handle: AppHandle,
    state: tauri::State<'_, SegmentationState>,
    model_name: Option<String>,
) -> Result<String, String> {
    {
        let session_guard = state.session.lock().map_err(|e| e.to_string())?;
        if session_guard.is_some() {
            return Ok("模型已加载".to_string());
        }
    }

    let (model_path, kind) = resolve_model_path(&app_handle, model_name.as_deref()).await?;
    println!(
        "[BackgroundSegmentation] 加载模型: {} ({})",
        model_path,
        kind.label()
    );

    // ⚠️ ORT 1.24 实测：CUDA 与 DirectML 不能注册到同一 session。
    // 环境级只 commit 纯 CPU，GPU EP 在 session 创建时按候选链回退：
    // NVIDIA → CUDA → DirectML → CPU；其它 → DirectML → CPU。
    // DirectML 必须显式 device_id（多显卡机器序号 0 往往是核显，慢一个数量级）。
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

        ort::init().commit();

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

        *state.active_ep.lock().unwrap() = active_ep.to_string();
        println!("[BackgroundSegmentation] 实际生效 EP: {}", active_ep);
        println!(
            "[BackgroundSegmentation] 模型加载完成 ({})，输入: {}, 输出: {}",
            kind.label(),
            if kind == ModelKind::Rvm { RVM_INPUT_SRC } else { ISNET_INPUT_NAME },
            if kind == ModelKind::Rvm { RVM_OUTPUT_PHA } else { ISNET_OUTPUT_NAME }
        );

        finish_init(&state, session, model_path, kind)?;
        return Ok("模型加载成功".to_string());
    }

    #[cfg(not(target_os = "windows"))]
    {
        ort::init().commit();
        let model_path_clone = model_path.clone();
        let session = tokio::task::spawn_blocking(move || {
            let builder = Session::builder()
                .map_err(|e| format!("创建 SessionBuilder 失败: {}", e))?
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(|e| format!("配置优化级别失败: {}", e))?;
            let model_bytes = std::fs::read(&model_path_clone)
                .map_err(|e| format!("读取模型文件失败: {}", e))?;
            builder
                .commit_from_memory(&model_bytes)
                .map_err(|e| format!("加载 ONNX 模型失败: {}", e))
        })
        .await
        .map_err(|e| format!("任务执行失败: {}", e))??;

        finish_init(&state, session, model_path, kind)?;
        return Ok("模型加载成功".to_string());
    }

    #[allow(unreachable_code)]
    {
        unreachable!()
    }
}

/// 保存会话并重置所有时序状态（模型切换 / 首帧都必须从零记忆开始）
fn finish_init(
    state: &SegmentationState,
    session: Session,
    model_path: String,
    kind: ModelKind,
) -> Result<(), String> {
    {
        let mut session_guard = state.session.lock().map_err(|e| e.to_string())?;
        let mut path_guard = state.model_path.lock().map_err(|e| e.to_string())?;
        *session_guard = Some(session);
        *path_guard = Some(model_path);
    }
    *state.model_kind.lock().map_err(|e| e.to_string())? = kind;
    *state
        .recurrent_states
        .lock()
        .map_err(|e| e.to_string())? = empty_recurrent_states();
    *state
        .recurrent_input_size
        .lock()
        .map_err(|e| e.to_string())? = (0, 0);
    Ok(())
}

/// 解析模型路径：显式指定优先；否则 RVM → IS-Net 回退
async fn resolve_model_path(
    app_handle: &AppHandle,
    model_name: Option<&str>,
) -> Result<(String, ModelKind), String> {
    if let Some(name) = model_name {
        let path = locate_model_file(app_handle, name)
            .ok_or_else(|| format!("未找到模型文件 {}，请先预装到 models/ 目录", name))?;
        return Ok((path.to_string_lossy().to_string(), ModelKind::from_filename(name)));
    }

    if let Some(path) = locate_model_file(app_handle, RVM_MODEL_FILE) {
        println!("[模型路径] 首选 RVM 模型: {:?}", path);
        return Ok((path.to_string_lossy().to_string(), ModelKind::Rvm));
    }
    if let Some(path) = locate_model_file(app_handle, LEGACY_MODEL_FILE) {
        println!("[模型路径] 未找到 RVM，回退 IS-Net: {:?}", path);
        return Ok((path.to_string_lossy().to_string(), ModelKind::IsNet));
    }

    Err(format!(
        "未找到人像分割模型：请下载 {}（推荐）或 {} 到 models/ 目录",
        RVM_MODEL_FILE, LEGACY_MODEL_FILE
    ))
}

/// 在项目 models/（向上遍历 8 层）与 app_data_dir/models/ 中查找模型
fn locate_model_file(app_handle: &AppHandle, model_file: &str) -> Option<std::path::PathBuf> {
    if let Some(project_dir) = find_project_model_path(model_file) {
        let path = project_dir.join(model_file);
        if path.exists() {
            return Some(path);
        }
    }
    let app_data_dir = app_handle.path().app_data_dir().ok()?;
    let path = app_data_dir.join("models").join(model_file);
    if path.exists() {
        return Some(path);
    }
    None
}

/// 从可执行文件路径向上遍历查找包含指定模型的 models/ 目录
fn find_project_model_path(model_file: &str) -> Option<std::path::PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let mut dir = exe_path.parent()?;
    for _ in 0..8 {
        let candidate = dir.join("models").join(model_file);
        if candidate.exists() {
            if let Ok(meta) = std::fs::metadata(&candidate) {
                if meta.len() > 1_000_000 {
                    return Some(dir.join("models"));
                }
            }
        }
        dir = dir.parent()?;
    }
    None
}

/// 检查模型是否已加载
#[tauri::command]
pub fn is_segmentation_ready(
    state: tauri::State<'_, SegmentationState>,
) -> Result<bool, String> {
    let session_guard = state.session.lock().map_err(|e| e.to_string())?;
    Ok(session_guard.is_some())
}

/// 释放分割模型（同时清空 RVM 循环状态与目标跟踪状态）
#[tauri::command]
pub fn release_segmentation_model(
    state: tauri::State<'_, SegmentationState>,
) -> Result<(), String> {
    {
        let mut session_guard = state.session.lock().map_err(|e| e.to_string())?;
        let mut path_guard = state.model_path.lock().map_err(|e| e.to_string())?;
        *session_guard = None;
        *path_guard = None;
    }
    *state
        .recurrent_states
        .lock()
        .map_err(|e| e.to_string())? = empty_recurrent_states();
    *state
        .recurrent_input_size
        .lock()
        .map_err(|e| e.to_string())? = (0, 0);
    *state.target_bbox.lock().map_err(|e| e.to_string())? = None;
    *state.prev_mask.lock().map_err(|e| e.to_string())? = None;
    *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
    println!("[BackgroundSegmentation] 模型已释放，时序状态已清空");
    Ok(())
}

/// 对图像进行人像分割（核心推理命令）
/// 输入: base64 编码的 RGBA 像素（长度 = width * height * 4）
/// 输出: base64 编码的灰度软掩码（长度 = width * height，0~255 保留 alpha 渐变）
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

    let rgba = decode_frame_payload(&image_data)?;
    let decode_ms = start_time.elapsed().as_secs_f64() * 1000.0;
    let t_preprocess = std::time::Instant::now();

    let kind = *state.model_kind.lock().map_err(|e| e.to_string())?;
    let (tensor_data, tensor_shape) = match kind {
        ModelKind::Rvm => preprocess_rvm(&rgba, width, height)?,
        ModelKind::IsNet => preprocess_isnet(&rgba, width, height)?,
    };
    let preprocess_ms = t_preprocess.elapsed().as_secs_f64() * 1000.0;

    let (mask_target_w, mask_target_h) = match (original_width, original_height) {
        (Some(ow), Some(oh)) => (ow, oh),
        _ => (width, height),
    };

    let mask_bytes = run_segmentation(
        &state,
        kind,
        &tensor_data,
        &tensor_shape,
        mask_target_w,
        mask_target_h,
    )
    .await?;

    let inference_time = start_time.elapsed().as_secs_f64() * 1000.0;
    let ep_name = state
        .active_ep
        .lock()
        .map(|ep| ep.clone())
        .unwrap_or_else(|_| "CPU".to_string());

    let timing_index = TIMING_LOG_COUNTER.fetch_add(1, Ordering::Relaxed);
    if timing_index < 5 || timing_index % 120 == 0 {
        println!(
            "[BackgroundSegmentation] 帧#{} 总={:.0}ms | base64解码={:.1}ms | 预处理={:.1}ms | 推理+后处理={:.0}ms | EP={} | 模型={}",
            timing_index,
            inference_time,
            decode_ms,
            preprocess_ms,
            inference_time - decode_ms - preprocess_ms,
            ep_name,
            kind.label()
        );
    }

    Ok(SegmentationResult {
        mask_data: encode_mask_payload(mask_bytes),
        width: mask_target_w,
        height: mask_target_h,
        execution_provider: ep_name,
        inference_time_ms: inference_time,
    })
}

/// 执行单帧分割推理。RVM 分支回灌 r1i~r4i 循环状态；IS-Net 分支保持单帧逻辑。
async fn run_segmentation(
    state: &SegmentationState,
    kind: ModelKind,
    tensor_data: &[f32],
    tensor_shape: &[usize],
    mask_target_w: u32,
    mask_target_h: u32,
) -> Result<Vec<u8>, String> {
    let session_arc = state.session.clone();
    let tensor_data = tensor_data.to_vec();
    let tensor_shape = tensor_shape.to_vec();

    if kind == ModelKind::Rvm && tensor_shape.len() == 4 {
        // 分辨率变化后旧循环状态不可复用（ConvGRU 状态带有空间维度）
        let input_wh = (tensor_shape[2], tensor_shape[3]);
        let mut size_guard = state
            .recurrent_input_size
            .lock()
            .map_err(|e| e.to_string())?;
        if *size_guard != input_wh {
            *state
                .recurrent_states
                .lock()
                .map_err(|e| e.to_string())? = empty_recurrent_states();
            *size_guard = input_wh;
        }
    }

    let rec_arc = state.recurrent_states.clone();

    tokio::task::spawn_blocking(move || {
        let mut session_guard = session_arc
            .lock()
            .map_err(|e| format!("获取会话锁失败: {}", e))?;
        let session = session_guard
            .as_mut()
            .ok_or_else(|| "模型未加载，请先调用 init_segmentation_model".to_string())?;

        let src = Tensor::from_array((tensor_shape, tensor_data))
            .map_err(|e| format!("创建输入张量失败: {}", e))?;

        match kind {
            ModelKind::Rvm => {
                // 首帧传 [1,1,1,1] 零张量，后续帧传上一帧 rXo
                let rec_guard = rec_arc.lock().map_err(|e| e.to_string())?;
                let r1i = recurrent_input(&rec_guard[0])?;
                let r2i = recurrent_input(&rec_guard[1])?;
                let r3i = recurrent_input(&rec_guard[2])?;
                let r4i = recurrent_input(&rec_guard[3])?;
                drop(rec_guard);

                let dsr = Tensor::from_array((vec![1usize], vec![RVM_DOWNSAMPLE_RATIO]))
                    .map_err(|e| format!("创建 downsample_ratio 失败: {}", e))?;

                let results = session
                    .run(ort::inputs! {
                        RVM_INPUT_SRC => src,
                        RVM_INPUT_R1I => r1i,
                        RVM_INPUT_R2I => r2i,
                        RVM_INPUT_R3I => r3i,
                        RVM_INPUT_R4I => r4i,
                        RVM_INPUT_DSR => dsr,
                    })
                    .map_err(|e| format!("RVM 推理失败: {}", e))?;

                // 保存循环状态供下一帧使用（真正的视频级时序记忆）
                {
                    let mut rec_guard = rec_arc.lock().map_err(|e| e.to_string())?;
                    for (slot, name) in rec_guard
                        .iter_mut()
                        .zip([RVM_OUTPUT_R1O, RVM_OUTPUT_R2O, RVM_OUTPUT_R3O, RVM_OUTPUT_R4O])
                    {
                        let (shape, data) = results[name]
                            .try_extract_tensor::<f32>()
                            .map_err(|e| format!("提取 RVM 循环状态 {} 失败: {}", name, e))?;
                        *slot = Some(RecurrentStateTensor {
                            shape: shape.iter().map(|&d| d as usize).collect(),
                            data: data.to_vec(),
                        });
                    }
                }

                // pha 即 soft alpha，直接映射为 0~255 灰度，不做 sigmoid / min-max / 二值化
                let (output_shape, output_data) = results[RVM_OUTPUT_PHA]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("提取 RVM pha 失败: {}", e))?;
                rvm_alpha_to_mask(&output_data, &output_shape, mask_target_w, mask_target_h)
            }
            ModelKind::IsNet => {
                let results = session
                    .run(ort::inputs! { ISNET_INPUT_NAME => src })
                    .map_err(|e| format!("IS-Net 推理失败: {}", e))?;
                let (output_shape, output_data) = results[ISNET_OUTPUT_NAME]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| format!("提取 IS-Net 输出失败: {}", e))?;
                isnet_output_to_mask(&output_data, &output_shape, mask_target_w, mask_target_h)
            }
        }
    })
    .await
    .map_err(|e| format!("推理任务失败: {}", e))?
}

/// 获取当前使用的执行提供者信息
#[tauri::command]
pub fn get_segmentation_ep(
    state: tauri::State<'_, SegmentationState>,
) -> Result<String, String> {
    let ep = state
        .active_ep
        .lock()
        .map(|ep| ep.clone())
        .unwrap_or_else(|_| "CPU".to_string());
    let kind = *state
        .model_kind
        .lock()
        .map_err(|e| e.to_string())?;
    Ok(format!("{} / {}", ep, kind.label()))
}

// ==================== 目标人锁定 / 跟踪（连通域，无颜色直方图 ReID） ====================

/// 目标人匹配结果
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TargetMatchResult {
    /// 仅目标人物的软掩码（0~255，base64 字符串传输）
    pub mask_data: String,
    pub width: u32,
    pub height: u32,
    /// 目标 bbox（原始像素坐标 [x, y, w, h]），丢失时为 None
    pub bbox: Option<[i32; 4]>,
    /// 匹配置信度（连通域 IoU，0.0~1.0）
    pub confidence: f32,
    /// 当前帧未匹配到目标
    pub lost: bool,
    /// 目标是否已锁定
    pub locked: bool,
    /// 当前帧检测到的人物候选数
    pub candidate_count: usize,
}

/// 兼容旧前端：传统算法无需模型
#[tauri::command]
pub async fn init_reid_model(
    _app_handle: AppHandle,
    _state: tauri::State<'_, SegmentationState>,
    _model_name: Option<String>,
) -> Result<String, String> {
    println!("[跟踪] 已改用连通域跟踪（无需 ReID 模型）");
    Ok("连通域跟踪已就绪".to_string())
}

/// 兼容旧前端：始终就绪
#[tauri::command]
pub fn is_reid_ready(_state: tauri::State<'_, SegmentationState>) -> Result<bool, String> {
    Ok(true)
}

/// 锁定目标人物：对当前帧分割后取点击点所在连通域（或最大连通域）作为目标
/// 参数 x/y 为原始图像像素坐标
#[tauri::command]
pub async fn lock_segmentation_target(
    _app_handle: AppHandle,
    state: tauri::State<'_, SegmentationState>,
    image_data: Vec<u8>,
    width: u32,
    height: u32,
    x: f32,
    y: f32,
) -> Result<serde_json::Value, String> {
    let kind = *state.model_kind.lock().map_err(|e| e.to_string())?;
    let (tensor_data, tensor_shape) = match kind {
        ModelKind::Rvm => preprocess_rvm(&image_data, width, height)?,
        ModelKind::IsNet => preprocess_isnet(&image_data, width, height)?,
    };
    let mask = run_segmentation(&state, kind, &tensor_data, &tensor_shape, width, height).await?;

    let boxes = extract_person_boxes(&mask, width, height)?;
    if boxes.is_empty() {
        return Err("当前画面未检测到人物，无法锁定目标".to_string());
    }

    let px = x as i32;
    let py = y as i32;
    let target_box = boxes
        .iter()
        .copied()
        .find(|b| px >= b[0] && px <= b[0] + b[2] && py >= b[1] && py <= b[1] + b[3])
        .or_else(|| boxes.iter().copied().max_by_key(|b| b[2] * b[3]))
        .ok_or_else(|| "无法确定目标人物".to_string())?;

    *state.target_bbox.lock().map_err(|e| e.to_string())? = Some(target_box);
    *state.prev_mask.lock().map_err(|e| e.to_string())? = Some(mask.clone());
    *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
    *state.last_confidence.lock().map_err(|e| e.to_string())? = 1.0;

    println!(
        "[跟踪] 目标已锁定（连通域）: bbox={:?}, 候选人物数={}",
        target_box,
        boxes.len()
    );
    Ok(serde_json::json!({
        "success": true,
        "bbox": target_box,
        "candidate_count": boxes.len(),
    }))
}

/// 目标人物分割 + 连通域跟踪。
/// 每帧：分割 → 连通域 → 与上一帧 bbox 做 IoU 匹配 → 仅保留目标连通域的软 mask。
#[tauri::command]
pub async fn segment_target_person(
    state: tauri::State<'_, SegmentationState>,
    image_data: String,
    width: u32,
    height: u32,
    original_width: u32,
    original_height: u32,
) -> Result<TargetMatchResult, String> {
    let locked = state
        .target_bbox
        .lock()
        .map_err(|e| e.to_string())?
        .is_some();
    if !locked {
        return Err("尚未锁定目标，请先调用 lock_segmentation_target".to_string());
    }

    let rgba = decode_frame_payload(&image_data)?;
    let kind = *state.model_kind.lock().map_err(|e| e.to_string())?;
    let (tensor_data, tensor_shape) = match kind {
        ModelKind::Rvm => preprocess_rvm(&rgba, width, height)?,
        ModelKind::IsNet => preprocess_isnet(&rgba, width, height)?,
    };
    let full_mask =
        run_segmentation(&state, kind, &tensor_data, &tensor_shape, original_width, original_height)
            .await?;

    let boxes = extract_person_boxes(&full_mask, original_width, original_height)?;
    let prev_bbox = *state.target_bbox.lock().map_err(|e| e.to_string())?;

    // 连通域匹配：优先与上一帧 bbox IoU 最高者；无历史位置时取最大面积
    let (matched_box, confidence) = if boxes.is_empty() {
        (None, 0.0f32)
    } else if let Some(pb) = prev_bbox {
        let mut best: Option<([i32; 4], f32)> = None;
        for b in &boxes {
            let iou = bbox_iou(*b, pb);
            if best.as_ref().map_or(true, |(_, bs)| iou > *bs) {
                best = Some((*b, iou));
            }
        }
        match best {
            Some((b, iou)) if iou >= 0.1 => (Some(b), iou),
            Some((_, iou)) => (None, iou),
            None => (None, 0.0),
        }
    } else {
        let largest = boxes
            .iter()
            .copied()
            .max_by_key(|b| b[2] * b[3])
            .expect("boxes 非空");
        (Some(largest), 1.0)
    };

    let mask_len = (original_width as usize) * (original_height as usize);
    match matched_box {
        Some(b) => {
            // 只保留目标连通域内的软 mask；不做阈值二值化、不做 EMA
            let mut target_mask = vec![0u8; mask_len];
            let (bx, by, bw, bh) = (b[0], b[1], b[2], b[3]);
            for yy in by.max(0)..(by + bh).min(original_height as i32) {
                for xx in bx.max(0)..(bx + bw).min(original_width as i32) {
                    let i = (yy * original_width as i32 + xx) as usize;
                    if i < mask_len {
                        target_mask[i] = full_mask[i];
                    }
                }
            }

            *state.prev_mask.lock().map_err(|e| e.to_string())? = Some(target_mask.clone());
            *state.target_bbox.lock().map_err(|e| e.to_string())? = Some(b);
            *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
            *state.last_confidence.lock().map_err(|e| e.to_string())? = confidence;

            Ok(TargetMatchResult {
                mask_data: encode_mask_payload(target_mask),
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
                let prev = state
                    .prev_mask
                    .lock()
                    .map_err(|e| e.to_string())?
                    .clone()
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

/// 解除目标锁定
#[tauri::command]
pub fn unlock_segmentation_target(
    state: tauri::State<'_, SegmentationState>,
) -> Result<(), String> {
    *state.target_bbox.lock().map_err(|e| e.to_string())? = None;
    *state.prev_mask.lock().map_err(|e| e.to_string())? = None;
    *state.lost_count.lock().map_err(|e| e.to_string())? = 0;
    *state.last_confidence.lock().map_err(|e| e.to_string())? = 0.0;
    println!("[跟踪] 目标已解锁");
    Ok(())
}

/// 获取目标跟踪状态
#[tauri::command]
pub fn get_segmentation_tracking_status(
    state: tauri::State<'_, SegmentationState>,
) -> Result<serde_json::Value, String> {
    let locked = state
        .target_bbox
        .lock()
        .map_err(|e| e.to_string())?
        .is_some();
    let bbox = *state.target_bbox.lock().map_err(|e| e.to_string())?;
    let lost = *state.lost_count.lock().map_err(|e| e.to_string())?;
    let confidence = *state.last_confidence.lock().map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "locked": locked,
        "bbox": bbox,
        "lost_frames": lost,
        "confidence": confidence,
        "tracking_ready": true,
    }))
}

// ==================== 预处理 / 后处理 ====================

/// RVM 预处理：保持宽高比缩放到长边 <= 512，RGB 归一化到 [0,1]，NCHW。
/// RVM 官方要求 src 归一化 0~1（不做 ImageNet mean/std），且长边 <= 512 时 downsample_ratio=1。
fn preprocess_rvm(
    rgba_data: &[u8],
    width: u32,
    height: u32,
) -> Result<(Vec<f32>, Vec<usize>), String> {
    let (nw, nh) = if width == 0 || height == 0 {
        return Err("输入帧尺寸为 0".to_string());
    } else if width.max(height) <= RVM_INPUT_MAX_SIDE as u32 {
        (width, height)
    } else {
        let scale = RVM_INPUT_MAX_SIDE as f32 / width.max(height) as f32;
        (
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
        )
    };

    let processed = if nw == width && nh == height {
        rgba_data.to_vec()
    } else {
        let img = image::RgbaImage::from_raw(width, height, rgba_data.to_vec())
            .ok_or_else(|| format!("创建 ImageBuffer 失败: {}x{}", width, height))?;
        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle).into_raw()
    };

    let pixel_count = (nw as usize) * (nh as usize);
    let mut tensor_data = vec![0.0f32; 3 * pixel_count];
    for i in 0..pixel_count {
        let idx = i * 4;
        if idx + 2 < processed.len() {
            tensor_data[i] = processed[idx] as f32 / 255.0;
            tensor_data[pixel_count + i] = processed[idx + 1] as f32 / 255.0;
            tensor_data[2 * pixel_count + i] = processed[idx + 2] as f32 / 255.0;
        }
    }

    Ok((tensor_data, vec![1usize, 3, nh as usize, nw as usize]))
}

/// IS-Net 回退预处理：固定 1024x1024，ImageNet 标准化 mean=0.5 std=1.0，NCHW。
fn preprocess_isnet(
    rgba_data: &[u8],
    width: u32,
    height: u32,
) -> Result<(Vec<f32>, Vec<usize>), String> {
    let processed: Vec<u8> = if width == ISNET_INPUT_SIZE as u32 && height == ISNET_INPUT_SIZE as u32 {
        rgba_data.to_vec()
    } else {
        let img = image::RgbaImage::from_raw(width, height, rgba_data.to_vec())
            .ok_or_else(|| format!("创建 ImageBuffer 失败: {}x{}", width, height))?;
        image::imageops::resize(
            &img,
            ISNET_INPUT_SIZE as u32,
            ISNET_INPUT_SIZE as u32,
            image::imageops::FilterType::Triangle,
        )
        .into_raw()
    };

    let pixel_count = ISNET_INPUT_SIZE * ISNET_INPUT_SIZE;
    let mut tensor_data = vec![0.0f32; 3 * pixel_count];
    let mut norm_lut = [[0.0f32; 256]; 3];
    const MEAN: [f32; 3] = [0.5, 0.5, 0.5];
    const STD: [f32; 3] = [1.0, 1.0, 1.0];
    for ch in 0..3 {
        for (value, slot) in norm_lut[ch].iter_mut().enumerate() {
            *slot = (value as f32 / 255.0 - MEAN[ch]) / STD[ch];
        }
    }
    let usable_pixels = (processed.len() / 4).min(pixel_count);
    for i in 0..usable_pixels {
        let idx = i * 4;
        tensor_data[i] = norm_lut[0][processed[idx] as usize];
        tensor_data[pixel_count + i] = norm_lut[1][processed[idx + 1] as usize];
        tensor_data[2 * pixel_count + i] = norm_lut[2][processed[idx + 2] as usize];
    }

    Ok((tensor_data, vec![1usize, 3, ISNET_INPUT_SIZE, ISNET_INPUT_SIZE]))
}

/// RVM pha → 灰度软掩码。
/// 只做 clamp(0,1) 和双线性放大，不做 sigmoid / min-max 归一化 / 阈值二值化，
/// 以保留发丝、半透明薄纱等 alpha 渐变信息。
fn rvm_alpha_to_mask(
    output_data: &[f32],
    output_shape: &Shape,
    orig_width: u32,
    orig_height: u32,
) -> Result<Vec<u8>, String> {
    let dims: Vec<i64> = output_shape.iter().copied().collect();
    if dims.len() != 4 || dims[0] != 1 {
        return Err(format!("意外的 pha 形状: {:?}，期望 (1,1,H,W)", dims));
    }
    let output_h = dims[2].max(1) as usize;
    let output_w = dims[3].max(1) as usize;
    let spatial = output_h * output_w;

    let mut mask = vec![0u8; spatial];
    for (i, slot) in mask.iter_mut().enumerate().take(spatial) {
        let alpha = if i < output_data.len() {
            output_data[i]
        } else {
            0.0
        };
        *slot = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    let img = image::GrayImage::from_raw(output_w as u32, output_h as u32, mask)
        .ok_or("创建掩码图像失败")?;
    let resized = if orig_width as usize != output_w || orig_height as usize != output_h {
        image::imageops::resize(
            &img,
            orig_width,
            orig_height,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    Ok(resized.into_raw())
}

/// IS-Net 回退输出 → 灰度掩码（保留原有 sigmoid + min-max 兼容逻辑）
fn isnet_output_to_mask(
    output_data: &[f32],
    output_shape: &Shape,
    orig_width: u32,
    orig_height: u32,
) -> Result<Vec<u8>, String> {
    let shape_dims: Vec<i64> = output_shape.iter().copied().collect();
    if shape_dims.len() != 4 || shape_dims[0] != 1 {
        return Err(format!("意外的输出形状: {:?}，期望 (1, C, H, W)", shape_dims));
    }
    let output_h = shape_dims[2].max(1) as usize;
    let output_w = shape_dims[3].max(1) as usize;
    let spatial = output_h * output_w;

    let sample_step = (spatial / 1024).max(1);
    let mut sample_min = f32::INFINITY;
    let mut sample_max = f32::NEG_INFINITY;
    for i in (0..output_data.len()).step_by(sample_step) {
        let v = output_data[i];
        if v.is_finite() {
            if v < sample_min {
                sample_min = v;
            }
            if v > sample_max {
                sample_max = v;
            }
        }
    }
    let needs_sigmoid = sample_min < -0.05 || sample_max > 1.05;
    let log_index = OUTPUT_LOG_COUNTER.fetch_add(1, Ordering::Relaxed);
    if log_index < 2 || log_index % 120 == 0 {
        println!(
            "[BackgroundSegmentation] IS-Net 输出: {:?}, 范围 [{:.4},{:.4}], {}",
            shape_dims,
            sample_min,
            sample_max,
            if needs_sigmoid { "logits" } else { "概率" }
        );
    }

    let mut probabilities = vec![0.0f32; spatial];
    let mut p_min = f32::INFINITY;
    let mut p_max = f32::NEG_INFINITY;
    for i in 0..spatial {
        if i < output_data.len() {
            let raw = output_data[i];
            let prob = if needs_sigmoid {
                1.0 / (1.0 + (-raw).exp())
            } else {
                raw
            };
            probabilities[i] = prob;
            if prob < p_min {
                p_min = prob;
            }
            if prob > p_max {
                p_max = prob;
            }
        }
    }

    let mut mask = vec![0u8; spatial];
    let range = p_max - p_min;
    if range > f32::EPSILON {
        for i in 0..spatial {
            mask[i] = (((probabilities[i] - p_min) / range) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    let img = image::GrayImage::from_raw(output_w as u32, output_h as u32, mask)
        .ok_or("创建掩码图像失败")?;
    let resized = if orig_width as usize != output_w || orig_height as usize != output_h {
        image::imageops::resize(
            &img,
            orig_width,
            orig_height,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    Ok(resized.into_raw())
}

// ==================== 连通域辅助函数（替代颜色直方图 ReID） ====================

#[derive(Debug, Clone, Copy)]
struct PersonBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    area: i32,
}

/// 从灰度软 mask 中提取人物候选 bbox（连通域分析）。
/// 这里仅用阈值 >60 做候选区域聚类，不影响输出 mask 的软 alpha 值。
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

    let mut visited = vec![false; w * h];
    let min_area = ((w * h) as f32 * 0.002) as usize;
    let mut boxes: Vec<PersonBox> = Vec::new();
    let dirs: [(i32, i32); 8] = [
        (-1, -1), (0, -1), (1, -1),
        (-1, 0),           (1, 0),
        (-1, 1),  (0, 1),  (1, 1),
    ];

    for sy in 0..h {
        for sx in 0..w {
            let idx = sy * w + sx;
            if visited[idx] || mask[idx] <= 60 {
                continue;
            }
            let mut stack = vec![(sx, sy)];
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

    boxes.sort_by(|a, b| b.area.cmp(&a.area));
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
