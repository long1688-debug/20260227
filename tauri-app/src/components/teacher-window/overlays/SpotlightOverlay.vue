<template>
  <div
    v-if="store.spotlight.enabled"
    ref="overlayRef"
    class="spotlight-overlay"
  >
    <div
      class="spotlight-outer-mask"
    />
    <div
      class="spotlight-container"
      :style="containerStyle"
      @mousedown="startDrag"
    >
      <div
        class="spotlight-inner-circle"
        :style="circleStyle"
      />
      <div
        class="spotlight-resize-handle"
        @mousedown.stop="startResize"
      >
        ⋮⋮
      </div>
    </div>
    <button
      class="spotlight-close"
      @click="store.toggleSpotlight(false)"
    >
      ✕
    </button>
    <div class="spotlight-controls">
      <span class="control-label">大小</span>
      <input
        v-model.number="localSize"
        type="range"
        min="50"
        max="400"
        class="size-slider"
        @input="updateSize"
      >
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue'
import { useAidToolsStore } from '@/stores/aidToolsStore'

const store = useAidToolsStore()
let sizeObserver = null

const overlayRef = ref(null)
const localSize = ref(store.spotlight.size)
const isDragging = ref(false)
const isResizing = ref(false)
const dragStartX = ref(0)
const dragStartY = ref(0)
const containerStartX = ref(0)
const containerStartY = ref(0)
const resizeStartX = ref(0)
const resizeStartSize = ref(0)

const overlayWidth = ref(0)
const overlayHeight = ref(0)

const updateOverlaySize = () => {
  // overlay 是 position:absolute 且跟随视频区域，父容器未布局完成时 rect 可能为 0，
  // 此时回退到窗口尺寸，避免百分比计算出现 NaN 导致聚光灯无法移动。
  if (overlayRef.value) {
    const rect = overlayRef.value.getBoundingClientRect()
    overlayWidth.value = rect.width > 0 ? rect.width : window.innerWidth
    overlayHeight.value = rect.height > 0 ? rect.height : window.innerHeight
  } else {
    overlayWidth.value = window.innerWidth
    overlayHeight.value = window.innerHeight
  }
}

const containerStyle = computed(() => {
  const x = store.spotlight.x * overlayWidth.value / 100 - store.spotlight.size / 2
  const y = store.spotlight.y * overlayHeight.value / 100 - store.spotlight.size / 2

  return {
    left: `${x}px`,
    top: `${y}px`,
    width: `${store.spotlight.size}px`,
    height: `${store.spotlight.size}px`
  }
})

const circleStyle = computed(() => {
  return {
    borderColor: store.spotlight.borderColor,
    borderWidth: `${store.spotlight.borderWidth}px`
  }
})

const startDrag = (event) => {
  isDragging.value = true
  dragStartX.value = event.clientX
  dragStartY.value = event.clientY
  containerStartX.value = store.spotlight.x * overlayWidth.value / 100 - store.spotlight.size / 2
  containerStartY.value = store.spotlight.y * overlayHeight.value / 100 - store.spotlight.size / 2

  document.addEventListener('mousemove', handleDrag)
  document.addEventListener('mouseup', stopDrag)
}

const handleDrag = (event) => {
  if (!isDragging.value) {return}

  const deltaX = event.clientX - dragStartX.value
  const deltaY = event.clientY - dragStartY.value

  let newX = containerStartX.value + deltaX + store.spotlight.size / 2
  let newY = containerStartY.value + deltaY + store.spotlight.size / 2

  newX = Math.max(store.spotlight.size / 2, Math.min(overlayWidth.value - store.spotlight.size / 2, newX))
  newY = Math.max(store.spotlight.size / 2, Math.min(overlayHeight.value - store.spotlight.size / 2, newY))

  store.updateSpotlight({
    x: (newX / overlayWidth.value) * 100,
    y: (newY / overlayHeight.value) * 100
  })
}

const stopDrag = () => {
  isDragging.value = false
  document.removeEventListener('mousemove', handleDrag)
  document.removeEventListener('mouseup', stopDrag)
}

const startResize = (event) => {
  isResizing.value = true
  resizeStartX.value = event.clientX
  resizeStartSize.value = store.spotlight.size

  document.addEventListener('mousemove', handleResize)
  document.addEventListener('mouseup', stopResize)
}

const handleResize = (event) => {
  if (!isResizing.value) {return}

  const deltaX = event.clientX - resizeStartX.value
  let newSize = resizeStartSize.value + deltaX * 2

  newSize = Math.max(50, Math.min(400, newSize))

  store.updateSpotlight({
    size: newSize
  })
  localSize.value = newSize
}

const stopResize = () => {
  isResizing.value = false
  document.removeEventListener('mousemove', handleResize)
  document.removeEventListener('mouseup', stopResize)
}

const updateSize = () => {
  store.updateSpotlight({
    size: localSize.value
  })
}

watch(() => store.spotlight.size, (val) => {
  localSize.value = val
})

// 组件启用（v-if 变为 true）后立即重新测量，确保初始尺寸有效；
// 同时监听容器尺寸变化（视频区域尺寸可能随布局调整）。
watch(() => store.spotlight.enabled, (val) => {
  if (val) {
    nextTick(() => updateOverlaySize())
  }
})

onMounted(() => {
  localSize.value = store.spotlight.size
  updateOverlaySize()
  window.addEventListener('resize', updateOverlaySize)
  if (typeof ResizeObserver !== 'undefined' && overlayRef.value) {
    sizeObserver = new ResizeObserver(() => updateOverlaySize())
    sizeObserver.observe(overlayRef.value)
  }
})

onUnmounted(() => {
  document.removeEventListener('mousemove', handleDrag)
  document.removeEventListener('mouseup', stopDrag)
  document.removeEventListener('mousemove', handleResize)
  document.removeEventListener('mouseup', stopResize)
  window.removeEventListener('resize', updateOverlaySize)
  if (sizeObserver) {
    sizeObserver.disconnect()
    sizeObserver = null
  }
})

onUnmounted(() => {
  document.removeEventListener('mousemove', handleDrag)
  document.removeEventListener('mouseup', stopDrag)
  document.removeEventListener('mousemove', handleResize)
  document.removeEventListener('mouseup', stopResize)
  window.removeEventListener('resize', updateOverlaySize)
})
</script>

<style scoped>
.spotlight-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 99999;
}

.spotlight-outer-mask {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background: rgba(0, 0, 0, 0.9);
}

.spotlight-container {
  position: absolute;
  pointer-events: auto;
  cursor: move;
}

.spotlight-inner-circle {
  width: 100%;
  height: 100%;
  border-radius: 50%;
  border-style: solid;
  box-shadow: 0 0 20px rgba(255, 215, 0, 0.5),
              inset 0 0 20px rgba(255, 255, 255, 0.1);
  background: radial-gradient(circle, rgba(255,255,255,0.1) 0%, transparent 70%);
}

.spotlight-resize-handle {
  position: absolute;
  right: -10px;
  bottom: -10px;
  width: 44px;
  height: 44px;
  background: rgba(255, 215, 0, 0.8);
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 16px;
  color: var(--oem-panel-bg, #0A0F18);
  cursor: nwse-resize;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);
  user-select: none;
}

.spotlight-close {
  position: absolute;
  top: 20px;
  right: 20px;
  background: rgba(0, 0, 0, 0.8);
  border: 1px solid rgba(255, 255, 255, 0.3);
  color: white;
  cursor: pointer;
  font-size: 14px;
  padding: 10px 16px;
  border-radius: 6px;
  pointer-events: auto;
  transition: all 0.2s;
  min-height: 44px;
}

.spotlight-close:hover {
  background: rgba(255, 107, 107, 0.9);
  border-color: rgba(255, 107, 107, 1);
}

.spotlight-controls {
  position: absolute;
  bottom: 20px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 10px;
  background: rgba(0, 0, 0, 0.8);
  padding: 8px 16px;
  border-radius: 8px;
  pointer-events: auto;
}

.control-label {
  color: var(--oem-text, #D6DFE9);
  font-size: 12px;
}

.size-slider {
  width: 120px;
  height: 8px;
  -webkit-appearance: none;
  appearance: none;
  background: #2E3A4E;
  border-radius: 4px;
  outline: none;
}

.size-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 24px;
  height: 24px;
  background: #FFD700;
  border-radius: 50%;
  cursor: pointer;
}

.size-slider::-moz-range-thumb {
  width: 24px;
  height: 24px;
  background: #FFD700;
  border-radius: 50%;
  cursor: pointer;
  border: none;
}
</style>
