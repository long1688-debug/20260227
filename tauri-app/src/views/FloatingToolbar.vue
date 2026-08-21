<script setup>
import { ref, onMounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { emit } from '@tauri-apps/api/event';

const activeTool = ref('select');
const isExpanded = ref(true);
const brushColor = ref('#FF0000');
const brushSize = ref(3);
const currentWin = getCurrentWindow();

const tools = [
  { id: 'move', icon: '↔', label: '移动' },
  { id: 'select', icon: '⌖', label: '选择' },
  { id: 'pen', icon: '✎', label: '画笔' },
  { id: 'highlighter', icon: '▭', label: '荧光' },
  { id: 'eraser', icon: '⊠', label: '橡皮' },
];

// 处理工具切换
const switchTool = async (toolId) => {
  activeTool.value = toolId;

  if (toolId === 'move' || toolId === 'select') {
    // 移动/选择模式：鼠标穿透到桌面
    await invoke('toggle_annotation_capture', { ignore: true });
  } else {
    // 绘图模式：拦截鼠标事件
    await invoke('toggle_annotation_capture', { ignore: false });
  }

  // 通知批注窗口工具切换
  await emit('annotation-tool', {
    tool: toolId,
    color: brushColor.value,
    size: brushSize.value
  });
};

// 清屏
const clearAll = async () => {
  await emit('clear-canvas');
};

// 返回教师端
const goBack = async () => {
  await invoke('exit_annotation_mode');
};

// 颜色切换
const colors = ['#FF0000', '#00FF00', '#0000FF', '#FFFF00', '#FF00FF', '#00FFFF', '#000000'];
const setColor = async (color) => {
  brushColor.value = color;
  await emit('annotation-tool', {
    tool: activeTool.value,
    color: color,
    size: brushSize.value
  });
};

// 窗口拖拽
const handleMouseDown = (e) => {
  // 仅在拖拽区域触发拖动
  if (e.target.closest('.drag-region')) {
    currentWin.startDragging();
  }
};

// 收起/展开
const toggleExpand = () => {
  isExpanded.value = !isExpanded.value;
};

onMounted(() => {
  console.log('[FloatingToolbar] 工具栏已加载');
});
</script>

<template>
  <div class="floating-toolbar" :class="{ expanded: isExpanded }" @mousedown="handleMouseDown">
    <!-- 拖拽区域 -->
    <div class="drag-region drag-handle">⋮⋮</div>

    <!-- 工具按钮 -->
    <div class="tools-group" v-show="isExpanded">
      <button
        v-for="tool in tools"
        :key="tool.id"
        class="tool-btn"
        :class="{ active: activeTool === tool.id }"
        @click="switchTool(tool.id)"
        :title="tool.label"
      >
        <span class="tool-icon">{{ tool.icon }}</span>
        <span class="tool-label">{{ tool.label }}</span>
      </button>
    </div>

    <!-- 颜色选择（仅在绘图工具时显示） -->
    <div class="color-group" v-show="isExpanded && (activeTool === 'pen' || activeTool === 'highlighter')">
      <button
        v-for="color in colors"
        :key="color"
        class="color-btn"
        :style="{ background: color }"
        :class="{ active: brushColor === color }"
        @click="setColor(color)"
      />
    </div>

    <!-- 操作按钮 -->
    <div class="action-group" v-show="isExpanded">
      <button class="tool-btn clear-btn" @click="clearAll" title="清屏">
        <span class="tool-icon">⌫</span>
        <span class="tool-label">清屏</span>
      </button>
      <button class="tool-btn back-btn" @click="goBack" title="返回教师端">
        <span class="tool-icon">↩</span>
        <span class="tool-label">返回</span>
      </button>
    </div>

    <!-- 展开/收起 -->
    <button class="toggle-btn" @click="toggleExpand" :title="isExpanded ? '收起' : '展开'">
      {{ isExpanded ? '◀' : '▶' }}
    </button>
  </div>
</template>

<style scoped>
.floating-toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: rgba(20, 20, 28, 0.92);
  backdrop-filter: blur(12px);
  border-radius: 28px;
  box-shadow: 0 4px 24px rgba(0, 0, 0, 0.4);
  border: 1px solid rgba(255, 255, 255, 0.12);
  user-select: none;
  transition: all 0.3s ease;
  cursor: default;
  white-space: nowrap;
}

.floating-toolbar.expanded {
  padding: 8px 14px;
}

.drag-handle {
  font-size: 11px;
  color: rgba(255, 255, 255, 0.3);
  cursor: grab;
  padding: 0 4px;
  line-height: 1;
  letter-spacing: -2px;
}

.drag-handle:active {
  cursor: grabbing;
}

.tools-group,
.color-group,
.action-group {
  display: flex;
  align-items: center;
  gap: 4px;
}

.tool-btn {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 6px 10px;
  background: rgba(255, 255, 255, 0.06);
  border: none;
  border-radius: 18px;
  color: rgba(255, 255, 255, 0.8);
  font-size: 13px;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
}

.tool-btn:hover {
  background: rgba(255, 255, 255, 0.15);
  transform: translateY(-1px);
}

.tool-btn.active {
  background: rgba(76, 201, 240, 0.25);
  color: #4CC9F0;
  box-shadow: 0 0 8px rgba(76, 201, 240, 0.3);
}

.tool-icon {
  font-size: 14px;
  line-height: 1;
}

.tool-label {
  font-size: 11px;
  font-weight: 500;
}

.color-btn {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  border: 2px solid transparent;
  cursor: pointer;
  transition: all 0.15s;
}

.color-btn:hover {
  transform: scale(1.15);
}

.color-btn.active {
  border-color: rgba(255, 255, 255, 0.8);
  transform: scale(1.1);
}

.clear-btn:hover {
  background: rgba(255, 193, 7, 0.25);
  color: #FFC107;
}

.back-btn:hover {
  background: rgba(231, 76, 60, 0.25);
  color: #E74C3C;
}

.toggle-btn {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  border: none;
  background: rgba(255, 255, 255, 0.08);
  color: rgba(255, 255, 255, 0.6);
  cursor: pointer;
  font-size: 11px;
  transition: all 0.2s;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0;
}

.toggle-btn:hover {
  background: rgba(255, 255, 255, 0.18);
  color: white;
}
</style>
