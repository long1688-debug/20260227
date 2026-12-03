/**
 * Whisper 模型下载管理器
 *
 * 功能：
 * - 管理多种模型的下载
 * - 显示下载进度
 * - 本地缓存管理
 * - 模型切换
 */

import { ref, reactive } from 'vue'
import { invoke } from '@tauri-apps/api/core'
// Tauri v2: 使用动态导入以兼容不同版本的 API
let getCurrentWindow: () => any = () => ({ listen: () => Promise.resolve(() => () => { }) })

// 动态初始化 getCurrentWindow
async function initGetCurrentWindow() {
  if (getCurrentWindow().listen) return // 已初始化

  try {
    // 尝试从 @tauri-apps/api/window 导入
    const windowModule = await import('@tauri-apps/api/window')
    if (windowModule.getCurrentWindow) {
      getCurrentWindow = windowModule.getCurrentWindow
      return
    }
  } catch (e) { console.warn('[WhisperModel] window 模块初始化降级:', e) }

  try {
    // 尝试从 @tauri-apps/api/webviewWindow 导入
    const webviewWindowModule = await import('@tauri-apps/api/webviewWindow')
    getCurrentWindow = webviewWindowModule.getCurrentWindow ||
      (webviewWindowModule.WebviewWindow?.getCurrent as any) ||
      (() => ({ listen: () => Promise.resolve(() => () => { }) }))
  } catch {
    getCurrentWindow = () => ({ listen: () => Promise.resolve(() => () => { }) })
  }
}

// 确保初始化
initGetCurrentWindow().catch((e) => console.warn('[WhisperModel] 获取窗口失败:', e))

// ==================== 类型定义 ====================

export interface WhisperModel {
  id: string
  name: string
  description: string
  size: string
  sizeMB?: number
  downloadUrl?: string
  localPath?: string
  downloaded: boolean
  downloading: boolean
  progress: number
  error?: string
}

export interface DownloadProgress {
  modelId: string
  progress: number
  speed: string
  eta: string
  status: 'downloading' | 'completed' | 'error'
}

// ==================== 可用模型列表 ====================

export const AVAILABLE_MODELS: WhisperModel[] = [
  {
    id: 'tiny',
    name: 'Tiny',
    description: '最快，精度一般（75M），适合低配机器',
    size: '75 MB',
    downloaded: false,
    downloading: false,
    progress: 0
  },
  {
    id: 'base',
    name: 'Base',
    description: '速度快，精度尚可（142M）',
    size: '142 MB',
    downloaded: false,
    downloading: false,
    progress: 0
  },
  {
    id: 'small',
    name: 'Small',
    description: '推荐，中文识别均衡（466M）',
    size: '466 MB',
    downloaded: false,
    downloading: false,
    progress: 0
  },
  {
    id: 'medium',
    name: 'Medium',
    description: '精度最高，速度较慢（1.5G）',
    size: '1.5 GB',
    downloaded: false,
    downloading: false,
    progress: 0
  }
]

// ==================== 状态管理 ====================

const models = reactive<WhisperModel[]>([...AVAILABLE_MODELS])
const currentModel = ref<string>('small')
const isInitializing = ref(false)

// 从 localStorage 加载模型状态
function loadModelState() {
  try {
    const saved = localStorage.getItem('whisper-models')
    if (saved) {
      const parsed = JSON.parse(saved)
      parsed.forEach((model: any) => {
        const existing = models.find(m => m.id === model.id)
        if (existing) {
          existing.downloaded = model.downloaded
          existing.localPath = model.localPath
        }
      })
    }

    const savedCurrent = localStorage.getItem('whisper-current-model')
    if (savedCurrent) {
      currentModel.value = savedCurrent
    }
  } catch (error) {
    console.error('[ModelManager] 加载模型状态失败:', error)
  }
}

// 保存模型状态到 localStorage
function saveModelState() {
  try {
    const state = models.map(m => ({
      id: m.id,
      downloaded: m.downloaded,
      localPath: m.localPath
    }))
    localStorage.setItem('whisper-models', JSON.stringify(state))
    localStorage.setItem('whisper-current-model', currentModel.value)
  } catch (error) {
    console.error('[ModelManager] 保存模型状态失败:', error)
  }
}

// ==================== 核心功能 ====================

/**
 * 初始化模型管理器
 */
export async function initModelManager() {
  loadModelState()
  await checkModelsStatus()
}

/**
 * 检查所有模型的下载状态
 */
async function checkModelsStatus() {
  try {
    // 一次性获取后端支持的全部模型及本地可用状态
    const list = await invoke<any[]>('list_whisper_models')
    if (Array.isArray(list)) {
      for (const item of list) {
        const model = models.find(m => m.id === item.id)
        if (!model) continue
        model.downloaded = !!item.available
        if (item.path) model.localPath = item.path
        if (typeof item.sizeBytes === 'number' && item.sizeBytes > 0) {
          model.sizeMB = item.sizeBytes / (1024 * 1024)
          model.size = formatSize(model.sizeMB)
        }
      }
    }

    saveModelState()
  } catch (error) {
    console.warn('[ModelManager] 检查模型状态失败:', error)
  }
}

function formatSize(sizeMB: number) {
  if (sizeMB >= 1024) {
    return `${(sizeMB / 1024).toFixed(1)} GB`
  }
  return `${Math.round(sizeMB)} MB`
}

/**
 * 下载指定模型
 */
export async function downloadModel(modelId: string, onProgress?: (progress: DownloadProgress) => void) {
  const model = models.find(m => m.id === modelId)
  if (!model) {
    throw new Error(`模型 ${modelId} 不存在`)
  }

  if (model.downloaded) {
    console.log('[ModelManager] 模型已下载:', modelId)
    return
  }

  if (model.downloading) {
    console.log('[ModelManager] 模型正在下载中:', modelId)
    return
  }

  model.downloading = true
  model.progress = 0
  model.error = undefined

  try {
    console.log('[ModelManager] 开始检查/准备模型:', modelId)

    // 后端为离线模式：模型已预装则立即返回 completed，否则报错提示预装路径
    const result = await invoke<any>('download_whisper_model', { modelId })

    model.downloaded = true
    model.progress = 100
    model.localPath = result?.path || model.localPath

    saveModelState()

    console.log('[ModelManager] 模型已就绪:', modelId)

    if (onProgress) {
      onProgress({
        modelId,
        progress: 100,
        speed: '0 MB/s',
        eta: '0s',
        status: 'completed'
      })
    }
  } catch (error) {
    model.error = error instanceof Error ? error.message : String(error)

    console.error('[ModelManager] 模型准备失败:', modelId, error)

    if (onProgress) {
      onProgress({
        modelId,
        progress: model.progress,
        speed: '0 MB/s',
        eta: '-',
        status: 'error'
      })
    }

    throw error
  } finally {
    model.downloading = false
  }
}

/**
 * 删除已下载的模型
 */
export async function deleteModel(modelId: string) {
  const model = models.find(m => m.id === modelId)
  if (!model) {
    throw new Error(`模型 ${modelId} 不存在`)
  }

  if (!model.downloaded) {
    console.log('[ModelManager] 模型未下载:', modelId)
    return
  }

  try {
    console.log('[ModelManager] 删除模型:', modelId)

    // 🎯 调用 Rust 后端删除模型文件
    await invoke('delete_whisper_model', { modelId })

    model.downloaded = false
    model.localPath = undefined
    model.progress = 0

    // 如果删除的是当前模型，切换到 base
    if (currentModel.value === modelId) {
      currentModel.value = 'small'
    }

    saveModelState()

    console.log('[ModelManager] 模型删除成功:', modelId)
  } catch (error) {
    console.error('[ModelManager] 模型删除失败:', modelId, error)
    throw error
  }
}

/**
 * 切换当前使用的模型
 */
export async function switchModel(modelId: string) {
  const model = models.find(m => m.id === modelId)
  if (!model) {
    throw new Error(`模型 ${modelId} 不存在`)
  }

  if (!model.downloaded) {
    throw new Error(`模型 ${modelId} 未下载，请先下载`)
  }

  try {
    console.log('[ModelManager] 切换模型:', modelId)

    // 重新初始化 Whisper 使用新模型
    const config: any = {
      model_type: modelId,
      language: 'zh',
      translate: false,
      sample_rate: 16000
    }
    // 如果有本地路径，传递给后端
    if (model.localPath) {
      config.model_path = model.localPath
    }
    await invoke('init_whisper', { config })

    currentModel.value = modelId
    saveModelState()

    console.log('[ModelManager] 模型切换成功:', modelId)
  } catch (error) {
    console.error('[ModelManager] 模型切换失败:', modelId, error)
    throw error
  }
}

/**
 * 获取所有模型列表
 */
export function getModels() {
  return models
}

/**
 * 获取当前模型
 */
export function getCurrentModel() {
  return models.find(m => m.id === currentModel.value)
}
/**
 * 解析可用的识别模型
 * 优先当前选中模型；若该模型未下载，则按精度回退到已下载的模型；
 * 全部未下载时回退到 fallback，避免调用方因模型缺失而直接失败
 */
export function resolveModelType(fallback: string = 'small'): string {
  const current = models.find(m => m.id === currentModel.value)
  if (current?.downloaded) { return current.id }

  const downloaded = models.filter(m => m.downloaded)
  if (downloaded.length > 0) {
    const order = ['medium', 'small', 'base', 'tiny']
    for (const id of order) {
      if (downloaded.some(m => m.id === id)) { return id }
    }
    return downloaded[0].id
  }
  return fallback
}

/**
 * 获取存储空间使用情况
 */
export function getStorageUsage() {
  const downloadedModels = models.filter(m => m.downloaded)
  const totalSize = downloadedModels.reduce((sum, m) => {
    const sizeMap: Record<string, number> = {
      'tiny': 75,
      'base': 142,
      'small': 466,
      'medium': 1536,
      'large': 3094
    }
    return sum + (m.sizeMB || sizeMap[m.id] || 0)
  }, 0)

  return {
    count: downloadedModels.length,
    totalSizeMB: Math.round(totalSize),
    totalSizeGB: (totalSize / 1024).toFixed(2)
  }
}

// 初始化时加载状态
loadModelState()
