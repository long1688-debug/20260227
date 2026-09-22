<template>
  <div class="mobile-cast-sender">
    <div class="cast-header">
      <h3>投屏到教室大屏</h3>
      <el-tag
        :type="statusTagType"
        size="small"
      >
        {{ statusText }}
      </el-tag>
    </div>

    <div class="mode-selector">
      <el-button
        :type="currentMode === 'screen' ? 'primary' : 'default'"
        :disabled="isCasting"
        @click="setMode('screen')"
      >
        <el-icon><Monitor /></el-icon>
        屏幕共享
      </el-button>
      <el-button
        :type="currentMode === 'camera' ? 'primary' : 'default'"
        :disabled="isCasting"
        @click="setMode('camera')"
      >
        <el-icon><Camera /></el-icon>
        摄像头
      </el-button>
    </div>

    <div
      v-if="currentMode === 'camera'"
      class="facing-selector"
    >
      <el-button
        :type="currentFacing === 'back' ? 'primary' : 'default'"
        size="small"
        :disabled="isCasting"
        @click="setFacing('back')"
      >
        后置摄像头
      </el-button>
      <el-button
        :type="currentFacing === 'front' ? 'primary' : 'default'"
        size="small"
        :disabled="isCasting"
        @click="setFacing('front')"
      >
        前置摄像头
      </el-button>
    </div>

    <div class="options-row">
      <span class="option-label">共享麦克风</span>
      <el-switch
        v-model="enableAudio"
        :disabled="isCasting"
      />
    </div>

    <div class="action-row">
      <el-button
        v-if="!isCasting"
        type="primary"
        size="large"
        :loading="connectionStatus === 'prechecking' || connectionStatus === 'capturing'"
        @click="startCast"
      >
        开始投屏
      </el-button>
      <el-button
        v-else
        type="danger"
        size="large"
        @click="stopCast"
      >
        停止投屏
      </el-button>
    </div>

    <div
      v-if="isCasting"
      class="stats-panel"
    >
      <el-descriptions
        :column="2"
        border
        size="small"
      >
        <el-descriptions-item label="帧率">
          {{ stats.fps }} FPS
        </el-descriptions-item>
        <el-descriptions-item label="带宽">
          {{ stats.bandwidth }} Kbps
        </el-descriptions-item>
        <el-descriptions-item label="已发送帧数">
          {{ stats.framesSent }}
        </el-descriptions-item>
        <el-descriptions-item label="已发送数据">
          {{ formatBytes(stats.bytesSent) }}
        </el-descriptions-item>
      </el-descriptions>
    </div>

    <el-alert
      v-if="errorVisible"
      :title="errorMessage"
      type="error"
      show-icon
      :closable="false"
    >
      <template #default>
        <div class="error-actions">
          <el-button
            v-if="canRetry"
            type="primary"
            size="small"
            @click="retry"
          >
            重试
          </el-button>
          <el-button
            v-if="canDegrade"
            type="warning"
            size="small"
            @click="degradeToFlv"
          >
            切换为 FLV 模式
          </el-button>
          <el-button
            size="small"
            @click="hideError"
          >
            关闭
          </el-button>
        </div>
      </template>
    </el-alert>

    <div class="info-tip">
      <el-text
        type="info"
        size="small"
      >
        提示：投屏时内容将实时显示在教室大屏上。请确保本机与教室端在同一 WiFi 网络下。
      </el-text>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue';
import { Monitor, Camera } from '@element-plus/icons-vue';
import { useCastSender } from '@/composables/useCastSender';

const props = defineProps({
  sessionId: { type: String, default: '' },
  apiBase: { type: String, default: '' }
});

const {
  currentMode,
  currentFacing,
  enableAudio,
  isCasting,
  connectionStatus,
  errorMessage,
  errorVisible,
  canRetry,
  canDegrade,
  stats,
  startCast,
  stopCast,
  retry,
  degradeToFlv,
  setMode,
  setFacing,
  hideError
} = useCastSender({
  sessionId: props.sessionId,
  apiBase: props.apiBase
});

const statusText = computed(() => {
  const map = {
    idle: '未连接',
    prechecking: '前置校验中',
    capturing: '采集媒体流',
    connecting: '连接中',
    casting: '投屏中'
  };
  return map[connectionStatus.value] || '未知';
});

const statusTagType = computed(() => {
  const map = {
    idle: 'info',
    prechecking: 'warning',
    capturing: 'warning',
    connecting: 'warning',
    casting: 'success'
  };
  return map[connectionStatus.value] || 'info';
});

function formatBytes(bytes) {
  if (bytes < 1024) {return bytes + ' B';}
  if (bytes < 1024 * 1024) {return (bytes / 1024).toFixed(1) + ' KB';}
  return (bytes / 1024 / 1024).toFixed(2) + ' MB';
}
</script>

<style scoped>
.mobile-cast-sender {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px;
  background: #1a1a2e;
  border-radius: 12px;
  color: #fff;
  max-width: 480px;
  margin: 0 auto;
}

.cast-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.cast-header h3 {
  margin: 0;
  font-size: 18px;
  color: #fff;
}

.mode-selector {
  display: flex;
  gap: 12px;
}

.mode-selector .el-button {
  flex: 1;
}

.facing-selector {
  display: flex;
  gap: 8px;
}

.facing-selector .el-button {
  flex: 1;
}

.options-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 8px 0;
}

.option-label {
  color: #ccc;
}

.action-row {
  display: flex;
  justify-content: center;
}

.action-row .el-button {
  width: 100%;
}

.stats-panel {
  background: rgba(255, 255, 255, 0.05);
  border-radius: 8px;
  padding: 12px;
}

.error-actions {
  display: flex;
  gap: 8px;
  margin-top: 8px;
}

.info-tip {
  text-align: center;
}
</style>
