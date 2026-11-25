<template>
  <div
    class="region-selector-overlay"
    @click.self="onCancel"
  >
    <div class="region-selector-dialog">
      <div class="selector-header">
        <h4>📐 设置跟踪区域</h4>
        <button
          class="close-btn"
          @click="onCancel"
        >
          ✕
        </button>
      </div>
      <p class="selector-hint">
        {{ hasRegion ? '拖拽矩形调整位置，拖拽边框调整大小' : '在画面上拖拽绘制跟踪区域' }}
      </p>
      <div
        ref="canvasRef"
        class="selector-canvas"
        @mousedown="onMouseDown"
        @mousemove="onMouseMove"
        @mouseup="onMouseUp"
        @mouseleave="onMouseUp"
      >
        <!-- 视频画面：只显示浏览器可播放的 HTTP(S) URL，RTSP 浏览器无法直接播放 -->
        <img
          v-if="activeVideoUrl && !videoError"
          :src="activeVideoUrl"
          class="video-element"
          alt="视频流"
          @error="videoError = true"
        >
        <div
          v-else
          class="video-placeholder"
        >
          <!-- 棋盘格背景，便于感知画面边界 -->
          <div class="grid-background" />
          <span class="placeholder-text">
            {{
              !videoSource ? '未选择设备' :
              videoError ? '视频流加载失败' :
              '请在主预览区开启视频后再设置区域'
            }}
          </span>
        </div>

        <!-- 遮罩层：区域外变暗 -->
        <div
          class="overlay-mask"
          :style="maskStyle"
        />

        <!-- 已绘制的区域矩形 -->
        <div
          v-if="hasRegion"
          class="region-rect"
          :style="rectStyle"
          @mousedown.stop="onRectMouseDown"
        >
          <!-- 拖拽手柄 -->
          <div
            v-for="handle in resizeHandles"
            :key="handle.position"
            class="resize-handle"
            :class="'handle-' + handle.position"
            :style="handle.style"
            @mousedown.stop="onHandleMouseDown(handle.position, $event)"
          />
        </div>
      </div>

      <div class="selector-footer">
        <div class="region-info">
          <span v-if="hasRegion">
            X: {{ currentRegion.x }}%  Y: {{ currentRegion.y }}%
            W: {{ currentRegion.width }}%  H: {{ currentRegion.height }}%
          </span>
        </div>
        <div class="selector-actions">
          <button
            class="btn btn-secondary"
            @click="onCancel"
          >
            取消
          </button>
          <button
            class="btn btn-info"
            @click="onReset"
          >
            恢复全屏
          </button>
          <button
            class="btn btn-primary"
            :disabled="!hasRegion"
            @click="onConfirm"
          >
            确认
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'

const props = defineProps({
  initialRegion: {
    type: Object,
    default: () => ({ x: 0, y: 0, width: 100, height: 100 })
  },
  videoSource: {
    type: Object,
    default: null
  }
})

const emit = defineEmits(['confirm', 'cancel'])

const canvasRef = ref(null)
const currentRegion = ref({ ...props.initialRegion })
const videoError = ref(false)
const activeVideoUrl = ref(null)
const hasRegion = computed(() => currentRegion.value.width > 0 && currentRegion.value.height > 0)

// 视频流URL：优先复用已有 LowLatencyPlayer 的 MJPEG 流
const videoUrl = computed(() => {
  const src = props.videoSource
  if (!src) {return null}
  // 复用已有 LowLatencyPlayer 的 MJPEG URL（避免额外 RTSP 连接）
  if (src._lowLatencyPlayer?.getMjpegUrl) {
    return src._lowLatencyPlayer.getMjpegUrl()
  }
  // 备选：直接使用 streamUrl/rtspUrl（如果前端能直接显示）
  return src.streamUrl || src.rtspUrl || src.url || null
})

// 轮询检测视频流是否就绪（因为 LowLatencyPlayer 是异步初始化的）
let videoCheckTimer = null
function checkVideoUrl() {
  const url = videoUrl.value
  if (url && url !== activeVideoUrl.value) {
    activeVideoUrl.value = url
    videoError.value = false
  }
}

onMounted(() => {
  checkVideoUrl()
  videoCheckTimer = setInterval(checkVideoUrl, 500)
})

onUnmounted(() => {
  clearInterval(videoCheckTimer)
})

// 监听 videoSource 引用变化
watch(() => props.videoSource, () => {
  videoError.value = false
  checkVideoUrl()
}, { immediate: true })

// 拖拽状态
const isDrawing = ref(false)
const isDragging = ref(false)
const isResizing = ref(false)
const resizeHandle = ref('')
const dragStart = ref({ x: 0, y: 0 })
const regionStart = ref({ x: 0, y: 0, width: 0, height: 0 })

// 样式计算
const rectStyle = computed(() => {
  const r = currentRegion.value
  return {
    left: r.x + '%',
    top: r.y + '%',
    width: r.width + '%',
    height: r.height + '%'
  }
})

const maskStyle = computed(() => {
  if (!hasRegion.value) {return { display: 'none' }}
  const r = currentRegion.value
  // CSS clip-path 或 4 个遮罩块实现区域外变暗
  // 使用 polygon 遮罩：矩形外区域
  return {
    clipPath: `polygon(
      0% 0%,
      100% 0%,
      100% 100%,
      0% 100%,
      0% ${r.y + r.height}%,
      ${r.x}% ${r.y + r.height}%,
      ${r.x}% ${r.y}%,
      ${r.x + r.width}% ${r.y}%,
      ${r.x + r.width}% ${r.y + r.height}%,
      ${r.x}% ${r.y + r.height}%,
      ${r.x}% ${r.y + r.height}%,
      0% ${r.y + r.height}%
    )`
  }
})

// 调整大小手柄
const resizeHandles = computed(() => {
  const positions = [
    { position: 'nw', style: { left: '-4px', top: '-4px', cursor: 'nw-resize' } },
    { position: 'n', style: { left: '50%', top: '-4px', marginLeft: '-4px', cursor: 'n-resize' } },
    { position: 'ne', style: { right: '-4px', top: '-4px', cursor: 'ne-resize' } },
    { position: 'w', style: { left: '-4px', top: '50%', marginTop: '-4px', cursor: 'w-resize' } },
    { position: 'e', style: { right: '-4px', top: '50%', marginTop: '-4px', cursor: 'e-resize' } },
    { position: 'sw', style: { left: '-4px', bottom: '-4px', cursor: 'sw-resize' } },
    { position: 's', style: { left: '50%', bottom: '-4px', marginLeft: '-4px', cursor: 's-resize' } },
    { position: 'se', style: { right: '-4px', bottom: '-4px', cursor: 'se-resize' } }
  ]
  return positions
})

// 辅助函数：获取鼠标在canvas中的相对百分比坐标
function getMousePercent(event) {
  const rect = canvasRef.value.getBoundingClientRect()
  const x = ((event.clientX - rect.left) / rect.width) * 100
  const y = ((event.clientY - rect.top) / rect.height) * 100
  return { x: Math.max(0, Math.min(100, x)), y: Math.max(0, Math.min(100, y)) }
}

// 鼠标按下：开始绘制或拖拽
function onMouseDown(event) {
  if (event.target.closest('.region-rect') || event.target.closest('.resize-handle')) {return}

  const pos = getMousePercent(event)
  isDrawing.value = true
  dragStart.value = pos
  currentRegion.value = { x: pos.x, y: pos.y, width: 0, height: 0 }
}

// 拖拽矩形（移动位置）
function onRectMouseDown(event) {
  if (isResizing.value) {return}
  isDragging.value = true
  dragStart.value = getMousePercent(event)
  regionStart.value = { ...currentRegion.value }
}

// 调整大小手柄按下
function onHandleMouseDown(position, event) {
  isResizing.value = true
  resizeHandle.value = position
  dragStart.value = getMousePercent(event)
  regionStart.value = { ...currentRegion.value }
}

// 鼠标移动
function onMouseMove(event) {
  const pos = getMousePercent(event)

  if (isDrawing.value) {
    const x = Math.min(dragStart.value.x, pos.x)
    const y = Math.min(dragStart.value.y, pos.y)
    const width = Math.abs(pos.x - dragStart.value.x)
    const height = Math.abs(pos.y - dragStart.value.y)
    currentRegion.value = { x, y, width, height }
  } else if (isDragging.value) {
    const dx = pos.x - dragStart.value.x
    const dy = pos.y - dragStart.value.y
    let newX = regionStart.value.x + dx
    let newY = regionStart.value.y + dy
    // 边界限制
    newX = Math.max(0, Math.min(100 - regionStart.value.width, newX))
    newY = Math.max(0, Math.min(100 - regionStart.value.height, newY))
    currentRegion.value = {
      ...currentRegion.value,
      x: newX,
      y: newY
    }
  } else if (isResizing.value) {
    const dx = pos.x - dragStart.value.x
    const dy = pos.y - dragStart.value.y
    let { x, y, width, height } = regionStart.value

    switch (resizeHandle.value) {
      case 'e':
        width = Math.max(5, Math.min(100 - x, regionStart.value.width + dx))
        break
      case 'w':
        const newWidthW = Math.max(5, Math.min(regionStart.value.x + regionStart.value.width - 5, regionStart.value.width - dx))
        x = regionStart.value.x + (regionStart.value.width - newWidthW)
        width = newWidthW
        break
      case 's':
        height = Math.max(5, Math.min(100 - y, regionStart.value.height + dy))
        break
      case 'n':
        const newHeightN = Math.max(5, Math.min(regionStart.value.y + regionStart.value.height - 5, regionStart.value.height - dy))
        y = regionStart.value.y + (regionStart.value.height - newHeightN)
        height = newHeightN
        break
      case 'se':
        width = Math.max(5, Math.min(100 - x, regionStart.value.width + dx))
        height = Math.max(5, Math.min(100 - y, regionStart.value.height + dy))
        break
      case 'sw':
        {
          const newWidthSw = Math.max(5, Math.min(regionStart.value.x + regionStart.value.width - 5, regionStart.value.width - dx))
          x = regionStart.value.x + (regionStart.value.width - newWidthSw)
          width = newWidthSw
          height = Math.max(5, Math.min(100 - y, regionStart.value.height + dy))
        }
        break
      case 'ne':
        {
          const newHeightNe = Math.max(5, Math.min(regionStart.value.y + regionStart.value.height - 5, regionStart.value.height - dy))
          y = regionStart.value.y + (regionStart.value.height - newHeightNe)
          height = newHeightNe
          width = Math.max(5, Math.min(100 - x, regionStart.value.width + dx))
        }
        break
      case 'nw':
        {
          const newWidthNw = Math.max(5, Math.min(regionStart.value.x + regionStart.value.width - 5, regionStart.value.width - dx))
          x = regionStart.value.x + (regionStart.value.width - newWidthNw)
          width = newWidthNw
          const newHeightNw = Math.max(5, Math.min(regionStart.value.y + regionStart.value.height - 5, regionStart.value.height - dy))
          y = regionStart.value.y + (regionStart.value.height - newHeightNw)
          height = newHeightNw
        }
        break
    }

    currentRegion.value = { x, y, width, height }
  }
}

// 鼠标释放
function onMouseUp() {
  if (isDrawing.value) {
    // 绘制结束，如果区域太小则清除
    if (currentRegion.value.width < 2 || currentRegion.value.height < 2) {
      currentRegion.value = { x: 0, y: 0, width: 0, height: 0 }
    }
  }
  isDrawing.value = false
  isDragging.value = false
  isResizing.value = false
  resizeHandle.value = ''
}

// 操作按钮
function onConfirm() {
  if (!hasRegion.value) {return}
  emit('confirm', { ...currentRegion.value })
}

function onCancel() {
  emit('cancel')
}

function onReset() {
  currentRegion.value = { x: 0, y: 0, width: 100, height: 100 }
}
</script>

<style scoped>
.region-selector-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.7);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.region-selector-dialog {
  background: var(--oem-app-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 12px;
  padding: 20px;
  width: 640px;
  max-width: 90vw;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6);
}

.selector-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}

.selector-header h4 {
  margin: 0;
  color: var(--oem-text, #D6DFE9);
  font-size: 16px;
  font-weight: 600;
}

.close-btn {
  background: none;
  border: none;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 18px;
  cursor: pointer;
  padding: 4px;
}

.close-btn:hover {
  color: var(--oem-text, #D6DFE9);
}

.selector-hint {
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 12px;
  margin: 0 0 12px 0;
}

.selector-canvas {
  position: relative;
  width: 100%;
  aspect-ratio: 16 / 9;
  background: var(--oem-canvas-bg, #060A10);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  overflow: hidden;
  cursor: crosshair;
  user-select: none;
}

.video-element {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}

.video-placeholder {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--oem-border, #1B2432);
  font-size: 14px;
  overflow: hidden;
}

.grid-background {
  position: absolute;
  inset: 0;
  background-image:
    linear-gradient(rgba(255,255,255,0.03) 1px, transparent 1px),
    linear-gradient(90deg, rgba(255,255,255,0.03) 1px, transparent 1px);
  background-size: 40px 40px;
  background-color: var(--oem-canvas-bg, #060A10);
}

.placeholder-text {
  position: relative;
  z-index: 1;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 14px;
}

.video-placeholder .placeholder-text {
  text-align: center;
  max-width: 80%;
}

.overlay-mask {
  position: absolute;
  inset: 0;
  background: rgba(0, 0, 0, 0.5);
  pointer-events: none;
}

.region-rect {
  position: absolute;
  border: 2px solid var(--oem-primary, #3B82F6);
  background: rgba(59, 130, 246, 0.15);
  cursor: move;
  box-sizing: border-box;
}

.resize-handle {
  position: absolute;
  width: 8px;
  height: 8px;
  background: var(--oem-primary, #3B82F6);
  border: 1px solid #fff;
  border-radius: 50%;
  z-index: 10;
}

.resize-handle:hover {
  background: #60A5FA;
  transform: scale(1.2);
}

.selector-footer {
  margin-top: 16px;
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.region-info {
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 12px;
  font-family: monospace;
}

.selector-actions {
  display: flex;
  gap: 8px;
}

.btn {
  padding: 8px 16px;
  border: none;
  border-radius: 6px;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.2s;
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.btn-primary {
  background: var(--oem-primary, #3B82F6);
  color: #fff;
}

.btn-primary:hover:not(:disabled) {
  background: #2563EB;
}

.btn-secondary {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  color: var(--oem-text, #D6DFE9);
}

.btn-secondary:hover {
  background: var(--oem-hover, #16202E);
}

.btn-info {
  background: transparent;
  border: 1px solid var(--oem-primary, #3B82F6);
  color: var(--oem-primary, #3B82F6);
}
</style>
