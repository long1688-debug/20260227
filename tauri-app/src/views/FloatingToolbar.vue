<script setup>
import { ref, onMounted, watch, nextTick } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { emit, listen } from '@tauri-apps/api/event';

const currentWin = getCurrentWindow();

// ========== 状态 ==========
const isExpanded = ref(false); // 默认收缩
const isAnnotating = ref(false);
const activeTool = ref('select');
const brushColor = ref('#FF3B30');
const brushSize = ref(3);

const tools = [
  { id: 'select', icon: '☖', label: '选择' },
  { id: 'pen',     icon: '✎', label: '画笔' },
  { id: 'highlighter', icon: '▨', label: '荧光' },
  { id: 'eraser',  icon: '◫', label: '橡皮' },
];

const colors = ['#FF3B30', '#34C759', '#007AFF', '#FFCC00', '#AF52DE', '#000000'];

// ========== 固定窗口尺寸（彻底解决自适应不可靠问题）==========
async function adjustWindowSize() {
  try {
    let w, h;
    if (!isExpanded.value) {
      // 收缩态：85×85，更容易点击和操作
      w = 85; h = 85;
    } else if (isAnnotating.value) {
      // 批注展开态：800px 足够放下所有内容
      w = 800; h = 72;
    } else {
      // 普通展开态：320px 足够放下 拖拽柄+批注开关+返回+收缩
      w = 320; h = 72;
    }
    console.log('[FloatingToolbar] resize to', w, 'x', h);
    await invoke('resize_toolbar', { width: w, height: h });
  } catch (e) {
    console.error('[FloatingToolbar] resize failed:', e);
  }
}

// 状态变更自动调整
watch([isExpanded, isAnnotating], () => {
  nextTick(() => adjustWindowSize());
}, { flush: 'post' });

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

// ========== 初始化 ==========
onMounted(async () => {
  console.log('[FloatingToolbar] mounted, isExpanded=', isExpanded.value);
  await adjustWindowSize();

  listen('toolbar-raise', () => {
    currentWin.setAlwaysOnTop(false).then(() => {
      currentWin.setAlwaysOnTop(true);
    });
  });
});
</script>

<template>
  <div
    class="toolbar"
    :class="{ expanded: isExpanded, collapsed: !isExpanded }"
    data-tauri-drag-region
  >
    <!-- 拖拽柄（始终显示） -->
    <div
      class="drag-handle"
      :class="{ mini: !isExpanded }"
      data-tauri-drag-region
    >
      <div v-if="isExpanded" class="drag-lines">
        <span></span><span></span>
      </div>
      <div v-else class="drag-dot"></div>
    </div>

    <!-- 批注开关（仅展开态） -->
    <button
      v-if="isExpanded"
      class="btn annotate-toggle"
      :class="{ active: isAnnotating }"
      @click="toggleAnnotation"
    >
      <span class="icon">✎</span>
      <span class="label">{{ isAnnotating ? '关闭' : '批注' }}</span>
    </button>

    <!-- 分隔线 -->
    <div v-if="isExpanded && isAnnotating" class="divider"></div>

    <!-- 工具组（仅批注态） -->
    <div v-if="isExpanded && isAnnotating" class="group">
      <button
        v-for="tool in tools"
        :key="tool.id"
        class="btn tool-btn"
        :class="{ active: activeTool === tool.id }"
        @click="switchTool(tool.id)"
      >
        <span class="icon">{{ tool.icon }}</span>
        <span class="label">{{ tool.label }}</span>
      </button>
    </div>

    <!-- 颜色选择（仅批注态+画笔/荧光笔） -->
    <div
      v-if="isExpanded && isAnnotating && (activeTool === 'pen' || activeTool === 'highlighter')"
      class="group"
    >
      <div class="divider"></div>
      <button
        v-for="color in colors"
        :key="color"
        class="color-btn"
        :style="{ background: color }"
        :class="{ active: brushColor === color }"
        @click="setColor(color)"
      />
    </div>

    <!-- 清屏（仅批注态） -->
    <div v-if="isExpanded && isAnnotating" class="group">
      <div class="divider"></div>
      <button class="btn tool-btn clear-btn" @click="clearCanvas">
        <span class="icon">✕</span>
        <span class="label">清屏</span>
      </button>
    </div>

    <!-- 返回（仅展开态） -->
    <button
      v-if="isExpanded"
      class="btn tool-btn back-btn"
      @click="goBack"
    >
      <span class="icon">←</span>
      <span class="label">返回</span>
    </button>

    <!-- 展开/收缩按钮 -->
    <button
      class="btn collapse-btn"
      @click.stop="toggleExpand"
    >
      {{ isExpanded ? '◀' : '▶' }}
    </button>
  </div>
</template>

<style>
/* === 全局透明（防止窗口默认背景色干扰） === */
html, body, #app {
  margin: 0;
  padding: 0;
  background: transparent;
  width: 100%;
  height: 100%;
  overflow: hidden;
}
</style>

<style scoped>
/* === 工具栏主体（根容器，也是视觉元素） === */
.toolbar {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 10px 12px;
  border-radius: 28px;
  background: rgba(20, 20, 28, 0.92);
  backdrop-filter: blur(12px);
  border: 1px solid rgba(255, 255, 255, 0.12);
  box-shadow: 0 4px 24px rgba(0, 0, 0, 0.45);
  user-select: none;
  white-space: nowrap;
  height: 48px;
  box-sizing: border-box;
  /* 固定宽度由 JS 控制，CSS 不限制 */
  width: auto;
  min-width: fit-content;
  overflow: visible;
}

/* === 收缩态：正圆形，强制占满整个 85×85 窗口 === */
.toolbar.collapsed {
  position: absolute;
  top: 0;
  left: 0;
  width: 85px;
  height: 85px;
  min-width: 85px;
  max-width: 85px;
  min-height: 85px;
  max-height: 85px;
  border-radius: 50%;
  padding: 0;
  gap: 0;
  justify-content: center;
  align-items: center;
  overflow: hidden;
  margin: 0;
}
.toolbar.collapsed .annotate-toggle,
.toolbar.collapsed .group,
.toolbar.collapsed .divider,
.toolbar.collapsed .back-btn {
  display: none !important;
}

/* === 拖拽柄 === */
.drag-handle {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 32px;
  cursor: grab;
  border-radius: 6px;
  flex-shrink: 0;
  padding: 2px;
  transition: all 0.2s ease;
}
.drag-handle:hover {
  background: rgba(255, 255, 255, 0.1);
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
  height: 14px;
  background: rgba(255, 255, 255, 0.35);
  border-radius: 1px;
}

/* 收缩态：迷你拖拽柄 */
.drag-handle.mini {
  position: absolute;
  top: 12px;
  left: 12px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  z-index: 10;
  padding: 0;
}
.drag-handle.mini:hover {
  background: rgba(255, 255, 255, 0.15);
}
.drag-dot {
  display: block;
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.4);
}

/* === 通用按钮 === */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 6px 12px;
  border: none;
  border-radius: 16px;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
  flex-shrink: 0;
  font-family: inherit;
  line-height: 1.4;
  height: 32px;
  box-sizing: border-box;
  color: rgba(255, 255, 255, 0.85);
}
.btn:hover {
  transform: translateY(-1px);
}
.btn:active {
  transform: translateY(0);
}

/* === 工具按钮 === */
.tool-btn {
  background: rgba(255, 255, 255, 0.06);
}
.tool-btn:hover {
  background: rgba(255, 255, 255, 0.18);
}
.tool-btn.active {
  background: rgba(76, 201, 240, 0.25);
  color: #4CC9F0;
  box-shadow: 0 0 6px rgba(76, 201, 240, 0.25);
}

/* === 批注开关 === */
.annotate-toggle {
  background: #007AFF;
  color: #fff;
  font-weight: 500;
  padding: 6px 14px;
}
.annotate-toggle:hover {
  background: #0066D6;
}
.annotate-toggle.active {
  background: #FF3B30;
}

/* === 展开/收缩按钮 === */
.collapse-btn {
  width: 28px;
  height: 28px;
  padding: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, 0.1);
  color: rgba(255, 255, 255, 0.6);
  font-size: 11px;
}
.collapse-btn:hover {
  background: rgba(255, 255, 255, 0.25);
  color: #fff;
}

/* 收缩态：占满圆形 */
.toolbar.collapsed .collapse-btn {
  width: 68px;
  height: 68px;
  font-size: 18px;
}

/* === 分隔线 === */
.divider {
  width: 1px;
  height: 22px;
  background: rgba(255, 255, 255, 0.15);
  flex-shrink: 0;
  margin: 0 2px;
}

/* === 颜色按钮 === */
.color-btn {
  width: 20px;
  height: 20px;
  border-radius: 50%;
  border: 2px solid transparent;
  cursor: pointer;
  transition: all 0.15s ease;
  box-shadow: 0 2px 4px rgba(0, 0, 0, 0.3);
  flex-shrink: 0;
  padding: 0;
}
.color-btn:hover {
  transform: scale(1.2);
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
  gap: 5px;
  flex-shrink: 0;
}

/* === 特殊按钮 === */
.clear-btn:hover {
  background: rgba(255, 149, 0, 0.2);
  color: #FF9500;
}
.back-btn:hover {
  background: rgba(255, 59, 48, 0.2);
  color: #FF3B30;
}

/* === 图标和文字 === */
.icon {
  font-size: 14px;
  line-height: 1;
}
.label {
  font-size: 12px;
  font-weight: 500;
  line-height: 1;
}
</style>
