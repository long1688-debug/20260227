<template>
  <div class="ai-tracking-window">
    <div class="window-header">
      <div class="title-section">
        <h1>🤖 AI 跟踪控制</h1>
        <p class="subtitle">
          智能目标跟踪与云台控制
        </p>
      </div>
      <button
        class="close-btn"
        @click="$emit('close')"
      >
        ✕
      </button>
    </div>

    <div class="window-content">
      <div class="main-panel">
        <AiTrackingPanel
          :selected-device="selectedDeviceId"
          @status-change="onTrackingStatusChange"
        />
      </div>

      <div class="device-panel">
        <h3>📹 可用摄像头</h3>
        <div class="device-list">
          <div
            v-for="device in cameraDevices"
            :key="device.id"
            class="device-item"
            :class="{ active: device.id === selectedDeviceId }"
            @click="selectDevice(device.id)"
          >
            <div class="device-icon">
              📷
            </div>
            <div class="device-info">
              <div class="device-name">
                {{ device.name }}
              </div>
              <div class="device-type">
                {{ device.type }}
              </div>
            </div>
            <div
              v-if="device.id === selectedDeviceId"
              class="selected-indicator"
            >
              ✓
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import AiTrackingPanel from './AiTrackingPanel.vue'
import { useSourceStore } from '@/stores/sourceStore'

defineEmits(['close'])

const sourceStore = useSourceStore()
const selectedDeviceId = ref('')

const cameraDevices = computed(() => {
  // 🎯 修复：按多维度去重，避免同一设备显示多个条目
  const seenPtzIds = new Set()
  const seenStreamUrls = new Set()
  const seenNames = new Set()
  const devices = []

  for (const s of sourceStore.sources) {
    // 只包含摄像头类设备
    if (!['networkCamera', 'camera', 'localCamera', 'networkStream'].includes(s.type)) {
      continue
    }

    // 🎯 关键修复：跳过克隆源（拖到画布上产生的副本），只显示原始信号源
    if (s.isClone) {
      continue
    }

    // 计算该信号源对应的PTZ设备ID
    let ptzId = s.id
    if ((s.type === 'networkCamera' || s.type === 'camera') && s.address) {
      const ip = s.address.trim()
      if (ip && ip.includes('.')) {
        ptzId = `onvif_${ip.replace(/\./g, '_')}`
      }
    }

    // 🎯 多维度去重：PTZ ID / streamUrl / name 任一匹配则跳过
    const streamUrl = s.streamUrl || s.rtspUrl || s.url || ''
    const name = s.name || ''
    if (ptzId && seenPtzIds.has(ptzId)) {continue}
    if (streamUrl && seenStreamUrls.has(streamUrl)) {continue}
    if (name && seenNames.has(name)) {continue}

    seenPtzIds.add(ptzId)
    if (streamUrl) {seenStreamUrls.add(streamUrl)}
    if (name) {seenNames.add(name)}

    devices.push({
      id: s.id,  // 使用原始source ID作为列表项ID
      ptzDeviceId: ptzId,  // 保存对应的PTZ设备ID
      name: s.name || '未知设备',
      type: s.type === 'networkCamera' ? '网络摄像头' :
            s.type === 'localCamera' ? '本地摄像头' :
            s.type === 'networkStream' ? '网络流' : '摄像头'
    })
  }

  return devices
})

const selectDevice = (deviceId) => {
  selectedDeviceId.value = deviceId
}

// 🎯 获取选中设备对应的PTZ设备ID（用于后端AI跟踪）
const selectedPtzDeviceId = computed(() => {
  const device = cameraDevices.value.find(d => d.id === selectedDeviceId.value)
  return device?.ptzDeviceId || selectedDeviceId.value
})

const onTrackingStatusChange = (status) => {
  console.log('[AiTrackingWindow] 跟踪状态变化:', status)
  // 根据跟踪状态更新 UI 提示
  if (status?.tracking) {
    ElMessage.success('AI 跟踪已启动')
  } else if (status?.error) {
    ElMessage.warning('AI 跟踪异常: ' + (status.error || '未知错误'))
  }
}

onMounted(() => {
  if (cameraDevices.value.length > 0 && !selectedDeviceId.value) {
    selectedDeviceId.value = cameraDevices.value[0].id
  }
})
</script>

<style scoped>
.ai-tracking-window {
  position: fixed;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: 900px;
  max-width: 90vw;
  max-height: 85vh;
  background: var(--oem-app-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 12px;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  z-index: 10000;
}

.window-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 24px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-bottom: 1px solid var(--oem-border, #1B2432);
}

.title-section h1 {
  margin: 0;
  color: var(--oem-text, #D6DFE9);
  font-size: 18px;
  font-weight: 600;
}

.subtitle {
  margin: 4px 0 0;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 12px;
}

.close-btn {
  width: 32px;
  height: 32px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  background: transparent;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 14px;
  cursor: pointer;
  transition: all 0.2s;
}

.close-btn:hover {
  background: var(--oem-hover, #16202E);
  color: var(--oem-text, #D6DFE9);
}

.window-content {
  display: flex;
  flex: 1;
  overflow: hidden;
}

.main-panel {
  flex: 2;
  padding: 20px;
  overflow-y: auto;
}

.device-panel {
  flex: 1;
  padding: 20px;
  border-left: 1px solid var(--oem-border, #1B2432);
  background: var(--oem-panel-bg, #0A0F18);
}

.device-panel h3 {
  margin: 0 0 16px;
  color: var(--oem-text, #D6DFE9);
  font-size: 14px;
  font-weight: 600;
}

.device-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.device-item {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  background: var(--oem-panel-bg-2, #0E1522);
  cursor: pointer;
  transition: all 0.2s;
}

.device-item:hover {
  background: var(--oem-hover, #16202E);
  border-color: var(--oem-primary, #3B82F6);
}

.device-item.active {
  background: rgba(59, 130, 246, 0.15);
  border-color: var(--oem-primary, #3B82F6);
}

.device-icon {
  font-size: 24px;
}

.device-info {
  flex: 1;
}

.device-name {
  color: var(--oem-text, #D6DFE9);
  font-size: 13px;
}

.device-type {
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 11px;
}

.selected-indicator {
  color: var(--oem-primary, #3B82F6);
  font-weight: bold;
}
</style>
