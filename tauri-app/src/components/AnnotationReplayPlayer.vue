<template>
  <div class="annotation-replay-player">
    <div class="player-container">
      <!-- 视频画布 -->
      <canvas
        ref="canvasRef"
        class="video-canvas"
        :width="canvasWidth"
        :height="canvasHeight"
      />

      <!-- 播放控制 -->
      <div class="player-controls">
        <el-button
          size="small"
          @click="togglePlay"
        >
          {{ isPlaying ? '暂停' : '播放' }}
        </el-button>
        <el-slider
          v-model="progress"
          :min="0"
          :max="100"
          :step="0.1"
          :show-tooltip="false"
          style="flex: 1; margin: 0 12px;"
          @change="onProgressChange"
        />
        <span class="time-display">{{ currentTime }} / {{ totalTime }}</span>
        <el-select v-model="playbackSpeed" size="small" style="width: 80px;">
          <el-option label="0.5x" :value="0.5" />
          <el-option label="1x" :value="1" />
          <el-option label="2x" :value="2" />
          <el-option label="4x" :value="4" />
        </el-select>
      </div>

      <!-- 标注显示开关 -->
      <div class="annotation-toggles">
        <el-checkbox v-model="showDetections">目标检测框</el-checkbox>
        <el-checkbox v-model="showPoses">姿态关键点</el-checkbox>
        <el-checkbox v-model="showDeviations">偏差标记</el-checkbox>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, onUnmounted, watch } from 'vue'

const canvasRef = ref(null)
const canvasWidth = ref(640)
const canvasHeight = ref(480)
const isPlaying = ref(false)
const progress = ref(0)
const currentTime = ref('00:00')
const totalTime = ref('00:00')
const playbackSpeed = ref(1)
const showDetections = ref(true)
const showPoses = ref(true)
const showDeviations = ref(true)

const videoSegment = ref(null)
const annotations = ref([])
const currentFrameIndex = ref(0)
const animationFrameId = ref(null)
const lastFrameTime = ref(0)

function loadSegment(segment) {
  videoSegment.value = segment
  annotations.value = segment?.annotations || []
  currentFrameIndex.value = 0
  progress.value = 0

  if (segment) {
    const duration = segment.endTime - segment.startTime
    totalTime.value = formatTime(duration)
  }
}

function togglePlay() {
  isPlaying.value = !isPlaying.value
  if (isPlaying.value) {
    lastFrameTime.value = performance.now()
    renderLoop()
  } else {
    if (animationFrameId.value) {
      cancelAnimationFrame(animationFrameId.value)
    }
  }
}

function renderLoop() {
  if (!isPlaying.value) {return}

  const now = performance.now()
  const delta = (now - lastFrameTime.value) * playbackSpeed.value
  lastFrameTime.value = now

  if (videoSegment.value) {
    const duration = videoSegment.value.endTime - videoSegment.value.startTime
    const elapsed = (progress.value / 100) * duration + delta
    const newProgress = Math.min(100, (elapsed / duration) * 100)

    progress.value = newProgress
    currentTime.value = formatTime(elapsed)

    if (newProgress >= 100) {
      isPlaying.value = false
      return
    }

    renderFrame()
  }

  animationFrameId.value = requestAnimationFrame(renderLoop)
}

function renderFrame() {
  const canvas = canvasRef.value
  if (!canvas) {return}
  const ctx = canvas.getContext('2d')

  ctx.fillStyle = '#1a1a2e'
  ctx.fillRect(0, 0, canvas.width, canvas.height)

  if (showDetections.value) {
    renderDetections(ctx)
  }

  if (showPoses.value) {
    renderPoses(ctx)
  }

  if (showDeviations.value) {
    renderDeviations(ctx)
  }
}

function renderDetections(ctx) {
  const detections = annotations.value.filter(a => a.type === 'object_detection')
  detections.forEach(ann => {
    const det = ann.data
    if (!det) {return}

    const x = det.x || 0
    const y = det.y || 0
    const w = det.width || 0
    const h = det.height || 0
    const confidence = det.confidence || 0
    const label = det.class || det.objectClass || 'object'

    ctx.strokeStyle = getDetectionColor(label)
    ctx.lineWidth = confidence < 0.5 ? 1 : 2
    if (confidence < 0.5) {
      ctx.setLineDash([5, 5])
    } else {
      ctx.setLineDash([])
    }

    ctx.strokeRect(x, y, w, h)

    ctx.fillStyle = getDetectionColor(label)
    ctx.font = '12px sans-serif'
    ctx.fillText(`${label} ${(confidence * 100).toFixed(0)}%`, x, y - 5)

    ctx.setLineDash([])
  })
}

function renderPoses(ctx) {
  const poses = annotations.value.filter(a => a.type === 'pose_detection')
  poses.forEach(ann => {
    const keypoints = ann.data?.keypoints
    if (!keypoints) {return}

    const SKELETON = [
      [5, 7], [7, 9], [6, 8], [8, 10],
      [5, 6], [5, 11], [6, 12], [11, 12],
      [11, 13], [13, 15], [12, 14], [14, 16]
    ]

    ctx.lineWidth = 2
    SKELETON.forEach(([a, b]) => {
      const kpA = keypoints[a]
      const kpB = keypoints[b]
      if (kpA && kpB) {
        const confA = kpA[2] || 0
        const confB = kpB[2] || 0
        ctx.strokeStyle = confA > 0.5 && confB > 0.5 ? '#00ff00' : '#ff0000'
        ctx.beginPath()
        ctx.moveTo(kpA[0], kpA[1])
        ctx.lineTo(kpB[0], kpB[1])
        ctx.stroke()
      }
    })

    keypoints.forEach((kp, index) => {
      if (!kp) {return}
      const x = kp[0]
      const y = kp[1]
      const conf = kp[2] || 0
      ctx.fillStyle = conf > 0.5 ? '#00ff00' : '#ff0000'
      ctx.beginPath()
      ctx.arc(x, y, 3, 0, Math.PI * 2)
      ctx.fill()
    })
  })
}

function renderDeviations(ctx) {
  const deviations = annotations.value.filter(a => a.type === 'deviation')
  deviations.forEach(ann => {
    const dev = ann.data
    if (!dev) {return}

    const angle = dev.angle || 0
    const targetAngle = dev.targetAngle || 0
    const diff = Math.abs(angle - targetAngle)

    const color = diff < 10 ? '#00ff00' : diff < 30 ? '#ffff00' : '#ff0000'

    if (dev.direction) {
      ctx.strokeStyle = color
      ctx.lineWidth = 2
      ctx.beginPath()
      ctx.moveTo(dev.startX || 0, dev.startY || 0)
      ctx.lineTo(dev.endX || 0, dev.endY || 0)
      ctx.stroke()

      const arrowSize = 8
      const dx = (dev.endX || 0) - (dev.startX || 0)
      const dy = (dev.endY || 0) - (dev.startY || 0)
      const len = Math.sqrt(dx * dx + dy * dy)
      if (len > 0) {
        const ux = dx / len
        const uy = dy / len
        ctx.beginPath()
        ctx.moveTo(dev.endX || 0, dev.endY || 0)
        ctx.lineTo(
          (dev.endX || 0) - ux * arrowSize - uy * arrowSize,
          (dev.endY || 0) - uy * arrowSize + ux * arrowSize
        )
        ctx.moveTo(dev.endX || 0, dev.endY || 0)
        ctx.lineTo(
          (dev.endX || 0) - ux * arrowSize + uy * arrowSize,
          (dev.endY || 0) - uy * arrowSize - ux * arrowSize
        )
        ctx.stroke()
      }
    }

    if (dev.label) {
      ctx.fillStyle = color
      ctx.font = '11px sans-serif'
      ctx.fillText(dev.label, dev.startX || 10, (dev.startY || 10) - 10)
    }
  })
}

function getDetectionColor(label) {
  const colors = {
    person: '#ff6b6b',
    fire: '#ff0000',
    smoke: '#888888',
    test_tube: '#4ecdc4',
    beaker: '#45b7d1',
    dropper: '#f7dc6f',
    multimeter: '#bb8fce'
  }
  return colors[label] || '#ffa07a'
}

function formatTime(ms) {
  const seconds = Math.floor(ms / 1000)
  const mins = Math.floor(seconds / 60)
  const secs = seconds % 60
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
}

function onProgressChange() {
  if (videoSegment.value) {
    const duration = videoSegment.value.endTime - videoSegment.value.startTime
    const elapsed = (progress.value / 100) * duration
    currentTime.value = formatTime(elapsed)
    renderFrame()
  }
}

watch([showDetections, showPoses, showDeviations], () => {
  renderFrame()
})

onMounted(() => {
  renderFrame()
})

onUnmounted(() => {
  if (animationFrameId.value) {
    cancelAnimationFrame(animationFrameId.value)
  }
})

defineExpose({
  loadSegment
})
</script>

<style scoped>
.annotation-replay-player {
  padding: 12px;
}

.player-container {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.video-canvas {
  width: 100%;
  max-width: 640px;
  height: auto;
  background: #1a1a2e;
  border-radius: 8px;
}

.player-controls {
  display: flex;
  align-items: center;
  gap: 8px;
}

.time-display {
  font-size: 12px;
  color: #909399;
  white-space: nowrap;
}

.annotation-toggles {
  display: flex;
  gap: 16px;
  padding: 8px 0;
}
</style>
