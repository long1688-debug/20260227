<template>
  <div
    class="overlay-root"
    :class="{ annotating: isAnnotating }"
  >
    <canvas
      v-if="isAnnotating"
      ref="canvasRef"
      class="annotation-canvas"
      @mousedown="startDrawing"
      @mousemove="draw"
      @mouseup="stopDrawing"
      @mouseleave="stopDrawing"
    />

    <div
      class="toolbar"
      :class="{ collapsed: isCollapsed }"
    >
      <div
        class="handle"
        title="拖动"
        @mousedown="onDragStart"
      >
        <svg
          width="8"
          height="14"
          viewBox="0 0 8 14"
          fill="currentColor"
        >
          <circle
            cx="2"
            cy="2"
            r="1"
          /><circle
            cx="6"
            cy="2"
            r="1"
          />
          <circle
            cx="2"
            cy="7"
            r="1"
          /><circle
            cx="6"
            cy="7"
            r="1"
          />
          <circle
            cx="2"
            cy="12"
            r="1"
          /><circle
            cx="6"
            cy="12"
            r="1"
          />
        </svg>
      </div>

      <template v-if="isCollapsed">
        <button
          class="tbtn"
          title="展开"
          @click="isCollapsed = false"
        >
          <svg
            width="16"
            height="16"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
          ><path d="M15 18l-6-6 6-6" /></svg>
        </button>
      </template>

      <template v-else>
        <div class="group">
          <button
            class="tbtn"
            title="上"
            @click="sendKey('Up')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M18 15l-6-6-6 6" /></svg>
          </button>
          <button
            class="tbtn"
            title="下"
            @click="sendKey('Down')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M6 9l6 6 6-6" /></svg>
          </button>
          <button
            class="tbtn"
            title="上一页"
            @click="sendKey('Left')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M15 18l-6-6 6-6" /></svg>
          </button>
          <button
            class="tbtn"
            title="下一页"
            @click="sendKey('Right')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M9 18l6-6-6-6" /></svg>
          </button>
        </div>
        <span class="sep" />

        <div class="group">
          <button
            class="tbtn"
            :class="{ on: !isAnnotating }"
            title="指针"
            @click="usePointer"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M3 3l7.07 17 2.51-7.39L20 10.07z" /></svg>
          </button>
          <button
            class="tbtn"
            :class="{ on: isAnnotating && brushType === 'pen' }"
            title="画笔"
            @click="useBrush('pen')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M12 19l7-7 3 3-7 7-3-3z" /><path d="M18 13l-1.5-7.5L2 2l3.5 14.5L13 18l5-5z" /></svg>
          </button>
          <button
            class="tbtn"
            :class="{ on: isAnnotating && brushType === 'highlighter' }"
            title="荧光笔"
            @click="useBrush('highlighter')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M9 11l-6 6v3h3l6-6M14 6l5 5M3 21l18-18" /></svg>
          </button>
          <button
            class="tbtn"
            :class="{ on: isAnnotating && brushType === 'eraser' }"
            title="橡皮擦"
            @click="useBrush('eraser')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M20 20H7L3 16c-1-1-1-3 0-4l9-9c1-1 3-1 4 0l5 5c1 1 1 3 0 4l-4 4" /></svg>
          </button>
          <input
            v-model="brushColor"
            type="color"
            class="cpick"
            title="颜色"
          >
        </div>
        <span class="sep" />

        <div class="group">
          <button
            class="tbtn"
            :class="{ disabled: !canUndo }"
            title="撤销"
            @click="undo"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M3 7v6h6" /><path d="M21 17a9 9 0 00-15-6.7L3 13" /></svg>
          </button>
          <button
            class="tbtn"
            :class="{ disabled: !canRedo }"
            title="重做"
            @click="redo"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M21 7v6h-6" /><path d="M3 17a9 9 0 0115-6.7L21 13" /></svg>
          </button>
        </div>
        <span class="sep" />

        <div class="group">
          <button
            class="tbtn act"
            title="下一步"
            @click="sendKey('Right')"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M5 12h14M13 6l6 6-6 6" /></svg>
          </button>
          <button
            class="tbtn ret"
            title="返回教师端"
            @click="goBack"
          >
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
            ><path d="M3 12l2-2m0 0l7-7 7 7M5 10v10a1 1 0 001 1h3m10-11l2 2m-2-2v10a1 1 0 01-1 1h-3m-6 0h6" /></svg>
          </button>
        </div>

        <button
          class="tbtn fold"
          title="收起"
          @click="isCollapsed = true"
        >
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
          ><path d="M18 15l-6-6-6 6" /></svg>
        </button>
      </template>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, nextTick } from 'vue'

const isAnnotating = ref(false)
const isCollapsed = ref(false)
const brushColor = ref('#FF0000')
const brushSize = ref(5)
const brushType = ref('pen')
const canvasRef = ref(null)
let ctx = null
let isDrawing = false
let lastX = 0
let lastY = 0

const undoStack = []
const redoStack = []
const canUndo = computed(() => undoStack.length > 0)
const canRedo = computed(() => redoStack.length > 0)

const correctRoute = () => {
  const h = window.location.hash
  if (!h.includes('desktop-overlay')) {
    console.warn('[DesktopOverlay] hash 不匹配，重定向:', h)
    window.location.hash = '#/desktop-overlay'
  }
}

const saveSnapshot = () => {
  if (!ctx || !canvasRef.value) {return}
  try {
    const data = ctx.getImageData(0, 0, canvasRef.value.width, canvasRef.value.height)
    undoStack.push(data)
    redoStack.length = 0
  } catch (e) {}
}

const enterAnnotation = async () => {
  if (isAnnotating.value) {return}
  isAnnotating.value = true
  isCollapsed.value = false
  try {
    const { getCurrentWindow, primaryMonitor } = await import('@tauri-apps/api/window')
    const win = getCurrentWindow()
    const m = await primaryMonitor()
    if (m?.size) {
      await win.setSize({ type: 'Physical', width: m.size.width, height: m.size.height })
      await win.setPosition({ type: 'Physical', x: 0, y: 0 })
    }
  } catch (e) {}
  await nextTick()
  if (canvasRef.value) {
    canvasRef.value.width = window.innerWidth
    canvasRef.value.height = window.innerHeight
    ctx = canvasRef.value.getContext('2d')
    ctx.lineCap = 'round'
    ctx.lineJoin = 'round'
  }
}

const usePointer = async () => {
  if (!isAnnotating.value) {return}
  isAnnotating.value = false
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().setSize({ type: 'Physical', width: 480, height: 52 })
  } catch (e) {}
}

const useBrush = async (type) => {
  brushType.value = type
  await enterAnnotation()
}

const startDrawing = (e) => {
  if (!isAnnotating.value || !ctx) {return}
  isDrawing = true
  lastX = e.clientX
  lastY = e.clientY
  ctx.beginPath()
  ctx.moveTo(lastX, lastY)
}

const draw = (e) => {
  if (!isDrawing || !isAnnotating.value || !ctx) {return}
  const isHL = brushType.value === 'highlighter'
  ctx.strokeStyle = brushType.value === 'eraser' ? 'rgba(0,0,0,1)' : brushColor.value
  ctx.lineWidth = brushType.value === 'eraser' ? brushSize.value * 3 : (isHL ? brushSize.value * 2 : brushSize.value)
  ctx.globalCompositeOperation = brushType.value === 'eraser' ? 'destination-out' : 'source-over'
  ctx.globalAlpha = isHL ? 0.4 : 1
  ctx.lineTo(e.clientX, e.clientY)
  ctx.stroke()
  ctx.globalAlpha = 1
  lastX = e.clientX
  lastY = e.clientY
}

const stopDrawing = () => {
  if (!isDrawing) {return}
  isDrawing = false
  saveSnapshot()
}

const undo = () => {
  if (!ctx || !canvasRef.value || undoStack.length === 0) {return}
  try {
    const current = ctx.getImageData(0, 0, canvasRef.value.width, canvasRef.value.height)
    redoStack.push(current)
    const prev = undoStack.pop()
    ctx.putImageData(prev, 0, 0)
  } catch (e) {}
}

const redo = () => {
  if (!ctx || !canvasRef.value || redoStack.length === 0) {return}
  try {
    const current = ctx.getImageData(0, 0, canvasRef.value.width, canvasRef.value.height)
    undoStack.push(current)
    const next = redoStack.pop()
    ctx.putImageData(next, 0, 0)
  } catch (e) {}
}

const sendKey = async (key) => {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('send_key', { key })
  } catch (e) { console.warn('[DesktopOverlay] send_key 失败:', e) }
}

const goBack = async () => {
  try {
    const { emit } = await import('@tauri-apps/api/event')
    await emit('desktop-overlay-return')
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().close()
  } catch (e) {}
}

const onDragStart = async () => {
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().startDragging()
  } catch (e) {}
}

// Escape 键退出：批注模式下先退出批注，非批注模式直接返回
const onKeyDown = (e) => {
  if (e.key === 'Escape') {
    if (isAnnotating.value) {
      usePointer()
    } else {
      goBack()
    }
  }
}

onMounted(async () => {
  const html = document.documentElement
  const body = document.body
  html.style.width = '100%'; html.style.height = '100%'
  html.style.margin = '0'; html.style.padding = '0'; html.style.overflow = 'hidden'
  body.style.width = '100%'; body.style.height = '100%'
  body.style.margin = '0'; body.style.padding = '0'; body.style.overflow = 'hidden'
  correctRoute()
  // 注册 Escape 键退出（额外的恢复手段）
  window.addEventListener('keydown', onKeyDown)
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    const win = getCurrentWindow()
    await win.show()
    await win.setFocus()
  } catch (e) {}
})

onUnmounted(() => {
  window.removeEventListener('keydown', onKeyDown)
})
</script>

<style scoped>
:global(html), :global(body), :global(#app) {
  width: 100%; height: 100%; margin: 0; padding: 0; overflow: hidden;
}

.overlay-root {
  width: 100%; height: 100%;
  display: flex; align-items: center; justify-content: center;
  background: #14141C; overflow: hidden;
}
.overlay-root.annotating { background: rgba(0,0,0,0.45); }

.annotation-canvas {
  position: fixed; top: 0; left: 0; width: 100%; height: 100%;
  cursor: crosshair; z-index: 1;
}

.toolbar {
  display: inline-flex; align-items: center; gap: 5px;
  padding: 7px 10px; border-radius: 30px;
  background: linear-gradient(180deg, #2A2A2E 0%, #1C1C1E 100%);
  border: 1px solid rgba(255,255,255,0.08);
  box-shadow: 0 8px 24px rgba(0,0,0,0.6), 0 2px 6px rgba(0,0,0,0.4), inset 0 1px 0 rgba(255,255,255,0.06);
  user-select: none; white-space: nowrap; z-index: 10;
}
.toolbar.collapsed { padding: 6px; gap: 0; border-radius: 22px; }

.handle {
  display: flex; align-items: center; justify-content: center;
  width: 14px; height: 32px; cursor: grab; color: rgba(255,255,255,0.25);
  border-radius: 6px; flex-shrink: 0; transition: all 0.15s;
}
.handle:hover { color: rgba(255,255,255,0.75); background: rgba(255,255,255,0.06); }
.handle:active { cursor: grabbing; }

.group { display: flex; align-items: center; gap: 4px; }

.tbtn {
  display: inline-flex; align-items: center; justify-content: center;
  width: 34px; height: 34px; border: none; border-radius: 50%;
  background: rgba(255,255,255,0.06); color: rgba(255,255,255,0.9);
  cursor: pointer; transition: all 0.15s ease; flex-shrink: 0;
}
.tbtn:hover { background: rgba(255,255,255,0.16); color: #fff; transform: scale(1.06); }
.tbtn:active { transform: scale(0.94); }
.tbtn.on { background: var(--oem-primary, #3B82F6); color: var(--oem-app-bg, #05070C); box-shadow: 0 0 12px rgba(59, 130, 246, 0.5); }
.tbtn.on:hover { background: #5AD1FF; }
.tbtn.act { background: rgba(59, 130, 246, 0.18); color: var(--oem-primary, #3B82F6); }
.tbtn.act:hover { background: rgba(59, 130, 246, 0.32); color: #5AD1FF; }
.tbtn.ret { background: rgba(231,76,60,0.18); color: #FF6B5A; }
.tbtn.ret:hover { background: rgba(231,76,60,0.32); color: #FF8275; }
.tbtn.fold { width: 30px; height: 30px; background: rgba(255,255,255,0.04); color: rgba(255,255,255,0.6); }
.tbtn.fold:hover { background: rgba(255,255,255,0.14); color: #fff; }
.tbtn.disabled { opacity: 0.3; cursor: not-allowed; }
.tbtn.disabled:hover { background: rgba(255,255,255,0.06); transform: none; }

.cpick {
  width: 30px; height: 30px; border: 2px solid rgba(255,255,255,0.18);
  border-radius: 50%; cursor: pointer; background: none; padding: 2px; flex-shrink: 0;
  transition: all 0.15s;
}
.cpick:hover { border-color: rgba(255,255,255,0.4); transform: scale(1.06); }
.sep { width: 1px; height: 22px; background: rgba(255,255,255,0.08); margin: 0 3px; }
</style>
