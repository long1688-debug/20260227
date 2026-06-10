/**
 * AI 人像分割 - 背景抠像模块（自适应版本）
 *
 * 策略：
 * - Tauri 桌面环境 → 自动切换到 Rust 后端（ort + DirectML GPU 加速）
 * - 浏览器/Web 环境 → 使用前端 onnxruntime-web WASM 推理
 *
 * 这样前端组件无需改动，自动获得最佳性能
 */

// 动态导入原生后端（仅在需要时加载）
let nativeBackend = null

async function getNativeBackend() {
  if (!nativeBackend) {
    nativeBackend = await import('./backgroundSegmentationNative.js')
  }
  return nativeBackend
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
    const native = await getNativeBackend()
    return await native.isSegmentationReady()
  }
  // Web 环境：回退到旧实现
  return _checkModelAvailableWeb()
}

/**
 * 下载/加载模型
 * 在 Tauri 环境中，这会触发 Rust 后端模型初始化
 */
export async function downloadModel(onProgress) {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    const result = await native.initSegmentationModel()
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
    const native = await getNativeBackend()
    return await native.segmentPerson(imageData)
  }
  return _segmentPersonWeb(imageData)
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
    // 异步获取原生后端，但 createSegmentedStream 是同步返回的
    // 所以返回一个包装对象，内部延迟初始化
    return createNativeStreamWrapper(videoElement, options)
  }
  return _createSegmentedStreamWeb(videoElement, options)
}

/**
 * 获取分割器（兼容旧接口）
 */
export async function getSegmenter() {
  if (isTauriEnvironment()) {
    const native = await getNativeBackend()
    await native.initSegmentationModel()
    return { ready: true }
  }
  return _getSegmenterWeb()
}

// ==================== 原生流包装器 ====================

function createNativeStreamWrapper(videoElement, options) {
  const { fps = 15, onProgress, onError } = options
  let nativeController = null
  let isStarted = false

  const fallbackCanvas = document.createElement('canvas')

  return {
    start: async () => {
      if (isStarted) return
      isStarted = true
      const native = await getNativeBackend()
      nativeController = native.createSegmentedStream(videoElement, {
        fps,
        onProgress,
        onError,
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
  }
}

// ==================== Web 环境回退实现 ====================
// 以下代码是原有的 onnxruntime-web 实现，仅在非 Tauri 环境中使用

let session = null
let isLoading = false
let loadPromise = null
let ortModule = null
let segmentFrameCount = 0
let activeEP = null

const MODEL_FILENAME = 'peoplesemsegformer.onnx'
const MEAN = [0.485, 0.456, 0.406]
const STD = [0.229, 0.224, 0.225]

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
  if (session) return 'ready'
  if (isLoading) return 'loading'
  return 'not_loaded'
}

function _isSegmenterAvailableWeb() {
  return session !== null
}

async function _getSegmenterWeb() {
  // 原有的 getSegmenter 实现...
  if (session) return session
  if (isLoading) return loadPromise

  isLoading = true
  loadPromise = (async () => {
    try {
      const ort = await import('onnxruntime-web')
      ortModule = ort
      if (ortModule?.env?.wasm) {
        ortModule.env.wasm.wasmPaths = '/ort/'
      }

      const modelUrl = '/models/' + MODEL_FILENAME
      session = await ort.InferenceSession.create(modelUrl, {
        executionProviders: ['wasm'],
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
    const inputTensor = new ort.Tensor('float32', processed.data, [1, 3, 512, 512])
    const inputName = segSession.inputNames[0]
    const outputName = segSession.outputNames[0]
    const feeds = { [inputName]: inputTensor }

    const results = await segSession.run(feeds)
    const output = results[outputName]

    const maskImageData = postprocessMask(output.data, 512, 512, origWidth, origHeight)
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
    if (!maskImageData) return false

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
  const { fps = 15 } = options
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isProcessing = false

  const start = async () => {
    if (isRunning) return
    isRunning = true
    await _getSegmenterWeb()

    const processFrame = async () => {
      if (!isRunning) return
      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) timerId = setTimeout(processFrame, 1000 / fps)
        return
      }
      if (isProcessing) {
        if (isRunning) timerId = setTimeout(processFrame, 1000 / fps)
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
      if (isRunning) timerId = setTimeout(processFrame, 1000 / fps)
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
function preprocessImage(imageData) {
  const { width, height, data } = imageData
  const targetSize = 512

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
    const r = resizedData.data[i * 4] / 255.0
    const g = resizedData.data[i * 4 + 1] / 255.0
    const b = resizedData.data[i * 4 + 2] / 255.0
    float32Data[i] = (r - MEAN[0]) / STD[0]
    float32Data[pixelCount + i] = (g - MEAN[1]) / STD[1]
    float32Data[2 * pixelCount + i] = (b - MEAN[2]) / STD[2]
  }

  return { data: float32Data, width: targetSize, height: targetSize }
}

function postprocessMask(outputData, maskWidth, maskHeight, origWidth, origHeight) {
  const maskCanvas = document.createElement('canvas')
  maskCanvas.width = maskWidth
  maskCanvas.height = maskHeight
  const maskCtx = maskCanvas.getContext('2d')
  const maskImageData = maskCtx.createImageData(maskWidth, maskHeight)

  for (let i = 0; i < maskWidth * maskHeight; i++) {
    const label = Number(outputData[i])
    if (label === 1) {
      maskImageData.data[i * 4] = 255
      maskImageData.data[i * 4 + 1] = 255
      maskImageData.data[i * 4 + 2] = 255
      maskImageData.data[i * 4 + 3] = 255
    } else {
      maskImageData.data[i * 4] = 0
      maskImageData.data[i * 4 + 1] = 0
      maskImageData.data[i * 4 + 2] = 0
      maskImageData.data[i * 4 + 3] = 0
    }
  }

  maskCtx.putImageData(maskImageData, 0, 0)

  if (origWidth !== maskWidth || origHeight !== maskHeight) {
    const scaledCanvas = document.createElement('canvas')
    scaledCanvas.width = origWidth
    scaledCanvas.height = origHeight
    const scaledCtx = scaledCanvas.getContext('2d')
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

export function applyChromakey(imageData, chromakeyColor, similarity = 0.4, blend = 0.1) {
  const { data, width, height } = imageData
  const outputData = new Uint8ClampedArray(data.length)
  const keyColor = hexToRgb(chromakeyColor)
  const threshold = similarity * 100
  const blendRange = blend * 100

  for (let i = 0; i < data.length; i += 4) {
    const r = data[i]
    const g = data[i + 1]
    const b = data[i + 2]

    const distance = calculateColorDistance(r, g, b, keyColor.r, keyColor.g, keyColor.b)

    let alpha = 255
    if (distance < threshold - blendRange) {
      alpha = 0
    } else if (distance < threshold + blendRange) {
      const range = (threshold + blendRange) - (threshold - blendRange)
      const pos = distance - (threshold - blendRange)
      alpha = Math.round((pos / range) * 255)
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
  const { fps = 15, color = '0x00FF00', similarity = 0.4, blend = 0.1, onProgress, onError } = options

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let cachedWidth = 0
  let cachedHeight = 0

  const start = () => {
    if (isRunning) return
    isRunning = true

    console.log('[Chromakey] 开始绿幕抠像', { color, similarity, blend })

    const processFrame = () => {
      if (!isRunning) return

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
        cachedWidth = vw
        cachedHeight = vh
      }

      try {
        ctx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)

        const imageData = ctx.getImageData(0, 0, cachedWidth, cachedHeight)
        const processedData = applyChromakey(imageData, color, similarity, blend)
        ctx.putImageData(processedData, 0, 0)

        if (onProgress) onProgress()
      } catch (e) {
        console.error('[Chromakey] 帧处理失败:', e)
        if (onError) onError(e)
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
