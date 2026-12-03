<template>
  <el-dialog
    v-model="showDialog"
    title="AI手势控制"
    fullscreen
    :close-on-click-modal="true"
    :destroy-on-close="true"
    class="ai-gesture-dialog"
    @opened="handleDialogOpened"
    @close="handleClose"
  >
    <div class="ai-gesture-dialog-content">
      <!-- 场景切换功能 -->
      <div class="section-group">
        <div class="panel-header">
          <div class="switch-group">
            <span class="switch-label">AI手势场景切换</span>
            <el-switch
              v-model="isSceneSwitchEnabled"
              active-text="开启"
              inactive-text="关闭"
              @change="handleSceneSwitchEnableChange"
            />
          </div>
        </div>

        <div class="camera-select">
          <label class="section-label">场景切换摄像头（选择主画面摄像头）</label>
<el-select
              v-model="selectedCameraId"
              placeholder="选择场景切换摄像头"
              size="small"
              :disabled="!isSceneSwitchEnabled"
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
          v-if="handDetectorError"
          class="gesture-error-tip"
        >
          {{ handDetectorError }}
        </div>
      </div>

      <div class="divider" />

      <!-- 用 v-show 而不是 v-if：保证 <video> 始终挂载，检测启动时 ref 一定存在 -->
      <div
        v-show="isSceneSwitchEnabled || autoRecordEnabled || isDetecting"
        class="camera-preview"
      >
        <video
          ref="previewVideoRef"
          autoplay
          muted
          playsinline
          class="preview-video"
        />
        <!-- WebView2 下 <video> 可能不渲染 MediaStream 像素，用 canvas 逐帧绘制兜底 -->
        <canvas
          ref="previewCanvasRef"
          class="preview-canvas"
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
          v-if="!handDetectorAvailable && isSceneSwitchEnabled"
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
              :disabled="!isSceneSwitchEnabled"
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
        v-if="isSceneSwitchEnabled"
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
              :disabled="!isSceneSwitchEnabled"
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

    </div>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { useSourceStore } from '@/stores'
import { useLayoutStates } from '@/composables/useLayoutStates'
import { ElMessage } from 'element-plus'
import { acquireSharedCameraStream, releaseSharedCameraStream, isSharedStreamUsable } from '@/utils/sharedCameraStream'

const props = defineProps({
  modelValue: {
    type: Boolean,
    default: false
  }
})

const emit = defineEmits(['update:modelValue'])

const showDialog = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
})

const sourceStore = useSourceStore()
const { scenes, switchScene, currentSceneId } = useLayoutStates()

// 场景切换状态
const isSceneSwitchEnabled = ref(false)
const isDetecting = ref(false)
const selectedCameraId = ref('')
const detectIntervalMs = ref(200)
const handMoveSensitivity = ref(0.06)
const pinchSensitivity = ref(0.04)
const gestureCooldown = ref(1500)
const lastGesture = ref(null)
const handDetectorAvailable = ref(false)
const handDetectorError = ref('')

// ===== AI 手势感知自动录制 =====
const autoRecordEnabled = ref(false)
const handAwayPauseDelay = ref(3000)
const noActionStopDelay = ref(60000)
const autoRecordState = ref('idle')
let lastHandPresentAt = 0
let lastHandPresent = false
// 最近一次收到 MediaPipe 结果的时刻：检测卡住/摄像头断流时按「手部离开」处理
let lastHandResultAt = 0
let waitingHandRelease = false
let ownsRecording = false
const currentRecordingSource = ref('')

const autoRecordStateLabel = computed(() => {
  // 手势检测没运行时，不要显示"等待手部出现"，否则用户会误以为系统在等手
  if (!isSceneSwitchEnabled.value) { return '请先开启手势检测' }
  if (!isDetecting.value) { return '手势检测未运行' }
  switch (autoRecordState.value) {
    case 'recording': return '自动录制中'
    case 'paused': return '已自动暂停'
    default: return '等待手部出现'
  }
})

const recordSourceLabel = computed(() => {
  switch (currentRecordingSource.value) {
    case 'gesture': return 'AI手势自动'
    case 'voice': return '语音控制'
    case 'manual': return '手动操作'
    default: return ''
  }
})

const previewVideoRef = ref(null)
const previewCanvasRef = ref(null)
const overlayCanvasRef = ref(null)

// WebView2 里 <video> 直接显示 MediaStream 常常是黑屏（GPU 合成不刷新），
// 这里把 video 的帧逐帧 drawImage 到 canvas 上，保证预览一定可见。
let previewRendering = false
let previewRenderId = null
let previewCanvasCtx = null

const drawPreviewFrame = () => {
  if (!previewRendering) { return }
  const video = previewVideoRef.value
  const canvas = previewCanvasRef.value
  if (video && canvas && video.readyState >= 2 && video.videoWidth > 0 && canvas.clientWidth > 0) {
    const dpr = window.devicePixelRatio || 1
    const cssW = canvas.clientWidth
    const cssH = canvas.clientHeight
    const targetW = Math.max(1, Math.round(cssW * dpr))
    const targetH = Math.max(1, Math.round(cssH * dpr))
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW
      canvas.height = targetH
      previewCanvasCtx = null
    }
    if (!previewCanvasCtx) { previewCanvasCtx = canvas.getContext('2d') }
    if (previewCanvasCtx) {
      const vw = video.videoWidth
      const vh = video.videoHeight
      // 等价于 CSS 的 object-fit: cover
      const scale = Math.max(targetW / vw, targetH / vh)
      const dw = vw * scale
      const dh = vh * scale
      previewCanvasCtx.clearRect(0, 0, targetW, targetH)
      try {
        previewCanvasCtx.drawImage(video, (targetW - dw) / 2, (targetH - dh) / 2, dw, dh)
      } catch (e) {
        console.warn('[AiGesture] 预览帧绘制失败:', e?.message || e)
      }
    }
  }
  previewRenderId = requestAnimationFrame(drawPreviewFrame)
}

const startPreviewCanvasRender = () => {
  if (previewRendering) { return }
  previewRendering = true
  previewRenderId = requestAnimationFrame(drawPreviewFrame)
}

const stopPreviewCanvasRender = () => {
  previewRendering = false
  if (previewRenderId !== null) {
    cancelAnimationFrame(previewRenderId)
    previewRenderId = null
  }
  const canvas = previewCanvasRef.value
  if (canvas) {
    const ctx = canvas.getContext('2d')
    if (ctx) { ctx.clearRect(0, 0, canvas.width, canvas.height) }
  }
}

const gestureList = ref([
  { id: 'palm_move_left', name: '手掌左移', icon: '⬅️', desc: '手掌向左移动，切换到下一个场景（循环）', type: 'scene' },
  { id: 'palm_move_right', name: '手掌右移', icon: '➡️', desc: '手掌向右移动，切换到上一个场景（循环）', type: 'scene' },
  { id: 'pinch_zoom_in', name: '双指张开', icon: '🤏', desc: '双指张开，放大摄像头画面', type: 'zoom' },
  { id: 'pinch_zoom_out', name: '双指合拢', icon: '🤏', desc: '双指合拢，缩小摄像头画面', type: 'zoom' }
])

const cameraSources = computed(() => {
  const sources = sourceStore.cameraSources
  // 使用 id 去重，确保所有摄像头都显示
  const seen = new Set()
  return sources.filter(s => {
    if (seen.has(s.id)) {
      return false
    }
    seen.add(s.id)
    return true
  })
})

let detectTimer = null
let userStream = null
let sharedCameraDeviceId = null
let usingSharedStream = false
// MediaPipe 的 send 不能并发调用，否则回调丢失/检测卡死
let sendingFrame = false
let handsInstance = null
let isMediaPipeLoading = false
let mediaPipeLoadPromise = null
let currentOverlayCanvas = null
let autoRecordTimer = null
let commandGraceUntil = 0
let assumedRecording = false
let assumedPaused = false
let pendingCommand = ''
let startFailCount = 0
const START_FAIL_LIMIT = 3
let awaitingStartUntil = 0
const START_ADOPT_WINDOW = 8000

const gestureState = {
  lastTriggerTime: 0,
  handHistory: [],
  lastHandX: null,
  pinchDistanceHistory: [],
  currentZoomLevel: 1.0
}

const emitRecordCommand = (action) => {
  const actual = window.__canvasRecordingState || {}
  const inGrace = Date.now() < commandGraceUntil
  const recording = inGrace ? assumedRecording : !!actual.recording
  const paused = inGrace ? assumedPaused : !!actual.paused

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

  if (action === 'start') {
    assumedRecording = true
    assumedPaused = false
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
  commandGraceUntil = Date.now() + (action === 'start' ? 5000 : 1500)

  pendingCommand = action
  try {
    window.dispatchEvent(new CustomEvent(eventName, { detail: { source: 'ai-gesture' } }))
  } finally {
    pendingCommand = ''
  }
  return true
}

const updateAutoRecordState = (hasHand) => {
  if (!autoRecordEnabled.value) { return }

  lastHandPresent = hasHand
  const now = Date.now()

  if (now >= commandGraceUntil && autoRecordState.value !== 'idle') {
    const actual = window.__canvasRecordingState || {}
    if (!actual.recording) {
      const wasRecording = autoRecordState.value === 'recording'
      autoRecordState.value = 'idle'
      ownsRecording = false
      assumedRecording = false
      assumedPaused = false

      if (now < awaitingStartUntil) {
        commandGraceUntil = 0
        lastHandPresentAt = hasHand ? now : 0
        return
      }

      awaitingStartUntil = 0
      commandGraceUntil = now + 2000
      if (wasRecording) { startFailCount++ }
      if (startFailCount >= START_FAIL_LIMIT) {
        waitingHandRelease = true
        startFailCount = 0
      }
      lastHandPresentAt = hasHand ? now : 0
      return
    }
  }

  if (hasHand) {
    if (waitingHandRelease) {
      lastHandPresentAt = now
      return
    }

    lastHandPresentAt = now

    if (autoRecordState.value === 'idle') {
      const actual = window.__canvasRecordingState || {}
      if (actual.recording && actual.source !== 'gesture') { return }
      if (now < awaitingStartUntil) { return }
      if (awaitingStartUntil) {
        awaitingStartUntil = 0
        startFailCount++
        if (startFailCount >= START_FAIL_LIMIT) {
          startFailCount = 0
          waitingHandRelease = true
          return
        }
      }
      if (!emitRecordCommand('start')) { return }
      ownsRecording = true
      autoRecordState.value = 'recording'
      ElMessage.success('检测到手部，自动开始录制')
    } else if (autoRecordState.value === 'paused') {
      if (!ownsRecording) { return }
      if (!emitRecordCommand('resume')) { return }
      autoRecordState.value = 'recording'
      ElMessage.success('手部回到画面，自动恢复录制')
    }
    return
  }

  if (waitingHandRelease) {
    waitingHandRelease = false
  }

  if (!lastHandPresentAt) { return }
  const awayDuration = now - lastHandPresentAt

  if (!ownsRecording) { return }

  if (autoRecordState.value === 'recording' && awayDuration >= handAwayPauseDelay.value) {
    if (!emitRecordCommand('pause')) { return }
    autoRecordState.value = 'paused'
    ElMessage.info('手部离开画面，已自动暂停录制')
    return
  }

  if (autoRecordState.value === 'paused' && awayDuration >= noActionStopDelay.value) {
    autoRecordState.value = 'idle'
    lastHandPresentAt = 0
    lastHandPresent = false
    emitRecordCommand('stop')
    ownsRecording = false
    ElMessage.info('长时间无有效动作，已自动停止录制并保存')
  }
}

const startAutoRecordTimer = () => {
  if (autoRecordTimer) { return }
  autoRecordTimer = setInterval(() => {
    if (!autoRecordEnabled.value) { return }
    // 超过 5 秒没有收到检测结果（摄像头断流/检测卡住）才视为手部离开。
    // 时间过短会把「MediaPipe 处理较慢」误判为手已离开，导致刚自动开始就暂停。
    const resultFresh = Date.now() - lastHandResultAt < 5000
    updateAutoRecordState(resultFresh && lastHandPresent)
  }, 1000)
}

const stopAutoRecordTimer = () => {
  if (autoRecordTimer) {
    clearInterval(autoRecordTimer)
    autoRecordTimer = null
  }
}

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

const handleCanvasRecordingState = (event) => {
  const { recording, paused, source = '' } = event.detail || {}
  currentRecordingSource.value = source
  if (!autoRecordEnabled.value) { return }

  assumedRecording = !!recording
  assumedPaused = !!paused
  commandGraceUntil = 0

  if (!recording) {
    ownsRecording = false
    if (autoRecordState.value !== 'idle' && pendingCommand !== 'stop') {
      waitingHandRelease = true
    }
    autoRecordState.value = 'idle'
    lastHandPresentAt = 0
    lastHandPresent = false
    return
  }

  if (autoRecordState.value === 'idle' && Date.now() < awaitingStartUntil) {
    awaitingStartUntil = 0
    startFailCount = 0
    ownsRecording = true
    autoRecordState.value = paused ? 'paused' : 'recording'
    return
  }

  if (source && source !== 'gesture') {
    ownsRecording = false
    autoRecordState.value = 'idle'
    lastHandPresentAt = 0
    lastHandPresent = false
    return
  }

  if (autoRecordState.value === 'idle') { return }

  ownsRecording = true
  startFailCount = 0
  autoRecordState.value = paused ? 'paused' : 'recording'
}

watch([autoRecordEnabled, isSceneSwitchEnabled], ([enabled, sceneSwitch]) => {
  // 手势检测关闭时自动录制没有意义，顺手关掉，避免开关卡在"开启但不可用"
  if (!sceneSwitch && enabled) {
    autoRecordEnabled.value = false
    return
  }
  // 自动录制依赖手势检测：任一开关关闭都不启动兜底定时器
  if (enabled && sceneSwitch) {
    startAutoRecordTimer()
  } else {
    resetAutoRecordState(true)
  }
}, { immediate: true })

const loadMediaPipeScripts = async () => {
  if (isMediaPipeLoading) {
    return mediaPipeLoadPromise
  }

  if (window.Hands && handDetectorAvailable.value) {
    return Promise.resolve()
  }

  isMediaPipeLoading = true
  mediaPipeLoadPromise = (async () => {
    const scripts = [
      { src: '/mediapipe/hands/hands.js', global: 'Hands' },
      { src: '/mediapipe/camera_utils.js', global: 'Camera' },
      { src: '/mediapipe/drawing_utils.js', global: 'drawConnectors' }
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

    try {
      handsInstance = new window.Hands({
        locateFile: (file) => {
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
  lastHandResultAt = Date.now()
  console.log('[AiGesture] onHandResults called:', {
    hasMultiHandLandmarks: !!results.multiHandLandmarks,
    handCount: results.multiHandLandmarks?.length || 0
  })

  updateAutoRecordState(!!(results.multiHandLandmarks && results.multiHandLandmarks.length > 0))

  const canvas = currentOverlayCanvas
  if (!canvas) {
    console.warn('[AiGesture] overlayCanvas is null')
    return
  }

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

  if (!results.multiHandLandmarks || results.multiHandLandmarks.length === 0) {
    console.log('[AiGesture] No hands detected')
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

  if (window.drawConnectors) {
    window.drawConnectors(ctx, landmarks, window.HAND_CONNECTIONS, {
      color: '#00FF00',
      lineWidth: 3
    })
  }

  landmarks.forEach((landmark, index) => {
    const x = landmark.x * canvas.width
    const y = landmark.y * canvas.height

    if (index === 0) {
      ctx.beginPath()
      ctx.arc(x, y, 10, 0, 2 * Math.PI)
      ctx.fillStyle = '#FF0000'
      ctx.fill()
      ctx.strokeStyle = '#FFFFFF'
      ctx.lineWidth = 2
      ctx.stroke()

      ctx.fillStyle = '#FF0000'
      ctx.font = 'bold 12px sans-serif'
      ctx.fillText('🖐️ 手掌', x + 15, y - 5)
    } else if (index === 8) {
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
    } else if (index === 4) {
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
    } else {
      ctx.beginPath()
      ctx.arc(x, y, 4, 0, 2 * Math.PI)
      ctx.fillStyle = 'rgba(0, 255, 0, 0.6)'
      ctx.fill()
    }
  })

  const wrist = landmarks[0]
  const indexTip = landmarks[8]
  const thumbTip = landmarks[4]

  if (gestureState.lastHandX !== null) {
    const deltaX = wrist.x - gestureState.lastHandX
    const wristX = wrist.x * canvas.width
    const wristY = wrist.y * canvas.height

    if (Math.abs(deltaX) > 0.01) {
      ctx.strokeStyle = deltaX > 0 ? '#00FF00' : '#FF0000'
      ctx.lineWidth = 3
      ctx.beginPath()
      ctx.moveTo(wristX - 30, wristY)
      ctx.lineTo(wristX + 30, wristY)
      ctx.stroke()

      const arrowDir = deltaX > 0 ? 1 : -1
      ctx.beginPath()
      ctx.moveTo(wristX + 30 * arrowDir, wristY)
      ctx.lineTo(wristX + 20 * arrowDir, wristY - 8)
      ctx.lineTo(wristX + 20 * arrowDir, wristY + 8)
      ctx.closePath()
      ctx.fillStyle = deltaX > 0 ? '#00FF00' : '#FF0000'
      ctx.fill()

      ctx.fillStyle = deltaX > 0 ? '#00FF00' : '#FF0000'
      ctx.font = 'bold 14px sans-serif'
      ctx.fillText(deltaX > 0 ? '⬅️ 左移' : '➡️ 右移', wristX + 35 * arrowDir, wristY + 5)
    }
  }

  const indexX = indexTip.x * canvas.width
  const indexY = indexTip.y * canvas.height
  const thumbX = thumbTip.x * canvas.width
  const thumbY = thumbTip.y * canvas.height

  ctx.strokeStyle = '#FFFF00'
  ctx.lineWidth = 2
  ctx.setLineDash([5, 5])
  ctx.beginPath()
  ctx.moveTo(indexX, indexY)
  ctx.lineTo(thumbX, thumbY)
  ctx.stroke()
  ctx.setLineDash([])

  const midX = (indexX + thumbX) / 2
  const midY = (indexY + thumbY) / 2
  const pinchDist = Math.sqrt(
    Math.pow(indexTip.x - thumbTip.x, 2) + Math.pow(indexTip.y - thumbTip.y, 2)
  )

  ctx.fillStyle = '#FFFF00'
  ctx.font = 'bold 12px sans-serif'
  ctx.fillText(`🤏 ${pinchDist.toFixed(3)}`, midX + 10, midY - 10)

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

  if (gestureState.lastHandX !== null) {
    const deltaX = wrist.x - gestureState.lastHandX
    console.log('[AiGesture] 手掌移动 deltaX:', deltaX, 'sensitivity:', handMoveSensitivity.value)

    if (Math.abs(deltaX) > handMoveSensitivity.value) {
      const gestureId = deltaX > 0 ? 'palm_move_left' : 'palm_move_right'
      console.log('[AiGesture] 检测到手掌移动:', gestureId)
      triggerGesture(gestureId, Math.min(Math.abs(deltaX) / 0.1, 1.0))
    }
  }

  gestureState.lastHandX = wrist.x

  gestureState.pinchDistanceHistory.push(pinchDist)
  if (gestureState.pinchDistanceHistory.length > 5) {
    gestureState.pinchDistanceHistory.shift()
  }

  if (gestureState.pinchDistanceHistory.length >= 3) {
    const recentDistances = gestureState.pinchDistanceHistory.slice(-3)
    const avgDistance = recentDistances.reduce((a, b) => a + b, 0) / recentDistances.length

    if (gestureState.pinchDistanceHistory.length >= 5) {
      const oldDistances = gestureState.pinchDistanceHistory.slice(0, 2)
      const oldAvg = oldDistances.reduce((a, b) => a + b, 0) / oldDistances.length

      const changeRate = (avgDistance - oldAvg) / oldAvg

      console.log('[AiGesture] 双指距离变化:', { oldAvg, avgDistance, changeRate, sensitivity: pinchSensitivity.value })

      if (Math.abs(changeRate) > pinchSensitivity.value) {
        if (changeRate > 0) {
          console.log('[AiGesture] 检测到双指张开')
          triggerGesture('pinch_zoom_in', Math.min(Math.abs(changeRate) / 0.1, 1.0))
        } else {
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

  const previewCanvas = previewCanvasRef.value
  if (previewCanvas) {
    previewCanvas.style.transform = `scaleX(-1) scale(${zoomLevel})`
    previewCanvas.style.transformOrigin = 'center center'
  }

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

  // 优先使用本地预览摄像头
  if (previewVideoRef.value && previewVideoRef.value.readyState >= 2 && previewVideoRef.value.videoWidth > 0) {
    return { video: previewVideoRef.value, canvas: overlayCanvasRef.value, isExternal: false }
  }

  // 自动查找视频网格中的摄像头（不需要手动选择）
  const grid = document.querySelector('.video-grid')
  console.log('[AiGesture] video-grid found:', !!grid)

  if (grid) {
    const allItems = grid.querySelectorAll('.video-item')
    console.log('[AiGesture] video items found:', allItems.length)

    // 查找第一个有视频流的 video-item
    for (const item of allItems) {
      const video = item.querySelector('video')
      console.log('[AiGesture] Checking video item, video:', !!video, 'readyState:', video?.readyState, 'videoWidth:', video?.videoWidth)

      if (video && video.readyState >= 2 && video.videoWidth > 0) {
        const sourceId = item.dataset?.sourceId || 'unknown'
        console.log('[AiGesture] 自动找到视频元素:', sourceId)
        return { video, canvas: overlayCanvasRef.value, isExternal: true }
      }
    }
  }

  // 如果选定了特定摄像头，尝试查找
  if (selectedCameraId.value) {
    if (grid) {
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
          return { video, canvas: overlayCanvasRef.value, isExternal: true }
        }
      }
    }
  }

  console.log('[AiGesture] No video element found')
  return null
}

const performGestureDetection = async () => {
  // 上一帧还没处理完就跳过本次，避免 send 并发导致 MediaPipe 回调丢失
  if (sendingFrame) { return }
  const videoInfo = getVideoElement()
  if (!videoInfo) {
    console.warn('[AiGesture] 无可用的检测画面（预览/摄像头未就绪）')
    return
  }

  const { video } = videoInfo
  if (!video || video.readyState < 2 || !video.videoWidth) {
    console.warn('[AiGesture] 视频帧未就绪，跳过本次检测')
    return
  }

  currentOverlayCanvas = overlayCanvasRef.value

  if (handsInstance && handDetectorAvailable.value) {
    sendingFrame = true
    try {
      await handsInstance.send({ image: video })
    } catch (e) {
      console.error('[AiGesture] MediaPipe检测失败:', e)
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
    } finally {
      sendingFrame = false
    }
  } else {
    console.warn('[AiGesture] handsInstance or handDetectorAvailable not ready')
  }
}

// 预览 <video> 渲染完成前 ref 可能为 null（弹窗有打开动画/懒渲染），轮询等待最多 2 秒。
const waitForPreviewVideo = async (timeoutMs = 2000) => {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    if (previewVideoRef.value) { return previewVideoRef.value }
    await nextTick()
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 50)))
  }
  return null
}

// 等待视频输出首帧；摄像头被占用/虚拟摄像头无画面时 videoWidth 一直是 0。
const waitForVideoFrame = async (video, timeoutMs = 2500) => {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    if (video.videoWidth > 0 && video.videoHeight > 0) { return true }
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  return false
}

// 候选摄像头顺序：
// 1) '' = 系统默认摄像头（Webview2 下最可靠，优先尝试）
// 2) 弹窗里选中的摄像头
// 3) 其余物理摄像头（标签在授权前通常为空，故放到最后兜底）
const pickCameraCandidates = async () => {
  const candidates = ['']
  const selected = cameraSources.value.find(c => c.id === selectedCameraId.value)
  const selectedId = selected?.deviceId || selected?.properties?.deviceId
  if (selectedId) { candidates.push(selectedId) }

  try {
    const devices = await navigator.mediaDevices.enumerateDevices()
    const cams = devices.filter(d => d.kind === 'videoinput' && d.deviceId)
    const physical = cams.filter(c => !/虚拟|实训|virtual|vcam|obs/i.test(c.label || ''))
    for (const c of [...physical, ...cams]) {
      if (!candidates.includes(c.deviceId)) { candidates.push(c.deviceId) }
    }
  } catch (e) {
    console.warn('[AiGesture] 枚举摄像头失败，仅尝试默认摄像头:', e?.message || e)
  }
  return candidates
}

const openLocalCamera = async () => {
  const baseConstraints = { width: 640, height: 480 }
  try {
    if (userStream) {
      if (usingSharedStream && sharedCameraDeviceId) {
        releaseSharedCameraStream(sharedCameraDeviceId)
        usingSharedStream = false
        sharedCameraDeviceId = null
      } else {
        userStream.getTracks().forEach(t => t.stop())
      }
      userStream = null
    }

    const video = await waitForPreviewVideo()
    if (!video) {
      throw new Error(
        `摄像头预览区域未就绪（弹窗: ${showDialog.value ? '开' : '关'}，手势开关: ${isSceneSwitchEnabled.value ? '开' : '关'}）`
      )
    }

    const candidates = await pickCameraCandidates()
    let lastError = null

    for (const deviceId of candidates) {
      let stream = null
      let acquiredShared = false
      try {
        if (deviceId) {
          const shared = await acquireSharedCameraStream(deviceId, {
            deviceId: { exact: deviceId },
            width: { ideal: 640 },
            height: { ideal: 480 },
            frameRate: { ideal: 30 }
          })
          if (shared && isSharedStreamUsable(shared)) {
            stream = shared
            acquiredShared = true
          }
        }

        if (!stream) {
          stream = await navigator.mediaDevices.getUserMedia({
            video: deviceId ? { ...baseConstraints, deviceId: { exact: deviceId } } : baseConstraints,
            audio: false
          })
        }

        video.srcObject = stream
        video.style.filter = 'brightness(1)'
        video.style.webkitFilter = 'brightness(1)'

        await Promise.race([
          new Promise((resolve) => { video.onloadedmetadata = resolve }),
          new Promise((resolve) => setTimeout(resolve, 1200))
        ])
        try { await video.play() } catch (e) { /* muted+autoplay 一般可忽略 */ }

        if (!(await waitForVideoFrame(video))) {
          console.warn(`[AiGesture] 摄像头无画面，尝试下一个设备: ${deviceId || '默认'}`)
          if (acquiredShared && deviceId) {
            releaseSharedCameraStream(deviceId)
          } else {
            stream.getTracks().forEach(t => t.stop())
          }
          video.srcObject = null
          lastError = new Error('该摄像头没有输出画面（可能被其他程序占用）')
          continue
        }

        userStream = stream
        if (acquiredShared && deviceId) {
          usingSharedStream = true
          sharedCameraDeviceId = deviceId
        } else {
          usingSharedStream = false
          sharedCameraDeviceId = null
        }

        const track = stream.getVideoTracks()[0]
        console.log(
          '[AiGesture] 预览摄像头已打开:',
          track?.label || deviceId || '系统默认',
          `${video.videoWidth}x${video.videoHeight}`,
          acquiredShared ? '(共享流)' : '(独立流)'
        )
        startPreviewCanvasRender()
        return
      } catch (e) {
        lastError = e
        if (stream) {
          if (acquiredShared && deviceId) {
            releaseSharedCameraStream(deviceId)
          } else {
            stream.getTracks().forEach(t => t.stop())
          }
        }
        video.srcObject = null
        console.warn(`[AiGesture] 摄像头打开失败，尝试下一个设备 ${deviceId || '默认'}:`, e?.message || e)
      }
    }

    throw lastError || new Error('没有可用的摄像头设备')
  } catch (err) {
    console.warn('[AiGesture] 无法打开本地摄像头预览:', err?.message || err)
    throw new Error('无法打开摄像头：' + (err?.message || err))
  }
}

const closeLocalCamera = () => {
  stopPreviewCanvasRender()
  if (userStream) {
    if (usingSharedStream && sharedCameraDeviceId) {
      releaseSharedCameraStream(sharedCameraDeviceId)
      usingSharedStream = false
      sharedCameraDeviceId = null
    } else {
      userStream.getTracks().forEach(t => t.stop())
    }
    userStream = null
  }
  if (previewVideoRef.value) {
    previewVideoRef.value.srcObject = null
  }
}

const handleSceneSwitchEnableChange = async (val) => {
  if (val) {
    // 场景切换需要选择摄像头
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
    // 重新开始检测时重置结果时间，避免旧时间戳让定时器把「手已入镜」误判为离开
    lastHandResultAt = Date.now()
    lastHandPresent = false
    lastHandPresentAt = 0

    isDetecting.value = true
    console.log('[AiGesture] Starting detection timer with interval:', detectIntervalMs.value)
    detectTimer = setInterval(async () => {
      await performGestureDetection()
    }, detectIntervalMs.value)

    ElMessage.success('手势检测已启动')
    handDetectorError.value = ''
  } catch (err) {
    console.error('[AiGesture] 启动失败:', err)
    handDetectorError.value = err?.message || String(err)
    ElMessage.error('启动手势检测失败: ' + err.message)
    isSceneSwitchEnabled.value = false
    isDetecting.value = false
  }
}

const stopGestureDetection = () => {
  if (detectTimer) {
    clearInterval(detectTimer)
    detectTimer = null
  }
  resetAutoRecordState(true)
  closeLocalCamera()
  isDetecting.value = false
  lastGesture.value = null

  if (overlayCanvasRef.value) {
    const ctx = overlayCanvasRef.value.getContext('2d')
    ctx && ctx.clearRect(0, 0, overlayCanvasRef.value.width, overlayCanvasRef.value.height)
  }
}

watch(selectedCameraId, async (newId, oldId) => {
  if (isSceneSwitchEnabled.value && isDetecting.value && newId !== oldId) {
    stopGestureDetection()
    await nextTick()
    await startGestureDetection()
  }
})

watch(detectIntervalMs, () => {
  if (isDetecting.value) {
    clearInterval(detectTimer)
    detectTimer = setInterval(async () => {
      console.log('[AiGesture] Timer tick')
      await performGestureDetection()
    }, detectIntervalMs.value)
  }
})

watch(isSceneSwitchEnabled, (val) => {
  if (!val) {
    stopGestureDetection()
    autoRecordEnabled.value = false
    return
  }
  if (autoRecordEnabled.value) {
    startAutoRecordTimer()
  }
})

watch(cameraSources, async (sources) => {
  if (selectedCameraId.value && sources.length > 0) {
    const isValid = sources.some(s => s.id === selectedCameraId.value)
    if (!isValid) {
      selectedCameraId.value = sources[0]?.id || ''
      await nextTick()
    }
  }
}, { immediate: true })

const handleSceneSwitched = async () => {
  console.log('[AiGesture] 场景已切换，等待DOM更新')

  await nextTick()
  await new Promise(resolve => setTimeout(resolve, 500))

  if (isDetecting.value) {
    console.log('[AiGesture] 重新执行手势检测以获取新视频元素')
    document.querySelectorAll('.ai-gesture-overlay-canvas').forEach(canvas => {
      canvas.remove()
    })
    await performGestureDetection()
  }
}

const handleClose = () => {
  stopGestureDetection()
  window.removeEventListener('canvas-recording-state', handleCanvasRecordingState)
}

// 弹窗打开（动画结束、DOM 就绪）后：如果场景切换开关已开启，恢复手势检测。
// 之前只在开关 change 时启动，关闭弹窗后检测被停止，再次打开就不会自动恢复，
// 导致「自动录制已开启但手部检测没跑」。
const handleDialogOpened = async () => {
  window.addEventListener('canvas-recording-state', handleCanvasRecordingState)
  if (!isSceneSwitchEnabled.value || isDetecting.value) { return }
  await startGestureDetection()
}

onMounted(() => {
  try {
    const saved = localStorage.getItem('ai-gesture-config')
    if (saved) {
      const config = JSON.parse(saved)
      isSceneSwitchEnabled.value = config.isSceneSwitchEnabled ?? config.isEnabled ?? false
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

  window.addEventListener('ai-gesture-scene-switched', handleSceneSwitched)
  window.addEventListener('canvas-recording-state', handleCanvasRecordingState)
})

onUnmounted(() => {
  window.removeEventListener('canvas-recording-state', handleCanvasRecordingState)
  stopGestureDetection()
  localStorage.setItem('ai-gesture-config', JSON.stringify({
    isSceneSwitchEnabled: isSceneSwitchEnabled.value,
    // 兼容旧的 isEnabled 键（面板与弹窗曾使用不同键名）
    isEnabled: isSceneSwitchEnabled.value,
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

.ai-gesture-dialog-content {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 4px;
  max-height: 75vh;
  overflow-y: auto;

  // 滚动条样式
  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: transparent;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.15);
    border-radius: 3px;
  }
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

.gesture-error-tip {
  margin-top: 6px;
  padding: 6px 10px;
  border: 1px solid rgba(230, 67, 64, 0.4);
  border-radius: 4px;
  background: rgba(230, 67, 64, 0.1);
  color: #f28b82;
  font-size: 12px;
  line-height: 1.4;
}

// 功能分组样式
.section-group {
  margin-bottom: 16px;
}

.divider {
  height: 1px;
  background: var(--oem-border, #1B2432);
  margin: 16px 0;
}

.auto-record-hint {
  padding: 10px 12px;
  background: rgba(59, 130, 246, 0.08);
  border: 1px solid rgba(59, 130, 246, 0.2);
  border-radius: 6px;
  margin-top: 8px;

  p {
    margin: 0;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
    line-height: 1.5;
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

  .preview-canvas {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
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

:deep(.ai-gesture-dialog) {
  .el-dialog {
    background: $bg-panel;
    border-radius: 12px;
    overflow: hidden;

    .el-dialog__header {
      background: $bg-panel;
      border-bottom: 1px solid $divider;
      padding: 16px 20px;
      margin: 0;

      .el-dialog__title {
        color: $text-primary;
        font-size: 16px;
        font-weight: 600;
      }
    }

    .el-dialog__body {
      height: calc(100vh - 56px);
      overflow-y: auto;
      padding: 16px 20px;
      background: $bg-panel;
    }

    .el-dialog__headerbtn {
      .el-dialog__close {
        color: $text-secondary;
        font-size: 18px;

        &:hover {
          color: $text-primary;
        }
      }
    }
  }
}
</style>
