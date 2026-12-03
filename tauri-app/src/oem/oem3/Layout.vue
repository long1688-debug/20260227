<template>
  <div class="app-shell">
    <!-- 标题栏 -->
    <slot name="titlebar" />

    <!-- 主内容区：左侧边栏 + 右侧(预览栏 + 画布) —— 左栏 + 预览栏置顶组合 -->
    <div class="main-content-wrapper">
      <slot name="sidepanel" />
      <div class="content-area">
        <div class="main-content">
          <div class="global-preview-bar">
            <slot name="preview" />
          </div>
          <div class="video-area">
            <slot name="canvas" />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
// oem3 布局：侧栏在左 + 预览栏置顶（组合布局）+ 暖棕配色（见 theme.scss）。
// 必须保留 .video-area 等 class —— 录制等功能依赖其作为定位锚点。
</script>

<style lang="scss" scoped>
.app-shell {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  background: var(--oem-app-bg, #05070C);
}

.main-content-wrapper {
  flex: 1;
  display: flex;
  flex-direction: row;
  align-items: stretch;
  overflow: hidden;
  min-height: 0;
  height: 100%;
  position: relative;
}

.content-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  min-height: 0;
  position: relative;
}

.main-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  min-height: 0;
}

.video-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  position: relative;
  overflow: hidden;
  min-height: 0;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 10px;
  margin: 12px;
  background: var(--oem-canvas-bg, #05070C);
  box-shadow: inset 0 0 40px rgba(0, 0, 0, 0.5);
}

.global-preview-bar {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  height: 140px;
  min-height: 160px;
  max-height: 260px;
  background: var(--oem-preview-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 10px;
  margin: 12px 12px 0 12px;
  box-shadow: inset 0 0 20px rgba(0, 0, 0, 0.3);
  overflow-y: hidden;
}
</style>
