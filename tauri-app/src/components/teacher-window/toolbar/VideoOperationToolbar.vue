<template>
  <div class="video-operation-toolbar">
    <!-- 工具栏按钮已移至右侧面板 -->
  </div>
</template>

<script setup>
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
  color: var(--oem-text, #D6DFE9);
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
    background: rgba(59, 130, 246, 0.2);
    border-color: rgba(59, 130, 246, 0.5);
    color: var(--oem-primary, #3B82F6);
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
