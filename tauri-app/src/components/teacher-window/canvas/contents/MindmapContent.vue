<template>
  <div class="mindmap-content">
    <MindmapCore
      v-if="isValidSource && mindmapData"
      :model-value="mindmapData"
      :editable="false"
      @request-edit="emit('request-edit')"
    />

    <div v-else-if="isLoading" class="loading-state">
      <el-icon class="is-loading" :size="48"><Loading /></el-icon>
      <p>加载中...</p>
    </div>

    <div v-else-if="hasError" class="error-state">
      <el-icon :size="48"><WarningFilled /></el-icon>
      <p>思维导图加载失败</p>
      <small>{{ errorMessage || '请检查文件是否有效' }}</small>
      <el-button size="small" type="primary" style="margin-top: 12px" @click="retryLoad">重试</el-button>
    </div>

    <div v-else class="placeholder">
      <el-icon :size="64"><Connection /></el-icon>
      <p>思维导图</p>
      <small>支持 .json, .mm, .xmind, .xml 格式</small>
      <el-button size="small" type="primary" style="margin-top: 12px" @click="handleUpload">上传导图</el-button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue';
import { ElMessage } from 'element-plus';
import { Connection, Loading, WarningFilled } from '@element-plus/icons-vue';
import MindmapCore from './MindmapCore.vue';
import { inferAndConvert, readMindmapFile, createEmptyMindmap } from '@/utils/mindmapConverter';

interface MindNode { topic: string; id: string; children?: MindNode[]; expanded?: boolean }
interface MindData { nodeData: MindNode }

const props = defineProps<{ source: any }>();
const emit = defineEmits(['upload-mindmap', 'request-edit']);

const isLoading = ref(false);
const hasError = ref(false);
const errorMessage = ref('');
const mindmapData = ref<MindData | null>(null);

const isValidSource = computed(() => {
  return props.source?.type === 'mindmap' &&
    (props.source?.file || props.source?.content || props.source?.properties?.isNew);
});

function handleUpload() { emit('upload-mindmap'); }
function retryLoad() { hasError.value = false; loadMindmap(); }

async function loadMindmap() {
  if (!isValidSource.value) return;
  isLoading.value = true;
  hasError.value = false;
  try {
    await nextTick();
    let data: MindData;
    if (props.source.properties?.isNew && props.source.content) {
      data = JSON.parse(props.source.content);
    } else if (props.source.file) {
      const { content, ext } = await readMindmapFile(props.source.file);
      data = await inferAndConvert(content, ext);
    } else {
      data = createEmptyMindmap('中心主题');
    }
    mindmapData.value = data;
    isLoading.value = false;
  } catch (error: any) {
    console.error('[MindmapContent] 思维导图加载失败:', error);
    hasError.value = true;
    errorMessage.value = error?.message || '文件解析失败';
    isLoading.value = false;
  }
}

function onUpdate(d: MindData) {
  mindmapData.value = d;
  if (props.source) props.source.content = JSON.stringify(d);
}
function onSave(d: MindData) {
  onUpdate(d);
  ElMessage.success('思维导图已保存');
}

function handleMindmapUpdated(e: any) {
  const { sourceId, data } = e.detail;
  if (sourceId === props.source?.id && data) {
    mindmapData.value = JSON.parse(JSON.stringify(data));
  }
}

watch(() => props.source?.id, (newId, oldId) => {
  if (newId && newId !== oldId) loadMindmap();
});

watch(() => props.source?.content, (c) => {
  if (!c || !isValidSource.value) return;
  try { mindmapData.value = typeof c === 'string' ? JSON.parse(c) : c; } catch (e) { console.warn('[MindmapContent] content 更新解析失败', e); }
});

onMounted(() => {
  if (isValidSource.value) nextTick(() => loadMindmap());
  document.querySelector('.free-canvas')?.addEventListener('mindmap-updated', handleMindmapUpdated);
});

onUnmounted(() => {
  document.querySelector('.free-canvas')?.removeEventListener('mindmap-updated', handleMindmapUpdated);
});
</script>

<style scoped lang="scss">
.mindmap-content {
  width: 100%;
  height: 100%;
  background: #f7f8fa;
  display: flex;
  flex-direction: column;
  overflow: hidden;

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
    p { margin: 0; font-size: 18px; font-weight: 500; }
    small { font-size: 13px; opacity: 0.7; text-align: center; max-width: 80%; }
  }
  .error-state { color: #fc8181; }
}
</style>
