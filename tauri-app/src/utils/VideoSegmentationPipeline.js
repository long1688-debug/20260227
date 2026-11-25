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
    this.fps = options.fps ?? 30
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

    // mask 层：只在新的推理结果到达时重绘一次，之后每一帧由 GPU 合成复用
    this.maskCanvas = document.createElement('canvas')
    this.maskCtx = this.maskCanvas.getContext('2d')
    this.hasMask = false
    // 是否有推理在飞行中：推理期间渲染循环继续跑，不阻塞输出
    this.isInferring = false

    // 掩码时间平滑与边缘羽化
    this.previousMaskBuffer = null
    this.featherCanvas = document.createElement('canvas')
    this.featherCtx = this.featherCanvas.getContext('2d')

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
    if (!this.videoElement) {return { width: 512, height: 512 }}

    const { videoWidth, videoHeight } = this.videoElement
    if (videoWidth === 0 || videoHeight === 0) {return { width: 512, height: 512 }}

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
    if (!this.enabled || !this.visible || !this.videoElement) {return}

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
        this.maskCanvas.width = resolution.width
        this.maskCanvas.height = resolution.height
        this.outputCanvas.width = resolution.width
        this.outputCanvas.height = resolution.height
        this.currentResolution = resolution
        this.hasMask = false // 尺寸变化后旧 mask 不再匹配，等待下一次推理结果
      }

      // 绘制视频帧到中转画布
      const ctx = this.canvas.getContext('2d')
      ctx.drawImage(this.videoElement, 0, 0, resolution.width, resolution.height)

      // 输出：当前帧 × 最新 mask，全部走 GPU 合成，每一帧都更新。
      // 关键修复：旧实现只有在推理返回时才写输出画布，而单次推理要 700ms+，
      // 输出长期静止在 ~1fps，看上去画面严重卡顿；改成每帧合成后人物保持流畅，
      // mask 滞后只影响边缘贴合度。
      this.renderOutput()

      // 只在上一次推理结束后才做 GPU→CPU 读回（最贵的一步），且推理不阻塞渲染循环
      if (!this.isInferring) {
        const imageData = ctx.getImageData(0, 0, resolution.width, resolution.height)
        this.isInferring = true
        this.runInference(imageData)
          .catch((error) => {
            console.error('[VideoSegmentationPipeline] 推理失败:', error)
          })
          .finally(() => {
            this.isInferring = false
          })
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
   * 执行一次推理：写入 mask 层供后续每一帧复用。
   * 以 Promise 方式运行，不阻塞 requestAnimationFrame 渲染循环。
   * @param {ImageData} imageData - 待分割的帧
   */
  async runInference(imageData) {
    if (!gpuSemaphore) {return} // 信号量尚未初始化，下一帧再试

    // 获取GPU信号量
    await gpuSemaphore.acquire()
    try {
      // 调用分割算法
      const maskImageData = await segmentPerson(imageData)

      if (maskImageData) {
        this.lastMaskCache = maskImageData
        // 目标尺寸取「当前」mask 层尺寸：推理期间若分辨率变了，
        // 尺寸不匹配会直接放弃这次结果，避免旧 mask 错位写入新画布
        this.writeMaskLayer(maskImageData, this.maskCanvas.width, this.maskCanvas.height, 30)
      }
    } finally {
      // 释放GPU信号量
      await gpuSemaphore.release()
    }
  }

  /**
   * 把最新一次推理得到的 mask 写入 mask 层（阈值在写入时一次性完成）
   * @param {ImageData} maskImageData
   * @param {number} targetW
   * @param {number} targetH
   * @param {number} threshold - 不大于该值的像素视为背景
   * @returns {boolean} 是否成功写入（尺寸不匹配时返回 false）
   */
  writeMaskLayer(maskImageData, targetW, targetH, threshold = 30) {
    if (!maskImageData || maskImageData.width !== targetW || maskImageData.height !== targetH) {
      return false
    }

    // 直接写入 mask 层 — segmentPerson 已返回 RGBA 格式掩码
    this.maskCtx.putImageData(maskImageData, 0, 0)

    // GPU 边缘羽化 — 一次 blur 即可
    if (this.featherCanvas.width !== targetW || this.featherCanvas.height !== targetH) {
      this.featherCanvas.width = targetW
      this.featherCanvas.height = targetH
    }
    this.featherCtx.filter = 'blur(3px)'
    this.featherCtx.clearRect(0, 0, targetW, targetH)
    this.featherCtx.drawImage(this.maskCanvas, 0, 0)
    this.maskCtx.clearRect(0, 0, targetW, targetH)
    this.maskCtx.drawImage(this.featherCanvas, 0, 0)

    this.hasMask = true
    return true
  }

  /**
   * 输出一帧：中转画布上的当前视频帧按 mask 裁剪，全部由 GPU 完成
   * （替代旧的每帧 23 万像素 CPU 循环）
   */
  renderOutput() {
    if (!this.outputCanvas) {return}

    const outputCtx = this.outputCanvas.getContext('2d')
    outputCtx.clearRect(0, 0, this.canvas.width, this.canvas.height)
    outputCtx.drawImage(this.canvas, 0, 0)

    if (this.hasMask) {
      outputCtx.globalCompositeOperation = 'destination-in'
      outputCtx.drawImage(this.maskCanvas, 0, 0)
      outputCtx.globalCompositeOperation = 'source-over'
    }
  }

  /**
   * 启动抠像
   */
  start() {
    if (this.enabled || this.animationId) {return}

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
    this.maskCanvas = null
    this.maskCtx = null
    this.hasMask = false
    this.isInferring = false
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
