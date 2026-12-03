/**
 * 在线增量学习客户端 (L4)
 *
 * 职责:
 * 1. 困难样本识别 — 置信度 ∈ [0.3, 0.7] 的边界样本
 * 2. 上传困难样本到 Python 在线学习服务
 * 3. 定期触发增量训练
 * 4. 状态轮询 + 回调通知
 * 5. 配置管理
 */

import apiService from '@/services/apiService'

const DEFAULT_SERVER_URL = 'http://127.0.0.1:8765'
const DIFFICULT_CONF_MIN = 0.3
const DIFFICULT_CONF_MAX = 0.7
const TRAIN_INTERVAL_MS = 5 * 60 * 1000
const STATUS_POLL_INTERVAL_MS = 5000
const DEGRADED_POLL_INTERVAL_MS = 30000
const MAX_UPLOAD_RATE = 10

class OnlineLearningClient {
  constructor() {
    this.serverUrl = DEFAULT_SERVER_URL
    this.enabled = false
    this.serverAvailable = false
    this.modelLoaded = false
    this.modelPath = null
    this.lastError = ''
    this.lastUploadTime = 0
    this.uploadCount = 0
    this.lastTrainTime = 0
    this.trainTimer = null
    this.statusTimer = null
    this.status = {
      isLearning: false,
      modelLoaded: false,
      bufferSize: 0,
      bufferCapacity: 1000,
      stepCount: 0,
      totalSamplesReceived: 0,
      trainLosses: [],
      valMaps: [],
      baselineMap: null,
      rollbackCount: 0,
    }
    this.onStatusUpdate = null
    this.onTrainComplete = null
    this.onRollback = null
  }

  setServerUrl(url) {
    this.serverUrl = url.replace(/\/$/, '')
  }

  setEnabled(enabled) {
    this.enabled = enabled
    if (enabled) {
      this.startPolling()
      this.startTrainTimer()
    } else {
      this.stopPolling()
      this.stopTrainTimer()
    }
  }

  isDifficultSample(confidence) {
    return confidence >= DIFFICULT_CONF_MIN && confidence <= DIFFICULT_CONF_MAX
  }

  hasDifficultSample(detections) {
    if (!detections || detections.length === 0) { return false }
    return detections.some(d => this.isDifficultSample(d.confidence || d.score || 0))
  }

  async checkServerHealth() {
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/health`, {
        signal: AbortSignal.timeout(3000),
      })
      if (!resp.ok) {
        this.serverAvailable = false
        this.modelLoaded = false
        return false
      }
      const data = await resp.json().catch(() => ({}))
      this.serverAvailable = true
      this.modelLoaded = !!data.model_loaded
      this.modelPath = data.model_path || this.modelPath
      return true
    } catch (_) {
      this.serverAvailable = false
      this.modelLoaded = false
      return false
    }
  }

  getPort() {
    try {
      const u = new URL(this.serverUrl)
      return Number(u.port) || 8765
    } catch (_) {
      return 8765
    }
  }

  async startServer(baseModel = '') {
    try {
      const res = await apiService.post('/api/online-learning/start-service', {
        port: this.getPort(),
        baseModel,
      })
      if (res?.success === false) {
        return { ok: false, message: res.message || '启动服务失败' }
      }
      return { ok: true, alreadyRunning: !!res?.alreadyRunning }
    } catch (e) {
      return { ok: false, message: `无法请求后端启动服务: ${e.message}` }
    }
  }

  async ensureServerAvailable({ autoStart = true, timeoutMs = 25000 } = {}) {
    this.lastError = ''
    if (await this.checkServerHealth()) {
      return { available: true, started: false, modelLoaded: this.modelLoaded }
    }
    if (!autoStart) {
      this.lastError = '在线学习服务未启动'
      return { available: false, started: false, modelLoaded: false }
    }

    const start = await this.startServer()
    if (!start.ok) {
      this.lastError = start.message
      return { available: false, started: false, modelLoaded: false }
    }

    const deadline = Date.now() + timeoutMs
    while (Date.now() < deadline) {
      await new Promise(resolve => setTimeout(resolve, 800))
      if (await this.checkServerHealth()) {
        return { available: true, started: true, modelLoaded: this.modelLoaded }
      }
    }
    this.lastError = `服务启动超时（${this.getPort()} 端口无响应，请检查 Python 环境）`
    return { available: false, started: true, modelLoaded: false }
  }

  async uploadDifficultSample(imageBase64, detections, metadata = {}) {
    if (!this.enabled || !this.serverAvailable) { return false }

    const now = Date.now()
    if (now - this.lastUploadTime < 1000 / MAX_UPLOAD_RATE) { return false }

    const difficultDets = (detections || []).filter(d =>
      this.isDifficultSample(d.confidence || d.score || 0)
    )
    if (difficultDets.length === 0) { return false }

    this.lastUploadTime = now

    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/add-sample`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          image_b64: imageBase64,
          detections: difficultDets.map(d => ({
            label: d.label,
            confidence: d.confidence || d.score || 0,
            bbox: d.bbox,
          })),
          confidence: Math.min(...difficultDets.map(d => d.confidence || d.score || 0.5)),
          image_width: metadata.width || 640,
          image_height: metadata.height || 480,
          mode: metadata.mode || 'detection',
        }),
      })
      if (!resp.ok) { return false }
      const data = await resp.json()
      this.status.bufferSize = data.buffer_size || this.status.bufferSize
      this.status.totalSamplesReceived = data.total_received || this.status.totalSamplesReceived
      this.uploadCount++
      return true
    } catch (_) {
      return false
    }
  }

  async triggerTrainStep(batchSize = 32, miniEpochs = 1) {
    if (!this.serverAvailable) { return null }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/train-step`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ batch_size: batchSize, mini_epochs: miniEpochs }),
      })
      const data = await resp.json()

      if (!resp.ok) {
        this.lastError = data?.detail || data?.message || `训练请求失败 (${resp.status})`
        return { status: 'error', message: this.lastError }
      }

      if (data.status === 'trained') {
        this.status.stepCount = data.step_count
        this.lastTrainTime = Date.now()
        if (this.onTrainComplete) { this.onTrainComplete(data) }
      } else if (data.status === 'rolled_back') {
        if (this.onRollback) { this.onRollback(data) }
      }

      return data
    } catch (_) {
      return null
    }
  }

  async exportModel(outputPath) {
    if (!this.serverAvailable) { return null }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/export`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ output_path: outputPath }),
      })
      const data = await resp.json().catch(() => ({}))
      if (!resp.ok) {
        return { status: 'error', message: data?.detail || `导出失败 (${resp.status})` }
      }
      return data
    } catch (_) {
      return null
    }
  }

  async startLearning() {
    if (!this.serverAvailable) { return false }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/start`, { method: 'POST' })
      return resp.ok
    } catch (_) {
      return false
    }
  }

  async stopLearning() {
    if (!this.serverAvailable) { return false }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/stop`, { method: 'POST' })
      return resp.ok
    } catch (_) {
      return false
    }
  }

  async loadModel(modelPath) {
    if (!this.serverAvailable) { return false }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/load-model?model_path=${encodeURIComponent(modelPath)}`, {
        method: 'POST',
      })
      return resp.ok
    } catch (_) {
      return false
    }
  }

  async setConfig(config) {
    if (!this.serverAvailable) { return false }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/config`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(config),
      })
      return resp.ok
    } catch (_) {
      return false
    }
  }

  async resetBuffer() {
    if (!this.serverAvailable) { return false }
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/reset`, { method: 'POST' })
      return resp.ok
    } catch (_) {
      return false
    }
  }

  startPolling() {
    if (this.statusTimer) { clearInterval(this.statusTimer) }
    this.checkServerHealth()
    this.statusTimer = setInterval(async () => {
      await this.checkServerHealth()
      if (this.serverAvailable) {
        await this.pollStatus()
      }
    }, this.serverAvailable ? STATUS_POLL_INTERVAL_MS : DEGRADED_POLL_INTERVAL_MS)
  }

  stopPolling() {
    if (this.statusTimer) {
      clearInterval(this.statusTimer)
      this.statusTimer = null
    }
  }

  async pollStatus() {
    try {
      const resp = await fetch(`${this.serverUrl}/online-learning/status`)
      const data = await resp.json()
      this.modelLoaded = !!data.model_loaded
      this.modelPath = data.model_path || this.modelPath
      this.status = {
        isLearning: data.is_learning,
        modelLoaded: data.model_loaded,
        modelPath: data.model_path,
        bufferSize: data.buffer_size,
        bufferCapacity: data.buffer_capacity,
        stepCount: data.step_count,
        totalSamplesReceived: data.total_samples_received,
        trainLosses: data.train_losses || [],
        valMaps: data.val_maps || [],
        baselineMap: data.baseline_map,
        rollbackCount: data.rollback_count,
        lastTrainTime: data.last_train_time,
        lastExportPath: data.last_export_path,
        config: data.config,
      }
      if (this.onStatusUpdate) { this.onStatusUpdate(this.status) }
    } catch (_) {
      this.serverAvailable = false
    }
  }

  startTrainTimer() {
    if (this.trainTimer) { clearInterval(this.trainTimer) }
    this.trainTimer = setInterval(async () => {
      if (!this.enabled || !this.serverAvailable) { return }
      if (this.status.bufferSize >= 32) {
        await this.triggerTrainStep()
      }
    }, TRAIN_INTERVAL_MS)
  }

  stopTrainTimer() {
    if (this.trainTimer) {
      clearInterval(this.trainTimer)
      this.trainTimer = null
    }
  }

  getStats() {
    return {
      ...this.status,
      serverAvailable: this.serverAvailable,
      modelLoaded: this.modelLoaded,
      modelPath: this.modelPath,
      lastError: this.lastError,
      uploadCount: this.uploadCount,
      enabled: this.enabled,
    }
  }

  destroy() {
    this.stopPolling()
    this.stopTrainTimer()
  }
}

let _instance = null

export function getOnlineLearningClient() {
  if (!_instance) {
    _instance = new OnlineLearningClient()
  }
  return _instance
}

export { OnlineLearningClient, DIFFICULT_CONF_MIN, DIFFICULT_CONF_MAX }
