<template>
  <div
    class="layer-panel"
    :class="{ 'collapsed': isCollapsed }"
  >
    <!-- 折叠/展开切换 -->
    <div
      class="panel-toggle"
      @click="isCollapsed = !isCollapsed"
    >
      <el-icon><component :is="isCollapsed ? 'Expand' : 'Fold'" /></el-icon>
      <span
        v-if="!isCollapsed"
        class="panel-title"
      >图层</span>
      <span
        v-if="!isCollapsed"
        class="layer-count"
      >{{ sortedLayers.length }}</span>
    </div>

    <!-- 图层列表 -->
    <transition name="slide">
      <div
        v-show="!isCollapsed"
        class="panel-body"
      >
        <div
          v-if="sortedLayers.length === 0"
          class="empty-tip"
        >
          <el-icon><PictureFilled /></el-icon>
          <span>暂无图层</span>
          <span class="empty-sub">从预览区拖入信号源</span>
        </div>

        <div
          v-else
          class="layer-list"
        >
          <div
            v-for="(layer, index) in sortedLayers"
            :key="layer.id"
            class="layer-item"
            :class="{
              'selected': selectedSourceId === layer.id,
              'dragging': dragState.id === layer.id,
              'drag-over-top': dragState.overId === layer.id && dragState.position === 'before',
              'drag-over-bottom': dragState.overId === layer.id && dragState.position === 'after',
              'hidden-layer': !layer.visible
            }"
            draggable="true"
            @click="handleSelect(layer.id)"
            @dragstart="onDragStart($event, layer.id)"
            @dragover.prevent="onDragOver($event, layer.id)"
            @dragleave="onDragLeave"
            @drop.prevent="onDrop($event, layer.id)"
            @dragend="onDragEnd"
          >
            <!-- 拖拽手柄 -->
            <div class="drag-handle">
              <el-icon><Rank /></el-icon>
            </div>

            <!-- 类型图标 -->
            <div class="layer-type-icon">
              <el-icon><component :is="getTypeIcon(layer.type)" /></el-icon>
            </div>

            <!-- 名称 -->
            <div
              class="layer-name"
              :title="layer.name"
            >
              {{ layer.name }}
            </div>

            <!-- 快捷操作按钮（hover 显示） -->
            <div class="layer-actions">
              <el-button
                size="small"
                text
                :title="layer.visible ? '隐藏' : '显示'"
                @click.stop="canvasStore.toggleSourceVisibility(layer.id)"
              >
                <el-icon><component :is="layer.visible ? 'View' : 'Hide'" /></el-icon>
              </el-button>
              <el-button
                size="small"
                text
                :title="layer.locked ? '解锁' : '锁定'"
                @click.stop="canvasStore.toggleSourceLock(layer.id)"
              >
                <el-icon><component :is="layer.locked ? 'Lock' : 'Unlock'" /></el-icon>
              </el-button>
              <el-button
                size="small"
                text
                type="danger"
                title="删除"
                @click.stop="canvasStore.removeSource(layer.id)"
              >
                <el-icon><Delete /></el-icon>
              </el-button>
            </div>

            <!-- 层级序号 -->
            <div class="layer-index">
              {{ sortedLayers.length - index }}
            </div>
          </div>
        </div>

        <!-- 底部操作栏 -->
        <div
          v-if="sortedLayers.length > 0"
          class="panel-footer"
        >
          <el-tooltip
            content="上移一层 (Ctrl+])"
            placement="top"
          >
            <el-button
              size="small"
              :disabled="!canMoveUp"
              @click="canvasStore.moveUpLayer(selectedSourceId)"
            >
              <el-icon><Top /></el-icon>
            </el-button>
          </el-tooltip>
          <el-tooltip
            content="下移一层 (Ctrl+[)"
            placement="top"
          >
            <el-button
              size="small"
              :disabled="!canMoveDown"
              @click="canvasStore.moveDownLayer(selectedSourceId)"
            >
              <el-icon><Bottom /></el-icon>
            </el-button>
          </el-tooltip>
          <el-tooltip
            content="置顶 (Ctrl+Shift+])"
            placement="top"
          >
            <el-button
              size="small"
              :disabled="!canMoveUp"
              @click="canvasStore.bringToFront(selectedSourceId)"
            >
              <el-icon><SortUp /></el-icon>
            </el-button>
          </el-tooltip>
          <el-tooltip
            content="置底 (Ctrl+Shift+[)"
            placement="top"
          >
            <el-button
              size="small"
              :disabled="!canMoveDown"
              @click="canvasStore.sendToBack(selectedSourceId)"
            >
              <el-icon><SortDown /></el-icon>
            </el-button>
          </el-tooltip>
        </div>
      </div>
    </transition>
  </div>
</template>

<script setup>
import { computed, ref, reactive } from 'vue';
import {
  Top, Bottom, Delete, SortUp, SortDown,
  View, Hide, Lock, Unlock, Rank,
  PictureFilled, Expand, Fold,
  Camera, VideoPlay, Picture, Document, Files, Link, Monitor, Connection
} from '@element-plus/icons-vue';
import { useCanvasStore } from '@/stores/canvasStore';
import { SOURCE_TYPE_ICONS } from '@/constants/canvasSourceTypes';

const canvasStore = useCanvasStore();

const isCollapsed = ref(false);

const sortedLayers = computed(() => {
  return [...canvasStore.sources].sort((a, b) => b.zIndex - a.zIndex);
});

const selectedSourceId = computed(() => canvasStore.selectedSourceId);

const selectedIndex = computed(() => {
  return sortedLayers.value.findIndex(s => s.id === selectedSourceId.value);
});

const canMoveUp = computed(() => {
  return selectedSourceId.value && selectedIndex.value > 0;
});

const canMoveDown = computed(() => {
  return selectedSourceId.value && selectedIndex.value >= 0 && selectedIndex.value < sortedLayers.value.length - 1;
});

const handleSelect = (id) => {
  canvasStore.selectSource(id);
};

// 拖拽排序状态
const dragState = reactive({
  id: null,
  overId: null,
  position: null
});

const onDragStart = (e, id) => {
  dragState.id = id;
  e.dataTransfer.effectAllowed = 'move';
  e.dataTransfer.setData('text/plain', id);
};

const onDragOver = (e, targetId) => {
  if (!dragState.id || dragState.id === targetId) {return;}

  const rect = e.currentTarget.getBoundingClientRect();
  const midY = rect.top + rect.height / 2;
  dragState.overId = targetId;
  dragState.position = e.clientY < midY ? 'before' : 'after';
};

const onDragLeave = () => {
  dragState.overId = null;
  dragState.position = null;
};

const onDrop = (e, targetId) => {
  if (!dragState.id || dragState.id === targetId) {
    onDragEnd();
    return;
  }

  const sorted = [...canvasStore.sources].sort((a, b) => a.zIndex - b.zIndex);
  const fromIdx = sorted.findIndex(s => s.id === dragState.id);
  let toIdx = sorted.findIndex(s => s.id === targetId);

  if (fromIdx < 0 || toIdx < 0) {
    onDragEnd();
    return;
  }

  const [moved] = sorted.splice(fromIdx, 1);
  if (dragState.position === 'after') {
    toIdx = sorted.findIndex(s => s.id === targetId);
    sorted.splice(toIdx + 1, 0, moved);
  } else {
    toIdx = sorted.findIndex(s => s.id === targetId);
    sorted.splice(toIdx, 0, moved);
  }

  sorted.forEach((s, i) => {
    const src = canvasStore.sources.find(x => x.id === s.id);
    if (src) {src.zIndex = i + 1;}
  });

  onDragEnd();
};

const onDragEnd = () => {
  dragState.id = null;
  dragState.overId = null;
  dragState.position = null;
};

const iconMap = {
  Camera, VideoPlay, Picture, Document, Files, Link, Monitor, Connection
};

const getTypeIcon = (type) => {
  const iconName = SOURCE_TYPE_ICONS[type] || 'Document';
  return iconMap[iconName] || Document;
};
</script>

<style scoped lang="scss">
.layer-panel {
  position: absolute;
  top: 12px;
  right: 12px;
  width: 240px;
  background: rgba(20, 20, 20, 0.96);
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 8px;
  z-index: 9000;
  backdrop-filter: blur(12px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  user-select: none;

  &.collapsed {
    width: 36px;
    height: 36px;
  }

  .panel-toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 10px;
    cursor: pointer;
    color: #e2e8f0;
    font-size: 13px;
    font-weight: 600;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);

    &:hover {
      color: #4a90d9;
    }

    .panel-title {
      flex: 1;
    }

    .layer-count {
      background: rgba(74, 144, 217, 0.2);
      color: #4a90d9;
      padding: 1px 7px;
      border-radius: 10px;
      font-size: 11px;
    }
  }

  .panel-body {
    max-height: 400px;
    display: flex;
    flex-direction: column;
  }

  .empty-tip {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 24px 12px;
    color: #64748b;
    font-size: 12px;

    .el-icon {
      font-size: 28px;
      opacity: 0.4;
    }

    .empty-sub {
      font-size: 11px;
      opacity: 0.6;
    }
  }

  .layer-list {
    flex: 1;
    overflow: hidden;
    max-height: 340px;
    padding: 4px 0;

    &::-webkit-scrollbar {
      width: 4px;
    }
    &::-webkit-scrollbar-thumb {
      background: rgba(255, 255, 255, 0.15);
      border-radius: 2px;
    }
  }

  .layer-item {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    margin: 2px 6px;
    border-radius: 6px;
    cursor: pointer;
    color: #cbd5e1;
    font-size: 12px;
    transition: background 0.15s, border-color 0.15s;
    border: 1px solid transparent;
    position: relative;

    &:hover {
      background: rgba(255, 255, 255, 0.06);

      .layer-actions {
        opacity: 1;
      }
    }

    &.selected {
      background: rgba(74, 144, 217, 0.15);
      border-color: rgba(74, 144, 217, 0.4);
      color: #4a90d9;
    }

    &.dragging {
      opacity: 0.4;
    }

    &.drag-over-top {
      border-top: 2px solid #4a90d9;
    }

    &.drag-over-bottom {
      border-bottom: 2px solid #4a90d9;
    }

    &.hidden-layer {
      .layer-name,
      .layer-type-icon {
        opacity: 0.4;
      }
    }

    .drag-handle {
      color: #475569;
      cursor: grab;
      display: flex;
      align-items: center;

      &:active {
        cursor: grabbing;
      }
    }

    .layer-type-icon {
      display: flex;
      align-items: center;
      color: #94a3b8;
      flex-shrink: 0;
    }

    .layer-name {
      flex: 1;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      min-width: 0;
    }

    .layer-actions {
      display: flex;
      gap: 0;
      opacity: 0;
      transition: opacity 0.15s;
      flex-shrink: 0;

      .el-button {
        padding: 2px;
        height: 24px;
        color: #94a3b8;

        &:hover {
          color: #e2e8f0;
        }

        &.el-button--danger:hover {
          color: #f87171;
        }
      }
    }

    .layer-index {
      width: 18px;
      text-align: center;
      color: #475569;
      font-size: 10px;
      flex-shrink: 0;
    }
  }

  .panel-footer {
    display: flex;
    justify-content: space-around;
    padding: 6px 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);

    .el-button {
      padding: 4px 8px;
      color: #94a3b8;

      &:hover:not(:disabled) {
        color: #4a90d9;
      }

      &:disabled {
        opacity: 0.5;
        cursor: not-allowed;
      }
    }
  }
}

.slide-enter-active,
.slide-leave-active {
  transition: all 0.2s ease;
  overflow: hidden;
}

.slide-enter-from,
.slide-leave-to {
  opacity: 0;
  max-height: 0;
}
</style>
