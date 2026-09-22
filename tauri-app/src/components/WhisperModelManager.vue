<template>
  <div class="whisper-model-manager">
    <!-- 面板头部 -->
    <div class="panel-header">
      <div class="panel-title">
        <el-icon><Download /></el-icon>
        <span>Whisper 模型管理</span>
      </div>
      <el-tag
        size="small"
        :type="currentModel ? 'success' : 'info'"
      >
        {{ currentModel ? `当前: ${currentModel.name}` : '未加载' }}
      </el-tag>
    </div>

    <!-- 存储用量 -->
    <div class="storage-bar">
      <el-icon><Coin /></el-icon>
      <span class="storage-text">
        已预装 {{ storage.count }} 个模型，占用 {{ storage.totalSizeMB }} MB
      </span>
    </div>

    <!-- 模型列表 -->
    <div class="model-list">
      <div
        v-for="model in modelList"
        :key="model.id"
        class="model-card"
        :class="{
          'is-current': model.id === currentModelId,
          'is-available': model.downloaded,
          'is-missing': !model.downloaded
        }"
      >
        <div class="model-info">
          <div class="model-name-row">
            <span class="model-name">{{ model.name }}</span>
            <el-tag
              v-if="model.id === currentModelId"
              size="small"
              type="success"
            >
              使用中
            </el-tag>
            <el-tag
              v-else-if="model.downloaded"
              size="small"
              type="primary"
            >
              已预装
            </el-tag>
            <el-tag
              v-else
              size="small"
              type="info"
            >
              未预装
            </el-tag>
          </div>
          <div class="model-size">{{ model.size }}</div>
          <div class="model-desc">{{ model.description }}</div>
          <div
            v-if="model.downloaded && model.localPath"
            class="model-path"
          >
            路径: {{ model.localPath }}
          </div>
        </div>

        <div class="model-actions">
          <el-button
            v-if="model.downloaded && model.id !== currentModelId"
            size="small"
            type="primary"
            :loading="switching === model.id"
            @click="handleSwitch(model.id)"
          >
            切换
          </el-button>
        </div>
      </div>
    </div>

    <!-- 说明信息 -->
    <el-alert
      title="离线模式说明"
      type="info"
      :closable="false"
      style="margin-top: 16px"
    >
      <template #default>
        <ul style="margin: 0; padding-left: 20px">
          <li><strong>Base</strong> 已内置，适合实时语音输入</li>
          <li><strong>Small</strong> 中文精度更好，推荐用于语音助手唤醒词识别</li>
          <li>所有模型均开源免费（MIT 许可证），需预装到 <code>models/</code> 目录</li>
          <li>模型文件名格式: <code>ggml-{模型名}.bin</code>（如 ggml-small.bin）</li>
          <li>切换模型后会重新初始化 Whisper 引擎</li>
        </ul>
      </template>
    </el-alert>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import { Download, Coin } from '@element-plus/icons-vue'
import {
  initModelManager,
  getModels,
  getCurrentModel,
  switchModel,
  getStorageUsage
} from '@/utils/whisperModelManager'

const switching = ref<string>('')

const modelList = getModels()

const currentModel = computed(() => getCurrentModel())
const currentModelId = computed(() => currentModel.value?.id || '')
const storage = computed(() => getStorageUsage())

onMounted(async () => {
  await initModelManager()
})

async function handleSwitch(modelId: string) {
  switching.value = modelId
  try {
    await switchModel(modelId)
    ElMessage.success(`已切换到 ${modelId} 模型`)
  } catch (error: any) {
    ElMessage.error('切换模型失败: ' + (error?.message || String(error)))
  } finally {
    switching.value = ''
  }
}
</script>

<style scoped>
.whisper-model-manager {
  background: white;
  border-radius: 8px;
  padding: 16px;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 12px;
  padding-bottom: 12px;
  border-bottom: 1px solid #e4e7ed;
}

.panel-title {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 16px;
  font-weight: 600;
  color: #303133;
}

.storage-bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 12px;
  background: #f5f7fa;
  border-radius: 6px;
  margin-bottom: 12px;
  font-size: 13px;
  color: #606266;
}

.model-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.model-card {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px;
  border: 1px solid #e4e7ed;
  border-radius: 6px;
  transition: border-color 0.2s;
}

.model-card.is-current {
  border-color: #67c23a;
  background: #f0f9ff;
}

.model-card.is-missing {
  opacity: 0.6;
  border-style: dashed;
}

.model-info {
  flex: 1;
}

.model-name-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 4px;
}

.model-name {
  font-size: 14px;
  font-weight: 600;
  color: #303133;
}

.model-size {
  font-size: 12px;
  color: #909399;
  margin-bottom: 4px;
}

.model-desc {
  font-size: 12px;
  color: #606266;
}

.model-path {
  font-size: 11px;
  color: #c0c4cc;
  margin-top: 4px;
  word-break: break-all;
}

.model-actions {
  display: flex;
  gap: 8px;
  margin-left: 12px;
  flex-shrink: 0;
}
</style>
