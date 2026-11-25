<template>
  <div
    v-if="visible"
    class="ptz-overlay"
    @click.self="close"
  >
    <!-- 半透明遮罩 -->
    <div class="ptz-backdrop" />

    <!-- 控制面板 -->
    <div
      class="ptz-panel"
      @click.stop
    >
      <!-- 标题栏 -->
      <div class="ptz-header">
        <span class="ptz-title">云台控制</span>
        <span
          v-if="deviceName"
          class="ptz-device-name"
        >{{ deviceName }}</span>
        <button
          class="ptz-close-btn"
          title="关闭"
          @click="close"
        >
          ✕
        </button>
      </div>

      <!-- 方向控制十字键 -->
      <div class="ptz-dpad">
        <!-- 上排 -->
        <div class="dpad-row">
          <button
            class="dpad-btn corner"
            title="左上"
            @mousedown="startContinuous('up_left')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('up_left')"
            @touchend.prevent="stopContinuous"
          >
            <span>↖</span>
          </button>
          <button
            class="dpad-btn"
            title="上"
            @mousedown="startContinuous('up')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('up')"
            @touchend.prevent="stopContinuous"
          >
            <span>▲</span>
          </button>
          <button
            class="dpad-btn corner"
            title="右上"
            @mousedown="startContinuous('up_right')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('up_right')"
            @touchend.prevent="stopContinuous"
          >
            <span>↗</span>
          </button>
        </div>

        <!-- 中排 -->
        <div class="dpad-row">
          <button
            class="dpad-btn"
            title="左"
            @mousedown="startContinuous('left')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('left')"
            @touchend.prevent="stopContinuous"
          >
            <span>◀</span>
          </button>
          <button
            class="dpad-btn center-btn"
            title="停止"
            @click="stopAll"
          >
            <span class="center-icon">■</span>
          </button>
          <button
            class="dpad-btn"
            title="右"
            @mousedown="startContinuous('right')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('right')"
            @touchend.prevent="stopContinuous"
          >
            <span>▶</span>
          </button>
        </div>

        <!-- 下排 -->
        <div class="dpad-row">
          <button
            class="dpad-btn corner"
            title="左下"
            @mousedown="startContinuous('down_left')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('down_left')"
            @touchend.prevent="stopContinuous"
          >
            <span>↙</span>
          </button>
          <button
            class="dpad-btn"
            title="下"
            @mousedown="startContinuous('down')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('down')"
            @touchend.prevent="stopContinuous"
          >
            <span>▼</span>
          </button>
          <button
            class="dpad-btn corner"
            title="右下"
            @mousedown="startContinuous('down_right')"
            @mouseup="stopContinuous"
            @mouseleave="stopContinuous"
            @touchstart.prevent="startContinuous('down_right')"
            @touchend.prevent="stopContinuous"
          >
            <span>↘</span>
          </button>
        </div>
      </div>

      <!-- 变焦/光圈控制 -->
      <div class="ptz-zoom-row">
        <button
          class="zoom-btn zoom-out"
          title="缩小"
          @click="stepZoom(-0.5)"
        >
          <span>🔍−</span>
        </button>
        <div class="zoom-info">
          <span class="zoom-label">变焦</span>
          <span class="zoom-value">{{ zoomLevel.toFixed(1) }}x</span>
        </div>
        <button
          class="zoom-btn zoom-in"
          title="放大"
          @click="stepZoom(0.5)"
        >
          <span>🔍+</span>
        </button>
      </div>

      <!-- 底部操作按钮 -->
      <div class="ptz-actions">
        <button
          class="action-btn preset-btn"
          title="预置位1"
          @click="handlePreset(1)"
        >
          <span>📍</span> 预置1
        </button>
        <button
          class="action-btn preset-btn"
          title="预置位2"
          @click="handlePreset(2)"
        >
          <span>📍</span> 预置2
        </button>
        <button
          class="action-btn reset-btn"
          title="复位"
          @click="handleReset"
        >
          <span>🏠</span> 复位
        </button>
      </div>

      <!-- 状态提示 -->
      <div
        v-if="statusText"
        class="ptz-status"
        :class="{ error: isStatusError }"
      >
        {{ statusText }}
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps({
  visible: {
    type: Boolean,
    default: false
  },
  deviceId: {
    type: String,
    default: ''
  },
  deviceName: {
    type: String,
    default: ''
  }
})

const emit = defineEmits(['close', 'update:visible'])

const zoomLevel = ref(3.0)
const statusText = ref('')
const isStatusError = ref(false)
const isMoving = ref(false)

const close = () => {
  stopAll()
  emit('update:visible', false)
  emit('close')
}

// 连续移动映射
const directionMap = {
  up:           { pan: 0,    tilt: 0.5,  zoom: 0 },
  down:         { pan: 0,    tilt: -0.5, zoom: 0 },
  left:         { pan: -0.5, tilt: 0,    zoom: 0 },
  right:        { pan: 0.5,  tilt: 0,    zoom: 0 },
  up_left:      { pan: -0.5, tilt: 0.5,  zoom: 0 },
  up_right:     { pan: 0.5,  tilt: 0.5,  zoom: 0 },
  down_left:    { pan: -0.5, tilt: -0.5, zoom: 0 },
  down_right:   { pan: 0.5,  tilt: -0.5, zoom: 0 }
}

async function startContinuous(direction) {
  if (!props.deviceId) {
    showStatus('未选择设备', true)
    return
  }
  if (isMoving.value) {return}

  const cmd = directionMap[direction]
  if (!cmd) {return}

  isMoving.value = true
  try {
    await invoke('ptz_continuous_move', {
      deviceId: props.deviceId,
      pan: cmd.pan,
      tilt: cmd.tilt,
      zoom: cmd.zoom
    })
  } catch (err) {
    showStatus('移动失败: ' + err, true)
  }
}

async function stopContinuous() {
  if (!isMoving.value || !props.deviceId) {return}
  isMoving.value = false

  try {
    await invoke('ptz_stop', { deviceId: props.deviceId })
  } catch (err) {
    console.error('[PtzOverlay] 停止失败:', err)
  }
}

async function stopAll() {
  isMoving.value = false
  if (!props.deviceId) {return}

  try {
    await invoke('ptz_stop', { deviceId: props.deviceId })
    showStatus('已停止', false)
  } catch (err) {
    console.error('[PtzOverlay] 停止失败:', err)
  }
}

async function stepZoom(delta) {
  if (!props.deviceId) {return}

  zoomLevel.value = Math.max(1, Math.min(10, zoomLevel.value + delta))

  try {
    await invoke('ptz_relative_move', {
      deviceId: props.deviceId,
      pan: 0,
      tilt: 0,
      zoom: delta > 0 ? 0.1 : -0.1
    })
    showStatus(`变焦 ${zoomLevel.value.toFixed(1)}x`, false)
  } catch (err) {
    showStatus('变焦失败: ' + err, true)
  }
}

async function handlePreset(num) {
  if (!props.deviceId) {return}

  try {
    await invoke('ptz_goto_preset', {
      deviceId: props.deviceId,
      presetToken: String(num)
    })
    showStatus(`已跳转预置位 ${num}`, false)
  } catch (err) {
    showStatus('预置位切换失败', true)
  }
}

async function handleReset() {
  if (!props.deviceId) {return}

  try {
    // 优先使用标准 ONVIF GotoHomePosition
    await invoke('ptz_goto_home', {
      deviceId: props.deviceId
    })
    zoomLevel.value = 1.0
    showStatus('已复位', false)
  } catch (err) {
    // 降级1：跳转到预置位1
    try {
      await invoke('ptz_goto_preset', {
        deviceId: props.deviceId,
        presetToken: '1'
      })
      zoomLevel.value = 1.0
      showStatus('已复位', false)
    } catch (err2) {
      // 降级2：使用绝对位置回到中心
      try {
        await invoke('ptz_move_absolute', {
          deviceId: props.deviceId,
          pan: 0,
          tilt: 0,
          zoom: 1.0
        })
        zoomLevel.value = 1.0
        showStatus('已复位', false)
      } catch (err3) {
        showStatus('复位失败', true)
      }
    }
  }
}

function showStatus(msg, error = false) {
  statusText.value = msg
  isStatusError.value = error
  if (!error) {
    setTimeout(() => {
      if (statusText.value === msg) {
        statusText.value = ''
      }
    }, 2000)
  }
}

// 当面板关闭时自动停止所有移动
watch(() => props.visible, (val) => {
  if (!val) {
    stopAll()
    statusText.value = ''
  }
})
</script>

<style lang="scss" scoped>
.ptz-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  z-index: 200;
  display: flex;
  align-items: center;
  justify-content: center;
}

.ptz-backdrop {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background: rgba(0, 0, 0, 0.3);
  backdrop-filter: blur(2px);
}

.ptz-panel {
  position: relative;
  background: rgba(13, 27, 42, 0.95);
  border: 1px solid rgba(59, 130, 246, 0.3);
  border-radius: 16px;
  padding: 20px 24px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5), 0 0 60px rgba(59, 130, 246, 0.1);
  backdrop-filter: blur(12px);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  min-width: 280px;
  animation: panelIn 0.25s ease-out;
}

@keyframes panelIn {
  from {
    opacity: 0;
    transform: scale(0.9);
  }
  to {
    opacity: 1;
    transform: scale(1);
  }
}

.ptz-header {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 12px;
  padding-bottom: 10px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.08);

  .ptz-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }

  .ptz-device-name {
    font-size: 12px;
    color: var(--oem-primary, #3B82F6);
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ptz-close-btn {
    width: 44px;
    height: 44px;
    border: none;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    color: #94A3B8;
    font-size: 18px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s ease;
    flex-shrink: 0;

    &:hover {
      background: rgba(239, 68, 68, 0.3);
      color: #EF4444;
    }
  }
}

// 方向键十字区域
.ptz-dpad {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
}

.dpad-row {
  display: flex;
  gap: 6px;
}

.dpad-btn {
  width: 56px;
  height: 56px;
  border: 1px solid rgba(59, 130, 246, 0.25);
  border-radius: 12px;
  background: rgba(59, 130, 246, 0.08);
  color: var(--oem-primary, #3B82F6);
  font-size: 20px;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s ease;
  user-select: none;
  -webkit-user-select: none;

  &:hover {
    background: rgba(59, 130, 246, 0.2);
    border-color: rgba(59, 130, 246, 0.5);
    transform: translateY(-1px);
    box-shadow: 0 4px 12px rgba(59, 130, 246, 0.15);
  }

  &:active {
    background: rgba(59, 130, 246, 0.35);
    transform: scale(0.95);
    box-shadow: 0 0 16px rgba(59, 130, 246, 0.3);
  }

  &.corner {
    width: 44px;
    height: 44px;
    font-size: 16px;
    border-color: rgba(59, 130, 246, 0.15);
    background: rgba(59, 130, 246, 0.05);
  }

  &.center-btn {
    background: rgba(239, 68, 68, 0.12);
    border-color: rgba(239, 68, 68, 0.3);
    color: #EF4444;

    &:hover {
      background: rgba(239, 68, 68, 0.25);
      border-color: rgba(239, 68, 68, 0.5);
      box-shadow: 0 4px 12px rgba(239, 68, 68, 0.2);
    }

    &:active {
      background: rgba(239, 68, 68, 0.4);
    }

    .center-icon {
      font-size: 16px;
    }
  }
}

// 变焦控制
.ptz-zoom-row {
  display: flex;
  align-items: center;
  gap: 16px;
  width: 100%;
  justify-content: center;
}

.zoom-btn {
  width: 56px;
  height: 48px;
  border: 1px solid rgba(16, 185, 129, 0.3);
  border-radius: 10px;
  background: rgba(16, 185, 129, 0.08);
  color: #10B981;
  font-size: 18px;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s ease;

  &:hover {
    background: rgba(16, 185, 129, 0.2);
    border-color: rgba(16, 185, 129, 0.5);
    transform: translateY(-1px);
  }

  &:active {
    background: rgba(16, 185, 129, 0.35);
    transform: scale(0.95);
  }

  &.zoom-in {
    border-color: rgba(16, 185, 129, 0.4);
  }
}

.zoom-info {
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 50px;

  .zoom-label {
    font-size: 11px;
    color: #64748B;
  }

  .zoom-value {
    font-size: 14px;
    font-weight: 600;
    color: #10B981;
    font-family: monospace;
  }
}

// 底部操作按钮
.ptz-actions {
  display: flex;
  gap: 8px;
  width: 100%;
  justify-content: center;
}

.action-btn {
  padding: 10px 16px;
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.05);
  color: #94A3B8;
  font-size: 14px;
  min-height: 44px;
  font-weight: 500;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 4px;
  transition: all 0.15s ease;
  white-space: nowrap;

  &:hover {
    background: rgba(255, 255, 255, 0.1);
    border-color: rgba(255, 255, 255, 0.2);
    color: var(--oem-text, #D6DFE9);
    transform: translateY(-1px);
  }

  &.preset-btn {
    border-color: rgba(245, 158, 11, 0.25);
    background: rgba(245, 158, 11, 0.06);
    color: #F59E0B;

    &:hover {
      background: rgba(245, 158, 11, 0.15);
      border-color: rgba(245, 158, 11, 0.4);
    }
  }

  &.reset-btn {
    border-color: rgba(99, 102, 241, 0.25);
    background: rgba(99, 102, 241, 0.06);
    color: #818CF8;

    &:hover {
      background: rgba(99, 102, 241, 0.15);
      border-color: rgba(99, 102, 241, 0.4);
    }
  }
}

// 状态提示
.ptz-status {
  font-size: 12px;
  color: #10B981;
  text-align: center;
  min-height: 18px;

  &.error {
    color: #EF4444;
  }
}
</style>
