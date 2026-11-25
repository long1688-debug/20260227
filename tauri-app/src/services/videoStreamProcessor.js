/**
 * 视频流处理器
 *
 * 从video元素提取帧，按指定帧率处理
 * 用于SOP实时检测
 */

export class VideoStreamProcessor {
  constructor(videoElement, options = {}) {
    this.video = videoElement
    this.frameRate = options.frameRate || 10 // 默认每秒10帧
    this.isProcessing = false
    this.lastFrameTime = 0
    this.frameCount = 0
    this.listeners = new Map()
    this.canvas = null
    this.ctx = null
  }

  /**
   * 开始处理视频流
   */
  start() {
    if (this.isProcessing) {
      console.warn('[VideoStreamProcessor] 已经在处理中')
      return
    }

    if (!this.video) {
      console.error('[VideoStreamProcessor] video元素未设置')
      return
    }

    // 创建canvas用于帧提取
    this.canvas = document.createElement('canvas')
    this.canvas.width = this.video.videoWidth || 640
    this.canvas.height = this.video.videoHeight || 480
    this.ctx = this.canvas.getContext('2d', { willReadFrequently: true })

    this.isProcessing = true
    this.frameCount = 0
    console.log('[VideoStreamProcessor] 开始处理视频流，帧率:', this.frameRate)

    this.processFrame()
  }

  /**
   * 停止处理视频流
   */
  stop() {
    this.isProcessing = false
    console.log('[VideoStreamProcessor] 停止处理，总帧数:', this.frameCount)
  }

  /**
   * 处理单帧
   */
  processFrame() {
    if (!this.isProcessing) {return}

    const now = Date.now()
    const frameInterval = 1000 / this.frameRate

    // 检查是否到达帧间隔
    if (now - this.lastFrameTime >= frameInterval) {
      try {
        // 检查video是否就绪
        if (this.video.readyState >= 2) {
          // 更新canvas尺寸
          if (this.canvas.width !== this.video.videoWidth ||
            this.canvas.height !== this.video.videoHeight) {
            this.canvas.width = this.video.videoWidth
            this.canvas.height = this.video.videoHeight
          }

          // 提取帧
          this.ctx.drawImage(this.video, 0, 0)
          this.frameCount++
          this.lastFrameTime = now

          // 触发帧事件
          this.emit('frame', {
            canvas: this.canvas,
            frameNumber: this.frameCount,
            timestamp: now,
            width: this.canvas.width,
            height: this.canvas.height
          })
        }
      } catch (error) {
        console.error('[VideoStreamProcessor] 帧处理失败:', error)
      }
    }

    // 继续下一帧
    requestAnimationFrame(() => this.processFrame())
  }

  /**
   * 注册事件监听器
   */
  on(event, callback) {
    if (!this.listeners.has(event)) {
      this.listeners.set(event, [])
    }
    this.listeners.get(event).push(callback)
  }

  /**
   * 移除事件监听器
   */
  off(event, callback) {
    if (this.listeners.has(event)) {
      const callbacks = this.listeners.get(event)
      const index = callbacks.indexOf(callback)
      if (index >= 0) {
        callbacks.splice(index, 1)
      }
    }
  }

  /**
   * 触发事件
   */
  emit(event, data) {
    if (this.listeners.has(event)) {
      this.listeners.get(event).forEach(callback => {
        try {
          callback(data)
        } catch (error) {
          console.error(`[VideoStreamProcessor] ${event} 监听器执行失败:`, error)
        }
      })
    }
  }

  /**
   * 获取当前帧率
   */
  getFrameRate() {
    return this.frameRate
  }

  /**
   * 设置帧率
   */
  setFrameRate(rate) {
    this.frameRate = Math.max(1, Math.min(30, rate))
    console.log('[VideoStreamProcessor] 帧率设置为:', this.frameRate)
  }

  /**
   * 获取处理统计
   */
  getStats() {
    return {
      isProcessing: this.isProcessing,
      frameCount: this.frameCount,
      frameRate: this.frameRate,
      videoReady: this.video?.readyState >= 2
    }
  }

  /**
   * 销毁处理器
   */
  destroy() {
    this.stop()
    this.listeners.clear()
    if (this.canvas) {
      this.canvas.width = 0
      this.canvas.height = 0
      this.canvas = null
      this.ctx = null
    }
  }
}

export default VideoStreamProcessor
