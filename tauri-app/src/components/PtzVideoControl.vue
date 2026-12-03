<template>
  <div
    ref="containerRef"
    class="ptz-video-control"
    :class="{ 'drawing': isDrawing, 'ptz-enabled': ptzEnabled }"
    @mousedown="onMouseDown"
    @mousemove="onMouseMove"
    @mouseup="onMouseUp"
    @mouseleave="onMouseUp"
  >
    <slot />

    <svg
      v-if="isDrawing || showSelection"
      class="selection-overlay"
      :viewBox="`0 0 ${videoWidth} ${videoHeight}`"
      preserveAspectRatio="xMidYMid slice"
    >
      <rect
        v-if="selectionRect"
        :x="selectionRect.x"
        :y="selectionRect.y"
        :width="selectionRect.width"
        :height="selectionRect.height"
        :fill="isZoomOut ? 'rgba(255, 100, 100, 0.2)' : 'rgba(64, 158, 255, 0.2)'"
        :stroke="isZoomOut ? '#ff6464' : '#409eff'"
        stroke-width="2"
        stroke-dasharray="5,5"
      />
      <line
        v-if="selectionRect"
        :x1="selectionRect.x + selectionRect.width / 2"
        :y1="selectionRect.y"
        :x2="selectionRect.x + selectionRect.width / 2"
        :y2="selectionRect.y + selectionRect.height"
        :stroke="isZoomOut ? '#ff6464' : '#409eff'"
        stroke-width="1"
        stroke-dasharray="3,3"
      />
      <line
        v-if="selectionRect"
        :x1="selectionRect.x"
        :y1="selectionRect.y + selectionRect.height / 2"
        :x2="selectionRect.x + selectionRect.width"
        :y2="selectionRect.y + selectionRect.height / 2"
        :stroke="isZoomOut ? '#ff6464' : '#409eff'"
        stroke-width="1"
        stroke-dasharray="3,3"
      />
      <circle
        v-if="selectionRect"
        :cx="selectionRect.x + selectionRect.width / 2"
        :cy="selectionRect.y + selectionRect.height / 2"
        r="6"
        :fill="isZoomOut ? '#ff6464' : '#409eff'"
      />
    </svg>

    <div
      v-if="clickPoint"
      class="click-indicator"
      :style="{
        left: clickPoint.x + 'px',
        top: clickPoint.y + 'px'
      }"
    />

    <!-- FOV 补偿状态指示器 -->
    <div
      v-if="ptzEnabled"
      class="ptz-fov-indicator"
    >
      <span>{{ currentZoom.toFixed(1) }}x | FOV: {{ currentFovH.toFixed(0) }}°</span>
      <button
        class="fov-settings-btn"
        title="FOV 设置"
        @mousedown.stop
        @mouseup.stop
        @click.stop="showFovPanel = !showFovPanel"
      >
        ⚙
      </button>
    </div>
    <div
      v-if="statusMessage"
      class="ptz-status"
    >
      {{ statusMessage }}
    </div>

    <!-- FOV 校准向导面板 -->
    <div
      v-if="showFovPanel"
      class="fov-panel"
      @mousedown.stop
      @mouseup.stop
      @click.stop
    >
      <div class="fov-panel-header">
        <span>FOV 视场角设置</span>
        <button
          class="fov-close-btn"
          @mousedown.stop
          @mouseup.stop
          @click.stop="showFovPanel = false"
        >
          ✕
        </button>
      </div>
      <div class="fov-panel-body">
        <div class="fov-current">
          <div class="fov-field">
            <label>水平 FOV</label>
            <span class="fov-value">{{ deviceHfov.toFixed(1) }}°</span>
          </div>
          <div class="fov-field">
            <label>垂直 FOV</label>
            <span class="fov-value">{{ deviceVfov.toFixed(1) }}°</span>
          </div>
        </div>

        <div class="fov-section">
          <button
            class="fov-action-btn detect"
            :disabled="fovBusy"
            @click="autoDetectFov"
          >
            {{ fovBusy ? '探测中...' : '自动探测 (ONVIF)' }}
          </button>
          <button
            class="fov-action-btn calibrate"
            :disabled="fovBusy"
            @click="startCalibration"
          >
            校准向导
          </button>
        </div>

        <div
          v-if="!manualInputVisible"
          class="fov-section"
        >
          <button
            class="fov-action-btn manual"
            @click="manualInputVisible = true"
          >
            手动输入
          </button>
        </div>

        <div
          v-if="manualInputVisible"
          class="fov-section manual-input"
        >
          <div class="fov-input-row">
            <label>HFOV</label>
            <input
              v-model.number="manualHfov"
              type="number"
              step="0.1"
              min="10"
              max="180"
            >
            <span>°</span>
          </div>
          <div class="fov-input-row">
            <label>VFOV</label>
            <input
              v-model.number="manualVfov"
              type="number"
              step="0.1"
              min="10"
              max="180"
            >
            <span>°</span>
          </div>
          <div class="fov-input-actions">
            <button
              class="fov-btn-ok"
              @click="applyManualFov"
            >
              应用
            </button>
            <button
              class="fov-btn-cancel"
              @click="manualInputVisible = false"
            >
              取消
            </button>
          </div>
        </div>

        <div
          v-if="calibrating"
          class="fov-calibrate-hint"
        >
          <div class="calibrate-step">
            步骤 {{ calibrateStep }}/3
          </div>
          <div class="calibrate-instruction">
            {{ calibrateInstruction }}
          </div>
          <button
            class="fov-btn-cancel"
            @click="cancelCalibration"
          >
            退出校准
          </button>
        </div>

        <div
          v-if="fovResult"
          class="fov-result"
        >
          <div
            class="fov-result-text"
            :class="{ success: fovResult.success }"
          >
            {{ fovResult.message }}
          </div>
        </div>
      </div>
    </div>

    <!-- 校准模式遮罩 -->
    <div
      v-if="calibrating"
      class="calibrate-overlay"
      @click.stop="onCalibrateClick"
    >
      <div class="calibrate-crosshair">
        <div class="calibrate-target-hint">
          {{ calibrateInstruction }}
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const props = defineProps({
  deviceId: {
    type: String,
    default: ''
  },
  ptzEnabled: {
    type: Boolean,
    default: true
  },
  // 🎯 hfov/vfov 不再通过 props 传入，改为从后端设备配置动态获取
  // 这确保不同摄像机使用各自正确的 FOV 参数
  minZoom: {
    type: Number,
    default: 1
  },
  maxZoom: {
    type: Number,
    default: 10
  }
})

const emit = defineEmits(['error', 'status-update'])

const containerRef = ref(null)
const videoWidth = ref(640)
const videoHeight = ref(480)
const isDrawing = ref(false)
const showSelection = ref(false)
const startPoint = ref(null)
const currentPoint = ref(null)
const clickPoint = ref(null)
const isZoomOut = ref(false)
const statusMessage = ref('')
const isBusy = ref(false)

// ========== FOV 校准向导状态 ==========
const showFovPanel = ref(false)
const fovBusy = ref(false)
const manualInputVisible = ref(false)
const manualHfov = ref(60)
const manualVfov = ref(34)
const fovResult = ref(null)
const calibrating = ref(false)
const calibrateStep = ref(0)
const calibrateInstruction = ref('')

// 打开 FOV 面板时同步当前值到手动输入框
watch(showFovPanel, (visible) => {
  if (visible) {
    manualHfov.value = Math.round(deviceHfov.value * 10) / 10
    manualVfov.value = Math.round(deviceVfov.value * 10) / 10
    fovResult.value = null
  }
})

// 校准步骤配置：点击画面3个位置来校准
// Step 1: 点击最右侧中心 → 校准水平 FOV
// Step 2: 点击最上方中心 → 校准垂直 FOV
// Step 3: 点击任意位置 → 验证精度
const calibrateSteps = [
  { instruction: '请点击画面最右侧边缘的中心位置', target: { x: 1.0, y: 0.0 } },
  { instruction: '请点击画面最上方边缘的中心位置', target: { x: 0.0, y: 1.0 } },
  { instruction: '校准完成！请点击任意位置验证精度', target: null }
]

// ========== 状态缓存（核心改进：维护当前云台位置，减少 GetStatus 请求） ==========
  // zoom 值使用设备原始空间：如果设备报 [0, 1]，zoom 就在 [0, 1]；如果设备报 [1, 10]，zoom 就在 [1, 10]
  const currentStatus = ref({
    pan: 0,      // 当前水平位置 [-1, 1]
    tilt: 0,     // 当前垂直位置 [-1, 1]
    zoom: 0      // 当前变焦（设备空间值，初始化时使用最小值 0）
  })

  // 🎯 FOV 从后端设备配置获取，不再通过 props 传入
  // 默认值仅用于首次渲染，挂载后会自动获取设备实际 FOV
  const deviceHfov = ref(60)
  const deviceVfov = ref(34)

  // 🎯 设备实际 zoom 范围（从后端 GetPTZConfigurationOptions 获取）
  // 初始值设为 [-1, -1] 表示"未初始化"，避免被误判为归一化设备
  const deviceZoomMin = ref(-1)
  const deviceZoomMax = ref(-1)
  const deviceZoomInitialized = ref(false)

  // 🎯 判断设备是否为归一化 zoom（范围 <= 1）
  const isZoomNormalized = computed(() => {
    return deviceZoomMax.value >= 0 && deviceZoomMax.value <= 1.0
  })

  // 🎯 用户界面显示的最大变焦倍数（根据设备能力自动调整）
  const userMaxZoom = computed(() => {
    if (!deviceZoomInitialized.value) {
      return 10.0 // 未初始化时默认 10x
    }
    if (isZoomNormalized.value) {
      // 归一化设备：默认显示 10x
      return 10.0
    }
    // 非归一化设备：直接使用设备最大值
    return deviceZoomMax.value > 1 ? deviceZoomMax.value : 10.0
  })

  // 🎯 变焦步进倍率（每次框选的变焦倍数变化）
  const ZOOM_STEP_IN = 1.5    // 放大：每次 ×1.5 倍
  const ZOOM_STEP_OUT = 1 / 1.5  // 缩小：每次 ÷1.5 倍

  // ============ 用户空间 ↔ 设备空间 转换函数 ============
  // 用户空间：用户看到的倍数 [1, userMaxZoom]
  // 设备空间：设备实际接受的值

  function userZoomToDeviceZoom(userZoom) {
    if (!deviceZoomInitialized.value) {
      // 未初始化时，直接返回用户 zoom（假设是非归一化设备 [1, 10]）
      return Math.max(1.0, Math.min(10.0, userZoom))
    }
    if (isZoomNormalized.value) {
      // 归一化设备：用户 [1, maxUserZoom] → 设备 [0, 1]
      const ratio = (userZoom - 1.0) / (userMaxZoom.value - 1.0)
      return deviceZoomMin.value + ratio * (deviceZoomMax.value - deviceZoomMin.value)
    }
    // 非归一化设备：直接映射
    return Math.max(deviceZoomMin.value, Math.min(deviceZoomMax.value, userZoom))
  }

  function deviceZoomToUserZoom(deviceZoom) {
    if (!deviceZoomInitialized.value) {
      // 未初始化时，直接返回设备 zoom
      return deviceZoom
    }
    if (isZoomNormalized.value) {
      // 归一化设备：设备 [0, 1] → 用户 [1, maxUserZoom]
      const range = deviceZoomMax.value - deviceZoomMin.value
      if (range <= 0) {return 1.0}
      const ratio = (deviceZoom - deviceZoomMin.value) / range
      return 1.0 + ratio * (userMaxZoom.value - 1.0)
    }
    // 非归一化设备：直接返回
    return deviceZoom
  }

  // 将设备 zoom 值转换为用户可理解的变焦倍数（仅用于显示）
  const currentZoomMultiplier = computed(() => {
    return deviceZoomToUserZoom(currentStatus.value.zoom)
  })

  const currentZoom = computed(() => currentZoomMultiplier.value)

  // 动态 FOV 计算：Zoom 越大，FOV 越小
  const currentFovH = computed(() => {
    const mult = Math.max(1.0, currentZoomMultiplier.value)
    return deviceHfov.value / mult
  })
  const currentFovV = computed(() => {
    const mult = Math.max(1.0, currentZoomMultiplier.value)
    return deviceVfov.value / mult
  })

  // 状态刷新定时器
  let statusRefreshTimer = null
  const STATUS_REFRESH_INTERVAL = 5000

  // ========== 获取设备 FOV ==========
  async function fetchDeviceFov() {
    if (!props.deviceId) {return}
    try {
      const result = await invoke('ptz_get_device_fov', { deviceId: props.deviceId })
      if (result && result.hfov) {
        deviceHfov.value = result.hfov
        deviceVfov.value = result.vfov || result.hfov * 0.56 // 近似16:9比例
      }
    } catch (e) {
      console.debug('[PtzVideoControl] 获取FOV失败:', e)
    }
  }

  // ========== 获取设备实际 zoom 范围 ==========
  async function fetchDeviceZoomRange(retryCount = 0) {
    if (!props.deviceId) {return}
    const maxRetries = 5
    const retryDelay = 1000 // 1秒间隔重试
    try {
      const result = await invoke('ptz_get_device_info', { deviceId: props.deviceId })
      if (result && result.zoom_max != null && result.zoom_min != null) {
        const zMin = result.zoom_min
        const zMax = result.zoom_max

        deviceZoomMin.value = zMin
        deviceZoomMax.value = zMax
        deviceZoomInitialized.value = true

        // 🎯 初始化 zoom 为设备最小值（非归一化设备为 1.0，归一化设备为 0.0）
        // 防止 currentStatus.zoom=0 被误认为合法值导致后续计算异常
        if (currentStatus.value.zoom < zMin) {
          currentStatus.value.zoom = zMin
          console.log(`[PtzVideoControl] 初始化 zoom 为设备最小值: ${zMin}`)
        }

        const isNormalized = zMax <= 1.0 && zMax >= 0 && zMax > zMin
        console.log(`[PtzVideoControl] 设备 zoom 范围: [${zMin}, ${zMax}] ${isNormalized ? '(归一化)' : '(非归一化)'}`)
      } else {
        // 设备没有返回 zoom 范围，使用默认值
        deviceZoomMin.value = 1
        deviceZoomMax.value = 10
        deviceZoomInitialized.value = true
        console.warn('[PtzVideoControl] 设备未返回 zoom 范围，使用默认值 [1, 10]')
      }
    } catch (e) {
      const errMsg = String(e)
      // 🎯 设备未注册时重试：组件挂载可能早于设备注册完成
      if (errMsg.includes('设备未注册') && retryCount < maxRetries) {
        console.warn(`[PtzVideoControl] 设备未注册，${retryDelay}ms后重试 (${retryCount + 1}/${maxRetries}): ${props.deviceId}`)
        setTimeout(() => fetchDeviceZoomRange(retryCount + 1), retryDelay)
        return
      }
      console.error('[PtzVideoControl] 获取zoom范围失败:', e)
      // 失败时使用安全的默认值
      deviceZoomMin.value = 1
      deviceZoomMax.value = 10
      deviceZoomInitialized.value = true
    }
  }

const selectionRect = computed(() => {
  if (!startPoint.value || !currentPoint.value) {return null}
  const x = Math.min(startPoint.value.x, currentPoint.value.x)
  const y = Math.min(startPoint.value.y, currentPoint.value.y)
  const width = Math.abs(currentPoint.value.x - startPoint.value.x)
  const height = Math.abs(currentPoint.value.y - startPoint.value.y)
  return { x, y, width, height }
})

const dragDirection = computed(() => {
  if (!startPoint.value || !currentPoint.value) {return 0}
  return currentPoint.value.x - startPoint.value.x
})

// ========== 状态同步：从后端获取当前云台位置 ==========
async function fetchStatus() {
  if (!props.deviceId) {return}
  try {
    const result = await invoke('ptz_get_current_position', {
      deviceId: props.deviceId
    })
    if (result) {
      // 处理 zoom 值：
      // zoom 永远使用前端本地维护的值，不从 GetStatus 更新
      // 原因：部分设备 GetStatus 不返回 Zoom 节点，解析器默认返回 1.0（而非 0.0），
      //       会覆盖正确的 zoom 缓存值，导致连续放大失败、缩小变放大等问题。
      // 前端在 handleFrameZoom 成功后通过 currentStatus.value.zoom = deviceZoom 更新。
      const zoomVal = currentStatus.value.zoom // 永远保持当前值

      currentStatus.value = {
        pan: result.pan ?? 0,
        tilt: result.tilt ?? 0,
        zoom: zoomVal
      }
      emit('status-update', { ...currentStatus.value })
    }
  } catch (e) {
    // 静默失败，不干扰用户操作
    console.debug('[PtzVideoControl] 获取状态失败:', e)
  }
}

// ========== 核心：把点击位置直接映射为画面上的绝对归一化坐标 ==========
/**
 * 这里不再把点击点做为“当前中心的偏移量”叠加，而是把它直接转成绝对 PTZ 目标点：
 * - 左边缘 -> pan = -1
 * - 右边缘 -> pan = 1
 * - 中间 -> pan = 0
 * - 上边缘 -> tilt = 1
 * - 下边缘 -> tilt = -1
 *
 * 这样点击哪个位置，云台就会转到哪个位置，不会出现总是落到画面中心的情况。
 */
function screenPointToAbsolutePanTilt(normX, normY) {
  const pan = (normX - 0.5) * 2
  const tilt = (0.5 - normY) * 2
  const clampedPan = Math.max(-1, Math.min(1, pan))
  const clampedTilt = Math.max(-1, Math.min(1, tilt))
  return { pan: clampedPan, tilt: clampedTilt }
}

function onMouseDown(e) {
  // 冒泡阶段：如果子元素已 stopPropagation，这里不会被调用
  if (!props.ptzEnabled || !props.deviceId) {return}
  if (e.button !== 0) {return}
  if (calibrating.value) {return}
  e.stopPropagation()
  const rect = getVideoDisplayRect()
  const x = e.clientX - rect.left
  const y = e.clientY - rect.top
  startPoint.value = { x, y }
  currentPoint.value = { x, y }
  isDrawing.value = true
  showSelection.value = true
  isZoomOut.value = false
}

function onMouseMove(e) {
  if (!isDrawing.value) {return}
  // 拖拽过程中不检查交互式元素（已在 mousedown 时设置了 isDrawing）
  e.stopPropagation()
  const rect = getVideoDisplayRect()
  const x = e.clientX - rect.left
  const y = e.clientY - rect.top
  currentPoint.value = { x, y }
}

function onMouseUp(e) {
  if (!props.ptzEnabled || !props.deviceId) {return}
  if (!isDrawing.value) {return}
  // PTZ 操作结束，阻止冒泡
  e.stopPropagation()
  isDrawing.value = false
  if (!startPoint.value) {
    return
  }
  const endPoint = currentPoint.value || startPoint.value
  const dragDist = Math.sqrt(
    Math.pow(endPoint.x - startPoint.value.x, 2) +
    Math.pow(endPoint.y - startPoint.value.y, 2)
  )

  if (dragDist < 10) {
    const rect = getVideoDisplayRect()
    const x = startPoint.value.x
    const y = startPoint.value.y
    clickPoint.value = { x, y }
    setTimeout(() => {
      clickPoint.value = null
    }, 300)
    const normX = x / rect.width
    const normY = y / rect.height

    console.log('[PTZ] 点击调试信息:')
    console.log('  - 容器尺寸:', containerRef.value?.getBoundingClientRect())
    console.log('  - 视频显示区域:', rect)
    console.log('  - 点击相对坐标:', { x, y })
    console.log('  - 归一化坐标:', { normX, normY })
    console.log('  - PTZ坐标:', { pan: (normX - 0.5) * 2, tilt: (0.5 - normY) * 2 })

    handleClickMove(normX, normY)
    // 点击操作后立即清除状态
    showSelection.value = false
    startPoint.value = null
    currentPoint.value = null
    isZoomOut.value = false
  } else if (selectionRect.value && selectionRect.value.width > 20 && selectionRect.value.height > 20) {
    // 🎯 方向判断（修正版）：
    // 用户交互意图：
    // - 从右往左划（dragDx < 0）：用户想缩小画面（zoom out）
    // - 从左往右划（dragDx > 0）：用户想放大画面（zoom in）
    // 关键：drag 方向的正负决定 zoom 方向，与直觉一致
    const dragDx = endPoint.x - startPoint.value.x
    // ✅ 已修正：right-to-left (dragDx < 0) = zoom out
    const detectedZoomOut = dragDx < 0
    console.log('[PTZ框选] 方向判断:', {
      startX: startPoint.value.x,
      endX: endPoint.x,
      dragDx: dragDx,
      dragDirection: dragDx < 0 ? 'right-to-left → zoom out' : 'left-to-right → zoom in',
      detectedZoomOut: detectedZoomOut,
      selectionWidth: selectionRect.value.width,
      selectionHeight: selectionRect.value.height
    })
    isZoomOut.value = detectedZoomOut
    // 框选变焦 - 状态清除由 handleFrameZoom 的 finally 块处理
    handleFrameZoom()
  } else {
    showStatus('画框太小，请重新选择', true)
    // 画框太小时立即清除状态
    showSelection.value = false
    startPoint.value = null
    currentPoint.value = null
    isZoomOut.value = false
  }
}

function getContainerRect() {
  const container = containerRef.value
  if (!container) {
    return { left: 0, top: 0, width: videoWidth.value, height: videoHeight.value }
  }
  return container.getBoundingClientRect()
}

function getVideoDisplayRect() {
  const container = containerRef.value
  if (!container) {
    return { left: 0, top: 0, width: videoWidth.value, height: videoHeight.value }
  }

  const containerRect = container.getBoundingClientRect()
  const video = container.querySelector('video')

  if (!video || !video.videoWidth || !video.videoHeight) {
    return containerRect
  }

  const videoAspect = video.videoWidth / video.videoHeight
  const containerAspect = containerRect.width / containerRect.height

  let displayWidth, displayHeight, displayLeft, displayTop

  if (videoAspect > containerAspect) {
    displayWidth = containerRect.width
    displayHeight = containerRect.width / videoAspect
    displayLeft = containerRect.left
    displayTop = containerRect.top + (containerRect.height - displayHeight) / 2
  } else {
    displayHeight = containerRect.height
    displayWidth = containerRect.height * videoAspect
    displayLeft = containerRect.left + (containerRect.width - displayWidth) / 2
    displayTop = containerRect.top
  }

  return {
    left: displayLeft,
    top: displayTop,
    width: displayWidth,
    height: displayHeight
  }
}

async function handleClickMove(normX, normY) {
  const pan = (normX - 0.5) * 2
  const tilt = (0.5 - normY) * 2
  const clampedPan = Math.min(1, Math.max(-1, pan))
  const clampedTilt = Math.min(1, Math.max(-1, tilt))

  try {
    const result = await invoke('ptz_move_absolute', {
      deviceId: props.deviceId,
      pan: clampedPan,
      tilt: clampedTilt,
      zoom: currentStatus.value.zoom,  // 传当前 zoom，避免后端重置为最小值
      hfov: deviceHfov.value,
      vfov: deviceVfov.value,
      isFrameZoom: false
    })
    console.log('[PTZ] 后端返回:', result)
    // 点击后刷新状态（获取最新 pan/tilt/zoom）
    fetchStatus()
  } catch (error) {
    console.error('[PTZ] 绝对定位失败:', error)
  }
}

/**
 * 画框变焦处理 - 定位 + 变焦
 * 逻辑：
 * 1. 框选中心 → pan/tilt 目标点（将框选中心移到画面中心）
 * 2. 固定倍数步进变焦：
 *    - 放大（从左往右划）：每次 ×1.5 倍
 *    - 缩小（从右往左划）：每次 ÷1.5 倍
 * 3. 已到 zoom 极限值时跳过变倍，仅执行 pan/tilt 定位
 * 4. 在用户空间（倍数）中计算，转换为设备空间后发送命令
 */
async function handleFrameZoom() {
  if (!selectionRect.value) {return}
  if (isBusy.value) {
    console.warn('[PTZ框选] 设备忙碌，跳过本次框选')
    // 清除框选状态，避免残留
    startPoint.value = null
    currentPoint.value = null
    showSelection.value = false
    isZoomOut.value = false
    return
  }

  // 检查设备是否已初始化
  if (!deviceZoomInitialized.value) {
    showStatus('设备变焦范围未初始化，请稍候重试', true)
    // 清除框选状态，避免残留
    startPoint.value = null
    currentPoint.value = null
    showSelection.value = false
    isZoomOut.value = false
    return
  }

  isBusy.value = true

// 🎯 锁定方向值，确保整个函数执行过程中不会改变
const zoomOut = isZoomOut.value
console.log('[PTZ框选] 锁定方向:', { isZoomOut: zoomOut })

const rect = selectionRect.value
const displayRect = getVideoDisplayRect()
const W = displayRect.width
const H = displayRect.height

  // 框选中心相对画面中心的偏移（0=中心，±1=边缘）
  const cx = (rect.x + rect.width / 2) / W
  const cy = (rect.y + rect.height / 2) / H
  const offsetPan = (cx - 0.5) * 2
  const offsetTilt = (0.5 - cy) * 2

  // 在用户空间（倍数）中获取当前 zoom
  let curUserZoom = deviceZoomToUserZoom(currentStatus.value.zoom)

  // 保护：确保当前 zoom 不小于 1.0（用户空间最小值）
  // 防止 0 * 1.5 = 0 的死循环
  if (curUserZoom < 1.0) {
    curUserZoom = 1.0
  }

  // 保护：确保当前 zoom 不大于 userMaxZoom
  if (curUserZoom > userMaxZoom.value) {
    curUserZoom = userMaxZoom.value
  }

  console.log('[PTZ框选] 当前状态:', {
    curDeviceZoom: currentStatus.value.zoom,
    curUserZoom: curUserZoom,
    userMaxZoom: userMaxZoom.value,
    deviceZoomMin: deviceZoomMin.value,
    deviceZoomMax: deviceZoomMax.value,
    isZoomNormalized: isZoomNormalized.value,
    isZoomOut: zoomOut  // 使用锁定的本地变量
  })

  // 判断是否已到极限值（在用户空间中判断）
  const isAtMaxZoom = curUserZoom >= userMaxZoom.value - 0.01
  const isAtMinZoom = curUserZoom <= 1.0 + 0.01

  // 已到极限值时：跳过变倍只做定位
  let skipZoom = false
  if (zoomOut && isAtMinZoom) {
    skipZoom = true
    showStatus(`已到最小变焦 1.0x，仅定位`)
  } else if (!zoomOut && isAtMaxZoom) {
    skipZoom = true
    showStatus(`已到最大变焦 ${userMaxZoom.value.toFixed(1)}x，仅定位`)
  }

  // 计算目标 zoom（在用户空间中）
  let targetUserZoom
  if (skipZoom) {
    targetUserZoom = curUserZoom
    console.log('[PTZ框选] 跳过变焦，仅定位:', { curUserZoom })
  } else if (zoomOut) {
    // 缩小：每次 ÷1.5 倍
    targetUserZoom = curUserZoom * ZOOM_STEP_OUT
    console.log('[PTZ框选] 计算缩小:', {
      curUserZoom,
      ZOOM_STEP_OUT,
      result: `${curUserZoom} × ${ZOOM_STEP_OUT} = ${targetUserZoom}`
    })
  } else {
    // 放大：每次 ×1.5 倍
    targetUserZoom = curUserZoom * ZOOM_STEP_IN
    console.log('[PTZ框选] 计算放大:', {
      curUserZoom,
      ZOOM_STEP_IN,
      result: `${curUserZoom} × ${ZOOM_STEP_IN} = ${targetUserZoom}`
    })
  }

  // clamp 到用户空间的有效范围
  targetUserZoom = Math.max(1.0, Math.min(userMaxZoom.value, targetUserZoom))

  // 转换为设备空间值发送
  const deviceZoom = userZoomToDeviceZoom(targetUserZoom)

  console.log('[PTZ框选] zoom计算:', {
    curUserZoom: curUserZoom,
    targetUserZoom: targetUserZoom,
    deviceZoom: deviceZoom,
    skipZoom: skipZoom,
    zoomOut: zoomOut,  // 使用锁定的本地变量
    isAtMinZoom: isAtMinZoom,
    isAtMaxZoom: isAtMaxZoom,
    ZOOM_STEP_IN: ZOOM_STEP_IN,
    ZOOM_STEP_OUT: ZOOM_STEP_OUT
  })

  try {
    // 🎯 构造传给后端的参数
    const panParam = Math.max(-1, Math.min(1, offsetPan))
    const tiltParam = Math.max(-1, Math.min(1, offsetTilt))

    console.log('[PTZ框选] 发送给后端:', {
      pan: panParam,
      tilt: tiltParam,
      zoom: deviceZoom,
      isFrameZoom: true,
      zoomDirection: zoomOut ? 'OUT (缩小)' : 'IN (放大)',
      curUserZoom: curUserZoom,
      targetUserZoom: targetUserZoom
    })

    const result = await invoke('ptz_move_absolute', {
      deviceId: props.deviceId,
      pan: panParam,
      tilt: tiltParam,
      zoom: deviceZoom,
      hfov: deviceHfov.value,
      vfov: deviceVfov.value,
      isFrameZoom: true
    })

    console.log('[PTZ框选] 后端返回:', result, '(isFrameZoom 确认:', result.isFrameZoom ?? 'undefined (参数未传递!)', ')')

    // 更新本地状态（使用设备空间值）
    currentStatus.value.zoom = deviceZoom

    const action = zoomOut ? '缩小' : '放大'
    if (!skipZoom) {
      showStatus(`${action}: ${curUserZoom.toFixed(1)}x → ${targetUserZoom.toFixed(1)}x`)
    }
    // 操作后刷新 pan/tilt，但**不刷新 zoom**
    // 因为很多设备 GetStatus 返回的 zoom 值不可靠（可能返回 0）
    // 覆盖本地维护的 zoom 值会导致连续变倍失败
    setTimeout(async () => {
      if (!props.deviceId) {return}
      try {
        const result = await invoke('ptz_get_current_position', {
          deviceId: props.deviceId
        })
        if (result) {
          // 只更新 pan/tilt，保持 zoom 不变
          currentStatus.value = {
            pan: result.pan ?? currentStatus.value.pan,
            tilt: result.tilt ?? currentStatus.value.tilt,
            zoom: currentStatus.value.zoom  // 保持本地维护的 zoom
          }
          emit('status-update', { ...currentStatus.value })
        }
      } catch (e) {
        console.debug('[PtzVideoControl] 刷新 pan/tilt 失败:', e)
      }
    }, 500)
  } catch (err) {
    const errorMessage = err.message || JSON.stringify(err)
    showStatus('变焦控制失败: ' + errorMessage, true)
    emit('error', err)
  } finally {
    // 立即重置 isBusy，不要延迟
    isBusy.value = false
    // 立即清除框选状态，允许连续框选
    startPoint.value = null
    currentPoint.value = null
    showSelection.value = false
  }
}

function showStatus(msg, isError = false) {
  statusMessage.value = msg
  if (isError) {emit('error', new Error(msg))}
  setTimeout(() => {
    statusMessage.value = ''
  }, 3000)
}

// ========== FOV 校准向导方法 ==========

// 自动探测 FOV
async function autoDetectFov() {
  if (!props.deviceId || fovBusy.value) {return}
  fovBusy.value = true
  fovResult.value = null
  try {
    const result = await invoke('ptz_detect_device_fov', { deviceId: props.deviceId })
    if (result.success) {
      deviceHfov.value = result.hfov
      deviceVfov.value = result.vfov
      fovResult.value = { success: true, message: `探测成功: H=${result.hfov.toFixed(1)}° V=${result.vfov.toFixed(1)}°` }
    } else {
      fovResult.value = { success: false, message: result.message || '设备不支持自动探测，请使用校准向导或手动输入' }
    }
  } catch (e) {
    fovResult.value = { success: false, message: '探测失败: ' + (e.message || e) }
  } finally {
    fovBusy.value = false
  }
}

// 启动校准向导
function startCalibration() {
  if (!props.deviceId) {return}
  calibrating.value = true
  calibrateStep.value = 1
  calibrateInstruction.value = calibrateSteps[0].instruction
  showFovPanel.value = false
  fovResult.value = null
  showStatus('FOV 校准模式已启动', false)
}

// 取消校准
function cancelCalibration() {
  calibrating.value = false
  calibrateStep.value = 0
  calibrateInstruction.value = ''
}

// 校准模式下点击画面处理
async function onCalibrateClick(e) {
  if (!calibrating.value) {return}
  e.stopPropagation()

  const rect = getVideoDisplayRect()
  const x = e.clientX - rect.left
  const y = e.clientY - rect.top
  const normX = x / rect.width
  const normY = y / rect.height

  // 归一化坐标转为 [-1, 1] 范围
  const clickX = (normX - 0.5) * 2
  const clickY = (0.5 - normY) * 2

  const stepIdx = calibrateStep.value - 1
  if (stepIdx < 0 || stepIdx >= calibrateSteps.length) {return}

  if (calibrateStep.value <= 2) {
    // 校准步骤 1-2: 调用后端校准命令
    fovBusy.value = true
    showStatus('正在校准... 请等待摄像机移动完成', false)

    try {
      const result = await invoke('ptz_calibrate_fov', {
        deviceId: props.deviceId,
        clickX: clickX,
        clickY: clickY
      })

      if (result.calibrated) {
        deviceHfov.value = result.hfov
        deviceVfov.value = result.vfov
        showStatus(`校准成功: H=${result.hfov.toFixed(1)}° V=${result.vfov.toFixed(1)}°`, false)
      } else {
        showStatus(result.message || '校准未成功，请尝试点击更边缘的位置', true)
      }
    } catch (err) {
      showStatus('校准失败: ' + (err.message || err), true)
    } finally {
      fovBusy.value = false
    }

    // 进入下一步
    if (calibrateStep.value < 3) {
      calibrateStep.value++
      calibrateInstruction.value = calibrateSteps[calibrateStep.value - 1].instruction
    } else {
      // 校准完成
      calibrating.value = false
      calibrateStep.value = 0
    }
  } else {
    // 步骤 3: 验证步骤 - 正常点击移动
    calibrating.value = false
    calibrateStep.value = 0
    handleClickMove(normX, normY)
    showStatus('校准完成，已退出校准模式', false)
    showFovPanel.value = true
  }
}

// 手动应用 FOV
async function applyManualFov() {
  if (!props.deviceId || !manualHfov.value || !manualVfov.value) {return}
  try {
    await invoke('ptz_set_device_fov', {
      deviceId: props.deviceId,
      hfov: manualHfov.value,
      vfov: manualVfov.value
    })
    deviceHfov.value = manualHfov.value
    deviceVfov.value = manualVfov.value
    fovResult.value = { success: true, message: `已设置: H=${manualHfov.value.toFixed(1)}° V=${manualVfov.value.toFixed(1)}°` }
    manualInputVisible.value = false
  } catch (e) {
    fovResult.value = { success: false, message: '设置失败: ' + (e.message || e) }
  }
}

function updateSize() {
  const container = containerRef.value
  if (container) {
    videoWidth.value = container.offsetWidth
    videoHeight.value = container.offsetHeight
  }
}

// ========== 生命周期：初始化状态同步 ==========
onMounted(() => {
  updateSize()
  window.addEventListener('resize', updateSize)

  // 初始获取设备状态和 FOV（仅 PTZ 设备才需要，避免非云台摄像机刷"设备未注册"）
  if (props.ptzEnabled && props.deviceId) {
    fetchStatus()
    fetchDeviceFov()
    fetchDeviceZoomRange()
  }

  // 定期刷新状态以校准缓存
  statusRefreshTimer = setInterval(() => {
    if (props.ptzEnabled && props.deviceId && !isBusy.value) {
      fetchStatus()
    }
  }, STATUS_REFRESH_INTERVAL)
})

onUnmounted(() => {
  window.removeEventListener('resize', updateSize)
  if (statusRefreshTimer) {
    clearInterval(statusRefreshTimer)
    statusRefreshTimer = null
  }
})

// 设备切换时重新获取状态
watch(() => props.deviceId, (newId) => {
  if (newId && props.ptzEnabled) {
    // 重置状态
    currentStatus.value = { pan: 0, tilt: 0, zoom: 1 }
    // 重置 zoom 范围（标记为未初始化）
    deviceZoomInitialized.value = false
    deviceZoomMin.value = -1
    deviceZoomMax.value = -1
    fetchStatus()
    fetchDeviceZoomRange()
    showStatus('PTZ控制已启用')
  }
})

// 暴露方法供父组件调用
defineExpose({
  controlMode: 'auto',
  // 允许父组件更新缓存的 zoom 状态
  updateZoom(newZoom) {
    currentStatus.value.zoom = Math.max(deviceZoomMin.value, Math.min(deviceZoomMax.value, newZoom))
  },
  // 允许父组件刷新状态
  refreshStatus: fetchStatus,
  // 获取当前缓存状态
  getCurrentStatus() {
    return { ...currentStatus.value }
  }
})
</script>

<style scoped>
.ptz-video-control {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: hidden;
  cursor: default;
}

.ptz-video-control.ptz-enabled {
  cursor: crosshair;
}

.ptz-video-control.drawing {
  cursor: crosshair;
}

.selection-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 10;
}

.click-indicator {
  position: absolute;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: rgba(64, 158, 255, 0.8);
  transform: translate(-50%, -50%);
  pointer-events: none;
  z-index: 11;
  animation: clickPulse 0.3s ease-out;
}

@keyframes clickPulse {
  0% {
    transform: translate(-50%, -50%) scale(0);
    opacity: 1;
  }
  50% {
    transform: translate(-50%, -50%) scale(1.5);
    opacity: 0.8;
  }
  100% {
    transform: translate(-50%, -50%) scale(1);
    opacity: 0;
  }
}

/* FOV 补偿状态指示器 */
.ptz-fov-indicator {
  position: absolute;
  top: 10px;
  right: 10px;
  background: rgba(0, 0, 0, 0.7);
  color: var(--oem-primary, #3B82F6);
  padding: 4px 8px;
  border-radius: 4px;
  font-size: 11px;
  font-family: monospace;
  pointer-events: none;
  z-index: 20;
}

.ptz-status {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  background: rgba(0, 0, 0, 0.8);
  color: #fff;
  padding: 12px 24px;
  border-radius: 8px;
  font-size: 14px;
  pointer-events: none;
  z-index: 30;
  animation: fadeInOut 3s ease-in-out;
}

@keyframes fadeInOut {
  0% {
    opacity: 0;
    transform: translate(-50%, -50%) scale(0.9);
  }
  10% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1);
  }
  90% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1);
  }
  100% {
    opacity: 0;
    transform: translate(-50%, -50%) scale(0.9);
  }
}

/* FOV 设置按钮 */
.fov-settings-btn {
  display: inline-block;
  background: none;
  border: none;
  color: var(--oem-primary, #3B82F6);
  cursor: pointer;
  font-size: 14px;
  padding: 0 4px;
  margin-left: 4px;
  opacity: 0.7;
  transition: opacity 0.2s;
  pointer-events: auto;
}
.fov-settings-btn:hover {
  opacity: 1;
}

/* FOV 面板 */
.fov-panel {
  position: absolute;
  top: 40px;
  right: 10px;
  width: 260px;
  background: rgba(20, 25, 35, 0.96);
  border: 1px solid rgba(59, 130, 246, 0.3);
  border-radius: 8px;
  z-index: 50;
  font-size: 13px;
  color: #e0e0e0;
  box-shadow: 0 4px 20px rgba(0, 0, 0, 0.5);
}

.fov-panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 14px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.1);
  font-weight: 600;
  color: var(--oem-primary, #3B82F6);
}

.fov-close-btn {
  background: none;
  border: none;
  color: #888;
  cursor: pointer;
  font-size: 16px;
  padding: 0;
}
.fov-close-btn:hover {
  color: #fff;
}

.fov-panel-body {
  padding: 12px 14px;
}

.fov-current {
  display: flex;
  gap: 12px;
  margin-bottom: 12px;
  padding: 8px 10px;
  background: rgba(0, 0, 0, 0.3);
  border-radius: 4px;
}

.fov-field {
  flex: 1;
}
.fov-field label {
  display: block;
  font-size: 11px;
  color: #888;
  margin-bottom: 2px;
}
.fov-value {
  font-size: 16px;
  font-weight: 600;
  color: var(--oem-primary, #3B82F6);
  font-family: monospace;
}

.fov-section {
  margin-bottom: 10px;
  display: flex;
  gap: 8px;
}

.fov-action-btn {
  flex: 1;
  padding: 8px 10px;
  border: 1px solid rgba(59, 130, 246, 0.4);
  background: rgba(59, 130, 246, 0.1);
  color: var(--oem-primary, #3B82F6);
  border-radius: 4px;
  cursor: pointer;
  font-size: 12px;
  transition: all 0.2s;
}
.fov-action-btn:hover:not(:disabled) {
  background: rgba(59, 130, 246, 0.2);
  border-color: rgba(59, 130, 246, 0.6);
}
.fov-action-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.fov-action-btn.detect {
  border-color: rgba(100, 200, 100, 0.4);
  background: rgba(100, 200, 100, 0.1);
  color: #6ccc6c;
}
.fov-action-btn.detect:hover:not(:disabled) {
  background: rgba(100, 200, 100, 0.2);
}
.fov-action-btn.calibrate {
  border-color: rgba(255, 180, 50, 0.4);
  background: rgba(255, 180, 50, 0.1);
  color: #ffb432;
}
.fov-action-btn.calibrate:hover:not(:disabled) {
  background: rgba(255, 180, 50, 0.2);
}
.fov-action-btn.manual {
  border-color: rgba(180, 180, 180, 0.3);
  background: rgba(180, 180, 180, 0.08);
  color: #ccc;
}
.fov-action-btn.manual:hover:not(:disabled) {
  background: rgba(180, 180, 180, 0.15);
}

.manual-input {
  flex-direction: column;
}
.fov-input-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}
.fov-input-row label {
  width: 48px;
  font-size: 12px;
  color: #aaa;
}
.fov-input-row input {
  flex: 1;
  width: 60px;
  padding: 4px 6px;
  background: rgba(0, 0, 0, 0.4);
  border: 1px solid rgba(255, 255, 255, 0.15);
  border-radius: 3px;
  color: #fff;
  font-size: 13px;
  font-family: monospace;
}
.fov-input-row span {
  color: #888;
}
.fov-input-actions {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}
.fov-btn-ok {
  flex: 1;
  padding: 6px;
  background: rgba(59, 130, 246, 0.2);
  border: 1px solid rgba(59, 130, 246, 0.4);
  color: var(--oem-primary, #3B82F6);
  border-radius: 3px;
  cursor: pointer;
  font-size: 12px;
}
.fov-btn-ok:hover {
  background: rgba(59, 130, 246, 0.3);
}
.fov-btn-cancel {
  flex: 1;
  padding: 6px;
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid rgba(255, 255, 255, 0.15);
  color: #aaa;
  border-radius: 3px;
  cursor: pointer;
  font-size: 12px;
}
.fov-btn-cancel:hover {
  background: rgba(255, 255, 255, 0.12);
}

.fov-calibrate-hint {
  padding: 10px;
  background: rgba(255, 180, 50, 0.1);
  border: 1px solid rgba(255, 180, 50, 0.3);
  border-radius: 4px;
  margin-bottom: 8px;
}
.calibrate-step {
  font-size: 11px;
  color: #ffb432;
  font-weight: 600;
  margin-bottom: 4px;
}
.calibrate-instruction {
  font-size: 12px;
  color: #e0e0e0;
  margin-bottom: 8px;
}

.fov-result {
  margin-top: 8px;
}
.fov-result-text {
  padding: 8px 10px;
  border-radius: 4px;
  font-size: 12px;
  background: rgba(255, 100, 100, 0.1);
  color: #ff6464;
  border: 1px solid rgba(255, 100, 100, 0.2);
}
.fov-result-text.success {
  background: rgba(100, 200, 100, 0.1);
  color: #6ccc6c;
  border-color: rgba(100, 200, 100, 0.2);
}

/* 校准模式遮罩 */
.calibrate-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  z-index: 40;
  cursor: crosshair;
  background: rgba(0, 0, 0, 0.3);
}

.calibrate-crosshair {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  pointer-events: none;
}

.calibrate-target-hint {
  position: fixed;
  top: 20px;
  left: 50%;
  transform: translateX(-50%);
  background: rgba(255, 180, 50, 0.9);
  color: #000;
  padding: 8px 20px;
  border-radius: 6px;
  font-size: 14px;
  font-weight: 600;
  z-index: 100;
  white-space: nowrap;
}
</style>
