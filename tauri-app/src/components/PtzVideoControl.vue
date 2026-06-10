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
    <slot></slot>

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

    <div class="ptz-cursor-hint" v-if="ptzEnabled && !isDrawing">
      <span>点击移动云台 | 左→右放大 | 右→左缩小</span>
    </div>

    <div class="ptz-status" v-if="statusMessage">
      {{ statusMessage }}
    </div>
  </div>
</template>

<script setup>import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
const props = defineProps({
 deviceId: {
 type: String,
 default: ''
 },
 ptzEnabled: {
 type: Boolean,
 default: true
 },
 hfov: {
 type: Number,
 default: 120
 },
 vfov: {
 type: Number,
 default: 90
 },
 minZoom: {
 type: Number,
 default: 1
 },
 maxZoom: {
 type: Number,
 default: 10
 },
 sensitivity: {
 type: Number,
 default: 1.0
 }
});
const emit = defineEmits(['ptz-move', 'ptz-zoom', 'error']);
const containerRef = ref(null);
const videoWidth = ref(640);
const videoHeight = ref(480);
const isDrawing = ref(false);
const showSelection = ref(false);
const startPoint = ref(null);
const currentPoint = ref(null);
const clickPoint = ref(null);
const isZoomOut = ref(false);
const statusMessage = ref('');
const isBusy = ref(false);
const selectionRect = computed(() => {
 if (!startPoint.value || !currentPoint.value)
 return null;
 const x = Math.min(startPoint.value.x, currentPoint.value.x);
 const y = Math.min(startPoint.value.y, currentPoint.value.y);
 const width = Math.abs(currentPoint.value.x - startPoint.value.x);
 const height = Math.abs(currentPoint.value.y - startPoint.value.y);
 return { x, y, width, height };
});
const dragDirection = computed(() => {
 if (!startPoint.value || !currentPoint.value)
 return 0;
 return currentPoint.value.x - startPoint.value.x;
});
function onMouseDown(e) {
 if (!props.ptzEnabled || !props.deviceId)
 return;
 if (e.button !== 0)
 return;
 const rect = getContainerRect();
 const x = e.clientX - rect.left;
 const y = e.clientY - rect.top;
 startPoint.value = { x, y };
 currentPoint.value = { x, y };
 isDrawing.value = true;
 showSelection.value = true;
 isZoomOut.value = false;
}
function onMouseMove(e) {
 if (!isDrawing.value)
 return;
 const rect = getContainerRect();
 const x = e.clientX - rect.left;
 const y = e.clientY - rect.top;
 currentPoint.value = { x, y };
}
function onMouseUp(e) {
  if (!props.ptzEnabled || !props.deviceId)
    return;
  if (!isDrawing.value)
    return;
  isDrawing.value = false;
  if (!startPoint.value) {
    return;
  }
  const endPoint = currentPoint.value || startPoint.value;
  const dragDist = Math.sqrt(
    Math.pow(endPoint.x - startPoint.value.x, 2) +
    Math.pow(endPoint.y - startPoint.value.y, 2)
  );
  if (dragDist < 10) {
    const rect = getContainerRect();
    const x = startPoint.value.x;
    const y = startPoint.value.y;
    clickPoint.value = { x, y };
    setTimeout(() => {
      clickPoint.value = null;
    }, 300);
    const normX = x / rect.width;
    const normY = y / rect.height;
 handleClickMove(normX, normY);
 }
 else if (selectionRect.value && selectionRect.value.width > 20 && selectionRect.value.height > 20) {
 isZoomOut.value = dragDirection.value < 0;
 handleFrameZoom();
 }
 else {
 showStatus('画框太小，请重新选择', true);
 }
 setTimeout(() => {
 showSelection.value = false;
 startPoint.value = null;
 currentPoint.value = null;
 isZoomOut.value = false;
 }, 500);
}
function getContainerRect() {
 const container = containerRef.value;
 if (!container) {
 return { left: 0, top: 0, width: videoWidth.value, height: videoHeight.value };
 }
 return container.getBoundingClientRect();
}
async function handleClickMove(normX, normY) {
 if (isBusy.value)
 return;
 isBusy.value = true;
 try {
 const pan = normX * 2 - 1;
 const tilt = 1 - normY * 2;
 emit('ptz-move', {
 deviceId: props.deviceId,
 pan,
 tilt,
 hfov: props.hfov,
 vfov: props.vfov
 });
 showStatus(`云台移动到位置: Pan=${pan.toFixed(2)}, Tilt=${tilt.toFixed(2)}`);
 }
 catch (err) {
 showStatus('云台控制失败: ' + err.message, true);
 emit('error', err);
 }
 finally {
 setTimeout(() => {
 isBusy.value = false;
 }, 500);
 }
}
async function handleFrameZoom() {
 if (!selectionRect.value || isBusy.value)
 return;
 isBusy.value = true;
 const rect = selectionRect.value;
 const W = videoWidth.value;
 const H = videoHeight.value;
 const cx = (rect.x + rect.width / 2) / W;
 const cy = (rect.y + rect.height / 2) / H;
 const pan = cx * 2 - 1;
 const tilt = 1 - cy * 2;
 let zoom;
 const boxArea = rect.width * rect.height;
 const totalArea = W * H;
 const areaRatio = boxArea / totalArea;
 if (isZoomOut.value) {
 // 从右往左划框缩小：框越大缩小越少，框越小缩小越多
 // 映射：大框(areaRatio大) → zoom接近1(不缩小)，小框(areaRatio小) → zoom接近minZoom
 const normalizedZoom = Math.max(0.05, 1 - areaRatio * 2);
 zoom = props.minZoom + (1 - normalizedZoom) * (props.minZoom - 1);
 }
 else {
 // 从左往右划框放大：框越大放大越少，框越小放大越多
 // 映射：大框(areaRatio大) → zoom接近1(不放大)，小框(areaRatio小) → zoom接近maxZoom
 const normalizedZoom = Math.min(1, (1 - areaRatio) * 2);
 zoom = 1 + normalizedZoom * (props.maxZoom - 1);
 }
 zoom = Math.max(props.minZoom, Math.min(props.maxZoom, zoom));
 try {
 emit('ptz-zoom', {
 deviceId: props.deviceId,
 pan,
 tilt,
 zoom,
 hfov: props.hfov,
 vfov: props.vfov
 });
 const action = isZoomOut.value ? '缩小' : '放大';
 showStatus(`${action}: Pan=${pan.toFixed(2)}, Tilt=${tilt.toFixed(2)}, Zoom=${zoom.toFixed(1)}x`);
 }
 catch (err) {
 showStatus('变焦控制失败: ' + err.message, true);
 emit('error', err);
 }
 finally {
 setTimeout(() => {
 isBusy.value = false;
 }, 500);
 }
}
function showStatus(msg, isError = false) {
 statusMessage.value = msg;
 emit('error', isError ? new Error(msg) : null);
 setTimeout(() => {
 statusMessage.value = '';
 }, 3000);
}
function updateSize() {
 const container = containerRef.value;
 if (container) {
 videoWidth.value = container.offsetWidth;
 videoHeight.value = container.offsetHeight;
 }
}
onMounted(() => {
 updateSize();
 window.addEventListener('resize', updateSize);
});
onUnmounted(() => {
 window.removeEventListener('resize', updateSize);
});
watch(() => props.deviceId, (newId) => {
 if (newId) {
 showStatus('PTZ控制已启用');
 }
});
defineExpose({
 controlMode: 'auto'
});
</script>

<style scoped>
.ptz-video-control {
  position: relative;
  width: 100%;
  height: 100%;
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

.ptz-cursor-hint {
  position: absolute;
  bottom: 10px;
  left: 10px;
  background: rgba(0, 0, 0, 0.7);
  color: rgba(255, 255, 255, 0.7);
  padding: 4px 8px;
  border-radius: 4px;
  font-size: 12px;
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
</style>
