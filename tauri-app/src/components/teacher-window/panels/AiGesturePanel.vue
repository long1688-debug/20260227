<template>
  <div class="ai-gesture-panel">
    <div class="panel-header">
      <div class="switch-group">
        <span class="switch-label">AI手势场景切换</span>
        <el-switch
          v-model="isEnabled"
          active-text="开启"
          inactive-text="关闭"
          @change="handleEnableChange"
        />
      </div>
      <div
        v-if="isEnabled"
        class="status-badge"
        :class="{ active: isDetecting }"
      >
        {{ isDetecting ? '检测中' : '等待手势' }}
      </div>
    </div>

    <div class="camera-select">
      <label class="section-label">手势识别摄像头</label>
      <el-select
        v-model="selectedCameraId"
        placeholder="选择摄像头"
        size="small"
        :disabled="!isEnabled"
        class="camera-select-el"
      >
        <el-option
          v-for="cam in cameraSources"
          :key="cam.id"
          :label="cam.name"
          :value="cam.id"
        />
      </el-select>
    </div>

    <div
      v-if="selectedCameraId && isEnabled"
      class="camera-preview"
    >
      <video
        ref="previewVideoRef"
        autoplay
        muted
        playsinline
        class="preview-video"
      />
      <canvas
        ref="overlayCanvasRef"
        class="overlay-canvas"
      />
      <div
        v-if="lastGesture"
        class="gesture-overlay"
      >
        <span class="gesture-name">{{ lastGesture.name }}</span>
        <span class="gesture-confidence">{{ (lastGesture.confidence * 100).toFixed(0) }}%</span>
      </div>
      <div
        v-if="!handDetectorAvailable && isEnabled"
        class="warn-overlay"
      >
        MediaPipe Hands模型加载中...
      </div>
    </div>

    <div class="gesture-config">
      <label class="section-label">手势-场景映射</label>

      <div class="gesture-list">
        <div
          v-for="gesture in gestureList"
          :key="gesture.id"
          class="gesture-item"
          :class="{ triggered: lastGesture?.id === gesture.id }"
        >
          <div class="gesture-info">
            <span class="gesture-icon">{{ gesture.icon }}</span>
            <div class="gesture-detail">
              <span class="gesture-name">{{ gesture.name }}</span>
              <span class="gesture-desc">{{ gesture.desc }}</span>
            </div>
          </div>

          <el-select
            v-if="gesture.hasSceneSelect"
            v-model="gesture.sceneId"
            placeholder="选择场景"
            size="small"
            :disabled="!isEnabled"
            class="scene-select"
            clearable
          >
            <el-option
              v-for="scene in scenes"
              :key="scene.id"
              :label="scene.name"
              :value="scene.id"
            />
          </el-select>
          <span
            v-if="gesture.type === 'zoom'"
            class="zoom-badge"
          >摄像头变倍</span>
        </div>
      </div>
    </div>

    <div
      v-if="isEnabled"
      class="params-section"
    >
      <div class="param-row">
        <label>检测间隔</label>
        <el-slider
          v-model="detectIntervalMs"
          :min="100"
          :max="500"
          :step="50"
        />
        <span class="param-value">{{ detectIntervalMs }}ms</span>
      </div>
      <div class="param-row">
        <label>手掌移动灵敏度</label>
        <el-slider
          v-model="handMoveSensitivity"
          :min="0.02"
          :max="0.15"
          :step="0.01"
        />
        <span class="param-value">{{ handMoveSensitivity.toFixed(2) }}</span>
      </div>
      <div class="param-row">
        <label>双指缩放灵敏度</label>
        <el-slider
          v-model="pinchSensitivity"
          :min="0.02"
          :max="0.1"
          :step="0.01"
        />
        <span class="param-value">{{ pinchSensitivity.toFixed(2) }}</span>
      </div>
      <div class="param-row">
        <label>手势冷却</label>
        <el-slider
          v-model="gestureCooldown"
          :min="500"
          :max="5000"
          :step="100"
        />
        <span class="param-value">{{ (gestureCooldown / 1000).toFixed(1) }}s</span>
      </div>
    </div>

    <div class="auto-record-section">
      <div class="auto-record-header">
        <div class="switch-group">
          <span class="switch-label">AI手势感知自动录制</span>
          <el-switch
            v-model="autoRecordEnabled"
            active-text="开启"
            inactive-text="关闭"
            :disabled="!isEnabled"
          />
        </div>
        <div
          v-if="autoRecordEnabled"
          class="status-badge"
          :class="{ active: autoRecordState !== 'idle' }"
        >
          {{ autoRecordStateLabel }}
        </div>
      </div>

      <!-- 当前录制归属：明确告诉用户这段录制由谁发起、谁负责暂停/停止 -->
      <div
        v-if="autoRecordEnabled && currentRecordingSource"
        class="record-source-tip"
      >
        <span class="source-label">当前录制控制权：</span>
        <span
          class="source-value"
          :class="currentRecordingSource"
        >{{ recordSourceLabel }}</span>
        <span
          v-if="currentRecordingSource !== 'gesture'"
          class="source-note"
        >（非手势发起，手势不会自动暂停或停止）</span>
      </div>

      <div
        v-if="autoRecordEnabled"
        class="params-section auto-record-params"
      >
        <div class="param-row">
          <label>离开后暂停</label>
          <el-slider
            v-model="handAwayPauseDelay"
            :min="1000"
            :max="10000"
            :step="500"
          />
          <span class="param-value">{{ (handAwayPauseDelay / 1000).toFixed(1) }}s</span>
        </div>
        <div class="param-row">
          <label>无动作自动停止</label>
          <el-slider
            v-model="noActionStopDelay"
            :min="10000"
            :max="300000"
            :step="5000"
          />
          <span class="param-value">{{ (noActionStopDelay / 1000).toFixed(0) }}s</span>
        </div>
        <div class="tip-item">
          <span class="tip-num">!</span>
          <span class="tip-text">手部出现自动开始录制；离开一段时间自动暂停；再次出现自动恢复；长时间无动作则自动停止并保存文件</span>
        </div>
      </div>
    </div>

    <div class="tips-section">
      <div class="section-label">
        使用说明
      </div>
      <div class="tip-item">
        <span class="tip-num">1</span>
        <span class="tip-text">选择用于手势识别的摄像头</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">2</span>
        <span class="tip-text">手掌向左移动 → 切换到下一个场景布局（循环）</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">3</span>
        <span class="tip-text">手掌向右移动 → 切换到上一个场景布局（循环）</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">4</span>
        <span class="tip-text">双指张开 → 放大摄像头画面；双指合拢 → 缩小画面</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">5</span>
        <span class="tip-text">使用MediaPipe Hands进行高精度手部关键点检测</span>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { useSourceStore } from '@/stores'
import { useLayoutStates } from '@/composables/useLayoutStates'
import { ElMessage } from 'element-plus'

// 面板是否处于可见标签页。
// 组件改为常驻挂载（避免切标签页时卸载导致自动录制中断），
// 因此需要据此决定是否占用摄像头；但已开启的自动录制不受切换影响。
const props = defineProps({
  active: {
    type: Boolean,
    default: true
  }
})

const sourceStore = useSourceStore()
const { scenes, switchScene, currentSceneId } = useLayoutStates()

const isEnabled = ref(false)
const isDetecting = ref(false)
const selectedCameraId = ref('')
const detectIntervalMs = ref(200)
const handMoveSensitivity = ref(0.06)
const pinchSensitivity = ref(0.04)
const gestureCooldown = ref(1500)
const lastGesture = ref(null)
const handDetectorAvailable = ref(false)

// ===== AI 手势感知自动录制 =====
const autoRecordEnabled = ref(false)
// 手部离开画面多久后自动暂停（毫秒）
const handAwayPauseDelay = ref(3000)
// 长时间无有效动作后自动停止并保存（毫秒）
const noActionStopDelay = ref(60000)
// 自动录制状态：idle 未录制 / recording 录制中 / paused 已暂停
const autoRecordState = ref('idle')
let lastHandPresentAt = 0
// 最近一次检测到的手部状态（供定时器兜底使用，避免定时器把「手部仍在」误判为离开）
let lastHandPresent = false
// 外部（手动）停止录制后置位，需等手部离开画面再出现才允许重新自动开始
let waitingHandRelease = false
// 当前录制是否由手势自动发起并持有控制权；
// 手动/语音接管后置为 false，手势就不再自动暂停或恢复
let ownsRecording = false
// 当前录制归属（manual / voice / gesture），用于界面提示
const currentRecordingSource = ref('')

// 自动录制状态文案
const autoRecordStateLabel = computed(() => {
  switch (autoRecordState.value) {
    case 'recording': return '自动录制中'
    case 'paused': return '已自动暂停'
    default: return '等待手部出现'
  }
})

// 录制归属文案
const recordSourceLabel = computed(() => {
  switch (currentRecordingSource.value) {
    case 'gesture': return 'AI手势自动'
    case 'voice': return '语音控制'
    case 'manual': return '手动操作'
    default: return ''
  }
})

const previewVideoRef = ref(null)
const overlayCanvasRef = ref(null)

const gestureList = ref([
  { id: 'palm_move_left', name: '手掌左移', icon: '⬅️', desc: '手掌向左移动，切换到下一个场景（循环）', type: 'scene' },
  { id: 'palm_move_right', name: '手掌右移', icon: '➡️', desc: '手掌向右移动，切换到上一个场景（循环）', type: 'scene' },
  { id: 'pinch_zoom_in', name: '双指张开', icon: '🤏', desc: '双指张开，放大摄像头画面', type: 'zoom' },
  { id: 'pinch_zoom_out', name: '双指合拢', icon: '🤏', desc: '双指合拢，缩小摄像头画面', type: 'zoom' }
])

const cameraSources = computed(() => {
  const sources = sourceStore.cameraSources

  console.log('[AiGesture] cameraSources raw:', sources.map(s => ({ id: s.id, name: s.name, type: s.type })))

  // 去重：根据名称去重，保留第一个
  const seen = new Set()
  return sources.filter(s => {
    if (seen.has(s.name)) {
      return false
    }
    seen.add(s.name)
    return true
  })
})

// 获取选中摄像头的显示名称
const selectedCameraName = computed(() => {
  if (!selectedCameraId.value) {return ''}
  const cam = cameraSources.value.find(c => c.id === selectedCameraId.value)
  return cam ? cam.name : selectedCameraId.value
})

let detectTimer = null
let userStream = null
let handsInstance = null
const cameraUtils = null
const drawingUtils = null
let isMediaPipeLoading = false
let mediaPipeLoadPromise = null
let currentOverlayCanvas = null // 存储当前使用的叠加canvas
let autoRecordTimer = null
// 派发录制命令后的宽限期：真实录制状态由异步流程更新，宽限期内以本地推测状态为准
let commandGraceUntil = 0
let assumedRecording = false
let assumedPaused = false
// 当前正在派发的命令（事件是同步广播的，用于区分「自己发出的命令」与「用户手动操作」）
let pendingCommand = ''
// 自动开始录制连续失败次数，超过上限后要求手部重新入场，避免无限重试
let startFailCount = 0
const START_FAIL_LIMIT = 3
// 自动发出的「开始录制」尚未落地时的等待窗口：录制器启动较慢，
// 在窗口内真实录制一旦就绪，即使状态机已回退也应接管回来
let awaitingStartUntil = 0
const START_ADOPT_WINDOW = 8000

const gestureState = {
  lastTriggerTime: 0,
  handHistory: [],
  lastHandX: null,
  pinchDistanceHistory: [],
  currentZoomLevel: 1.0
}

// ===== 手势感知自动录制：状态机 =====

/**
 * 发送全局录制事件（复用语音控制录制的事件协议）
 * 暂停/恢复共用一个「切换」事件，因此这里先按真实状态做校正，避免反向操作
 * @param {'start'|'pause'|'resume'|'stop'} action
 * @returns {boolean} 是否真正派发了事件（未派发时调用方不应推进状态机）
 */
const emitRecordCommand = (action) => {
  const actual = window.__canvasRecordingState || {}
  // 命令发出后真实状态可能还没刷新，此时用本地推测状态参与判断
  const inGrace = Date.now() < commandGraceUntil
  const recording = inGrace ? assumedRecording : !!actual.recording
  const paused = inGrace ? assumedPaused : !!actual.paused

  // 归属保护：非手势持有的录制，只允许发起 start（且当前无录制），
  // 暂停/恢复/停止一律不干预，避免推翻用户手动或语音的操作
  if (action !== 'start' && !ownsRecording) { return false }

  if (action === 'start' && recording) { return false }
  if (action === 'pause' && (!recording || paused)) { return false }
  if (action === 'resume' && (!recording || !paused)) { return false }
  if (action === 'stop' && !recording) { return false }

  const eventName = {
    start: 'voice-start-recording',
    pause: 'voice-pause-recording',
    resume: 'voice-pause-recording',
    stop: 'voice-stop-recording'
  }[action]
  if (!eventName) { return false }

  // 记录推测状态并开启宽限期，避免录制器异步启动期间状态机回退
  if (action === 'start') {
    assumedRecording = true
    assumedPaused = false
    // 录制器真正就绪可能晚于宽限期，留一个接管窗口，避免真实录制被当成「手动录制」丢弃
    awaitingStartUntil = Date.now() + START_ADOPT_WINDOW
  } else if (action === 'pause') {
    assumedPaused = true
  } else if (action === 'resume') {
    assumedPaused = false
  } else if (action === 'stop') {
    assumedRecording = false
    assumedPaused = false
    awaitingStartUntil = 0
  }
  // 开始录制要等采集流/编码器就绪，耗时明显长于暂停/恢复，宽限期给得更宽
  commandGraceUntil = Date.now() + (action === 'start' ? 5000 : 1500)

  // 标记本次命令来源，事件监听里据此区分「自己发出的」与「用户手动操作」
  pendingCommand = action
  try {
    window.dispatchEvent(new CustomEvent(eventName, { detail: { source: 'ai-gesture' } }))
  } finally {
    pendingCommand = ''
  }
  return true
}

/**
 * 根据手部是否出现在画面中推进自动录制状态机
 * 规则：
 *  - 手部出现 → 未录制则开始录制；已暂停则恢复录制
 *  - 手部离开超过 handAwayPauseDelay → 暂停录制
 *  - 手部持续离开超过 noActionStopDelay → 停止录制并保存文件
 */
const updateAutoRecordState = (hasHand) => {
  if (!autoRecordEnabled.value) { return }

  lastHandPresent = hasHand
  const now = Date.now()

  // 兜底校正：宽限期外若真实录制已不存在（例如启动失败或被外部停止），
  // 把状态机拉回 idle；连续失败达到上限后才要求手部重新入场，避免无限重试
  if (now >= commandGraceUntil && autoRecordState.value !== 'idle') {
    const actual = window.__canvasRecordingState || {}
    if (!actual.recording) {
      const wasRecording = autoRecordState.value === 'recording'
      autoRecordState.value = 'idle'
      ownsRecording = false
      assumedRecording = false
      assumedPaused = false

      // 仍在接管窗口内：录制器可能只是启动得慢，先回 idle 等待真实状态事件接管，
      // 期间不重复派发开始命令，也不计失败
      if (now < awaitingStartUntil) {
        commandGraceUntil = 0
        lastHandPresentAt = hasHand ? now : 0
        return
      }

      awaitingStartUntil = 0
      // 校正后进入冷却，避免检测回调与定时器把同一次失败重复计数
      commandGraceUntil = now + 2000
      if (wasRecording) { startFailCount++ }
      if (startFailCount >= START_FAIL_LIMIT) {
        waitingHandRelease = true
        startFailCount = 0
        ElMessage.warning('自动录制连续启动失败，请检查录制权限后重新放置手部')
      }
      lastHandPresentAt = hasHand ? now : 0
      return
    }
  }

  if (hasHand) {
    // 手动停止后仍停留在画面中时，不自动重新开始，等手离开后再触发
    if (waitingHandRelease) {
      lastHandPresentAt = now
      return
    }

    lastHandPresentAt = now

    if (autoRecordState.value === 'idle') {
      // 已有录制在进行且归属不是手势（手动/语音发起）：不去抢占
      const actual = window.__canvasRecordingState || {}
      if (actual.recording && actual.source !== 'gesture') { return }
      // 上一条「开始录制」还在落地中（录制器启动较慢）：不重复派发，等真实状态事件接管
      if (now < awaitingStartUntil) { return }
      // 接管窗口已过期说明启动没落地，计入一次失败，避免无限重试
      if (awaitingStartUntil) {
        awaitingStartUntil = 0
        startFailCount++
        if (startFailCount >= START_FAIL_LIMIT) {
          startFailCount = 0
          waitingHandRelease = true
          ElMessage.warning('自动录制连续启动失败，请检查录制权限后重新放置手部')
          return
        }
      }
      // 录制已由用户手动开启时不再接管，避免把手动录制纳入自动暂停逻辑
      if (!emitRecordCommand('start')) { return }
      ownsRecording = true
      autoRecordState.value = 'recording'
      ElMessage.success('检测到手部，自动开始录制')
    } else if (autoRecordState.value === 'paused') {
      // 暂停期间若被手动/语音接管，手势不再自动恢复
      if (!ownsRecording) { return }
      if (!emitRecordCommand('resume')) { return }
      autoRecordState.value = 'recording'
      ElMessage.success('手部回到画面，自动恢复录制')
    }
    return
  }

  // 手部离开画面 → 解除等待，下次出现即可自动开始
  if (waitingHandRelease) {
    waitingHandRelease = false
  }

  if (!lastHandPresentAt) { return }
  const awayDuration = now - lastHandPresentAt

  // 只处理自己持有的录制，被手动/语音接管后不再干预
  if (!ownsRecording) { return }

  if (autoRecordState.value === 'recording' && awayDuration >= handAwayPauseDelay.value) {
    if (!emitRecordCommand('pause')) { return }
    autoRecordState.value = 'paused'
    ElMessage.info('手部离开画面，已自动暂停录制')
    return
  }

  if (autoRecordState.value === 'paused' && awayDuration >= noActionStopDelay.value) {
    // 先归位再发停止命令：停止会同步广播状态，
    // 此时状态已是 idle，不会被误判为「用户手动停止」而要求手部重新入场；
    // ownsRecording 需保留到命令派发之后再清，否则会被归属守卫拦下
    autoRecordState.value = 'idle'
    lastHandPresentAt = 0
    lastHandPresent = false
    emitRecordCommand('stop')
    ownsRecording = false
    ElMessage.info('长时间无有效动作，已自动停止录制并保存')
  }
}

/**
 * 启动自动录制检查定时器
 * 摄像头可能长时间没有任何回调（例如画面静止），这里做兜底检查
 */
const startAutoRecordTimer = () => {
  if (autoRecordTimer) { return }
  autoRecordTimer = setInterval(() => {
    if (!autoRecordEnabled.value) { return }
    // 摄像头回调可能长时间不触发（例如画面完全静止），
    // 这里用最近一次的手部状态兜底推进「暂停 → 停止」，避免把仍在画面中的手误判为离开
    updateAutoRecordState(lastHandPresent)
  }, 1000)
}

const stopAutoRecordTimer = () => {
  if (autoRecordTimer) {
    clearInterval(autoRecordTimer)
    autoRecordTimer = null
  }
}

/**
 * 关闭自动录制并复位状态（若正在录制则由调用方决定是否停止）
 */
const resetAutoRecordState = (stopRecording = true) => {
  if (autoRecordState.value !== 'idle' && stopRecording) {
    emitRecordCommand('stop')
  }
  autoRecordState.value = 'idle'
  ownsRecording = false
  lastHandPresentAt = 0
  lastHandPresent = false
  waitingHandRelease = false
  startFailCount = 0
  awaitingStartUntil = 0
  stopAutoRecordTimer()
}

/**
 * 同步真实录制状态：手动/语音/手势三种方式的归属在这里统一裁决
 */
const handleCanvasRecordingState = (event) => {
  const { recording, paused, source = '' } = event.detail || {}
  currentRecordingSource.value = source
  if (!autoRecordEnabled.value) { return }

  // 真实状态已刷新，同步本地推测状态并结束宽限期
  assumedRecording = !!recording
  assumedPaused = !!paused
  commandGraceUntil = 0

  if (!recording) {
    ownsRecording = false
    // 录制已停止：只有「用户手动/语音停止」才需要等手部重新入场，
    // 自动停止（长时间无动作）不应触发等待
    if (autoRecordState.value !== 'idle' && pendingCommand !== 'stop') {
      waitingHandRelease = true
    }
    autoRecordState.value = 'idle'
    lastHandPresentAt = 0
    lastHandPresent = false
    return
  }

  // 自动发出的开始命令尚未落地（录制器启动慢）时，真实录制一旦就绪就接管回来
  if (autoRecordState.value === 'idle' && Date.now() < awaitingStartUntil) {
    awaitingStartUntil = 0
    startFailCount = 0
    ownsRecording = true
    autoRecordState.value = paused ? 'paused' : 'recording'
    return
  }

  // 归属不是手势：说明录制由手动或语音发起，手势彻底退出管理，
  // 否则用户手动暂停会被下一个检测周期立刻恢复
  if (source && source !== 'gesture') {
    ownsRecording = false
    autoRecordState.value = 'idle'
    lastHandPresentAt = 0
    return
  }

  // 手动开启的录制不接管，保持 idle，避免手势把用户主动开始的录制自动暂停
  if (autoRecordState.value === 'idle') { return }

  // 已在自动录制管理中，跟随真实的暂停/恢复状态
  ownsRecording = true
  startFailCount = 0
  autoRecordState.value = paused ? 'paused' : 'recording'
}

watch(autoRecordEnabled, (enabled) => {
  // 手势识别未开启时自动录制无从触发，直接复位
  if (enabled && isEnabled.value) {
    startAutoRecordTimer()
  } else {
    resetAutoRecordState(true)
  }
}, { immediate: true })

const loadMediaPipeScripts = async () => {
  // 防止重复加载
  if (isMediaPipeLoading) {
    return mediaPipeLoadPromise
  }

  if (window.Hands && handDetectorAvailable.value) {
    return Promise.resolve()
  }

  isMediaPipeLoading = true
  mediaPipeLoadPromise = (async () => {
    // 使用本地文件加载 MediaPipe（离线环境）
    const scripts = [
      { src: '/mediapipe/hands/hands.js', global: 'Hands' },
      { src: '/mediapipe/camera_utils/camera_utils.js', global: 'Camera' },
      { src: '/mediapipe/drawing_utils/drawing_utils.js', global: 'drawConnectors' }
    ]

    for (const script of scripts) {
      if (window[script.global]) {
        console.log(`[AiGesture] ${script.global} 已加载`)
        continue
      }

      await new Promise((resolve, reject) => {
        const s = document.createElement('script')
        s.src = script.src
        s.onload = () => {
          console.log(`[AiGesture] ✅ ${script.src} 加载成功`)
          resolve()
        }
        s.onerror = () => reject(new Error(`Failed to load ${script.src}`))
        document.head.appendChild(s)
      })
    }

    // 创建Hands实例，使用本地路径加载 WASM 模型
    try {
      handsInstance = new window.Hands({
        locateFile: (file) => {
          console.log('[AiGesture] locateFile:', file)
          // 所有 MediaPipe 资源都从 /mediapipe/hands/ 加载
          // Vite 中间件会将 /mediapipe/hands/ 映射到 node_modules/@mediapipe/hands/
          return `/mediapipe/hands/${file.split('/').pop()}`
        }
      })

      handsInstance.setOptions({
        maxNumHands: 2,
        modelComplexity: 1,
        minDetectionConfidence: 0.5,
        minTrackingConfidence: 0.5
      })

      handsInstance.onResults(onHandResults)
      handDetectorAvailable.value = true
      console.log('[AiGesture] MediaPipe Hands 初始化成功')
    } catch (err) {
      console.error('[AiGesture] MediaPipe Hands 初始化失败:', err)
      throw err
    }
  })()

  try {
    await mediaPipeLoadPromise
  } finally {
    isMediaPipeLoading = false
  }
}

const onHandResults = (results) => {
  console.log('[AiGesture] onHandResults called:', {
    hasMultiHandLandmarks: !!results.multiHandLandmarks,
    handCount: results.multiHandLandmarks?.length || 0
  })

  // 先推进自动录制状态机（不依赖叠加层是否可用）
  updateAutoRecordState(!!(results.multiHandLandmarks && results.multiHandLandmarks.length > 0))

  const canvas = currentOverlayCanvas
  if (!canvas) {
    console.warn('[AiGesture] overlayCanvas is null')
    return
  }

  // 使用预览视频的尺寸设置 canvas
  const video = previewVideoRef.value
  if (!video || video.readyState < 2) {
    console.warn('[AiGesture] preview video not ready:', video?.readyState)
    return
  }

  canvas.width = video.videoWidth || 640
  canvas.height = video.videoHeight || 480
  canvas.style.width = '100%'
  canvas.style.height = '100%'

  const ctx = canvas.getContext('2d')
  ctx.clearRect(0, 0, canvas.width, canvas.height)

  // 检测状态提示
  if (!results.multiHandLandmarks || results.multiHandLandmarks.length === 0) {
    console.log('[AiGesture] No hands detected')
    // 未检测到手部 - 显示提示
    ctx.fillStyle = 'rgba(255, 255, 255, 0.15)'
    ctx.fillRect(0, 0, canvas.width, canvas.height)

    ctx.fillStyle = 'rgba(255, 255, 255, 0.8)'
    ctx.font = 'bold 20px sans-serif'
    ctx.textAlign = 'center'
    ctx.fillText('️ 请将手放在摄像头前', canvas.width / 2, canvas.height / 2 - 10)
    ctx.font = '14px sans-serif'
    ctx.fillStyle = 'rgba(255, 255, 255, 0.6)'
    ctx.fillText('检测到手掌后可进行场景切换', canvas.width / 2, canvas.height / 2 + 20)
    ctx.fillText('双指捏合可控制画面缩放', canvas.width / 2, canvas.height / 2 + 45)
    ctx.textAlign = 'left'
    return
  }

  console.log('[AiGesture] Hand detected! Landmarks count:', results.multiHandLandmarks[0].length)

  const landmarks = results.multiHandLandmarks[0]

  // 绘制手部骨架
  if (window.drawConnectors) {
    window.drawConnectors(ctx, landmarks, window.HAND_CONNECTIONS, {
      color: '#00FF00',
      lineWidth: 3
    })
  }

  // 绘制关键点
  landmarks.forEach((landmark, index) => {
    const x = landmark.x * canvas.width
    const y = landmark.y * canvas.height

    // 手腕点 - 红色大圆
    if (index === 0) {
      ctx.beginPath()
      ctx.arc(x, y, 10, 0, 2 * Math.PI)
      ctx.fillStyle = '#FF0000'
      ctx.fill()
      ctx.strokeStyle = '#FFFFFF'
      ctx.lineWidth = 2
      ctx.stroke()

      // 手腕标签
      ctx.fillStyle = '#FF0000'
      ctx.font = 'bold 12px sans-serif'
      ctx.fillText('🖐️ 手掌', x + 15, y - 5)
    }
    // 食指指尖 - 蓝色
    else if (index === 8) {
      ctx.beginPath()
      ctx.arc(x, y, 8, 0, 2 * Math.PI)
      ctx.fillStyle = '#0080FF'
      ctx.fill()
      ctx.strokeStyle = '#FFFFFF'
      ctx.lineWidth = 2
      ctx.stroke()

      ctx.fillStyle = '#0080FF'
      ctx.font = 'bold 11px sans-serif'
      ctx.fillText('食指', x + 12, y - 5)
    }
    // 拇指指尖 - 橙色
    else if (index === 4) {
      ctx.beginPath()
      ctx.arc(x, y, 8, 0, 2 * Math.PI)
      ctx.fillStyle = '#FF8000'
      ctx.fill()
      ctx.strokeStyle = '#FFFFFF'
      ctx.lineWidth = 2
      ctx.stroke()

      ctx.fillStyle = '#FF8000'
      ctx.font = 'bold 11px sans-serif'
      ctx.fillText('拇指', x + 12, y - 5)
    }
    // 其他关键点 - 小绿点
    else {
      ctx.beginPath()
      ctx.arc(x, y, 4, 0, 2 * Math.PI)
      ctx.fillStyle = 'rgba(0, 255, 0, 0.6)'
      ctx.fill()
    }
  })

  const wrist = landmarks[0]
  const indexTip = landmarks[8]
  const thumbTip = landmarks[4]

  // 绘制手掌移动方向指示
  if (gestureState.lastHandX !== null) {
    const deltaX = wrist.x - gestureState.lastHandX
    const wristX = wrist.x * canvas.width
    const wristY = wrist.y * canvas.height

    if (Math.abs(deltaX) > 0.01) {
      // 绘制移动方向箭头
      ctx.strokeStyle = deltaX > 0 ? '#00FF00' : '#FF0000'
      ctx.lineWidth = 3
      ctx.beginPath()
      ctx.moveTo(wristX - 30, wristY)
      ctx.lineTo(wristX + 30, wristY)
      ctx.stroke()

      // 箭头
      const arrowDir = deltaX > 0 ? 1 : -1
      ctx.beginPath()
      ctx.moveTo(wristX + 30 * arrowDir, wristY)
      ctx.lineTo(wristX + 20 * arrowDir, wristY - 8)
      ctx.lineTo(wristX + 20 * arrowDir, wristY + 8)
      ctx.closePath()
      ctx.fillStyle = deltaX > 0 ? '#00FF00' : '#FF0000'
      ctx.fill()

      // 移动提示文字
      ctx.fillStyle = deltaX > 0 ? '#00FF00' : '#FF0000'
      ctx.font = 'bold 14px sans-serif'
      ctx.fillText(deltaX > 0 ? '⬅️ 左移' : '➡️ 右移', wristX + 35 * arrowDir, wristY + 5)
    }
  }

  // 绘制双指距离指示线
  const indexX = indexTip.x * canvas.width
  const indexY = indexTip.y * canvas.height
  const thumbX = thumbTip.x * canvas.width
  const thumbY = thumbTip.y * canvas.height

  // 连接线
  ctx.strokeStyle = '#FFFF00'
  ctx.lineWidth = 2
  ctx.setLineDash([5, 5])
  ctx.beginPath()
  ctx.moveTo(indexX, indexY)
  ctx.lineTo(thumbX, thumbY)
  ctx.stroke()
  ctx.setLineDash([])

  // 中点标签
  const midX = (indexX + thumbX) / 2
  const midY = (indexY + thumbY) / 2
  const pinchDist = Math.sqrt(
    Math.pow(indexTip.x - thumbTip.x, 2) + Math.pow(indexTip.y - thumbTip.y, 2)
  )

  ctx.fillStyle = '#FFFF00'
  ctx.font = 'bold 12px sans-serif'
  ctx.fillText(`🤏 ${pinchDist.toFixed(3)}`, midX + 10, midY - 10)

  // 左上角状态信息
  ctx.fillStyle = 'rgba(0, 0, 0, 0.7)'
  ctx.fillRect(5, 5, 200, 85)

  ctx.fillStyle = '#00FF00'
  ctx.font = 'bold 13px sans-serif'
  ctx.fillText('✅ 手部检测成功', 10, 22)

  ctx.fillStyle = '#FFFFFF'
  ctx.font = '12px sans-serif'
  ctx.fillText(`手掌位置: (${wrist.x.toFixed(2)}, ${wrist.y.toFixed(2)})`, 10, 42)
  ctx.fillText(`双指距离: ${pinchDist.toFixed(3)}`, 10, 60)
  ctx.fillText(`画面缩放: ${gestureState.currentZoomLevel.toFixed(2)}x`, 10, 78)

  // ===== 手势识别逻辑 =====

  // 1. 手掌移动检测
  if (gestureState.lastHandX !== null) {
    const deltaX = wrist.x - gestureState.lastHandX
    console.log('[AiGesture] 手掌移动 deltaX:', deltaX, 'sensitivity:', handMoveSensitivity.value)

    if (Math.abs(deltaX) > handMoveSensitivity.value) {
      const gestureId = deltaX > 0 ? 'palm_move_left' : 'palm_move_right'
      console.log('[AiGesture] 检测到手掌移动:', gestureId)
      triggerGesture(gestureId, Math.min(Math.abs(deltaX) / 0.1, 1.0))
    }
  }

  // 更新手掌位置历史
  gestureState.lastHandX = wrist.x

  // 2. 双指捏合检测
  gestureState.pinchDistanceHistory.push(pinchDist)
  if (gestureState.pinchDistanceHistory.length > 5) {
    gestureState.pinchDistanceHistory.shift()
  }

  if (gestureState.pinchDistanceHistory.length >= 3) {
    const recentDistances = gestureState.pinchDistanceHistory.slice(-3)
    const avgDistance = recentDistances.reduce((a, b) => a + b, 0) / recentDistances.length

    // 检测双指距离变化趋势
    if (gestureState.pinchDistanceHistory.length >= 5) {
      const oldDistances = gestureState.pinchDistanceHistory.slice(0, 2)
      const oldAvg = oldDistances.reduce((a, b) => a + b, 0) / oldDistances.length

      const changeRate = (avgDistance - oldAvg) / oldAvg

      console.log('[AiGesture] 双指距离变化:', { oldAvg, avgDistance, changeRate, sensitivity: pinchSensitivity.value })

      if (Math.abs(changeRate) > pinchSensitivity.value) {
        if (changeRate > 0) {
          // 双指张开 - 放大
          console.log('[AiGesture] 检测到双指张开')
          triggerGesture('pinch_zoom_in', Math.min(Math.abs(changeRate) / 0.1, 1.0))
        } else {
          // 双指合拢 - 缩小
          console.log('[AiGesture] 检测到双指合拢')
          triggerGesture('pinch_zoom_out', Math.min(Math.abs(changeRate) / 0.1, 1.0))
        }
      }
    }
  }
}

const triggerGesture = (gestureId, confidence) => {
  console.log('[AiGesture] triggerGesture called, gestureId:', gestureId, 'confidence:', confidence)
  const now = Date.now()
  if (now - gestureState.lastTriggerTime < gestureCooldown.value) {
    console.log('[AiGesture] 冷却中，跳过触发')
    return
  }

  gestureState.lastTriggerTime = now
  const gesture = gestureList.value.find(g => g.id === gestureId)
  if (!gesture) {
    console.warn('[AiGesture] 未找到手势配置:', gestureId)
    return
  }

  lastGesture.value = { id: gestureId, name: gesture.name, confidence }

  if (gestureId === 'palm_move_left' || gestureId === 'palm_move_right') {
    console.log('[AiGesture] 触发场景切换手势')
    handleSceneSwitch(gestureId)
  } else if (gestureId === 'pinch_zoom_in' || gestureId === 'pinch_zoom_out') {
    console.log('[AiGesture] 触发摄像头缩放手势')
    handleCameraZoom(gestureId)
  }

  window.dispatchEvent(new CustomEvent('ai-gesture-triggered', {
    detail: { gestureId, gestureName: gesture.name, confidence }
  }))

  ElMessage.success(`手势识别: ${gesture.name}`)
}

const handleSceneSwitch = (gestureId) => {
  console.log('[AiGesture] handleSceneSwitch called, gestureId:', gestureId)
  console.log('[AiGesture] scenes:', scenes)
  console.log('[AiGesture] currentSceneId:', currentSceneId.value)

  const sceneList = scenes
  if (!sceneList || sceneList.length === 0) {
    console.warn('[AiGesture] 场景列表为空')
    return
  }

  const currentIndex = sceneList.findIndex(s => s.id === currentSceneId.value)
  console.log('[AiGesture] currentIndex:', currentIndex)
  if (currentIndex === -1) {
    console.warn('[AiGesture] 当前场景未找到，currentSceneId:', currentSceneId.value)
    return
  }

  let targetIndex
  if (gestureId === 'palm_move_left') {
    targetIndex = (currentIndex + 1) % sceneList.length
  } else {
    targetIndex = (currentIndex - 1 + sceneList.length) % sceneList.length
  }

  const targetScene = sceneList[targetIndex]
  console.log('[AiGesture] 切换场景:', { from: sceneList[currentIndex].name, to: targetScene.name })

  // 只发送事件，由 TeacherWindow 的 handleSceneChange 处理完整切换逻辑
  window.dispatchEvent(new CustomEvent('ai-gesture-scene-switch', {
    detail: {
      gestureId,
      gestureName: gestureId === 'palm_move_left' ? '手掌左移' : '手掌右移',
      sceneId: targetScene.id,
      sceneName: targetScene.name,
      fromIndex: currentIndex,
      toIndex: targetIndex
    }
  }))

  ElMessage.success(`场景切换: ${targetScene.name}`)
}

const handleCameraZoom = (gestureId) => {
  if (gestureId === 'pinch_zoom_in') {
    gestureState.currentZoomLevel *= 1.1
  } else {
    gestureState.currentZoomLevel /= 1.1
  }
  gestureState.currentZoomLevel = Math.max(0.5, Math.min(5.0, gestureState.currentZoomLevel))
  applyCameraZoom(gestureState.currentZoomLevel)
}

const applyCameraZoom = (zoomLevel) => {
  const video = previewVideoRef.value
  if (!video) {return}

  video.style.transform = `scaleX(-1) scale(${zoomLevel})`
  video.style.transformOrigin = 'center center'

  const canvas = overlayCanvasRef.value
  if (canvas) {
    canvas.style.transform = `scaleX(-1) scale(${zoomLevel})`
    canvas.style.transformOrigin = 'center center'
  }

  window.dispatchEvent(new CustomEvent('ai-gesture-camera-zoom', {
    detail: { zoomLevel }
  }))
}

const getVideoElement = () => {
  console.log('[AiGesture] getVideoElement called, selectedCameraId:', selectedCameraId.value)

  // 优先使用面板内的预览视频
  console.log('[AiGesture] Checking previewVideoRef:', !!previewVideoRef.value, 'readyState:', previewVideoRef.value?.readyState, 'videoWidth:', previewVideoRef.value?.videoWidth)

  if (previewVideoRef.value && previewVideoRef.value.readyState >= 2 && previewVideoRef.value.videoWidth > 0) {
    return { video: previewVideoRef.value, canvas: overlayCanvasRef.value, isExternal: false }
  }

  // 如果预览视频不可用，再查找外部 video-grid 中的视频（仅用于检测，不用于绘制）
  if (selectedCameraId.value) {
    const grid = document.querySelector('.video-grid')
    console.log('[AiGesture] video-grid found:', !!grid)

    if (grid) {
      // 查找匹配的video-item（sourceId可能包含_canvas_后缀）
      const allItems = grid.querySelectorAll('.video-item')
      let matchedItem = null
      for (const item of allItems) {
        const itemSourceId = item.dataset?.sourceId || ''
        if (itemSourceId.startsWith(selectedCameraId.value)) {
          matchedItem = item
          console.log('[AiGesture] 找到匹配的video-item:', itemSourceId)
          break
        }
      }

      if (matchedItem) {
        const video = matchedItem.querySelector('video')
        console.log('[AiGesture] video element found:', !!video, 'readyState:', video?.readyState, 'videoWidth:', video?.videoWidth)

        if (video && video.readyState >= 2 && video.videoWidth > 0) {
          // 返回外部视频用于检测，但 canvas 仍使用预览区域的
          return { video, canvas: overlayCanvasRef.value, isExternal: true }
        }
      }
    }
  }

  console.log('[AiGesture] No video element found')
  return null
}

const performGestureDetection = async () => {
  console.log('[AiGesture] performGestureDetection called')
  const videoInfo = getVideoElement()
  if (!videoInfo) {
    console.log('[AiGesture] No video element found')
    return
  }

  const { video, canvas } = videoInfo
  console.log('[AiGesture] Video element found, readyState:', video.readyState, 'videoWidth:', video.videoWidth, 'videoHeight:', video.videoHeight)
  console.log('[AiGesture] Video paused:', video.paused, 'currentTime:', video.currentTime)
  console.log('[AiGesture] Video src:', video.src?.substring(0, 50))
  console.log('[AiGesture] Video currentSrc:', video.currentSrc?.substring(0, 50))
  console.log('[AiGesture] Canvas:', !!canvas)

  // 始终使用预览区域的 canvas 进行绘制
  // 这样确保手势检测提示始终显示在预览区域
  currentOverlayCanvas = overlayCanvasRef.value

  if (handsInstance && handDetectorAvailable.value) {
    try {
      console.log('[AiGesture] Sending frame to MediaPipe...')
      await handsInstance.send({ image: video })
      console.log('[AiGesture] Frame sent successfully')
    } catch (e) {
      console.error('[AiGesture] MediaPipe检测失败:', e)
      // 如果是WASM错误，尝试重新初始化
      if (e.message && e.message.includes('Aborted')) {
        console.warn('[AiGesture] WASM模块错误，尝试重新初始化...')
        handDetectorAvailable.value = false
        handsInstance = null
        try {
          await loadMediaPipeScripts()
        } catch (initErr) {
          console.error('[AiGesture] 重新初始化失败:', initErr)
        }
      }
    }
  } else {
    console.warn('[AiGesture] handsInstance or handDetectorAvailable not ready')
  }
}

const openLocalCamera = async () => {
  try {
    // 始终打开本地摄像头用于预览，不管视频是否已经在画布中
    // 这样可以确保手势检测的提示和骨架显示在预览区域
    if (userStream) {
      userStream.getTracks().forEach(t => t.stop())
      userStream = null
    }

    userStream = await navigator.mediaDevices.getUserMedia({
      video: { width: 640, height: 480 },
      audio: false
    })

    if (previewVideoRef.value) {
      previewVideoRef.value.srcObject = userStream
      // 等待视频准备好
      await new Promise((resolve) => {
        previewVideoRef.value.onloadedmetadata = () => {
          previewVideoRef.value.play()
          resolve()
        }
      })
      console.log('[AiGesture] 预览摄像头已打开')
    }
  } catch (err) {
    console.warn('[AiGesture] 无法打开本地摄像头预览:', err.message)
  }
}

const closeLocalCamera = () => {
  if (userStream) {
    userStream.getTracks().forEach(t => t.stop())
    userStream = null
  }
  if (previewVideoRef.value) {
    previewVideoRef.value.srcObject = null
  }
}

const handleEnableChange = async (val) => {
  if (val) {
    if (!selectedCameraId.value && cameraSources.value.length > 0) {
      selectedCameraId.value = cameraSources.value[0].id
    }
    await startGestureDetection()
  } else {
    stopGestureDetection()
  }
}

const startGestureDetection = async () => {
  console.log('[AiGesture] startGestureDetection called')
  try {
    if (!handDetectorAvailable.value) {
      console.log('[AiGesture] Loading MediaPipe scripts...')
      await loadMediaPipeScripts()
    }

    await nextTick()
    await openLocalCamera()

    gestureState.lastTriggerTime = 0
    gestureState.handHistory = []
    gestureState.lastHandX = null
    gestureState.pinchDistanceHistory = []
    gestureState.currentZoomLevel = 1.0

    isDetecting.value = true

    console.log('[AiGesture] Starting detection timer with interval:', detectIntervalMs.value)
    detectTimer = setInterval(async () => {
      console.log('[AiGesture] Timer tick')
      await performGestureDetection()
    }, detectIntervalMs.value)

    ElMessage.success('手势检测已启动')
  } catch (err) {
    console.error('[AiGesture] 启动失败:', err)
    ElMessage.error('启动手势检测失败: ' + err.message)
    isEnabled.value = false
    isDetecting.value = false
  }
}

const stopGestureDetection = () => {
  if (detectTimer) {
    clearInterval(detectTimer)
    detectTimer = null
  }
  // 停止检测时，自动录制也一并收尾，避免无人看管地持续录制
  resetAutoRecordState(true)
  closeLocalCamera()
  isDetecting.value = false
  lastGesture.value = null

  if (overlayCanvasRef.value) {
    const ctx = overlayCanvasRef.value.getContext('2d')
    ctx && ctx.clearRect(0, 0, overlayCanvasRef.value.width, overlayCanvasRef.value.height)
  }
}

/**
 * 仅停止检测定时器与摄像头，保留自动录制状态机。
 * 用于面板切到后台：用户看不到摄像头画面，但已开启的自动录制应继续，
 * 由兜底定时器依据最后一次手部状态推进「暂停 → 停止」。
 */
const stopDetectTimerAndCamera = () => {
  if (detectTimer) {
    clearInterval(detectTimer)
    detectTimer = null
  }
  closeLocalCamera()
  isDetecting.value = false

  if (overlayCanvasRef.value) {
    const ctx = overlayCanvasRef.value.getContext('2d')
    ctx && ctx.clearRect(0, 0, overlayCanvasRef.value.width, overlayCanvasRef.value.height)
  }
}

watch(selectedCameraId, async (newId, oldId) => {
  if (isEnabled.value && newId !== oldId) {
    stopGestureDetection()
    await nextTick()
    await startGestureDetection()
  }
})

watch(detectIntervalMs, () => {
  if (isDetecting.value) {
    clearInterval(detectTimer)
    detectTimer = setInterval(async () => {
      await performGestureDetection()
    }, detectIntervalMs.value)
  }
})

watch(isEnabled, (val) => {
  if (!val) {
    stopGestureDetection()
    // 手势识别关闭后自动录制也失效（关闭开关时 watch 会自动停止录制并复位）
    autoRecordEnabled.value = false
    return
  }
  // 手势识别重新开启：若自动录制仍处于开启状态，恢复兜底检查定时器
  if (autoRecordEnabled.value) {
    startAutoRecordTimer()
  }
})

// 当cameraSources加载完成后，验证selectedCameraId是否有效
watch(cameraSources, async (sources) => {
  if (selectedCameraId.value && sources.length > 0) {
    const isValid = sources.some(s => s.id === selectedCameraId.value)
    if (!isValid) {
      // 如果之前保存的ID无效，选择第一个可用的摄像头
      selectedCameraId.value = sources[0]?.id || ''
      console.log('[AiGesture] 修正selectedCameraId为:', selectedCameraId.value)
      // 等待DOM更新
      await nextTick()
    }
  }
}, { immediate: true })

// 监听场景切换事件，重新查找视频元素
const handleSceneSwitched = async () => {
  console.log('[AiGesture] 场景已切换，等待DOM更新')

  // 等待 DOM 完全更新后再重新查找视频元素
  await nextTick()
  await new Promise(resolve => setTimeout(resolve, 500))

  if (isDetecting.value) {
    console.log('[AiGesture] 重新执行手势检测以获取新视频元素')
    // 清除旧的 overlay canvas（如果有）
    document.querySelectorAll('.ai-gesture-overlay-canvas').forEach(canvas => {
      canvas.remove()
    })
    // 重新执行一次检测以建立新的连接
    await performGestureDetection()
  }
}

onMounted(() => {
  try {
    const saved = localStorage.getItem('ai-gesture-config')
    if (saved) {
      const config = JSON.parse(saved)
      isEnabled.value = config.isEnabled || false
      selectedCameraId.value = config.selectedCameraId || ''
      detectIntervalMs.value = config.detectIntervalMs || 200
      handMoveSensitivity.value = config.handMoveSensitivity || 0.06
      pinchSensitivity.value = config.pinchSensitivity || 0.04
      gestureCooldown.value = config.gestureCooldown || 1500
      autoRecordEnabled.value = config.autoRecordEnabled || false
      handAwayPauseDelay.value = config.handAwayPauseDelay || 3000
      noActionStopDelay.value = config.noActionStopDelay || 60000
    }
  } catch { }

  // 监听场景切换事件
  window.addEventListener('ai-gesture-scene-switched', handleSceneSwitched)
  // 监听真实录制状态，保持自动录制状态机同步
  window.addEventListener('canvas-recording-state', handleCanvasRecordingState)

  // 常驻挂载后，只有面板真正可见时才占用摄像头
  if (isEnabled.value && props.active) {
    startGestureDetection()
  }
})

// 面板可见性变化：可见时按需启动摄像头，隐藏时释放摄像头但保留自动录制状态机
watch(() => props.active, (visible) => {
  if (visible) {
    if (isEnabled.value && !isDetecting.value) {
      startGestureDetection()
    }
    return
  }
  // 隐藏面板时释放摄像头资源，但自动录制状态机继续工作（由兜底定时器推进）
  stopDetectTimerAndCamera()
  // 摄像头已关闭，之后不可能再检测到手部：
  // 把「最后一次检测到手」的时刻定格为现在，让状态机按离开规则推进暂停与自动停止，
  // 否则兜底定时器会沿用隐藏前的「手还在」而永不暂停
  if (autoRecordEnabled.value && autoRecordState.value === 'recording') {
    lastHandPresent = false
    lastHandPresentAt = Date.now()
  }
})

onUnmounted(() => {
  window.removeEventListener('canvas-recording-state', handleCanvasRecordingState)
  stopGestureDetection()
  localStorage.setItem('ai-gesture-config', JSON.stringify({
    isEnabled: isEnabled.value,
    selectedCameraId: selectedCameraId.value,
    detectIntervalMs: detectIntervalMs.value,
    handMoveSensitivity: handMoveSensitivity.value,
    pinchSensitivity: pinchSensitivity.value,
    gestureCooldown: gestureCooldown.value,
    autoRecordEnabled: autoRecordEnabled.value,
    handAwayPauseDelay: handAwayPauseDelay.value,
    noActionStopDelay: noActionStopDelay.value
  }))
})
</script>

<style lang="scss" scoped>
$bg-panel: var(--oem-panel-bg, #0A0F18);
$bg-row: var(--oem-panel-bg-2, #0E1522);
$bg-row-hover: var(--oem-hover, #16202E);
$text-primary: var(--oem-text, #D6DFE9);
$text-secondary: var(--oem-text-dim, #7D8DA1);
$text-hint: var(--oem-text-dim, #7D8DA1);
$accent: var(--oem-primary, #3B82F6);
$accent-light: #60A5FA;
$success: #10B981;
$danger: #EF4444;
$divider: var(--oem-border, #1B2432);

.ai-gesture-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 12px;
  gap: 12px;
  overflow: hidden;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-bottom: 12px;
  border-bottom: 1px solid $divider;

  .switch-group {
    display: flex;
    align-items: center;
    gap: 12px;

    .switch-label {
      font-size: 13px;
      font-weight: 500;
      color: $text-primary;
    }
  }

  .status-badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    background: rgba($text-hint, 0.15);
    color: $text-hint;

    &.active {
      background: rgba($success, 0.15);
      color: $success;
    }
  }
}

.section-label {
  font-size: 12px;
  color: $text-secondary;
  font-weight: 500;
  margin-bottom: 8px;
  display: block;
}

.record-source-tip {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 6px;
  padding: 6px 10px;
  border-radius: 6px;
  background: rgba($accent, 0.08);
  border: 1px solid rgba($accent, 0.2);
  font-size: 11px;
  line-height: 1.5;

  .source-label {
    color: $text-secondary;
  }

  .source-value {
    font-weight: 600;

    &.gesture { color: $success; }
    &.voice { color: $accent-light; }
    &.manual { color: #F59E0B; }
  }

  .source-note {
    color: $text-hint;
  }
}

.camera-select {
  .camera-select-el {
    width: 100%;
  }
}

.camera-preview {
  position: relative;
  width: 100%;
  aspect-ratio: 16 / 9;
  background: #000;
  border-radius: 6px;
  overflow: hidden;

  .preview-video {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transform: scaleX(-1);
    transition: transform 0.2s ease;
  }

  .overlay-canvas {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    transform: scaleX(-1);
    transition: transform 0.2s ease;
  }

  .gesture-overlay {
    position: absolute;
    bottom: 8px;
    left: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 12px;
    background: rgba(0, 0, 0, 0.6);
    border-radius: 4px;

    .gesture-name {
      font-size: 12px;
      color: #fff;
    }

    .gesture-confidence {
      font-size: 10px;
      color: $accent-light;
    }
  }

  .warn-overlay {
    position: absolute;
    top: 8px;
    left: 8px;
    right: 8px;
    padding: 4px 8px;
    background: rgba($danger, 0.8);
    border-radius: 4px;
    font-size: 10px;
    color: #fff;
    text-align: center;
  }
}

.gesture-config {
  .gesture-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .gesture-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 12px;
    background: $bg-row;
    border-radius: 6px;
    border: 1.5px solid transparent;
    transition: all 0.15s ease;

    &:hover {
      background: $bg-row-hover;
    }

    &.triggered {
      border-color: $accent;
      background: rgba($accent, 0.08);
    }

    .gesture-info {
      display: flex;
      align-items: center;
      gap: 8px;
      flex: 1;
      min-width: 0;

      .gesture-icon {
        font-size: 16px;
        flex-shrink: 0;
      }

      .gesture-detail {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;

        .gesture-name {
          font-size: 12px;
          color: $text-primary;
        }

        .gesture-desc {
          font-size: 10px;
          color: $text-hint;
          white-space: nowrap;
          overflow: hidden;
          text-overflow: ellipsis;
        }
      }
    }

    .scene-select {
      width: 120px;
      flex-shrink: 0;
    }

    .zoom-badge {
      font-size: 11px;
      padding: 2px 10px;
      border-radius: 10px;
      background: rgba($accent, 0.15);
      color: $accent-light;
      flex-shrink: 0;
    }
  }
}

.params-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .param-row {
    display: flex;
    align-items: center;
    gap: 12px;

    label {
      font-size: 11px;
      color: $text-secondary;
      min-width: 90px;
      flex-shrink: 0;
    }

    .el-slider {
      flex: 1;
      min-width: 0;
    }

    .param-value {
      font-size: 11px;
      color: $accent-light;
      min-width: 45px;
      text-align: right;
      flex-shrink: 0;
    }
  }
}

.auto-record-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .auto-record-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;

    .switch-group {
      display: flex;
      align-items: center;
      gap: 8px;

      .switch-label {
        font-size: 12px;
        color: $text-primary;
      }
    }
  }

  .auto-record-params {
    padding: 0;
    background: transparent;
  }
}

.tips-section {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px;
  background: $bg-row;
  border-radius: 6px;

  .tip-item {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: $text-secondary;

    .tip-num {
      width: 18px;
      height: 18px;
      display: flex;
      align-items: center;
      justify-content: center;
      background: rgba($accent, 0.15);
      color: $accent-light;
      border-radius: 50%;
      font-size: 10px;
      font-weight: 500;
      flex-shrink: 0;
    }
  }
}
</style>
