<template>
  <div class="mindmap-container">
    <!-- 思维导图画布 -->
    <div
      v-show="mindmapInstance"
      class="mindmap-canvas-wrapper"
    >
      <div
        ref="mindmapCanvas"
        class="mindmap-canvas"
      />
    </div>

    <!-- 空状态 -->
    <div
      v-if="!mindmapInstance"
      class="empty-state"
    >
      <el-icon :size="64">
        <Connection />
      </el-icon>
      <h3>思维导图编辑器</h3>
      <p>创建新导图或加载已有文件开始编辑</p>
      <div class="empty-actions">
        <el-button
          type="primary"
          @click="createNewMindmap"
        >
          <el-icon><Plus /></el-icon>
          创建新导图
        </el-button>
        <el-button @click="loadMindmap">
          <el-icon><FolderOpened /></el-icon>
          加载导图
        </el-button>
      </div>
    </div>

    <!-- 工具栏 -->
    <div
      v-if="mindmapInstance"
      class="mindmap-toolbar"
    >
      <el-button-group>
        <el-button
          size="small"
          title="放大"
          @click="zoomIn"
        >
          <el-icon><ZoomIn /></el-icon>
        </el-button>
        <el-button
          size="small"
          disabled
        >
          <span class="zoom-text">{{ Math.round(zoom * 100) }}%</span>
        </el-button>
        <el-button
          size="small"
          title="缩小"
          @click="zoomOut"
        >
          <el-icon><ZoomOut /></el-icon>
        </el-button>
        <el-button
          size="small"
          title="重置缩放"
          @click="resetZoom"
        >
          <el-icon><Refresh /></el-icon>
        </el-button>
        <el-button
          size="small"
          title="适应屏幕"
          @click="fitToScreen"
        >
          <el-icon><FullScreen /></el-icon>
        </el-button>
      </el-button-group>

      <el-button-group style="margin-left: 12px;">
        <el-button
          size="small"
          title="新建"
          @click="createNewMindmap"
        >
          <el-icon><Plus /></el-icon>
        </el-button>
        <el-button
          size="small"
          title="加载"
          @click="loadMindmap"
        >
          <el-icon><FolderOpened /></el-icon>
        </el-button>
        <el-button
          size="small"
          title="保存"
          @click="saveMindmap"
        >
          <el-icon><Document /></el-icon>
        </el-button>
      </el-button-group>

      <el-select
        v-model="exportFormat"
        size="small"
        style="width: 90px; margin-left: 12px;"
        placeholder="导出"
      >
        <el-option
          label="JSON"
          value="json"
        />
        <el-option
          label="SVG"
          value="svg"
        />
        <el-option
          label="PNG"
          value="png"
        />
      </el-select>
      <el-button
        size="small"
        type="primary"
        style="margin-left: 4px;"
        @click="exportMindmap"
      >
        <el-icon><Download /></el-icon>
        导出
      </el-button>
    </div>

    <!-- 加载提示 -->
    <div
      v-if="isLoading"
      class="loading-overlay"
    >
      <el-icon
        class="is-loading"
        :size="32"
      >
        <Loading />
      </el-icon>
      <p>{{ loadingText }}</p>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted, nextTick } from 'vue';
import { ElMessage } from 'element-plus';
import {
  Connection, Plus, ZoomIn, ZoomOut, Refresh, Download, Document,
  FolderOpened, FullScreen, Loading
} from '@element-plus/icons-vue';
import MindElixir from 'mind-elixir';
import 'mind-elixir/style';
import { readTextFile, writeTextFile, writeFile } from '@tauri-apps/plugin-fs';
import { save, open } from '@tauri-apps/plugin-dialog';
import { inferAndConvert, createEmptyMindmap } from '@/utils/mindmapConverter';

// 状态
const mindmapCanvas = ref(null);
const mindmapInstance = ref(null);
const zoom = ref(1);
const exportFormat = ref('json');
const isLoading = ref(false);
const loadingText = ref('');

let instance = null;

/**
 * 初始化 MindElixir 实例
 */
const initMindElixir = () => {
  if (!mindmapCanvas.value) {return null;}

  // 销毁旧实例
  destroyMindElixir();

  instance = new MindElixir({
    el: mindmapCanvas.value,
    direction: 2,        // 左右展开
    editable: true,      // 可编辑
    toolBar: true,       // 显示内置工具栏
    contextMenu: true,   // 显示右键菜单
    allowUndo: true
  });

  mindmapInstance.value = instance;
  return instance;
};

/**
 * 销毁 MindElixir 实例
 */
const destroyMindElixir = () => {
  if (instance) {
    try {
      instance.destroy();
    } catch (e) {
      console.warn('[MindMap] 销毁实例失败:', e);
    }
    instance = null;
    mindmapInstance.value = null;
  }
};

/**
 * 创建新的思维导图
 */
const createNewMindmap = async () => {
  const data = createEmptyMindmap('中心主题');

  // 确保画布容器存在
  await nextTick();

  const inst = initMindElixir();
  if (!inst) {
    ElMessage.error('无法创建思维导图实例');
    return;
  }

  inst.init(data);
  inst.toCenter();

  setTimeout(() => {
    if (inst && inst.scaleFit) {
      inst.scaleFit();
      zoom.value = 1;
    }
  }, 200);

  ElMessage.success('已创建新的思维导图');
};

/**
 * 加载思维导图文件
 */
const loadMindmap = async () => {
  try {
    const selected = await open({
      title: '选择思维导图文件',
      multiple: false,
      filters: [
        { name: '思维导图文件', extensions: ['json', 'mm', 'xml'] },
        { name: '所有文件', extensions: ['*'] }
      ]
    });

    if (!selected) {return;}

    isLoading.value = true;
    loadingText.value = '正在读取文件...';

    const content = await readTextFile(selected);
    const ext = selected.split('.').pop()?.toLowerCase();

    loadingText.value = '正在解析导图...';

    // 确保画布容器存在
    await nextTick();

    const inst = initMindElixir();
    if (!inst) {
      throw new Error('无法创建思维导图实例');
    }

    let mindmapData;
    try {
      mindmapData = await inferAndConvert(content, ext);
    } catch (convertError) {
      console.warn('[MindMap] 格式转换失败:', convertError.message);
      mindmapData = createEmptyMindmap('加载失败');
      ElMessage.warning('文件格式无法识别，已创建空导图');
    }

    inst.init(mindmapData);
    inst.toCenter();

    setTimeout(() => {
      if (inst && inst.scaleFit) {
        inst.scaleFit();
        zoom.value = 1;
      }
    }, 200);

    ElMessage.success('思维导图加载成功');
  } catch (error) {
    console.error('[MindMap] 加载失败:', error);
    ElMessage.error('加载失败: ' + error.message);
  } finally {
    isLoading.value = false;
  }
};

/**
 * 保存思维导图
 */
const saveMindmap = async () => {
  if (!instance) {
    ElMessage.warning('请先创建或加载思维导图');
    return;
  }

  try {
    const filePath = await save({
      title: '保存思维导图',
      defaultPath: '思维导图.json',
      filters: [
        { name: 'JSON 文件', extensions: ['json'] },
        { name: '所有文件', extensions: ['*'] }
      ]
    });

    if (!filePath) {return;}

    const data = instance.getData();
    const content = JSON.stringify(data, null, 2);
    await writeTextFile(filePath, content);
    ElMessage.success('思维导图已保存');
  } catch (error) {
    console.error('[MindMap] 保存失败:', error);
    ElMessage.error('保存失败: ' + error.message);
  }
};

/**
 * 导出思维导图
 */
const exportMindmap = async () => {
  if (!instance) {
    ElMessage.warning('请先创建或加载思维导图');
    return;
  }

  const format = exportFormat.value;
  if (!format) {
    ElMessage.warning('请选择导出格式');
    return;
  }

  try {
    let content, extension, isBinary = false;

    switch (format) {
      case 'json': {
        const data = instance.getData();
        content = JSON.stringify(data, null, 2);
        extension = 'json';
        break;
      }
      case 'svg': {
        const svgEl = instance.exportSvg();
        if (!svgEl) {
          ElMessage.error('导出 SVG 失败');
          return;
        }
        // exportSvg 可能返回字符串或 Blob
        if (svgEl instanceof Blob) {
          const buffer = await svgEl.arrayBuffer();
          content = new Uint8Array(buffer);
        } else {
          content = typeof svgEl === 'string' ? svgEl : new XMLSerializer().serializeToString(svgEl);
        }
        extension = 'svg';
        isBinary = content instanceof Uint8Array;
        break;
      }
      case 'png': {
        const pngBlob = await instance.exportPng();
        if (!pngBlob) {
          ElMessage.error('导出 PNG 失败');
          return;
        }
        const buffer = await pngBlob.arrayBuffer();
        content = new Uint8Array(buffer);
        extension = 'png';
        isBinary = true;
        break;
      }
      default:
        ElMessage.warning('不支持的导出格式: ' + format);
        return;
    }

    const filePath = await save({
      title: '导出思维导图',
      defaultPath: `思维导图.${extension}`,
      filters: [{ name: `${format.toUpperCase()} 文件`, extensions: [extension] }]
    });

    if (!filePath) {return;}

    if (isBinary) {
      await writeFile(filePath, content);
    } else {
      await writeTextFile(filePath, content);
    }

    ElMessage.success(`已导出 ${format.toUpperCase()} 文件`);
  } catch (error) {
    console.error('[MindMap] 导出失败:', error);
    ElMessage.error('导出失败: ' + error.message);
  }
};

/**
 * 缩放控制
 */
const zoomIn = () => {
  if (!instance) {return;}
  zoom.value = Math.min(zoom.value + 0.1, 3);
  instance.scale(zoom.value);
};

const zoomOut = () => {
  if (!instance) {return;}
  zoom.value = Math.max(zoom.value - 0.1, 0.3);
  instance.scale(zoom.value);
};

const resetZoom = () => {
  if (!instance) {return;}
  zoom.value = 1;
  instance.scale(1);
};

const fitToScreen = () => {
  if (!instance) {return;}
  if (instance.scaleFit) {
    instance.scaleFit();
    // scaleFit 后更新 zoom 显示值（近似为 1）
    zoom.value = 1;
  }
};

// 组件挂载时初始化
onMounted(() => {
  console.log('[MindMap] 组件已挂载');
});

// 组件卸载时清理
onUnmounted(() => {
  destroyMindElixir();
});

// 暴露方法给父组件
defineExpose({
  loadMindmap,
  createNewMindmap,
  saveMindmap,
  exportMindmap
});
</script>

<style scoped lang="scss">
.mindmap-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #f5f7fa;
  position: relative;
  overflow: hidden;
}

.mindmap-canvas-wrapper {
  flex: 1;
  overflow: hidden;
  position: relative;

  .mindmap-canvas {
    width: 100%;
    height: 100%;
  }
}

.empty-state {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: #909399;

  h3 {
    margin: 0;
    font-size: 20px;
    color: #303133;
  }

  p {
    margin: 0;
    font-size: 14px;
  }

  .empty-actions {
    display: flex;
    gap: 12px;
    margin-top: 12px;
  }
}

.mindmap-toolbar {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 8px 12px;
  background: #fff;
  border-bottom: 1px solid #e0e0e0;
  z-index: 10;

  .zoom-text {
    font-size: 12px;
    min-width: 40px;
    text-align: center;
  }
}

.loading-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: rgba(255, 255, 255, 0.8);
  z-index: 20;
  gap: 12px;
  color: #606266;

  p {
    margin: 0;
    font-size: 14px;
  }
}
</style>
