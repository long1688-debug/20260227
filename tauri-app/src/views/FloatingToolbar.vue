<script setup>
import { ref, onMounted, watch, nextTick } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow, PhysicalPosition } from '@tauri-apps/api/window';
import { emit, listen } from '@tauri-apps/api/event';

const currentWin = getCurrentWindow();

// ========== 状态 ==========
const isExpanded = ref(false); // 默认收缩
const isAnnotating = ref(false);
const activeTool = ref('select');
const brushColor = ref('#FF3B30');
const brushSize = ref(3);

// ========== 调试模式 ==========
const debugMode = ref(false);
const customWidth = ref(85);
const customHeight = ref(85);
const dragHintSize = ref(parseInt(localStorage.getItem('dragHintSize')) || 55); // 拖拽提示层中心透明区域大小（百分比）
const collapsedSize = ref(parseInt(localStorage.getItem('collapsedSize')) || 150); // 收缩态窗口尺寸

const toolbarRef = ref(null);

// ========== 图标常量 ==========
const pencilIcon = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M17 3a2.828 2.828 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z"/></svg>`;
const stopIcon = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>`;
const trashIcon = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>`;
const exitIcon = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/></svg>`;
const chevronLeftIcon = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 18 9 12 15 6"/></svg>`;

// ========== 工具配置（SVG图标） ==========
const tools = [
  {
    id: 'select',
    label: '选择',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3l7.07 16.97 2.51-7.39 7.39-2.51L3 3z"/><path d="M13 13l6 6"/></svg>`
  },
  {
    id: 'pen',
    label: '画笔',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M17 3a2.828 2.828 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5L17 3z"/></svg>`
  },
  {
    id: 'highlighter',
    label: '荧光',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M9 11l-6 6v3h9l3-3"/><path d="M22 12l-4.5 4.5"/><path d="M17.5 17.5l4.5 4.5"/><path d="M15 5l3 3"/></svg>`
  },
  {
    id: 'eraser',
    label: '橡皮',
    icon: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20H7L3 16l9-9 8 8-4 4"/><path d="M6 11l8 8"/></svg>`
  },
];

const colors = ['#FF3B30', '#34C759', '#007AFF', '#FFCC00', '#AF52DE', '#000000'];

// ========== 固定尺寸调整（与 Rust collapse_toolbar 保持一致） ==========
// 收缩态: 150×150  展开态: 247×88  批注态(非橡皮擦): 841×88  批注态(橡皮擦): 566×88
// 不再使用 DOM 测量，避免 WebView2 透明窗口下 getBoundingClientRect 不可靠
// 展开态 247px：考虑 border-radius:36px 药丸形两端各占 36px，实际内容区约 175px
async function adjustWindowSize() {
  try {
    await nextTick();

    if (!isExpanded.value) {
      // 收缩态：100×100（与 Rust collapse_toolbar 一致，留足呼吸空间）
      const size = collapsedSize.value;
      console.log(`[FloatingToolbar] resize to ${size}x${size} (collapsed)`);
      await invoke('resize_toolbar', { width: size, height: size });
      return;
    }

    // 展开态：使用固定尺寸（已包含安全边距）
    let w;
    if (isAnnotating.value) {
      w = activeTool.value === 'eraser' ? 566 : 841;
    } else {
      w = 247;
    }
    const h = 88;
    console.log(`[FloatingToolbar] resize to ${w}x${h} (expanded, annotating=${isAnnotating.value}, tool=${activeTool.value})`);
    await invoke('resize_toolbar', { width: w, height: h });
  } catch (e) {
    console.error('[FloatingToolbar] resize failed:', e);
  }
}

// 状态变更自动调整（包括工具切换）
watch([isExpanded, isAnnotating, activeTool], () => {
  nextTick(() => adjustWindowSize());
}, { flush: 'post' });

// 保存拖拽提示层大小
watch(dragHintSize, (newVal) => {
  localStorage.setItem('dragHintSize', newVal.toString());
  console.log('[FloatingToolbar] dragHintSize saved:', newVal);
});

// 保存收缩态尺寸
watch(collapsedSize, (newVal) => {
  localStorage.setItem('collapsedSize', newVal.toString());
  console.log('[FloatingToolbar] collapsedSize saved:', newVal);
});

// ========== 批注开关 ==========
async function toggleAnnotation() {
  try {
    const result = await invoke('toggle_annotation');
    isAnnotating.value = result;
    if (isAnnotating.value) {
      activeTool.value = 'pen';
      await emit('annotation-tool', {
        tool: activeTool.value,
        color: brushColor.value,
        size: brushSize.value
      });
      await invoke('toggle_annotation_capture', { ignore: false });
    } else {
      activeTool.value = 'select';
      await invoke('toggle_annotation_capture', { ignore: true });
    }
  } catch (e) {
    console.error('[FloatingToolbar] toggleAnnotation failed:', e);
  }
}

// ========== 工具选择 ==========
async function switchTool(toolId) {
  activeTool.value = toolId;
  const ignore = (toolId === 'select');
  await invoke('toggle_annotation_capture', { ignore }).catch(() => {});
  if (isAnnotating.value) {
    await emit('annotation-tool', {
      tool: toolId,
      color: brushColor.value,
      size: brushSize.value
    });
  }
}

// ========== 颜色选择 ==========
async function setColor(color) {
  brushColor.value = color;
  if (isAnnotating.value) {
    await emit('annotation-tool', {
      tool: activeTool.value,
      color: color,
      size: brushSize.value
    });
  }
}

// ========== 清屏 ==========
async function clearCanvas() {
  await emit('clear-canvas');
}

// ========== 返回 ==========
async function goBack() {
  await invoke('exit_annotation_mode');
}

// ========== 收缩/展开 ==========
function toggleExpand() {
  console.log('[FloatingToolbar] toggleExpand, current=', isExpanded.value);
  isExpanded.value = !isExpanded.value;
}

// ========== 收缩态拖拽（限定在抓手上，支持鼠标+触摸） ==========
let isDragging = false;
let dragStartX = 0;
let dragStartY = 0;

function onDragHandleMouseDown(e) {
  console.log('[FloatingToolbar] drag handle mousedown fired', { isExpanded: isExpanded.value });
  // 仅在收缩态触发程序化拖拽
  if (isExpanded.value) {
    console.log('[FloatingToolbar] drag handle mousedown ignored: expanded state');
    return;
  }
  if (!currentWin) {
    console.error('[FloatingToolbar] currentWin is undefined');
    return;
  }

  // 记录起始位置
  isDragging = false;
  dragStartX = e.clientX;
  dragStartY = e.clientY;

  const onMouseMove = (moveEvent) => {
    const dx = Math.abs(moveEvent.clientX - dragStartX);
    const dy = Math.abs(moveEvent.clientY - dragStartY);
    if (dx > 5 || dy > 5) {
      isDragging = true;
    }
  };

  const onMouseUp = () => {
    document.removeEventListener('mousemove', onMouseMove);
    document.removeEventListener('mouseup', onMouseUp);
  };

  document.addEventListener('mousemove', onMouseMove);
  document.addEventListener('mouseup', onMouseUp);

  console.log('[FloatingToolbar] calling startDragging() from drag handle');
  const result = currentWin.startDragging();
  console.log('[FloatingToolbar] startDragging() returned', result);
  if (result && typeof result.catch === 'function') {
    result.catch(err => {
      console.error('[FloatingToolbar] startDragging failed:', err);
    });
  }
}

async function onDragHandleTouchStart(e) {
  console.log('[FloatingToolbar] drag handle touchstart fired', { isExpanded: isExpanded.value });
  if (!currentWin) {
    console.error('[FloatingToolbar] currentWin is undefined');
    return;
  }

  // 阻止默认滚动行为
  e.preventDefault();

  const touch = e.touches[0];
  const startX = touch.clientX;
  const startY = touch.clientY;

  // 获取窗口当前位置
  const pos = await currentWin.position();
  const winX = pos.x;
  const winY = pos.y;

  const onTouchMove = async (moveEvent) => {
    moveEvent.preventDefault();
    const t = moveEvent.touches[0];
    const dx = t.clientX - startX;
    const dy = t.clientY - startY;
    // 移动超过 3px 才认为是拖拽
    if (Math.abs(dx) > 3 || Math.abs(dy) > 3) {
      isDragging = true;
    }
    await currentWin.setPosition(new PhysicalPosition(winX + dx, winY + dy));
  };

  const onTouchEnd = () => {
    document.removeEventListener('touchmove', onTouchMove);
    document.removeEventListener('touchend', onTouchEnd);
    // 延迟重置，避免触发点击
    setTimeout(() => { isDragging = false; }, 100);
  };

  document.addEventListener('touchmove', onTouchMove, { passive: false });
  document.addEventListener('touchend', onTouchEnd);
}

// 播放按钮点击处理
function onPlayButtonClick(e) {
  // 如果刚刚发生了拖拽，不触发展开
  if (isDragging) {
    isDragging = false;
    e.stopPropagation();
    return;
  }
  toggleExpand();
}

// ========== 调试模式控制 ==========
function toggleDebugMode() {
  debugMode.value = !debugMode.value;
  console.log('[FloatingToolbar] debugMode=', debugMode.value);
}

// ========== 自定义尺寸调整 ==========
async function applyCustomSize() {
  try {
    console.log('[FloatingToolbar] apply custom size:', customWidth.value, 'x', customHeight.value);
    await invoke('resize_toolbar', {
      width: customWidth.value,
      height: customHeight.value
    });
  } catch (e) {
    console.error('[FloatingToolbar] resize failed:', e);
  }
}

// ========== 收缩态尺寸调整 ==========
async function applyCollapsedSize() {
  try {
    console.log('[FloatingToolbar] apply collapsed size:', collapsedSize.value, 'x', collapsedSize.value);
    await invoke('resize_toolbar', {
      width: collapsedSize.value,
      height: collapsedSize.value
    });
  } catch (e) {
    console.error('[FloatingToolbar] resize failed:', e);
  }
}

// ========== 预设尺寸 ==========
const presets = [
  { name: '收缩', w: 150, h: 150 },
  { name: '展开', w: 247, h: 88 },
  { name: '批注', w: 841, h: 88 },
  { name: '橡皮擦', w: 566, h: 88 },
];

async function applyPreset(preset) {
  customWidth.value = preset.w;
  customHeight.value = preset.h;
  await applyCustomSize();
}

// ========== 初始化 ==========
onMounted(async () => {
  console.log('[FloatingToolbar] mounted, isExpanded=', isExpanded.value);

  // 初始调整（针对首次加载）
  await nextTick();
  await adjustWindowSize();

  // 监听窗口显示事件：先重置为收缩态，再调整尺寸
  // 避免 toolbar-shown 延迟到达前 isExpanded 仍为 true 导致测量错误
  await listen('tauri://shown', async () => {
    console.log('[FloatingToolbar] window shown event received');
    // 立即重置为收缩态，防止上次的展开态残留
    isExpanded.value = false;
    isAnnotating.value = false;
    await nextTick();
    setTimeout(async () => {
      console.log('[FloatingToolbar] adjusting window size after shown');
      await adjustWindowSize();
    }, 100);
  });

  // 监听工具栏显示事件（Rust端发送），强制重置为收缩态
  await listen('toolbar-shown', async () => {
    console.log('[FloatingToolbar] toolbar-shown event received, resetting to collapsed state');
    // 强制重置为收缩态
    isExpanded.value = false;
    isAnnotating.value = false;
    activeTool.value = 'select';

    await nextTick();
    // 延迟确保DOM更新后再调整窗口尺寸
    setTimeout(async () => {
      console.log('[FloatingToolbar] adjusting window size after toolbar-shown');
      await adjustWindowSize();
    }, 150);
  });

  listen('toolbar-raise', () => {
    currentWin.setAlwaysOnTop(false).then(() => {
      currentWin.setAlwaysOnTop(true);
    });
  });
});
</script>

<template>
  <div
    ref="toolbarRef"
    class="toolbar"
    :class="{ expanded: isExpanded, collapsed: !isExpanded }"
  >
    <!-- 调试模式面板（调试功能已隐藏，保留代码以备后用） -->
    <div
      v-if="false && debugMode && isExpanded"
      class="debug-panel"
      data-tauri-drag-region="false"
    >
      <div class="debug-title">
        调试模式
      </div>

      <!-- 预设尺寸 -->
      <div class="debug-section">
        <div class="debug-label">
          预设尺寸:
        </div>
        <div class="preset-buttons">
          <button
            v-for="preset in presets"
            :key="preset.name"
            class="preset-btn"
            @click="applyPreset(preset)"
          >
            {{ preset.name }}
          </button>
        </div>
      </div>

      <!-- 自定义尺寸 -->
      <div class="debug-section">
        <div class="debug-label">
          自定义尺寸:
        </div>
        <div class="size-inputs">
          <div class="size-input-group">
            <span>宽:</span>
            <input
              v-model.number="customWidth"
              type="number"
              class="size-input"
              min="50"
              max="2000"
            >
          </div>
          <div class="size-input-group">
            <span>高:</span>
            <input
              v-model.number="customHeight"
              type="number"
              class="size-input"
              min="50"
              max="500"
            >
          </div>
          <button
            class="apply-btn"
            @click="applyCustomSize"
          >
            应用
          </button>
        </div>
      </div>

      <!-- 拖拽提示层大小 -->
      <div class="debug-section">
        <div class="debug-label">
          拖拽提示层中心透明区域: {{ dragHintSize }}%
        </div>
        <input
          v-model.number="dragHintSize"
          type="range"
          class="size-slider"
          min="30"
          max="80"
          step="1"
        >
        <div class="slider-labels">
          <span>小</span>
          <span>大</span>
        </div>
      </div>

      <!-- 收缩态窗口尺寸 -->
      <div class="debug-section">
        <div class="debug-label">
          收缩态窗口尺寸: {{ collapsedSize }}×{{ collapsedSize }}
        </div>
        <input
          v-model.number="collapsedSize"
          type="range"
          class="size-slider"
          min="80"
          max="150"
          step="5"
        >
        <div class="slider-labels">
          <span>80px</span>
          <span>150px</span>
        </div>
        <button
          class="apply-btn"
          style="margin-top: 8px; width: 100%;"
          @click="applyCollapsedSize"
        >
          应用尺寸
        </button>
      </div>

      <!-- 当前状态 -->
      <div class="debug-section">
        <div class="debug-label">
          当前状态:
        </div>
        <div class="status-info">
          <div>展开: {{ isExpanded ? '是' : '否' }}</div>
          <div>批注: {{ isAnnotating ? '是' : '否' }}</div>
          <div>工具: {{ activeTool }}</div>
          <div>尺寸: {{ customWidth }}×{{ customHeight }}</div>
        </div>
      </div>

      <!-- 关闭调试 -->
      <button
        class="close-debug-btn"
        @click="toggleDebugMode"
      >
        ✕ 关闭调试
      </button>
    </div>

    <!-- 收缩态：只显示拖拽柄和展开按钮 -->
    <template v-if="!isExpanded">
      <!-- 拖拽柄（收缩态：顶部中央抓手图标，限定拖拽区域） -->
      <div
        class="drag-handle mini"
        data-tauri-drag-region
        @mousedown="onDragHandleMouseDown"
        @touchstart="onDragHandleTouchStart"
      >
        <svg
          class="drag-grip"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.5"
          stroke-linecap="round"
        >
          <line
            x1="4"
            y1="8"
            x2="20"
            y2="8"
          />
          <line
            x1="4"
            y1="12"
            x2="20"
            y2="12"
          />
          <line
            x1="4"
            y1="16"
            x2="20"
            y2="16"
          />
        </svg>
      </div>

      <div
        class="play-btn-container"
        @click="onPlayButtonClick"
      >
        <!-- 外圈深蓝圆环 -->
        <div class="play-btn-outer-ring" />
        <!-- 内盘中灰色 -->
        <div class="play-btn-inner-disk">
          <!-- 状态指示点 -->
          <div class="play-btn-status-dot" />
          <!-- 白色三角播放 SVG -->
          <svg
            class="play-triangle"
            viewBox="0 0 24 24"
            fill="none"
          >
            <path
              d="M9 7v10l8-5z"
              fill="white"
            />
          </svg>
        </div>
      </div>
    </template>

    <!-- 展开态：显示完整工具栏 -->
    <template v-if="isExpanded">
      <!-- 拖拽柄（展开态：双竖线） -->
      <div
        class="drag-handle"
        data-tauri-drag-region
        @touchstart="onDragHandleTouchStart"
      >
        <div class="drag-lines">
          <span /><span />
        </div>
      </div>

      <!-- 批注开关 -->
      <button
        class="btn annotate-toggle"
        :class="{ active: isAnnotating }"
        :title="isAnnotating ? '关闭批注' : '开启批注'"
        @click="toggleAnnotation"
      >
        <span
          class="icon"
          v-html="isAnnotating ? stopIcon : pencilIcon"
        />
      </button>

      <template v-if="isAnnotating">
        <div class="divider" />

        <!-- 工具组（仅批注态） -->
        <div class="group">
          <button
            v-for="tool in tools"
            :key="tool.id"
            class="btn tool-btn"
            :class="{ active: activeTool === tool.id }"
            :title="tool.label"
            @click="switchTool(tool.id)"
          >
            <span
              class="icon"
              v-html="tool.icon"
            />
          </button>
        </div>

        <!-- 颜色选择（仅批注态+画笔/荧光笔） -->
        <template v-if="activeTool === 'pen' || activeTool === 'highlighter'">
          <div class="divider" />
          <div class="group color-group">
            <button
              v-for="color in colors"
              :key="color"
              class="color-btn"
              :style="{ background: color }"
              :class="{ active: brushColor === color }"
              @click="setColor(color)"
            />
          </div>
        </template>

        <!-- 清屏（仅批注态） -->
        <div class="divider" />
        <div class="group">
          <button
            class="btn tool-btn clear-btn"
            title="清屏"
            @click="clearCanvas"
          >
            <span
              class="icon"
              v-html="trashIcon"
            />
          </button>
        </div>
      </template>

      <!-- 返回 -->
      <button
        class="btn tool-btn back-btn"
        title="返回"
        @click="goBack"
      >
        <span
          class="icon"
          v-html="exitIcon"
        />
      </button>

      <!-- 收缩按钮 -->
      <button
        class="btn collapse-btn"
        title="收缩"
        @click.stop="toggleExpand"
      >
        <span
          class="icon"
          v-html="chevronLeftIcon"
        />
      </button>

      <!-- 调试模式开关（调试功能已隐藏，保留代码以备后用） -->
      <button
        v-if="false"
        class="btn debug-toggle-btn"
        title="调试模式"
        @click.stop="toggleDebugMode"
      >
        🔧
      </button>
    </template>
  </div>
</template>

<style>
/* === 全局透明（覆盖 main.scss 的 body 背景色） === */
html, body, #app {
  margin: 0 !important;
  padding: 0 !important;
  background: transparent !important;
  width: 100%;
  height: 100%;
  overflow: hidden;
}
</style>

<style>
/* === 全局样式（无 scoped，覆盖 main.scss 的 body 背景色） === */
html, body, #app, #root {
  margin: 0 !important;
  padding: 0 !important;
  background: transparent !important;
  width: 100%;
  height: 100%;
  overflow: hidden;
}
</style>

<style scoped>

/* === 基础工具栏样式 === */
.toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 12px;
  background: linear-gradient(180deg, #2A2A2E 0%, #1C1C1E 100%);
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 30px;
  width: 100%;
  height: 100%;
  box-sizing: border-box;
  overflow: visible;
  position: relative;
  user-select: none;
}

/* === 收缩态：正圆形，使用 Flex 布局自动居中 === */
.toolbar.collapsed {
  display: flex !important;
  flex-direction: column !important;
  justify-content: center !important;
  align-items: center !important;
  position: relative !important;
  top: auto !important;
  left: auto !important;
  width: 100px !important;
  height: 100px !important;
  min-width: 100px !important;
  max-width: 100px !important;
  min-height: 100px !important;
  max-height: 100px !important;
  border-radius: 50% !important;
  padding: 0 !important;
  gap: 0 !important;
  border: none !important;
  box-shadow: none !important;
  /* 收缩态必须裁剪超出的内容，避免子元素溢出圆形 */
  overflow: hidden !important;
  margin: 0 !important;
  box-sizing: border-box !important;
  cursor: move;
}

/* === 展开态：允许内容完全显示 === */
.toolbar.expanded {
  overflow: visible !important;
}

/* 收缩态：强制隐藏所有子元素，除了拖拽柄和展开按钮 */
.toolbar.collapsed > *:not(.drag-handle):not(.play-btn-container) {
  display: none !important;
  visibility: hidden !important;
  opacity: 0 !important;
  width: 0 !important;
  height: 0 !important;
  overflow: hidden !important;
  position: absolute !important;
  left: -9999px !important;
  top: -9999px !important;
}

/* 收缩态：拖拽柄（改为普通流式布局，Flex 自动居中） */
.toolbar.collapsed .drag-handle {
  position: static !important;
  transform: none !important;
  top: auto !important;
  left: auto !important;
  width: 20px !important;
  height: 14px !important;
  z-index: 10 !important;
  padding: 0 !important;
  border-radius: 4px !important;
  margin-bottom: 6px !important;
  cursor: grab;
}

/* === 拖拽柄 === */
.drag-handle {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 14px;
  height: 36px;
  cursor: grab;
  color: rgba(255, 255, 255, 0.25);
  border-radius: 6px;
  flex-shrink: 0;
  padding: 2px;
  transition: all 0.15s ease;
}
.drag-handle:hover {
  color: rgba(255, 255, 255, 0.75);
  background: rgba(255, 255, 255, 0.06);
}
.drag-handle:active {
  cursor: grabbing;
}

/* 展开态：双竖线 */
.drag-lines {
  display: flex;
  gap: 3px;
  align-items: center;
  height: 18px;
}
.drag-lines span {
  display: block;
  width: 2px;
  height: 16px;
  background: rgba(255, 255, 255, 0.35);
  border-radius: 1px;
}

/* 收缩态：迷你拖拽柄（三横线抓手） */
.drag-handle.mini {
  position: absolute;
  top: 6px;
  left: 50%;
  transform: translateX(-50%);
  width: 20px;
  height: 14px;
  border-radius: 4px;
  z-index: 10;
  padding: 0;
  color: rgba(255, 255, 255, 0.45);
}
.drag-handle.mini:hover {
  color: rgba(255, 255, 255, 0.8);
}
.drag-grip {
  display: block;
  width: 100%;
  height: 100%;
}

/* === 通用按钮（方案A风格：紧凑圆形纯图标） === */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0;
  padding: 0;
  border: none;
  border-radius: 50%;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
  flex-shrink: 0;
  font-family: inherit;
  line-height: 1;
  width: 34px;
  height: 34px;
  box-sizing: border-box;
  color: rgba(255, 255, 255, 0.9);
  background: rgba(255, 255, 255, 0.06);
}
.btn:hover {
  background: rgba(255, 255, 255, 0.16);
  color: #fff;
  transform: scale(1.06);
}
.btn:active {
  transform: scale(0.94);
}
.btn .label {
  display: none;
}

/* === 工具按钮 === */
.tool-btn.active {
  background: var(--oem-primary, #3B82F6);
  color: var(--oem-app-bg, #05070C);
  box-shadow: 0 0 12px rgba(59, 130, 246, 0.5);
}
.tool-btn.active:hover {
  background: #5AD1FF;
}

/* === 批注开关 === */
.annotate-toggle {
  background: #007AFF;
  color: #fff;
  font-weight: 600;
  letter-spacing: 0.5px;
  padding: 0;
  width: 36px;
  height: 36px;
  border-radius: 50%;
}
.annotate-toggle:hover {
  background: #0066D6;
  transform: scale(1.06);
}
.annotate-toggle.active {
  background: #FF3B30;
}
.annotate-toggle.active:hover {
  background: #FF2D55;
}


.collapse-btn {
  width: 30px;
  height: 30px;
  padding: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.04);
  color: rgba(255, 255, 255, 0.6);
}
.collapse-btn:hover {
  background: rgba(255, 255, 255, 0.14);
  color: #fff;
  transform: scale(1.06);
}

/* === 特殊按钮 === */
.clear-btn:hover {
  background: rgba(255, 149, 0, 0.2);
  color: #FF9500;
  transform: scale(1.06);
}
.back-btn:hover {
  background: rgba(255, 59, 48, 0.2);
  color: #FF3B30;
  transform: scale(1.06);
}

/* === 收缩态：展开按钮（外圈深蓝圆环 + 内盘中灰 + 白色三角 + 状态点） === */
/* 150px 窗口，内容圆 100px 居中，48px 按钮 */
.play-btn-container {
  position: static !important;
  transform: none !important;
  top: auto !important;
  left: auto !important;
  width: 48px;
  height: 48px;
  z-index: 5;
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
}
.play-btn-outer-ring {
  position: absolute;
  width: 48px;
  height: 48px;
  border-radius: 50%;
  background: #2c2c3e;
  border: 2px solid rgba(255, 255, 255, 0.15);
  z-index: 1;
}
.play-btn-inner-disk {
  position: absolute;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  background: #5a5a6e;
  z-index: 2;
  display: flex;
  align-items: center;
  justify-content: center;
}
.play-triangle {
  width: 14px;
  height: 14px;
  z-index: 3;
  margin-left: 2px;
}
.play-btn-status-dot {
  position: absolute;
  top: 3px;
  left: 4px;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: #8a8a9e;
  z-index: 4;
}
.play-btn-container:hover .play-btn-outer-ring {
  background: #2a2a3e;
}
.play-btn-container:hover .play-btn-inner-disk {
  background: #5a5a6e;
}

/* === 分隔线 === */
.divider {
  width: 1px;
  height: 22px;
  background: rgba(255, 255, 255, 0.08);
  flex-shrink: 0;
  margin: 0 3px;
}

/* === 颜色按钮 === */
.color-btn {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 2px solid transparent;
  cursor: pointer;
  transition: all 0.15s ease;
  flex-shrink: 0;
  padding: 0;
}
.color-btn:hover {
  transform: scale(1.15);
  border-color: rgba(255, 255, 255, 0.5);
}
.color-btn.active {
  border-color: #fff;
  transform: scale(1.15);
  box-shadow: 0 0 0 2px rgba(255, 255, 255, 0.3);
}

/* === 行容器 === */
.group {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

/* === 图标 === */
.icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  line-height: 1;
}
.icon svg {
  width: 100%;
  height: 100%;
  stroke: currentColor;
  fill: none;
  vertical-align: middle;
}

/* === 调试模式按钮 === */
.debug-toggle-btn {
  width: 24px;
  height: 24px;
  padding: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.08);
  color: rgba(255, 255, 255, 0.5);
  font-size: 12px;
  margin-left: 4px;
}
.debug-toggle-btn:hover {
  background: rgba(255, 255, 255, 0.2);
  color: #fff;
}

/* === 调试面板 === */
.debug-panel {
  position: fixed;
  top: 10px;
  right: 10px;
  width: 280px;
  background: linear-gradient(180deg, #2A2A2E 0%, #1C1C1E 100%);
  border: 1px solid rgba(59, 130, 246, 0.3);
  border-radius: 12px;
  padding: 16px;
  z-index: 9999;
  box-shadow: 0 8px 24px rgba(0,0,0,0.6), 0 2px 6px rgba(0,0,0,0.4), inset 0 1px 0 rgba(255,255,255,0.06);
  color: #e0e0e0;
  font-size: 13px;
}

.debug-title {
  font-size: 16px;
  font-weight: bold;
  color: var(--oem-primary, #3B82F6);
  margin-bottom: 12px;
  text-align: center;
  border-bottom: 1px solid rgba(59, 130, 246, 0.3);
  padding-bottom: 8px;
}

.debug-section {
  margin-bottom: 12px;
}

.debug-label {
  font-size: 12px;
  color: #a0a0a0;
  margin-bottom: 6px;
  font-weight: 500;
}

.preset-buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.preset-btn {
  padding: 4px 10px;
  background: rgba(59, 130, 246, 0.15);
  border: 1px solid rgba(59, 130, 246, 0.3);
  border-radius: 6px;
  color: var(--oem-primary, #3B82F6);
  font-size: 11px;
  cursor: pointer;
  transition: all 0.2s ease;
}
.preset-btn:hover {
  background: rgba(59, 130, 246, 0.3);
  border-color: var(--oem-primary, #3B82F6);
}

.size-inputs {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}

.size-input-group {
  display: flex;
  align-items: center;
  gap: 4px;
}
.size-input-group span {
  font-size: 12px;
  color: #a0a0a0;
}

.size-input {
  width: 60px;
  padding: 4px 6px;
  background: rgba(255, 255, 255, 0.1);
  border: 1px solid rgba(255, 255, 255, 0.2);
  border-radius: 4px;
  color: #fff;
  font-size: 12px;
  text-align: center;
}
.size-input:focus {
  outline: none;
  border-color: var(--oem-primary, #3B82F6);
}

.apply-btn {
  padding: 4px 12px;
  background: var(--oem-primary, #3B82F6);
  border: none;
  border-radius: 4px;
  color: #1a1a2e;
  font-size: 12px;
  font-weight: bold;
  cursor: pointer;
  transition: all 0.2s ease;
}
.apply-btn:hover {
  background: #3ab5d9;
}

.status-info {
  background: rgba(15, 52, 96, 0.5);
  padding: 8px 12px;
  border-radius: 6px;
  font-family: monospace;
  font-size: 12px;
  line-height: 1.6;
}

.close-debug-btn {
  width: 100%;
  padding: 8px;
  background: rgba(255, 59, 48, 0.2);
  border: 1px solid rgba(255, 59, 48, 0.4);
  border-radius: 6px;
  color: #ff3b30;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.2s ease;
  margin-top: 8px;
}
.close-debug-btn:hover {
  background: rgba(255, 59, 48, 0.3);
}

/* === 滑块样式 === */
.size-slider {
  width: 100%;
  margin: 8px 0 4px 0;
  -webkit-appearance: none;
  appearance: none;
  height: 6px;
  background: rgba(255, 255, 255, 0.1);
  border-radius: 3px;
  outline: none;
}
.size-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--oem-primary, #3B82F6);
  cursor: pointer;
  border: 2px solid #1a1a2e;
}
.size-slider::-moz-range-thumb {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--oem-primary, #3B82F6);
  cursor: pointer;
  border: 2px solid #1a1a2e;
}
.slider-labels {
  display: flex;
  justify-content: space-between;
  font-size: 10px;
  color: #666;
}
</style>
