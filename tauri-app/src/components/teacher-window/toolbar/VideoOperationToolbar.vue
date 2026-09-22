<template>
  <div class="video-operation-toolbar">
    <!-- 批注按钮 -->
    <button
      class="toolbar-btn"
      :class="{ active: isAnnotationEnabled }"
      @click="$emit(isAnnotationEnabled ? 'disable-annotation' : 'enable-annotation')"
    >
      <el-icon><EditPen /></el-icon>
      <span>{{ isAnnotationEnabled ? '标注中' : '批注' }}</span>
    </button>

    <!-- 录制管理 -->
    <button
      class="toolbar-btn"
      @click="$emit('show-recording-dialog')"
    >
      <el-icon><FolderOpened /></el-icon>
      <span>录制管理</span>
    </button>
  </div>
</template>

<script setup>
import { EditPen, FolderOpened } from '@/components/icons'
// 🎯 RecordingFeatureSelector 已删除，功能直接内联到工具栏中

defineProps({
  isAnnotationEnabled: {
    type: Boolean,
    default: false
  }
})

const emit = defineEmits([
  'enable-annotation',
  'disable-annotation',
  'show-recording-dialog'
])

</script>

<style lang="scss" scoped>
.video-operation-toolbar {
  display: flex;
  align-items: center;
  gap: 12px;
  -webkit-app-region: no-drag;
}

.toolbar-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 16px;
  height: 36px;
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 6px;
  color: #e0e1dd;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s ease;
  white-space: nowrap;
  flex-shrink: 0;

  &:hover {
    background: rgba(255, 255, 255, 0.15);
    border-color: rgba(255, 255, 255, 0.25);
    transform: translateY(-1px);
  }

  &:active {
    transform: translateY(0);
  }

  &.active {
    background: rgba(76, 201, 240, 0.2);
    border-color: rgba(76, 201, 240, 0.5);
    color: #4cc9f0;
  }

  span:first-child {
    font-size: 16px;
  }

  .dropdown-arrow {
    font-size: 10px;
    opacity: 0.7;
    margin-left: 2px;
  }
}

.el-button-group {
  display: flex;
  
  :deep(.el-button) {
    margin: 0;
  }
}
</style>
