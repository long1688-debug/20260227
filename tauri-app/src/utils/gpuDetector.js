/**
 * 前端 GPU 检测工具
 * 通过 Tauri 后端 get_gpu_info 命令获取 GPU 类型（DXGI 检测结果）
 * 提供 ONNX Runtime Web 的 ExecutionProvider 选择和 YOLOv8 输入尺寸建议
 */
import { invoke } from '@tauri-apps/api/core'

let cachedGpuInfo = null

/**
 * 获取 GPU 信息（启动时已由 Rust 后端 DXGI 检测并缓存）
 * @returns {Promise<{gpu_type: string, vendor_id: number, dedicated_video_memory_mb: number, adapter_name: string, is_dual_gpu: boolean}>}
 */
export async function getGpuInfo() {
  if (cachedGpuInfo) {return cachedGpuInfo}
  try {
    cachedGpuInfo = await invoke('get_gpu_info')
    console.log('[GpuDetector] GPU 信息:', cachedGpuInfo)
  } catch (e) {
    console.warn('[GpuDetector] 获取 GPU 信息失败，回退 unknown:', e)
    cachedGpuInfo = {
      gpu_type: 'unknown',
      vendor_id: 0,
      dedicated_video_memory_mb: 0,
      adapter_name: 'Unknown',
      is_dual_gpu: false,
    }
  }
  return cachedGpuInfo
}

/**
 * 获取 onnxruntime-web 的 ExecutionProvider 列表
 * 优先 WebGPU（NVIDIA 独显 + Intel 集显均支持 D3D11 后端），回退 WASM
 * @returns {Promise<string[]>}
 */
export async function getOnnxExecutionProviders() {
  const info = await getGpuInfo()
  const hasWebGPU = typeof navigator !== 'undefined' && !!navigator.gpu
  if (hasWebGPU) {
    console.log(`[GpuDetector] 使用 WebGPU EP (GPU: ${info.gpu_type})`)
    return ['webgpu', 'wasm']
  }
  console.log(`[GpuDetector] WebGPU 不可用，回退 WASM (GPU: ${info.gpu_type})`)
  return ['wasm']
}

/**
 * 获取 YOLOv8 推荐输入尺寸
 * NVIDIA 独显：640（标准尺寸，显存充足）
 * Intel 集显：320（降分辨率减负，共享内存）
 * 未知：640（保守用标准尺寸）
 * @returns {Promise<number>}
 */
export async function getYoloInputSize() {
  const info = await getGpuInfo()
  if (info.gpu_type === 'intel_integrated') {
    console.log('[GpuDetector] Intel 集显：YOLOv8 输入降至 320')
    return 320
  }
  return 640
}

/**
 * 是否为独立显卡
 * @returns {Promise<boolean>}
 */
export async function isDiscreteGpu() {
  const info = await getGpuInfo()
  return info.gpu_type === 'nvidia_discrete' || info.gpu_type === 'amd_discrete'
}
