<template>
  <div class="pdf-content">
    <!-- PDF 预览容器 -->
    <div class="pdf-container">
      <!-- 加载状态 -->
      <div
        v-if="loading"
        class="loading-state"
      >
        <el-icon class="is-loading">
          <Loading />
        </el-icon>
        <p>正在加载 PDF...</p>
      </div>

      <!-- 错误状态 -->
      <div
        v-else-if="error"
        class="error-state"
      >
        <el-icon><Warning /></el-icon>
        <p>{{ error }}</p>
      </div>

      <!-- PDF 内容 -->
      <div
        v-else-if="pdfPages.length > 0"
        class="pdf-viewer"
      >
        <!-- 当前页面 -->
        <div
          class="page-viewer"
          :style="{ transform: `scale(${zoom})` }"
        >
          <div
            v-for="(page, index) in pdfPages"
            :key="index"
            class="pdf-page"
            :class="{ active: currentPage === index }"
          >
            <canvas
              :data-page-index="index"
              class="pdf-canvas"
            />
            <div class="page-overlay">
              <span class="page-number">{{ index + 1 }}</span>
            </div>
          </div>
        </div>

        <!-- 翻页控制 -->
        <div class="page-controls">
          <div class="control-left">
            <el-button
              size="small"
              :disabled="currentPage === 0"
              :icon="ChevronDoubleLeft"
              title="第一页"
              @click="firstPage"
            />
            <el-button
              size="small"
              :disabled="currentPage === 0"
              :icon="ArrowLeft"
              title="上一页"
              @click="prevPage"
            />
          </div>

          <div class="control-center">
            <div class="page-info">
              <el-input
                v-model.number="pageInput"
                type="number"
                :min="1"
                :max="totalPages"
                class="page-input"
                @change="goToPage"
                @keyup.enter="goToPage"
              />
              <span class="page-divider">/</span>
              <span class="page-total">{{ totalPages }}</span>
            </div>
            <div class="progress-bar">
              <div
                class="progress-fill"
                :style="{ width: progressPercent + '%' }"
              />
            </div>
          </div>

          <div class="control-right">
            <el-button
              size="small"
              :disabled="currentPage >= totalPages - 1"
              :icon="ChevronRight"
              title="下一页"
              @click="nextPage"
            />
            <el-button
              size="small"
              :disabled="currentPage >= totalPages - 1"
              :icon="ArrowRight"
              title="最后一页"
              @click="lastPage"
            />
          </div>
        </div>

        <!-- 工具栏 -->
        <div class="toolbar">
          <div class="zoom-controls">
            <el-button
              size="small"
              :icon="ZoomOut"
              title="缩小"
              @click="zoomOut"
            />
            <span class="zoom-value">{{ Math.round(zoom * 100) }}%</span>
            <el-button
              size="small"
              :icon="ZoomIn"
              title="放大"
              @click="zoomIn"
            />
            <el-button
              size="small"
              :icon="Refresh"
              title="重置"
              @click="resetZoom"
            />
          </div>
        </div>
      </div>

      <!-- 备用 iframe 加载 -->
      <div
        v-else-if="sourceUrl"
        class="pdf-fallback"
      >
        <iframe
          :src="sourceUrl"
          class="pdf-iframe"
          frameborder="0"
        />
      </div>

      <!-- 空状态 -->
      <div
        v-else
        class="empty-state"
      >
        <el-icon :size="64">
          <Document />
        </el-icon>
        <p>暂无 PDF 内容</p>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue';
import { Document, Loading, Warning, ArrowLeft, ArrowRight, ZoomIn, ZoomOut, Refresh } from '@element-plus/icons-vue';
import * as pdfjsLib from 'pdfjs-dist';

// 设置 PDF.js worker（pdfjs-dist v4 使用 .mjs 格式）
pdfjsLib.GlobalWorkerOptions.workerSrc = new URL('pdfjs-dist/build/pdf.worker.min.mjs', import.meta.url).href;

const props = defineProps({
  source: {
    type: Object,
    required: true
  }
});

// 状态
const pdfPages = ref([]);
const currentPage = ref(0);
const pageInput = ref(1);
const zoom = ref(1);
const loading = ref(false);
const error = ref('');
const sourceUrl = ref('');
const pdfDoc = ref(null);

// 计算属性
const totalPages = computed(() => pdfPages.value.length || 1);
const progressPercent = computed(() => {
  if (totalPages.value <= 1) {return 100;}
  return ((currentPage.value + 1) / totalPages.value) * 100;
});

// 翻页方法
const firstPage = () => {
  currentPage.value = 0;
  updatePageInput();
  renderCurrentPage();
};

const prevPage = () => {
  if (currentPage.value > 0) {
    currentPage.value--;
    updatePageInput();
    renderCurrentPage();
  }
};

const nextPage = () => {
  if (currentPage.value < totalPages.value - 1) {
    currentPage.value++;
    updatePageInput();
    renderCurrentPage();
  }
};

const lastPage = () => {
  currentPage.value = totalPages.value - 1;
  updatePageInput();
  renderCurrentPage();
};

const goToPage = () => {
  const page = parseInt(pageInput.value);
  if (page && page >= 1 && page <= totalPages.value) {
    currentPage.value = page - 1;
    renderCurrentPage();
  } else {
    updatePageInput();
  }
};

const updatePageInput = () => {
  pageInput.value = currentPage.value + 1;
};

// 缩放方法
const zoomIn = () => {
  if (zoom.value < 3) {
    zoom.value += 0.1;
    renderCurrentPage();
  }
};

const zoomOut = () => {
  if (zoom.value > 0.5) {
    zoom.value -= 0.1;
    renderCurrentPage();
  }
};

const resetZoom = () => {
  zoom.value = 1;
  renderCurrentPage();
};

// 键盘事件处理
const handleKeydown = (e) => {
  switch (e.key) {
    case 'ArrowLeft':
      if (e.ctrlKey || e.metaKey) {
        firstPage();
      } else {
        prevPage();
      }
      break;
    case 'ArrowRight':
      if (e.ctrlKey || e.metaKey) {
        lastPage();
      } else {
        nextPage();
      }
      break;
    case 'Home':
      firstPage();
      break;
    case 'End':
      lastPage();
      break;
    case '+':
    case '=':
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        zoomIn();
      }
      break;
    case '-':
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        zoomOut();
      }
      break;
    case '0':
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        resetZoom();
      }
      break;
  }
};

// 渲染当前页面到 canvas
const renderCurrentPage = async () => {
  if (!pdfDoc.value || pdfPages.value.length === 0) {return;}

  await nextTick();

  const pageNum = currentPage.value + 1;
  try {
    const page = await pdfDoc.value.getPage(pageNum);
    const canvas = document.querySelector(`[data-page-index="${currentPage.value}"]`);
    if (!canvas) {return;}

    const context = canvas.getContext('2d');
    const viewport = page.getViewport({ scale: zoom.value });

    canvas.width = viewport.width;
    canvas.height = viewport.height;

    await page.render({
      canvasContext: context,
      viewport: viewport
    }).promise;
  } catch (err) {
    console.error('[PdfContent] 渲染页面失败:', err);
  }
};

// 加载 PDF
const loadPdf = async () => {
  if (!props.source) {return;}

  loading.value = true;
  error.value = '';
  sourceUrl.value = props.source.url || props.source.path || '';

  try {
    console.log('[PdfContent] 加载 PDF:', props.source.name);

    if (!sourceUrl.value) {
      throw new Error('PDF 文件路径为空');
    }

    // 使用 pdfjs-dist 加载 PDF
    const loadingTask = pdfjsLib.getDocument(sourceUrl.value);
    pdfDoc.value = await loadingTask.promise;

    const pageCount = pdfDoc.value.numPages;
    pdfPages.value = Array.from({ length: pageCount }, (_, index) => ({
      index,
      content: null
    }));

    currentPage.value = 0;
    updatePageInput();

    // 渲染第一页
    await renderCurrentPage();

  } catch (err) {
    console.error('[PdfContent] 加载失败:', err);
    error.value = 'PDF 加载失败: ' + err.message;
  } finally {
    loading.value = false;
  }
};

// 监听 source 变化
watch(() => props.source, (newSource) => {
  if (newSource) {
    loadPdf();
  }
}, { immediate: true });

// 全屏翻页事件处理
const handleFullscreenPageChange = (e) => {
  if (e.detail && e.detail.sourceId === props.source.id) {
    if (e.detail.direction === 'prev') {
      prevPage();
    } else if (e.detail.direction === 'next') {
      nextPage();
    }
  }
};

onMounted(() => {
  loadPdf();
  document.addEventListener('keydown', handleKeydown);
  document.addEventListener('doc-page-change', handleFullscreenPageChange);
});

onUnmounted(() => {
  document.removeEventListener('keydown', handleKeydown);
  document.removeEventListener('doc-page-change', handleFullscreenPageChange);
  if (pdfDoc.value) {
    pdfDoc.value.destroy();
    pdfDoc.value = null;
  }
});
</script>

<style scoped lang="scss">
.pdf-content {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #fff;
  overflow: hidden;
}

.pdf-container {
  flex: 1;
  overflow: auto;
}

.pdf-viewer {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.page-viewer {
  flex: 1;
  overflow: auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding: 20px;
  transform-origin: center top;
}

.pdf-page {
  width: 100%;
  max-width: 800px;
  min-height: 600px;
  background: #fff;
  border: 1px solid #e0e0e0;
  border-radius: 8px;
  box-shadow: 0 2px 12px rgba(0, 0, 0, 0.08);
  margin-bottom: 20px;
  display: none;
  position: relative;

  &.active {
    display: block;
  }
}

.pdf-canvas {
  width: 100%;
  height: auto;
}

.page-overlay {
  position: absolute;
  bottom: 10px;
  right: 10px;
  background: rgba(0, 0, 0, 0.5);
  color: white;
  padding: 4px 10px;
  border-radius: 4px;
  font-size: 12px;
}

/* 翻页控制 */
.page-controls {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 20px;
  background: #f8f9fa;
  border-top: 1px solid #e0e0e0;
}

.control-left,
.control-right {
  display: flex;
  gap: 8px;
}

.control-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}

.page-info {
  display: flex;
  align-items: center;
  gap: 4px;
}

.page-input {
  width: 60px;
  text-align: center;
}

.page-divider {
  color: #999;
}

.page-total {
  color: #666;
  font-size: 14px;
}

.progress-bar {
  width: 200px;
  height: 4px;
  background: #e0e0e0;
  border-radius: 2px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: #4299e1;
  transition: width 0.3s ease;
}

/* 工具栏 */
.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 20px;
  background: #fff;
  border-bottom: 1px solid #e0e0e0;
}

.view-modes {
  display: flex;
  gap: 4px;
}

.zoom-controls {
  display: flex;
  align-items: center;
  gap: 12px;
}

.zoom-value {
  min-width: 60px;
  text-align: center;
  font-size: 14px;
  color: #666;
  font-weight: 500;
}

/* 备用 iframe */
.pdf-fallback {
  width: 100%;
  height: 100%;
}

.pdf-iframe {
  width: 100%;
  height: 100%;
  min-height: 600px;
}

/* 状态样式 */
.loading-state,
.error-state,
.empty-state {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 16px;
  color: #999;

  p {
    margin: 0;
    font-size: 14px;
  }
}

.error-state {
  color: #f56c6c;
}
</style>
