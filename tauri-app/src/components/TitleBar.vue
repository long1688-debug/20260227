<template>
  <div class="title-bar">
    <div class="title">
      实训教学实践系统 - 教师端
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
  height: 50px;
  background: #0A1525;
  display: flex;
  align-items: center;
  justify-content: space-between;
  -webkit-app-region: drag;
  padding: 0 15px;
}

.title {
  font-size: 16px;
  font-weight: bold;
  color: #FFFFFF;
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
      font-size: 12px;
      color: #4cc9f0;
      background: rgba(76, 201, 240, 0.1);
      padding: 2px 8px;
      border-radius: 4px;
      white-space: nowrap;
    }

    .info-sys {
      display: flex;
      align-items: center;
      gap: 10px;
      font-size: 11px;
      color: #e0e1dd;
      white-space: nowrap;

      .info-cpu {
        color: #4cc9f0;
      }

      .info-mem {
        color: #a0a0b0;
      }
    }

    .info-time {
      font-size: 13px;
      color: #e0e1dd;
      font-family: 'Courier New', monospace;
      white-space: nowrap;
    }
  }

.window-controls {
  display: flex;
  -webkit-app-region: no-drag;
  flex-shrink: 0;
}

.control-btn {
  width: 50px;
  height: 50px;
  border: none;
  background: transparent;
  color: #FFFFFF;
  font-size: 20px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    background: #1A2A3A;
    color: #00BFFF;
  }

  &.close:hover {
    background: #FF4500;
    color: #FFFFFF;
  }
}
</style>
