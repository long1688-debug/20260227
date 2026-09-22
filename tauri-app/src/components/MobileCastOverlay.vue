<template>
  <div
    v-if="visible"
    class="mobile-cast-overlay"
  >
    <img
      v-if="imageUrl"
      :src="imageUrl"
      class="cast-image"
      :class="activeKind"
      alt=""
    >
    <div
      v-else
      class="cast-waiting"
    >
      {{ title }}已开启，等待安卓回传画面…
    </div>

    <div class="cast-badge">
      <span class="cast-badge__dot" />
      <span class="cast-badge__title">{{ title }}</span>
      <span class="cast-badge__device">{{ deviceName }}</span>
      <span class="cast-badge__tip">
        在安卓端再次点击「{{ toggleLabel }}」即可退出全屏
      </span>
    </div>
  </div>
</template>

<script setup>
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getMobileControlStatus, subscribeMobileFrames } from '@/services/mobileControlService'
import { pushMobileAudio, stopMobileAudio } from '@/services/mobileCastAudio'

/** 教师端全屏展示安卓回传画面（安卓端「摄像直播 / 桌面投屏」开关驱动） */
const activeKind = ref(null) // 'camera' | 'screen' | null
const activeDeviceId = ref(null)
const deviceName = ref('')
const latest = ref({ camera: '', screen: '' })

let enabled = false
let pollTimer = null
let unsubscribe = null
let polling = false

const visible = computed(() => activeKind.value !== null)
const title = computed(() => (activeKind.value === 'screen' ? '桌面投屏' : '摄像直播'))
const toggleLabel = computed(() => (activeKind.value === 'screen' ? '桌面投屏' : '摄像直播'))
const imageUrl = computed(() => (activeKind.value ? latest.value[activeKind.value] : ''))

function windowLabel() {
  try {
    return getCurrentWindow().label
  } catch {
    return 'main'
  }
}

/** 全屏只作用于教师端主窗口（悬浮工具栏/批注窗口不受影响） */
async function applyFullscreen(on) {
  try {
    const win = getCurrentWindow()
    if (win.label !== 'main') {return}
    const isFull = await win.isFullscreen()
    if (isFull !== on) {await win.setFullscreen(on)}
  } catch {
    /* 浏览器调试环境等忽略 */
  }
}

function activate(kind, deviceId, name) {
  const changed = activeKind.value !== kind || activeDeviceId.value !== deviceId
  if (changed) {
    latest.value = { camera: '', screen: '' }
    stopMobileAudio()
    activeKind.value = kind
    activeDeviceId.value = deviceId
    deviceName.value = name || 'Android'
    void applyFullscreen(true)
  }
}

function deactivate() {
  if (activeKind.value === null) {return}
  activeKind.value = null
  activeDeviceId.value = null
  deviceName.value = ''
  latest.value = { camera: '', screen: '' }
  stopMobileAudio()
  void applyFullscreen(false)
}

async function poll() {
  if (!enabled || polling) {return}
  polling = true
  try {
    const status = await getMobileControlStatus()
    const controllers = (status && status.controllers) || []
    if (!status?.running || controllers.length === 0) {
      deactivate()
      return
    }
    // 桌面投屏优先（覆盖更大），其次摄像直播
    const withScreen = controllers.find((c) => c.screen)
    const target = withScreen || controllers.find((c) => c.camera)
    if (!target) {
      deactivate()
      return
    }
    activate(withScreen ? 'screen' : 'camera', target.id, target.name)
  } catch {
    deactivate()
  } finally {
    polling = false
  }
}

function onFrame(frame) {
  if (frame.kind === 'audio') {
    if (activeKind.value === 'screen' && frame.deviceId === activeDeviceId.value) {
      pushMobileAudio(frame.data, frame.sampleRate || 48000)
    }
    return
  }
  if (frame.kind !== activeKind.value || frame.deviceId !== activeDeviceId.value) {return}
  latest.value = {
    ...latest.value,
    [frame.kind]: `data:image/jpeg;base64,${frame.data}`
  }
}

onMounted(() => {
  enabled = windowLabel() === 'main'
  if (!enabled) {return}
  unsubscribe = subscribeMobileFrames(onFrame)
  void poll()
  pollTimer = setInterval(() => {
    void poll()
  }, 1000)
})

onUnmounted(() => {
  if (pollTimer) {clearInterval(pollTimer)}
  pollTimer = null
  if (unsubscribe) {unsubscribe()}
  unsubscribe = null
  deactivate()
})
</script>

<style scoped>
.mobile-cast-overlay {
  position: fixed;
  inset: 0;
  z-index: 99999;
  background: #000;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.cast-image {
  width: 100%;
  height: 100%;
}

.cast-image.screen {
  object-fit: contain;
}

.cast-image.camera {
  object-fit: cover;
}

.cast-waiting {
  color: #8ab4f8;
  font-size: 20px;
}

.cast-badge {
  position: absolute;
  top: 16px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 14px;
  border-radius: 999px;
  background: rgba(13, 27, 42, 0.78);
  color: #e6edf5;
  font-size: 14px;
  pointer-events: none;
}

.cast-badge__dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #ff4d4f;
}

.cast-badge__title {
  font-weight: 600;
  color: #67c23a;
}

.cast-badge__device {
  color: #cfd8e3;
}

.cast-badge__tip {
  color: #9fb2c8;
  font-size: 13px;
}
</style>
