/**
 * 真实检测服务
 *
 * 替代MockDetectionService
 * 从真实摄像头视频流中检测SOP事件
 */

import { VideoStreamProcessor } from './videoStreamProcessor'
import { EventRecognizer } from './eventRecognizer'

export class RealDetectionService {
  constructor(videoElement, sopDefinition) {
    this.video = videoElement
    this.sop = sopDefinition
    this.currentStepIndex = 0
    this.listeners = []
    this.isRunning = false

    // 子服务
    this.streamProcessor = null
    this.eventRecognizer = null

    // 统计
    this.detectionCount = 0
    this.eventTriggerCount = 0
    this.startTime = null
  }

  /**
   * 初始化服务
   */
  async initialize() {
    console.log('[RealDetectionService] 初始化...')

    // 创建视频流处理器
    this.streamProcessor = new VideoStreamProcessor(this.video, {
      frameRate: 10 // 每秒10帧
    })

    // 创建事件识别器（传入 video 元素，供姿态/手势识别使用）
    this.eventRecognizer = new EventRecognizer({ videoElement: this.video })
    await this.eventRecognizer.initialize()

    // 注册帧处理监听
    this.streamProcessor.on('frame', async (frame) => {
      await this.processFrame(frame)
    })

    console.log('[RealDetectionService] 初始化完成')
  }

  /**
   * 开始检测
   */
  async start() {
    if (this.isRunning) {
      console.warn('[RealDetectionService] 已经在运行中')
      return
    }

    if (!this.video) {
      console.error('[RealDetectionService] video元素未设置')
      return
    }

    // 确保已初始化
    if (!this.streamProcessor || !this.eventRecognizer) {
      await this.initialize()
    }

    this.isRunning = true
    this.startTime = Date.now()
    this.detectionCount = 0
    this.eventTriggerCount = 0

    console.log('[RealDetectionService] 开始检测')

    // 启动视频流处理
    this.streamProcessor.start()
  }

  /**
   * 停止检测
   */
  stop() {
    if (!this.isRunning) {return}

    this.isRunning = false

    if (this.streamProcessor) {
      this.streamProcessor.stop()
    }

    const duration = this.startTime ? Date.now() - this.startTime : 0
    console.log('[RealDetectionService] 停止检测')
    console.log('  - 检测帧数:', this.detectionCount)
    console.log('  - 触发事件数:', this.eventTriggerCount)
    console.log('  - 运行时长:', duration, 'ms')
  }

  /**
   * 处理视频帧
   */
  async processFrame(frame) {
    if (!this.isRunning) {return}

    this.detectionCount++

    // 获取当前步骤
    const currentStep = this.getCurrentStep()
    if (!currentStep || !currentStep.events || currentStep.events.length === 0) {
      return
    }

    // 对当前步骤的每个事件进行识别
    for (const eventDef of currentStep.events) {
      try {
        const result = await this.eventRecognizer.recognizeEvent(frame, eventDef)

        if (result && result.detected && result.confidence >= eventDef.confidence) {
          // 触发事件
          this.eventTriggerCount++

          const event = {
            id: `event_${this.eventTriggerCount}_${Date.now()}`,
            type: eventDef.type,
            signal: eventDef.signal,
            confidence: result.confidence,
            parameters: {
              ...eventDef.parameters,
              detection: result
            },
            timestamp: Date.now()
          }

          console.log(`[RealDetectionService] ✓ 检测到事件: ${event.signal} (置信度: ${event.confidence.toFixed(2)})`)

          // 通知监听器
          this.listeners.forEach(listener => {
            try {
              listener(event)
            } catch (error) {
              console.error('[RealDetectionService] 监听器执行失败:', error)
            }
          })
        }
      } catch (error) {
        console.error(`[RealDetectionService] 事件识别失败 (${eventDef.signal}):`, error)
      }
    }
  }

  /**
   * 获取当前步骤
   */
  getCurrentStep() {
    if (!this.sop || !this.sop.steps) {return null}
    return this.sop.steps[this.currentStepIndex] || null
  }

  /**
   * 设置当前步骤索引
   */
  setCurrentStepIndex(index) {
    this.currentStepIndex = index
    console.log('[RealDetectionService] 当前步骤索引:', index)
  }

  /**
   * 注册事件监听器
   */
  onEventDetected(callback) {
    this.listeners.push(callback)
    return () => {
      const index = this.listeners.indexOf(callback)
      if (index >= 0) {
        this.listeners.splice(index, 1)
      }
    }
  }

  /**
   * 获取最近的事件（兼容MockDetectionService接口）
   */
  getRecentEvents() {
    return [] // 真实服务不需要这个
  }

  /**
   * 设置当前步骤事件（兼容MockDetectionService接口）
   */
  setCurrentStepEvents(events) {
    // 真实服务不需要这个，事件从SOP定义获取
  }

  /**
   * 手动触发事件（用于测试）
   */
  triggerEvent(eventDef) {
    const event = {
      id: `manual_event_${Date.now()}`,
      type: eventDef.type,
      signal: eventDef.signal,
      confidence: eventDef.confidence,
      parameters: eventDef.parameters,
      timestamp: Date.now(),
      manual: true
    }

    console.log('[RealDetectionService] 手动触发事件:', event.signal)

    this.listeners.forEach(listener => {
      try {
        listener(event)
      } catch (error) {
        console.error('[RealDetectionService] 监听器执行失败:', error)
      }
    })
  }

  /**
   * 获取统计信息
   */
  getStats() {
    return {
      isRunning: this.isRunning,
      detectionCount: this.detectionCount,
      eventTriggerCount: this.eventTriggerCount,
      duration: this.startTime ? Date.now() - this.startTime : 0,
      currentStepIndex: this.currentStepIndex,
      videoReady: this.video?.readyState >= 2
    }
  }

  /**
   * 清空事件（兼容接口）
   */
  clearEvents() {
    // 真实服务不需要
  }

  /**
   * 销毁服务
   */
  destroy() {
    this.stop()
    this.listeners = []

    if (this.streamProcessor) {
      this.streamProcessor.destroy()
      this.streamProcessor = null
    }

    if (this.eventRecognizer) {
      this.eventRecognizer.destroy()
      this.eventRecognizer = null
    }
  }
}

export default RealDetectionService
