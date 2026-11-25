<template>
  <div class="title-bar">
    <div class="title">
      <img
        v-if="brand.logo"
        :src="brand.logo"
        class="brand-logo"
        alt=""
      >
      <span>{{ brand.appName }} - {{ brand.productName }}</span>
    </div>
    <div class="toolbar-container">
      <slot name="toolbar" />
    </div>
    <div class="title-info">
      <span
        v-if="localIp"
        class="info-ip"
        title="本机IP"
      >{{ localIp }}</span>
      <span class="info-sys">
        <span class="info-cpu">CPU: {{ cpuUsage }}%</span>
        <span class="info-mem">内存: {{ memoryUsage }} / {{ memoryTotal }}</span>
      </span>
      <span class="info-time">{{ currentTime }}</span>
    </div>
    <div class="window-controls">
      <button
        class="control-btn"
        @click="minimize"
      >
        <span>－</span>
      </button>
      <button
        class="control-btn"
        @click="maximize"
      >
        <span>□</span>
      </button>
      <button
        class="control-btn close"
        @click="close"
      >
        <span>×</span>
      </button>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted } from 'vue';
import { minimizeWindow, maximizeWindow, closeApp } from '../utils/tauri-api.js';
import { invoke } from '@tauri-apps/api/core';
import brand from '@oem/brand.js';

const currentTime = ref('')
const localIp = ref('')
const cpuUsage = ref('0.0')
const memoryUsage = ref('0.0G')
const memoryTotal = ref('15G')
let timeTimer = null
let sysTimer = null

const updateTime = () => {
  const now = new Date()
  currentTime.value = now.toLocaleTimeString('zh-CN', { hour12: false })
}

const fetchLocalIp = async () => {
  try {
    const ip = await invoke('get_local_ip')
    if (ip) {localIp.value = ip}
  } catch (e) {
    console.warn('[TitleBar] 获取本机IP失败:', e)
  }
}

const updateSystemStatus = async () => {
  try {
    const sysInfo = await invoke('get_system_info')
    cpuUsage.value = sysInfo.cpu_usage?.toFixed(1) || '0.0'
    const memGB = ((sysInfo.memory_used || 0) / 1024 / 1024 / 1024).toFixed(1)
    const totalGB = ((sysInfo.total_memory || 0) / 1024 / 1024 / 1024).toFixed(1)
    memoryUsage.value = `${memGB}G`
    memoryTotal.value = totalGB ? `${totalGB}G` : '15G'
  } catch (e) {
    // 静默失败，不阻塞
  }
}

onMounted(() => {
  updateTime()
  timeTimer = setInterval(updateTime, 1000)
  fetchLocalIp()
  updateSystemStatus()
  sysTimer = setInterval(updateSystemStatus, 2000)
})

onUnmounted(() => {
  if (timeTimer) {clearInterval(timeTimer)}
  if (sysTimer) {clearInterval(sysTimer)}
})

const minimize = () => {
  minimizeWindow();
};

const maximize = () => {
  maximizeWindow();
};

const close = () => {
  closeApp();
};
</script>

<style lang="scss" scoped>
.title-bar {
  height: 44px;
  min-height: 44px;
  background: var(--oem-app-bg, #05070C);
  display: flex;
  align-items: center;
  justify-content: space-between;
  -webkit-app-region: drag;
  padding: 0 14px;
  flex-shrink: 0;
}

.title {
  font-size: 18px;
  font-weight: bold;
  color: #FFFFFF;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  gap: 8px;
}

.brand-logo {
  width: 24px;
  height: 24px;
  border-radius: 6px;
  flex-shrink: 0;
}

.toolbar-container {
  flex: 1;
  display: flex;
  justify-content: center;
  align-items: center;
  padding: 0 15px;
  -webkit-app-region: no-drag;
  overflow: visible;
  min-width: 0;
}

  .title-info {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
    margin-right: 12px;
    -webkit-app-region: no-drag;

    .info-ip {
      font-size: 13px;
      color: var(--oem-primary, #3B82F6);
      background: rgba(59, 130, 246, 0.1);
      padding: 2px 8px;
      border-radius: 4px;
      white-space: nowrap;
    }

    .info-sys {
      display: flex;
      align-items: center;
      gap: 10px;
      font-size: 12px;
      color: var(--oem-text, #D6DFE9);
      white-space: nowrap;

      .info-cpu {
        color: var(--oem-primary, #3B82F6);
      }

      .info-mem {
        color: #a0a0b0;
      }
    }

    .info-time {
      font-size: 14px;
      color: var(--oem-text, #D6DFE9);
      font-family: 'Courier New', monospace;
      white-space: nowrap;
    }
  }

.window-controls {
  display: flex;
  gap: 0;
  -webkit-app-region: no-drag;
  flex-shrink: 0;
}

.control-btn {
  width: 44px;
  height: 44px;
  border: none;
  background: transparent;
  color: #FFFFFF;
  font-size: 20px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    background: var(--oem-border, #1B2432);
    color: var(--oem-primary, #3B82F6);
  }

  &.close:hover {
    background: #FF4500;
    color: #FFFFFF;
  }
}
</style>
