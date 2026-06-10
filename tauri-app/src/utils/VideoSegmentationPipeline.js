/**
 * VideoSegmentationPipeline - 视频抠像管道
 * 封装抠像逻辑，实现UI与算法解耦
 * 支持按需激活、动态分辨率和并发控制
 */
import { segmentPerson } from './backgroundSegmentation.js'

// 并发信号量（由Rust端提供）
let gpuSemaphore = null

// 尝试从Rust端获取并发信号量
async function initGPUSemaphore() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    gpuSemaphore = {
      acquire: async () => invoke('acquire_gpu_semaphore'),
      release: async () => invoke('release_gpu_semaphore')
    }
  } catch (e) {
    console.warn('GPU并发信号量不可用，使用本地模拟:', e.message)
    // 本地模拟信号量
    let semaphoreCount = 2 // 默认允许2个并发
    gpuSemaphore = {
      acquire: async () => {
        while (semaphoreCount <= 0) {
          await new Promise(resolve => setTimeout(resolve, 10))
        }
        semaphoreCount--
      },
      release: async () => {
        semaphoreCount++
      }
    }
  }
}

// 初始化信号量
initGPUSemaphore()

export class VideoSegmentationPipeline {
  constructor(options = {}) {
    this.videoElement = options.videoElement
    this.canvas = options.canvas || document.createElement('canvas')
    this.outputCanvas = options.outputCanvas || document.createElement('canvas')
    this.fps = options.fps || 15
    this.minSize = options.minSize || 256
    this.maxSize = options.maxSize || 1024
    this.enabled = false
    this.visible = true
    this.animationId = null
    this.lastProcessTime = 0
    this.frameInterval = 1000 / this.fps

    // 性能优化：使用IntersectionObserver实现按需激活
    this.observer = null
    if (options.observeVisibility !== false) {
      this.initVisibilityObserver()
    }

    // 缓存
    this.lastMaskCache = null
    this.currentResolution = { width: 0, height: 0 }

    console.log('[VideoSegmentationPipeline] 已创建')
  }

  /**
   * 初始化可见性观察者
   */
  initVisibilityObserver() {
    if ('IntersectionObserver' in window && this.videoElement) {
      this.observer = new IntersectionObserver((entries) => {
        entries.forEach(entry => {
          this.visible = entry.isIntersecting
          if (!this.visible && this.animationId) {
            this.stop()
          } else if (this.visible && this.enabled && !this.animationId) {
            this.start()
          }
        })
      }, {
        threshold: 0.1,
        rootMargin: '50px'
      })

      this.observer.observe(this.videoElement)
    }
  }

  /**
   * 计算最佳分辨率
   */
  calculateOptimalResolution() {
    if (!this.videoElement) return { width: 512, height: 512 }

    const { videoWidth, videoHeight } = this.videoElement
    if (videoWidth === 0 || videoHeight === 0) return { width: 512, height: 512 }

    // 根据视频元素的显示尺寸计算分辨率
    const displayWidth = this.videoElement.clientWidth || videoWidth
    const displayHeight = this.videoElement.clientHeight || videoHeight

    // 计算缩放比例，确保不超过最大/最小尺寸
    const scale = Math.min(
      this.maxSize / Math.max(displayWidth, displayHeight),
      this.minSize / Math.min(displayWidth, displayHeight),
      1
    )

    const width = Math.round(displayWidth * scale / 32) * 32 // 对齐到32的倍数，优化GPU性能
    const height = Math.round(displayHeight * scale / 32) * 32

    return { width, height }
  }

  /**
   * 处理单帧
   */
  async processFrame(timestamp) {
    if (!this.enabled || !this.visible || !this.videoElement) return

    // 控制帧率
    if (timestamp - this.lastProcessTime < this.frameInterval) {
      this.animationId = requestAnimationFrame(timestamp => this.processFrame(timestamp))
      return
    }

    this.lastProcessTime = timestamp

    try {
      // 检查视频是否就绪
      if (this.videoElement.readyState < 2) {
        this.animationId = requestAnimationFrame(timestamp => this.processFrame(timestamp))
        return
      }

      // 获取最佳分辨率
      const resolution = this.calculateOptimalResolution()

      // 更新画布尺寸
      if (this.canvas.width !== resolution.width || this.canvas.height !== resolution.height) {
        this.canvas.width = resolution.width
        this.canvas.height = resolution.height
        this.currentResolution = resolution
      }

      // 绘制视频帧到画布
      const ctx = this.canvas.getContext('2d')
      ctx.drawImage(this.videoElement, 0, 0, resolution.width, resolution.height)

      // 获取图像数据
      const imageData = ctx.getImageData(0, 0, resolution.width, resolution.height)

      // 获取GPU信号量
      await gpuSemaphore.acquire()

      try {
        // 调用分割算法
        const maskImageData = await segmentPerson(imageData)

        if (maskImageData) {
          this.lastMaskCache = maskImageData

          // 应用mask到原始视频帧
          this.applyMaskToVideo(imageData, maskImageData)
        }
      } finally {
        // 释放GPU信号量
        await gpuSemaphore.release()
      }

    } catch (error) {
      console.error('[VideoSegmentationPipeline] 帧处理失败:', error)
    } finally {
      // 继续处理下一帧
      if (this.enabled && this.visible) {
        this.animationId = requestAnimationFrame(timestamp => this.processFrame(timestamp))
      }
    }
  }

  /**
   * 将mask应用到视频帧
   */
  applyMaskToVideo(imageData, maskImageData) {
    if (!this.outputCanvas) return

    // 确保输出画布尺寸正确
    if (this.outputCanvas.width !== imageData.width || this.outputCanvas.height !== imageData.height) {
      this.outputCanvas.width = imageData.width
      this.outputCanvas.height = imageData.height
    }

    const outputCtx = this.outputCanvas.getContext('2d')
    const outputData = outputCtx.createImageData(imageData.width, imageData.height)

    // 合并原始图像和mask
    for (let i = 0; i < imageData.data.length; i += 4) {
      const maskAlpha = maskImageData.data[i + 3]

      // 复制RGB通道
      outputData.data[i] = imageData.data[i]
      outputData.data[i + 1] = imageData.data[i + 1]
      outputData.data[i + 2] = imageData.data[i + 2]

      // 应用alpha通道
      outputData.data[i + 3] = maskAlpha > 30 ? maskAlpha : 0
    }

    outputCtx.putImageData(outputData, 0, 0)
  }

  /**
   * 启动抠像
   */
  start() {
    if (this.enabled || this.animationId) return

    this.enabled = true
    if (this.visible) {
      this.animationId = requestAnimationFrame(timestamp => this.processFrame(timestamp))
    }

    console.log('[VideoSegmentationPipeline] 已启动')
  }

  /**
   * 停止抠像
   */
  stop() {
    this.enabled = false
    if (this.animationId) {
      cancelAnimationFrame(this.animationId)
      this.animationId = null
    }

    console.log('[VideoSegmentationPipeline] 已停止')
  }

  /**
   * 切换抠像状态
   */
  toggle() {
    if (this.enabled) {
      this.stop()
    } else {
      this.start()
    }
  }

  /**
   * 释放资源
   */
  dispose() {
    this.stop()

    if (this.observer) {
      this.observer.disconnect()
      this.observer = null
    }

    this.videoElement = null
    this.canvas = null
    this.outputCanvas = null
    this.lastMaskCache = null

    console.log('[VideoSegmentationPipeline] 已释放资源')
  }

  // Getters
  get isRunning() {
    return this.enabled && this.animationId !== null
  }

  get outputStream() {
    return this.outputCanvas?.captureStream(this.fps) || null
  }
}

// 批量管理工具
export class SegmentationPipelineManager {
  constructor() {
    this.pipelines = new Map()
  }

  /**
   * 创建或获取抠像管道
   */
  getOrCreatePipeline(videoElement, options = {}) {
    const key = videoElement.id || `video-${Date.now()}`

    if (!this.pipelines.has(key)) {
      const pipeline = new VideoSegmentationPipeline({
        videoElement,
        ...options
      })
      this.pipelines.set(key, pipeline)
    }

    return this.pipelines.get(key)
  }

  /**
   * 启用所有管道
   */
  enableAll() {
    this.pipelines.forEach(pipeline => pipeline.start())
  }

  /**
   * 禁用所有管道
   */
  disableAll() {
    this.pipelines.forEach(pipeline => pipeline.stop())
  }

  /**
   * 释放所有管道
   */
  disposeAll() {
    this.pipelines.forEach(pipeline => pipeline.dispose())
    this.pipelines.clear()
  }
}

// 全局管理器实例
export const globalSegmentationManager = new SegmentationPipelineManager()
