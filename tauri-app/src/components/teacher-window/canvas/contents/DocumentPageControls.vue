<template>
  <div class="document-page-controls">
    <!-- 翻页按钮 -->
    <div class="page-nav">
      <el-button
        size="small"
        :icon="ChevronDoubleLeft"
        @click="goToFirst"
        :disabled="currentPage <= 1"
        title="第一页"
      />
      <el-button
        size="small"
        :icon="ArrowLeft"
        @click="goToPrev"
        :disabled="currentPage <= 1"
        title="上一页"
      />
    </div>

    <!-- 页码信息 -->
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

    <!-- 进度条 -->
    <div class="progress-bar">
      <div
        class="progress-fill"
        :style="{ width: progressPercent + '%' }"
      ></div>
    </div>

    <!-- 翻页按钮 -->
    <div class="page-nav">
      <el-button
        size="small"
        :icon="ChevronRight"
        @click="goToNext"
        :disabled="currentPage >= totalPages"
        title="下一页"
      />
      <el-button
        size="small"
        :icon="ArrowRight"
        @click="goToLast"
        :disabled="currentPage >= totalPages"
        title="最后一页"
      />
    </div>

    <!-- 缩放控制 -->
    <div class="zoom-controls">
      <el-button
        size="small"
        :icon="ZoomOut"
        @click="zoomOut"
        :disabled="zoom <= 0.5"
        title="缩小"
      />
      <span class="zoom-value">{{ Math.round(zoom * 100) }}%</span>
      <el-button
        size="small"
        :icon="ZoomIn"
        @click="zoomIn"
        :disabled="zoom >= 3"
        title="放大"
      />
      <el-button
        size="small"
        :icon="Refresh"
        @click="resetZoom"
        title="重置"
      />
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { 
  ArrowLeft, 
  ArrowRight, 
  ChevronLeft, 
  ChevronRight, 
  ChevronDoubleLeft, 
  ChevronDoubleRight,
  ZoomIn, 
  ZoomOut, 
  Refresh 
} from '@element-plus/icons-vue';

const props = defineProps({
  source: {
    type: Object,
    required: true
  },
  modelValue: {
    type: Number,
    default: 1
  },
  total: {
    type: Number,
    default: 1
  }
});

const emit = defineEmits(['update:modelValue', 'page-change']);

// 状态
const currentPage = ref(props.modelValue);
const pageInput = ref(props.modelValue);
const totalPages = ref(props.total);
const zoom = ref(1);

// 计算属性
const progressPercent = computed(() => {
  if (totalPages.value <= 1) return 100;
  return ((currentPage.value) / totalPages.value) * 100;
});

// 翻页方法
const goToFirst = () => {
  setPage(1);
};

const goToPrev = () => {
  if (currentPage.value > 1) {
    setPage(currentPage.value - 1);
  }
};

const goToNext = () => {
  if (currentPage.value < totalPages.value) {
    setPage(currentPage.value + 1);
  }
};

const goToLast = () => {
  setPage(totalPages.value);
};

const goToPage = () => {
  const page = parseInt(pageInput.value);
  if (page && page >= 1 && page <= totalPages.value) {
    setPage(page);
  } else {
    updatePageInput();
  }
};

const setPage = (page: number) => {
  currentPage.value = page;
  updatePageInput();
  emit('update:modelValue', page);
  emit('page-change', {
    sourceId: props.source.id,
    page,
    total: totalPages.value
  });
};

const updatePageInput = () => {
  pageInput.value = currentPage.value;
};

// 缩放方法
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
const handleKeydown = (e: KeyboardEvent) => {
  switch (e.key) {
    case 'ArrowLeft':
      if (e.ctrlKey || e.metaKey) {
        goToFirst();
      } else {
        goToPrev();
      }
      break;
    case 'ArrowRight':
      if (e.ctrlKey || e.metaKey) {
        goToLast();
      } else {
        goToNext();
      }
      break;
    case 'Home':
      goToFirst();
      break;
    case 'End':
      goToLast();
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

// 监听props变化
watch(() => props.modelValue, (newVal) => {
  currentPage.value = newVal;
  updatePageInput();
});

watch(() => props.total, (newVal) => {
  totalPages.value = newVal;
});

onMounted(() => {
  document.addEventListener('keydown', handleKeydown);
});

onUnmounted(() => {
  document.removeEventListener('keydown', handleKeydown);
});
</script>

<style scoped lang="scss">
.document-page-controls {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 16px;
  padding: 12px 20px;
  background: rgba(0, 0, 0, 0.8);
  border-radius: 8px;
}

.page-nav {
  display: flex;
  gap: 4px;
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
  min-width: 30px;
}

.progress-bar {
  width: 200px;
  height: 4px;
  background: #374151;
  border-radius: 2px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: #4299e1;
  transition: width 0.3s ease;
}

.zoom-controls {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: 16px;
  padding-left: 16px;
  border-left: 1px solid #374151;
}

.zoom-value {
  min-width: 50px;
  text-align: center;
  font-size: 12px;
  color: #999;
}
</style>