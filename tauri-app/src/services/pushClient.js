/**
 * Push Client - 实时推送客户端
 *
 * 功能：
 * 1. 抽象推送接口，底层适配Tauri Event和WebSocket两种实现
 * 2. 自动检测运行模式选择最优通道
 * 3. 错误分级判定（safety/critical/minor）
 * 4. ACK确认和重试机制
 * 5. 安全告警优先级最高，不受速率限制
 */

const ERROR_SEVERITY = {
  SAFETY: 'safety',
  CRITICAL: 'critical',
  MINOR: 'minor'
}

const FEEDBACK_TYPE = {
  SAFETY_ALERT: 'safety_alert',
  CRITICAL_ERROR: 'critical_error',
  MINOR_WARNING: 'minor_warning',
  CORRECTION_HINT: 'correction_hint'
}

class CorrectionFeedback {
  constructor(config) {
    this.id = config.id || `feedback_${Date.now()}`
    this.type = config.type || FEEDBACK_TYPE.CORRECTION_HINT
    this.stepId = config.stepId
    this.severity = config.severity || ERROR_SEVERITY.MINOR
    this.message = config.message || ''
    this.correction = config.correction || ''
    this.imageUrl = config.imageUrl || null
    this.timestamp = config.timestamp || Date.now()
    this.seq = config.seq || 0
  }
}

class SafetyAlert {
  constructor(config) {
    this.id = config.id || `alert_${Date.now()}`
    this.type = FEEDBACK_TYPE.SAFETY_ALERT
    this.severity = ERROR_SEVERITY.SAFETY
    this.stepId = config.stepId
    this.message = config.message || ''
    this.correction = config.correction || ''
    this.imageUrl = config.imageUrl || null
    this.timestamp = config.timestamp || Date.now()
    this.seq = config.seq || 0
  }
}

// ============================================================
// Tauri Event 推送适配器
// ============================================================

class TauriEventAdapter {
  constructor() {
    this.eventNamePrefix = 'sop:'
    this.listeners = new Map()
    this._isConnected = false
  }

  async connect() {
    try {
      const { listen } = await import('@tauri-apps/api/event')
      this._tauriListen = listen
      this._isConnected = true
    } catch {
      this._isConnected = false
      console.warn('[PushClient] Tauri API不可用，降级到本地事件')
    }
    return this._isConnected
  }

  async subscribe(eventType, callback) {
    const eventName = `${this.eventNamePrefix}${eventType}`
    if (this._tauriListen) {
      const unlisten = await this._tauriListen(eventName, (event) => {
        callback(event.payload)
      })
      this.listeners.set(eventName, unlisten)
    } else {
      if (!this.listeners.has(eventName)) {
        this.listeners.set(eventName, [])
      }
      this.listeners.get(eventName).push(callback)
    }
  }

  async publish(eventType, data) {
    const eventName = `${this.eventNamePrefix}${eventType}`
    if (this._tauriListen) {
      const { emit } = await import('@tauri-apps/api/event')
      await emit(eventName, data)
    } else {
      const callbacks = this.listeners.get(eventName) || []
      callbacks.forEach(cb => cb(data))
    }
  }

  disconnect() {
    this.listeners.forEach((unlisten) => {
      if (typeof unlisten === 'function') {
        unlisten()
      }
    })
    this.listeners.clear()
    this._isConnected = false
  }

  isConnected() {
    return this._isConnected
  }
}

// ============================================================
// WebSocket 推送适配器
// ============================================================

class WebSocketAdapter {
  constructor(url) {
    this.url = url
    this.ws = null
    this._isConnected = false
    this.reconnectAttempts = 0
    this.maxReconnectAttempts = 5
    this.reconnectDelay = 2000
    this.messageQueue = []
    this.ackCallbacks = new Map()
  }

  connect() {
    return new Promise((resolve, reject) => {
      try {
        this.ws = new WebSocket(this.url)

        this.ws.onopen = () => {
          this._isConnected = true
          this.reconnectAttempts = 0
          this._flushQueue()
          resolve(true)
        }

        this.ws.onclose = () => {
          this._isConnected = false
          this._attemptReconnect()
        }

        this.ws.onerror = (err) => {
          this._isConnected = false
          reject(err)
        }

        this.ws.onmessage = (event) => {
          const msg = JSON.parse(event.data)
          if (msg.type === 'ACK') {
            const cb = this.ackCallbacks.get(msg.seq)
            if (cb) {
              cb(true)
              this.ackCallbacks.delete(msg.seq)
            }
          }
        }
      } catch (err) {
        reject(err)
      }
    })
  }

  send(data) {
    return new Promise((resolve, reject) => {
      if (!this._isConnected) {
        this.messageQueue.push({ data, resolve, reject })
        return
      }

      const seq = data.seq || Date.now()
      data.seq = seq

      const timeout = setTimeout(() => {
        this.ackCallbacks.delete(seq)
        reject(new Error('ACK超时'))
      }, 1000)

      this.ackCallbacks.set(seq, (success) => {
        clearTimeout(timeout)
        if (success) {
          resolve(true)
        } else {
          reject(new Error('ACK失败'))
        }
      })

      this.ws.send(JSON.stringify(data))
    })
  }

  _flushQueue() {
    while (this.messageQueue.length > 0) {
      const { data, resolve, reject } = this.messageQueue.shift()
      this.send(data).then(resolve).catch(reject)
    }
  }

  _attemptReconnect() {
    if (this.reconnectAttempts >= this.maxReconnectAttempts) {
      console.warn('[PushClient] WebSocket重连次数已达上限')
      return
    }
    this.reconnectAttempts++
    setTimeout(() => {
      this.connect().catch(() => {})
    }, this.reconnectDelay * this.reconnectAttempts)
  }

  disconnect() {
    if (this.ws) {
      this.ws.close()
      this.ws = null
    }
    this._isConnected = false
    this.messageQueue = []
    this.ackCallbacks.clear()
  }

  isConnected() {
    return this._isConnected
  }
}

// ============================================================
// 错误分级判定器
// ============================================================

class ErrorSeverityClassifier {
  static classify(violation, scoringConfig) {
    if (violation.type === 'SAFETY_VIOLATION' || violation.veto) {
      return ERROR_SEVERITY.SAFETY
    }

    if (violation.type === 'OPERATION_IMPROPER' || violation.deductionValue >= 15) {
      return ERROR_SEVERITY.CRITICAL
    }

    if (violation.type === 'SEQUENCE_ERROR' || violation.deviationExceeded) {
      return ERROR_SEVERITY.CRITICAL
    }

    return ERROR_SEVERITY.MINOR
  }

  static toFeedbackType(severity) {
    switch (severity) {
      case ERROR_SEVERITY.SAFETY:
        return FEEDBACK_TYPE.SAFETY_ALERT
      case ERROR_SEVERITY.CRITICAL:
        return FEEDBACK_TYPE.CRITICAL_ERROR
      case ERROR_SEVERITY.MINOR:
      default:
        return FEEDBACK_TYPE.MINOR_WARNING
    }
  }
}

// ============================================================
// 推送客户端主入口
// ============================================================

export class PushClient {
  constructor(options = {}) {
    this.mode = options.mode || 'auto'
    this.wsUrl = options.wsUrl || null
    this.adapter = null
    this.seqCounter = 0
    this.retryLimit = 3
    this.retryDelay = 200
    this.pendingAcks = new Map()
    this._messageHandlers = new Map()
    this._connected = false
  }

  async connect() {
    if (this.mode === 'websocket' && this.wsUrl) {
      this.adapter = new WebSocketAdapter(this.wsUrl)
    } else if (this.mode === 'tauri') {
      this.adapter = new TauriEventAdapter()
    } else {
      const tauriAdapter = new TauriEventAdapter()
      const tauriConnected = await tauriAdapter.connect()
      if (tauriConnected) {
        this.adapter = tauriAdapter
        this.mode = 'tauri'
      } else if (this.wsUrl) {
        this.adapter = new WebSocketAdapter(this.wsUrl)
        this.mode = 'websocket'
        try {
          await this.adapter.connect()
        } catch {
          this.adapter = tauriAdapter
          this.mode = 'tauri'
        }
      } else {
        this.adapter = tauriAdapter
        this.mode = 'tauri'
      }
    }

    if (this.mode === 'websocket' && this.adapter instanceof WebSocketAdapter) {
      try {
        await this.adapter.connect()
      } catch (err) {
        console.warn('[PushClient] WebSocket连接失败，降级到Tauri Event', err.message)
        this.adapter = new TauriEventAdapter()
        await this.adapter.connect()
        this.mode = 'tauri'
      }
    }

    this._connected = this.adapter.isConnected()
    return this._connected
  }

  async push(feedback) {
    feedback.seq = ++this.seqCounter

    if (feedback.severity === ERROR_SEVERITY.SAFETY) {
      return this._pushWithPriority(feedback)
    }

    return this._pushWithRetry(feedback)
  }

  async _pushWithPriority(feedback) {
    try {
      if (this.adapter instanceof TauriEventAdapter) {
        await this.adapter.publish('safety-alert', feedback)
      } else {
        await this.adapter.send({ type: 'SAFETY_ALERT', payload: feedback })
      }
      return { success: true, seq: feedback.seq }
    } catch (err) {
      console.error('[PushClient] 安全告警推送失败:', err.message)
      return { success: false, error: err.message, seq: feedback.seq }
    }
  }

  async _pushWithRetry(feedback) {
    const eventType = ErrorSeverityClassifier.toFeedbackType(feedback.severity)

    for (let attempt = 0; attempt < this.retryLimit; attempt++) {
      try {
        if (this.adapter instanceof TauriEventAdapter) {
          await this.adapter.publish(eventType.replace(/_/g, '-'), feedback)
        } else {
          await this.adapter.send({ type: eventType, payload: feedback })
        }
        return { success: true, seq: feedback.seq }
      } catch (err) {
        if (attempt < this.retryLimit - 1) {
          await new Promise(r => setTimeout(r, this.retryDelay))
        }
      }
    }

    console.warn(`[PushClient] 推送失败，已重试${this.retryLimit}次: ${feedback.message}`)
    return { success: false, error: '重试次数耗尽', seq: feedback.seq }
  }

  onMessage(eventType, handler) {
    if (!this._messageHandlers.has(eventType)) {
      this._messageHandlers.set(eventType, [])
    }
    this._messageHandlers.get(eventType).push(handler)

    if (this.adapter instanceof TauriEventAdapter) {
      this.adapter.subscribe(eventType.replace(/_/g, '-'), handler)
    }
  }

  disconnect() {
    if (this.adapter) {
      this.adapter.disconnect()
    }
    this._connected = false
    this._messageHandlers.clear()
    this.pendingAcks.clear()
  }

  isConnected() {
    return this._connected
  }

  getMode() {
    return this.mode
  }
}

export { CorrectionFeedback, SafetyAlert, ErrorSeverityClassifier, TauriEventAdapter, WebSocketAdapter, ERROR_SEVERITY, FEEDBACK_TYPE }

export default {
  PushClient,
  CorrectionFeedback,
  SafetyAlert,
  ErrorSeverityClassifier,
  TauriEventAdapter,
  WebSocketAdapter,
  ERROR_SEVERITY,
  FEEDBACK_TYPE
}
