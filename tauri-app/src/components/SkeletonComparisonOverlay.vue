<template>
  <canvas
    ref="canvasRef"
    class="skeleton-comparison-overlay"
    :width="width"
    :height="height"
  />
</template>

<script setup>
import { ref, watch, onMounted, nextTick } from 'vue'
import { COCO_KEYPOINTS, COCO_SKELETON } from '@/services/pose-rules'

const props = defineProps({
  currentKeypoints: {
    type: Array,
    default: () => []
  },
  standardKeypoints: {
    type: Array,
    default: () => []
  },
  deviationDetails: {
    type: Array,
    default: () => []
  },
  width: {
    type: Number,
    default: 640
  },
  height: {
    type: Number,
    default: 480
  },
  showStandard: {
    type: Boolean,
    default: true
  },
  showCurrent: {
    type: Boolean,
    default: true
  },
  minConfidence: {
    type: Number,
    default: 0.3
  }
})

const canvasRef = ref(null)

function draw() {
  const canvas = canvasRef.value
  if (!canvas) {
    return
  }
  const ctx = canvas.getContext('2d')
  ctx.clearRect(0, 0, canvas.width, canvas.height)

  // 绘制标准骨骼（半透明）
  if (props.showStandard && props.standardKeypoints.length >= 17) {
    drawSkeleton(ctx, props.standardKeypoints, 'rgba(78, 205, 196, 0.4)', 'rgba(78, 205, 196, 0.6)')
  }

  // 绘制当前骨骼（高亮）
  if (props.showCurrent && props.currentKeypoints.length >= 17) {
    drawSkeleton(ctx, props.currentKeypoints, '#FF6B6B', '#FFFFFF')
  }

  // 绘制偏差连线
  if (props.currentKeypoints.length >= 17 && props.standardKeypoints.length >= 17) {
    drawDeviationLines(ctx)
  }

  // 绘制偏差标注
  if (props.deviationDetails && props.deviationDetails.length > 0) {
    drawDeviationLabels(ctx)
  }
}

function drawSkeleton(ctx, keypoints, lineColor, pointColor) {
  // 绘制骨架连线
  ctx.lineWidth = 2
  ctx.strokeStyle = lineColor

  for (const [i, j] of COCO_SKELETON) {
    const kp1 = keypoints[i]
    const kp2 = keypoints[j]

    if (!kp1 || !kp2) {
      continue
    }

    if (kp1.confidence < props.minConfidence || kp2.confidence < props.minConfidence) {
      continue
    }

    ctx.beginPath()
    ctx.moveTo(kp1.x, kp1.y)
    ctx.lineTo(kp2.x, kp2.y)
    ctx.stroke()
  }

  // 绘制关键点
  for (let i = 0; i < keypoints.length && i < COCO_KEYPOINTS.length; i++) {
    const kp = keypoints[i]

    if (kp.confidence < props.minConfidence) {
      continue
    }

    // 外圈
    ctx.fillStyle = pointColor
    ctx.beginPath()
    ctx.arc(kp.x, kp.y, 4, 0, Math.PI * 2)
    ctx.fill()

    // 内圈
    ctx.fillStyle = lineColor
    ctx.beginPath()
    ctx.arc(kp.x, kp.y, 2, 0, Math.PI * 2)
    ctx.fill()
  }
}

function drawDeviationLines(ctx) {
  // 为每个关键点绘制连线，显示当前位置与标准位置的偏差
  for (let i = 0; i < Math.min(props.currentKeypoints.length, props.standardKeypoints.length); i++) {
    const currentKp = props.currentKeypoints[i]
    const standardKp = props.standardKeypoints[i]

    if (
      !currentKp ||
      !standardKp ||
      currentKp.confidence < props.minConfidence ||
      standardKp.confidence < 0.5
    ) {
      continue
    }

    // 绘制偏差连线
    ctx.strokeStyle = 'rgba(255, 255, 0, 0.6)'
    ctx.lineWidth = 1
    ctx.setLineDash([4, 4])
    ctx.beginPath()
    ctx.moveTo(currentKp.x, currentKp.y)
    ctx.lineTo(standardKp.x, standardKp.y)
    ctx.stroke()
    ctx.setLineDash([])

    // 在连线中点显示偏差值
    const midX = (currentKp.x + standardKp.x) / 2
    const midY = (currentKp.y + standardKp.y) / 2
    const dx = Math.abs(currentKp.x - standardKp.x)
    const dy = Math.abs(currentKp.y - standardKp.y)
    const distance = Math.sqrt(dx * dx + dy * dy)

    if (distance > 5) {
      ctx.fillStyle = '#FFD700'
      ctx.font = '10px sans-serif'
      ctx.textAlign = 'center'
      ctx.fillText(distance.toFixed(0), midX, midY - 5)
    }
  }
}

function drawDeviationLabels(ctx) {
  // 创建关键点名称到索引的映射
  const nameToIndex = {}
  COCO_KEYPOINTS.forEach((kp, idx) => {
    nameToIndex[kp.name] = idx
  })

  // 为严重偏差绘制标注
  const criticalDeviations = props.deviationDetails.filter(
    d => d.severity === 'critical' || d.severity === 'high'
  )

  for (const deviation of criticalDeviations.slice(0, 3)) {
    const kpName = deviation.keypointName
    const idx = nameToIndex[kpName]

    if (idx === undefined || !props.currentKeypoints[idx]) {
      continue
    }

    const kp = props.currentKeypoints[idx]

    if (kp.confidence < props.minConfidence) {
      continue
    }

    // 绘制偏差标注框
    const label = `${deviation.deviationType === 'angle' ? deviation.deviation.toFixed(1) + '°' : deviation.deviation.toFixed(0) + 'px'}`
    const color = deviation.severity === 'critical' ? '#FF6B6B' : '#FFA07A'

    ctx.fillStyle = 'rgba(0, 0, 0, 0.7)'
    ctx.strokeStyle = color
    ctx.lineWidth = 2

    const boxWidth = 60
    const boxHeight = 20
    const boxX = kp.x - boxWidth / 2
    const boxY = kp.y - 25

    ctx.beginPath()
    ctx.roundRect(boxX, boxY, boxWidth, boxHeight, 4)
    ctx.fill()
    ctx.stroke()

    ctx.fillStyle = color
    ctx.font = 'bold 10px sans-serif'
    ctx.textAlign = 'center'
    ctx.textBaseline = 'middle'
    ctx.fillText(label, kp.x, boxY + boxHeight / 2)
  }
}

watch(() => [props.currentKeypoints, props.standardKeypoints, props.deviationDetails], () => {
  nextTick(draw)
}, { deep: true })

onMounted(() => {
  nextTick(draw)
})
</script>

<style scoped>
.skeleton-comparison-overlay {
  position: absolute;
  top: 0;
  left: 0;
  pointer-events: none;
  z-index: 10;
}
</style>
