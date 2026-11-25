<template>
  <div class="assignment-panel">
    <div class="panel-header">
      <span class="panel-title">画面投屏分配</span>
      <el-button
        size="small"
        @click="$emit('close')"
      >
        关闭
      </el-button>
    </div>

    <div class="panel-body">
      <div class="assignment-info">
        <el-alert
          type="info"
          :closable="false"
          show-icon
        >
          为每个画面指定投屏到不同接收端，实现多画面分别投屏
        </el-alert>
      </div>

      <!-- 信号源-接收端分配列表 -->
      <div class="assignment-list">
        <div
          v-for="source in previewSources"
          :key="source.id"
          class="assignment-item"
        >
          <div class="source-info">
            <el-tag
              size="small"
              :type="getSourceTagType(source.type)"
            >
              {{ getSourceTypeLabel(source.type) }}
            </el-tag>
            <span class="source-name">{{ source.name }}</span>
          </div>

          <div class="receiver-select">
            <el-select
              :model-value="getAssignedReceiver(source.id)"
              size="small"
              placeholder="未分配"
              clearable
              style="width: 180px"
              @change="(val) => handleAssignmentChange(source.id, val)"
            >
              <el-option
                v-for="receiver in onlineReceivers"
                :key="receiver.id"
                :label="receiver.name"
                :value="receiver.id"
              >
                <span style="float: left">{{ receiver.name }}</span>
                <span
                  v-if="receiver.isStreaming"
                  style="float: right; color: #67c23a; font-size: 12px"
                >推流中</span>
              </el-option>
            </el-select>
          </div>

          <div class="assignment-status">
            <el-tag
              v-if="getAssignedReceiver(source.id)"
              type="success"
              size="small"
            >
              已分配
            </el-tag>
            <el-tag
              v-else
              type="info"
              size="small"
            >
              未分配
            </el-tag>
          </div>
        </div>
      </div>

      <div
        v-if="previewSources.length === 0"
        class="no-sources"
      >
        当前没有可分配的信号源
      </div>

      <!-- 接收端概览 -->
      <el-divider />
      <div class="receiver-overview">
        <div class="overview-title">
          接收端概览
        </div>
        <div
          v-for="receiver in allReceivers"
          :key="receiver.id"
          class="receiver-overview-item"
        >
          <div class="receiver-name-row">
            <span class="receiver-name">{{ receiver.name }}</span>
            <el-tag
              :type="receiver.connected ? 'success' : 'info'"
              size="small"
            >
              {{ receiver.connected ? '在线' : '离线' }}
            </el-tag>
          </div>
          <div class="assigned-sources">
            <span class="assigned-count">
              已分配 {{ getAssignedSourceCount(receiver.id) }} 个画面
            </span>
            <div class="assigned-source-tags">
              <el-tag
                v-for="sourceId in getAssignedSources(receiver.id)"
                :key="sourceId"
                size="small"
                type="primary"
                style="margin: 2px"
              >
                {{ getSourceName(sourceId) }}
              </el-tag>
            </div>
          </div>
        </div>
      </div>

      <!-- 操作按钮 -->
      <div class="action-buttons">
        <el-button
          size="small"
          type="danger"
          plain
          @click="handleClearAll"
        >
          清除所有分配
        </el-button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue';
import { ElMessage } from 'element-plus';
import { useSourceStore } from '@/stores/sourceStore';
import { useReceiverStore } from '@/stores/receiverStore';

const sourceStore = useSourceStore();
const receiverStore = useReceiverStore();

defineEmits(['close']);

const previewSources = computed(() => sourceStore.previewSources);
const allReceivers = computed(() => receiverStore.allReceivers);
const onlineReceivers = computed(() => allReceivers.value.filter(r => r.connected || r.isStudent));

const getAssignedReceiver = (sourceId) => {
  return receiverStore.getReceiverBySource(sourceId);
};

const getAssignedSources = (receiverId) => {
  return receiverStore.getSourcesByReceiver(receiverId);
};

const getAssignedSourceCount = (receiverId) => {
  return getAssignedSources(receiverId).length;
};

const getSourceName = (sourceId) => {
  const source = sourceStore.sources.find(s => s.id === sourceId);
  return source?.name || sourceId;
};

const handleAssignmentChange = (sourceId, receiverId) => {
  if (receiverId) {
    receiverStore.assignSourceToReceiver(sourceId, receiverId);
    ElMessage.success(`已分配 "${getSourceName(sourceId)}" 到接收端`);
  } else {
    receiverStore.unassignSourceFromReceiver(sourceId);
    ElMessage.info(`已取消分配 "${getSourceName(sourceId)}"`);
  }
};

const handleClearAll = () => {
  receiverStore.clearAllAssignments();
  ElMessage.info('已清除所有画面分配');
};

const getSourceTypeLabel = (type) => {
  const labels = {
    camera: '网络摄像头',
    usb: 'USB摄像头',
    localCamera: '本地摄像头',
    localDevice: '本地设备',
    remoteDesktop: '远程桌面',
    remote_desktop: '远程桌面',
    screen: '屏幕共享',
    mobileScreen: '移动投屏',
    localVideo: '本地视频',
    networkStream: '网络流',
    ppt: 'PPT',
    word: 'Word',
    pdf: 'PDF',
    excel: 'Excel',
    image: '图片',
    mindmap: '思维导图'
  };
  return labels[type] || type;
};

const getSourceTagType = (type) => {
  const types = {
    camera: 'primary',
    usb: 'success',
    localCamera: 'success',
    localDevice: 'info',
    remoteDesktop: 'info',
    remote_desktop: 'info',
    screen: 'warning',
    mobileScreen: 'danger',
    localVideo: 'info',
    networkStream: 'warning',
    ppt: 'primary',
    word: 'primary',
    pdf: 'primary',
    excel: 'primary',
    image: 'success',
    mindmap: 'info'
  };
  return types[type] || 'info';
};
</script>

<style scoped lang="scss">
.assignment-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--oem-panel-bg, #0A0F18);
  color: var(--oem-text, #D6DFE9);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  overflow: hidden;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-bottom: 1px solid var(--oem-border, #1B2432);

  .panel-title {
    font-size: 16px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }
}

.panel-body {
  flex: 1;
  overflow: hidden;
  padding: 16px;
}

.assignment-info {
  margin-bottom: 12px;
}

.assignment-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.assignment-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  background: var(--oem-panel-bg-2, #0E1522);
  transition: background 0.2s;

  &:hover {
    background: var(--oem-hover, #16202E);
  }
}

.source-info {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1;

  .source-name {
    font-size: 14px;
    color: var(--oem-text, #D6DFE9);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

.receiver-select {
  flex-shrink: 0;
}

.assignment-status {
  flex-shrink: 0;
  width: 70px;
  text-align: right;
}

.no-sources {
  text-align: center;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 14px;
  padding: 24px;
}

.receiver-overview {
  .overview-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    margin-bottom: 8px;
  }
}

.receiver-overview-item {
  padding: 8px 12px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  background: var(--oem-panel-bg-2, #0E1522);
  margin-bottom: 6px;
}

.receiver-name-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 4px;

  .receiver-name {
    font-size: 14px;
    color: var(--oem-text, #D6DFE9);
  }
}

.assigned-sources {
  .assigned-count {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }

  .assigned-source-tags {
    margin-top: 4px;
    display: flex;
    flex-wrap: wrap;
  }
}

.action-buttons {
  margin-top: 16px;
  display: flex;
  justify-content: flex-end;
}
</style>
