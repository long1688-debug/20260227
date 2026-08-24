<template>
  <div class="ai-gesture-panel">
    <!-- 顶部开关 -->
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
      <div v-if="isEnabled" class="status-badge" :class="{ active: isDetecting }">
        {{ isDetecting ? '检测中' : '等待手势' }}
      </div>
    </div>

    <!-- 摄像头选择 -->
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

    <!-- 摄像头预览 -->
    <div v-if="selectedCameraId && isEnabled" class="camera-preview">
      <video
        ref="previewVideoRef"
        autoplay
        muted
        playsinline
        class="preview-video"
      ></video>
      <canvas ref="overlayCanvasRef" class="overlay-canvas"></canvas>
      <div v-if="lastGesture" class="gesture-overlay">
        <span class="gesture-name">{{ lastGesture.name }}</span>
        <span class="gesture-confidence">{{ (lastGesture.confidence * 100).toFixed(0) }}%</span>
      </div>
      <div v-if="!faceDetectorAvailable && isEnabled" class="warn-overlay">
        浏览器不支持FaceDetector API，仅使用运动检测
      </div>
    </div>

    <!-- 手势配置 -->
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
        </div>
      </div>
    </div>

    <!-- 参数设置 -->
    <div v-if="isEnabled" class="params-section">
      <div class="param-row">
        <label>检测间隔</label>
        <el-slider v-model="detectIntervalMs" :min="300" :max="2000" :step="100" />
        <span class="param-value">{{ detectIntervalMs }}ms</span>
      </div>
      <div class="param-row">
        <label>运动灵敏度</label>
        <el-slider v-model="motionSensitivity" :min="10" :max="80" :step="5" />
        <span class="param-value">{{ motionSensitivity }}</span>
      </div>
      <div class="param-row">
        <label>手势冷却</label>
        <el-slider v-model="gestureCooldown" :min="1000" :max="10000" :step="500" />
        <span class="param-value">{{ (gestureCooldown / 1000).toFixed(1) }}s</span>
      </div>
    </div>

    <!-- 使用说明 -->
    <div class="tips-section">
      <div class="section-label">使用说明</div>
      <div class="tip-item">
        <span class="tip-num">1</span>
        <span class="tip-text">选择用于手势识别的摄像头</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">2</span>
        <span class="tip-text">为每种手势配置对应的场景</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">3</span>
        <span class="tip-text">在摄像头前做出对应动作即可切换场景</span>
      </div>
      <div class="tip-item">
        <span class="tip-num">4</span>
        <span class="tip-text">人脸检测使用浏览器原生API，无需加载模型</span>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { useSourceStore } from '@/stores'
import { useLayoutStates } from '@/composables/useLayoutStates'
import { ElMessage } from 'element-plus'

const sourceStore = useSourceStore()
const { scenes, switchScene } = useLayoutStates()

// 状态
const isEnabled = ref(false)
const isDetecting = ref(false)
const selectedCameraId = ref('')
const detectIntervalMs = ref(500)
const motionSensitivity = ref(30)
const gestureCooldown = ref(3000)
const lastGesture = ref(null)
const faceDetectorAvailable = ref(false)

// DOM引用
const previewVideoRef = ref(null)
const overlayCanvasRef = ref(null)

// 手势列表（基于人脸位置+运动特征的可实现手势）
const gestureList = ref([
  { id: 'wave_hand', name: '挥手', icon: '', desc: '画面剧烈运动持续1.5秒', sceneId: '' },
  { id: 'face_left', name: '人脸左移', icon: '', desc: '人脸移至画面左侧', sceneId: '' },
  { id: 'face_right', name: '人脸右移', icon: '', desc: '人脸移至画面右侧', sceneId: '' },
  { id: 'face_center', name: '回到中央', icon: '', desc: '人脸从两侧回到中央', sceneId: '' },
  { id: 'no_person', name: '无人/离开', icon: '', desc: '画面中无人持续3秒', sceneId: '' }
])

// 摄像头源
const cameraSources = computed(() => {
  return sourceStore.sources.filter(s =>
    ['camera', 'localCamera', 'networkCamera', 'network', 'rtsp', 'onvif'].includes(s.type)
  )
})

// 检测定时器
let detectTimer = null
let userStream = null // getUserMedia创建的流

// 运动检测用canvas
const motionCanvas = document.createElement('canvas')
motionCanvas.width = 64
motionCanvas.height = 36
const motionCtx = motionCanvas.getContext('2d', { willReadFrequently: true })
let prevFrameData = null

// 手势状态追踪
const gestureState = {
  lastTriggerTime: 0,           // 上次手势触发时间
  motionHighStartTime: 0,       // 运动开始时间（用于挥手检测）
  facePositionHistory: [],      // 人脸位置历史（用于检测移动方向）
  lastFacePosition: null,       // 上一次人脸位置 'left'|'right'|'center'|'none'
  noPersonStartTime: 0,         // 无人开始时间
  currentMotionScore: 0         // 当前运动得分
}

// FaceDetector实例
let faceDetector = null

/**
 * 获取视频元素
 * 优先从VideoGrid获取已有信号源的视频，避免重复打开摄像头
 */
const getVideoElement = () => {
  // 方案1：从VideoGrid获取选定信号源的视频元素
  if (selectedCameraId.value) {
    const grid = document.querySelector('.video-grid')
    if (grid) {
      const item = grid.querySelector(`.video-item[data-source-id="${selectedCameraId.value}"]`)
      if (item) {
        const video = item.querySelector('video')
        if (video && video.readyState >= 2 && video.videoWidth > 0) {
          return { video, isExternal: true }
        }
      }
    }
  }

  // 方案2：使用面板预览的video元素（已通过getUserMedia打开）
  if (previewVideoRef.value && previewVideoRef.value.readyState >= 2 && previewVideoRef.value.videoWidth > 0) {
    return { video: previewVideoRef.value, isExternal: false }
  }

  return null
}

/**
 * 计算运动得分
 */
const computeMotionScore = (video) => {
  try {
    const w = 64, h = 36
    motionCtx.drawImage(video, 0, 0, w, h)
    const currentData = motionCtx.getImageData(0, 0, w, h)

    if (!prevFrameData) {
      prevFrameData = currentData
      return 0
    }

    let diffSum = 0
    const current = currentData.data
    const prev = prevFrameData.data
    const pixelCount = current.length / 4

    for (let i = 0; i < current.length; i += 4) {
      const dr = Math.abs(current[i] - prev[i])
      const dg = Math.abs(current[i + 1] - prev[i + 1])
      const db = Math.abs(current[i + 2] - prev[i + 2])
      diffSum += (dr + dg + db) / 3
    }

    const avgDiff = diffSum / pixelCount
    const score = Math.min(100, avgDiff * 20)

    prevFrameData = currentData
    return score
  } catch {
    return 0
  }
}

/**
 * 使用FaceDetector检测人脸
 */
const detectFace = async (video) => {
  if (!faceDetector) return null

  try {
    const faces = await faceDetector.detect(video)
    if (faces.length > 0) {
      const face = faces[0] // 取最大的人脸
      const videoW = video.videoWidth
      const faceCenterX = face.boundingBox.x + face.boundingBox.width / 2

      // 判断人脸位置
      let position = 'center'
      if (faceCenterX < videoW / 3) {
        position = 'left'
      } else if (faceCenterX > videoW * 2 / 3) {
        position = 'right'
      }

      return {
        position,
        centerX: faceCenterX,
        width: face.boundingBox.width,
        height: face.boundingBox.height,
        bbox: face.boundingBox
      }
    }
  } catch (e) {
    // 检测失败
  }

  return null
}

/**
 * 在overlay canvas上绘制检测结果
 */
const drawOverlay = (video, faceInfo, motionScore) => {
  const canvas = overlayCanvasRef.value
  if (!canvas) return

  const rect = video.getBoundingClientRect()
  canvas.width = video.videoWidth || 320
  canvas.height = video.videoHeight || 240
  canvas.style.width = '100%'
  canvas.style.height = '100%'

  const ctx = canvas.getContext('2d')
  ctx.clearRect(0, 0, canvas.width, canvas.height)

  // 绘制运动得分条
  ctx.fillStyle = 'rgba(0,0,0,0.5)'
  ctx.fillRect(4, 4, 80, 16)
  ctx.fillStyle = motionScore > motionSensitivity.value ? '#10B981' : '#64748B'
  ctx.fillRect(6, 6, (motionScore / 100) * 76, 12)
  ctx.fillStyle = '#fff'
  ctx.font = '10px sans-serif'
  ctx.fillText(`M:${Math.round(motionScore)}`, 8, 16)

  // 绘制人脸框
  if (faceInfo) {
    const { bbox, position } = faceInfo
    ctx.strokeStyle = position === 'left' ? '#3B82F6' : position === 'right' ? '#EF4444' : '#10B981'
    ctx.lineWidth = 2
    ctx.strokeRect(bbox.x, bbox.y, bbox.width, bbox.height)

    ctx.fillStyle = ctx.strokeStyle
    ctx.font = '12px sans-serif'
    ctx.fillText(position, bbox.x, bbox.y - 4)
  }
}

/**
 * 手势识别核心逻辑
 * 基于运动得分和人脸位置的综合判断
 */
const recognizeGesture = (motionScore, faceInfo) => {
  const now = Date.now()
  const cooldownMs = gestureCooldown.value

  // 冷却期内不触发
  if (now - gestureState.lastTriggerTime < cooldownMs) {
    return null
  }

  // 1. 挥手检测：运动得分持续高
  if (motionScore > motionSensitivity.value + 30) {
    if (gestureState.motionHighStartTime === 0) {
      gestureState.motionHighStartTime = now
    } else if (now - gestureState.motionHighStartTime > 1500) {
      // 持续高运动1.5秒，判定为挥手
      gestureState.motionHighStartTime = 0
      gestureState.lastTriggerTime = now
      return { id: 'wave_hand', name: '挥手', confidence: Math.min(0.95, motionScore / 100) }
    }
  } else {
    gestureState.motionHighStartTime = 0
  }

  // 2. 人脸位置检测
  if (faceInfo) {
    gestureState.noPersonStartTime = 0 // 重置无人计时

    const currentPosition = faceInfo.position
    const lastPosition = gestureState.lastFacePosition

    // 位置变化检测
    if (lastPosition && currentPosition !== lastPosition) {
      if (currentPosition === 'left') {
        gestureState.lastFacePosition = 'left'
        gestureState.lastTriggerTime = now
        return { id: 'face_left', name: '人脸左移', confidence: 0.8 }
      } else if (currentPosition === 'right') {
        gestureState.lastFacePosition = 'right'
        gestureState.lastTriggerTime = now
        return { id: 'face_right', name: '人脸右移', confidence: 0.8 }
      } else if (currentPosition === 'center' && (lastPosition === 'left' || lastPosition === 'right')) {
        gestureState.lastFacePosition = 'center'
        gestureState.lastTriggerTime = now
        return { id: 'face_center', name: '回到中央', confidence: 0.8 }
      }
    }

    gestureState.lastFacePosition = currentPosition
  } else {
    // 3. 无人检测
    if (gestureState.noPersonStartTime === 0) {
      gestureState.noPersonStartTime = now
    } else if (now - gestureState.noPersonStartTime > 3000) {
      // 连续3秒无人
      gestureState.noPersonStartTime = 0
      gestureState.lastTriggerTime = now
      gestureState.lastFacePosition = 'none'
      return { id: 'no_person', name: '无人/离开', confidence: 0.7 }
    }
  }

  return null
}

/**
 * 执行手势检测
 */
const performGestureDetection = async () => {
  const videoInfo = getVideoElement()
  if (!videoInfo) return

  const { video } = videoInfo

  // 计算运动得分
  const motionScore = computeMotionScore(video)
  gestureState.currentMotionScore = motionScore

  // 检测人脸
  let faceInfo = null
  if (faceDetector) {
    faceInfo = await detectFace(video)
  }

  // 绘制overlay
  drawOverlay(video, faceInfo, motionScore)

  // 识别手势
  const gesture = recognizeGesture(motionScore, faceInfo)

  if (gesture) {
    lastGesture.value = gesture

    // 查找手势配置
    const gestureConfig = gestureList.value.find(g => g.id === gesture.id)
    if (gestureConfig && gestureConfig.sceneId) {
      // 切换场景
      switchScene(gestureConfig.sceneId)

      // 触发全局事件
      window.dispatchEvent(new CustomEvent('ai-gesture-scene-switch', {
        detail: {
          gestureId: gesture.id,
          gestureName: gesture.name,
          sceneId: gestureConfig.sceneId,
          confidence: gesture.confidence
        }
      }))

      ElMessage.success(`手势"${gesture.name}" → 切换场景: ${scenes.value.find(s => s.id === gestureConfig.sceneId)?.name || ''}`)
    }
  }
}

/**
 * 使用getUserMedia打开本地摄像头作为预览
 * 仅当选定的信号源不在VideoGrid中显示时使用
 */
const openLocalCamera = async () => {
  try {
    // 检查选定的信号源是否已在VideoGrid中显示
    const grid = document.querySelector('.video-grid')
    if (grid && selectedCameraId.value) {
      const item = grid.querySelector(`.video-item[data-source-id="${selectedCameraId.value}"]`)
      if (item) {
        const video = item.querySelector('video')
        if (video && video.readyState >= 2) {
          // 信号源已在VideoGrid中，不需要额外打开摄像头
          return
        }
      }
    }

    // 尝试通过getUserMedia打开摄像头
    userStream = await navigator.mediaDevices.getUserMedia({
      video: { width: 640, height: 480 },
      audio: false
    })

    if (previewVideoRef.value) {
      previewVideoRef.value.srcObject = userStream
    }
  } catch (err) {
    console.warn('[AiGesture] 无法打开本地摄像头预览:', err.message)
    // 不阻止功能，仍可从VideoGrid获取视频
  }
}

/**
 * 关闭本地摄像头流
 */
const closeLocalCamera = () => {
  if (userStream) {
    userStream.getTracks().forEach(t => t.stop())
    userStream = null
  }
  if (previewVideoRef.value) {
    previewVideoRef.value.srcObject = null
  }
}

// 启用/禁用手势检测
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

// 启动手势检测
const startGestureDetection = async () => {
  try {
    // 初始化FaceDetector
    faceDetectorAvailable.value = 'FaceDetector' in window
    if (faceDetectorAvailable.value) {
      try {
        faceDetector = new FaceDetector({ fastMode: true, maxDetectedFaces: 5 })
      } catch {
        faceDetectorAvailable.value = false
        faceDetector = null
      }
    }

    await nextTick()

    // 尝试打开本地摄像头预览
    await openLocalCamera()

    // 重置状态
    prevFrameData = null
    gestureState.lastTriggerTime = 0
    gestureState.motionHighStartTime = 0
    gestureState.facePositionHistory = []
    gestureState.lastFacePosition = null
    gestureState.noPersonStartTime = 0

    isDetecting.value = true

    // 启动检测循环
    detectTimer = setInterval(async () => {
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

// 停止手势检测
const stopGestureDetection = () => {
  if (detectTimer) {
    clearInterval(detectTimer)
    detectTimer = null
  }
  closeLocalCamera()
  prevFrameData = null
  isDetecting.value = false
  lastGesture.value = null

  // 清除overlay
  if (overlayCanvasRef.value) {
    const ctx = overlayCanvasRef.value.getContext('2d')
    ctx && ctx.clearRect(0, 0, overlayCanvasRef.value.width, overlayCanvasRef.value.height)
  }
}

// 监听摄像头选择变化
watch(selectedCameraId, async (newId, oldId) => {
  if (isEnabled.value && newId !== oldId) {
    stopGestureDetection()
    await nextTick()
    await startGestureDetection()
  }
})

// 监听检测间隔变化
watch(detectIntervalMs, () => {
  if (isDetecting.value) {
    clearInterval(detectTimer)
    detectTimer = setInterval(async () => {
      await performGestureDetection()
    }, detectIntervalMs.value)
  }
})

// 监听启用状态
watch(isEnabled, (val) => {
  if (!val) {
    stopGestureDetection()
  }
})

onMounted(() => {
  // 恢复配置
  try {
    const saved = localStorage.getItem('ai-gesture-config')
    if (saved) {
      const config = JSON.parse(saved)
      isEnabled.value = config.isEnabled || false
      selectedCameraId.value = config.selectedCameraId || ''
      detectIntervalMs.value = config.detectIntervalMs || 500
      motionSensitivity.value = config.motionSensitivity || 30
      gestureCooldown.value = config.gestureCooldown || 3000
      if (config.gestureMappings) {
        config.gestureMappings.forEach(mapping => {
          const gesture = gestureList.value.find(g => g.id === mapping.gestureId)
          if (gesture) gesture.sceneId = mapping.sceneId
        })
      }
    }
  } catch { }

  if (isEnabled.value) {
    startGestureDetection()
  }
})

onUnmounted(() => {
  stopGestureDetection()
  localStorage.setItem('ai-gesture-config', JSON.stringify({
    isEnabled: isEnabled.value,
    selectedCameraId: selectedCameraId.value,
    detectIntervalMs: detectIntervalMs.value,
    motionSensitivity: motionSensitivity.value,
    gestureCooldown: gestureCooldown.value,
    gestureMappings: gestureList.value.map(g => ({
      gestureId: g.id,
      sceneId: g.sceneId
    }))
  }))
})
</script>

<style lang="scss" scoped>
$bg-panel: #181A20;
$bg-row: #1E2128;
$bg-row-hover: #252830;
$text-primary: #E2E8F0;
$text-secondary: #94A3B8;
$text-hint: #64748B;
$accent: #3B82F6;
$accent-light: #60A5FA;
$success: #10B981;
$danger: #EF4444;
$divider: #2A2E35;

.ai-gesture-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 12px;
  gap: 12px;
  overflow-y: auto;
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
    transform: scaleX(-1); // 镜像显示
  }

  .overlay-canvas {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    transform: scaleX(-1); // 镜像同步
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
      min-width: 70px;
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
