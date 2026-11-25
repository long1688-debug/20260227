<template>
  <div
    ref="menuRef"
    class="canvas-context-menu"
    :style="{ left: posX + 'px', top: posY + 'px' }"
    @click.stop
  >
    <!-- 拖拽手柄 -->
    <div
      class="menu-drag-handle"
      @mousedown="startDrag"
    >
      <span class="drag-dots" />
    </div>

    <!-- 显示标题 -->
    <div
      class="menu-item"
      @click="handleAction('toggleShowTitle')"
    >
      <el-icon><component :is="source.showTitle ? 'Hide' : 'View'" /></el-icon>
      <span>{{ source.showTitle ? '隐藏标题' : '显示标题' }}</span>
    </div>

    <!-- 全屏 -->
    <div
      class="menu-item"
      @click="handleAction('fullscreen')"
    >
      <el-icon><FullScreen /></el-icon>
      <span>全屏</span>
    </div>

    <!-- 开启/关闭抠像（仅摄像头源） -->
    <div
      v-if="isCameraSource"
      class="menu-item"
      @click="handleAction('toggleSegmentation')"
    >
      <el-icon><MagicStick /></el-icon>
      <span>{{ segmentationEnabled ? '关闭抠像' : '开启抠像' }}</span>
    </div>

    <!-- 视频分发（类似视频交叉矩阵） -->
    <div
      class="menu-item"
      @click="handleAction('distribute')"
    >
      <el-icon><Share /></el-icon>
      <span>视频分发</span>
    </div>

    <!-- 图层操作（仅自由布局模式） -->
    <template v-if="mode === 'free'">
      <el-divider style="margin: 4px 0" />

      <div
        class="menu-item"
        @click="handleAction('moveUp')"
      >
        <el-icon><Top /></el-icon>
        <span>上移一层</span>
      </div>

      <div
        class="menu-item"
        @click="handleAction('moveDown')"
      >
        <el-icon><Bottom /></el-icon>
        <span>下移一层</span>
      </div>

      <div
        class="menu-item"
        @click="handleAction('bringToFront')"
      >
        <el-icon><SortUp /></el-icon>
        <span>置顶</span>
      </div>

      <div
        class="menu-item"
        @click="handleAction('sendToBack')"
      >
        <el-icon><SortDown /></el-icon>
        <span>置底</span>
      </div>
    </template>

    <el-divider style="margin: 4px 0" />

    <!-- 滤镜 -->
    <div
      class="menu-item"
      @click="handleAction('filter')"
    >
      <el-icon><MagicStick /></el-icon>
      <span>滤镜</span>
    </div>

    <!-- 清除滤镜 -->
    <div
      class="menu-item"
      @click="handleAction('clearFilter')"
    >
      <el-icon><Brush /></el-icon>
      <span>清除滤镜</span>
    </div>

    <!-- 隐藏/显示 -->
    <div
      class="menu-item"
      @click="handleAction('toggleVisibility')"
    >
      <el-icon><component :is="source.visible !== false ? 'Hide' : 'View'" /></el-icon>
      <span>{{ source.visible !== false ? '隐藏' : '显示' }}</span>
    </div>

    <!-- 锁定/解锁 -->
    <div
      class="menu-item"
      @click="handleAction('toggleLock')"
    >
      <el-icon><component :is="source.locked ? 'Unlock' : 'Lock'" /></el-icon>
      <span>{{ source.locked ? '解锁' : '锁定' }}</span>
    </div>

    <el-divider style="margin: 4px 0" />

    <!-- 属性 -->
    <div
      class="menu-item"
      @click="handleAction('properties')"
    >
      <el-icon><Setting /></el-icon>
      <span>属性</span>
    </div>

    <!-- 删除 -->
    <div
      class="menu-item danger"
      @click="handleAction('delete')"
    >
      <el-icon><Delete /></el-icon>
      <span>删除</span>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import {
  Delete, Top, Bottom, SortUp, SortDown,
  Hide, View, Lock, Unlock, FullScreen, Setting,
  MagicStick, Brush, Share
} from '@element-plus/icons-vue';
import { useSourceStore } from '@/stores/sourceStore';

const props = defineProps({
  x: Number,
  y: Number,
  source: Object,
  mode: {
    type: String,
    default: 'free'
  }
});

const emit = defineEmits(['close', 'action']);

const sourceStore = useSourceStore();
const menuRef = ref(null);

const posX = ref(props.x);
const posY = ref(props.y);

const onDocumentMouseDown = (e) => {
  if (menuRef.value && !menuRef.value.contains(e.target)) {
    emit('close');
  }
};

onMounted(() => {
  document.addEventListener('mousedown', onDocumentMouseDown, true);
});

onUnmounted(() => {
  document.removeEventListener('mousedown', onDocumentMouseDown, true);
  stopDragMove();
});

const isCameraSource = computed(() => {
  if (!props.source) {return false;}
  return ['localCamera', 'localDevice', 'camera', 'usb', 'networkCamera'].includes(props.source.type);
});

const segmentationEnabled = computed(() => {
  if (!props.source) {return false;}
  return !!sourceStore.segmentationEnabledMap[props.source.id];
});

const handleAction = (action) => {
  emit('action', { action, source: props.source });
};

// ── 拖拽逻辑 ──
let dragState = null;

const startDrag = (e) => {
  e.preventDefault();
  e.stopPropagation();
  dragState = {
    startX: e.clientX,
    startY: e.clientY,
    originX: posX.value,
    originY: posY.value
  };
  document.addEventListener('mousemove', onDrag);
  document.addEventListener('mouseup', stopDragMove);
};

const onDrag = (e) => {
  if (!dragState) {return;}
  const dx = e.clientX - dragState.startX;
  const dy = e.clientY - dragState.startY;
  posX.value = dragState.originX + dx;
  posY.value = dragState.originY + dy;
};

const stopDragMove = () => {
  dragState = null;
  document.removeEventListener('mousemove', onDrag);
  document.removeEventListener('mouseup', stopDragMove);
};

</script>

<style scoped lang="scss">
.canvas-context-menu {
  position: fixed;
  background: rgba(30, 30, 30, 0.96);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 8px;
  padding: 0 0 4px;
  min-width: 160px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  z-index: 9999;
  backdrop-filter: blur(12px);

  .menu-drag-handle {
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: grab;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    margin-bottom: 4px;
    border-radius: 8px 8px 0 0;
    transition: background 0.15s;

    &:hover {
      background: rgba(255, 255, 255, 0.04);
    }

    &:active {
      cursor: grabbing;
    }

    .drag-dots {
      width: 28px;
      height: 4px;
      border-radius: 2px;
      background: rgba(255, 255, 255, 0.2);
    }
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 14px;
    color: #cbd5e1;
    font-size: 13px;
    cursor: pointer;
    transition: background 0.15s, color 0.15s;

    &:hover {
      background: rgba(74, 144, 217, 0.15);
      color: #60a5fa;
    }

    &.danger {
      color: #f87171;

      &:hover {
        background: rgba(248, 113, 113, 0.12);
        color: #fca5a5;
      }
    }

    .el-icon {
      font-size: 15px;
      flex-shrink: 0;
    }
  }
}
</style>
