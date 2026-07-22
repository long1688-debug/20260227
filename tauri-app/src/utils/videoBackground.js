/**
 * 虚拟背景模块 - 支持图片和视频背景替换
 *
 * 功能：
 * - 图片背景：加载静态图片作为背景
 * - 视频背景：加载视频文件作为动态背景
 * - 模糊背景：对原始画面进行高斯模糊作为背景
 * - 纯色背景：使用纯色作为背景
 *
 * 使用方式：
 * 1. 创建背景管理器：const bgManager = createBackgroundManager()
 * 2. 设置背景：await bgManager.setBackground({ type: 'image', src: '...' })
 * 3. 每帧渲染：bgManager.drawBackground(ctx, width, height)
 * 4. 释放资源：bgManager.dispose()
 */

// ==================== 背景类型定义 ====================

/**
 * 背景配置类型
 * @typedef {Object} BackgroundConfig
 * @property {'image'|'video'|'blur'|'color'|'none'} type - 背景类型
 * @property {string} [src] - 图片/视频文件路径
 * @property {number} [blurIntensity=15] - 模糊强度 (1-30)
 * @property {string} [color='#000000'] - 纯色背景色值
 * @property {boolean} [loop=true] - 视频是否循环播放
 * @property {number} [volume=0] - 视频音量 (0-1)
 */

// ==================== 背景管理器 ====================

/**
 * 创建背景管理器
 * @returns {Object} 背景管理器实例
 */
export function createBackgroundManager() {
  let currentBg = null
  let bgType = 'none'
  let bgImage = null
  let bgVideo = null
  let blurCanvas = null
  let blurCtx = null
  let bgColor = '#000000'
  let blurIntensity = 15
  let isDisposed = false

  // 加载状态
  let isLoading = false
  let loadError = null

  /**
   * 设置背景
   * @param {BackgroundConfig} config - 背景配置
   * @returns {Promise<boolean>} 是否成功
   */
  async function setBackground(config) {
    if (isDisposed) {
      console.warn('[VideoBackground] 管理器已释放，无法设置背景')
      return false
    }

    // 先清理旧背景
    cleanupCurrentBg()

    bgType = config.type || 'none'
    isLoading = true
    loadError = null

    try {
      switch (bgType) {
        case 'image':
          await loadImageBackground(config.src)
          break
        case 'video':
          await loadVideoBackground(config)
          break
        case 'blur':
          blurIntensity = config.blurIntensity || 15
          initBlurCanvas()
          break
        case 'color':
          bgColor = config.color || '#000000'
          break
        case 'none':
          break
        default:
          console.warn('[VideoBackground] 未知背景类型:', bgType)
          bgType = 'none'
      }

      isLoading = false
      return true
    } catch (e) {
      loadError = e
      isLoading = false
      console.error('[VideoBackground] 设置背景失败:', e)
      return false
    }
  }

  /**
   * 加载图片背景
   */
  async function loadImageBackground(src) {
    if (!src) {
      throw new Error('图片背景需要指定 src 路径')
    }

    let imgUrl = src
    // Tauri 环境：转换本地文件路径
    if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
      try {
        const { convertFileSrc } = await import('@tauri-apps/api/core')
        imgUrl = convertFileSrc(src)
      } catch {
        // 回退：直接使用路径
      }
    }

    return new Promise((resolve, reject) => {
      const img = new Image()
      img.crossOrigin = 'anonymous'
      img.onload = () => {
        bgImage = img
        console.log('[VideoBackground] 图片背景已加载:', src, `${img.naturalWidth}x${img.naturalHeight}`)
        resolve()
      }
      img.onerror = () => reject(new Error(`图片加载失败: ${src}`))
      img.src = imgUrl
    })
  }

  /**
   * 加载视频背景
   */
  async function loadVideoBackground(config) {
    if (!config.src) {
      throw new Error('视频背景需要指定 src 路径')
    }

    let videoUrl = config.src
    // Tauri 环境：转换本地文件路径
    if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
      try {
        const { convertFileSrc } = await import('@tauri-apps/api/core')
        videoUrl = convertFileSrc(config.src)
      } catch {
        // 回退：直接使用路径
      }
    }

    return new Promise((resolve, reject) => {
      const video = document.createElement('video')
      video.crossOrigin = 'anonymous'
      video.loop = config.loop !== false
      video.muted = true // 静音避免自动播放限制
      video.playsInline = true
      video.preload = 'auto'

      // 视频就绪后开始播放
      video.oncanplay = () => {
        bgVideo = video
        console.log('[VideoBackground] 视频背景已加载:', config.src, `${video.videoWidth}x${video.videoHeight}`)
        video.play().catch(e => {
          console.warn('[VideoBackground] 视频自动播放失败，需要用户交互:', e)
        })
        resolve()
      }

      video.onerror = () => reject(new Error(`视频加载失败: ${config.src}`))
      video.src = videoUrl
      video.load()
    })
  }

  /**
   * 初始化模糊画布
   */
  function initBlurCanvas() {
    if (!blurCanvas) {
      blurCanvas = document.createElement('canvas')
      blurCtx = blurCanvas.getContext('2d')
    }
  }

  /**
   * 绘制背景到指定画布
   * @param {CanvasRenderingContext2D} ctx - 目标画布上下文
   * @param {number} width - 画布宽度
   * @param {number} height - 画布高度
   * @param {HTMLVideoElement|ImageData} [sourceFrame] - 原始视频帧（模糊背景需要）
   */
  function drawBackground(ctx, width, height, sourceFrame) {
    if (isDisposed) return

    switch (bgType) {
      case 'image':
        drawImageBackground(ctx, width, height)
        break
      case 'video':
        drawVideoBackground(ctx, width, height)
        break
      case 'blur':
        drawBlurBackground(ctx, width, height, sourceFrame)
        break
      case 'color':
        drawColorBackground(ctx, width, height)
        break
      case 'none':
      default:
        // 无背景：透明
        ctx.clearRect(0, 0, width, height)
        break
    }
  }

  /**
   * 绘制图片背景（Cover 模式填充）
   */
  function drawImageBackground(ctx, width, height) {
    if (!bgImage || !bgImage.complete || bgImage.naturalWidth === 0) return

    const imgRatio = bgImage.naturalWidth / bgImage.naturalHeight
    const canvasRatio = width / height

    let drawW, drawH, drawX, drawY
    if (imgRatio > canvasRatio) {
      drawH = height
      drawW = drawH * imgRatio
      drawX = (width - drawW) / 2
      drawY = 0
    } else {
      drawW = width
      drawH = drawW / imgRatio
      drawX = 0
      drawY = (height - drawH) / 2
    }

    ctx.drawImage(bgImage, drawX, drawY, drawW, drawH)
  }

  /**
   * 绘制视频背景（Cover 模式填充）
   */
  function drawVideoBackground(ctx, width, height) {
    if (!bgVideo || bgVideo.readyState < 2) return

    // 检查视频是否结束（非循环模式）
    if (bgVideo.ended && !bgVideo.loop) {
      // 视频播放结束，可以触发回调或循环
      return
    }

    const videoRatio = bgVideo.videoWidth / bgVideo.videoHeight
    const canvasRatio = width / height

    let drawW, drawH, drawX, drawY
    if (videoRatio > canvasRatio) {
      drawH = height
      drawW = drawH * videoRatio
      drawX = (width - drawW) / 2
      drawY = 0
    } else {
      drawW = width
      drawH = drawW / videoRatio
      drawX = 0
      drawY = (height - drawH) / 2
    }

    ctx.drawImage(bgVideo, drawX, drawY, drawW, drawH)
  }

  /**
   * 绘制模糊背景
   */
  function drawBlurBackground(ctx, width, height, sourceFrame) {
    if (!blurCanvas || !blurCtx) {
      initBlurCanvas()
    }

    // 调整模糊画布尺寸
    if (blurCanvas.width !== width || blurCanvas.height !== height) {
      blurCanvas.width = width
      blurCanvas.height = height
    }

    // 绘制原始帧到模糊画布
    if (sourceFrame instanceof HTMLVideoElement) {
      blurCtx.drawImage(sourceFrame, 0, 0, width, height)
    } else if (sourceFrame instanceof ImageData) {
      blurCtx.putImageData(sourceFrame, 0, 0)
    } else if (sourceFrame instanceof HTMLCanvasElement) {
      blurCtx.drawImage(sourceFrame, 0, 0, width, height)
    }

    // 使用 CSS filter 实现模糊（GPU 加速）
    ctx.save()
    ctx.filter = `blur(${blurIntensity}px)`
    ctx.drawImage(blurCanvas, 0, 0, width, height)
    ctx.restore()
  }

  /**
   * 绘制纯色背景
   */
  function drawColorBackground(ctx, width, height) {
    ctx.fillStyle = bgColor
    ctx.fillRect(0, 0, width, height)
  }

  /**
   * 清理当前背景资源
   */
  function cleanupCurrentBg() {
    if (bgImage) {
      bgImage = null
    }
    if (bgVideo) {
      bgVideo.pause()
      bgVideo.src = ''
      bgVideo.load()
      bgVideo = null
    }
    if (blurCanvas) {
      blurCtx = null
      blurCanvas = null
    }
  }

  /**
   * 获取背景类型
   */
  function getType() {
    return bgType
  }

  /**
   * 获取视频背景的当前时间
   */
  function getVideoTime() {
    return bgVideo ? bgVideo.currentTime : 0
  }

  /**
   * 获取视频背景时长
   */
  function getVideoDuration() {
    return bgVideo && bgVideo.duration ? bgVideo.duration : 0
  }

  /**
   * 检查视频背景是否正在播放
   */
  function isVideoPlaying() {
    return bgVideo && !bgVideo.paused && !bgVideo.ended
  }

  /**
   * 暂停视频背景
   */
  function pauseVideo() {
    if (bgVideo) bgVideo.pause()
  }

  /**
   * 恢复视频背景
   */
  function resumeVideo() {
    if (bgVideo && bgVideo.paused) bgVideo.play().catch(() => { })
  }

  /**
   * 设置视频播放位置
   */
  function seekVideo(time) {
    if (bgVideo) bgVideo.currentTime = time
  }

  /**
   * 获取加载状态
   */
  function getLoadingState() {
    return { isLoading, loadError }
  }

  /**
   * 释放所有资源
   */
  function dispose() {
    cleanupCurrentBg()
    isDisposed = true
    bgType = 'none'
    bgColor = '#000000'
    blurIntensity = 15
    isLoading = false
    loadError = null
    console.log('[VideoBackground] 背景管理器已释放')
  }

  return {
    setBackground,
    drawBackground,
    getType,
    getVideoTime,
    getVideoDuration,
    isVideoPlaying,
    pauseVideo,
    resumeVideo,
    seekVideo,
    getLoadingState,
    dispose,
    // 直接访问内部对象（用于高级用途）
    get bgImage() { return bgImage },
    get bgVideo() { return bgVideo },
  }
}

// ==================== 合成渲染器 ====================

/**
 * 创建合成渲染器 - 将抠像结果与背景合成
 * @param {Object} options - 配置选项
 * @param {number} [options.width=1280] - 输出宽度
 * @param {number} [options.height=720] - 输出高度
 * @param {number} [options.fps=30] - 输出帧率
 * @returns {Object} 合成渲染器实例
 */
export function createCompositionRenderer(options = {}) {
  const { width = 1280, height = 720, fps = 30 } = options

  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d', { willReadFrequently: true })

  // 临时画布用于抠像结果
  const maskCanvas = document.createElement('canvas')
  maskCanvas.width = width
  maskCanvas.height = height
  const maskCtx = maskCanvas.getContext('2d')

  const bgManager = createBackgroundManager()

  let isRunning = false
  let timerId = null
  let frameCount = 0

  /**
   * 渲染一帧合成画面
   * @param {ImageData} personMask - 人物掩码（RGBA，白色=人物，透明=背景）
   * @param {ImageData} originalFrame - 原始视频帧
   */
  function renderFrame(personMask, originalFrame) {
    // 1. 绘制背景
    bgManager.drawBackground(ctx, width, height, originalFrame)

    // 2. 将人物掩码应用到原始帧，提取人物
    maskCtx.putImageData(originalFrame, 0, 0)
    maskCtx.globalCompositeOperation = 'destination-in'
    maskCtx.putImageData(personMask, 0, 0)
    maskCtx.globalCompositeOperation = 'source-over'

    // 3. 叠加人物到背景上
    ctx.drawImage(maskCanvas, 0, 0)

    frameCount++
  }

  /**
   * 渲染一帧（使用视频元素和分割流）
   * @param {HTMLVideoElement} videoElement - 原始视频
   * @param {HTMLCanvasElement} segmentedCanvas - 抠像后的画布
   */
  function renderFrameFromStream(videoElement, segmentedCanvas) {
    // 1. 绘制背景
    bgManager.drawBackground(ctx, width, height, videoElement)

    // 2. 叠加抠像后的人物
    ctx.drawImage(segmentedCanvas, 0, 0, width, height)

    frameCount++
  }

  /**
   * 获取当前合成画面
   * @returns {ImageData}
   */
  function getCurrentFrame() {
    return ctx.getImageData(0, 0, width, height)
  }

  /**
   * 获取输出流（用于录制或推流）
   * @returns {MediaStream}
   */
  function getOutputStream() {
    return canvas.captureStream(fps)
  }

  /**
   * 获取画布元素
   */
  function getCanvas() {
    return canvas
  }

  return {
    renderFrame,
    renderFrameFromStream,
    getCurrentFrame,
    getOutputStream,
    getCanvas,
    bgManager,
    get frameCount() { return frameCount },
    get width() { return width },
    get height() { return height },
  }
}
