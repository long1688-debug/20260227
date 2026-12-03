<template>
  <el-dialog
    v-model="visible"
    title=""
    fullscreen
    :close-on-click-modal="false"
    class="recording-dialog-wrapper"
    :z-index="2000"
    append-to-body
    :show-close="false"
  >
    <template #header>
      <div class="dialog-header">
        <span class="dialog-title">录制文件管理</span>
        <el-button
          size="small"
          @click="visible = false"
        >
          关闭
        </el-button>
      </div>
    </template>
    <div class="recording-dialog-content">
      <!-- 录制文件列表 -->
      <el-card
        class="recordings-list-card"
        shadow="never"
      >
        <template #header>
          <div class="card-header">
            <span>录制文件列表</span>
            <div style="margin-left: auto; display: flex; gap: 10px; align-items: center">
              <!-- 录制类型筛选 -->
              <el-radio-group
                v-model="recordingContextFilter"
                size="small"
              >
                <el-radio-button label="all">
                  全部
                </el-radio-button>
                <el-radio-button label="main">
                  导播录制
                </el-radio-button>
                <el-radio-button label="interactive">
                  互动录制
                </el-radio-button>
                <el-radio-button label="preview">
                  通道录制
                </el-radio-button>
              </el-radio-group>
              <!-- 二维码分享 -->
              <el-button
                type="success"
                size="small"
                @click="handleShowQrShare"
              >
                <el-icon><Share /></el-icon> 二维码分享
              </el-button>
              <el-button
                type="primary"
                size="small"
                @click="handleLoadRecordings"
              >
                <el-icon><Refresh /></el-icon> 刷新列表
              </el-button>
            </div>
          </div>
        </template>

        <el-table
          :data="filteredRecordings"
          style="width: 100%"
          max-height="200"
          size="small"
        >
          <el-table-column
            prop="name"
            label="文件名"
            min-width="150"
          />
          <el-table-column
            prop="context"
            label="录制类型"
            width="80"
          >
            <template #default="{ row }">
              <el-tag
                :type="row.context === 'main' ? 'primary' : 'success'"
                size="mini"
              >
                {{ row.context === 'main' ? '导播' : row.context === 'interactive' ? '互动' : '通道' }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column
            prop="type"
            label="信号源"
            width="70"
          >
            <template #default="{ row }">
              <el-tag
                :type="getSourceTypeTag(row.type)"
                size="mini"
              >
                {{ getSourceTypeLabel(row.type) }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column
            prop="canvas"
            label="画布"
            width="60"
          />
          <el-table-column
            prop="duration"
            label="时长"
            width="70"
          />
          <el-table-column
            prop="size"
            label="大小"
            width="70"
          />
          <el-table-column
            prop="createTime"
            label="创建时间"
            width="120"
          />
          <el-table-column
            label="操作"
            width="150"
          >
            <template #default="{ row }">
              <el-button
                type="primary"
                size="mini"
                @click="handlePlayRecording(row)"
              >
                回放
              </el-button>
              <el-button
                type="success"
                size="mini"
                @click="handleExportRecording(row)"
              >
                导出
              </el-button>
              <el-button
                type="danger"
                size="mini"
                @click="handleDeleteRecording(row)"
              >
                删除
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-card>
    </div>
  </el-dialog>

  <!-- 二维码分享弹窗 -->
  <el-dialog
    v-model="showQrDialog"
    title="录制文件分享"
    width="400px"
    :close-on-click-modal="false"
    append-to-body
  >
    <div class="qr-share-content">
      <div class="qr-info">
        <p class="qr-tip">
          📱 手机扫码可下载录制文件
        </p>
        <p class="qr-path">
          {{ videoDir }}
        </p>
        <p class="qr-count">
          📄 共 {{ filteredRecordings.length }} 个文件
        </p>
      </div>
      <div class="qr-code-wrapper">
        <canvas
          ref="qrCanvasRef"
          width="200"
          height="200"
        />
      </div>
      <div class="qr-actions">
        <el-button
          type="primary"
          @click="handleCopyShareLink"
        >
          <el-icon><CopyDocument /></el-icon> 复制链接
        </el-button>
        <el-button @click="showQrDialog = false">
          关闭
        </el-button>
      </div>
    </div>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch, nextTick } from 'vue';
import { Refresh, Share, CopyDocument } from '@/components/icons';
import { SOURCE_TYPE_OPTIONS } from '@/constants/sourceTypes';
import { startFileShareServer } from '@/utils/video-management-api';
import QRCode from 'qrcode';
import { ElMessage } from 'element-plus';

// ==================== Props & Emits ====================

const props = defineProps({
  modelValue: {
    type: Boolean,
    required: true
  },
  recordings: {
    type: Array,
    default: () => []
  },
  recordingFilter: {
    type: String,
    default: 'all'
  }
});

const emit = defineEmits([
  'update:modelValue',
  'load-recordings',
  'play-recording',
  'export-recording',
  'delete-recording'
]);

// ==================== State ====================

const recordingContextFilter = ref('all');
const showQrDialog = ref(false);
const qrCanvasRef = ref(null);
const videoDir = ref('');
const shareUrl = ref('');

// ==================== Computed ====================

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
});

const filteredRecordings = computed(() => {
  let list = props.recordings;

  if (recordingContextFilter.value !== 'all') {
    list = list.filter(r => r.context === recordingContextFilter.value);
  }

  if (props.recordingFilter !== 'all') {
    list = list.filter(r => r.type === props.recordingFilter);
  }

  return list;
});

// ==================== Methods ====================

function getSourceTypeTag(type) {
  const option = SOURCE_TYPE_OPTIONS.find(opt => opt.value === type);
  return option?.tag || undefined;
}

function getSourceTypeLabel(type) {
  const option = SOURCE_TYPE_OPTIONS.find(opt => opt.value === type);
  return option?.label || type;
}

function handleLoadRecordings() {
  emit('load-recordings');
}

function handlePlayRecording(recording) {
  emit('play-recording', recording.filePath || recording.path);
}

function handleExportRecording(recording) {
  emit('export-recording', recording);
}

function handleDeleteRecording(recording) {
  emit('delete-recording', recording);
}

// 二维码分享功能
async function handleShowQrShare() {
  try {
    const serverInfo = await startFileShareServer();

    if (!serverInfo) {
      ElMessage.error('启动文件分享服务器失败');
      return;
    }

    videoDir.value = serverInfo.recording_dir;
    shareUrl.value = serverInfo.url;

    showQrDialog.value = true;

    await nextTick();
    await generateQRCode();

    ElMessage.success(`文件分享服务器已启动: ${serverInfo.url}`);
  } catch (error) {
    console.error('[录制管理] 启动文件分享服务器失败:', error);
    ElMessage.error('启动文件分享服务器失败: ' + (error.message || error));
  }
}

async function generateQRCode() {
  if (!qrCanvasRef.value || !shareUrl.value) {return;}

  try {
    await QRCode.toCanvas(qrCanvasRef.value, shareUrl.value, {
      width: 200,
      margin: 2,
      color: {
        dark: '#000000',
        light: '#FFFFFF'
      }
    });
  } catch (error) {
    console.error('[录制管理] 生成二维码失败:', error);
    ElMessage.error('生成二维码失败');
  }
}

function handleCopyShareLink() {
  if (!shareUrl.value) {return;}

  navigator.clipboard.writeText(shareUrl.value).then(() => {
    ElMessage.success('链接已复制到剪贴板');
  }).catch(() => {
    ElMessage.error('复制失败，请手动复制');
  });
}

watch(() => props.modelValue, async (newVal) => {
  if (newVal) {
    handleLoadRecordings();
  }
});
</script>

<style scoped lang="scss">
@import '@/styles/variables.scss';

@mixin custom-scrollbar {
  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: #f1f1f1;
    border-radius: 3px;
  }

  &::-webkit-scrollbar-thumb {
    background: #888;
    border-radius: 3px;

    &:hover {
      background: #555;
    }
  }
}

.recording-dialog-wrapper {
  :deep(.el-dialog__body) {
    height: calc(100vh - 56px);
    max-height: none;
    overflow-y: auto;
    padding: 5px 8px;
    @include custom-scrollbar;
  }
}

.dialog-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;

  .dialog-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }
}

.recording-dialog-content {
  padding: 12px;
}

.card-header {
  display: flex;
  align-items: center;
  font-weight: bold;
}

.qr-share-content {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 20px;
  padding: 20px 0;

  .qr-info {
    text-align: center;

    .qr-tip {
      font-size: 16px;
      font-weight: 600;
      color: var(--oem-text, #D6DFE9);
      margin: 0 0 8px 0;
    }

    .qr-path {
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
      margin: 0 0 4px 0;
      word-break: break-all;
    }

    .qr-count {
      font-size: 14px;
      color: var(--oem-text, #D6DFE9);
      margin: 0;
    }
  }

  .qr-code-wrapper {
    display: flex;
    justify-content: center;
    align-items: center;
    padding: 16px;
    background: #fff;
    border-radius: 8px;
    box-shadow: 0 2px 12px rgba(0, 0, 0, 0.1);

    canvas {
      display: block;
    }
  }

  .qr-actions {
    display: flex;
    gap: 12px;
  }
}
</style>
