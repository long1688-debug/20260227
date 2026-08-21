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

// ==================== ReID 目标跟踪状态（多维度视角信息处理） ====================
let reidReady = false
let trackStatus = {
  locked: false,
  bbox: null,
  confidence: 0,
  lost: false,
  candidateCount: 0,
  reidReady: false,
}

// 模型加载 Promise：用于并发调用复用同一个加载过程，避免重复触发并错误返回成功
let modelLoadPromise = null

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

// 模型文件名映射
const MODEL_FILES = {
  isnet: 'isnet_rmbg.onnx',
  mobilenet: 'mobilenet_seg.onnx',
}

let currentModelName = null

/**
 * 初始化人像分割模型（Rust 后端 + DirectML）
 * @param {string} modelType - 模型类型: 'isnet'（默认）或 'mobilenet'
 */
export async function initSegmentationModel(modelType = 'isnet') {
  const modelFile = MODEL_FILES[modelType] || MODEL_FILES.isnet

  // 如果模型已就绪且是同一个模型，直接返回
  if (isModelReady && currentModelName === modelFile) {
    console.log('[BackgroundSegmentationNative] 模型已就绪:', modelFile)
    return { success: true, message: '模型已加载' }
  }

  // 如果正在加载中，复用同一个加载 Promise，避免并发重复触发并错误返回成功
  if (modelLoadPromise) {
    console.log('[BackgroundSegmentationNative] 模型加载中，等待现有加载过程完成:', modelFile)
    return modelLoadPromise
  }

  // 启动新的加载过程（用 Promise 跟踪，允许并发调用等待同一个结果）
  modelLoadPromise = (async () => {
    // 如果已就绪但是不同模型，需要先释放再重新加载
    if (isModelReady && currentModelName !== modelFile) {
      console.log('[BackgroundSegmentationNative] 切换模型:', currentModelName, '→', modelFile)
      try {
        await invoke('release_segmentation_model')
        isModelReady = false
      } catch (e) {
        console.warn('[BackgroundSegmentationNative] 释放旧模型失败:', e)
      }
    }

    try {
      isModelLoading = true
      console.log('[BackgroundSegmentationNative] 正在初始化 Rust + DirectML 模型:', modelFile)

      let result
      try {
        result = await invoke('init_segmentation_model', { modelName: modelFile })
        console.log('[BackgroundSegmentationNative]', result)
      } catch (loadError) {
        // 本地模型加载失败，尝试下载
        console.log('[BackgroundSegmentationNative] 本地模型未找到，开始下载...')
        try {
          const downloadPath = await invoke('download_segmentation_model')
          console.log('[BackgroundSegmentationNative] 模型下载完成:', downloadPath)
          // 下载完成后重新加载
          result = await invoke('init_segmentation_model', { modelName: modelFile })
        } catch (dlError) {
          throw loadError
        }
      }

      isModelReady = true
      currentModelName = modelFile
      return { success: true, message: result }
    } catch (error) {
      console.error('[BackgroundSegmentationNative] 模型初始化失败:', error)
      return { success: false, message: typeof error === 'string' ? error : (error.message || String(error)) }
    } finally {
      isModelLoading = false
      // 清除 Promise 引用，允许后续重新加载（例如失败后重试）
      modelLoadPromise = null
    }
  })()

  return modelLoadPromise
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
    const diag = segmentFrameCount < 5 // 前5帧打印完整诊断
    const t0 = performance.now()

    // 获取GPU信号量
    const tSem0 = performance.now()
    await acquireGPUSemaphore()
    const tSem1 = performance.now()

    const { width: origWidth, height: origHeight, data } = imageData

    // 检查输入帧有效性
    if (!origWidth || !origHeight || origWidth === 0 || origHeight === 0) {
      console.error('[Diag:segmentPerson] ❌ 输入帧尺寸为0 - 摄像头流可能未真正播放 (videoWidth=0 bug)')
      return null
    }
    // 检查输入像素有效性（前100字节不全为0）
    if (diag) {
      let sum = 0; for (let i = 0; i < Math.min(400, data.length); i++) sum += data[i]
      console.log(`[Diag:segmentPerson] #${segmentFrameCount} 输入帧: ${origWidth}x${origHeight}, 前100像素和=${sum} (${sum === 0 ? '❌全黑=帧抓取失败' : '✅正常'})`)
    }

    // 直接传摄像机原始分辨率给 Rust 端
    // Rust 端 preprocess_image 内部做 letterbox resize 到 1024x1024（保持宽高比）
    const tDs0 = performance.now()
    const width = origWidth
    const height = origHeight
    const downscaledPixels = new Uint8Array(imageData.data)
    const tDs1 = performance.now()

    // 直传原始 RGBA 字节给 Rust
    const tInvoke0 = performance.now()
    const result = await invoke('segment_image', {
      imageData: downscaledPixels,
      width,
      height,
      originalWidth: origWidth,
      originalHeight: origHeight,
    })
    const tInvoke1 = performance.now()

    const totalMs = tInvoke1 - t0
    const rustMs = result.inference_time_ms
    const ipcMs = (tInvoke1 - tInvoke0) - rustMs
    const downscaleMs = tDs1 - tDs0
    const semMs = tSem1 - tSem0

    // ===== 分层耗时诊断（前5帧打印，之后每30帧打印一次）=====
    if (diag || segmentFrameCount % 30 === 0) {
      console.log(
        `[Diag:Timing] #${segmentFrameCount} | 总=${totalMs.toFixed(0)}ms | ` +
        `降采样=${downscaleMs.toFixed(0)}ms | IPC=${ipcMs.toFixed(0)}ms | ` +
        `Rust推理=${rustMs.toFixed(0)}ms | 信号量等待=${semMs.toFixed(0)}ms | ` +
        `EP=${result.execution_provider}`
      )
    }

    // 将原始灰度 mask 转换为 RGBA ImageData
    const rawMask = result.mask_data
    const maskWidth = result.width || origWidth
    const maskHeight = result.height || origHeight

    // ===== Mask 质量诊断（计算统计值，前5帧打印）=====
    let maskSum = 0, maskMin = 255, maskMax = 0, nonZero = 0
    const step = Math.max(1, Math.floor(rawMask.length / 1024))
    for (let i = 0; i < rawMask.length; i += step) {
      const v = rawMask[i]
      maskSum += v
      if (v < maskMin) maskMin = v
      if (v > maskMax) maskMax = v
      if (v > 0) nonZero++
    }
    const sampledCount = Math.ceil(rawMask.length / step)
    const maskMean = maskSum / sampledCount
    const nonZeroRatio = nonZero / sampledCount

    if (diag) {
      let verdict = '✅ 正常'
      if (maskMean < 5) verdict = '⚠️ mask几乎全黑 - 通道取错或没检测到人'
      else if (maskMean > 245) verdict = '⚠️ mask几乎全白 - 取到了背景通道需要反转'
      else if (nonZeroRatio < 0.01) verdict = '⚠️ 人物像素<1% - 画面中无人或预处理有误'
      else if (nonZeroRatio > 0.95) verdict = '⚠️ 人物像素>95% - 全图误判为人物'
      console.log(
        `[Diag:Mask] #${segmentFrameCount} | 画布=${origWidth}x${origHeight} | mask=${maskWidth}x${maskHeight} | ` +
        `均值=${maskMean.toFixed(1)} 范围=[${maskMin},${maskMax}] | ` +
        `非零占比=${(nonZeroRatio * 100).toFixed(1)}% → ${verdict}`
      )
      if (maskWidth !== origWidth || maskHeight !== origHeight) {
        console.warn(`[Diag:Mask] ⚠️ 尺寸不匹配: canvas=${origWidth}x${origHeight} vs mask=${maskWidth}x${maskHeight} - 合成时会走缩放分支`)
      }
    }

    let maskImageData
    if (maskWidth === origWidth && maskHeight === origHeight) {
      maskImageData = createMaskImageData(rawMask, maskWidth, maskHeight)
    } else {
      maskImageData = upscaleMask(rawMask, maskWidth, maskHeight, origWidth, origHeight)
    }

    // 缓存：同时保存 mask 与对应原始帧（保证同步，避免2.8秒推理延迟导致错位）
    // 复制一份 imageData，防止上游 canvas 被复用导致数据失效
    const frameCopy = new ImageData(
      new Uint8ClampedArray(imageData.data),
      imageData.width,
      imageData.height
    )
    lastMaskCache = { mask: maskImageData, frame: frameCopy }

    // ===== 可视化调试：保存第2帧原始+mask组合canvas到全局 window.__segDebug（控制台可查看）=====
    if (segmentFrameCount === 2 && typeof window !== 'undefined') {
      try {
        const debW = Math.min(origWidth, 640)
        const debH = Math.min(origHeight, 360)
        const dbgCanvas = document.createElement('canvas')
        dbgCanvas.width = debW * 2; dbgCanvas.height = debH * 2
        // willReadFrequently: true 避免 getImageData 频繁读回的警告与性能损失
        const dctx = dbgCanvas.getContext('2d', { willReadFrequently: true })
        // ① 左上：原始输入帧
        const tmpCanvas = document.createElement('canvas')
        tmpCanvas.width = origWidth; tmpCanvas.height = origHeight
        const tctx = tmpCanvas.getContext('2d', { willReadFrequently: true })
        tctx.putImageData(imageData, 0, 0)
        dctx.drawImage(tmpCanvas, 0, 0, debW, debH)
        dctx.fillStyle = 'rgba(0,0,0,0.6)'; dctx.fillRect(4, 4, 120, 22); dctx.fillStyle = '#fff'
        dctx.font = '14px sans-serif'; dctx.fillText('①原始输入', 8, 20)
        // ② 右上：Mask
        const maskCanvas = document.createElement('canvas')
        maskCanvas.width = maskImageData.width; maskCanvas.height = maskImageData.height
        const mctx = maskCanvas.getContext('2d', { willReadFrequently: true })
        mctx.putImageData(maskImageData, 0, 0)
        dctx.drawImage(maskCanvas, debW, 0, debW, debH)
        dctx.fillStyle = 'rgba(0,0,0,0.6)'; dctx.fillRect(debW + 4, 4, 100, 22); dctx.fillStyle = '#fff'
        dctx.fillText('②Mask', debW + 8, 20)
        // ③ 左下：Mask 阈值 60 二值化（模拟合成效果）
        dctx.fillStyle = '#000'; dctx.fillRect(0, debH, debW, debH)
        const binImg = dctx.getImageData(0, debH, debW, debH)
        const bin32 = new Uint32Array(binImg.data.buffer)
        const binMask = mctx.getImageData(0, 0, maskImageData.width, maskImageData.height)
        const binMask32 = new Uint32Array(binMask.data.buffer)
        const sx = maskImageData.width / debW, sy = maskImageData.height / debH
        for (let y = 0; y < debH; y++) {
          for (let x = 0; x < debW; x++) {
            const mx = Math.floor(x * sx), my = Math.floor(y * sy)
            const a = (binMask32[my * maskImageData.width + mx] >>> 24) & 0xFF
            if (a > 60) bin32[y * debW + x] = 0xFFFFFFFF // 白=人物
          }
        }
        dctx.putImageData(binImg, 0, debH)
        dctx.fillStyle = 'rgba(0,0,0,0.6)'; dctx.fillRect(4, debH + 4, 160, 22); dctx.fillStyle = '#fff'
        dctx.fillText('③二值化(阈值60)', 8, debH + 20)
        // ④ 右下：合成预览（人物像素用原始帧）
        const comp = dctx.getImageData(debW, debH, debW, debH)
        const comp32 = new Uint32Array(comp.data.buffer)
        const origTmp = tctx.getImageData(0, 0, origWidth, origHeight)
        const orig32 = new Uint32Array(origTmp.data.buffer)
        const osx = origWidth / debW, osy = origHeight / debH
        for (let y = 0; y < debH; y++) {
          for (let x = 0; x < debW; x++) {
            const mx = Math.floor(x * sx), my = Math.floor(y * sy)
            const ox = Math.floor(x * osx), oy = Math.floor(y * osy)
            const alpha = (binMask32[my * maskImageData.width + mx] >>> 24) & 0xFF
            if (alpha > 60) comp32[y * debW + x] = orig32[oy * origWidth + ox] | 0xFF000000
            else comp32[y * debW + x] = 0xFF0000FF // 蓝=背景
          }
        }
        dctx.putImageData(comp, debW, debH)
        dctx.fillStyle = 'rgba(0,0,0,0.6)'; dctx.fillRect(debW + 4, debH + 4, 140, 22); dctx.fillStyle = '#fff'
        dctx.fillText('④合成预览', debW + 8, debH + 20)
        // 分隔线
        dctx.strokeStyle = '#fff'; dctx.lineWidth = 1
        dctx.beginPath(); dctx.moveTo(debW, 0); dctx.lineTo(debW, debH * 2); dctx.stroke()
        dctx.beginPath(); dctx.moveTo(0, debH); dctx.lineTo(debW * 2, debH); dctx.stroke()

        window.__segDebug = {
          canvas: dbgCanvas,
          dataUrl: dbgCanvas.toDataURL('image/png'),
          origWidth, origHeight,
          maskWidth: maskImageData.width, maskHeight: maskImageData.height,
          maskMean, maskMin, maskMax, nonZeroRatio,
        }
        console.log(
          `[Diag:可视化] 调试面板已保存到 window.__segDebug，打开新标签访问下列URL查看：\n` +
          `%c${window.__segDebug.dataUrl.substring(0, 100)}...`,
          'color: blue; text-decoration: underline;'
        )
        console.log('[Diag:可视化] 4象限含义: ①原始 ②Mask灰度 ③二值化 ④合成。②如果是黑→通道错/没人；④如果全蓝→mask阈值不对；④如果蓝到人物身上→推理失败')
      } catch (e) {
        console.warn('[Diag:可视化] 保存调试图失败:', e)
      }
    }

    segmentFrameCount++

    return maskImageData
  } catch (error) {
    console.error('[BackgroundSegmentationNative] 分割失败:', error)
    // 失败时返回缓存的 mask（如果有）
    return lastMaskCache ? lastMaskCache.mask : null
  } finally {
    // 释放GPU信号量
    setTimeout(() => {
      releaseGPUSemaphore()
    }, 100)
  }
}

// ==================== ReID 目标人锁定 / 重识别 API ====================

/**
 * 将后端返回的原始灰度 mask 字节转换为 ImageData（与 segmentPerson 相同的转换逻辑）
 * @param {Array} rawMask - 原始灰度 mask
 * @param {number} maskWidth
 * @param {number} maskHeight
 * @param {number} targetW - 目标宽度（原始帧宽）
 * @param {number} targetH - 目标高度
 * @returns {ImageData}
 */
function maskBytesToImageData(rawMask, maskWidth, maskHeight, targetW, targetH) {
  if (maskWidth === targetW && maskHeight === targetH) {
    return createMaskImageData(rawMask, maskWidth, maskHeight)
  }
  return upscaleMask(rawMask, maskWidth, maskHeight, targetW, targetH)
}

/**
 * 初始化 ReID（OSNet）模型 - 用于目标人锁定与重识别
 */
export async function initReidModel() {
  try {
    const result = await invoke('init_reid_model', {})
    reidReady = true
    trackStatus.reidReady = true
    return { success: true, message: result }
  } catch (error) {
    console.error('[ReID] 模型初始化失败:', error)
    return { success: false, message: typeof error === 'string' ? error : (error.message || String(error)) }
  }
}

/**
 * 检查 ReID 模型是否就绪
 */
export async function isReidReady() {
  try {
    return await invoke('is_reid_ready')
  } catch {
    return false
  }
}

/**
 * 下载 ReID 模型（OSNet）
 */
export async function downloadReidModel() {
  try {
    const path = await invoke('download_reid_model')
    return { success: true, path }
  } catch (error) {
    return { success: false, message: typeof error === 'string' ? error : (error.message || String(error)) }
  }
}

/**
 * 检查 ReID 模型文件是否已下载
 */
export async function checkReidModel() {
  try {
    return await invoke('check_reid_model')
  } catch {
    return false
  }
}

/**
 * 锁定目标人物
 * 基于最近缓存的原始帧，提取点击坐标 (x, y) 处人物的 ReID embedding 作为外观模板
 * @param {number} x - 原始帧像素坐标
 * @param {number} y - 原始帧像素坐标
 * @param {ImageData} frameData - 可选：指定帧（默认用 lastMaskCache.frame）
 * @returns {Promise<Object>} - { success, bbox, candidate_count }
 */
export async function lockSegmentationTarget(x, y, frameData) {
  // ReID 模型不可用时后端会自动降级为空间跟踪，因此不因模型缺失而阻塞锁定
  if (!reidReady) {
    const init = await initReidModel()
    if (!init.success) {
      console.warn('[ReID] 模型未就绪，将以空间跟踪模式锁定目标:', init.message)
    }
  }

  const frame = frameData || (lastMaskCache && lastMaskCache.frame)
  if (!frame) {
    return { success: false, message: '无可用帧数据，请先启动抠像' }
  }

  try {
    const result = await invoke('lock_segmentation_target', {
      imageData: new Uint8Array(frame.data),
      width: frame.width,
      height: frame.height,
      x,
      y,
    })
    trackStatus.locked = true
    trackStatus.bbox = result.bbox
    trackStatus.lost = false
    trackStatus.confidence = 1.0
    console.log('[ReID] 目标已锁定:', result)
    return { success: true, bbox: result.bbox, candidateCount: result.candidate_count }
  } catch (error) {
    console.error('[ReID] 锁定目标失败:', error)
    return { success: false, message: typeof error === 'string' ? error : (error.message || String(error)) }
  }
}

/**
 * 目标人物分割（多维度视角信息处理 + 重识别）
 * 每帧调用 Rust segment_target_person：
 *   分割 → 人物候选 → 隔帧ReID外观匹配/空间IoU跟踪 → 仅输出目标人物mask → 时域EMA平滑 → 丢失延续
 * @param {ImageData} imageData - 输入图像 (RGBA)
 * @returns {Promise<ImageData|null>} - 仅目标人物的掩码
 */
export async function segmentTargetPerson(imageData) {
  if (!isModelReady) {
    const initResult = await initSegmentationModel()
    if (!initResult.success) return null
  }
  if (!reidReady) {
    // 模型缺失时后端会自动降级为空间 IoU 跟踪（target_embedding=None），
    // 因此不阻塞目标分割，继续走 segment_target_person
    const init = await initReidModel()
    if (!init.success) {
      console.warn('[ReID] 模型未就绪，目标跟踪将降级为空间IoU模式:', init.message)
    }
  }

  try {
    await acquireGPUSemaphore()

    const { width: origWidth, height: origHeight, data } = imageData
    if (!origWidth || !origHeight) return null

    const result = await invoke('segment_target_person', {
      imageData: new Uint8Array(data),
      width: origWidth,
      height: origHeight,
      originalWidth: origWidth,
      originalHeight: origHeight,
    })

    const rawMask = result.mask_data
    const maskWidth = result.width || origWidth
    const maskHeight = result.height || origHeight

    const maskImageData = maskBytesToImageData(rawMask, maskWidth, maskHeight, origWidth, origHeight)

    // 缓存：同时保存 mask 与对应原始帧
    const frameCopy = new ImageData(
      new Uint8ClampedArray(imageData.data),
      imageData.width,
      imageData.height
    )
    lastMaskCache = { mask: maskImageData, frame: frameCopy }

    // 更新跟踪状态
    trackStatus = {
      locked: result.locked,
      bbox: result.bbox,
      confidence: result.confidence,
      lost: result.lost,
      candidateCount: result.candidate_count,
      reidReady: true,
    }

    return maskImageData
  } catch (error) {
    console.error('[ReID] 目标分割失败:', error)
    return lastMaskCache ? lastMaskCache.mask : null
  } finally {
    setTimeout(() => {
      releaseGPUSemaphore()
    }, 100)
  }
}

/**
 * 解除目标锁定
 */
export async function unlockSegmentationTarget() {
  try {
    await invoke('unlock_segmentation_target')
    trackStatus = { locked: false, bbox: null, confidence: 0, lost: false, candidateCount: 0, reidReady: reidReady }
    return { success: true }
  } catch (error) {
    return { success: false, message: typeof error === 'string' ? error : (error.message || String(error)) }
  }
}

/**
 * 获取目标跟踪状态（供 UI 轮询显示锁定框/置信度/丢失指示）
 */
export async function getSegmentationTrackingStatus() {
  try {
    const status = await invoke('get_segmentation_tracking_status')
    trackStatus = { ...trackStatus, ...status }
    return trackStatus
  } catch {
    return trackStatus
  }
}

/**
 * 同步获取当前跟踪状态（不经过 IPC，用于渲染循环）
 */
export function getTrackStatusSync() {
  return { ...trackStatus }
}

/**
 * 前端GPU硬件加速降采样（letterbox 方式，保持宽高比）
 * 将任意尺寸的图像缩放到 targetWidth x targetHeight，保持原始宽高比，
 * 多余区域用黑色填充，避免画面变形影响分割精度
 * @param {ImageData} imageData - 原始图像数据
 * @param {number} targetWidth - 目标宽度
 * @param {number} targetHeight - 目标高度
 * @returns {Promise<ImageData>} 降采样后的图像数据
 */
async function downscaleImage(imageData, targetWidth, targetHeight) {
  const canvas = document.createElement('canvas')
  canvas.width = targetWidth
  canvas.height = targetHeight
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  // 先填充黑色背景（letterbox 的黑边）
  ctx.fillStyle = '#000000'
  ctx.fillRect(0, 0, targetWidth, targetHeight)

  const imageBitmap = await createImageBitmap(imageData)

  // 计算保持宽高比的缩放比例
  const scale = Math.min(targetWidth / imageData.width, targetHeight / imageData.height)
  const drawWidth = Math.round(imageData.width * scale)
  const drawHeight = Math.round(imageData.height * scale)
  // 居中放置
  const offsetX = Math.floor((targetWidth - drawWidth) / 2)
  const offsetY = Math.floor((targetHeight - drawHeight) / 2)

  // GPU硬件加速缩放，保持宽高比
  ctx.drawImage(
    imageBitmap,
    0, 0, imageData.width, imageData.height,
    offsetX, offsetY, drawWidth, drawHeight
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
  const maskCtx = maskCanvas.getContext('2d', { willReadFrequently: true })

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
  const targetCtx = targetCanvas.getContext('2d', { willReadFrequently: true })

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
 * 直接从原始灰度 mask 构造 ImageData（无需缩放）
 * @param {Uint8Array|number[]} maskData - 原始灰度Mask数据
 * @param {number} width - 图像宽度
 * @param {number} height - 图像高度
 * @returns {ImageData} RGBA格式的Mask图像数据
 */
function createMaskImageData(maskData, width, height) {
  const imageData = new ImageData(width, height)
  for (let i = 0; i < maskData.length; i++) {
    const v = maskData[i]
    const idx = i * 4
    imageData.data[idx] = v
    imageData.data[idx + 1] = v
    imageData.data[idx + 2] = v
    imageData.data[idx + 3] = v
  }
  return imageData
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

    // targetCanvas 可能是页面可见 canvas，不用 willReadFrequently
    const ctx = targetCanvas.getContext('2d')
    targetCanvas.width = videoElement.videoWidth || videoElement.clientWidth || 640
    targetCanvas.height = videoElement.videoHeight || videoElement.clientHeight || 480

    ctx.drawImage(videoElement, 0, 0, targetCanvas.width, targetCanvas.height)
    // GPU canvas → readCanvas 中转取帧
    const tmpRead = document.createElement('canvas')
    tmpRead.width = targetCanvas.width
    tmpRead.height = targetCanvas.height
    const tmpRctx = tmpRead.getContext('2d', { willReadFrequently: true })
    tmpRctx.drawImage(targetCanvas, 0, 0)
    const imageData = tmpRctx.getImageData(0, 0, targetCanvas.width, targetCanvas.height)

    const maskImageData = await segmentPerson(imageData)
    if (!maskImageData) {
      return false
    }

    // 用掩码生成抠像结果
    const outputData = tmpRctx.createImageData(targetCanvas.width, targetCanvas.height)
    for (let i = 0; i < imageData.data.length; i += 4) {
      const maskAlpha = maskImageData.data[i + 3]
      outputData.data[i] = imageData.data[i]         // R
      outputData.data[i + 1] = imageData.data[i + 1] // G
      outputData.data[i + 2] = imageData.data[i + 2] // B
      outputData.data[i + 3] = maskAlpha              // A
    }

    // 通过离屏 canvas + drawImage 输出（确保 alpha 正确）
    const off = document.createElement('canvas')
    off.width = targetCanvas.width
    off.height = targetCanvas.height
    const offC = off.getContext('2d', { willReadFrequently: true })
    offC.putImageData(outputData, 0, 0)
    ctx.clearRect(0, 0, targetCanvas.width, targetCanvas.height)
    ctx.drawImage(off, 0, 0)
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
  const { fps = 15, onProgress, onError, skipFrames = 2, trackTarget = false } = options

  // 多维度目标跟踪模式：开启后用 segmentTargetPerson 替代 segmentPerson（仅输出目标人物）
  let useTargetTracking = trackTarget

  // 主 canvas：用于显示 + captureStream。不能用 willReadFrequently！
  // WebView2 bug：willReadFrequently=true 的 canvas（CPU 光栅化）在 drawImage 到其他 canvas 时
  // 会丢失 alpha 通道，导致背景完全不透明
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  // 离屏 canvas：仅用于 putImageData 中转，willReadFrequently 加速 CPU 读回
  const offCanvas = document.createElement('canvas')
  const offCtx = offCanvas.getContext('2d', { willReadFrequently: true })

  // 帧取临时 canvas：用于从 ctx（GPU 模式）取 getImageData
  // willReadFrequently 在纯读回 canvas 上使用是安全的
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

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
        offCanvas.width = vw
        offCanvas.height = vh
        readCanvas.width = vw
        readCanvas.height = vh
        cachedWidth = vw
        cachedHeight = vh
        cachedOutputData = offCtx.createImageData(vw, vh)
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

      // 从 GPU 主 canvas 取像素：通过 readCanvas 中转（GPU 模式 canvas 不直接 getImageData）
      const readFrameFromCanvas = () => {
        readCtx.drawImage(canvas, 0, 0, cachedWidth, cachedHeight)
        return readCtx.getImageData(0, 0, cachedWidth, cachedHeight)
      }

      let rawFrameData = null

      // 只在需要推理时才从主canvas取最新帧（用于传给segmentPerson）
      if (skipCounter % (skipFrames + 1) === 0 && !isInferring) {
        rawFrameData = readFrameFromCanvas()
      }

      // === 合成：使用 lastMaskCache.frame（与 mask 同步的原始帧）作为人物像素源 ===
      // 关键修复：推理耗时2.8s，mask返回时已过40帧，若用最新帧的像素会导致人物与mask严重错位
      if (lastMaskCache && lastMaskCache.mask && lastMaskCache.frame) {
        const cachedMask = lastMaskCache.mask
        const cachedFrame = lastMaskCache.frame
        const maskW = cachedMask.width
        const maskH = cachedMask.height
        // 尺寸校验：确保同步帧和mask与当前画布尺寸兼容（不兼容则跳过，等下一帧推理结果）
        if (cachedFrame.width === cachedWidth && cachedFrame.height === cachedHeight) {
          const person32 = new Uint32Array(cachedFrame.data.buffer)  // 与mask同步的人物帧
          const mask32 = new Uint32Array(cachedMask.data.buffer)
          const dst32 = new Uint32Array(cachedOutputData.data.buffer)

          const threshold = 60

          // mask 尺寸与 canvas 相同时，直接逐像素处理
          if (maskW === cachedWidth && maskH === cachedHeight) {
            const pixelCount = cachedWidth * cachedHeight
            for (let i = 0; i < pixelCount; i++) {
              const alpha = mask32[i] >>> 24
              if (alpha > threshold) {
                const adjustedAlpha = Math.min(255, Math.max(threshold, alpha))
                dst32[i] = (adjustedAlpha << 24) | (person32[i] & 0x00FFFFFF)
              } else {
                dst32[i] = 0  // 背景：全透明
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
                  dst32[srcIdx] = (adjustedAlpha << 24) | (person32[srcIdx] & 0x00FFFFFF)
                } else {
                  dst32[srcIdx] = 0
                }
              }
            }
          }

          // 先写入离屏 canvas，再清除主 canvas 后 drawImage（触发 captureStream 帧更新）
          // 必须清除主 canvas：主 canvas 上已有 drawImage(videoElement) 的原始帧，
          // 若不清除，offCanvas 中 alpha=0 的背景区域不会覆盖原始帧，导致背景仍显示原始画面
          offCtx.putImageData(cachedOutputData, 0, 0)
          ctx.clearRect(0, 0, cachedWidth, cachedHeight)
          ctx.drawImage(offCanvas, 0, 0)
        }
      }

      if (rawFrameData && !isInferring) {
        isInferring = true

        const inferFn = (useTargetTracking && getTrackStatusSync().locked) ? segmentTargetPerson : segmentPerson
        inferFn(rawFrameData)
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

  /**
   * 锁定目标人物（需要 target 模式下使用）
   * @param {number} x - 原始帧像素坐标
   * @param {number} y - 原始帧像素坐标
   */
  const lockTarget = async (x, y) => {
    return lockSegmentationTarget(x, y)
  }

  const unlockTarget = async () => {
    return unlockSegmentationTarget()
  }

  const setTrackTarget = (enabled) => {
    useTargetTracking = enabled
  }

  const getTrackStatus = async () => {
    return getSegmentationTrackingStatus()
  }

  return {
    start,
    stop,
    getStream,
    canvas,
    lockTarget,
    unlockTarget,
    setTrackTarget,
    getTrackStatus,
  }
}

// ==================== AI抠像 + 虚拟背景 ====================

/**
 * 创建带虚拟背景的AI抠像视频流
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {Object} options - 配置选项
 * @param {Object} options.background - 背景配置 { type: 'image'|'video'|'blur'|'color'|'none', src, blurIntensity, color }
 * @param {number} [options.fps=15] - 帧率
 * @param {number} [options.skipFrames=2] - 跳帧数
 * @param {Function} [options.onProgress] - 进度回调
 * @param {Function} [options.onError] - 错误回调
 * @returns {Object} - { start, stop, getStream, canvas, setBackground }
 */
export function createSegmentedStreamWithBackground(videoElement, options = {}) {
  const { fps = 15, skipFrames = 2, onProgress, onError, trackTarget = false } = options

  // 多维度目标跟踪模式：开启后用 segmentTargetPerson 替代 segmentPerson（仅输出目标人物）
  let useTargetTracking = trackTarget

  // 主 canvas：用于显示 + captureStream。不能用 willReadFrequently（WebView2 alpha丢失 bug）
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  // 离屏 canvas：仅用于 putImageData 中转，CPU读回
  const offCanvas = document.createElement('canvas')
  const offCtx = offCanvas.getContext('2d', { willReadFrequently: true })

  // 临时画布用于绘制背景（只做读回，安全）
  const bgCanvas = document.createElement('canvas')
  const bgCtx = bgCanvas.getContext('2d', { willReadFrequently: true })

  // 帧取临时 canvas：GPU canvas 读回中转
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isInferring = false
  let frameCount = 0
  let cachedWidth = 0
  let cachedHeight = 0
  let cachedOutputData = null
  let skipCounter = 0

  // 虚拟背景状态
  let bgType = 'none' // 'none' | 'image' | 'video' | 'blur' | 'color'
  let bgImage = null
  let bgVideo = null
  let bgColor = '#000000'
  let blurIntensity = 15
  let blurTempCanvas = null
  let blurTempCtx = null

  /**
   * 设置/切换虚拟背景
   * @param {Object} config - 背景配置
   */
  async function setBackground(config) {
    // 清理旧背景
    if (bgVideo) {
      bgVideo.pause()
      bgVideo.src = ''
      bgVideo = null
    }
    bgImage = null

    bgType = config.type || 'none'

    switch (bgType) {
      case 'image':
        if (config.src) {
          try {
            let imgUrl = config.src
            if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
              try {
                const { convertFileSrc } = await import('@tauri-apps/api/core')
                imgUrl = convertFileSrc(config.src)
              } catch { /* 回退 */ }
            }
            bgImage = await new Promise((resolve, reject) => {
              const img = new Image()
              img.crossOrigin = 'anonymous'
              img.onload = () => resolve(img)
              img.onerror = () => reject(new Error(`背景图片加载失败: ${config.src}`))
              img.src = imgUrl
            })
            console.log('[SegmentedStream+BG] 图片背景已加载')
          } catch (e) {
            console.error('[SegmentedStream+BG] 图片背景加载失败:', e)
            bgType = 'none'
          }
        }
        break

      case 'video':
        if (config.src) {
          try {
            let videoUrl = config.src
            if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
              try {
                const { convertFileSrc } = await import('@tauri-apps/api/core')
                videoUrl = convertFileSrc(config.src)
              } catch { /* 回退 */ }
            }
            bgVideo = await new Promise((resolve, reject) => {
              const video = document.createElement('video')
              video.crossOrigin = 'anonymous'
              video.loop = true
              video.muted = true
              video.playsInline = true
              video.oncanplay = () => {
                video.play().catch(() => { })
                resolve(video)
              }
              video.onerror = () => reject(new Error(`背景视频加载失败: ${config.src}`))
              video.src = videoUrl
              video.load()
            })
            console.log('[SegmentedStream+BG] 视频背景已加载')
          } catch (e) {
            console.error('[SegmentedStream+BG] 视频背景加载失败:', e)
            bgType = 'none'
          }
        }
        break

      case 'blur':
        blurIntensity = config.blurIntensity || 15
        if (!blurTempCanvas) {
          blurTempCanvas = document.createElement('canvas')
          blurTempCtx = blurTempCanvas.getContext('2d', { willReadFrequently: true })
        }
        break

      case 'color':
        bgColor = config.color || '#000000'
        break

      case 'none':
      default:
        break
    }
  }

  // 初始化背景（如果 options 中提供了）
  if (options.background) {
    setBackground(options.background)
  }

  /**
   * 绘制背景到画布
   */
  function drawBackground(targetCtx, w, h, sourceVideo) {
    switch (bgType) {
      case 'image':
        if (bgImage && bgImage.complete && bgImage.naturalWidth > 0) {
          const imgRatio = bgImage.naturalWidth / bgImage.naturalHeight
          const canvasRatio = w / h
          let drawW, drawH, drawX, drawY
          if (imgRatio > canvasRatio) {
            drawH = h; drawW = drawH * imgRatio; drawX = (w - drawW) / 2; drawY = 0
          } else {
            drawW = w; drawH = drawW / imgRatio; drawX = 0; drawY = (h - drawH) / 2
          }
          targetCtx.drawImage(bgImage, drawX, drawY, drawW, drawH)
        }
        break

      case 'video':
        if (bgVideo && bgVideo.readyState >= 2) {
          const videoRatio = bgVideo.videoWidth / bgVideo.videoHeight
          const canvasRatio = w / h
          let drawW, drawH, drawX, drawY
          if (videoRatio > canvasRatio) {
            drawH = h; drawW = drawH * videoRatio; drawX = (w - drawW) / 2; drawY = 0
          } else {
            drawW = w; drawH = drawW / videoRatio; drawX = 0; drawY = (h - drawH) / 2
          }
          targetCtx.drawImage(bgVideo, drawX, drawY, drawW, drawH)
        }
        break

      case 'blur':
        if (sourceVideo && blurTempCanvas) {
          if (blurTempCanvas.width !== w || blurTempCanvas.height !== h) {
            blurTempCanvas.width = w
            blurTempCanvas.height = h
          }
          blurTempCtx.drawImage(sourceVideo, 0, 0, w, h)
          targetCtx.save()
          targetCtx.filter = `blur(${blurIntensity}px)`
          targetCtx.drawImage(blurTempCanvas, 0, 0, w, h)
          targetCtx.restore()
        }
        break

      case 'color':
        targetCtx.fillStyle = bgColor
        targetCtx.fillRect(0, 0, w, h)
        break

      case 'none':
      default:
        // 透明背景 - 不绘制任何东西
        break
    }
  }

  const start = async () => {
    if (isRunning) return
    isRunning = true

    console.log('[SegmentedStream+BG] 开始AI抠像+虚拟背景 (Rust GPU 后端)')

    await initSegmentationModel()

    const processFrame = async () => {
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
        offCanvas.width = vw
        offCanvas.height = vh
        bgCanvas.width = vw
        bgCanvas.height = vh
        readCanvas.width = vw
        readCanvas.height = vh
        cachedWidth = vw
        cachedHeight = vh
        cachedOutputData = offCtx.createImageData(vw, vh)
      }

      try {
        ctx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
      } catch (e) {
        console.warn('[SegmentedStream+BG] drawImage 失败:', e)
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      // GPU canvas → readCanvas 中转再 getImageData
      const readFrameFromCanvas = () => {
        readCtx.drawImage(canvas, 0, 0, cachedWidth, cachedHeight)
        return readCtx.getImageData(0, 0, cachedWidth, cachedHeight)
      }

      let rawFrameData = null

      if (skipCounter % (skipFrames + 1) === 0 && !isInferring) {
        rawFrameData = readFrameFromCanvas()
      }

      // === 合成：人物像素使用 lastMaskCache.frame（与mask同步的帧），背景使用最新画面 ===
      if (lastMaskCache && lastMaskCache.mask && lastMaskCache.frame) {
        const cachedMask = lastMaskCache.mask
        const cachedFrame = lastMaskCache.frame
        const maskW = cachedMask.width
        const maskH = cachedMask.height

        if (cachedFrame.width === cachedWidth && cachedFrame.height === cachedHeight) {
          const person32 = new Uint32Array(cachedFrame.data.buffer)  // 与mask同步的人物像素
          const mask32 = new Uint32Array(cachedMask.data.buffer)
          const dst32 = new Uint32Array(cachedOutputData.data.buffer)

          const threshold = 60

          // 先绘制背景到 bgCanvas（使用最新画面：虚拟背景/视频不延迟，体验更好）
          bgCtx.clearRect(0, 0, cachedWidth, cachedHeight)
          drawBackground(bgCtx, cachedWidth, cachedHeight, videoElement)

          // 获取背景像素数据
          const bgData = bgCtx.getImageData(0, 0, cachedWidth, cachedHeight)
          const bg32 = new Uint32Array(bgData.data.buffer)

          // 合成：人物像素使用同步帧（person32），背景像素使用最新虚拟背景（bg32）
          if (maskW === cachedWidth && maskH === cachedHeight) {
            const pixelCount = cachedWidth * cachedHeight
            for (let i = 0; i < pixelCount; i++) {
              const alpha = mask32[i] >>> 24
              if (alpha > threshold) {
                // 人物区域：使用与 mask 同步的原始帧像素（避免2.8s延迟导致错位）
                const adjustedAlpha = Math.min(255, Math.max(threshold, alpha))
                dst32[i] = (adjustedAlpha << 24) | (person32[i] & 0x00FFFFFF)
              } else {
                // 背景区域：使用最新虚拟背景
                dst32[i] = bg32[i]
              }
            }
          } else {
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
                  dst32[srcIdx] = (adjustedAlpha << 24) | (person32[srcIdx] & 0x00FFFFFF)
                } else {
                  dst32[srcIdx] = bg32[srcIdx]
                }
              }
            }
          }

          // 先写入离屏 canvas，再清除主 canvas 后 drawImage（触发 captureStream 帧更新）
          // 必须清除主 canvas：否则 offCanvas 中 alpha=0 的背景区域不会覆盖原始帧
          offCtx.putImageData(cachedOutputData, 0, 0)
          ctx.clearRect(0, 0, cachedWidth, cachedHeight)
          ctx.drawImage(offCanvas, 0, 0)
        }
      }

      if (rawFrameData && !isInferring) {
        isInferring = true
        const inferFn = (useTargetTracking && getTrackStatusSync().locked) ? segmentTargetPerson : segmentPerson
        inferFn(rawFrameData)
          .then(() => { if (onProgress) onProgress() })
          .catch((error) => {
            console.error('[SegmentedStream+BG] 推理失败:', error)
            if (onError) onError(error)
          })
          .finally(() => { isInferring = false })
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
    // 清理视频背景
    if (bgVideo) {
      bgVideo.pause()
      bgVideo.src = ''
      bgVideo = null
    }
    bgImage = null
    bgType = 'none'
    console.log('[SegmentedStream+BG] 停止AI抠像+虚拟背景')
  }

  const getStream = () => {
    return canvas.captureStream(fps)
  }

  /**
   * 锁定目标人物（需 target 模式）
   */
  const lockTarget = async (x, y) => {
    return lockSegmentationTarget(x, y)
  }

  const unlockTarget = async () => {
    return unlockSegmentationTarget()
  }

  const setTrackTarget = (enabled) => {
    useTargetTracking = enabled
  }

  const getTrackStatus = async () => {
    return getSegmentationTrackingStatus()
  }

  return {
    start,
    stop,
    getStream,
    canvas,
    setBackground,
    lockTarget,
    unlockTarget,
    setTrackTarget,
    getTrackStatus,
    get bgType() { return bgType },
  }
}

/**
 * 从 <img> 元素创建带虚拟背景的AI抠像流（用于 MJPEG 低延迟模式）
 * 与 createSegmentedStreamWithBackground 结构一致，但输入源为 <img> 元素
 * @param {HTMLImageElement} imgElement - 图像元素（MJPEG 流的当前帧）
 * @param {Object} options - { fps, skipFrames, background, onProgress, onError }
 * @returns {Object} - { start, stop, getStream, canvas, setBackground }
 */
export function createSegmentedStreamFromImgWithBackground(imgElement, options = {}) {
  const { fps = 15, skipFrames = 2, onProgress, onError, trackTarget = false } = options

  // 多维度目标跟踪模式：开启后用 segmentTargetPerson 替代 segmentPerson（仅输出目标人物）
  let useTargetTracking = trackTarget

  // 主 canvas：用于显示 + captureStream。不能用 willReadFrequently（WebView2 alpha丢失 bug）
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  // 离屏 canvas：仅用于 putImageData 中转，CPU读回
  const offCanvas = document.createElement('canvas')
  const offCtx = offCanvas.getContext('2d', { willReadFrequently: true })

  // 临时画布用于绘制背景（只做读回，安全）
  const bgCanvas = document.createElement('canvas')
  const bgCtx = bgCanvas.getContext('2d', { willReadFrequently: true })

  // 帧取临时 canvas：GPU canvas 读回中转
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

  let animationId = null
  let isRunning = false
  let isInferring = false
  let frameCount = 0
  let cachedWidth = 0
  let cachedHeight = 0
  let cachedOutputData = null
  let skipCounter = 0
  let lastFrameTime = 0
  const frameInterval = 1000 / fps

  // 虚拟背景状态
  let bgType = 'none' // 'none' | 'image' | 'video' | 'blur' | 'color'
  let bgImage = null
  let bgVideo = null
  let bgColor = '#000000'
  let blurIntensity = 15
  let blurTempCanvas = null
  let blurTempCtx = null

  /**
   * 设置/切换虚拟背景
   * @param {Object} config - 背景配置
   */
  async function setBackground(config) {
    // 清理旧背景
    if (bgVideo) {
      bgVideo.pause()
      bgVideo.src = ''
      bgVideo = null
    }
    bgImage = null

    bgType = config.type || 'none'

    switch (bgType) {
      case 'image':
        if (config.src) {
          try {
            let imgUrl = config.src
            if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
              try {
                const { convertFileSrc } = await import('@tauri-apps/api/core')
                imgUrl = convertFileSrc(config.src)
              } catch { /* 回退 */ }
            }
            bgImage = await new Promise((resolve, reject) => {
              const img = new Image()
              img.crossOrigin = 'anonymous'
              img.onload = () => resolve(img)
              img.onerror = () => reject(new Error(`背景图片加载失败: ${config.src}`))
              img.src = imgUrl
            })
            console.log('[ImgSegmentedStream+BG] 图片背景已加载')
          } catch (e) {
            console.error('[ImgSegmentedStream+BG] 图片背景加载失败:', e)
            bgType = 'none'
          }
        }
        break

      case 'video':
        if (config.src) {
          try {
            let videoUrl = config.src
            if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
              try {
                const { convertFileSrc } = await import('@tauri-apps/api/core')
                videoUrl = convertFileSrc(config.src)
              } catch { /* 回退 */ }
            }
            bgVideo = await new Promise((resolve, reject) => {
              const video = document.createElement('video')
              video.crossOrigin = 'anonymous'
              video.loop = config.loop !== false
              video.muted = true
              video.playsInline = true
              video.oncanplay = () => {
                video.play().catch(() => { })
                resolve(video)
              }
              video.onerror = () => reject(new Error(`背景视频加载失败: ${config.src}`))
              video.src = videoUrl
              video.load()
            })
            console.log('[ImgSegmentedStream+BG] 视频背景已加载')
          } catch (e) {
            console.error('[ImgSegmentedStream+BG] 视频背景加载失败:', e)
            bgType = 'none'
          }
        }
        break

      case 'blur':
        blurIntensity = config.blurIntensity || 15
        if (!blurTempCanvas) {
          blurTempCanvas = document.createElement('canvas')
          blurTempCtx = blurTempCanvas.getContext('2d', { willReadFrequently: true })
        }
        break

      case 'color':
        bgColor = config.color || '#000000'
        break

      case 'none':
      default:
        break
    }
  }

  // 初始化背景（如果 options 中提供了）
  if (options.background) {
    setBackground(options.background)
  }

  /**
   * 绘制背景到画布
   * @param {CanvasRenderingContext2D} targetCtx - 目标上下文
   * @param {number} w - 宽度
   * @param {number} h - 高度
   * @param {HTMLImageElement} sourceImg - 源图像元素（用于 blur 模式）
   */
  function drawBackground(targetCtx, w, h, sourceImg) {
    switch (bgType) {
      case 'image':
        if (bgImage && bgImage.complete && bgImage.naturalWidth > 0) {
          const imgRatio = bgImage.naturalWidth / bgImage.naturalHeight
          const canvasRatio = w / h
          let drawW, drawH, drawX, drawY
          if (imgRatio > canvasRatio) {
            drawH = h; drawW = drawH * imgRatio; drawX = (w - drawW) / 2; drawY = 0
          } else {
            drawW = w; drawH = drawW / imgRatio; drawX = 0; drawY = (h - drawH) / 2
          }
          targetCtx.drawImage(bgImage, drawX, drawY, drawW, drawH)
        }
        break

      case 'video':
        if (bgVideo && bgVideo.readyState >= 2) {
          const videoRatio = bgVideo.videoWidth / bgVideo.videoHeight
          const canvasRatio = w / h
          let drawW, drawH, drawX, drawY
          if (videoRatio > canvasRatio) {
            drawH = h; drawW = drawH * videoRatio; drawX = (w - drawW) / 2; drawY = 0
          } else {
            drawW = w; drawH = drawW / videoRatio; drawX = 0; drawY = (h - drawH) / 2
          }
          targetCtx.drawImage(bgVideo, drawX, drawY, drawW, drawH)
        }
        break

      case 'blur':
        if (sourceImg && sourceImg.complete && sourceImg.naturalWidth > 0 && blurTempCanvas) {
          if (blurTempCanvas.width !== w || blurTempCanvas.height !== h) {
            blurTempCanvas.width = w
            blurTempCanvas.height = h
          }
          blurTempCtx.drawImage(sourceImg, 0, 0, w, h)
          targetCtx.save()
          targetCtx.filter = `blur(${blurIntensity}px)`
          targetCtx.drawImage(blurTempCanvas, 0, 0, w, h)
          targetCtx.restore()
        }
        break

      case 'color':
        targetCtx.fillStyle = bgColor
        targetCtx.fillRect(0, 0, w, h)
        break

      case 'none':
      default:
        // 透明背景 - 不绘制任何东西
        break
    }
  }

  const start = async () => {
    if (isRunning) return
    isRunning = true

    console.log('[ImgSegmentedStream+BG] 开始MJPEG模式AI抠像+虚拟背景 (Rust GPU 后端)')

    await initSegmentationModel()

    const processFrame = async (timestamp) => {
      if (!isRunning) return

      // img 元素就绪检查
      if (!imgElement || !imgElement.complete || imgElement.naturalWidth === 0) {
        if (isRunning) {
          animationId = requestAnimationFrame(processFrame)
        }
        return
      }

      // 帧率节流
      if (timestamp - lastFrameTime < frameInterval) {
        if (isRunning) {
          animationId = requestAnimationFrame(processFrame)
        }
        return
      }
      lastFrameTime = timestamp

      const vw = imgElement.naturalWidth || imgElement.clientWidth || 640
      const vh = imgElement.naturalHeight || imgElement.clientHeight || 480

      if (vw !== cachedWidth || vh !== cachedHeight) {
        canvas.width = vw
        canvas.height = vh
        offCanvas.width = vw
        offCanvas.height = vh
        bgCanvas.width = vw
        bgCanvas.height = vh
        readCanvas.width = vw
        readCanvas.height = vh
        cachedWidth = vw
        cachedHeight = vh
        cachedOutputData = offCtx.createImageData(vw, vh)
      }

      try {
        ctx.drawImage(imgElement, 0, 0, cachedWidth, cachedHeight)
      } catch (e) {
        console.warn('[ImgSegmentedStream+BG] drawImage 失败:', e)
        if (isRunning) {
          animationId = requestAnimationFrame(processFrame)
        }
        return
      }

      // GPU canvas → readCanvas 中转再 getImageData
      const readFrameFromCanvas = () => {
        readCtx.drawImage(canvas, 0, 0, cachedWidth, cachedHeight)
        return readCtx.getImageData(0, 0, cachedWidth, cachedHeight)
      }

      let rawFrameData = null

      if (skipCounter % (skipFrames + 1) === 0 && !isInferring) {
        rawFrameData = readFrameFromCanvas()
      }

      // === 合成：人物像素使用 lastMaskCache.frame（与mask同步的帧），背景使用最新画面 ===
      if (lastMaskCache && lastMaskCache.mask && lastMaskCache.frame) {
        const cachedMask = lastMaskCache.mask
        const cachedFrame = lastMaskCache.frame
        const maskW = cachedMask.width
        const maskH = cachedMask.height

        if (cachedFrame.width === cachedWidth && cachedFrame.height === cachedHeight) {
          const person32 = new Uint32Array(cachedFrame.data.buffer)  // 与mask同步的人物像素
          const mask32 = new Uint32Array(cachedMask.data.buffer)
          const dst32 = new Uint32Array(cachedOutputData.data.buffer)

          const threshold = 60

          // 先绘制背景到 bgCanvas（使用最新画面）
          bgCtx.clearRect(0, 0, cachedWidth, cachedHeight)
          drawBackground(bgCtx, cachedWidth, cachedHeight, imgElement)

          // 获取背景像素数据
          const bgData = bgCtx.getImageData(0, 0, cachedWidth, cachedHeight)
          const bg32 = new Uint32Array(bgData.data.buffer)

          // 合成：人物像素使用同步帧（person32），背景像素使用最新虚拟背景（bg32）
          if (maskW === cachedWidth && maskH === cachedHeight) {
            const pixelCount = cachedWidth * cachedHeight
            for (let i = 0; i < pixelCount; i++) {
              const alpha = mask32[i] >>> 24
              if (alpha > threshold) {
                // 人物区域：使用与 mask 同步的原始帧像素（避免2.8s延迟导致错位）
                const adjustedAlpha = Math.min(255, Math.max(threshold, alpha))
                dst32[i] = (adjustedAlpha << 24) | (person32[i] & 0x00FFFFFF)
              } else {
                // 背景区域：使用最新虚拟背景
                dst32[i] = bg32[i]
              }
            }
          } else {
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
                  dst32[srcIdx] = (adjustedAlpha << 24) | (person32[srcIdx] & 0x00FFFFFF)
                } else {
                  dst32[srcIdx] = bg32[srcIdx]
                }
              }
            }
          }

          // 先写入离屏 canvas，再清除主 canvas 后 drawImage（触发 captureStream 帧更新）
          // 必须清除主 canvas：否则 offCanvas 中 alpha=0 的背景区域不会覆盖原始帧
          offCtx.putImageData(cachedOutputData, 0, 0)
          ctx.clearRect(0, 0, cachedWidth, cachedHeight)
          ctx.drawImage(offCanvas, 0, 0)
        }
      }

      if (rawFrameData && !isInferring) {
        isInferring = true
        const inferFn = (useTargetTracking && getTrackStatusSync().locked) ? segmentTargetPerson : segmentPerson
        inferFn(rawFrameData)
          .then(() => { if (onProgress) onProgress() })
          .catch((error) => {
            console.error('[ImgSegmentedStream+BG] 推理失败:', error)
            if (onError) onError(error)
          })
          .finally(() => { isInferring = false })
      }

      skipCounter++
      frameCount++

      if (isRunning) {
        animationId = requestAnimationFrame(processFrame)
      }
    }

    animationId = requestAnimationFrame(processFrame)
  }

  const stop = () => {
    isRunning = false
    if (animationId) {
      cancelAnimationFrame(animationId)
      animationId = null
    }
    // 清理视频背景
    if (bgVideo) {
      bgVideo.pause()
      bgVideo.src = ''
      bgVideo = null
    }
    bgImage = null
    bgType = 'none'
    console.log('[ImgSegmentedStream+BG] 停止MJPEG模式AI抠像+虚拟背景')
  }

  const getStream = () => {
    return canvas.captureStream(fps)
  }

  /**
   * 锁定目标人物（需 target 模式）
   */
  const lockTarget = async (x, y) => {
    return lockSegmentationTarget(x, y)
  }

  const unlockTarget = async () => {
    return unlockSegmentationTarget()
  }

  const setTrackTarget = (enabled) => {
    useTargetTracking = enabled
  }

  const getTrackStatus = async () => {
    return getSegmentationTrackingStatus()
  }

  return {
    start,
    stop,
    getStream,
    canvas,
    setBackground,
    lockTarget,
    unlockTarget,
    setTrackTarget,
    getTrackStatus,
    get bgType() { return bgType },
  }
}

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
