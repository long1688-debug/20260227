<template>
  <div
    v-show="annotationEnabled"
    class="annotation-wrapper"
    @dblclick="handleWrapperDblClick"
  >
    <!-- 工具栏 -->
    <div class="annotation-toolbar">
      <!-- 画笔类工具 -->
      <div class="tool-group">
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'pen' }"
          type="button"
          title="自由画笔"
          @click="setTool('pen')"
        >
          <EditPen class="tool-icon" />
        </button>
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'highlighter' }"
          type="button"
          title="荧光笔"
          @click="setTool('highlighter')"
        >
          <svg
            class="tool-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M13 8l3-3 4 4-3 3" />
            <path d="M9 12l4 4" />
            <path d="M9 12l-4 4v3h3l4-4" />
          </svg>
        </button>
      </div>

      <div class="toolbar-divider" />

      <!-- 形状工具 -->
      <div class="tool-group">
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'arrow' }"
          type="button"
          title="箭头"
          @click="setTool('arrow')"
        >
          <svg
            class="tool-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M5 19l14-14" />
            <path d="M19 5h-6" />
            <path d="M19 5v6" />
          </svg>
        </button>
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'rectangle' }"
          type="button"
          title="矩形"
          @click="setTool('rectangle')"
        >
          <svg
            class="tool-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
          >
            <rect
              x="3.5"
              y="6"
              width="17"
              height="12"
              rx="1.5"
            />
          </svg>
        </button>
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'ellipse' }"
          type="button"
          title="椭圆"
          @click="setTool('ellipse')"
        >
          <svg
            class="tool-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
          >
            <ellipse
              cx="12"
              cy="12"
              rx="8.5"
              ry="6"
            />
          </svg>
        </button>
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'line' }"
          type="button"
          title="直线"
          @click="setTool('line')"
        >
          <svg
            class="tool-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
          >
            <path d="M5 19l14-14" />
          </svg>
        </button>
      </div>

      <div class="toolbar-divider" />

      <!-- 橡皮擦 -->
      <div class="tool-group">
        <button
          class="tool-btn"
          :class="{ active: currentTool === 'eraser' }"
          type="button"
          title="橡皮擦"
          @click="setTool('eraser')"
        >
          <svg
            class="tool-icon"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M7 21h13" />
            <path d="M3.5 14.5l6-6 8 8-3.5 3.5H7z" />
          </svg>
        </button>
      </div>

      <div class="toolbar-divider" />

      <!-- 颜色与粗细 -->
      <div class="style-group">
        <el-color-picker
          v-model="currentColor"
          size="small"
          :show-alpha="false"
          :disabled="currentTool === 'eraser'"
          title="选择颜色"
          class="color-picker"
        />
        <el-slider
          v-model="currentSize"
          :min="1"
          :max="15"
          :disabled="currentTool === 'eraser'"
          :show-input="false"
          :show-tooltip="false"
          class="size-slider"
        />
      </div>

      <div class="toolbar-divider" />

      <!-- 操作按钮 -->
      <div class="tool-group">
        <button
          class="tool-btn"
          type="button"
          :disabled="!canUndo"
          title="撤销 (Ctrl+Z)"
          @click="undo"
        >
          <RefreshLeft class="tool-icon" />
        </button>
        <button
          class="tool-btn danger"
          type="button"
          title="清空画布"
          @click="clearCanvas"
        >
          <Delete class="tool-icon" />
        </button>
        <button
          class="tool-btn success"
          type="button"
          title="保存为图片"
          @click="saveAsImage"
        >
          <Download class="tool-icon" />
        </button>
        <button
          class="tool-btn close"
          type="button"
          title="关闭批注"
          @click="toggleAnnotation"
        >
          <Close class="tool-icon" />
        </button>
      </div>
    </div>

    <!-- 画布 -->
    <canvas
      ref="canvasRef"
      class="annotation-canvas"
      :style="{ pointerEvents: annotationEnabled ? 'auto' : 'none' }"
      @mousedown="handleMouseDown"
      @mousemove="handleMouseMove"
      @mouseup="handleMouseUp"
      @mouseleave="handleMouseUp"
      @dblclick.stop="handleDoubleClick"
    />
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import { ElMessage } from 'element-plus'
import { useAnnotationStore } from '@/stores/annotationStore'
import { useVideoSync } from '@/composables/useVideoSync'
import { EditPen, RefreshLeft, Delete, Download, Close } from '@/components/icons'

const props = defineProps({
  width: {
    type: Number,
    default: 1920
  },
  height: {
    type: Number,
    default: 1080
  }
})

const emit = defineEmits(['double-click'])

const { currentLayout } = useVideoSync()
const annotationStore = useAnnotationStore()
const layoutAnnotations = ref({})
const canvasRef = ref(null)
const ctx = ref(null)
const isDrawing = ref(false)

// 工具栏状态（与 store 双向同步）
const currentColor = computed({
  get: () => annotationStore.color,
  set: (value) => annotationStore.setColor(value)
})
const currentSize = computed({
  get: () => annotationStore.size,
  set: (value) => annotationStore.setSize(value)
})

const annotationEnabled = computed(() => annotationStore.enabled)
const currentTool = computed(() => annotationStore.tool)
const canUndo = computed(() => annotationStore.strokeCount > 0)

// 画布坐标转换相关
const dpr = ref(window.devicePixelRatio || 1)
const scaleX = ref(1)
const scaleY = ref(1)
const offsetX = ref(0)
const offsetY = ref(0)

const setTool = (tool) => {
  annotationStore.setTool(tool)
}

const toggleAnnotation = () => {
  annotationStore.setEnabled(false)
  ElMessage.info('已关闭全局批注')
}

const initCanvas = () => {
  const canvas = canvasRef.value
  if (!canvas) {return}

  const container = canvas.parentElement
  if (!container) {return}

  const rect = container.getBoundingClientRect()

  // 检查容器是否可见（v-show 隐藏时 display 为 none，尺寸为 0）
  if (rect.width === 0 || rect.height === 0) {
    if (!annotationEnabled.value) {
      console.debug('[AnnotationCanvas] 批注未开启，容器隐藏，跳过初始化')
      return
    }

    const retryCount = (canvas._initRetryCount || 0) + 1
    canvas._initRetryCount = retryCount

    if (retryCount > 10) {
      console.error('[AnnotationCanvas] 容器尺寸为0，已达最大重试次数(10次)，停止重试')
      return
    }

    console.warn(`[AnnotationCanvas] 容器尺寸为0，100ms后重试 (第${retryCount}/10次)`)
    setTimeout(() => initCanvas(), 100)
    return
  }

  canvas._initRetryCount = 0

  dpr.value = window.devicePixelRatio || 1

  canvas.width = rect.width * dpr.value
  canvas.height = rect.height * dpr.value

  canvas.style.width = `${rect.width}px`
  canvas.style.height = `${rect.height}px`

  ctx.value = canvas.getContext('2d')
  if (!ctx.value) {return}

  ctx.value.lineCap = 'round'
  ctx.value.lineJoin = 'round'
  ctx.value.scale(dpr.value, dpr.value)

  console.log(`[AnnotationCanvas] 画布已初始化: ${canvas.width}x${canvas.height} (DPR: ${dpr.value})`)
  redrawAnnotations()
}

const redrawAnnotations = () => {
  if (!ctx.value) {return}

  ctx.value.clearRect(0, 0, canvasRef.value.width, canvasRef.value.height)

  annotationStore.strokes.forEach(stroke => {
    drawStroke(ctx.value, stroke)
  })

  // 绘制当前正在绘制的图形（形状工具使用）
  if (annotationStore.currentStroke) {
    drawStroke(ctx.value, annotationStore.currentStroke)
  }
}

const drawStroke = (context, stroke) => {
  context.strokeStyle = stroke.color
  context.fillStyle = stroke.color
  context.lineWidth = stroke.size

  switch (stroke.type) {
    case 'pen':
      drawPen(context, stroke)
      break
    case 'highlighter':
      drawHighlighter(context, stroke)
      break
    case 'arrow':
      drawArrow(context, stroke)
      break
    case 'rectangle':
      drawRectangle(context, stroke)
      break
    case 'ellipse':
      drawEllipse(context, stroke)
      break
    case 'line':
      drawLine(context, stroke)
      break
    case 'dashedLine':
      drawDashedLine(context, stroke)
      break
  }
}

// 绘制自由画笔
const drawPen = (context, stroke) => {
  if (stroke.points.length < 2) {return}

  context.globalCompositeOperation = 'source-over'
  context.beginPath()
  context.moveTo(stroke.points[0].x, stroke.points[0].y)

  for (let i = 1; i < stroke.points.length; i++) {
    context.lineTo(stroke.points[i].x, stroke.points[i].y)
  }
  context.stroke()
}

// 绘制荧光笔（半透明）
const drawHighlighter = (context, stroke) => {
  if (stroke.points.length < 2) {return}

  context.globalCompositeOperation = 'source-over'
  context.strokeStyle = stroke.color + '40' // 添加25%透明度
  context.lineWidth = stroke.size * 2
  context.beginPath()
  context.moveTo(stroke.points[0].x, stroke.points[0].y)

  for (let i = 1; i < stroke.points.length; i++) {
    context.lineTo(stroke.points[i].x, stroke.points[i].y)
  }
  context.stroke()
}

// 绘制箭头
const drawArrow = (context, stroke) => {
  if (!stroke.startPoint || !stroke.endPoint) {return}

  context.globalCompositeOperation = 'source-over'
  const { startPoint, endPoint } = stroke

  // 绘制主线
  context.beginPath()
  context.moveTo(startPoint.x, startPoint.y)
  context.lineTo(endPoint.x, endPoint.y)
  context.stroke()

  // 绘制箭头头部
  const angle = Math.atan2(endPoint.y - startPoint.y, endPoint.x - startPoint.x)
  const arrowLength = 15
  const arrowAngle = Math.PI / 6

  context.beginPath()
  context.moveTo(endPoint.x, endPoint.y)
  context.lineTo(
    endPoint.x - arrowLength * Math.cos(angle - arrowAngle),
    endPoint.y - arrowLength * Math.sin(angle - arrowAngle)
  )
  context.moveTo(endPoint.x, endPoint.y)
  context.lineTo(
    endPoint.x - arrowLength * Math.cos(angle + arrowAngle),
    endPoint.y - arrowLength * Math.sin(angle + arrowAngle)
  )
  context.stroke()
}

// 绘制矩形
const drawRectangle = (context, stroke) => {
  if (!stroke.startPoint || !stroke.endPoint) {return}

  context.globalCompositeOperation = 'source-over'
  const { startPoint, endPoint } = stroke

  const width = endPoint.x - startPoint.x
  const height = endPoint.y - startPoint.y

  context.beginPath()
  context.rect(startPoint.x, startPoint.y, width, height)
  context.stroke()
}

// 绘制椭圆
const drawEllipse = (context, stroke) => {
  if (!stroke.startPoint || !stroke.endPoint) {return}

  context.globalCompositeOperation = 'source-over'
  const { startPoint, endPoint } = stroke

  const centerX = (startPoint.x + endPoint.x) / 2
  const centerY = (startPoint.y + endPoint.y) / 2
  const radiusX = Math.abs(endPoint.x - startPoint.x) / 2
  const radiusY = Math.abs(endPoint.y - startPoint.y) / 2

  context.beginPath()
  context.ellipse(centerX, centerY, radiusX, radiusY, 0, 0, 2 * Math.PI)
  context.stroke()
}

// 绘制直线
const drawLine = (context, stroke) => {
  if (!stroke.startPoint || !stroke.endPoint) {return}

  context.globalCompositeOperation = 'source-over'
  const { startPoint, endPoint } = stroke

  context.beginPath()
  context.moveTo(startPoint.x, startPoint.y)
  context.lineTo(endPoint.x, endPoint.y)
  context.stroke()
}

// 绘制虚线
const drawDashedLine = (context, stroke) => {
  if (!stroke.startPoint || !stroke.endPoint) {return}

  context.globalCompositeOperation = 'source-over'
  const { startPoint, endPoint } = stroke

  context.setLineDash([10, 5]) // 虚线模式：10像素实线，5像素空白
  context.beginPath()
  context.moveTo(startPoint.x, startPoint.y)
  context.lineTo(endPoint.x, endPoint.y)
  context.stroke()
  context.setLineDash([]) // 恢复实线
}

const handleMouseDown = (e) => {
  if (!annotationEnabled.value) {return}

  isDrawing.value = true
  const canvas = canvasRef.value
  const rect = canvas.getBoundingClientRect()

  // 计算相对于 canvas 左上角的坐标（不考虑 DPR，因为 ctx.scale 已处理）
  const point = {
    x: e.clientX - rect.left,
    y: e.clientY - rect.top
  }

  if (currentTool.value === 'eraser') {
    annotationStore.eraseAt(point, currentSize.value)
    redrawAnnotations()
  } else {
    annotationStore.startStroke(point, currentColor.value, currentSize.value, currentTool.value)
  }
}

const handleMouseMove = (e) => {
  if (!isDrawing.value || !annotationEnabled.value) {return}

  const canvas = canvasRef.value
  const rect = canvas.getBoundingClientRect()

  // 计算相对于 canvas 左上角的坐标
  const point = {
    x: e.clientX - rect.left,
    y: e.clientY - rect.top
  }

  if (currentTool.value === 'eraser') {
    annotationStore.eraseAt(point, currentSize.value)
    redrawAnnotations()
  } else {
    annotationStore.continueStroke(point)
    redrawAnnotations()
  }
}

const handleMouseUp = () => {
  if (!isDrawing.value) {return}

  isDrawing.value = false
  annotationStore.finishStroke()
}

// 处理双击事件
const handleDoubleClick = (e) => {
  e.stopPropagation()
  emit('double-click', e)
}

// 处理包装器双击事件
const handleWrapperDblClick = (e) => {
  e.stopPropagation()
  emit('double-click', e)
}

// 撤销功能
const undo = () => {
  annotationStore.undo()
  redrawAnnotations()
  ElMessage.success('已撤销')
}

// 清空画布
const clearCanvas = () => {
  annotationStore.clear()
  redrawAnnotations()
  ElMessage.success('画布已清空')
}

// 保存为图片
const saveAsImage = () => {
  const canvas = canvasRef.value
  if (!canvas) {return}

  const link = document.createElement('a')
  link.download = `annotation_${Date.now()}.png`
  link.href = canvas.toDataURL('image/png')
  link.click()

  ElMessage.success('批注已保存为图片')
}

// 🎯 保存当前布局的批注
const layoutAnnotationsMap = ref({})  // 存储每个布局的批注

const saveCurrentLayoutAnnotation = () => {
  const layout = currentLayout.value
  if (layout) {
    layoutAnnotationsMap.value[layout] = annotationStore.getAnnotations()
    console.log(`[AnnotationCanvas] 已保存布局 ${layout} 的批注`)
  }
}

// 🎯 恢复当前布局的批注
const restoreLayoutAnnotation = () => {
  const layout = currentLayout.value
  if (layout && layoutAnnotationsMap.value[layout]) {
    annotationStore.setAnnotations(layoutAnnotationsMap.value[layout])
    redrawAnnotations()
    console.log(`[AnnotationCanvas] 已恢复布局 ${layout} 的批注`)
  }
}

// 监听布局变化，保存和恢复批注
watch(currentLayout, async (newLayout, oldLayout) => {
  if (oldLayout) {
    saveCurrentLayoutAnnotation()
  }
  await nextTick()
  restoreLayoutAnnotation()
})

// 当前组件的 props 或内部状态变化时重新初始化
watch([() => props.width, () => props.height], () => {
  initCanvas()
})

// 监听窗口resize
const handleResize = () => {
  initCanvas()
}

// Ctrl+Z 撤销快捷键
const handleKeydown = (e) => {
  if (!annotationEnabled.value) {return}
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
    e.preventDefault()
    undo()
  }
}

// 监听批注开关状态变化，重新初始化画布
watch(annotationEnabled, async (enabled) => {
  if (enabled) {
    await nextTick()
    initCanvas()
  }
})

onMounted(async () => {
  // 获取上下文
  await nextTick()
  if (canvasRef.value) {
    ctx.value = canvasRef.value.getContext('2d')
  }

  // 🎯 从持久化文件加载已保存的批注
  await annotationStore.loadFromDisk()

  // 初始化画布
  initCanvas()

  // 监听窗口大小变化
  window.addEventListener('resize', handleResize)
  window.addEventListener('keydown', handleKeydown)

  // 监听布局变化
  restoreLayoutAnnotation()
})

onUnmounted(() => {
  window.removeEventListener('resize', handleResize)
  window.removeEventListener('keydown', handleKeydown)
})
</script>

<style lang="scss" scoped>
.annotation-wrapper {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 10002;
}

.annotation-toolbar {
  position: absolute;
  bottom: 16px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  flex-wrap: nowrap;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: rgba(15, 23, 42, 0.94);
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 10px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(12px);
  pointer-events: auto;
  z-index: 10003;
  white-space: nowrap;
  width: max-content;
  max-width: calc(100% - 24px);

  .tool-group {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: 0 0 auto;
  }

  .tool-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    width: 32px;
    height: 32px;
    padding: 0;
    margin: 0;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 6px;
    color: #94A3B8;
    cursor: pointer;
    transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease;
    line-height: 1;
    outline: none;

    &:hover:not(:disabled) {
      background: rgba(255, 255, 255, 0.08);
      color: #E2E8F0;
    }

    &:disabled {
      opacity: 0.32;
      cursor: not-allowed;
    }

    &.active {
      background: #4F46E5;
      border-color: #6366F1;
      color: #FFFFFF;
    }

    &.danger {
      color: #EF4444;

      &:hover {
        background: rgba(239, 68, 68, 0.14);
        color: #F87171;
      }
    }

    &.success {
      color: #10B981;

      &:hover {
        background: rgba(16, 185, 129, 0.14);
        color: #34D399;
      }
    }

    &.close {
      color: #EF4444;

      &:hover {
        background: rgba(239, 68, 68, 0.18);
        color: #FCA5A5;
      }
    }
  }

  .tool-icon {
    width: 18px;
    height: 18px;
    display: block;
    flex: 0 0 auto;
  }

  .toolbar-divider {
    flex: 0 0 auto;
    width: 1px;
    height: 18px;
    background: rgba(255, 255, 255, 0.1);
    margin: 0 2px;
  }

  .style-group {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 0 0 auto;

    .color-picker {
      :deep(.el-color-picker__trigger) {
        width: 28px;
        height: 28px;
        padding: 2px;
        border-radius: 6px;
        border-color: rgba(255, 255, 255, 0.12);
      }

      :deep(.el-color-picker__color) {
        border-radius: 4px;
        border-color: transparent;
      }
    }

    .size-slider {
      width: 76px;
      flex: 0 0 auto;

      :deep(.el-slider__runway) {
        height: 4px;
        margin: 14px 0;
        background: rgba(255, 255, 255, 0.12);
      }

      :deep(.el-slider__bar) {
        height: 4px;
        background: #4F46E5;
      }

      :deep(.el-slider__button-wrapper) {
        width: 20px;
        height: 20px;
        top: -8px;
      }

      :deep(.el-slider__button) {
        width: 12px;
        height: 12px;
        border: 2px solid #4F46E5;
        background: #0F172A;
      }
    }
  }
}

.annotation-canvas {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  cursor: crosshair;
}

// 响应式设计
@media screen and (max-width: 900px) {
  .annotation-toolbar {
    bottom: 10px;
    gap: 4px;
    padding: 4px 8px;

    .style-group .size-slider {
      display: none;
    }
  }
}

@media screen and (max-width: 600px) {
  .annotation-toolbar {
    .tool-group:nth-of-type(2) {
      display: none;
    }
  }
}
</style>
