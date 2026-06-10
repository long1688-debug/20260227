<template>
  <div class="ai-tracking-window">
    <div class="window-header">
      <div class="title-section">
        <h1>🤖 AI 跟踪控制</h1>
        <p class="subtitle">智能目标跟踪与云台控制</p>
      </div>
      <button class="close-btn" @click="$emit('close')">✕</button>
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
            <div class="device-icon">📷</div>
            <div class="device-info">
              <div class="device-name">{{ device.name }}</div>
              <div class="device-type">{{ device.type }}</div>
            </div>
            <div v-if="device.id === selectedDeviceId" class="selected-indicator">✓</div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import AiTrackingPanel from './AiTrackingPanel.vue'
import { useSourceStore } from '@/stores/sourceStore'

defineEmits(['close'])

const sourceStore = useSourceStore()
const selectedDeviceId = ref('')

const cameraDevices = computed(() => {
  return sourceStore.sources.filter(s =>
    s.type === 'networkCamera' ||
    s.type === 'camera' ||
    s.type === 'localCamera' ||
    s.type === 'networkStream'
  ).map(s => ({
    id: s.id,
    name: s.name || '未知设备',
    type: s.type === 'networkCamera' ? '网络摄像头' :
          s.type === 'localCamera' ? '本地摄像头' :
          s.type === 'networkStream' ? '网络流' : '摄像头'
  }))
})

const selectDevice = (deviceId) => {
  selectedDeviceId.value = deviceId
}

const onTrackingStatusChange = (status) => {
  console.log('[AiTrackingWindow] 跟踪状态变化:', status)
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
  background: #1a1a2e;
  border-radius: 16px;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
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
  background: linear-gradient(135deg, #16213e 0%, #0f3460 100%);
  border-bottom: 1px solid #3a3a4a;
}

.title-section h1 {
  margin: 0;
  color: #fff;
  font-size: 20px;
}

.subtitle {
  margin: 4px 0 0;
  color: #888;
  font-size: 13px;
}

.close-btn {
  width: 32px;
  height: 32px;
  border: none;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
  font-size: 14px;
  cursor: pointer;
  transition: all 0.2s;
}

.close-btn:hover {
  background: rgba(255, 255, 255, 0.2);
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
  border-left: 1px solid #3a3a4a;
  background: #1e1e2e;
}

.device-panel h3 {
  margin: 0 0 16px;
  color: #aaa;
  font-size: 14px;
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
  border-radius: 8px;
  background: #2a2a3e;
  cursor: pointer;
  transition: all 0.2s;
}

.device-item:hover {
  background: #3a3a4e;
}

.device-item.active {
  background: #3b82f6;
}

.device-icon {
  font-size: 24px;
}

.device-info {
  flex: 1;
}

.device-name {
  color: #fff;
  font-size: 13px;
}

.device-type {
  color: #888;
  font-size: 11px;
}

.selected-indicator {
  color: #fff;
  font-weight: bold;
}
</style>
