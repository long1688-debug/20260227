//! GPU 类型自动检测模块
//! 使用 DXGI 枚举 Adapter，通过 Vendor ID + DedicatedVideoMemory 区分集成显卡/独立显卡。
//! 启动时检测一次，结果缓存到全局状态，供 ONNX EP 选择、视频编码器选择、GPU 并发数调整等消费。
//!
//! 厂商 Vendor ID：
//!   0x10DE = NVIDIA
//!   0x8086 = Intel
//!   0x1002 = AMD
//!
//! 集显/独显判断：
//!   DedicatedVideoMemory > 0  → 独立显卡（有独立显存）
//!   DedicatedVideoMemory == 0 → 集成显卡（共享系统内存）

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// GPU 大类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuType {
    /// NVIDIA 独立显卡（NVENC + CUDA 可用）
    NvidiaDiscrete,
    /// Intel 集成显卡（QuickSync + DirectML 可用）
    IntelIntegrated,
    /// AMD 独立显卡（AMF + DirectML 可用）
    AmdDiscrete,
    /// 未知 / 无法检测，消费方应走保守回退路径
    Unknown,
}

impl GpuType {
    /// 转为前端可读字符串
    pub fn as_str(&self) -> &'static str {
        match self {
            GpuType::NvidiaDiscrete => "nvidia_discrete",
            GpuType::IntelIntegrated => "intel_integrated",
            GpuType::AmdDiscrete => "amd_discrete",
            GpuType::Unknown => "unknown",
        }
    }

    /// 推荐的 ONNX Runtime 执行提供者名称（用于日志/前端选择）
    /// NVIDIA → cuda 优先；Intel/AMD → directml；未知 → cpu
    pub fn recommended_onnx_ep(&self) -> &'static str {
        match self {
            GpuType::NvidiaDiscrete => "cuda",
            GpuType::IntelIntegrated => "directml",
            GpuType::AmdDiscrete => "directml",
            GpuType::Unknown => "cpu",
        }
    }

    /// 推荐的 GStreamer H.264 编码器元素名
    pub fn recommended_gst_encoder(&self) -> &'static str {
        match self {
            GpuType::NvidiaDiscrete => "nvh264enc",
            GpuType::IntelIntegrated => "mfh264enc",
            GpuType::AmdDiscrete => "d3d12h264enc",
            GpuType::Unknown => "x264enc",
        }
    }

    /// 推荐的 ZLMediaKit video_encoder 配置值
    pub fn recommended_zlm_encoder(&self) -> &'static str {
        match self {
            GpuType::NvidiaDiscrete => "h264_nvenc",
            GpuType::IntelIntegrated => "h264_qsv",
            GpuType::AmdDiscrete => "h264_amf",
            GpuType::Unknown => "h264",
        }
    }

    /// 推荐的 GPU 并发推理数（用于 GpuSemaphoreState）
    /// NVIDIA 独显可并行多路；Intel 集显资源有限，保守为 1；未知走 1
    pub fn recommended_gpu_concurrency(&self) -> usize {
        match self {
            GpuType::NvidiaDiscrete => 4,
            GpuType::AmdDiscrete => 3,
            GpuType::IntelIntegrated => 1,
            GpuType::Unknown => 1,
        }
    }

    /// 是否为独立显卡（有独立显存）
    pub fn is_discrete(&self) -> bool {
        matches!(self, GpuType::NvidiaDiscrete | GpuType::AmdDiscrete)
    }
}

/// 完整 GPU 信息（一次检测，全局缓存）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    pub gpu_type: GpuType,
    pub vendor_id: u32,
    pub device_id: u32,
    /// 独立显存（MB），集显为 0
    pub dedicated_video_memory_mb: u64,
    /// Adapter 友好名称，如 "NVIDIA GeForce RTX 4060" / "Intel(R) UHD Graphics 630"
    pub adapter_name: String,
    /// 笔记本双 GPU（同时检测到独显 + 集显）
    pub is_dual_gpu: bool,
    /// DXGI `EnumAdapters1` 枚举序号 —— 即 ONNX Runtime DirectML EP 的 `device_id`。
    ///
    /// DirectML 不指定 device_id 时默认取序号 0，而多显卡机器上序号 0 往往是核显
    /// （实测同一模型：核显 909ms/帧，独显 83ms/帧），所以必须显式指定。
    /// 取值规则见 `detect_gpu_dxgi`：专用显存最大的适配器，软件适配器(WARP)自动排除。
    #[serde(default)]
    pub dxgi_adapter_index: u32,
}

impl Default for GpuInfo {
    fn default() -> Self {
        Self {
            gpu_type: GpuType::Unknown,
            vendor_id: 0,
            device_id: 0,
            dedicated_video_memory_mb: 0,
            adapter_name: "Unknown".to_string(),
            is_dual_gpu: false,
            dxgi_adapter_index: 0,
        }
    }
}

/// 全局缓存状态（启动时写入一次，后续只读）
pub struct GpuInfoCache {
    inner: Mutex<Option<GpuInfo>>,
}

impl GpuInfoCache {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// 写入检测结果（仅启动时调用一次）
    pub fn set(&self, info: GpuInfo) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(info);
        }
    }

    /// 读取缓存结果（未检测时返回 Unknown）
    pub fn get(&self) -> GpuInfo {
        if let Ok(guard) = self.inner.lock() {
            if let Some(info) = guard.as_ref() {
                return info.clone();
            }
        }
        GpuInfo::default()
    }
}

impl Default for GpuInfoCache {
    fn default() -> Self {
        Self::new()
    }
}

/// 检测 GPU 类型（Windows 用 DXGI，其他平台回退 Unknown）
pub fn detect_gpu() -> GpuInfo {
    #[cfg(target_os = "windows")]
    {
        match detect_gpu_dxgi() {
            Ok(info) => {
                println!(
                    "[GpuDetector] 检测完成: type={:?}, vendor=0x{:04X}, vram={}MB, name=\"{}\", dual={}",
                    info.gpu_type, info.vendor_id, info.dedicated_video_memory_mb, info.adapter_name, info.is_dual_gpu
                );
                info
            }
            Err(e) => {
                eprintln!("[GpuDetector] DXGI 检测失败，回退 Unknown: {}", e);
                GpuInfo::default()
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        println!("[GpuDetector] 非 Windows 平台，GPU 检测回退 Unknown");
        GpuInfo::default()
    }
}

/// 直接返回 DirectML EP 应使用的 `device_id`（= DXGI `EnumAdapters1` 序号）。
///
/// 不依赖 Tauri State，调用方没有 `AppHandle`（如 `ai_tracker::load_model`）时用它；
/// DXGI 枚举是微秒级操作，重复调用没有开销。
#[cfg(target_os = "windows")]
pub fn detect_dml_device_id() -> i32 {
    match detect_gpu_dxgi() {
        Ok(info) => info.dxgi_adapter_index as i32,
        Err(_) => 0,
    }
}

/// 非 Windows 平台没有 DirectML，返回 0
#[cfg(not(target_os = "windows"))]
pub fn detect_dml_device_id() -> i32 {
    0
}

/// Windows DXGI 检测实现
#[cfg(target_os = "windows")]
fn detect_gpu_dxgi() -> Result<GpuInfo, String> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_DESC1,
    };

    let factory: IDXGIFactory1 =
        unsafe { CreateDXGIFactory1() }.map_err(|e| format!("CreateDXGIFactory1 失败: {}", e))?;

    let mut adapters: Vec<(u32, u32, u64, String)> = Vec::new();
    let mut index = 0u32;
    loop {
        let adapter: IDXGIAdapter1 = match unsafe { factory.EnumAdapters1(index) } {
            Ok(a) => a,
            Err(_) => break,
        };

        let mut desc = DXGI_ADAPTER_DESC1::default();
        unsafe { adapter.GetDesc1(&mut desc) }.map_err(|e| format!("GetDesc1 失败: {}", e))?;

        let name = widestring_to_string(&desc.Description);
        adapters.push((
            desc.VendorId,
            desc.DeviceId,
            desc.DedicatedVideoMemory as u64,
            name,
        ));
        index += 1;
    }

    if adapters.is_empty() {
        return Err("未枚举到任何 DXGI Adapter".to_string());
    }

    const VENDOR_NVIDIA: u32 = 0x10DE;
    const VENDOR_INTEL: u32 = 0x8086;
    const VENDOR_AMD: u32 = 0x1002;
    const VENDOR_MICROSOFT: u32 = 0x1414;

    let mut nvidia_discrete: Option<&(u32, u32, u64, String)> = None;
    let mut amd_discrete: Option<&(u32, u32, u64, String)> = None;
    let mut intel_integrated: Option<&(u32, u32, u64, String)> = None;

    for adapter in &adapters {
        let (vendor, _device, dedicated_mem, _name) = (adapter.0, adapter.1, adapter.2, &adapter.3);
        match vendor {
            VENDOR_NVIDIA if dedicated_mem > 0 => {
                if nvidia_discrete.is_none() {
                    nvidia_discrete = Some(adapter);
                }
            }
            VENDOR_AMD if dedicated_mem > 0 => {
                if amd_discrete.is_none() {
                    amd_discrete = Some(adapter);
                }
            }
            VENDOR_INTEL => {
                if intel_integrated.is_none() {
                    intel_integrated = Some(adapter);
                }
            }
            _ => {}
        }
    }

    let is_dual_gpu = nvidia_discrete.is_some() && intel_integrated.is_some()
        || amd_discrete.is_some() && intel_integrated.is_some();

    let (gpu_type, vendor_id, device_id, dedicated_mem, name) = if let Some(a) = nvidia_discrete {
        (GpuType::NvidiaDiscrete, a.0, a.1, a.2, a.3.clone())
    } else if let Some(a) = amd_discrete {
        (GpuType::AmdDiscrete, a.0, a.1, a.2, a.3.clone())
    } else if let Some(a) = intel_integrated {
        (GpuType::IntelIntegrated, a.0, a.1, a.2, a.3.clone())
    } else {
        let a = &adapters[0];
        (GpuType::Unknown, a.0, a.1, a.2, a.3.clone())
    };

    // DirectML 的 device_id 就是这里的 DXGI 枚举序号（EnumAdapters1 顺序）。
    // 不能默认用 0：多显卡机器上序号 0 往往是核显，实测同一模型核显 909ms/帧、独显 83ms/帧。
    // 规则：取「专用显存最大」的适配器；微软的软件适配器(Microsoft Basic Render / WARP)
    // 专用显存为 0 且 vendor=0x1414，在有真实显卡时会自然落选，避免选到 DirectML 创建不了的 WARP。
    let mut dxgi_adapter_index = 0usize;
    let mut best_score = (0u64, false);
    for (i, adapter) in adapters.iter().enumerate() {
        let score = (adapter.2, adapter.0 != VENDOR_MICROSOFT);
        if score > best_score {
            best_score = score;
            dxgi_adapter_index = i;
        }
    }
    println!(
        "[GpuDetector] DirectML device_id={} → \"{}\" ({}MB)",
        dxgi_adapter_index,
        adapters[dxgi_adapter_index].3,
        adapters[dxgi_adapter_index].2 / (1024 * 1024)
    );

    Ok(GpuInfo {
        gpu_type,
        vendor_id,
        device_id,
        dedicated_video_memory_mb: dedicated_mem / (1024 * 1024),
        adapter_name: name,
        is_dual_gpu,
        dxgi_adapter_index: dxgi_adapter_index as u32,
    })
}

/// 将 DXGI 的 UTF-16 描述转为 Rust String（遇到首个 NUL 截断）
#[cfg(target_os = "windows")]
fn widestring_to_string(wide: &[u16]) -> String {
    let len = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..len])
}

/// Tauri 命令：查询当前 GPU 信息（结果在启动时已缓存）
#[tauri::command]
pub fn get_gpu_info(cache: tauri::State<'_, GpuInfoCache>) -> Result<GpuInfo, String> {
    Ok(cache.get())
}

/// 从 AppHandle 获取 GPU 类型（供非 command 的普通函数调用）
pub fn get_gpu_type_from_handle(app_handle: &tauri::AppHandle) -> GpuType {
    use tauri::Manager;
    app_handle
        .try_state::<GpuInfoCache>()
        .map(|c| c.get().gpu_type)
        .unwrap_or(GpuType::Unknown)
}

/// ONNX Runtime 执行提供者候选链（Windows）
///
/// 返回按优先级排列的候选列表，每项 = (EP 显示名, 该 EP 的配置)。
/// 调用方应逐项尝试创建 session，**第一个成功者即为实际生效 EP**。
///
/// ⚠️ 重要约束（ORT 1.24 实测）：CUDA 与 DirectML **不能注册到同一个 session**——
///    创建会话时报 `DML EP can only be used with CPU EPs`。因此：
///    - 环境级（`ort::init()`）**不要**注册任何 GPU EP，保持纯 CPU 环境；
///    - 每个 session 在创建时用本链**单独注册一个 EP** 并按序回退（CUDA → DirectML → CPU）。
///
/// NVIDIA 独显：CUDA 优先、DirectML 回退（cuDNN 未配齐时 CUDA 注册失败 → 自动落 DirectML）；
/// Intel/AMD/未知：DirectML（`device_id` 用 gpu_detector 选出的专用显存最大适配器，避免落核显）。
#[cfg(target_os = "windows")]
pub fn onnx_ep_candidates(
    gpu_type: GpuType,
    dml_device_id: i32,
) -> Vec<(
    &'static str,
    Vec<ort::execution_providers::ExecutionProviderDispatch>,
)> {
    use ort::execution_providers::{CUDAExecutionProvider, DirectMLExecutionProvider};

    let dml = || {
        DirectMLExecutionProvider::default()
            .with_device_id(dml_device_id)
            .build()
    };
    match gpu_type {
        GpuType::NvidiaDiscrete => vec![
            ("CUDA", vec![CUDAExecutionProvider::default().build()]),
            ("DirectML", vec![dml()]),
        ],
        _ => vec![("DirectML", vec![dml()])],
    }
}

/// 按候选链逐个尝试创建 ONNX Runtime Session（Windows）
///
/// 对每个候选注册**单个** EP（避免 CUDA+DirectML 混用冲突），并启用 `error_on_failure`：
/// 该 EP 注册失败时立即返回错误，从而驱动回退到下一个候选。
/// 全部 GPU 候选失败时最后以无 EP（纯 CPU）创建会话兜底。
///
/// 返回 `(session, 实际生效 EP 名)`，EP 名为 "CUDA" / "DirectML" / "CPU"。
#[cfg(target_os = "windows")]
pub fn create_onnx_session_with_fallback(
    model_path: impl AsRef<std::path::Path>,
    candidates: &[(
        &'static str,
        Vec<ort::execution_providers::ExecutionProviderDispatch>,
    )],
) -> Result<(ort::session::Session, &'static str), String> {
    use ort::session::builder::GraphOptimizationLevel;
    use ort::session::Session;

    let build_with_eps = |model_path: &std::path::Path,
                          eps: Vec<ort::execution_providers::ExecutionProviderDispatch>|
     -> Result<Session, String> {
        let mut builder =
            Session::builder().map_err(|e| format!("创建 SessionBuilder 失败: {e}"))?;
        builder = builder
            .with_execution_providers(eps)
            .map_err(|e| format!("注册执行提供者失败: {e}"))?;
        builder = builder
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| format!("配置优化级别失败: {e}"))?;
        let model_bytes = std::fs::read(model_path)
            .map_err(|e| format!("读取模型文件失败: {e}"))?;
        builder
            .commit_from_memory(&model_bytes)
            .map_err(|e| format!("加载 ONNX 模型失败: {e}"))
    };

    let mut last_ep_error: Option<String> = None;
    for (ep_name, eps) in candidates {
        // error_on_failure：注册失败立即报错，确保本 EP 真正生效才继续
        let eps_fail_fast: Vec<_> = eps.iter().map(|e| e.clone().error_on_failure()).collect();
        match build_with_eps(model_path.as_ref(), eps_fail_fast) {
            Ok(session) => {
                println!("[Ort] session 创建成功，实际生效 EP = {ep_name}");
                return Ok((session, ep_name));
            }
            Err(e) => {
                println!("[Ort] 尝试 EP {ep_name} 失败: {e}，尝试下一个候选");
                last_ep_error = Some(e);
            }
        }
    }

    // 所有 GPU EP 都失败 → 纯 CPU 兜底（不注册任何 EP）
    println!(
        "[Ort] 所有 GPU EP 均失败（最后错误: {:?}），回退 CPU",
        last_ep_error
    );
    let model_bytes = std::fs::read(model_path.as_ref())
        .map_err(|e| format!("读取模型文件失败(CPU 回退): {e}"))?;
    match Session::builder()
        .map_err(|e| format!("创建 SessionBuilder 失败: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| format!("配置优化级别失败: {e}"))?
        .commit_from_memory(&model_bytes)
        .map_err(|e| format!("加载 ONNX 模型失败(CPU 回退): {e}"))
    {
        Ok(session) => Ok((session, "CPU")),
        Err(e) => Err(format!("全部 EP 与 CPU 回退均失败: {e}")),
    }
}
