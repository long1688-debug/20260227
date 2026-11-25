/**
 * Mock Detection Service - 模拟检测服务
 *
 * 用于演示和测试SOP功能，模拟AI检测事件的产生
 * 实际项目中应该替换为真实的AI检测服务
 */

export class MockDetectionService {
  constructor() {
    this.eventQueue = []
    this.listeners = []
    this.isRunning = false
    this.currentStepEvents = []
    this.autoDetectInterval = null
  }

  // 设置当前步骤需要检测的事件
  setCurrentStepEvents(events) {
    this.currentStepEvents = events || []
    console.log('[MockDetection] 设置当前步骤事件:', events?.map(e => e.signal))
  }

  // 开始自动检测模拟
  startAutoDetection() {
    if (this.isRunning) {return}

    this.isRunning = true
    console.log('[MockDetection] 开始自动检测模拟')

    // 每3秒模拟检测到一个事件
    this.autoDetectInterval = setInterval(() => {
      if (this.currentStepEvents.length > 0) {
        // 随机选择一个事件进行模拟检测
        const eventToDetect = this.currentStepEvents[
          Math.floor(Math.random() * this.currentStepEvents.length)
        ]

        if (eventToDetect) {
          this.simulateEventDetection(eventToDetect)
        }
      }
    }, 3000)
  }

  // 停止自动检测
  stopAutoDetection() {
    this.isRunning = false
    if (this.autoDetectInterval) {
      clearInterval(this.autoDetectInterval)
      this.autoDetectInterval = null
    }
    console.log('[MockDetection] 停止自动检测模拟')
  }

  // 模拟事件检测
  simulateEventDetection(eventDef) {
    const mockEvent = {
      id: `mock_event_${Date.now()}`,
      type: eventDef.type,
      signal: eventDef.signal,
      confidence: eventDef.confidence + (Math.random() * 0.1 - 0.05), // 添加小幅随机波动
      parameters: eventDef.parameters || {},
      timestamp: Date.now()
    }

    // 确保置信度在合理范围内
    mockEvent.confidence = Math.max(0.5, Math.min(1.0, mockEvent.confidence))

    console.log('[MockDetection] 模拟检测到事件:', mockEvent.signal, '置信度:', mockEvent.confidence.toFixed(2))

    // 触发监听器
    this.listeners.forEach(listener => {
      try {
        listener(mockEvent)
      } catch (error) {
        console.error('[MockDetection] 监听器执行失败:', error)
      }
    })
  }

  // 手动触发事件检测（用于测试）
  triggerEvent(eventDef) {
    this.simulateEventDetection(eventDef)
  }

  // 注册事件监听器
  onEventDetected(callback) {
    this.listeners.push(callback)
    return () => {
      const index = this.listeners.indexOf(callback)
      if (index >= 0) {
        this.listeners.splice(index, 1)
      }
    }
  }

  // 获取最近的事件（兼容SOPExecutor接口）
  getRecentEvents() {
    return this.eventQueue.slice(-10) // 返回最近10个事件
  }

  // 清空事件队列
  clearEvents() {
    this.eventQueue = []
  }

  // 销毁服务
  destroy() {
    this.stopAutoDetection()
    this.listeners = []
    this.eventQueue = []
    this.currentStepEvents = []
  }
}

export default MockDetectionService
