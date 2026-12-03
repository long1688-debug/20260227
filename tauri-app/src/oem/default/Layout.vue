<template>
  <div class="app-shell">
    <!-- 标题栏 -->
    <slot name="titlebar" />

    <!-- 主内容区：左侧(画布 + 预览栏) + 右侧边栏 -->
    <div class="main-content-wrapper">
      <div class="content-area">
        <div class="main-content">
          <div class="video-area">
            <slot name="canvas" />
          </div>
          <div class="global-preview-bar">
            <slot name="preview" />
          </div>
        </div>
      </div>
      <slot name="sidepanel" />
    </div>
  </div>
</template>

<script setup>
// default OEM 布局外壳：仅负责骨架与排列，内容由父级通过命名插槽注入。
// 注意：必须保留 .app-shell / .main-content-wrapper / .content-area / .main-content /
// .video-area / .global-preview-bar 等 class —— 业务逻辑（录制等）依赖 .video-area
// 作为视频展示区的定位锚点，改动 class/DOM 层级会影响这些功能。
</script>

<style lang="scss" scoped>
.app-shell {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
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
  border-radius: 8px;
  margin: 8px;
  box-shadow: inset 0 0 30px rgba(0, 0, 0, 0.4);
}

.global-preview-bar {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  height: 140px;
  min-height: 160px;
  max-height: 260px;
  background: var(--oem-app-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  margin: 0 8px 8px 8px;
  box-shadow: inset 0 0 20px rgba(0, 0, 0, 0.3);
  overflow-y: hidden;
  padding-bottom: env(safe-area-inset-bottom, 0px);
}
</style>
