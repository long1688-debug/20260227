<template>
  <div class="app-shell">
    <!-- 标题栏 -->
    <slot name="titlebar" />

    <!-- 主内容区：上方(预览栏 + 画布) + 右侧边栏 —— 预览栏置顶 -->
    <div class="main-content-wrapper">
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
      <slot name="sidepanel" />
    </div>
  </div>
</template>

<script setup>
// oem2 布局：信号源预览栏置顶（默认在底部）+ 深紫配色（见 theme.scss）。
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
  border: 2px solid var(--oem-border, #1B2432);
  border-radius: 0;
  margin: 4px;
  background: var(--oem-canvas-bg, #05070C);
  box-shadow: inset 0 0 30px rgba(0, 0, 0, 0.4);
}

.global-preview-bar {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  height: 140px;
  min-height: 160px;
  max-height: 260px;
  background: var(--oem-preview-bg, #05070C);
  border: 2px solid var(--oem-border, #1B2432);
  border-radius: 0;
  margin: 4px 4px 0 4px;
  box-shadow: inset 0 0 20px rgba(0, 0, 0, 0.3);
  overflow-y: hidden;
}
</style>
