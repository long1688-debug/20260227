/**
 * AI 人像分割 - Tauri 原生后端推理版
 * 替代前端 onnxruntime-web WASM 推理，使用 Rust + DirectML GPU 加速
 * 解决画布卡顿问题
 */

import { invoke } from '@tauri-apps/api/core'

let isModelLoading = false
let isModelReady = false
let segmentFrameCount = 0
let lastMaskCache = null

// GPU并发信号量管理
let semaphoreQueue = []
let isProcessingSemaphore = false

/**
 * 获取GPU信号量
 */
async function acquireGPUSemaphore() {
  return new Promise(async (resolve, reject) => {
    semaphoreQueue.push({ resolve, reject })

    if (!isProcessingSemaphore) {
      processSemaphoreQueue()
    }
  })
}

/**
 * 处理信号量队列
 */
async function processSemaphoreQueue() {
  if (isProcessingSemaphore || semaphoreQueue.length === 0) {
    return
  }

  isProcessingSemaphore = true

  while (semaphoreQueue.length > 0) {
    const item = semaphoreQueue[0]

    try {
      await invoke('acquire_gpu_semaphore')
      item.resolve()
      semaphoreQueue.shift()

      // 延迟处理下一个请求，避免瞬时请求过多
      await new Promise(resolve => setTimeout(resolve, 100))
    } catch (e) {
      item.reject(e)
      semaphoreQueue.shift()
    }
  }

  isProcessingSemaphore = false
}

/**
 * 释放GPU信号量
 */
async function releaseGPUSemaphore() {
  try {
    await invoke('release_gpu_semaphore')
  } catch (e) {
    console.warn('释放GPU信号量失败:', e.message)
  }
}

/**
 * 初始化人像分割模型（Rust 后端 + DirectML）
 */
export async function initSegmentationModel() {
  if (isModelReady) {
    console.log('[BackgroundSegmentationNative] 模型已就绪')
    return { success: true, message: '模型已加载' }
  }

  if (isModelLoading) {
    return { success: true, message: '正在加载中...' }
  }

  try {
    isModelLoading = true
    console.log('[BackgroundSegmentationNative] 正在初始化 Rust + DirectML 模型...')

    const result = await invoke('init_segmentation_model')
    console.log('[BackgroundSegmentationNative]', result)

    isModelReady = true
    return { success: true, message: result }
  } catch (error) {
    console.error('[BackgroundSegmentationNative] 模型初始化失败:', error)
    return { success: false, message: error }
  } finally {
    isModelLoading = false
  }
}

/**
 * 检查模型是否已加载
 */
export async function isSegmentationReady() {
  try {
    return await invoke('is_segmentation_ready')
  } catch {
    return false
  }
}

/**
 * 释放模型（释放 GPU 内存）
 */
export async function releaseSegmentationModel() {
  try {
    await invoke('release_segmentation_model')
    isModelReady = false
    console.log('[BackgroundSegmentationNative] 模型已释放')
  } catch (error) {
    console.error('[BackgroundSegmentationNative] 释放模型失败:', error)
  }
}

/**
 * 对图像进行人像分割
 * @param {ImageData} imageData - 输入图像 (RGBA)
 * @returns {ImageData|null} - 分割掩码（白色=人物，透明=背景）
 */
export async function segmentPerson(imageData) {
  if (!isModelReady) {
    // 自动初始化
    const initResult = await initSegmentationModel()
    if (!initResult.success) {
      console.error('[BackgroundSegmentationNative] 自动初始化失败')
      return null
    }
  }

  try {
    // 获取GPU信号量
    await acquireGPUSemaphore()

    const startTime = performance.now()
    const { width: origWidth, height: origHeight, data } = imageData

    // 前端降采样到512x512（GPU硬件加速）
    const downscaledData = await downscaleImage(imageData, 512, 512)
    const { width, height, data: downscaledPixels } = downscaledData

    // 直传原始 RGBA 字节给 Rust（零拷贝：直接传递Uint8ClampedArray）
    const result = await invoke('segment_image', {
      imageData: downscaledPixels,
      width,
      height,
      originalWidth: origWidth,
      originalHeight: origHeight,
    })

    const endTime = performance.now()
    console.log(`[BackgroundSegmentationNative] 推理耗时: ${result.inference_time_ms.toFixed(1)}ms (Rust端) / ${(endTime - startTime).toFixed(1)}ms (总)`)
    console.log(`[BackgroundSegmentationNative] 执行提供者: ${result.execution_provider}`)

    // 将原始灰度 mask 转换为 RGBA ImageData（兼容调用方）
    const rawMask = result.mask_data  // 数组或 Uint8Array，长度 = width * height
    const maskWidth = result.mask_width || width
    const maskHeight = result.mask_height || height

    // 前端GPU硬件加速放大到原始尺寸
    const maskImageData = upscaleMask(rawMask, maskWidth, maskHeight, origWidth, origHeight)

    // 缓存 mask 用于跳帧
    lastMaskCache = maskImageData

    // 诊断日志：仅前3帧
    if (segmentFrameCount < 3) {
      let nonTransparentPixels = 0
      for (let i = 0; i < width * height; i++) {
        if (rawMask[i] > 0) nonTransparentPixels++
      }
      console.log(`[BackgroundSegmentationNative] 帧#${segmentFrameCount}: 画布=${width}x${height}, mask=${maskWidth}x${maskHeight}, 非透明像素=${nonTransparentPixels}/${width * height}`)
    }
    segmentFrameCount++

    return maskImageData
  } catch (error) {
    console.error('[BackgroundSegmentationNative] 分割失败:', error)
    // 失败时返回缓存的 mask（如果有）
    return lastMaskCache
  } finally {
    // 释放GPU信号量
    setTimeout(() => {
      releaseGPUSemaphore()
    }, 100)
  }
}

/**
 * 前端GPU硬件加速降采样
 * @param {ImageData} imageData - 原始图像数据
 * @param {number} targetWidth - 目标宽度
 * @param {number} targetHeight - 目标高度
 * @returns {Promise<ImageData>} 降采样后的图像数据
 */
async function downscaleImage(imageData, targetWidth, targetHeight) {
  const canvas = document.createElement('canvas')
  canvas.width = targetWidth
  canvas.height = targetHeight
  const ctx = canvas.getContext('2d')

  // 修复：等待createImageBitmap异步完成
  const imageBitmap = await createImageBitmap(imageData)

  // 使用GPU硬件加速缩放
  ctx.drawImage(
    imageBitmap,
    0, 0, imageData.width, imageData.height,
    0, 0, targetWidth, targetHeight
  )

  // 释放ImageBitmap资源
  imageBitmap.close()

  return ctx.getImageData(0, 0, targetWidth, targetHeight)
}

/**
 * 前端GPU硬件加速放大Mask
 * @param {Uint8Array|number[]} maskData - 原始灰度Mask数据
 * @param {number} maskWidth - Mask原始宽度
 * @param {number} maskHeight - Mask原始高度
 * @param {number} targetWidth - 目标宽度
 * @param {number} targetHeight - 目标高度
 * @returns {ImageData} 放大后的Mask图像数据
 */
function upscaleMask(maskData, maskWidth, maskHeight, targetWidth, targetHeight) {
  const maskCanvas = document.createElement('canvas')
  maskCanvas.width = maskWidth
  maskCanvas.height = maskHeight
  const maskCtx = maskCanvas.getContext('2d')

  // 创建原始尺寸的Mask图像
  const maskImageData = maskCtx.createImageData(maskWidth, maskHeight)
  for (let i = 0; i < maskWidth * maskHeight; i++) {
    const v = maskData[i]
    const idx = i * 4
    maskImageData.data[idx] = v
    maskImageData.data[idx + 1] = v
    maskImageData.data[idx + 2] = v
    maskImageData.data[idx + 3] = v
  }
  maskCtx.putImageData(maskImageData, 0, 0)

  // GPU硬件加速放大到目标尺寸
  const targetCanvas = document.createElement('canvas')
  targetCanvas.width = targetWidth
  targetCanvas.height = targetHeight
  const targetCtx = targetCanvas.getContext('2d')

  // 使用双线性插值优化放大质量
  targetCtx.imageSmoothingEnabled = true
  targetCtx.imageSmoothingQuality = 'high'
  targetCtx.drawImage(
    maskCanvas,
    0, 0, maskWidth, maskHeight,
    0, 0, targetWidth, targetHeight
  )

  return targetCtx.getImageData(0, 0, targetWidth, targetHeight)
}

/**
 * 对视频帧进行背景移除
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {HTMLCanvasElement} targetCanvas - 目标画布
 * @returns {boolean}
 */
export async function applyBackgroundRemoval(videoElement, targetCanvas) {
  try {
    if (!videoElement || !targetCanvas || videoElement.readyState < 2) {
      return false
    }

    const ctx = targetCanvas.getContext('2d')
    targetCanvas.width = videoElement.videoWidth || videoElement.clientWidth || 640
    targetCanvas.height = videoElement.videoHeight || videoElement.clientHeight || 480

    ctx.drawImage(videoElement, 0, 0, targetCanvas.width, targetCanvas.height)
    const imageData = ctx.getImageData(0, 0, targetCanvas.width, targetCanvas.height)

    const maskImageData = await segmentPerson(imageData)
    if (!maskImageData) {
      return false
    }

    // 用掩码生成抠像结果
    const outputData = ctx.createImageData(targetCanvas.width, targetCanvas.height)
    for (let i = 0; i < imageData.data.length; i += 4) {
      const maskAlpha = maskImageData.data[i + 3]
      outputData.data[i] = imageData.data[i]         // R
      outputData.data[i + 1] = imageData.data[i + 1] // G
      outputData.data[i + 2] = imageData.data[i + 2] // B
      outputData.data[i + 3] = maskAlpha              // A
    }

    ctx.putImageData(outputData, 0, 0)
    return true
  } catch (error) {
    console.error('[BackgroundSegmentationNative] 背景移除失败:', error)
    return false
  }
}

/**
 * 创建实时抠像视频流
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {Object} options - 配置选项
 * @returns {Object} - { start, stop, getStream, canvas }
 */
export function createSegmentedStream(videoElement, options = {}) {
  // 修复：定义 skipFrames 变量，默认值为2
  const { fps = 15, onProgress, onError, skipFrames = 2 } = options

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isInferring = false
  let frameCount = 0
  let cachedWidth = 0
  let cachedHeight = 0
  let cachedOutputData = null
  let skipCounter = 0

  const start = async () => {
    if (isRunning) return
    isRunning = true

    console.log('[BackgroundSegmentationNative] 开始实时抠像 (Rust GPU 后端)')

    // 初始化模型
    await initSegmentationModel()

    const processFrame = async () => {
      if (!isRunning) return

      // 视频未就绪时跳过
      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      const vw = videoElement.videoWidth || videoElement.clientWidth || 640
      const vh = videoElement.videoHeight || videoElement.clientHeight || 480

      // 尺寸变化时重新分配缓冲区
      if (vw !== cachedWidth || vh !== cachedHeight) {
        canvas.width = vw
        canvas.height = vh
        cachedWidth = vw
        cachedHeight = vh
        cachedOutputData = ctx.createImageData(vw, vh)
      }

      try {
        ctx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
      } catch (e) {
        console.warn('[BackgroundSegmentationNative] drawImage 失败，视频元素可能已隐藏:', e)
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      let rawFrameData = null
      let srcData = null

      // 只获取一次图像数据
      if (skipCounter % (skipFrames + 1) === 0 && !isInferring) {
        rawFrameData = ctx.getImageData(0, 0, cachedWidth, cachedHeight)
        srcData = rawFrameData // 复用已获取的数据
      } else if (lastMaskCache) {
        srcData = ctx.getImageData(0, 0, cachedWidth, cachedHeight)
      }

      if (lastMaskCache && srcData) {
        const maskW = lastMaskCache.width
        const maskH = lastMaskCache.height
        const src32 = new Uint32Array(srcData.data.buffer)
        const mask32 = new Uint32Array(lastMaskCache.data.buffer)
        const dst32 = new Uint32Array(cachedOutputData.data.buffer)

        const threshold = 60

        // mask 尺寸与 canvas 相同时，直接逐像素处理
        if (maskW === cachedWidth && maskH === cachedHeight) {
          const pixelCount = cachedWidth * cachedHeight
          for (let i = 0; i < pixelCount; i++) {
            const alpha = mask32[i] >>> 24
            if (alpha > threshold) {
              const adjustedAlpha = Math.min(255, Math.max(threshold, alpha))
              dst32[i] = (adjustedAlpha << 24) | (src32[i] & 0x00FFFFFF)
            } else {
              dst32[i] = 0
            }
          }
        } else {
          // mask 尺寸不同时，进行双线性插值采样
          const scaleX = maskW / cachedWidth
          const scaleY = maskH / cachedHeight
          for (let y = 0; y < cachedHeight; y++) {
            for (let x = 0; x < cachedWidth; x++) {
              const srcIdx = y * cachedWidth + x
              const maskX = Math.floor(x * scaleX)
              const maskY = Math.floor(y * scaleY)
              const maskIdx = maskY * maskW + maskX
              const alpha = mask32[maskIdx] >>> 24
              if (alpha > threshold) {
                const adjustedAlpha = Math.min(255, Math.max(threshold, alpha))
                dst32[srcIdx] = (adjustedAlpha << 24) | (src32[srcIdx] & 0x00FFFFFF)
              } else {
                dst32[srcIdx] = 0
              }
            }
          }
        }

        ctx.putImageData(cachedOutputData, 0, 0)
      }

      if (rawFrameData && !isInferring) {
        isInferring = true

        segmentPerson(rawFrameData)
          .then(() => {
            if (onProgress) onProgress()
          })
          .catch((error) => {
            console.error('[BackgroundSegmentationNative] 推理失败:', error)
            if (onError) onError(error)
          })
          .finally(() => {
            isInferring = false
          })
      }
      skipCounter++
      frameCount++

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
    console.log('[BackgroundSegmentationNative] 停止实时抠像')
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

// ==================== 绿幕抠像实现 ====================
// 直接从Web版本导入绿幕抠像实现
export { applyChromakey, createChromakeyStream } from './backgroundSegmentation.js'

// ==================== 内部辅助函数 ====================

/**
 * 兼容性：判断是否在 Tauri 环境中
 */
export function isTauriEnvironment() {
  return typeof window !== 'undefined' && window.__TAURI_INTERNALS__
}

/**
 * 获取分割器状态
 */
export function getSegmenterStatus() {
  if (isModelReady) return 'ready'
  if (isModelLoading) return 'loading'
  return 'not_loaded'
}

/**
 * 获取活跃的执行提供者
 */
export async function getActiveEP() {
  try {
    return await invoke('get_segmentation_ep')
  } catch {
    return 'CPU'
  }
}
