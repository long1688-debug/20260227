<template>
  <div class="ai-tracking-panel">
    <div class="panel-header">
      <h3>🤖 AI 跟踪设置</h3>
      <div
        class="status-indicator"
        :class="{ active: trackingStore.isTracking }"
      >
        {{ trackingStore.isTracking ? '跟踪中' : '未跟踪' }}
      </div>
    </div>

    <div
      v-if="trackingStore.statusMessage"
      class="status-message"
      :class="{ error: trackingStore.isError }"
    >
      {{ trackingStore.statusMessage }}
    </div>

    <div class="section model-section">
      <h4>📦 模型管理</h4>
      <div class="model-status">
        <span
          v-if="trackingStore.modelLoading"
          class="model-status-text loading"
        >⏳ 正在加载模型...</span>
        <span
          v-else-if="trackingStore.modelLoaded"
          class="model-status-text loaded"
        >✓ YOLOv8 模型已就绪</span>
        <span
          v-else
          class="model-status-text error"
        >✗ 模型未加载</span>
        <button
          v-if="!trackingStore.modelLoaded && !trackingStore.modelLoading"
          class="btn btn-secondary btn-sm"
          @click="autoLoadModel"
        >
          重试
        </button>
      </div>
    </div>

    <div class="section">
      <h4>🎯 跟踪目标</h4>
      <div class="form-group">
        <label>选择跟踪类型:</label>
        <select
          v-model="localTargetType"
          class="form-input"
        >
          <option value="person">
            人体跟踪
          </option>
          <option value="vehicle">
            车辆跟踪
          </option>
          <option value="object">
            物体跟踪
          </option>
        </select>
      </div>
    </div>

    <div class="section">
      <h4>📐 跟踪区域</h4>
      <div class="region-preview">
        <div class="region-canvas">
          <div 
            class="region-box"
            :style="{
              left: trackingStore.trackingRegion.x + '%',
              top: trackingStore.trackingRegion.y + '%',
              width: trackingStore.trackingRegion.width + '%',
              height: trackingStore.trackingRegion.height + '%'
            }"
          />
        </div>
      </div>
      <button
        class="btn btn-secondary"
        @click="setTrackingRegion"
      >
        设置区域
      </button>
      <button
        class="btn btn-info"
        @click="resetRegion"
      >
        恢复全屏
      </button>
    </div>

    <div class="section">
      <h4>⚡ 控制操作</h4>
      <div class="control-buttons">
        <button 
          class="btn btn-primary" 
          :disabled="!selectedDevice || !trackingStore.modelLoaded"
          @click="toggleTracking"
        >
          {{ trackingStore.isTracking ? '⏹️ 停止跟踪' : '▶️ 开始跟踪' }}
        </button>
      </div>
      <div
        v-if="trackingStore.isTracking"
        class="lock-controls"
        style="margin-top: 10px;"
      >
        <button 
          v-if="!trackingStore.showLocked"
          class="btn btn-lock"
          :disabled="!trackingStore.trackingStatus || trackingStore.trackingStatus.visible_count === 0"
          @click="lockCurrentTarget"
        >
          🎯 锁定当前目标
        </button>
        <button 
          v-else
          class="btn btn-unlock"
          @click="unlockTarget"
        >
          🔓 解除锁定
        </button>
        <div
          v-if="trackingStore.showLocked"
          class="lock-active-hint"
        >
          ✅ 已锁定目标，摄像头只跟随该目标移动
        </div>
        <div
          v-if="trackingStore.lockLostWarning"
          class="lock-lost-warning"
        >
          {{ trackingStore.lockLostWarning }}
        </div>
      </div>
    </div>

    <div
      v-if="trackingStore.trackingStatus"
      class="section"
    >
      <h4>📊 跟踪状态</h4>
      <div class="status-details">
        <div class="detail-item">
          <span class="label">目标标签:</span>
          <span class="value">{{ trackingStore.trackingStatus.target_label || '无' }}</span>
        </div>
        <div class="detail-item">
          <span class="label">置信度:</span>
          <span class="value">{{ (trackingStore.trackingStatus.target_confidence * 100).toFixed(1) }}%</span>
        </div>
        <div class="detail-item">
          <span class="label">帧数:</span>
          <span class="value">{{ trackingStore.trackingStatus.frame_count }}</span>
        </div>
        <div class="detail-item">
          <span class="label">检测数:</span>
          <span class="value">{{ trackingStore.trackingStatus.detection_count }}</span>
        </div>
      </div>
    </div>
    <TrackingRegionSelector
      v-if="showRegionSelector"
      :initial-region="selectedRegion"
      :video-source="selectedDeviceSource"
      @confirm="onRegionConfirm"
      @cancel="onRegionCancel"
    />
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onUnmounted, computed } from 'vue'
import { useAiTrackingStore } from '@/stores/aiTrackingStore'
import { useSourceStore } from '@/stores/sourceStore'
import TrackingRegionSelector from './TrackingRegionSelector.vue'

const props = defineProps({
  selectedDevice: {
    type: String,
    default: ''
  }
})

const emit = defineEmits(['status-change'])

const trackingStore = useAiTrackingStore()
const sourceStore = useSourceStore()
const localTargetType = ref('person')
const showRegionSelector = ref(false)
const selectedRegion = ref({ x: 0, y: 0, width: 100, height: 100 })

// 获取当前选中设备的视频源对象（用于区域选择弹窗显示画面）
const selectedDeviceSource = computed(() => {
  return sourceStore.sources.find(s => s.id === props.selectedDevice)
})

// 🎯 PTZ 后端设备 ID：网络摄像头需转换为 onvif_{ip} 格式，与后端注册时一致
const ptzDeviceId = computed(() => {
  const src = selectedDeviceSource.value
  if (!src) {return props.selectedDevice}
  // 网络摄像头：后端注册 ID 为 onvif_{ip.replace('.', '_')}
  if (src.type === 'networkCamera' || src.type === 'camera') {
    // 🎯 修复：优先使用 address，如果为空则从 streamUrl/onvifUrl 解析IP
    let ip = src.address
    if (!ip && (src.streamUrl || src.onvifUrl)) {
      const url = src.streamUrl || src.onvifUrl || ''
      const match = url.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/)
      if (match) {ip = match[1]}
    }
    if (ip && ip.includes('.')) {
      return `onvif_${ip.replace(/\./g, '_')}`
    }
  }
  return src.id || props.selectedDevice
})

watch(localTargetType, async (newValue) => {
  if (ptzDeviceId.value && trackingStore.isTracking) {
    await trackingStore.updateTarget(ptzDeviceId.value, newValue)
    emit('status-change', trackingStore.isTracking)
  }
})

watch(() => props.selectedDevice, (newDevice) => {
  if (!newDevice && trackingStore.isTracking) {
    trackingStore.stopTracking(trackingStore.targetDeviceId).catch(console.error)
  }
})

const autoLoadModel = async () => {
  await trackingStore.autoLoadModel()
  emit('status-change', { loaded: trackingStore.modelLoaded })
}

onMounted(() => {
  autoLoadModel()
})

const setTrackingRegion = async () => {
  if (!ptzDeviceId.value) {return}
  selectedRegion.value = { ...trackingStore.trackingRegion }
  showRegionSelector.value = true
}

const onRegionConfirm = async (region) => {
  showRegionSelector.value = false
  if (!ptzDeviceId.value) {return}
  await trackingStore.setTrackingRegion(ptzDeviceId.value, region)
}

const onRegionCancel = () => {
  showRegionSelector.value = false
}

const resetRegion = async () => {
  if (!ptzDeviceId.value) {return}
  const region = { x: 0, y: 0, width: 100, height: 100 }
  await trackingStore.setTrackingRegion(ptzDeviceId.value, region)
}

const toggleTracking = async () => {
  console.log('[AiTrackingPanel] toggleTracking called, ptzDeviceId=', ptzDeviceId.value, 'selectedDevice=', props.selectedDevice)
  if (!ptzDeviceId.value) {
    console.warn('[AiTrackingPanel] ptzDeviceId为空，无法启动跟踪')
    trackingStore.setStatus('请选择摄像头设备', true)
    return
  }

  if (trackingStore.isTracking) {
    console.log('[AiTrackingPanel] 停止跟踪:', ptzDeviceId.value)
    await trackingStore.stopTracking(ptzDeviceId.value)
  } else {
    console.log('[AiTrackingPanel] 开始跟踪:', ptzDeviceId.value, '目标=', localTargetType.value)
    await trackingStore.startTracking(ptzDeviceId.value, localTargetType.value)
  }
  emit('status-change', trackingStore.isTracking)
}

const lockCurrentTarget = async () => {
  await trackingStore.lockTarget()
}

const unlockTarget = async () => {
  await trackingStore.unlockTarget()
}

onUnmounted(() => {
  // 🎯 解耦：关闭窗口不自动停止跟踪
  // 跟踪的生命周期由用户通过"开始跟踪"/"停止跟踪"按钮主动控制
  // 而不是绑定到窗口的显示/隐藏状态
  // 如果窗口关闭时正在跟踪，后台推理和PTZ控制继续运行
  console.log('[AiTrackingPanel] 面板卸载，跟踪状态保持不变:', trackingStore.isTracking)
})
</script>

<style scoped>
.ai-tracking-panel {
  padding: 16px;
  background: #1e1e2e;
  border-radius: 12px;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
  padding-bottom: 12px;
  border-bottom: 1px solid #3a3a4a;
}

.panel-header h3 {
  color: #fff;
  font-size: 16px;
  margin: 0;
}

.status-indicator {
  padding: 4px 12px;
  border-radius: 12px;
  font-size: 12px;
  background: #3a3a4a;
  color: #888;
}

.status-indicator.active {
  background: #28a745;
  color: #fff;
}

.status-message {
  padding: 10px;
  border-radius: 8px;
  margin-bottom: 16px;
  background: #28a745;
  color: #fff;
  font-size: 13px;
}

.status-message.error {
  background: #dc2626;
}

.section {
  margin-bottom: 20px;
}

.section h4 {
  color: #aaa;
  font-size: 14px;
  margin-bottom: 10px;
}

.form-group {
  margin-bottom: 12px;
}

.form-group label {
  display: block;
  color: #888;
  font-size: 12px;
  margin-bottom: 6px;
}

.form-input {
  padding: 8px 12px;
  border: 1px solid #3a3a4a;
  border-radius: 6px;
  background: #2a2a3e;
  color: #fff;
  font-size: 13px;
  width: 100%;
  box-sizing: border-box;
}

.model-status {
  display: flex;
  align-items: center;
  gap: 10px;
}

.model-status-text {
  font-size: 13px;
}

.model-status-text.loading {
  color: #f0ad4e;
}

.model-status-text.loaded {
  color: #28a745;
}

.model-status-text.error {
  color: #dc3545;
}

.btn-sm {
  padding: 4px 10px;
  font-size: 12px;
}

.btn {
  padding: 8px 16px;
  border: none;
  border-radius: 6px;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.2s;
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.btn-primary {
  background: #3b82f6;
  color: #fff;
}

.btn-primary:hover:not(:disabled) {
  background: #2563eb;
}

.btn-secondary {
  background: #3a3a4a;
  color: #fff;
}

.btn-secondary:hover:not(:disabled) {
  background: #4a4a5e;
}

.btn-success {
  background: #28a745;
  color: #fff;
}

.btn-info {
  background: #0dcaf0;
  color: #000;
}

.region-preview {
  margin-bottom: 10px;
}

.region-canvas {
  width: 100%;
  height: 80px;
  background: #1a1a28;
  border-radius: 6px;
  position: relative;
  border: 1px dashed #3a3a4a;
}

.region-box {
  position: absolute;
  border: 2px solid #3b82f6;
  background: rgba(59, 130, 246, 0.2);
  border-radius: 4px;
  box-sizing: border-box;
}

.control-buttons {
  display: flex;
  gap: 10px;
}

.control-buttons .btn {
  flex: 1;
}

.status-details {
  background: #2a2a3e;
  border-radius: 8px;
  padding: 12px;
}

.detail-item {
  display: flex;
  justify-content: space-between;
  padding: 6px 0;
  border-bottom: 1px solid #3a3a4a;
}

.detail-item:last-child {
  border-bottom: none;
}

.detail-item .label {
  color: #888;
  font-size: 12px;
}

.detail-item .value {
  color: #fff;
  font-size: 12px;
  font-weight: bold;
}

.btn-lock {
  background: #e6a700;
  color: #fff;
  width: 100%;
}

.btn-lock:hover:not(:disabled) {
  background: #c99000;
}

.btn-unlock {
  background: #dc3545;
  color: #fff;
  width: 100%;
}

.btn-unlock:hover:not(:disabled) {
  background: #c82333;
}

.lock-hint {
  margin-top: 6px;
  padding: 6px 10px;
  background: rgba(230, 167, 0, 0.15);
  border: 1px solid #e6a700;
  border-radius: 6px;
  color: #ffd700;
  font-size: 12px;
  text-align: center;
}

.lock-active-hint {
  margin-top: 6px;
  padding: 6px 10px;
  background: rgba(40, 167, 69, 0.15);
  border: 1px solid #28a745;
  border-radius: 6px;
  color: #4dff66;
  font-size: 12px;
  text-align: center;
}

.lock-lost-warning {
  margin-top: 6px;
  padding: 6px 10px;
  background: rgba(220, 53, 69, 0.15);
  border: 1px solid #dc3545;
  border-radius: 6px;
  color: #ff6b7a;
  font-size: 12px;
  text-align: center;
}
</style>