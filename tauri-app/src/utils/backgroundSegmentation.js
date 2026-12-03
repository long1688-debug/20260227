/**
 * AI 人像分割 - 背景抠像模块（自适应版本）
 *
 * 策略：
 * - 商用构建：仅使用 MediaPipe Selfie Segmentation（Apache-2.0），不分发任何
 *   非宽松许可的模型文件（RVM 为 GPL-3.0，IS-Net/BRIA RMBG-1.4 限制商用）
 * - 本地开发：可设置 window.__ALLOW_NATIVE_SEGMENTATION__ = true 后切换到
 *   Rust 原生 RVM 后端做实验，但该路径不随商用包分发
 */

import { getOnnxExecutionProviders } from './gpuDetector'

// ==================== 本地文件路径转 Data URL ====================
// Tauri WebView2 不允许直接加载 file:// 资源，需通过 readFile 转为 data URL

const _pathCache = new Map()

async function localPathToDataURL(path) {
  if (!path) {return null}
  // http/https/data/blob/convert 可直接使用
  if (/^(https?|data|blob|tauri):/.test(path)) {return path}
  // 已是 data URL
  if (path.startsWith('data:')) {return path}

  // 缓存命中
  if (_pathCache.has(path)) {return _pathCache.get(path)}

  try {
    // 去掉 file:/// 前缀
    let filePath = path
    if (filePath.startsWith('file:///')) {
      filePath = decodeURIComponent(filePath.replace('file:///', ''))
    }
    // 视频等大文件用 convertFileSrc (asset 协议)，避免 base64 超字符串长度限制
    const fileExt = filePath.split('.').pop().toLowerCase()
    const largeExt = ['mp4', 'webm', 'mov', 'avi', 'mkv', 'flv', 'wmv', 'm4v']
    if (largeExt.includes(fileExt) && typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
      try {
        const { convertFileSrc } = await import('@tauri-apps/api/core')
        const assetUrl = convertFileSrc(filePath)
        _pathCache.set(path, assetUrl)
        return assetUrl
      } catch (e) {
        console.warn('[BackgroundSegmentation] convertFileSrc 失败，回退 base64:', e)
      }
    }
    const { readFile } = await import('@tauri-apps/plugin-fs')
    const bytes = await readFile(filePath)
    // Uint8Array → base64
    let binary = ''
    const chunkSize = 8192
    for (let i = 0; i < bytes.length; i += chunkSize) {
      const chunk = bytes.subarray(i, Math.min(i + chunkSize, bytes.length))
      binary += String.fromCharCode.apply(null, chunk)
    }
    const base64 = btoa(binary)
    // 根据扩展名推断 MIME
    const ext = filePath.split('.').pop().toLowerCase()
    const mimeMap = { jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', gif: 'image/gif', bmp: 'image/bmp', webp: 'image/webp', mp4: 'video/mp4', webm: 'video/webm' }
    const mime = mimeMap[ext] || 'application/octet-stream'
    const dataURL = `data:${mime};base64,${base64}`
    _pathCache.set(path, dataURL)
    console.log(`[BackgroundSegmentation] 本地文件转 DataURL: ${filePath} (${(bytes.length / 1024).toFixed(0)}KB)`)
    return dataURL
  } catch (e) {
    console.error(`[BackgroundSegmentation] 本地文件转换失败: ${path}`, e)
    return null
  }
}

// ==================== 后端选择 ====================
// 'mediapipe' (默认且商用唯一允许): MediaPipe Selfie Segmentation, Apache-2.0, WebGL, 30-60 FPS
// 'native' (仅本地开发): Rust + ONNX Runtime + RVM(GPL-3.0)，不随商用包分发
const COMMERCIAL_SAFE_MODE = true
let segmentationBackend = 'mediapipe'

function nativeDevelopmentAllowed() {
  return typeof window !== 'undefined' && window.__ALLOW_NATIVE_SEGMENTATION__ === true
}

export function setSegmentationBackend(backend) {
  if (backend === 'native' && COMMERCIAL_SAFE_MODE && !nativeDevelopmentAllowed()) {
    console.warn(
      '[BackgroundSegmentation] 商用构建禁用 native 后端：RVM(GPL-3.0) / IS-Net(限制商用) 不符合闭源分发要求。' +
      '仅供本地开发时设置 window.__ALLOW_NATIVE_SEGMENTATION__ = true'
    )
    return
  }
  if (backend === 'mediapipe' || backend === 'native') {
    segmentationBackend = backend
    console.log(`[BackgroundSegmentation] 后端切换为: ${backend}`)
  } else {
    console.warn(`[BackgroundSegmentation] 未知后端: ${backend}，保持当前: ${segmentationBackend}`)
  }
}

export function getSegmentationBackend() {
  return segmentationBackend
}

// 动态导入原生后端（仅在需要时加载）
let nativeBackend = null
let mediaPipeBackend = null

async function getNativeBackend() {
  if (!nativeBackend) {
    nativeBackend = await import('./backgroundSegmentationNative.js')
  }
  return nativeBackend
}

async function getMediaPipeBackend() {
  if (!mediaPipeBackend) {
    mediaPipeBackend = await import('./backgroundSegmentationMediaPipe.js')
  }
  return mediaPipeBackend
}

function isTauriEnvironment() {
  return typeof window !== 'undefined' && window.__TAURI_INTERNALS__
}

// ==================== 导出 API（保持原有接口不变）====================

/**
 * 初始化人像分割模型
 * 自动检测环境，选择最佳后端
 */
export async function checkModelAvailable() {
  if (isTauriEnvironment()) {
    if (segmentationBackend === 'mediapipe') {
      return true
    }
    const native = await getNativeBackend()
    return await native.isSegmentationReady()
  }
  // Web 环境：回退到旧实现
  return _checkModelAvailableWeb()
}

/**
 * 下载/加载模型
 * 在 Tauri 环境中，这会触发 Rust 后端模型初始化
 * @param {function} onProgress - 进度回调
 * @param {string} modelType - 模型类型: 'auto'（默认，优先 RVM）| 'rvm' | 'isnet'
 */
export async function downloadModel(onProgress, modelType = 'auto') {
  if (isTauriEnvironment()) {
    if (segmentationBackend === 'mediapipe') {
      const mp = await getMediaPipeBackend()
      const result = await mp.initSegmentationModel()
      if (result.success) {
        onProgress?.({ progress: 100, status: 'completed' })
      } else {
        onProgress?.({ progress: 0, status: 'error', error: result.error })
      }
      return result
    }
    const native = await getNativeBackend()
    const result = await native.initSegmentationModel(modelType)
    if (result.success) {
      onProgress?.({ progress: 100, status: 'completed' })
    } else {
      onProgress?.({ progress: 0, status: 'error', error: result.message })
    }
    return result
  }
  // Web 环境：回退到旧实现
  return _downloadModelWeb(onProgress)
}

/**
 * 获取分割器状态
 */
export function getSegmenterStatus() {
  if (isTauriEnvironment()) {
    // 异步初始化，返回近似状态
    getNativeBackend().then(native => {
      // 不阻塞，但确保已加载
    })
    return 'ready'  // 在 Tauri 中总是返回 ready（懒加载）
  }
  return _getSegmenterStatusWeb()
}

/**
 * 分割器是否可用
 */
export function isSegmenterAvailable() {
  if (isTauriEnvironment()) {
    // 在 Tauri 中，模型在 Rust 后端管理，总是可用
    return true
  }
  return _isSegmenterAvailableWeb()
}

/**
 * 获取当前执行提供者
 */
export async function getActiveEP() {
  if (isTauriEnvironment()) {
    if (segmentationBackend === 'mediapipe') {
      return ['webgl', 'mediapipe']
    }
    const native = await getNativeBackend()
    return await native.getActiveEP()
  }
  return ['wasm']
}

/**
 * 对图像进行人像分割（核心 API）
 * 自动路由到 Rust 后端或前端 WASM
 */
export async function segmentPerson(imageData) {
  if (isTauriEnvironment()) {
    if (segmentationBackend === 'mediapipe') {
      const mp = await getMediaPipeBackend()
      return await mp.segmentPerson(imageData)
    }
    const native = await getNativeBackend()
    return await native.segmentPerson(imageData)
  }
  return _segmentPersonWeb(imageData)
}

// ==================== ReID 目标人锁定 / 重识别 API ====================

/**
 * 初始化 ReID 模型（目标人重识别）
 */
export async function initReidModel() {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.initReidModel()
  }
  return { success: false, message: 'Web 环境不支持目标人重识别，请在 Tauri 桌面环境中使用' }
}

/**
 * 下载 ReID 模型（OSNet）
 */
export async function downloadReidModel() {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.downloadReidModel()
  }
  return { success: false, message: 'Web 环境不支持模型下载' }
}

/**
 * 检查 ReID 模型是否已下载
 */
export async function checkReidModel() {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.checkReidModel()
  }
  return false
}

/**
 * 锁定目标人物：以最近帧 (x,y) 处的人物为锁定目标（多维度重识别模板）
 */
export async function lockSegmentationTarget(x, y, frameData) {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.lockSegmentationTarget(x, y, frameData)
  }
  return { success: false, message: 'Web 环境不支持目标人锁定' }
}

/**
 * 目标人物分割（多维度视角信息处理 + 重识别）：仅输出锁定目标的 mask
 */
export async function segmentTargetPerson(imageData) {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.segmentTargetPerson(imageData)
  }
  return _segmentPersonWeb(imageData)
}

/**
 * 解除目标锁定
 */
export async function unlockSegmentationTarget() {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.unlockSegmentationTarget()
  }
  return { success: true }
}

/**
 * 获取目标跟踪状态
 */
export async function getSegmentationTrackingStatus() {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.getSegmentationTrackingStatus()
  }
  return { locked: false, bbox: null, confidence: 0, lost: false, candidateCount: 0, reidReady: false }
}

/**
 * 对视频帧进行背景移除
 */
export async function applyBackgroundRemoval(videoElement, targetCanvas) {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    return await native.applyBackgroundRemoval(videoElement, targetCanvas)
  }
  return _applyBackgroundRemovalWeb(videoElement, targetCanvas)
}

/**
 * 创建实时抠像视频流
 */
export function createSegmentedStream(videoElement, options = {}) {
  if (isTauriEnvironment()) {
    if (segmentationBackend === 'mediapipe') {
      return createMediaPipeStreamWrapper(videoElement, options)
    }
    // 异步获取原生后端，但 createSegmentedStream 是同步返回的
    // 所以返回一个包装对象，内部延迟初始化
    return createNativeStreamWrapper(videoElement, options)
  }
  return _createSegmentedStreamWeb(videoElement, options)
}

/**
 * 获取分割器（兼容旧接口）
 * @param {string} modelType - 模型类型: 'isnet'（默认）或 'mobilenet'
 */
export async function getSegmenter(modelType = 'isnet') {
  if (isTauriEnvironment()) {
    if (segmentationBackend === 'mediapipe') {
      const mp = await getMediaPipeBackend()
      await mp.initSegmentationModel()
      return { ready: true }
    }
    const native = await getNativeBackend()
    await native.initSegmentationModel(modelType)
    return { ready: true }
  }
  return _getSegmenterWeb()
}

// ==================== MediaPipe 流包装器 ====================

function createMediaPipeStreamWrapper(videoElement, options) {
  const { fps = 30, onProgress, onError } = options
  let mpController = null
  let isStarted = false

  const fallbackCanvas = document.createElement('canvas')

  return {
    start: async () => {
      if (isStarted) { return }
      isStarted = true
      const mp = await getMediaPipeBackend()
      mpController = mp.createSegmentedStream(videoElement, {
        fps,
        onProgress,
        onError,
      })
      await mpController.start()
    },
    stop: () => {
      isStarted = false
      if (mpController) {
        mpController.stop()
        mpController = null
      }
    },
    getStream: () => {
      if (mpController) {
        return mpController.getStream()
      }
      return fallbackCanvas.captureStream(fps)
    },
    get canvas() {
      if (mpController) {
        return mpController.canvas
      }
      return fallbackCanvas
    },
  }
}

// ==================== 原生流包装器 ====================

function createNativeStreamWrapper(videoElement, options) {
  const { fps = 15, onProgress, onError, trackTarget = false } = options
  let nativeController = null
  let isStarted = false

  const fallbackCanvas = document.createElement('canvas')

  return {
    start: async () => {
      if (isStarted) { return }
      isStarted = true
      const native = await getNativeBackend()
      nativeController = native.createSegmentedStream(videoElement, {
        fps,
        onProgress,
        onError,
        trackTarget,
      })
      await nativeController.start()
    },
    stop: () => {
      isStarted = false
      if (nativeController) {
        nativeController.stop()
        nativeController = null
      }
    },
    getStream: () => {
      if (nativeController) {
        return nativeController.getStream()
      }
      return fallbackCanvas.captureStream(fps)
    },
    get canvas() {
      if (nativeController) {
        return nativeController.canvas
      }
      return fallbackCanvas
    },
    // ===== ReID 目标跟踪转发 =====
    lockTarget: async (x, y) => {
      if (nativeController?.lockTarget) {
        return nativeController.lockTarget(x, y)
      }
      const native = await getNativeBackend()
      return native.lockSegmentationTarget(x, y)
    },
    unlockTarget: async () => {
      if (nativeController?.unlockTarget) {
        return nativeController.unlockTarget()
      }
      const native = await getNativeBackend()
      return native.unlockSegmentationTarget()
    },
    setTrackTarget: (enabled) => {
      if (nativeController?.setTrackTarget) {
        nativeController.setTrackTarget(enabled)
      }
    },
    getTrackStatus: async () => {
      const native = await getNativeBackend()
      return native.getSegmentationTrackingStatus()
    },
  }
}

// ==================== Web 环境回退实现 ====================
// 以下代码是原有的 onnxruntime-web 实现，仅在非 Tauri 环境中使用

let session = null
let isLoading = false
let loadPromise = null
let ortModule = null
const segmentFrameCount = 0
const activeEP = null

const MODEL_FILENAME = 'isnet_rmbg.onnx'

async function _checkModelAvailableWeb() {
  // 原有的 checkModelAvailable 实现...
  if (import.meta.env.DEV) {
    try {
      const response = await fetch('/models/' + MODEL_FILENAME, { method: 'HEAD' })
      if (response.ok) {
        const contentType = response.headers.get('content-type') || ''
        if (contentType.includes('octet-stream') || contentType.includes('application/onnx')) {
          return true
        }
      }
    } catch { /* fallback */ }
  }
  return false
}

async function _downloadModelWeb(onProgress) {
  // Web 环境不支持下载大模型，直接返回错误
  console.warn('[BackgroundSegmentation] Web 环境不支持模型下载')
  onProgress?.({ progress: 0, status: 'error', error: 'Web 环境不支持模型下载' })
  return { success: false, message: 'Web 环境不支持模型下载，请在 Tauri 桌面环境中使用' }
}

function _getSegmenterStatusWeb() {
  if (session) { return 'ready' }
  if (isLoading) { return 'loading' }
  return 'not_loaded'
}

function _isSegmenterAvailableWeb() {
  return session !== null
}

async function _getSegmenterWeb() {
  // 原有的 getSegmenter 实现...
  if (session) { return session }
  if (isLoading) { return loadPromise }

  isLoading = true
  loadPromise = (async () => {
    try {
      const ort = await import('onnxruntime-web')
      ortModule = ort
      if (ortModule?.env?.wasm) {
        ortModule.env.wasm.wasmPaths = '/ort/'
      }

      const modelUrl = '/models/' + MODEL_FILENAME
      const executionProviders = await getOnnxExecutionProviders()
      session = await ort.InferenceSession.create(modelUrl, {
        executionProviders,
        graphOptimizationLevel: 'all',
      })
      return session
    } catch (error) {
      console.error('[BackgroundSegmentation] 模型加载失败:', error)
      throw error
    } finally {
      isLoading = false
    }
  })()

  return loadPromise
}

async function _segmentPersonWeb(imageData) {
  // 原有的 segmentPerson 实现...
  try {
    const segSession = await _getSegmenterWeb()
    const { width: origWidth, height: origHeight } = imageData

    // 预处理
    const processed = preprocessImage(imageData)

    const ort = ortModule || await import('onnxruntime-web')
    const inputTensor = new ort.Tensor('float32', processed.data, [1, 3, 1024, 1024])
    const inputName = segSession.inputNames[0]
    const outputName = segSession.outputNames[0]
    const feeds = { [inputName]: inputTensor }

    const results = await segSession.run(feeds)
    const output = results[outputName]

    const maskImageData = postprocessMask(output.data, 1024, 1024, origWidth, origHeight)
    return maskImageData
  } catch (error) {
    console.error('[BackgroundSegmentation] 分割失败:', error)
    return null
  }
}

async function _applyBackgroundRemovalWeb(videoElement, targetCanvas) {
  // 原有的 applyBackgroundRemoval 实现...
  try {
    if (!videoElement || !targetCanvas || videoElement.readyState < 2) {
      return false
    }
    const ctx = targetCanvas.getContext('2d')
    targetCanvas.width = videoElement.videoWidth || 640
    targetCanvas.height = videoElement.videoHeight || 480
    ctx.drawImage(videoElement, 0, 0, targetCanvas.width, targetCanvas.height)
    const imageData = ctx.getImageData(0, 0, targetCanvas.width, targetCanvas.height)
    const maskImageData = await _segmentPersonWeb(imageData)
    if (!maskImageData) { return false }

    const outputData = ctx.createImageData(targetCanvas.width, targetCanvas.height)
    for (let i = 0; i < imageData.data.length; i += 4) {
      outputData.data[i] = imageData.data[i]
      outputData.data[i + 1] = imageData.data[i + 1]
      outputData.data[i + 2] = imageData.data[i + 2]
      outputData.data[i + 3] = maskImageData.data[i + 3]
    }
    ctx.putImageData(outputData, 0, 0)
    return true
  } catch (error) {
    console.error('[BackgroundSegmentation] 背景移除失败:', error)
    return false
  }
}

function _createSegmentedStreamWeb(videoElement, options = {}) {
  // 原有的 createSegmentedStream 实现...
  const { fps = 30 } = options
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isProcessing = false

  const start = async () => {
    if (isRunning) { return }
    isRunning = true
    await _getSegmenterWeb()

    const processFrame = async () => {
      if (!isRunning) { return }
      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
        return
      }
      if (isProcessing) {
        if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
        return
      }

      isProcessing = true
      try {
        const vw = videoElement.videoWidth || 640
        const vh = videoElement.videoHeight || 480
        canvas.width = vw
        canvas.height = vh
        ctx.drawImage(videoElement, 0, 0, vw, vh)
        const imageData = ctx.getImageData(0, 0, vw, vh)
        const maskImageData = await _segmentPersonWeb(imageData)
        if (maskImageData) {
          const outputData = ctx.createImageData(vw, vh)
          for (let i = 0; i < vw * vh; i++) {
            const alpha = maskImageData.data[i * 4 + 3]
            outputData.data[i * 4] = imageData.data[i * 4]
            outputData.data[i * 4 + 1] = imageData.data[i * 4 + 1]
            outputData.data[i * 4 + 2] = imageData.data[i * 4 + 2]
            outputData.data[i * 4 + 3] = alpha
          }
          ctx.putImageData(outputData, 0, 0)
        }
      } catch (error) {
        console.error('[BackgroundSegmentation] 帧处理失败:', error)
      } finally {
        isProcessing = false
      }
      if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
    }

    processFrame()
  }

  const stop = () => {
    isRunning = false
    if (timerId) {
      clearTimeout(timerId)
      timerId = null
    }
  }

  return {
    start,
    stop,
    getStream: () => canvas.captureStream(fps),
    canvas,
  }
}

// 原有的辅助函数
// IS-Net 模型预处理：resize 到 1024x1024，RGB [0,1] 归一化（无需 ImageNet mean/std）
function preprocessImage(imageData) {
  const { width, height, data } = imageData
  const targetSize = 1024

  const srcCanvas = document.createElement('canvas')
  srcCanvas.width = width
  srcCanvas.height = height
  const srcCtx = srcCanvas.getContext('2d')
  srcCtx.putImageData(imageData, 0, 0)

  const dstCanvas = document.createElement('canvas')
  dstCanvas.width = targetSize
  dstCanvas.height = targetSize
  const dstCtx = dstCanvas.getContext('2d')
  dstCtx.drawImage(srcCanvas, 0, 0, targetSize, targetSize)

  const resizedData = dstCtx.getImageData(0, 0, targetSize, targetSize)
  const float32Data = new Float32Array(3 * targetSize * targetSize)
  const pixelCount = targetSize * targetSize

  for (let i = 0; i < pixelCount; i++) {
    // IS-Net: 仅 / 255.0 缩放到 [0,1]，不需要 ImageNet 归一化
    float32Data[i] = resizedData.data[i * 4] / 255.0
    float32Data[pixelCount + i] = resizedData.data[i * 4 + 1] / 255.0
    float32Data[2 * pixelCount + i] = resizedData.data[i * 4 + 2] / 255.0
  }

  return { data: float32Data, width: targetSize, height: targetSize }
}

// IS-Net 后处理：sigmoid 概率输出 (0~1)，映射到 0-255 灰度 mask
function postprocessMask(outputData, maskWidth, maskHeight, origWidth, origHeight) {
  const maskCanvas = document.createElement('canvas')
  maskCanvas.width = maskWidth
  maskCanvas.height = maskHeight
  const maskCtx = maskCanvas.getContext('2d')
  const maskImageData = maskCtx.createImageData(maskWidth, maskHeight)

  // IS-Net 输出 float32 sigmoid 概率：0=背景, 1=人物
  // 将概率映射到 0-255 灰度，保留边缘平滑度
  for (let i = 0; i < maskWidth * maskHeight; i++) {
    const prob = outputData[i]
    const v = Math.max(0, Math.min(255, Math.round(prob * 255)))
    maskImageData.data[i * 4] = v
    maskImageData.data[i * 4 + 1] = v
    maskImageData.data[i * 4 + 2] = v
    maskImageData.data[i * 4 + 3] = v
  }

  maskCtx.putImageData(maskImageData, 0, 0)

  if (origWidth !== maskWidth || origHeight !== maskHeight) {
    const scaledCanvas = document.createElement('canvas')
    scaledCanvas.width = origWidth
    scaledCanvas.height = origHeight
    const scaledCtx = scaledCanvas.getContext('2d')
    scaledCtx.imageSmoothingEnabled = true
    scaledCtx.imageSmoothingQuality = 'high'
    scaledCtx.drawImage(maskCanvas, 0, 0, origWidth, origHeight)
    return scaledCtx.getImageData(0, 0, origWidth, origHeight)
  }

  return maskImageData
}

// ==================== 绿幕抠像（颜色键控）实现 ====================

function hexToRgb(hex) {
  if (hex.startsWith('0x')) {
    hex = hex.slice(2)
  } else if (hex.startsWith('#')) {
    hex = hex.slice(1)
  }
  const r = parseInt(hex.slice(0, 2), 16)
  const g = parseInt(hex.slice(2, 4), 16)
  const b = parseInt(hex.slice(4, 6), 16)
  return { r, g, b }
}

function rgbToHsv(r, g, b) {
  r /= 255
  g /= 255
  b /= 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  let h = 0
  let s = 0
  const v = max

  if (max !== min) {
    const d = max - min
    s = d / max
    switch (max) {
      case r: h = ((g - b) / d + (g < b ? 6 : 0)) / 6; break
      case g: h = ((b - r) / d + 2) / 6; break
      case b: h = ((r - g) / d + 4) / 6; break
    }
  }

  return { h: h * 360, s: s * 100, v: v * 100 }
}

function calculateColorDistance(r1, g1, b1, r2, g2, b2) {
  const dr = r1 - r2
  const dg = g1 - g2
  const db = b1 - b2
  return Math.sqrt(dr * dr + dg * dg + db * db)
}

/**
 * 计算 HSV 色彩空间中的颜色距离
 * HSV 空间对色度（hue）的感知更均匀，蓝幕抠像效果更好
 * @returns {number} 0-1 范围的颜色差异度
 */
function calculateHsvDistance(r1, g1, b1, r2, g2, b2) {
  const hsv1 = rgbToHsv(r1, g1, b1)
  const hsv2 = rgbToHsv(r2, g2, b2)

  // 色度差异（环形距离，0-180度）
  let hueDiff = Math.abs(hsv1.h - hsv2.h)
  if (hueDiff > 180) { hueDiff = 360 - hueDiff }
  const hueWeight = 0.7  // 色度权重最高

  // 饱和度差异（0-100）
  const satDiff = Math.abs(hsv1.s - hsv2.s)
  const satWeight = 0.2

  // 明度差异（0-100）
  const valDiff = Math.abs(hsv1.v - hsv2.v)
  const valWeight = 0.1

  // 归一化到 0-1 范围
  const normalizedHue = hueDiff / 180
  const normalizedSat = satDiff / 100
  const normalizedVal = valDiff / 100

  return normalizedHue * hueWeight + normalizedSat * satWeight + normalizedVal * valWeight
}

// ==================== AI抠像 + 虚拟背景（自适应路由）====================

/**
 * 创建带虚拟背景的AI抠像视频流
 * 自动检测环境，选择最佳后端
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {Object} options - 配置选项
 * @param {Object} options.background - 背景配置 { type, src, blurIntensity, color }
 * @returns {Object} - { start, stop, getStream, canvas, setBackground }
 */
export function createSegmentedStreamWithBackground(videoElement, options = {}) {
  if (isTauriEnvironment()) {
    // 返回包装对象，延迟初始化
    let controller = null
    let started = false

    // MediaPipe 后端：转换 bgConfig 格式
    if (segmentationBackend === 'mediapipe') {
      const bg = options.background
      let bgSource = null
      if (bg) {
        if (bg.type === 'image' && bg.src) {
          bgSource = { type: 'image', value: bg.src }
        } else if (bg.type === 'video' && bg.src) {
          bgSource = { type: 'video', value: bg.src }
        } else if (bg.type === 'color') {
          bgSource = { type: 'color', value: bg.color || '#000000' }
        } else if (bg.type === 'blur') {
          // blur 背景用纯色替代（MediaPipe 版不支持 blur），后续可扩展
          bgSource = { type: 'color', value: '#000000' }
        }
      }

      const wrapper = {
        async start() {
const mp = await getMediaPipeBackend()
          // 转换本地文件路径为 Data URL（Tauri WebView2 不允许 file:// 协议）
          if (bgSource && bgSource.value) {
            const converted = await localPathToDataURL(bgSource.value)
            if (converted) {
              bgSource.value = converted
            } else {
              console.warn('[BackgroundSegmentation] 背景图片转换失败')
            }
          }
          controller = mp.createSegmentedStreamWithBackground(videoElement, bgSource, {
            fps: options.fps ?? 30,
            onProgress: options.onProgress,
            onError: options.onError,
          })
          await controller.start()
          started = true
        },
        stop() {
          if (controller) {
            controller.stop()
            controller = null
          }
          started = false
        },
        getStream() {
          return controller?.getStream() || null
        },
        get canvas() {
          return controller?.canvas || null
        },
        async setBackground(config) {
          // MediaPipe 版不支持动态切换背景，需重新创建
          if (controller) {
            controller.stop()
          }
          if (config && config.type !== 'none') {
            let newSource = null
            if (config.type === 'image' && config.src) {
              newSource = { type: 'image', value: config.src }
            } else if (config.type === 'video' && config.src) {
              newSource = { type: 'video', value: config.src }
            } else if (config.type === 'color') {
              newSource = { type: 'color', value: config.color || '#000000' }
            }
            bgSource = newSource
          } else {
            bgSource = null
          }
if (started && bgSource) {
            const mp = await getMediaPipeBackend()
            if (bgSource.value) {
              const converted = await localPathToDataURL(bgSource.value)
              if (converted) {
                bgSource.value = converted
              } else {
                console.warn('[BackgroundSegmentation] 背景图片转换失败')
              }
            }
            controller = mp.createSegmentedStreamWithBackground(videoElement, bgSource, {
              fps: options.fps ?? 30,
              onProgress: options.onProgress,
              onError: options.onError,
            })
            await controller.start()
          }
        },
      }
      return wrapper
    }

    // Native 后端
    const native = getNativeBackend()

    const wrapper = {
      async start() {
        const backend = await native
        controller = backend.createSegmentedStreamWithBackground(videoElement, options)
        await controller.start()
        started = true
      },
      stop() {
        if (controller) {
          controller.stop()
          controller = null
        }
        started = false
      },
      getStream() {
        return controller?.getStream() || null
      },
      get canvas() {
        return controller?.canvas || null
      },
      async setBackground(config) {
        if (controller?.setBackground) {
          await controller.setBackground(config)
        }
      },
      // ===== ReID 目标跟踪转发 =====
      lockTarget: async (x, y) => {
        if (controller?.lockTarget) {
          return controller.lockTarget(x, y)
        }
        const backend = await native
        return backend.lockSegmentationTarget(x, y)
      },
      unlockTarget: async () => {
        if (controller?.unlockTarget) {
          return controller.unlockTarget()
        }
        const backend = await native
        return backend.unlockSegmentationTarget()
      },
      setTrackTarget: (enabled) => {
        if (controller?.setTrackTarget) {
          controller.setTrackTarget(enabled)
        }
      },
      getTrackStatus: async () => {
        const backend = await native
        return backend.getSegmentationTrackingStatus()
      },
    }
    return wrapper
  }

  // Web 环境：暂不支持带背景的抠像流，回退到普通抠像流
  console.warn('[backgroundSegmentation] Web环境暂不支持虚拟背景，回退到普通抠像流')
  return _createSegmentedStreamWeb(videoElement, options)
}

/**
 * 从 <img> 元素创建带虚拟背景的AI抠像流（用于 MJPEG 低延迟模式）
 * Tauri 环境使用 Rust 后端 + Canvas 合成；Web 环境回退到普通抠像流
 * @param {HTMLImageElement} imgElement - 图像元素
 * @param {Object} options - { fps, skipFrames, background, onProgress, onError }
 * @returns {Object} - { start, stop, getStream, canvas, setBackground }
 */
export function createSegmentedStreamFromImgWithBackground(imgElement, options = {}) {
  if (isTauriEnvironment()) {
    // MediaPipe 后端：暂回退到 native（MJPEG + 虚拟背景是次要场景）
    // 后续可扩展 MediaPipe 版以支持 <img> 元素输入
    if (segmentationBackend === 'mediapipe') {
      console.warn('[backgroundSegmentation] MediaPipe 后端暂不支持 MJPEG+虚拟背景，回退到 native')
    }
    const native = getNativeBackend()
    let controller = null

    const wrapper = {
      async start() {
        const backend = await native
        controller = backend.createSegmentedStreamFromImgWithBackground(imgElement, options)
        await controller.start()
      },
      stop() {
        if (controller) {
          controller.stop()
          controller = null
        }
      },
      getStream() {
        return controller?.getStream() || null
      },
      get canvas() {
        return controller?.canvas || null
      },
      async setBackground(config) {
        if (controller?.setBackground) {
          await controller.setBackground(config)
        }
      },
      // ===== ReID 目标跟踪转发 =====
      lockTarget: async (x, y) => {
        if (controller?.lockTarget) {
          return controller.lockTarget(x, y)
        }
        const backend = await native
        return backend.lockSegmentationTarget(x, y)
      },
      unlockTarget: async () => {
        if (controller?.unlockTarget) {
          return controller.unlockTarget()
        }
        const backend = await native
        return backend.unlockSegmentationTarget()
      },
      setTrackTarget: (enabled) => {
        if (controller?.setTrackTarget) {
          controller.setTrackTarget(enabled)
        }
      },
      getTrackStatus: async () => {
        const backend = await native
        return backend.getSegmentationTrackingStatus()
      },
    }
    return wrapper
  }

  // Web 环境：回退到普通抠像流（imgElement 适配）
  console.warn('[backgroundSegmentation] Web环境暂不支持MJPEG模式虚拟背景，回退到普通抠像流')
  return _createSegmentedStreamWeb(imgElement, options)
}

export function applyChromakey(imageData, chromakeyColor, similarity = 0.4, blend = 0.1) {
  const { data, width, height } = imageData
  const outputData = new Uint8ClampedArray(data.length)
  const keyColor = hexToRgb(chromakeyColor)

  // 判断键控颜色是蓝色系还是绿色系，自动选择最优算法
  const keyHsv = rgbToHsv(keyColor.r, keyColor.g, keyColor.b)
  const isBlueKey = keyHsv.h >= 200 && keyHsv.h <= 280 && keyHsv.s > 30

  // RGB 距离阈值
  const threshold = similarity * 100
  const blendRange = blend * 100

  // HSV 距离阈值（仅蓝色键控时使用）
  const hsvThreshold = similarity * 0.6
  const hsvBlendRange = blend * 0.4

  for (let i = 0; i < data.length; i += 4) {
    const r = data[i]
    const g = data[i + 1]
    const b = data[i + 2]

    let alpha = 255

    if (isBlueKey) {
      // 蓝色键控：使用 HSV 距离（对蓝色更敏感）
      const hsvDist = calculateHsvDistance(r, g, b, keyColor.r, keyColor.g, keyColor.b)
      if (hsvDist < hsvThreshold - hsvBlendRange) {
        alpha = 0
      } else if (hsvDist < hsvThreshold + hsvBlendRange) {
        const range = (hsvThreshold + hsvBlendRange) - (hsvThreshold - hsvBlendRange)
        const pos = hsvDist - (hsvThreshold - hsvBlendRange)
        alpha = Math.round((pos / range) * 255)
      }
      // 同时用 RGB 距离做补充：RGB 距离很近的像素也设为透明
      const rgbDist = calculateColorDistance(r, g, b, keyColor.r, keyColor.g, keyColor.b)
      if (rgbDist < threshold * 0.5) {
        alpha = 0
      } else if (rgbDist < threshold && alpha > 0) {
        const t = rgbDist / threshold
        alpha = Math.min(alpha, Math.round(t * 255))
      }
    } else {
      // 绿色键控：使用 RGB 欧氏距离（对绿色效果良好）
      const distance = calculateColorDistance(r, g, b, keyColor.r, keyColor.g, keyColor.b)
      if (distance < threshold - blendRange) {
        alpha = 0
      } else if (distance < threshold + blendRange) {
        const range = (threshold + blendRange) - (threshold - blendRange)
        const pos = distance - (threshold - blendRange)
        alpha = Math.round((pos / range) * 255)
      }
    }

    outputData[i] = r
    outputData[i + 1] = g
    outputData[i + 2] = b
    outputData[i + 3] = alpha
  }

  return new ImageData(outputData, width, height)
}

// 绿幕抠像功能在Tauri环境下的实现
export function createChromakeyStream(videoElement, options = {}) {
  const { fps = 15, color = '0x00FF00', similarity = 0.4, blend = 0.1, backgroundImage: bgImagePath = null, onProgress, onError } = options

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  // 临时画布用于存放抠像结果（透明背景），再叠加到主画布
  const tempCanvas = document.createElement('canvas')
  const tempCtx = tempCanvas.getContext('2d', { willReadFrequently: true })

  // 背景图片加载
  let bgImage = null
  let bgImageLoading = false

  const loadBackgroundImage = async (imagePath) => {
    if (!imagePath) {
      bgImage = null
      return
    }
    bgImageLoading = true
    try {
      // Tauri 环境下使用 convertFileSrc 将本地文件路径转为可加载的 URL
      let imgUrl = imagePath
      if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
        try {
          const { convertFileSrc } = await import('@tauri-apps/api/core')
          imgUrl = convertFileSrc(imagePath)
        } catch {
          // 回退：直接使用路径
        }
      }
      const img = new Image()
      img.crossOrigin = 'anonymous'
      await new Promise((resolve, reject) => {
        img.onload = resolve
        img.onerror = () => reject(new Error(`背景图片加载失败: ${imagePath}`))
        img.src = imgUrl
      })
      bgImage = img
      console.log('[Chromakey] 背景图片已加载:', imagePath)
    } catch (e) {
      console.error('[Chromakey] 背景图片加载失败:', e)
      bgImage = null
      if (onError) { onError(e) }
    } finally {
      bgImageLoading = false
    }
  }

  let timerId = null
  let isRunning = false
  let cachedWidth = 0
  let cachedHeight = 0

  const start = async () => {
    if (isRunning) { return }
    isRunning = true

    // 加载背景图片（如果指定了）
    if (bgImagePath) {
      await loadBackgroundImage(bgImagePath)
    }

    console.log('[Chromakey] 开始绿幕抠像', { color, similarity, blend })

    const processFrame = () => {
      if (!isRunning) { return }

      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      const vw = videoElement.videoWidth || videoElement.clientWidth || 640
      const vh = videoElement.videoHeight || videoElement.clientHeight || 480

      if (vw !== cachedWidth || vh !== cachedHeight) {
        canvas.width = vw
        canvas.height = vh
        tempCanvas.width = vw
        tempCanvas.height = vh
        cachedWidth = vw
        cachedHeight = vh
      }

      try {
        // 1. 先将视频帧绘制到临时画布并执行绿幕抠像（生成透明背景）
        tempCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        const imageData = tempCtx.getImageData(0, 0, cachedWidth, cachedHeight)
        const processedData = applyChromakey(imageData, color, similarity, blend)
        tempCtx.putImageData(processedData, 0, 0)

        // 2. 绘制到主画布：先画背景图（如果有），再叠加抠像结果
        ctx.clearRect(0, 0, cachedWidth, cachedHeight)
        if (bgImage && bgImage.complete && bgImage.naturalWidth > 0) {
          // 绘制背景图片，按 cover 方式填充
          const imgRatio = bgImage.naturalWidth / bgImage.naturalHeight
          const canvasRatio = cachedWidth / cachedHeight
          let drawW = cachedWidth
          let drawH = cachedHeight
          let drawX = 0
          let drawY = 0
          if (imgRatio > canvasRatio) {
            drawH = cachedHeight
            drawW = drawH * imgRatio
            drawX = (cachedWidth - drawW) / 2
          } else {
            drawW = cachedWidth
            drawH = drawW / imgRatio
            drawY = (cachedHeight - drawH) / 2
          }
          ctx.drawImage(bgImage, drawX, drawY, drawW, drawH)
        }
        // 叠加抠像后的人物（透明背景部分会透出底层背景图）
        ctx.drawImage(tempCanvas, 0, 0)

        if (onProgress) { onProgress() }
      } catch (e) {
        console.error('[Chromakey] 帧处理失败:', e)
        if (onError) { onError(e) }
      }

      if (isRunning) {
        timerId = setTimeout(processFrame, 1000 / fps)
      }
    }

    processFrame()
  }

  const stop = () => {
    isRunning = false
    if (timerId) {
      clearTimeout(timerId)
      timerId = null
    }
    console.log('[Chromakey] 停止绿幕抠像')
  }

  const getStream = () => {
    return canvas.captureStream(fps)
  }

  return {
    start,
    stop,
    getStream,
    canvas
  }
}
