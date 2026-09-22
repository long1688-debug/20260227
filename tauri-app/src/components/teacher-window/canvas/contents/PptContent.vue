<template>
  <div class="ppt-content">
    <!-- PPT 预览容器 -->
    <div
      v-if="slides.length > 0"
      class="slides-container"
    >
      <!-- 当前幻灯片 -->
      <div
        class="slide-viewer"
        :style="{ transform: `scale(${zoom})` }"
      >
        <div
          v-for="(slide, index) in slides"
          :key="index"
          class="slide-content"
          :class="{ active: currentSlideIndex === index }"
          v-html="slide.content"
        />
      </div>

      <!-- 幻灯片导航 -->
      <div
        v-if="slides.length > 1"
        class="slide-navigation"
      >
        <div class="nav-left">
          <el-button
            size="small"
            :disabled="currentSlideIndex === 0"
            :icon="DArrowLeft"
            title="第一张"
            @click="firstSlide"
          />
          <el-button
            size="small"
            :disabled="currentSlideIndex === 0"
            :icon="ArrowLeft"
            title="上一张"
            @click="prevSlide"
          />
        </div>

        <div class="nav-center">
          <div class="slide-info">
            <el-input
              v-model.number="pageInput"
              type="number"
              :min="1"
              :max="slides.length"
              class="page-input"
              @change="goToSlide"
              @keyup.enter="goToSlide"
            />
            <span class="slide-divider">/</span>
            <span class="slide-total">{{ slides.length }}</span>
          </div>
          <div class="progress-bar">
            <div
              class="progress-fill"
              :style="{ width: progressPercent + '%' }"
            />
          </div>
          <!-- 幻灯片缩略图 -->
          <div class="thumbnails">
            <div
              v-for="(slide, index) in slides"
              :key="index"
              class="thumbnail-item"
              :class="{ active: currentSlideIndex === index }"
              @click="goToSlideIndex(index)"
            >
              <span>{{ index + 1 }}</span>
            </div>
          </div>
        </div>

        <div class="nav-right">
          <el-button
            size="small"
            :disabled="currentSlideIndex >= slides.length - 1"
            :icon="ArrowRight"
            title="下一张"
            @click="nextSlide"
          />
          <el-button
            size="small"
            :disabled="currentSlideIndex >= slides.length - 1"
            :icon="DArrowRight"
            title="最后一张"
            @click="lastSlide"
          />
        </div>
      </div>

      <!-- 缩放控制 -->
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

    <!-- 加载状态 -->
    <div
      v-else-if="loading"
      class="loading-state"
    >
      <el-icon class="is-loading">
        <Loading />
      </el-icon>
      <p>正在解析 PPT...</p>
    </div>

    <!-- 错误状态 -->
    <div
      v-else-if="error"
      class="error-state"
    >
      <el-icon><Warning /></el-icon>
      <p>{{ error }}</p>
    </div>

    <!-- 空状态 -->
    <div
      v-else
      class="empty-state"
    >
      <el-icon :size="64">
        <Document />
      </el-icon>
      <p>暂无 PPT 内容</p>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import {
  Document, ArrowLeft, ArrowRight, Loading, Warning, ZoomIn, ZoomOut, Refresh,
  DArrowLeft, DArrowRight
} from '@element-plus/icons-vue';
import JSZip from 'jszip';

const props = defineProps({
  source: {
    type: Object,
    required: true
  }
});

// 状态
const slides = ref([]);
const currentSlideIndex = ref(0);
const pageInput = ref(1);
const zoom = ref(1);
const loading = ref(false);
const error = ref('');

// 计算属性
const progressPercent = computed(() => {
  if (slides.value.length <= 1) {return 100;}
  return ((currentSlideIndex.value + 1) / slides.value.length) * 100;
});

// 方法
const firstSlide = () => {
  currentSlideIndex.value = 0;
  updatePageInput();
};

const prevSlide = () => {
  if (currentSlideIndex.value > 0) {
    currentSlideIndex.value--;
    updatePageInput();
  }
};

const nextSlide = () => {
  if (currentSlideIndex.value < slides.value.length - 1) {
    currentSlideIndex.value++;
    updatePageInput();
  }
};

const lastSlide = () => {
  currentSlideIndex.value = slides.value.length - 1;
  updatePageInput();
};

const goToSlide = () => {
  const page = parseInt(pageInput.value);
  if (page && page >= 1 && page <= slides.value.length) {
    currentSlideIndex.value = page - 1;
  } else {
    updatePageInput();
  }
};

const goToSlideIndex = (index) => {
  currentSlideIndex.value = index;
  updatePageInput();
};

const updatePageInput = () => {
  pageInput.value = currentSlideIndex.value + 1;
};

const zoomIn = () => {
  if (zoom.value < 3) {
    zoom.value += 0.1;
  }
};

const zoomOut = () => {
  if (zoom.value > 0.5) {
    zoom.value -= 0.1;
  }
};

const resetZoom = () => {
  zoom.value = 1;
};

// 键盘事件处理
const handleKeydown = (e) => {
  switch (e.key) {
    case 'ArrowLeft':
      if (e.ctrlKey || e.metaKey) {
        firstSlide();
      } else {
        prevSlide();
      }
      break;
    case 'ArrowRight':
      if (e.ctrlKey || e.metaKey) {
        lastSlide();
      } else {
        nextSlide();
      }
      break;
    case 'Home':
      firstSlide();
      break;
    case 'End':
      lastSlide();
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

/**
 * 从 PPTX 文件中提取幻灯片内容
 * PPTX 是 ZIP 格式，内部结构：
 * - ppt/slides/slide1.xml, slide2.xml, ...  幻灯片内容
 * - ppt/presentation.xml                     演示文稿信息（含幻灯片尺寸）
 * - ppt/slideLayouts/                        幻灯片版式
 * - ppt/media/                               媒体文件（图片等）
 */
const loadPpt = async () => {
  if (!props.source) {return;}

  loading.value = true;
  error.value = '';

  try {
    console.log('[PptContent] 加载 PPT:', props.source.name || props.source.url);

    // 获取文件数据
    let arrayBuffer;
    if (props.source.file) {
      // 直接传入 File 对象
      arrayBuffer = await props.source.file.arrayBuffer();
    } else if (props.source.url) {
      // 通过 URL 获取
      const response = await fetch(props.source.url);
      if (!response.ok) {
        throw new Error(`无法加载文件: ${response.status} ${response.statusText}`);
      }
      arrayBuffer = await response.arrayBuffer();
    } else {
      throw new Error('缺少文件数据或 URL');
    }

    // 使用 JSZip 解析 PPTX（ZIP 格式）
    const zip = await JSZip.loadAsync(arrayBuffer);

    // 查找所有幻灯片文件
    const slideFiles = [];
    Object.keys(zip.files).forEach(path => {
      const match = path.match(/^ppt\/slides\/slide(\d+)\.xml$/);
      if (match) {
        slideFiles.push({
          path: path,
          number: parseInt(match[1])
        });
      }
    });

    // 按幻灯片编号排序
    slideFiles.sort((a, b) => a.number - b.number);

    if (slideFiles.length === 0) {
      throw new Error('PPTX 文件中未找到幻灯片');
    }

    console.log(`[PptContent] 找到 ${slideFiles.length} 张幻灯片`);

    // 获取幻灯片尺寸（用于设置 aspect-ratio）
    let slideWidth = 960;
    let slideHeight = 540;
    try {
      const presentationXml = await zip.file('ppt/presentation.xml').async('text');
      const sizeMatch = presentationXml.match(/<p:sldSz[^>]*cx="(\d+)"[^>]*cy="(\d+)"/);
      if (sizeMatch) {
        // PPTX 使用 EMU 单位（914400 EMU = 1 英寸）
        slideWidth = Math.round(parseInt(sizeMatch[1]) / 9525);  // EMU to pixels (approx)
        slideHeight = Math.round(parseInt(sizeMatch[2]) / 9525);
      }
    } catch (e) {
      console.warn('[PptContent] 无法读取幻灯片尺寸，使用默认值');
    }

    // 解析每张幻灯片
    const parsedSlides = [];
    for (const slideFile of slideFiles) {
      const xmlContent = await zip.file(slideFile.path).async('text');
      const slideHtml = parseSlideXmlToHtml(xmlContent, slideWidth, slideHeight);
      parsedSlides.push({
        content: slideHtml,
        width: slideWidth,
        height: slideHeight
      });
    }

    slides.value = parsedSlides;
    currentSlideIndex.value = 0;
    updatePageInput();

    console.log(`[PptContent] PPT 解析完成: ${parsedSlides.length} 张幻灯片`);

  } catch (err) {
    console.error('[PptContent] 加载失败:', err);
    error.value = 'PPT 加载失败: ' + err.message;

    // 降级：显示错误占位幻灯片
    slides.value = [{
      content: `<div style="padding: 40px; text-align: center;">
        <h2 style="color: #f56c6c;">加载失败</h2>
        <p style="color: #909399; margin-top: 16px;">${err.message}</p>
        <p style="color: #909399; margin-top: 8px; font-size: 14px;">请确保文件是有效的 .pptx 格式</p>
      </div>`
    }];
    currentSlideIndex.value = 0;
    updatePageInput();
  } finally {
    loading.value = false;
  }
};

/**
 * 将幻灯片 XML 解析为 HTML
 * PPTX 幻灯片 XML 结构：
 * - <p:sp> 形状（文本框、矩形等）
 *   - <p:txBody> 文本内容
 *     - <a:p> 段落
 *       - <a:r> 文本运行
 *         - <a:t> 实际文本
 * - <p:pic> 图片
 *   - <p:blipFill> 图片填充
 * - <a:off x="..." y="..."/> 位置
 * - <a:ext cx="..." cy="..."/> 尺寸
 */
const parseSlideXmlToHtml = (xml, slideWidth, slideHeight) => {
  try {
    const parser = new DOMParser();
    const doc = parser.parseFromString(xml, 'text/xml');

    // 检查解析错误
    const parseError = doc.querySelector('parsererror');
    if (parseError) {
      return `<div style="padding: 40px; color: #f56c6c;">XML 解析错误</div>`;
    }

    // 收集所有形状和图片
    const elements = [];

    // 辅助函数：兼容命名空间前缀获取元素
    const getElements = (parent, tagNames) => {
      const results = [];
      for (const tagName of tagNames) {
        const found = parent.getElementsByTagName(tagName);
        for (let i = 0; i < found.length; i++) {
          results.push(found[i]);
        }
      }
      return results;
    };

    // 辅助函数：获取单个子元素（兼容多种命名空间前缀）
    const getChild = (parent, tagNames) => {
      for (const tagName of tagNames) {
        const found = parent.getElementsByTagName(tagName);
        if (found.length > 0) {return found[0];}
      }
      return null;
    };

    // 解析文本形状 <p:sp>
    const shapes = getElements(doc, ['p:sp', 'sp']);
    shapes.forEach(shape => {
      const textParts = [];
      const paragraphs = getElements(shape, ['a:p', 'p']);
      paragraphs.forEach(p => {
        const runs = getElements(p, ['a:r', 'r']);
        let paragraphText = '';
        runs.forEach(r => {
          const t = getChild(r, ['a:t', 't']);
          if (t && t.textContent) {
            paragraphText += t.textContent;
          }
        });
        if (paragraphText) {
          textParts.push(paragraphText);
        }
      });

      // 获取位置和尺寸
      const off = getChild(shape, ['a:off', 'off']);
      const ext = getChild(shape, ['a:ext', 'ext']);
      let style = '';
      if (off && ext) {
        const x = parseInt(off.getAttribute('x') || '0') / 9525;
        const y = parseInt(off.getAttribute('y') || '0') / 9525;
        const cx = parseInt(ext.getAttribute('cx') || '0') / 9525;
        const cy = parseInt(ext.getAttribute('cy') || '0') / 9525;
        style = `position:absolute;left:${x}px;top:${y}px;width:${cx}px;height:${cy}px;`;
      }

      if (textParts.length > 0) {
        const textHtml = textParts.map(t => `<div style="margin: 4px 0;">${escapeHtml(t)}</div>`).join('');
        elements.push({
          type: 'text',
          style: style,
          html: textHtml,
          text: textParts.join(' ')
        });
      }
    });

    // 解析图片 <p:pic>
    const pics = getElements(doc, ['p:pic', 'pic']);
    pics.forEach(pic => {
      const off = getChild(pic, ['a:off', 'off']);
      const ext = getChild(pic, ['a:ext', 'ext']);
      let style = '';
      if (off && ext) {
        const x = parseInt(off.getAttribute('x') || '0') / 9525;
        const y = parseInt(off.getAttribute('y') || '0') / 9525;
        const cx = parseInt(ext.getAttribute('cx') || '0') / 9525;
        const cy = parseInt(ext.getAttribute('cy') || '0') / 9525;
        style = `position:absolute;left:${x}px;top:${y}px;width:${cx}px;height:${cy}px;`;
      }
      elements.push({
        type: 'image',
        style: style,
        html: '<div style="width:100%;height:100%;background:#f0f0f0;display:flex;align-items:center;justify-content:center;color:#999;font-size:12px;">图片</div>'
      });
    });

    // 构建幻灯片 HTML
    const aspectRatio = slideWidth / slideHeight;
    const elementsHtml = elements.map(el => {
      return `<div style="${el.style}overflow:hidden;">${el.html}</div>`;
    }).join('');

    return `<div style="position:relative;width:100%;height:100%;background:#fff;overflow:hidden;">${elementsHtml}</div>`;
  } catch (e) {
    console.error('[PptContent] 解析幻灯片 XML 失败:', e);
    return `<div style="padding: 40px; color: #f56c6c;">幻灯片解析失败</div>`;
  }
};

/**
 * HTML 转义
 */
const escapeHtml = (text) => {
  const div = document.createElement('div');
  div.textContent = text;
  return div.innerHTML;
};

// 监听 source 变化
watch(() => props.source, (newSource) => {
  if (newSource) {
    loadPpt();
  }
}, { immediate: true });

// 全屏翻页事件处理
const handleFullscreenPageChange = (e) => {
  if (e.detail && e.detail.sourceId === props.source.id) {
    if (e.detail.direction === 'prev') {
      prevSlide();
    } else if (e.detail.direction === 'next') {
      nextSlide();
    }
  }
};

onMounted(() => {
  loadPpt();
  document.addEventListener('keydown', handleKeydown);
  document.addEventListener('doc-page-change', handleFullscreenPageChange);
});

onUnmounted(() => {
  document.removeEventListener('keydown', handleKeydown);
  document.removeEventListener('doc-page-change', handleFullscreenPageChange);
});
</script>

<style scoped lang="scss">
.ppt-content {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #fff;
  overflow: hidden;
}

.slides-container {
  flex: 1;
  display: flex;
  flex-direction: column;
  position: relative;
}

.slide-viewer {
  flex: 1;
  overflow: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
  transform-origin: center center;
}

.slide-content {
  width: 100%;
  max-width: 960px;
  aspect-ratio: 16 / 9;
  background: #fff;
  box-shadow: 0 4px 20px rgba(0, 0, 0, 0.15);
  border-radius: 8px;
  display: none;

  &.active {
    display: block;
  }

  :deep(*) {
    max-width: 100%;
  }

  :deep(h1) {
    font-size: 32px;
    color: #333;
    margin-bottom: 16px;
  }

  :deep(h2) {
    font-size: 24px;
    color: #444;
    margin-bottom: 12px;
  }

  :deep(p) {
    font-size: 16px;
    line-height: 1.8;
    color: #666;
  }

  :deep(ul) {
    padding-left: 24px;
  }

  :deep(li) {
    font-size: 16px;
    line-height: 2;
    color: #555;
  }
}

/* 幻灯片导航 */
.slide-navigation {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 20px;
  background: #f8f9fa;
  border-top: 1px solid #e0e0e0;
}

.nav-left,
.nav-right {
  display: flex;
  gap: 8px;
}

.nav-center {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}

.slide-info {
  display: flex;
  align-items: center;
  gap: 4px;
}

.page-input {
  width: 60px;
  text-align: center;
}

.slide-divider {
  color: #999;
}

.slide-total {
  color: #666;
  font-size: 14px;
}

.progress-bar {
  width: 250px;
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

/* 缩略图 */
.thumbnails {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  justify-content: center;
  max-width: 300px;
}

.thumbnail-item {
  width: 28px;
  height: 28px;
  border-radius: 4px;
  background: #e0e0e0;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  font-size: 12px;
  color: #666;
  transition: all 0.2s;

  &:hover {
    background: #c0c0c0;
  }

  &.active {
    background: #4299e1;
    color: white;
  }
}

/* 缩放控制 */
.zoom-controls {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 10px;
  background: #fff;
  border-bottom: 1px solid #e0e0e0;
}

.zoom-value {
  min-width: 60px;
  text-align: center;
  font-size: 14px;
  color: #666;
  font-weight: 500;
}

/* 状态样式 */
.loading-state,
.error-state,
.empty-state {
  flex: 1;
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
