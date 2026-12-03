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

// ==================== 边缘优化（软掩码直接合成） ====================
// RVM 自带 ConvGRU 时序记忆：前端不再做 EMA 时域平滑，也不做阈值二值化。
// 后端返回的 0~255 软 alpha 直接用于 destination-in 合成，保留发丝/薄纱渐变。
let edgeFeatherRadius = 6  // 边缘羽化半径（px），GPU 高斯模糊
let featherCanvas = null  // 复用的羽化 canvas
let featherCtx = null
let despillCanvas = null  // 去溢色 canvas
let despillCtx = null
let edgeMaskCanvas = null  // 边缘区域遮罩 canvas（仅边缘区域有 alpha）
let edgeMaskCtx = null
let edgeDespillSaturation = 0.3  // 边缘去溢色饱和度（0=完全灰度，1=原色）
const EDGE_DESPILL_INNER_BOUND = 120  // 内边界：alpha<此值视为边缘区域

function setEdgeParams(params) {
  if (!params) {return}
  // temporalSmooth / erodeStrength 已废弃：RVM 的循环状态负责时序稳定，
  // 软掩码不做二值化与腐蚀，保留半透明边缘。
  if (params.featherRadius != null) {edgeFeatherRadius = params.featherRadius}
  if (params.despillStrength != null) {edgeDespillSaturation = 1 - params.despillStrength / 100}
}

// 复用的预缩小 canvas（减少 IPC 传输量）
const INFERENCE_RESIZE = 512  // 长边上限：RVM 官方建议下采样到 256~512，不再放大到 1024
let resizeCanvas = null
let resizeCtx = null
let scaleCanvas = null
let scaleCtx = null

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
const semaphoreQueue = []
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
      // 注意：这里不再人为延迟 100ms。串行排队本身已经限流，
      // 额外的 sleep 会让下一帧推理平白多等 100ms，直接拉低 mask 刷新率。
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

// 模型文件名映射；'auto' 由后端优先选择 RVM，找不到时回退 IS-Net
const MODEL_FILES = {
  rvm: 'rvm_mobilenetv3_fp32.onnx',
  isnet: 'isnet_rmbg.onnx',
  mobilenet: 'mobilenet_seg.onnx',
}

let currentModelName = null

/**
 * 初始化人像分割模型（Rust 后端 + DirectML/CUDA）
 * @param {string} modelType - 'auto'（默认，后端自动选择 RVM）| 'rvm' | 'isnet'
 */
export async function initSegmentationModel(modelType = 'auto') {
  const modelFile = MODEL_FILES[modelType] || null
  const modelKey = modelFile || 'auto'

  // 如果模型已就绪且是同一个模型，直接返回
  if (isModelReady && currentModelName === modelKey) {
    console.log('[BackgroundSegmentationNative] 模型已就绪:', modelKey)
    return { success: true, message: '模型已加载' }
  }

  // 如果正在加载中，复用同一个加载 Promise，避免并发重复触发并错误返回成功
  if (modelLoadPromise) {
    console.log('[BackgroundSegmentationNative] 模型加载中，等待现有加载过程完成:', modelKey)
    return modelLoadPromise
  }

  // auto 模式不传 modelName，由后端按 RVM → IS-Net 顺序自动选择
  const initArgs = modelFile ? { modelName: modelFile } : {}

  // 启动新的加载过程（用 Promise 跟踪，允许并发调用等待同一个结果）
  modelLoadPromise = (async () => {
    // 如果已就绪但是不同模型，需要先释放再重新加载
    if (isModelReady && currentModelName !== modelKey) {
      console.log('[BackgroundSegmentationNative] 切换模型:', currentModelName, '→', modelKey)
      try {
        await invoke('release_segmentation_model')
        isModelReady = false
      } catch (e) {
        console.warn('[BackgroundSegmentationNative] 释放旧模型失败:', e)
      }
    }

    try {
      isModelLoading = true
      console.log('[BackgroundSegmentationNative] 正在初始化模型:', modelKey)

      let result
      try {
        result = await invoke('init_segmentation_model', initArgs)
        console.log('[BackgroundSegmentationNative]', result)
      } catch (loadError) {
        // 本地模型加载失败，尝试下载（当前为离线模式，仅检查预装路径）
        console.log('[BackgroundSegmentationNative] 本地模型未找到，尝试预装检查...')
        try {
          const downloadPath = await invoke('download_segmentation_model')
          console.log('[BackgroundSegmentationNative] 模型下载完成:', downloadPath)
          // 下载完成后重新加载
          result = await invoke('init_segmentation_model', initArgs)
        } catch (dlError) {
          throw loadError
        }
      }

      isModelReady = true
      currentModelName = modelKey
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

// ==================== IPC 载荷编码（base64，降低单帧传输开销） ====================
// Tauri 默认会把 Uint8Array 序列化成 JSON 数字数组：640x360 的 RGBA 帧有 92 万个数字，
// 约 3.5MB 的 JSON 文本，序列化 + 传输 + 反序列化单帧就要 300ms 以上，是抠像卡顿的主要来源之一。
// 改成 base64 字符串后同样的数据只有约 1.2MB，IPC 通常能降到 50ms 以内。
// ipcPayloadFormat: 'b64' | 'array' —— 若后端尚未重编译（仍期望字节数组），自动回退到旧格式。
let ipcPayloadFormat = 'b64'

// 每块 32KB：避免 String.fromCharCode.apply 参数过多爆栈
const BASE64_CHUNK_SIZE = 0x8000

/**
 * 字节序列 → base64 字符串
 * @param {Uint8Array|Uint8ClampedArray} bytes
 * @returns {string}
 */
function bytesToBase64(bytes) {
  let str = ''
  for (let i = 0; i < bytes.length; i += BASE64_CHUNK_SIZE) {
    str += String.fromCharCode.apply(null, bytes.subarray(i, i + BASE64_CHUNK_SIZE))
  }
  return btoa(str)
}

/**
 * base64 字符串 → 字节序列
 * @param {string} b64
 * @returns {Uint8Array}
 */
function base64ToBytes(b64) {
  const bin = atob(b64)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) {out[i] = bin.charCodeAt(i)}
  return out
}

/**
 * 是否为「前后端载荷格式不匹配」类错误（序列化/反序列化失败）
 * @param {*} error
 * @returns {boolean}
 */
function isIpcPayloadFormatError(error) {
  const msg = typeof error === 'string' ? error : (error && error.message) || ''
  return /invalid type|missing expected|expected (?:a )?(?:sequence|string|map|bytes)|invalid value/i.test(msg)
}

/**
 * 统一的分割调用：优先 base64（快），失败时回退 JSON 数字数组（兼容旧后端）
 * @param {string} cmd - tauri 命令名
 * @param {Uint8Array|Uint8ClampedArray} pixels - RGBA 像素
 * @param {Object} dims - { width, height, originalWidth, originalHeight }
 * @returns {Promise<Object>}
 */
async function invokeSegmentation(cmd, pixels, dims) {
  const doInvoke = (imageData) => invoke(cmd, {
    imageData,
    width: dims.width,
    height: dims.height,
    originalWidth: dims.originalWidth,
    originalHeight: dims.originalHeight,
  })

  if (ipcPayloadFormat === 'array') {
    return doInvoke(new Uint8Array(pixels))
  }

  try {
    return await doInvoke(bytesToBase64(pixels))
  } catch (error) {
    if (!isIpcPayloadFormatError(error)) {throw error}
    console.warn('[BackgroundSegmentationNative] base64 载荷被后端拒绝，回退 JSON 数组格式:', error)
    ipcPayloadFormat = 'array'
    return doInvoke(new Uint8Array(pixels))
  }
}

/**
 * 解析分割结果中的 mask 载荷（兼容 base64 字符串与旧版字节数组）
 * @param {*} maskData
 * @returns {Uint8Array|number[]}
 */
function decodeMaskPayload(maskData) {
  return typeof maskData === 'string' ? base64ToBytes(maskData) : maskData
}

/**
 * 对图像进行人像分割
 * @param {ImageData} imageData - 输入图像 (RGBA)
 * @returns {ImageData|null} - 分割掩码（白色=人物，透明=背景）
 */
export async function segmentPerson(imageData, frameForCache = imageData) {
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
      let sum = 0; for (let i = 0; i < Math.min(400, data.length); i++) {sum += data[i]}
      console.log(`[Diag:segmentPerson] #${segmentFrameCount} 输入帧: ${origWidth}x${origHeight}, 前100像素和=${sum} (${sum === 0 ? '❌全黑=帧抓取失败' : '✅正常'})`)
    }

    // 前端预缩小到长边 512 减少 IPC 传输量（原始 1280x720 → 512x288）
    // Rust 端按相同长边直接送 RVM 推理（不再放大到 1024），返回的软掩码按 originalWidth/Height 放大
    let width, height, sendData
    if (origWidth > INFERENCE_RESIZE || origHeight > INFERENCE_RESIZE) {
      if (!resizeCanvas) {
        resizeCanvas = document.createElement('canvas')
        resizeCtx = resizeCanvas.getContext('2d', { willReadFrequently: true })
        scaleCanvas = document.createElement('canvas')
        scaleCtx = scaleCanvas.getContext('2d', { willReadFrequently: true })
      }
      const scale = INFERENCE_RESIZE / Math.max(origWidth, origHeight)
      width = Math.round(origWidth * scale)
      height = Math.round(origHeight * scale)
      resizeCanvas.width = origWidth
      resizeCanvas.height = origHeight
      resizeCtx.putImageData(new ImageData(new Uint8ClampedArray(data), origWidth, origHeight), 0, 0)
      scaleCanvas.width = width
      scaleCanvas.height = height
      scaleCtx.drawImage(resizeCanvas, 0, 0, width, height)
      sendData = scaleCtx.getImageData(0, 0, width, height).data
    } else {
      width = origWidth
      height = origHeight
      sendData = data
    }

    // base64 载荷（避免 Tauri 把 92 万个字节序列化成 JSON 数字数组）
    const tInvoke0 = performance.now()
    const result = await invokeSegmentation('segment_image', sendData, {
      width,
      height,
      originalWidth: origWidth,
      originalHeight: origHeight,
    })
    const tInvoke1 = performance.now()

    const totalMs = tInvoke1 - t0
    const rustMs = result.inference_time_ms
    const ipcMs = (tInvoke1 - tInvoke0) - rustMs
    const semMs = tSem1 - tSem0

    // ===== 分层耗时诊断（前5帧打印，之后每30帧打印一次）=====
    if (diag || segmentFrameCount % 30 === 0) {
      console.log(
        `[Diag:Timing] #${segmentFrameCount} | 总=${totalMs.toFixed(0)}ms | ` +
        `IPC(含编码)=${ipcMs.toFixed(0)}ms | ` +
        `Rust推理=${rustMs.toFixed(0)}ms | 信号量等待=${semMs.toFixed(0)}ms | ` +
        `EP=${result.execution_provider}`
      )
    }

    // 将原始灰度 mask 转换为 RGBA ImageData
    const rawMask = decodeMaskPayload(result.mask_data)
    const maskWidth = result.width || origWidth
    const maskHeight = result.height || origHeight

    // ===== Mask 质量诊断（计算统计值，前5帧打印）=====
    let maskSum = 0, maskMin = 255, maskMax = 0, nonZero = 0
    const step = Math.max(1, Math.floor(rawMask.length / 1024))
    for (let i = 0; i < rawMask.length; i += step) {
      const v = rawMask[i]
      maskSum += v
      if (v < maskMin) {maskMin = v}
      if (v > maskMax) {maskMax = v}
      if (v > 0) {nonZero++}
    }
    const sampledCount = Math.ceil(rawMask.length / step)
    const maskMean = maskSum / sampledCount
    const nonZeroRatio = nonZero / sampledCount

    if (diag) {
      let verdict = '✅ 正常'
      if (maskMean < 5) {verdict = '⚠️ mask几乎全黑 - 通道取错或没检测到人'}
      else if (maskMean > 245) {verdict = '⚠️ mask几乎全白 - 取到了背景通道需要反转'}
      else if (nonZeroRatio < 0.01) {verdict = '⚠️ 人物像素<1% - 画面中无人或预处理有误'}
      else if (nonZeroRatio > 0.95) {verdict = '⚠️ 人物像素>95% - 全图误判为人物'}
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
      new Uint8ClampedArray(frameForCache.data),
      frameForCache.width,
      frameForCache.height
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
            if (a > 60) {bin32[y * debW + x] = 0xFFFFFFFF} // 白=人物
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
            if (alpha > 60) {comp32[y * debW + x] = orig32[oy * origWidth + ox] | 0xFF000000}
            else {comp32[y * debW + x] = 0xFF0000FF} // 蓝=背景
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
    // 立即释放：推理已结束，人为再等 100ms 只会让下一帧多等 100ms
    releaseGPUSemaphore()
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
 *   分割 → 连通域候选 → bbox IoU 跟踪 → 仅输出目标人物软 mask → 丢失帧延续（无 ReID / 无 EMA）
 * @param {ImageData} imageData - 输入图像 (RGBA)
 * @returns {Promise<ImageData|null>} - 仅目标人物的掩码
 */
export async function segmentTargetPerson(imageData, frameForCache = imageData) {
  if (!isModelReady) {
    const initResult = await initSegmentationModel()
    if (!initResult.success) {return null}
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
    if (!origWidth || !origHeight) {return null}

    const result = await invokeSegmentation('segment_target_person', data, {
      width: origWidth,
      height: origHeight,
      originalWidth: origWidth,
      originalHeight: origHeight,
    })

    const rawMask = decodeMaskPayload(result.mask_data)
    const maskWidth = result.width || origWidth
    const maskHeight = result.height || origHeight

    const maskImageData = maskBytesToImageData(rawMask, maskWidth, maskHeight, origWidth, origHeight)

    // 缓存：同时保存 mask 与对应原始帧
    const frameCopy = new ImageData(
      new Uint8ClampedArray(frameForCache.data),
      frameForCache.width,
      frameForCache.height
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
    // 立即释放：推理已结束，人为再等 100ms 只会让下一帧多等 100ms
    releaseGPUSemaphore()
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
 * 把最新一次推理得到的软 mask 写入「mask 层」canvas，渲染循环用 destination-in 直接套用。
 * 关键改动：不再做阈值二值化 / 腐蚀 / EMA 时间平滑 —— RVM 的 ConvGRU 状态负责时序稳定，
 * 后端返回的 0~255 alpha 直接透传，保留发丝与半透明边缘的渐变。
 * 人物像素写成白色 + mask 作为 alpha：canvas 内部按预乘 alpha 存储，
 * RGB=255 才能保证 alpha 在 putImageData → drawImage 之间没有精度损失。
 * @param {CanvasRenderingContext2D} maskCtx - mask 层上下文
 * @param {ImageData} maskImageData - 推理返回的软 mask（alpha 通道 = 灰度值）
 * @param {number} targetW - mask 层宽度
 * @param {number} targetH - mask 层高度
 * @returns {boolean} 是否成功写入（尺寸不匹配时返回 false）
 */
function writeMaskToLayer(maskCtx, maskImageData, targetW, targetH) {
  if (!maskImageData || maskImageData.width !== targetW || maskImageData.height !== targetH) {
    return false
  }

  const pixelCount = targetW * targetH
  const src = maskImageData.data
  const layer = maskCtx.createImageData(targetW, targetH)
  const dst = layer.data
  const currentMaskGray = new Uint8ClampedArray(pixelCount)

  // 直接透传软 alpha（无阈值、无二值化、无 EMA）
  for (let i = 0, p = 0; i < pixelCount; i++, p += 4) {
    const v = src[p + 3]
    currentMaskGray[i] = v
    if (v > 0) {
      dst[p] = 255
      dst[p + 1] = 255
      dst[p + 2] = 255
      dst[p + 3] = v
    }
  }

  maskCtx.putImageData(layer, 0, 0)

  // 第四步：边缘羽化 — GPU 高斯模糊使分割边界平滑过渡，消除硬切边缘
  if (edgeFeatherRadius > 0) {
    if (!featherCanvas) {
      featherCanvas = document.createElement('canvas')
      featherCtx = featherCanvas.getContext('2d')
    }
    if (featherCanvas.width !== targetW || featherCanvas.height !== targetH) {
      featherCanvas.width = targetW
      featherCanvas.height = targetH
    }
    featherCtx.filter = `blur(${edgeFeatherRadius}px)`
    featherCtx.clearRect(0, 0, targetW, targetH)
    featherCtx.drawImage(maskCtx.canvas, 0, 0)
    maskCtx.clearRect(0, 0, targetW, targetH)
    maskCtx.drawImage(featherCanvas, 0, 0)
  }

  // 第五步：构建边缘区域遮罩（用于 renderFrame 中的去溢色）
  if (!edgeMaskCanvas) {
    edgeMaskCanvas = document.createElement('canvas')
    edgeMaskCtx = edgeMaskCanvas.getContext('2d')
  }
  if (edgeMaskCanvas.width !== targetW || edgeMaskCanvas.height !== targetH) {
    edgeMaskCanvas.width = targetW
    edgeMaskCanvas.height = targetH
  }
  const edgeLayer = edgeMaskCtx.createImageData(targetW, targetH)
  const edgeDst = edgeLayer.data
  for (let i = 0, p = 0; i < pixelCount; i++, p += 4) {
    const v = currentMaskGray[i]
    if (v > 0 && v < EDGE_DESPILL_INNER_BOUND) {
      // 边缘区域：最外侧(v<30)完全去溢色，向内线性衰减
      const edgeAlpha = v < 30 ? 255 : Math.round((1 - (v - 30) / (EDGE_DESPILL_INNER_BOUND - 30)) * 255)
      edgeDst[p] = 255
      edgeDst[p + 1] = 255
      edgeDst[p + 2] = 255
      edgeDst[p + 3] = edgeAlpha
    }
  }
  edgeMaskCtx.putImageData(edgeLayer, 0, 0)

  return true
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
  const { fps = 30, onProgress, onError, trackTarget = false } = options

  // 多维度目标跟踪模式：开启后用 segmentTargetPerson 替代 segmentPerson（仅输出目标人物）
  let useTargetTracking = trackTarget

  // 主 canvas：用于显示 + captureStream。不能用 willReadFrequently！
  // WebView2 bug：willReadFrequently=true 的 canvas（CPU 光栅化）在 drawImage 到其他 canvas 时
  // 会丢失 alpha 通道，导致背景完全不透明
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  // 人物层：当前帧 × mask。全部走 GPU 合成，避免每帧 CPU 逐像素循环 + getImageData 读回
  const personCanvas = document.createElement('canvas')
  const personCtx = personCanvas.getContext('2d')
  // mask 层：只在新的推理结果到达时重绘，渲染循环直接 destination-in 套用
  const maskCanvas = document.createElement('canvas')
  const maskCtx = maskCanvas.getContext('2d')

  // 帧取临时 canvas：仅在需要推理时才做 getImageData（CPU 读回）
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isInferring = false
  let cachedWidth = 0
  let cachedHeight = 0
  let hasMask = false

  /**
   * 把最新一次推理得到的软 mask 写入 mask 层（直接透传 alpha，不阈值化）
   * @param {ImageData} maskImageData
   */
  const updateMaskLayer = (maskImageData) => {
    if (writeMaskToLayer(maskCtx, maskImageData, cachedWidth, cachedHeight)) {
      hasMask = true
    }
  }

  /**
   * 渲染一帧：当前视频帧用 mask 裁剪后直接输出（透明背景）
   * 关键点：人物像素取「当前帧」而不是上一次推理时的旧帧 —— 旧实现为保证 mask 与人物对齐，
   * 一直复用 1 秒前的缓存帧，导致人物只有 ~1fps、画面严重卡顿。
   * mask 滞后只影响边缘贴合度，人物动作本身保持流畅。
   */
  const renderFrame = () => {
    personCtx.globalCompositeOperation = 'source-over'
    personCtx.clearRect(0, 0, cachedWidth, cachedHeight)
    personCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
    if (hasMask) {
      personCtx.globalCompositeOperation = 'destination-in'
      personCtx.drawImage(maskCanvas, 0, 0, cachedWidth, cachedHeight)
      personCtx.globalCompositeOperation = 'source-over'

      // 去溢色：在边缘区域降低饱和度，消除背景颜色残留/光晕
      if (edgeMaskCanvas && edgeMaskCanvas.width === cachedWidth) {
        if (!despillCanvas) {
          despillCanvas = document.createElement('canvas')
          despillCtx = despillCanvas.getContext('2d')
        }
        if (despillCanvas.width !== cachedWidth || despillCanvas.height !== cachedHeight) {
          despillCanvas.width = cachedWidth
          despillCanvas.height = cachedHeight
        }
        // 1) 绘制去饱和版本的人物帧
        despillCtx.globalCompositeOperation = 'source-over'
        despillCtx.clearRect(0, 0, cachedWidth, cachedHeight)
        despillCtx.filter = `saturate(${edgeDespillSaturation})`
        despillCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        despillCtx.filter = 'none'
        // 2) 用主 mask 裁剪
        despillCtx.globalCompositeOperation = 'destination-in'
        despillCtx.drawImage(maskCanvas, 0, 0, cachedWidth, cachedHeight)
        // 3) 用边缘遮罩只保留边缘区域
        despillCtx.drawImage(edgeMaskCanvas, 0, 0, cachedWidth, cachedHeight)
        despillCtx.globalCompositeOperation = 'source-over'
        // 4) 叠加到人物层（去饱和边缘覆盖原色边缘）
        personCtx.drawImage(despillCanvas, 0, 0, cachedWidth, cachedHeight)
      }
    }
    // 必须清空主 canvas：否则 alpha=0 的背景区域会残留上一帧原始画面
    ctx.clearRect(0, 0, cachedWidth, cachedHeight)
    ctx.drawImage(personCanvas, 0, 0)
  }

  const start = async () => {
    if (isRunning) {return}
    isRunning = true

    console.log('[BackgroundSegmentationNative] 开始实时抠像 (Rust GPU 后端)')

    // 初始化模型
    await initSegmentationModel()

    const processFrame = async () => {
      if (!isRunning) {return}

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
        personCanvas.width = vw
        personCanvas.height = vh
        maskCanvas.width = vw
        maskCanvas.height = vh
        readCanvas.width = vw
        readCanvas.height = vh
        cachedWidth = vw
        cachedHeight = vh
        hasMask = false // 旧 mask 与新尺寸不匹配，等待下一次推理结果
      }

      try {
        renderFrame()
      } catch (e) {
        console.warn('[BackgroundSegmentationNative] drawImage 失败，视频元素可能已隐藏:', e)
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      // 只在需要推理时才做 getImageData（CPU 读回），直接从视频元素取最新帧
      let rawFrameData = null
      if (!isInferring) {
        readCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        rawFrameData = readCtx.getImageData(0, 0, cachedWidth, cachedHeight)
      }

      // 合成已改为在 renderFrame() 中用 GPU 完成（当前帧 × 最新 mask），
      // 不再复用上一次推理时的旧帧 —— 旧实现人物只有 ~1fps，是画面卡顿的主因。
      if (rawFrameData) {
        isInferring = true

        const inferFn = (useTargetTracking && getTrackStatusSync().locked) ? segmentTargetPerson : segmentPerson
        inferFn(rawFrameData)
          .then((mask) => {
            // 新 mask 到达时写入 mask 层，之后的每一帧由 GPU 直接套用
            updateMaskLayer(mask)
            if (onProgress) {onProgress()}
          })
          .catch((error) => {
            console.error('[BackgroundSegmentationNative] 推理失败:', error)
            if (onError) {onError(error)}
          })
          .finally(() => {
            isInferring = false
          })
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
 * @param {number} [options.fps=15] - 帧率（渲染/输出帧率，与推理无关）
 * @param {number} [options.skipFrames] - 已废弃：推理节流改由「上一帧推理完成」自动控制
 * @param {Function} [options.onProgress] - 进度回调
 * @param {Function} [options.onError] - 错误回调
 * @returns {Object} - { start, stop, getStream, canvas, setBackground }
 */
export function createSegmentedStreamWithBackground(videoElement, options = {}) {
  const { fps = 30, onProgress, onError, trackTarget = false, edgeParams } = options
  setEdgeParams(edgeParams)

  // 多维度目标跟踪模式：开启后用 segmentTargetPerson 替代 segmentPerson（仅输出目标人物）
  let useTargetTracking = trackTarget
  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  // 人物层：当前视频帧 × mask，全部走 GPU 合成
  // （旧实现每帧做 bgCtx.getImageData + 23万像素 JS 循环，既吃 CPU 又卡主线程）
  const personCanvas = document.createElement('canvas')
  const personCtx = personCanvas.getContext('2d')
  // mask 层：只在新的推理结果到达时重绘一次
  const maskCanvas = document.createElement('canvas')
  const maskCtx = maskCanvas.getContext('2d')

  // 帧取临时 canvas：仅在需要推理时才做 getImageData（CPU 读回）
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isInferring = false
  let cachedWidth = 0
  let cachedHeight = 0
  let hasMask = false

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
  const backgroundReady = options.background
    ? setBackground(options.background)
    : Promise.resolve()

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

  /**
   * 把最新一次推理得到的软 mask 写入 mask 层（直接透传 alpha，不阈值化）
   * @param {ImageData} maskImageData
   */
  const updateMaskLayer = (maskImageData) => {
    if (writeMaskToLayer(maskCtx, maskImageData, cachedWidth, cachedHeight)) {
      hasMask = true
    }
  }

  /**
   * 渲染一帧：背景 → 当前视频帧按 mask 裁剪后叠加，全部走 GPU。
   *
   * 关键修复：人物像素取「当前帧」，而不是上一次推理时缓存的旧帧。
   * 旧实现为了让 mask 与人物严格对齐，一直复用 ~1 秒前的缓存帧，
   * 结果人物只有约 1fps，看上去画面严重卡顿；
   * 换成当前帧后人物动作保持流畅，mask 滞后只影响边缘贴合度。
   */
  const renderFrame = () => {
    // 1) 人物层：当前帧
    personCtx.globalCompositeOperation = 'source-over'
    personCtx.clearRect(0, 0, cachedWidth, cachedHeight)
    personCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)

    // 2) 用 mask 的 alpha 裁掉背景区域（全部由 GPU 完成，不再做 CPU 逐像素循环）
    if (hasMask) {
      personCtx.globalCompositeOperation = 'destination-in'
      personCtx.drawImage(maskCanvas, 0, 0, cachedWidth, cachedHeight)
      personCtx.globalCompositeOperation = 'source-over'

      // 去溢色：在边缘区域降低饱和度，消除背景颜色残留/光晕
      if (edgeMaskCanvas && edgeMaskCanvas.width === cachedWidth) {
        if (!despillCanvas) {
          despillCanvas = document.createElement('canvas')
          despillCtx = despillCanvas.getContext('2d')
        }
        if (despillCanvas.width !== cachedWidth || despillCanvas.height !== cachedHeight) {
          despillCanvas.width = cachedWidth
          despillCanvas.height = cachedHeight
        }
        despillCtx.globalCompositeOperation = 'source-over'
        despillCtx.clearRect(0, 0, cachedWidth, cachedHeight)
        despillCtx.filter = `saturate(${edgeDespillSaturation})`
        despillCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        despillCtx.filter = 'none'
        despillCtx.globalCompositeOperation = 'destination-in'
        despillCtx.drawImage(maskCanvas, 0, 0, cachedWidth, cachedHeight)
        despillCtx.drawImage(edgeMaskCanvas, 0, 0, cachedWidth, cachedHeight)
        despillCtx.globalCompositeOperation = 'source-over'
        personCtx.drawImage(despillCanvas, 0, 0, cachedWidth, cachedHeight)
      }
    }

    // 3) 背景（'none' 时保持透明）+ 4) 人物叠加
    ctx.clearRect(0, 0, cachedWidth, cachedHeight)
    drawBackground(ctx, cachedWidth, cachedHeight, videoElement)
    ctx.drawImage(personCanvas, 0, 0)
  }

  const start = async () => {
    if (isRunning) {return}
    isRunning = true

    console.log('[SegmentedStream+BG] 开始AI抠像+虚拟背景 (Rust GPU 后端)')

    await initSegmentationModel()
    await backgroundReady

    const processFrame = async () => {
      if (!isRunning) {return}

      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      const sourceWidth = videoElement.videoWidth || videoElement.clientWidth || 640
      const sourceHeight = videoElement.videoHeight || videoElement.clientHeight || 480
      const renderWidth = Math.min(sourceWidth, 640)
      const renderHeight = Math.max(1, Math.round(sourceHeight * renderWidth / sourceWidth))

      if (renderWidth !== cachedWidth || renderHeight !== cachedHeight) {
        canvas.width = renderWidth
        canvas.height = renderHeight
        personCanvas.width = renderWidth
        personCanvas.height = renderHeight
        maskCanvas.width = renderWidth
        maskCanvas.height = renderHeight
        readCanvas.width = renderWidth
        readCanvas.height = renderHeight
        cachedWidth = renderWidth
        cachedHeight = renderHeight
        hasMask = false // 尺寸变化后旧 mask 不再匹配，等待下一次推理结果
      }

      try {
        renderFrame()
      } catch (e) {
        console.warn('[SegmentedStream+BG] drawImage 失败:', e)
        if (isRunning) {
          timerId = setTimeout(processFrame, 1000 / fps)
        }
        return
      }

      // 只在上一次推理结束后抓帧，直接从视频元素取最新帧
      // （不再人为跳帧，也不再重复 getImageData —— 旧实现每次推理要读回两次全帧）
      let rawFrameData = null
      let sourceFrameData = null
      if (!isInferring) {
        readCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        sourceFrameData = readCtx.getImageData(0, 0, cachedWidth, cachedHeight)
        rawFrameData = sourceFrameData
      }

      if (rawFrameData && !isInferring) {
        isInferring = true

        const inferFn = (useTargetTracking && getTrackStatusSync().locked) ? segmentTargetPerson : segmentPerson
        inferFn(rawFrameData, sourceFrameData || rawFrameData)
          .then((mask) => {
            updateMaskLayer(mask)
            if (onProgress) {onProgress()}
          })
          .catch((error) => {
            console.error('[BackgroundSegmentationNative] 推理失败:', error)
            if (onError) {onError(error)}
          })
          .finally(() => {
            isInferring = false
          })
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
    console.log('[SegmentedStream+BG] 停止AI抠像+虚拟背景')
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
  if (isModelReady) {return 'ready'}
  if (isModelLoading) {return 'loading'}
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
