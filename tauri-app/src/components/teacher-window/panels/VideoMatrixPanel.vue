<template>
  <div class="video-matrix-panel">
    <div class="panel-header">
      <span class="panel-title">视频矩阵</span>
      <div class="header-stats">
        <span v-if="streamingCount > 0" class="stream-count">
          {{ streamingCount }} 路推流中
        </span>
        <span class="receiver-count">
          {{ allReceivers.length }} 个接收端
        </span>
      </div>
    </div>

    <div class="panel-hint">
      使用"接收端"面板管理接收端和推流 →
    </div>

    <div class="matrix-preview">
      <div v-if="allReceivers.length === 0" class="empty-hint">
        <span>暂无接收端</span>
        <p class="hint-text">
          请切换到"接收端"面板查看和管理接收端<br>
          学生登录后将自动显示学生接收端
        </p>
      </div>

      <div v-else class="receiver-cards">
        <div
          v-for="receiver in allReceivers"
          :key="receiver.id"
          class="receiver-card"
          :class="{ active: receiver.isStreaming, offline: receiver.status === 'offline' }"
        >
          <div class="card-header">
            <span class="card-name">{{ receiver.name }}</span>
            <el-tag size="small" :type="receiver.isStreaming ? 'success' : 'info'">
              {{ receiver.isStreaming ? '推流中' : '空闲' }}
            </el-tag>
          </div>
          <div class="card-type">{{ receiver.subType || receiver.type }}</div>
          <div v-if="receiver.stats" class="card-stats">
            <span>{{ receiver.stats.fps }} fps</span>
            <span>{{ formatBitrate(receiver.stats.bitrate) }}</span>
          </div>
          <div class="card-source">
            信号源: {{ getSourceName(receiver.sourceId) || '未绑定' }}
          </div>
        </div>
      </div>
    </div>

    <div class="panel-actions">
      <el-button size="small" @click="activeTab = 'receivers'">
        前往接收端面板
      </el-button>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { useReceiverStore } from '@/stores/receiverStore'
import { useSourceStore } from '@/stores'

const receiverStore = useReceiverStore()
const sourceStore = useSourceStore()

const allReceivers = computed(() => receiverStore.allReceivers)
const streamingCount = computed(() => receiverStore.streamingCount)

const getSourceName = (sourceId) => {
  if (!sourceId) return ''
  const source = sourceStore.sources.find(s => s.id === sourceId)
  return source?.name || sourceId
}

const formatBitrate = (kbps) => {
  if (!kbps) return '0 kbps'
  if (kbps < 1000) return kbps + ' kbps'
  return (kbps / 1000).toFixed(1) + ' Mbps'
}
</script>

<style lang="scss" scoped>
$bg-panel: #181A20;
$bg-row: #1E2128;
$text-primary: #E2E8F0;
$text-secondary: #94A3B8;
$text-hint: #64748B;
$accent: #3B82F6;
$success: #10B981;
$divider: #2A2E35;

.video-matrix-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 12px;
  gap: 12px;
  overflow-y: auto;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-bottom: 10px;
  border-bottom: 1px solid $divider;

  .panel-title {
    font-size: 14px;
    font-weight: 500;
    color: $text-primary;
  }

  .header-stats {
    display: flex;
    gap: 10px;

    .stream-count {
      font-size: 11px;
      color: $success;
      padding: 2px 8px;
      background: rgba($success, 0.1);
      border-radius: 10px;
    }

    .receiver-count {
      font-size: 11px;
      color: $text-secondary;
    }
  }
}

.panel-hint {
  font-size: 12px;
  color: $accent;
  padding: 8px 12px;
  background: rgba($accent, 0.08);
  border-radius: 6px;
  border-left: 3px solid $accent;
}

.matrix-preview {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.empty-hint {
  text-align: center;
  padding: 40px 20px;

  span {
    font-size: 13px;
    color: $text-secondary;
  }

  .hint-text {
    font-size: 11px;
    color: $text-hint;
    margin-top: 8px;
    line-height: 1.6;
  }
}

.receiver-cards {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.receiver-card {
  padding: 10px 12px;
  background: $bg-row;
  border-radius: 6px;
  border: 1.5px solid transparent;
  transition: all 0.15s;

  &:hover {
    background: lighten($bg-row, 3%);
  }

  &.active {
    border-color: $success;
    background: rgba($success, 0.05);
  }

  &.offline {
    opacity: 0.5;
  }

  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;

    .card-name {
      font-size: 12px;
      color: $text-primary;
      font-weight: 500;
    }
  }

  .card-type {
    font-size: 10px;
    color: $text-hint;
    margin-bottom: 4px;
  }

  .card-stats {
    display: flex;
    gap: 10px;
    margin-bottom: 4px;

    span {
      font-size: 10px;
      color: $accent;
    }
  }

  .card-source {
    font-size: 10px;
    color: $text-secondary;
  }
}

.panel-actions {
  padding-top: 8px;
  border-top: 1px solid $divider;
}
</style>
