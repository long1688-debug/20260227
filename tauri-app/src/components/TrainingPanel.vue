<template>
  <div class="training-panel">
    <div class="panel-header">
      <h4>模型训练与热更新</h4>
      <button
        class="toggle-btn"
        @click="expanded = !expanded"
      >
        {{ expanded ? '▼' : '▶' }}
      </button>
    </div>

    <div
      v-if="expanded"
      class="panel-body"
    >
      <div class="config-row">
        <label class="config-label">模型类型</label>
        <select
          v-model="config.modelType"
          class="config-select"
        >
          <option value="yolo">
            YOLO 检测
          </option>
          <option value="pose">
            RTMPose 姿态
          </option>
        </select>
      </div>

      <div class="config-row">
        <label class="config-label">训练轮数</label>
        <input
          v-model.number="config.epochs"
          type="number"
          min="10"
          max="200"
          class="config-input"
        >
      </div>

      <div class="config-row">
        <label class="config-label">学习率</label>
        <input
          v-model.number="config.lr"
          type="number"
          step="0.0001"
          min="0.00001"
          max="0.01"
          class="config-input"
        >
      </div>

      <div class="config-row">
        <label class="config-label">反馈样本</label>
        <span class="sample-info">{{ feedbackStats.total }} 个</span>
      </div>

      <div class="action-row">
        <button
          class="train-btn"
          :disabled="training.status === 'running' || feedbackStats.total < 10"
          @click="startTraining"
        >
          {{ training.status === 'running' ? '训练中...' : '开始训练' }}
        </button>
        <button
          v-if="training.status === 'running'"
          class="cancel-btn"
          @click="training.status = 'cancelled'"
        >
          取消
        </button>
      </div>

      <div
        v-if="training.status === 'running'"
        class="progress-area"
      >
        <div class="progress-bar">
          <div
            class="progress-fill"
            :style="{ width: training.progress + '%' }"
          />
        </div>
        <div class="progress-text">
          {{ training.progress }}%
        </div>
        <div
          v-if="training.output.length > 0"
          class="log-area"
        >
          <div
            v-for="(line, i) in training.output.slice(-5)"
            :key="i"
            class="log-line"
          >
            {{ line.raw || line.status || line.error || JSON.stringify(line) }}
          </div>
        </div>
      </div>

      <div
        v-if="training.status === 'done'"
        class="result-area"
      >
        <div class="success-msg">
          训练完成!
        </div>
        <div
          v-if="training.result?.metrics"
          class="metrics"
        >
          <span>mAP: {{ (training.result.metrics.map * 100).toFixed(1) }}%</span>
          <span>P: {{ (training.result.metrics.precision * 100).toFixed(1) }}%</span>
          <span>R: {{ (training.result.metrics.recall * 100).toFixed(1) }}%</span>
        </div>
        <button
          class="reload-btn"
          @click="reloadModel"
        >
          热重载模型
        </button>
      </div>

      <div
        v-if="versions.length > 0"
        class="versions-area"
      >
        <div class="section-title">
          模型版本
        </div>
        <div
          v-for="v in versions"
          :key="v.version"
          class="version-item"
        >
          <span class="ver-num">v{{ v.version }}</span>
          <span
            class="ver-status"
            :class="v.status"
          >{{ v.status }}</span>
          <span class="ver-date">{{ v.created_at?.slice(0, 10) }}</span>
          <span
            v-if="v.metrics?.map"
            class="ver-map"
          >mAP {{ (v.metrics.map * 100).toFixed(1) }}%</span>
          <button
            v-if="v.status !== 'active'"
            class="rollback-btn"
            @click="rollback(v.version)"
          >
            回滚
          </button>
        </div>
      </div>

      <!-- L4: 在线增量学习 -->
      <div class="online-learning-area">
        <div class="section-title">
          在线增量学习 (L4)
          <label class="ol-switch">
            <input
              v-model="online.enabled"
              type="checkbox"
              @change="toggleOnlineLearning"
            >
            <span class="ol-slider" />
          </label>
        </div>

        <div
          v-if="online.enabled"
          class="ol-body"
        >
          <div class="ol-status-row">
            <span
              class="ol-status-dot"
              :class="{
                ok: online.serverAvailable && online.modelLoaded,
                warn: online.serverAvailable && !online.modelLoaded,
                no: !online.serverAvailable
              }"
            />
            <span class="ol-status-text">{{ onlineStatusText }}</span>
            <button
              v-if="!online.serverAvailable"
              class="ol-start-btn"
              :disabled="online.starting"
              @click="startOnlineService"
            >
              {{ online.starting ? '启动中…' : '启动服务' }}
            </button>
            <span class="ol-buffer">Buffer: {{ online.bufferSize }}/{{ online.bufferCapacity }}</span>
          </div>

          <div
            v-if="online.serverAvailable && !online.modelLoaded"
            class="ol-hint"
          >
            服务已启动，但基础模型 (.pt) 未加载，增量训练暂不可用
          </div>
          <div
            v-else-if="!online.serverAvailable && online.lastError"
            class="ol-hint ol-hint-error"
          >
            {{ online.lastError }}
          </div>

          <div class="ol-config-row">
            <label class="ol-label">服务地址</label>
            <input
              v-model="online.serverUrl"
              type="text"
              class="ol-input"
              @blur="updateServerUrl"
            >
          </div>

          <div class="ol-config-row">
            <label class="ol-label">学习率</label>
            <input
              v-model.number="online.lr"
              type="number"
              step="0.00001"
              min="0.000001"
              max="0.001"
              class="ol-input"
              @change="updateOnlineConfig"
            >
          </div>

          <div class="ol-config-row">
            <label class="ol-label">批次大小</label>
            <input
              v-model.number="online.batchSize"
              type="number"
              min="8"
              max="128"
              class="ol-input"
              @change="updateOnlineConfig"
            >
          </div>

          <div class="ol-stats-row">
            <span>步数: {{ online.stepCount }}</span>
            <span>上传: {{ online.uploadCount }}</span>
            <span
              v-if="online.rollbackCount > 0"
              class="ol-rollback"
            >回滚: {{ online.rollbackCount }}</span>
          </div>

          <div
            v-if="online.trainLosses.length > 0"
            class="ol-loss-chart"
          >
            <div class="ol-chart-title">
              Loss 曲线
            </div>
            <svg
              class="ol-svg"
              :viewBox="`0 0 100 ${Math.max(40, online.trainLosses.length)}`"
              preserveAspectRatio="none"
            >
              <polyline
                :points="lossChartPoints"
                fill="none"
                stroke="#818cf8"
                stroke-width="0.5"
              />
            </svg>
          </div>

          <div class="ol-action-row">
            <button
              class="ol-btn"
              :disabled="!online.serverAvailable || !online.modelLoaded"
              @click="triggerTrainStep"
            >
              手动训练
            </button>
            <button
              class="ol-btn"
              :disabled="!online.serverAvailable || !online.modelLoaded || online.stepCount === 0"
              @click="exportOnlineModel"
            >
              导出 ONNX
            </button>
            <button
              class="ol-btn ol-btn-warn"
              :disabled="!online.serverAvailable"
              @click="resetBuffer"
            >
              清空 Buffer
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import apiService from '@/services/apiService'
import { useVisionStore } from '@/stores/visionStore'
import { useFeedbackStore } from '@/stores/feedbackStore'

const visionStore = useVisionStore()
const feedbackStore = useFeedbackStore()

const expanded = ref(false)
const config = reactive({
  modelType: 'yolo',
  epochs: 50,
  lr: 0.001,
})
const training = reactive({
  status: 'idle',
  progress: 0,
  output: [],
  result: null,
  trainingId: null,
})
const versions = ref([])

const feedbackStats = computed(() => feedbackStore.stats)

// L4: 在线学习状态
const online = reactive({
  enabled: false,
  serverAvailable: false,
  modelLoaded: false,
  lastError: '',
  starting: false,
  serverUrl: 'http://127.0.0.1:8765',
  bufferSize: 0,
  bufferCapacity: 1000,
  stepCount: 0,
  uploadCount: 0,
  rollbackCount: 0,
  trainLosses: [],
  lr: 0.0001,
  batchSize: 32,
})

const onlineStatusText = computed(() => {
  if (online.starting) {return '正在启动服务…'}
  if (!online.serverAvailable) {return '服务未连接'}
  return online.modelLoaded ? '服务已连接（模型已加载）' : '服务已连接（模型未加载）'
})

const lossChartPoints = computed(() => {
  if (online.trainLosses.length === 0) {return ''}
  const maxLoss = Math.max(...online.trainLosses, 0.001)
  const minLoss = Math.min(...online.trainLosses, 0)
  const range = maxLoss - minLoss || 0.001
  return online.trainLosses.map((loss, i) => {
    const x = (i / Math.max(online.trainLosses.length - 1, 1)) * 100
    const y = 40 - ((loss - minLoss) / range) * 35
    return `${x.toFixed(1)},${y.toFixed(1)}`
  }).join(' ')
})

let onlinePollTimer = null

let pollTimer = null

async function startTraining() {
  if (feedbackStats.value.total < 10) {
    ElMessage.warning('反馈样本不足 10 个，请先标注更多数据')
    return
  }

  training.status = 'running'
  training.progress = 0
  training.output = []
  training.result = null

  try {
    const resp = await apiService.post('/api/training/start', {
      modelType: config.modelType,
      epochs: config.epochs,
      lr: config.lr,
      feedbackDir: 'feedback',
      baseModel: config.modelType === 'yolo' ? 'yolox_s.onnx' : 'rtmpose-t.onnx',
      output: `model_v${Date.now()}.onnx`,
    })
    training.trainingId = resp.trainingId || resp.data?.trainingId
    pollStatus()
  } catch (e) {
    ElMessage.error('启动训练失败: ' + e.message)
    training.status = 'failed'
  }
}

function pollStatus() {
  if (pollTimer) {clearInterval(pollTimer)}
  pollTimer = setInterval(async () => {
    if (training.status !== 'running') {
      clearInterval(pollTimer)
      return
    }
    try {
      const resp = await apiService.get(`/api/training/${training.trainingId}`)
      const data = resp.data || resp
      training.status = data.status
      training.progress = data.progress || (data.status === 'done' ? 100 : 0)
      training.output = data.output || []
      if (data.result) {training.result = data.result}
      if (data.status === 'done' || data.status === 'failed') {
        clearInterval(pollTimer)
        if (data.status === 'done') {
          ElMessage.success('训练完成!')
          loadVersions()
        }
      }
    } catch (e) {
      console.warn('轮询训练状态失败:', e)
    }
  }, 3000)
}

async function reloadModel() {
  try {
    if (config.modelType === 'yolo') {
      await visionStore.reloadYoloModel()
      ElMessage.success('YOLO 模型已热重载')
    } else {
      const { invoke } = await import('@tauri-apps/api/core')
      const modelDir = await invoke('get_active_model_path', { name: 'rtmpose' })
      await visionStore.reloadPoseModel(modelDir)
      ElMessage.success('姿态模型已热重载')
    }
  } catch (e) {
    ElMessage.error('热重载失败: ' + e.message)
  }
}

async function loadVersions() {
  try {
    const name = config.modelType === 'yolo' ? 'yolox_s' : 'rtmpose'
    versions.value = await visionStore.getModelVersions(name)
  } catch (e) {
    console.warn('加载版本失败:', e)
  }
}

async function rollback(version) {
  try {
    const name = config.modelType === 'yolo' ? 'yolox_s' : 'rtmpose'
    await visionStore.rollbackModel(name, version)
    ElMessage.success(`已回滚到 v${version}`)
    await loadVersions()
    await reloadModel()
  } catch (e) {
    ElMessage.error('回滚失败: ' + e.message)
  }
}

onMounted(() => {
  feedbackStore.loadFromLocalStorage()
  loadVersions()
})

// ============ L4: 在线增量学习 ============

async function toggleOnlineLearning() {
  if (online.enabled) {
    online.starting = true
    try {
      const ok = await visionStore.enableOnlineLearning(online.serverUrl)
      online.serverAvailable = ok
      refreshOnlineStats()
      if (ok) {
        if (online.modelLoaded) {
          ElMessage.success('在线学习已启用')
        } else {
          ElMessage.warning('服务已启动，但基础模型 (.pt) 未加载，增量训练暂不可用')
        }
        startOnlinePoll()
      } else {
        const err = visionStore.getOnlineLearningClient().lastError
        ElMessage.error(err ? `在线学习服务启动失败：${err}` : '在线学习服务未连接')
        startOnlinePoll()
      }
    } catch (e) {
      ElMessage.error('启用失败: ' + e.message)
      online.enabled = false
    } finally {
      online.starting = false
    }
  } else {
    await visionStore.disableOnlineLearning()
    stopOnlinePoll()
    online.serverAvailable = false
  }
}

async function startOnlineService() {
  online.starting = true
  try {
    const client = visionStore.getOnlineLearningClient()
    client.setServerUrl(online.serverUrl)
    const result = await client.ensureServerAvailable()
    online.serverAvailable = result.available
    if (result.available) {
      await visionStore.enableOnlineLearning(online.serverUrl)
      refreshOnlineStats()
      if (online.modelLoaded) {
        ElMessage.success('在线学习服务已启动')
      } else {
        ElMessage.warning('服务已启动，但基础模型 (.pt) 未加载')
      }
      startOnlinePoll()
    } else {
      refreshOnlineStats()
      ElMessage.error(client.lastError || '在线学习服务启动失败')
    }
  } catch (e) {
    ElMessage.error('启动失败: ' + e.message)
  } finally {
    online.starting = false
  }
}

function updateServerUrl() {
  const client = visionStore.getOnlineLearningClient()
  client.setServerUrl(online.serverUrl)
}

async function updateOnlineConfig() {
  try {
    await visionStore.setOnlineLearningConfig({
      lr: online.lr,
      batch_size: online.batchSize,
    })
  } catch (_) { /* 忽略 */ }
}

async function triggerTrainStep() {
  try {
    const result = await visionStore.triggerOnlineTrainStep()
    if (result?.status === 'trained') {
      ElMessage.success(`训练完成 (step ${result.step_count})`)
      refreshOnlineStats()
    } else if (result?.status === 'rolled_back') {
      ElMessage.warning(`mAP 下降，已回滚 (${result.rollback_count} 次)`)
    } else if (result?.status === 'insufficient_samples') {
      ElMessage.info('样本不足，继续采集')
    } else if (result?.status === 'error') {
      ElMessage.error('训练失败: ' + (result.message || '未知错误'))
    }
  } catch (e) {
    ElMessage.error('训练失败: ' + e.message)
  }
}

async function exportOnlineModel() {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const { resourceDir, join } = await import('@tauri-apps/api/path')
    const modelDir = await join(await resourceDir(), 'models')
    const outputPath = await join(modelDir, `yolox_s_online_v${Date.now()}.onnx`)
    const result = await visionStore.exportOnlineModel(outputPath)
    if (result?.status === 'ok') {
      ElMessage.success('ONNX 已导出，可热重载')
      await visionStore.reloadYoloModel()
    } else if (result?.status === 'error') {
      ElMessage.error('导出失败: ' + (result.message || '未知错误'))
    }
  } catch (e) {
    ElMessage.error('导出失败: ' + e.message)
  }
}

async function resetBuffer() {
  try {
    await visionStore.resetOnlineLearningBuffer()
    ElMessage.success('Buffer 已清空')
    refreshOnlineStats()
  } catch (e) {
    ElMessage.error('清空失败: ' + e.message)
  }
}

function startOnlinePoll() {
  if (onlinePollTimer) {clearInterval(onlinePollTimer)}
  onlinePollTimer = setInterval(refreshOnlineStats, 3000)
}

function stopOnlinePoll() {
  if (onlinePollTimer) {
    clearInterval(onlinePollTimer)
    onlinePollTimer = null
  }
}

function refreshOnlineStats() {
  const stats = visionStore.getOnlineLearningStats()
  online.serverAvailable = stats.serverAvailable
  online.modelLoaded = !!stats.modelLoaded
  online.lastError = stats.lastError || ''
  online.bufferSize = stats.bufferSize
  online.bufferCapacity = stats.bufferCapacity
  online.stepCount = stats.stepCount
  online.uploadCount = stats.uploadCount
  online.rollbackCount = stats.rollbackCount
  online.trainLosses = stats.trainLosses || []
}
</script>

<style scoped>
.training-panel {
  border: 1px solid rgba(99, 102, 241, 0.2);
  border-radius: 6px;
  padding: 8px;
  margin-top: 8px;
  background: rgba(15, 23, 42, 0.5);
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.panel-header h4 {
  margin: 0;
  font-size: 13px;
  color: #818cf8;
}

.toggle-btn {
  background: none;
  border: none;
  color: #94a3b8;
  cursor: pointer;
  font-size: 12px;
}

.panel-body {
  margin-top: 8px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.config-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}

.config-label {
  width: 70px;
  color: #94a3b8;
}

.config-select, .config-input {
  flex: 1;
  padding: 2px 6px;
  font-size: 12px;
  background: rgba(30, 41, 59, 0.8);
  color: #e2e8f0;
  border: 1px solid rgba(99, 102, 241, 0.2);
  border-radius: 4px;
}

.sample-info {
  color: #818cf8;
  font-weight: 600;
}

.action-row {
  display: flex;
  gap: 6px;
}

.train-btn {
  flex: 1;
  padding: 4px;
  font-size: 12px;
  background: rgba(99, 102, 241, 0.2);
  color: #818cf8;
  border: 1px solid rgba(99, 102, 241, 0.4);
  border-radius: 4px;
  cursor: pointer;
}

.train-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.cancel-btn {
  padding: 4px 8px;
  font-size: 12px;
  background: rgba(239, 68, 68, 0.2);
  color: #f87171;
  border: 1px solid rgba(239, 68, 68, 0.4);
  border-radius: 4px;
  cursor: pointer;
}

.progress-area {
  font-size: 11px;
}

.progress-bar {
  height: 4px;
  background: rgba(30, 41, 59, 0.8);
  border-radius: 2px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: #818cf8;
  transition: width 0.3s;
}

.progress-text {
  text-align: center;
  color: #94a3b8;
  margin-top: 2px;
}

.log-area {
  margin-top: 4px;
  max-height: 60px;
  overflow-y: auto;
}

.log-line {
  font-size: 10px;
  color: #64748b;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.result-area {
  font-size: 12px;
}

.success-msg {
  color: #4ade80;
  font-weight: 600;
}

.metrics {
  display: flex;
  gap: 8px;
  margin: 4px 0;
  color: #94a3b8;
}

.reload-btn {
  padding: 3px 8px;
  font-size: 11px;
  background: rgba(34, 197, 94, 0.2);
  color: #4ade80;
  border: 1px solid rgba(34, 197, 94, 0.4);
  border-radius: 4px;
  cursor: pointer;
}

.versions-area {
  margin-top: 6px;
}

.section-title {
  font-size: 11px;
  color: #94a3b8;
  margin-bottom: 4px;
}

.version-item {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 10px;
  padding: 2px 0;
  color: #94a3b8;
}

.ver-status.active { color: #4ade80; }
.ver-status.archived { color: #64748b; }

.rollback-btn {
  padding: 1px 6px;
  font-size: 10px;
  background: rgba(251, 191, 36, 0.2);
  color: #fbbf24;
  border: 1px solid rgba(251, 191, 36, 0.4);
  border-radius: 3px;
  cursor: pointer;
}

/* L4: 在线学习样式 */
.online-learning-area {
  margin-top: 8px;
  border-top: 1px solid rgba(99, 102, 241, 0.15);
  padding-top: 6px;
}

.ol-switch {
  display: inline-flex;
  align-items: center;
  cursor: pointer;
  margin-left: 8px;
}

.ol-switch input {
  display: none;
}

.ol-slider {
  width: 24px;
  height: 12px;
  background: rgba(30, 41, 59, 0.8);
  border-radius: 6px;
  position: relative;
  transition: background 0.2s;
}

.ol-slider::before {
  content: '';
  position: absolute;
  width: 10px;
  height: 10px;
  background: #94a3b8;
  border-radius: 50%;
  top: 1px;
  left: 1px;
  transition: transform 0.2s, background 0.2s;
}

.ol-switch input:checked + .ol-slider {
  background: rgba(99, 102, 241, 0.4);
}

.ol-switch input:checked + .ol-slider::before {
  transform: translateX(12px);
  background: #818cf8;
}

.ol-body {
  margin-top: 4px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.ol-status-row {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  color: #94a3b8;
}

.ol-status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #64748b;
}

.ol-status-dot.ok { background: #4ade80; }
.ol-status-dot.warn { background: #fbbf24; }
.ol-status-dot.no { background: #f87171; }

.ol-start-btn {
  padding: 1px 6px;
  font-size: 10px;
  background: rgba(99, 102, 241, 0.15);
  color: #818cf8;
  border: 1px solid rgba(99, 102, 241, 0.3);
  border-radius: 3px;
  cursor: pointer;
}

.ol-start-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.ol-hint {
  font-size: 10px;
  line-height: 1.4;
  color: #fbbf24;
  background: rgba(251, 191, 36, 0.08);
  border-left: 2px solid rgba(251, 191, 36, 0.6);
  padding: 3px 6px;
  border-radius: 2px;
}

.ol-hint-error {
  color: #f87171;
  background: rgba(239, 68, 68, 0.08);
  border-left-color: rgba(239, 68, 68, 0.6);
}

.ol-buffer {
  margin-left: auto;
  color: #818cf8;
}

.ol-config-row {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
}

.ol-label {
  width: 60px;
  color: #94a3b8;
}

.ol-input {
  flex: 1;
  padding: 2px 4px;
  font-size: 11px;
  background: rgba(30, 41, 59, 0.8);
  color: #e2e8f0;
  border: 1px solid rgba(99, 102, 241, 0.2);
  border-radius: 3px;
}

.ol-stats-row {
  display: flex;
  gap: 10px;
  font-size: 10px;
  color: #64748b;
}

.ol-rollback {
  color: #fbbf24;
}

.ol-loss-chart {
  margin-top: 2px;
}

.ol-chart-title {
  font-size: 10px;
  color: #64748b;
  margin-bottom: 2px;
}

.ol-svg {
  width: 100%;
  height: 40px;
  background: rgba(15, 23, 42, 0.5);
  border-radius: 3px;
}

.ol-action-row {
  display: flex;
  gap: 4px;
  margin-top: 2px;
}

.ol-btn {
  flex: 1;
  padding: 2px 4px;
  font-size: 10px;
  background: rgba(99, 102, 241, 0.15);
  color: #818cf8;
  border: 1px solid rgba(99, 102, 241, 0.3);
  border-radius: 3px;
  cursor: pointer;
}

.ol-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.ol-btn-warn {
  background: rgba(239, 68, 68, 0.15);
  color: #f87171;
  border-color: rgba(239, 68, 68, 0.3);
}
</style>
