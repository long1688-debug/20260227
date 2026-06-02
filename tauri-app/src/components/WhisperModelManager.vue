<template>
  <div class="whisper-model-manager">
    <!-- 面板头部 -->
    <div class="panel-header">
      <div class="panel-title">
        <el-icon><Download /></el-icon>
        <span>Whisper 模型</span>
      </div>
      <el-tag size="small" type="success">已就绪</el-tag>
    </div>

    <!-- 当前模型信息 -->
    <div class="current-model-section">
      <div class="model-card is-current">
        <div class="model-info">
          <div class="model-name-row">
            <span class="model-name">Base</span>
            <el-tag size="small" type="success">已内置</el-tag>
          </div>
          <div class="model-size">74 MB</div>
          <div class="model-desc">快速，精度一般 - 已内置，无需下载</div>
        </div>
        <div class="model-actions">
          <el-button size="small" disabled>使用中</el-button>
        </div>
      </div>
    </div>


    <!-- 说明信息 -->
    <el-alert
      title="模型说明"
      type="info"
      :closable="false"
      style="margin-top: 16px"
    >
      <template #default>
        <ul style="margin: 0; padding-left: 20px">
          <li><strong>Base 模型</strong>已内置，无需下载，适合实时语音输入</li>
          <li>模型路径：models/ggml-base.bin</li>
        </ul>
      </template>
    </el-alert>
  </div>
</template>

<script setup lang="ts">
import { onMounted } from 'vue'
import { Download } from '@element-plus/icons-vue'
import { initModelManager } from '@/utils/whisperModelManager'

// ==================== 生命周期 ====================

onMounted(async () => {
  await initModelManager()
})
</script>

<style scoped>
.whisper-model-manager {
  background: white;
  border-radius: 8px;
  padding: 16px;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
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

.section-label {
  font-size: 14px;
  font-weight: 600;
  color: #606266;
  margin-bottom: 12px;
}

.current-model-section {
  margin-bottom: 20px;
  padding: 12px;
  background: #f5f7fa;
  border-radius: 6px;
}

.model-card {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px;
  border: 1px solid #e4e7ed;
  border-radius: 6px;
}

.model-card.is-current {
  border-color: #67c23a;
  background: #f0f9ff;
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

.model-actions {
  display: flex;
  gap: 8px;
  margin-left: 12px;
}
</style>
