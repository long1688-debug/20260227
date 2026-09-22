<script setup>
import { ref, onMounted, onUnmounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

const canvasRef = ref(null);
let ctx = null;
let isDrawing = false;
let lastX = 0;
let lastY = 0;
let brushType = 'pen'; // pen | highlighter | eraser
let brushColor = '#FF0000';
let brushWidth = 3;
const unlistenList = [];

// 初始化 Canvas
const initCanvas = () => {
  const canvas = canvasRef.value;
  if (!canvas) {return;}
  canvas.width = window.innerWidth;
  canvas.height = window.innerHeight;
  ctx = canvas.getContext('2d');
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
};

// 绘图事件处理
const startDrawing = (e) => {
  if (brushType === 'select') {return;}
  isDrawing = true;
  lastX = e.clientX;
  lastY = e.clientY;
  ctx.beginPath();
  ctx.moveTo(lastX, lastY);
};

const draw = (e) => {
  if (!isDrawing || brushType === 'select') {return;}
  const x = e.clientX;
  const y = e.clientY;

  ctx.beginPath();
  ctx.moveTo(lastX, lastY);
  ctx.lineTo(x, y);

  if (brushType === 'eraser') {
    ctx.globalCompositeOperation = 'destination-out';
    ctx.lineWidth = 20;
    ctx.stroke();
    ctx.globalCompositeOperation = 'source-over';
  } else if (brushType === 'highlighter') {
    ctx.globalAlpha = 0.3;
    ctx.strokeStyle = brushColor;
    ctx.lineWidth = 16;
    ctx.stroke();
    ctx.globalAlpha = 1.0;
  } else {
    ctx.strokeStyle = brushColor;
    ctx.lineWidth = brushWidth;
    ctx.stroke();
  }

  lastX = x;
  lastY = y;
};

const stopDrawing = () => {
  isDrawing = false;
  if (ctx) {ctx.closePath();}
};

// 清空画布
const clearCanvas = () => {
  const canvas = canvasRef.value;
  if (!canvas || !ctx) {return;}
  ctx.clearRect(0, 0, canvas.width, canvas.height);
};

// 处理工具栏事件
const handleToolEvent = (event) => {
  const { tool, color, size } = event.payload || {};
  if (tool) {
    brushType = tool;
    console.log('[Annotation] 工具切换:', tool);
  }
  if (color) {
    brushColor = color;
  }
  if (size) {
    brushWidth = size;
  }
};

onMounted(async () => {
  initCanvas();
  window.addEventListener('resize', initCanvas);

  // 监听工具栏事件
  const unlistenTool = await listen('annotation-tool', handleToolEvent);
  const unlistenClear = await listen('clear-canvas', clearCanvas);
  unlistenList.push(unlistenTool, unlistenClear);

  console.log('[AnnotationOverlay] 批注窗口已就绪');
});

onUnmounted(() => {
  window.removeEventListener('resize', initCanvas);
  unlistenList.forEach(u => u());
});
</script>

<template>
  <div class="annotation-overlay">
    <canvas
      ref="canvasRef"
      class="annotation-canvas"
      @mousedown="startDrawing"
      @mousemove="draw"
      @mouseup="stopDrawing"
      @mouseleave="stopDrawing"
    />
  </div>
</template>

<style scoped>
.annotation-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100vw;
  height: 100vh;
  background: transparent;
  pointer-events: auto;
}

.annotation-canvas {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  cursor: crosshair;
}
</style>
