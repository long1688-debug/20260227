<template>
  <div
    class="canvas-source-item"
    :class="{
      'selected': isSelected,
      'locked': source.locked,
      [`type-${source.type}`]: true
    }"
    :style="itemStyle"
    @mousedown="handleMouseDown"
    @contextmenu="handleContextMenu"
    @dblclick="handleDoubleClick"
  >
    <!-- 标题栏 -->
    <div
      v-if="source.showTitle"
      class="source-header"
    >
      <span class="source-title">{{ source.name }}</span>
      <div
        v-if="isSelected"
        class="source-controls"
      >
        <el-button
          size="small"
          text
          :icon="source.visible ? 'View' : 'Hide'"
          @click.stop="toggleVisibility"
        />
        <el-button
          size="small"
          text
          :icon="source.locked ? 'Lock' : 'Unlock'"
          @click.stop="toggleLock"
        />
        <el-button
          size="small"
          text
          title="上移一层"
          @click.stop="emit('move-up', source.id)"
        >
          <el-icon><Top /></el-icon>
        </el-button>
        <el-button
          size="small"
          text
          title="下移一层"
          @click.stop="emit('move-down', source.id)"
        >
          <el-icon><Bottom /></el-icon>
        </el-button>
        <el-button
          size="small"
          text
          title="置顶"
          @click.stop="emit('bring-to-front', source.id)"
        >
          <el-icon><SortUp /></el-icon>
        </el-button>
        <el-button
          size="small"
          text
          title="置底"
          @click.stop="emit('send-to-back', source.id)"
        >
          <el-icon><SortDown /></el-icon>
        </el-button>
        <el-button
          size="small"
          text
          title="全屏"
          @click.stop="emit('fullscreen', source)"
        >
          <el-icon><FullScreen /></el-icon>
        </el-button>
        <el-button
          size="small"
          text
          type="danger"
          title="删除"
          @click.stop="emit('delete', source.id)"
        >
          <el-icon><Delete /></el-icon>
        </el-button>
      </div>
    </div>

    <!-- 内容区域 -->
    <div
      class="source-content"
      :style="{ filter: filterCSS }"
    >
      <!-- 🎯 统一的媒体内容渲染组件 -->
      <MediaContent
        ref="mediaContentRef"
        :source="source"
        @ptz-click="handlePtzClick"
        @request-edit="handleDoubleClick"
      />
    </div>

    <!-- 选中边框和控制点 -->
    <div
      v-if="isSelected && !source.locked"
      class="selection-border"
    >
      <!-- 8个控制点 -->
      <div
        v-for="handle in resizeHandles"
        :key="handle.position"
        class="resize-handle"
        :class="handle.position"
        @mousedown.stop="(e) => startResize(e, handle.position)"
      />
    </div>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue';
import { Document, Top, Bottom, FullScreen, Delete, SortUp, SortDown } from '@element-plus/icons-vue';
import MediaContent from './contents/MediaContent.vue';

const props = defineProps({
  source: {
    type: Object,
    required: true
  },
  isSelected: {
    type: Boolean,
    default: false
  },
  filterCSS: {
    type: String,
    default: ''
  },
  containerSize: {
    type: Object,
    default: () => ({ width: 0, height: 0 })
  }
});

const emit = defineEmits(['select', 'move', 'resize', 'context-menu', 'fullscreen', 'edit-mindmap', 'ptz-click', 'toggle-visibility', 'toggle-lock', 'move-up', 'move-down', 'bring-to-front', 'send-to-back', 'delete']);

// MediaContent 组件引用
const mediaContentRef = ref(null);

// 拖拽状态
const isDragging = ref(false);
const dragStart = ref({ x: 0, y: 0 });
const sourceStart = ref({ x: 0, y: 0 });
const hasMoved = ref(false); // 标记是否发生了实际移动

// 调整大小状态
const isResizing = ref(false);
const resizeHandle = ref('');
const resizeStart = ref({ x: 0, y: 0, width: 0, height: 0 });

// 控制点位置定义
const resizeHandles = [
  { position: 'nw' }, { position: 'n' }, { position: 'ne' },
  { position: 'w' }, { position: 'e' },
  { position: 'sw' }, { position: 's' }, { position: 'se' }
];

// ============================================
// 计算属性
// ============================================

/**
 * 信号源样式
 */
const itemStyle = computed(() => {
  const cw = props.containerSize.width || 0;
  const ch = props.containerSize.height || 0;
  const px = cw > 0 ? (props.source.x / 100) * cw : 0;
  const py = ch > 0 ? (props.source.y / 100) * ch : 0;
  return {
    position: 'absolute',
    width: `${props.source.width}%`,
    height: `${props.source.height}%`,
    zIndex: props.source.zIndex,
    transform: `translate3d(${px}px, ${py}px, 0) rotate(${props.source.rotation}deg)`,
    opacity: props.source.opacity,
    cursor: props.source.locked ? 'default' : 'move',
    willChange: 'transform'
  };
});

// ============================================
// 事件处理
// ============================================

/**
 * 鼠标按下 - 开始拖拽
 */
const handleMouseDown = (e) => {
  if (props.source.locked) {return;}

  // 如果点击的是控制点,不触发拖拽
  if (e.target.classList.contains('resize-handle')) {return;}

  // 如果点击的是 PTZ 可点击的视频元素，不启动拖拽
  if (e.target.closest('.ptz-clickable')) {return;}

  e.stopPropagation();
  emit('select', props.source.id);

  isDragging.value = true;
  hasMoved.value = false;
  dragStart.value = { x: e.clientX, y: e.clientY };
  sourceStart.value = { x: props.source.x, y: props.source.y };

  // 添加全局事件监听
  document.addEventListener('mousemove', handleMouseMove);
  document.addEventListener('mouseup', handleMouseUp);
};

/**
 * 鼠标移动 - 拖拽中
 */
const handleMouseMove = (e) => {
  if (!isDragging.value) {return;}

  const deltaX = e.clientX - dragStart.value.x;
  const deltaY = e.clientY - dragStart.value.y;

  if (Math.abs(deltaX) > 3 || Math.abs(deltaY) > 3) {
    hasMoved.value = true;
  }

  if (!hasMoved.value) {return;}

  const containerWidth = props.containerSize.width || window.innerWidth;
  const containerHeight = props.containerSize.height || window.innerHeight;

  const percentX = (deltaX / containerWidth) * 100;
  const percentY = (deltaY / containerHeight) * 100;

  emit('move', {
    sourceId: props.source.id,
    deltaX: percentX,
    deltaY: percentY
  });

  dragStart.value = { x: e.clientX, y: e.clientY };
};

/**
 * 鼠标释放 - 结束拖拽
 */
const handleMouseUp = () => {
  isDragging.value = false;
  document.removeEventListener('mousemove', handleMouseMove);
  document.removeEventListener('mouseup', handleMouseUp);
};

/**
 * 开始调整大小
 */
const startResize = (e, handlePosition) => {
  if (props.source.locked) {return;}

  e.stopPropagation();
  isResizing.value = true;
  resizeHandle.value = handlePosition;
  resizeStart.value = {
    x: e.clientX,
    y: e.clientY,
    width: props.source.width,
    height: props.source.height
  };

  document.addEventListener('mousemove', handleResizeMove);
  document.addEventListener('mouseup', handleResizeEnd);
};

/**
 * 调整大小中
 */
const handleResizeMove = (e) => {
  if (!isResizing.value) {return;}

  const containerWidth = props.containerSize.width || window.innerWidth;
  const containerHeight = props.containerSize.height || window.innerHeight;

  const deltaX = ((e.clientX - resizeStart.value.x) / containerWidth) * 100;
  const deltaY = ((e.clientY - resizeStart.value.y) / containerHeight) * 100;

  let deltaWidth = 0;
  let deltaHeight = 0;

  // 根据不同控制点计算尺寸变化
  if (resizeHandle.value.includes('e')) {deltaWidth = deltaX;}
  if (resizeHandle.value.includes('w')) {deltaWidth = -deltaX;}
  if (resizeHandle.value.includes('s')) {deltaHeight = deltaY;}
  if (resizeHandle.value.includes('n')) {deltaHeight = -deltaY;}

  emit('resize', {
    sourceId: props.source.id,
    deltaWidth,
    deltaHeight
  });

  resizeStart.value.x = e.clientX;
  resizeStart.value.y = e.clientY;
};

/**
 * 结束调整大小
 */
const handleResizeEnd = () => {
  isResizing.value = false;
  document.removeEventListener('mousemove', handleResizeMove);
  document.removeEventListener('mouseup', handleResizeEnd);
};

/**
 * 右键菜单
 */
const handleContextMenu = (e) => {
  emit('context-menu', e, props.source);
};

/**
 * 切换可见性
 */
const toggleVisibility = () => {
  emit('toggle-visibility', props.source.id);
};

const toggleLock = () => {
  emit('toggle-lock', props.source.id);
};

/**
 * 双击处理
 */
const handleDoubleClick = () => {
  // 思维导图在画布中双击执行全屏展示（编辑只能在预览区域双击触发）
  if (props.source.type === 'mindmap') {
    emit('fullscreen', props.source);
    return;
  }

  // 只对文档类型（全屏后需要翻页的）触发全屏
  const fullscreenableTypes = ['ppt', 'word', 'pdf', 'webpage', 'document', 'text', 'image'];
  if (fullscreenableTypes.includes(props.source.type)) {
    emit('fullscreen', props.source);
  }
};

/**
 * PTZ 云台点击事件转发
 * 将网络摄像机画面的点击事件向上冒泡到 FreeCanvas
 */
const handlePtzClick = (data) => {
  emit('ptz-click', { ...data, source: props.source });
};
</script>

<style scoped lang="scss">
.canvas-source-item {
  position: absolute;
  background: var(--oem-panel-bg, #0A0F18);
  border: 2px solid transparent;
  border-radius: 6px;
  overflow: hidden;
  transition: border-color 0.15s, box-shadow 0.15s;

  &:hover:not(.locked) {
    border-color: rgba(59, 130, 246, 0.4);
  }

  &.selected {
    border-color: var(--oem-primary, #3B82F6);
    box-shadow: 0 0 0 1px rgba(59, 130, 246, 0.3), 0 4px 16px rgba(0, 0, 0, 0.4);
  }

  &.locked {
    opacity: 0.6;
    cursor: default;
  }

  .source-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 3px 8px;
    background: rgba(0, 0, 0, 0.75);
    color: var(--oem-text, #D6DFE9);
    font-size: 12px;
    min-height: 26px;

    .source-title {
      flex: 1;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      font-weight: 500;
    }

    .source-controls {
      display: flex;
      gap: 2px;

      .el-button {
        padding: 4px;
        height: 44px;
        width: 44px;
        color: var(--oem-text-dim, #7D8DA1);

        &:hover, &:active {
          color: var(--oem-primary, #3B82F6);
        }
      }
    }
  }

  .source-content {
    width: 100%;
    height: calc(100% - 26px);
    overflow: hidden;
  }

  .selection-border {
    position: absolute;
    top: -2px;
    left: -2px;
    right: -2px;
    bottom: -2px;
    pointer-events: none;
    border: 2px solid var(--oem-primary, #3B82F6);
    border-radius: 6px;

    .resize-handle {
      position: absolute;
      width: 44px;
      height: 44px;
      background: var(--oem-primary, #3B82F6);
      border: 1px solid #fff;
      border-radius: 4px;
      pointer-events: all;

      &.nw { top: -22px; left: -22px; cursor: nw-resize; }
      &.n { top: -22px; left: 50%; transform: translateX(-50%); cursor: n-resize; }
      &.ne { top: -22px; right: -22px; cursor: ne-resize; }
      &.w { top: 50%; left: -22px; transform: translateY(-50%); cursor: w-resize; }
      &.e { top: 50%; right: -22px; transform: translateY(-50%); cursor: e-resize; }
      &.sw { bottom: -22px; left: -22px; cursor: sw-resize; }
      &.s { bottom: -22px; left: 50%; transform: translateX(-50%); cursor: s-resize; }
      &.se { bottom: -22px; right: -22px; cursor: se-resize; }
    }
  }
}
</style>
