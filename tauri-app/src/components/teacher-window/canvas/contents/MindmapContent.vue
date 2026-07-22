<template>
  <div class="mindmap-content">
    <!-- 思维导图容器 -->
    <div v-if="isValidSource" class="mindmap-container">
      <div ref="mindmapCanvas" class="mindmap-canvas"></div>

      <!-- 工具栏 -->
      <div class="toolbar">
        <el-button-group size="small">
          <el-button :disabled="zoomLevel <= 50" @click="zoomOut">
            <el-icon><ZoomOut /></el-icon>
          </el-button>
          <el-button disabled>{{ zoomLevel }}%</el-button>
          <el-button :disabled="zoomLevel >= 200" @click="zoomIn">
            <el-icon><ZoomIn /></el-icon>
          </el-button>
        </el-button-group>
        <el-button size="small" @click="fitToScreen">
          <el-icon><FullScreen /></el-icon>
          适应屏幕
        </el-button>
      </div>
    </div>

    <!-- 加载状态 -->
    <div v-else-if="isLoading" class="loading-state">
      <el-icon class="is-loading" :size="48"><Loading /></el-icon>
      <p>加载中...</p>
    </div>

    <!-- 错误状态 -->
    <div v-else-if="hasError" class="error-state">
      <el-icon :size="48"><WarningFilled /></el-icon>
      <p>思维导图加载失败</p>
      <small>{{ errorMessage || '请检查文件是否有效' }}</small>
      <el-button size="small" type="primary" style="margin-top: 12px" @click="retryLoad">
        重试
      </el-button>
    </div>

    <!-- 默认占位符 -->
    <div v-else class="placeholder">
      <el-icon :size="64"><Connection /></el-icon>
      <p>思维导图</p>
      <small>支持 .mm, .json, .xml 格式</small>
      <el-button size="small" type="primary" style="margin-top: 12px" @click="handleUpload">
        上传导图
      </el-button>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue';
import { Connection, Loading, WarningFilled, ZoomIn, ZoomOut, FullScreen } from '@element-plus/icons-vue';
import { ElMessage } from 'element-plus';
import MindElixir from 'mind-elixir';
import 'mind-elixir/style';
import { inferAndConvert, readMindmapFile, createEmptyMindmap } from '@/utils/mindmapConverter';

const props = defineProps({
  source: Object
});

const emit = defineEmits(['upload-mindmap']);

// 状态管理
const mindmapCanvas = ref(null);
const isLoading = ref(false);
const hasError = ref(false);
const errorMessage = ref('');
const zoomLevel = ref(100);

// 思维导图实例
let mindmapInstance = null;

/**
 * 验证源是否有效
 */
const isValidSource = computed(() => {
  return props.source?.type === 'mindmap' && props.source?.file;
});

/**
 * 初始化 mind-elixir 实例
 */
const initMindElixir = () => {
  if (!mindmapCanvas.value) return null;

  // 销毁旧实例
  destroyMindElixir();

  // 创建新实例
  mindmapInstance = new MindElixir({
    el: mindmapCanvas.value,
    direction: 2,        // 左右展开
    editable: false,     // 画布中只读
    toolBar: false,      // 不显示内置工具栏
    contextMenu: false,  // 不显示右键菜单
    allowUndo: false
  });

  return mindmapInstance;
};

/**
 * 销毁 mind-elixir 实例
 */
const destroyMindElixir = () => {
  if (mindmapInstance) {
    try {
      mindmapInstance.destroy();
    } catch (e) {
      console.warn('[MindmapContent] 销毁实例失败:', e);
    }
    mindmapInstance = null;
  }
};

/**
 * 缩放控制 - 使用 mind-elixir 内置 scale 方法
 */
const zoomIn = () => {
  if (!mindmapInstance) return;
  if (zoomLevel.value < 200) {
    zoomLevel.value = Math.min(200, zoomLevel.value + 10);
    mindmapInstance.scale(zoomLevel.value / 100);
  }
};

const zoomOut = () => {
  if (!mindmapInstance) return;
  if (zoomLevel.value > 50) {
    zoomLevel.value = Math.max(50, zoomLevel.value - 10);
    mindmapInstance.scale(zoomLevel.value / 100);
  }
};

const fitToScreen = () => {
  if (!mindmapInstance) return;
  zoomLevel.value = 100;
  mindmapInstance.scaleFit();
};

/**
 * 上传导图
 */
const handleUpload = () => {
  emit('upload-mindmap');
};

/**
 * 重试加载
 */
const retryLoad = () => {
  hasError.value = false;
  loadMindmap();
};

/**
 * 加载思维导图
 */
const loadMindmap = async () => {
  if (!isValidSource.value) return;

  isLoading.value = true;
  hasError.value = false;

  try {
    const file = props.source.file;
    console.log('[MindmapContent] 加载思维导图文件:', file?.name);

    // 读取文件内容
    const { content, ext } = await readMindmapFile(file);

    // 等待 DOM 更新确保容器已渲染
    await nextTick();

    // 初始化 mind-elixir 实例
    const instance = initMindElixir();
    if (!instance) {
      throw new Error('无法创建思维导图实例');
    }

    // 根据文件格式转换数据
    let mindmapData;
    try {
      mindmapData = await inferAndConvert(content, ext);
    } catch (convertError) {
      console.warn('[MindmapContent] 格式转换失败，使用默认空导图:', convertError.message);
      mindmapData = createEmptyMindmap('加载失败 - 请使用正确格式');
    }

    // 初始化思维导图数据
    instance.init(mindmapData);
    instance.toCenter();

    // 尝试适应屏幕
    setTimeout(() => {
      if (instance && instance.scaleFit) {
        instance.scaleFit();
      }
    }, 200);

    isLoading.value = false;
    console.log('[MindmapContent] 思维导图加载成功');
  } catch (error) {
    console.error('[MindmapContent] 思维导图加载失败:', error);
    hasError.value = true;
    errorMessage.value = error.message || '文件解析失败';
    isLoading.value = false;
    destroyMindElixir();
  }
};

// 监听source变化
watch(() => props.source?.id, (newId, oldId) => {
  if (newId && newId !== oldId) {
    loadMindmap();
  }
});

// 组件挂载时加载思维导图
onMounted(() => {
  if (isValidSource.value) {
    nextTick(() => {
      loadMindmap();
    });
  }
});

// 组件卸载时清理资源
onUnmounted(() => {
  destroyMindElixir();
});
</script>

<style scoped lang="scss">
.mindmap-content {
  width: 100%;
  height: 100%;
  background: #f5f5f5;
  display: flex;
  flex-direction: column;
  overflow: hidden;

  .mindmap-container {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;

    .mindmap-canvas {
      flex: 1;
      width: 100%;
      height: 100%;
      overflow: auto;
    }

    .toolbar {
      position: absolute;
      bottom: 12px;
      right: 12px;
      background: rgba(255, 255, 255, 0.95);
      padding: 8px;
      border-radius: 6px;
      box-shadow: 0 2px 8px rgba(0, 0, 0, 0.15);
      display: flex;
      gap: 8px;
      z-index: 10;
    }
  }

  .loading-state,
  .error-state,
  .placeholder {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: #718096;
    gap: 16px;
    padding: 20px;

    p {
      margin: 0;
      font-size: 18px;
      font-weight: 500;
    }

    small {
      font-size: 13px;
      opacity: 0.7;
      text-align: center;
      max-width: 80%;
    }
  }

  .error-state {
    color: #fc8181;
  }
}
</style>
