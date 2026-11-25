/**
 * AI 人像分割 - MediaPipe Selfie Segmentation 版
 * 浏览器内 WebGL 推理，无 IPC 传输开销，30-60 FPS
 * 替代 ISNet-RMBG + Rust IPC 方案解决掩码滞后问题
 */

let isModelLoading = false
let isModelReady = false
let segmentation = null

// 复用 canvas 对象，避免每帧 GC
let inputCanvas = null
let inputCtx = null
let mpMaskCanvas = null
let mpMaskCtx = null
let outputCanvas = null
let outputCtx = null

// 掩码阈值查找表：低置信度归零消除背景残留，边缘区间线性过渡，高置信度全保留
// 解决头发/肩膀等半透明边缘背景残留问题
const MASK_LUT = new Uint8Array(256)
for (let i = 0; i < 256; i++) {
  if (i < 110) { MASK_LUT[i] = 0 }
  else if (i < 190) { MASK_LUT[i] = Math.round((i - 110) / 80 * 255) }
  else { MASK_LUT[i] = 255 }
}
const FEATHER_RADIUS = 5

/**
 * 动态加载 MediaPipe Selfie Segmentation JS 文件
 */
function loadScript(src) {
  return new Promise((resolve, reject) => {
    if (document.querySelector(`script[src="${src}"]`)) {
      resolve()
      return
    }
    const script = document.createElement('script')
    script.src = src
    script.onload = resolve
    script.onerror = reject
    document.head.appendChild(script)
  })
}

/**
 * 初始化 MediaPipe Selfie Segmentation 模型
 */
export async function initSegmentationModel() {
  if (isModelReady) {return { success: true }}
  if (isModelLoading) {
    while (isModelLoading) {
      await new Promise(r => setTimeout(r, 50))
    }
    return { success: isModelReady }
  }

  isModelLoading = true
  try {
    await loadScript('/mediapipe/selfie_segmentation/selfie_segmentation.js')

    const SelfieSegmentation = window.SelfieSegmentation
    if (!SelfieSegmentation) {
      throw new Error('SelfieSegmentation 全局对象未找到')
    }

    segmentation = new SelfieSegmentation({
      locateFile: (file) => `/mediapipe/selfie_segmentation/${file}`
    })

    segmentation.setOptions({
      modelSelection: 0,
      selfieMode: true,
    })

    await segmentation.initialize()
    isModelReady = true
    console.log('[BackgroundSegmentationMediaPipe] 模型初始化成功 (WebGL, ~2MB)')
    return { success: true }
  } catch (error) {
    console.error('[BackgroundSegmentationMediaPipe] 模型初始化失败:', error)
    return { success: false, error: error.message }
  } finally {
    isModelLoading = false
  }
}

/**
 * 对图像进行人像分割
 * @param {ImageData} imageData - 输入图像 (RGBA)
 * @returns {Promise<ImageData|null>} - 分割掩码（白色=人物，透明=背景）
 */
export async function segmentPerson(imageData, targetCanvas = null) {
  if (!isModelReady) {
    const result = await initSegmentationModel()
    if (!result.success) {return null}
  }

  const { width, height } = imageData

  // 复用 inputCanvas
  if (!inputCanvas) {
    inputCanvas = document.createElement('canvas')
    inputCtx = inputCanvas.getContext('2d')
  }
  if (inputCanvas.width !== width || inputCanvas.height !== height) {
    inputCanvas.width = width
    inputCanvas.height = height
  }
  inputCtx.putImageData(imageData, 0, 0)

  return new Promise((resolve) => {
    segmentation.onResults((results) => {
      if (!results.segmentationMask) {
        resolve(null)
        return
      }

      const maskW = results.segmentationMask.width
      const maskH = results.segmentationMask.height

      // 复用 mpMaskCanvas — 放入 MediaPipe 原始掩码
      if (!mpMaskCanvas) {
        mpMaskCanvas = document.createElement('canvas')
        mpMaskCtx = mpMaskCanvas.getContext('2d', { willReadFrequently: true })
      }
      mpMaskCanvas.width = maskW
      mpMaskCanvas.height = maskH
      // MediaPipe segmentationMask 格式可能为 ImageData、canvas 或 ImageBitmap
      const mpMask = results.segmentationMask
      if (mpMask.data && mpMask.data.length > 0) {
        // ImageData 格式 — 需转为标准 ImageData（MediaPipe 的可能不是实例）
        const stdImageData = mpMaskCtx.createImageData(maskW, maskH)
        stdImageData.data.set(mpMask.data)
        mpMaskCtx.putImageData(stdImageData, 0, 0)
      } else {
        // canvas / ImageBitmap / HTMLVideoElement — 直接 drawImage
        mpMaskCtx.drawImage(mpMask, 0, 0, maskW, maskH)
      }

      // CPU 遍历在小尺寸 mask 上做（maskW×maskH 远小于 width×height），
      // R 通道（掩码概率）→ alpha 通道（白色+概率透明度），Uint32Array 批量处理
      const smallMaskData = mpMaskCtx.getImageData(0, 0, maskW, maskH)
      const d32 = new Uint32Array(smallMaskData.data.buffer)
      const smallPixelCount = maskW * maskH
      for (let i = 0; i < smallPixelCount; i++) {
        // 小端字节序：Uint32 = (A<<24)|(B<<16)|(G<<8)|R
        const v = d32[i] & 0xFF // R 通道 = 掩码概率 0-255
        d32[i] = (MASK_LUT[v] << 24) | 0x00FFFFFF // 阈值二值化消除边缘半透明残留
      }
      mpMaskCtx.putImageData(smallMaskData, 0, 0)

      // 复用 outputCanvas — GPU 放大到目标尺寸
      if (!outputCanvas) {
        outputCanvas = document.createElement('canvas')
        outputCtx = outputCanvas.getContext('2d')
      }
      if (outputCanvas.width !== width || outputCanvas.height !== height) {
        outputCanvas.width = width
        outputCanvas.height = height
      }
      outputCtx.imageSmoothingEnabled = true
      outputCtx.imageSmoothingQuality = 'high'
      outputCtx.clearRect(0, 0, width, height)
      outputCtx.drawImage(mpMaskCanvas, 0, 0, width, height)
      if (targetCanvas) {
        const tCtx = targetCanvas.getContext('2d')
        tCtx.clearRect(0, 0, width, height)
        tCtx.drawImage(outputCanvas, 0, 0)
        resolve(true)
      } else {
        resolve(outputCtx.getImageData(0, 0, width, height))
      }
    })

    segmentation.send({ image: inputCanvas })
  })
}

/**
 * 创建实时抠像视频流
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {Object} options - 配置选项
 * @returns {Object} - { start, stop, getStream, canvas }
 */
export function createSegmentedStream(videoElement, options = {}) {
  const { fps = 60, onProgress, onError } = options

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  const personCanvas = document.createElement('canvas')
  const personCtx = personCanvas.getContext('2d')
  const maskCanvas = document.createElement('canvas')
  const maskCtx = maskCanvas.getContext('2d')
  const featherCanvas = document.createElement('canvas')
  const featherCtx = featherCanvas.getContext('2d')
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isInferring = false
  let cachedWidth = 0
  let cachedHeight = 0
  let hasMask = false

  const renderFrame = () => {
    personCtx.globalCompositeOperation = 'source-over'
    personCtx.clearRect(0, 0, cachedWidth, cachedHeight)
    personCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
    if (hasMask) {
      personCtx.globalCompositeOperation = 'destination-in'
      personCtx.drawImage(maskCanvas, 0, 0, cachedWidth, cachedHeight)
      personCtx.globalCompositeOperation = 'source-over'
    }
    ctx.clearRect(0, 0, cachedWidth, cachedHeight)
    ctx.drawImage(personCanvas, 0, 0)
  }

  const start = async () => {
    if (isRunning) {return}
    isRunning = true

    console.log('[BackgroundSegmentationMediaPipe] 开始实时抠像 (WebGL)')

    await initSegmentationModel()

    const processFrame = async () => {
      if (!isRunning) {return}

      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
        return
      }

      const vw = videoElement.videoWidth || videoElement.clientWidth || 640
      const vh = videoElement.videoHeight || videoElement.clientHeight || 480

      if (vw !== cachedWidth || vh !== cachedHeight) {
        canvas.width = vw; canvas.height = vh
        personCanvas.width = vw; personCanvas.height = vh
        maskCanvas.width = vw; maskCanvas.height = vh
        featherCanvas.width = vw; featherCanvas.height = vh
        cachedWidth = vw; cachedHeight = vh
        hasMask = false
      }

      try {
        renderFrame()
      } catch (e) {
        if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
        return
      }

      if (!isInferring) {
        isInferring = true
        if (readCanvas.width !== cachedWidth || readCanvas.height !== cachedHeight) {
          readCanvas.width = cachedWidth; readCanvas.height = cachedHeight
        }
        readCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        const rawFrameData = readCtx.getImageData(0, 0, cachedWidth, cachedHeight)

        try {
          const ok = await segmentPerson(rawFrameData, maskCanvas)
          if (ok && isRunning) {
            // 边缘羽化：GPU blur 使掩码边缘平滑过渡，消除锯齿
            featherCtx.filter = `blur(${FEATHER_RADIUS}px)`
            featherCtx.clearRect(0, 0, cachedWidth, cachedHeight)
            featherCtx.drawImage(maskCanvas, 0, 0)
            featherCtx.filter = 'none'
            maskCtx.clearRect(0, 0, cachedWidth, cachedHeight)
            maskCtx.drawImage(featherCanvas, 0, 0)
            hasMask = true
          }
        } catch (e) {
          if (onError) { onError(e) }
        } finally {
          isInferring = false
        }
      }

      if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
    }

    processFrame()
  }

  const stop = () => {
    isRunning = false
    if (timerId) { clearTimeout(timerId); timerId = null }
  }

  const getStream = () => {
    return canvas.captureStream(fps)
  }

  return { start, stop, getStream, canvas }
}

/**
 * 创建带虚拟背景的抠像视频流
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {Object} backgroundSource - 背景源 { type: 'image'|'color'|'video', value }
 * @param {Object} options - 配置选项
 * @returns {Object} - { start, stop, getStream, canvas }
 */
export function createSegmentedStreamWithBackground(videoElement, backgroundSource, options = {}) {
  const { fps = 60, onProgress, onError } = options

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d')

  const personCanvas = document.createElement('canvas')
  const personCtx = personCanvas.getContext('2d')
  const maskCanvas = document.createElement('canvas')
  const maskCtx = maskCanvas.getContext('2d')
  const bgCanvas = document.createElement('canvas')
  const bgCtx = bgCanvas.getContext('2d')
  const featherCanvas = document.createElement('canvas')
  const featherCtx = featherCanvas.getContext('2d')
  const readCanvas = document.createElement('canvas')
  const readCtx = readCanvas.getContext('2d', { willReadFrequently: true })

  let timerId = null
  let isRunning = false
  let isInferring = false
  let cachedWidth = 0
  let cachedHeight = 0
  let hasMask = false
  let bgImage = null
  let bgVideo = null

  // 初始化背景源
  if (backgroundSource?.type === 'image' && backgroundSource.value) {
    bgImage = new Image()
    bgImage.src = backgroundSource.value
  } else if (backgroundSource?.type === 'video' && backgroundSource.value) {
    bgVideo = document.createElement('video')
    bgVideo.src = backgroundSource.value
    bgVideo.loop = true
    bgVideo.autoplay = true
    bgVideo.muted = true
  }

  const renderBackground = () => {
    if (backgroundSource?.type === 'color') {
      bgCtx.fillStyle = backgroundSource.value || '#000000'
      bgCtx.fillRect(0, 0, cachedWidth, cachedHeight)
    } else if (backgroundSource?.type === 'image' && bgImage?.complete) {
      bgCtx.drawImage(bgImage, 0, 0, cachedWidth, cachedHeight)
    } else if (backgroundSource?.type === 'video' && bgVideo?.readyState >= 2) {
      bgCtx.drawImage(bgVideo, 0, 0, cachedWidth, cachedHeight)
    } else {
      bgCtx.fillStyle = '#000000'
      bgCtx.fillRect(0, 0, cachedWidth, cachedHeight)
    }
  }

  const renderFrame = () => {
    // 绘制背景
    renderBackground()
    // 绘制人物（当前帧 × mask）
    personCtx.globalCompositeOperation = 'source-over'
    personCtx.clearRect(0, 0, cachedWidth, cachedHeight)
    personCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
    if (hasMask) {
      personCtx.globalCompositeOperation = 'destination-in'
      personCtx.drawImage(maskCanvas, 0, 0, cachedWidth, cachedHeight)
      personCtx.globalCompositeOperation = 'source-over'
    }
    // 合成：背景 + 人物
    ctx.clearRect(0, 0, cachedWidth, cachedHeight)
    ctx.drawImage(bgCanvas, 0, 0)
    ctx.drawImage(personCanvas, 0, 0)
  }

  const start = async () => {
    if (isRunning) {return}
    isRunning = true

    console.log('[BackgroundSegmentationMediaPipe] 开始带背景抠像 (WebGL)')

    await initSegmentationModel()

    const processFrame = async () => {
      if (!isRunning) {return}

      if (!videoElement || videoElement.readyState < 2) {
        if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
        return
      }

      const vw = videoElement.videoWidth || videoElement.clientWidth || 640
      const vh = videoElement.videoHeight || videoElement.clientHeight || 480

      if (vw !== cachedWidth || vh !== cachedHeight) {
        canvas.width = vw; canvas.height = vh
        personCanvas.width = vw; personCanvas.height = vh
        maskCanvas.width = vw; maskCanvas.height = vh
        bgCanvas.width = vw; bgCanvas.height = vh
        featherCanvas.width = vw; featherCanvas.height = vh
        cachedWidth = vw; cachedHeight = vh
        hasMask = false
      }

      try {
        renderFrame()
      } catch (e) {
        if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
        return
      }

      if (!isInferring) {
        isInferring = true
        if (readCanvas.width !== cachedWidth || readCanvas.height !== cachedHeight) {
          readCanvas.width = cachedWidth; readCanvas.height = cachedHeight
        }
        readCtx.drawImage(videoElement, 0, 0, cachedWidth, cachedHeight)
        const rawFrameData = readCtx.getImageData(0, 0, cachedWidth, cachedHeight)

        try {
          const ok = await segmentPerson(rawFrameData, maskCanvas)
          if (ok && isRunning) {
            // 边缘羽化：GPU blur 使掩码边缘平滑过渡，消除锯齿
            featherCtx.filter = `blur(${FEATHER_RADIUS}px)`
            featherCtx.clearRect(0, 0, cachedWidth, cachedHeight)
            featherCtx.drawImage(maskCanvas, 0, 0)
            featherCtx.filter = 'none'
            maskCtx.clearRect(0, 0, cachedWidth, cachedHeight)
            maskCtx.drawImage(featherCanvas, 0, 0)
            hasMask = true
          }
        } catch (e) {
          if (onError) { onError(e) }
        } finally {
          isInferring = false
        }
      }

      if (isRunning) { timerId = setTimeout(processFrame, 1000 / fps) }
    }

    processFrame()
  }

  const stop = () => {
    isRunning = false
    if (timerId) { clearTimeout(timerId); timerId = null }
    if (bgVideo) { bgVideo.pause(); bgVideo = null }
  }

  const getStream = () => {
    return canvas.captureStream(fps)
  }

  return { start, stop, getStream, canvas }
}

export default {
  initSegmentationModel,
  segmentPerson,
  createSegmentedStream,
  createSegmentedStreamWithBackground,
}
