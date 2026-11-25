<template>
  <div class="layout-preview-page">
    <header class="page-head">
      <h1>OEM 布局预览（调试页 · 仅 dev）</h1>
      <p>
        并排对比各套布局结构与主题配色（占位块已按各套主题着色，真实业务区域样式以其组件为准）。
        真实运行：<code>set VITE_OEM=oem1&amp;&amp; npm run tauri:dev</code>。
      </p>
    </header>

    <div class="preview-grid">
      <section
        v-for="item in items"
        :key="item.id"
        class="preview-cell"
      >
        <div class="cell-head">
          <span class="accent-dot" />
          <span class="cell-title">{{ item.title }}</span>
          <span class="cell-desc">{{ item.desc }}</span>
        </div>
        <div
          class="stage"
          :style="item.vars"
        >
          <component :is="item.layout">
            <template #titlebar>
              <div class="ph ph-titlebar">
                标题栏
              </div>
            </template>
            <template #canvas>
              <div class="ph ph-canvas">
                画布 / 视频区
              </div>
            </template>
            <template #preview>
              <div class="ph ph-preview">
                信号源预览栏
              </div>
            </template>
            <template #sidepanel>
              <div class="ph ph-sidepanel">
                功能侧栏
              </div>
            </template>
          </component>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup>
import DefaultLayout from '@/oem/default/Layout.vue'
import Oem1Layout from '@/oem/oem1/Layout.vue'
import Oem2Layout from '@/oem/oem2/Layout.vue'
import Oem3Layout from '@/oem/oem3/Layout.vue'

// 各套主题变量（与 src/oem/<name>/theme.scss 保持一致）。
// 通过内联到各自预览容器，实现"并排同时展示不同配色"（CSS 变量就近继承）。
const THEMES = {
  default: {
    '--oem-primary': '#3b82f6',
    '--oem-app-bg': '#05070c',
    '--oem-canvas-bg': '#060a10',
    '--oem-preview-bg': '#060a10',
    '--oem-panel-bg': '#0a0f18',
    '--oem-border': '#1b2432',
    '--oem-text': '#d6dfe9',
    '--oem-text-dim': '#7d8da1',
  },
  oem1: {
    '--oem-primary': '#34d399',
    '--oem-app-bg': '#0c211c',
    '--oem-canvas-bg': '#123029',
    '--oem-preview-bg': '#123029',
    '--oem-panel-bg': '#16473b',
    '--oem-border': '#2f6d5f',
    '--oem-text': '#e6fff7',
    '--oem-text-dim': '#7fd6c4',
  },
  oem2: {
    '--oem-primary': '#c084fc',
    '--oem-app-bg': '#180d2b',
    '--oem-canvas-bg': '#241640',
    '--oem-preview-bg': '#241640',
    '--oem-panel-bg': '#2e1b52',
    '--oem-border': '#5b3f86',
    '--oem-text': '#f3ecff',
    '--oem-text-dim': '#c4a6ff',
  },
  oem3: {
    '--oem-primary': '#f59e0b',
    '--oem-app-bg': '#1f1509',
    '--oem-canvas-bg': '#2a1d10',
    '--oem-preview-bg': '#2a1d10',
    '--oem-panel-bg': '#3a2814',
    '--oem-border': '#6b5030',
    '--oem-text': '#fdf1dd',
    '--oem-text-dim': '#d9b06a',
  },
}

const items = [
  { id: 'default', title: 'default', desc: '侧栏在右 · 深蓝', layout: DefaultLayout, vars: THEMES.default },
  { id: 'oem1', title: 'oem1', desc: '侧栏在左 · 墨绿', layout: Oem1Layout, vars: THEMES.oem1 },
  { id: 'oem2', title: 'oem2', desc: '预览栏置顶 · 深紫', layout: Oem2Layout, vars: THEMES.oem2 },
  { id: 'oem3', title: 'oem3', desc: '左栏 + 预览顶 · 暖棕', layout: Oem3Layout, vars: THEMES.oem3 },
]
</script>

<style scoped>
.layout-preview-page {
  min-height: 100vh;
  padding: 18px;
  background: #05070c;
  color: #e6e6e6;
  box-sizing: border-box;
  font-family: system-ui, -apple-system, sans-serif;
}

.page-head h1 {
  font-size: 18px;
  margin: 0 0 6px;
}

.page-head p {
  font-size: 12px;
  color: #8aa0b4;
  margin: 0 0 16px;
  line-height: 1.6;
}

.page-head code {
  color: var(--oem-primary, #3B82F6);
}

.preview-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.preview-cell {
  border: 1px solid #1e2a3a;
  border-radius: 8px;
  overflow: hidden;
  background: #0a0f18;
}

.cell-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  background: #0e1521;
  border-bottom: 1px solid #1e2a3a;
}

.accent-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--oem-primary, #3B82F6);
  flex-shrink: 0;
}

.cell-title {
  font-weight: 600;
  font-size: 14px;
}

.cell-desc {
  font-size: 12px;
  color: #7d93a8;
}

.stage {
  display: flex;
  height: 320px;
  width: 100%;
  /* 强调色条：让主题主色一眼可见 */
  border-top: 3px solid var(--oem-primary, #3B82F6);
}

.ph {
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  box-sizing: border-box;
}

.ph-titlebar {
  height: 34px;
  background: var(--oem-app-bg, #05070C);
  border-bottom: 1px solid var(--oem-border, #1B2432);
  color: var(--oem-text, #D6DFE9);
}

.ph-canvas {
  flex: 1;
  background: var(--oem-canvas-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  color: var(--oem-text-dim, #7D8DA1);
  margin: 8px;
  border-radius: 6px;
}

.ph-preview {
  flex: 1;
  background: var(--oem-preview-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  color: var(--oem-text-dim, #7D8DA1);
  border-radius: 6px;
  margin: 8px;
}

.ph-sidepanel {
  width: 140px;
  height: 100%;
  flex-shrink: 0;
  background: var(--oem-panel-bg, #0A0F18);
  border-left: 1px solid var(--oem-border, #1B2432);
  color: var(--oem-text, #D6DFE9);
}
</style>
