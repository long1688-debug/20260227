<template>
  <canvas
    ref="canvasRef"
    class="pose-skeleton-overlay"
    :width="width"
    :height="height"
  />
</template>

<script setup>
import { ref, watch, onMounted, nextTick } from 'vue'
import { COCO_KEYPOINTS, COCO_SKELETON } from '@/services/pose-rules'

const props = defineProps({
  keypoints: { type: Array, default: () => [] },
  width: { type: Number, default: 640 },
  height: { type: Number, default: 480 },
  showLabels: { type: Boolean, default: false },
  minConfidence: { type: Number, default: 0.3 },
})

const canvasRef = ref(null)

function draw() {
  const canvas = canvasRef.value
  if (!canvas) {return}
  const ctx = canvas.getContext('2d')
  ctx.clearRect(0, 0, canvas.width, canvas.height)

  if (!props.keypoints || props.keypoints.length < 17) {return}

  // 绘制骨架连线
  ctx.lineWidth = 2
  for (const [i, j] of COCO_SKELETON) {
    const kp1 = props.keypoints[i]
    const kp2 = props.keypoints[j]
    if (!kp1 || !kp2) {continue}
    if (kp1.confidence < props.minConfidence || kp2.confidence < props.minConfidence) {continue}

    ctx.strokeStyle = '#4ECDC4'
    ctx.beginPath()
    ctx.moveTo(kp1.x, kp1.y)
    ctx.lineTo(kp2.x, kp2.y)
    ctx.stroke()
  }

  // 绘制关键点
  for (let i = 0; i < props.keypoints.length && i < COCO_KEYPOINTS.length; i++) {
    const kp = props.keypoints[i]
    if (kp.confidence < props.minConfidence) {continue}

    const meta = COCO_KEYPOINTS[i]

    // 外圈
    ctx.fillStyle = meta.color
    ctx.beginPath()
    ctx.arc(kp.x, kp.y, 5, 0, Math.PI * 2)
    ctx.fill()

    // 内圈
    ctx.fillStyle = '#fff'
    ctx.beginPath()
    ctx.arc(kp.x, kp.y, 2, 0, Math.PI * 2)
    ctx.fill()

    // 标签
    if (props.showLabels) {
      ctx.fillStyle = '#333'
      ctx.font = '10px sans-serif'
      ctx.fillText(meta.label, kp.x + 7, kp.y - 7)
    }
  }
}

watch(() => props.keypoints, () => nextTick(draw), { deep: true })
onMounted(() => nextTick(draw))
</script>

<style scoped>
.pose-skeleton-overlay {
  position: absolute;
  top: 0;
  left: 0;
  pointer-events: none;
}
</style>
