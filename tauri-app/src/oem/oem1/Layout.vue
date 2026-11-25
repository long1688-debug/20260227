<template>
  <div class="app-shell">
    <!-- 画布铺满整个窗口（沉浸式） -->
    <div class="video-area">
      <slot name="canvas" />
    </div>

    <!-- 标题栏浮层（顶部） -->
    <div class="float-title">
      <slot name="titlebar" />
    </div>

    <!-- 功能侧栏浮层（右侧卡片） -->
    <div class="float-side">
      <slot name="sidepanel" />
    </div>

    <!-- 信号源预览浮层（底部，避开右侧侧栏） -->
    <div class="global-preview-bar">
      <slot name="preview" />
    </div>
  </div>
</template>

<script setup>
// oem1 布局：沉浸式 —— 画布铺满全窗口，标题栏/侧栏/预览栏以浮层卡片叠在画布上。
// 仍保留 .video-area 作为录制等功能定位视频展示区的锚点。
</script>

<style lang="scss" scoped>
.app-shell {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: var(--oem-app-bg, #071512);
}

/* 画布：铺满整个窗口 */
.video-area {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: var(--oem-canvas-bg, #0b201b);
}

/* 标题栏浮层 */
.float-title {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  z-index: 60;
}

/* 右侧功能侧栏浮层（卡片） */
.float-side {
  position: absolute;
  top: 52px;
  right: 10px;
  bottom: 10px;
  width: 380px;
  z-index: 55;
  border-radius: 16px;
  overflow: hidden;
  border: 1px solid var(--oem-border, #1f4b43);
  box-shadow: 0 10px 44px rgba(0, 0, 0, 0.55);
}

/* 底部预览浮层（避开右侧侧栏） */
.global-preview-bar {
  position: absolute;
  left: 10px;
  right: 400px;
  bottom: 10px;
  height: 132px;
  z-index: 50;
  border-radius: 16px;
  overflow: hidden;
  background: var(--oem-preview-bg, #0b201b);
  border: 1px solid var(--oem-border, #1f4b43);
  box-shadow: 0 10px 36px rgba(0, 0, 0, 0.5);
}
</style>
