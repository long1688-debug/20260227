<template>
  <el-dialog
    v-model="visible"
    title="视频转字幕"
    fullscreen
    :close-on-click-modal="false"
    class="video-subtitle-dialog-wrapper"
    :z-index="2000"
  >
    <div class="video-to-subtitle-dialog">
      <el-alert
        title="FFmpeg 抽取音轨 + Whisper 逐段识别，转写完成后可导出 SRT 字幕"
        type="info"
        :closable="false"
        show-icon
        style="margin-bottom: 16px"
      />

      <!-- 离线模式：视频文件选择 -->
      <div
        class="subtitle-options"
      >
        <h4>视频文件</h4>
        <div class="file-row">
          <el-input
            :model-value="offlineVideoPath"
            readonly
            placeholder="请选择本地视频文件"
          />
          <el-button
            :disabled="busy"
            @click="chooseVideoFile"
          >
            选择文件
          </el-button>
        </div>
        <div
          v-if="previewVideos.length > 0"
          class="quick-pick"
        >
          <span class="quick-pick-label">或从预览区选择：</span>
          <el-tag
            v-for="(video, index) in previewVideos"
            :key="index"
            class="quick-pick-tag"
            :type="offlineVideoPath && offlineVideoPath === video.path ? 'primary' : 'info'"
            @click="pickPreviewVideo(video)"
          >
            {{ video.name }}
          </el-tag>
        </div>
      </div>

      <div class="subtitle-options">
        <h4>字幕选项</h4>
        <el-form label-width="120px">
          <el-form-item label="语言">
            <el-select
              v-model="subtitleLanguage"
              :disabled="busy"
            >
              <el-option
                label="中文"
                value="zh"
              />
              <el-option
                label="英文"
                value="en"
              />
              <el-option
                label="日文"
                value="ja"
              />
              <el-option
                label="韩文"
                value="ko"
              />
            </el-select>
          </el-form-item>
          <el-form-item label="模型">
            <el-select
              v-model="subtitleModel"
              :disabled="busy"
            >
              <el-option
                v-for="model in AVAILABLE_MODELS"
                :key="model.id"
                :label="modelLabel(model)"
                :value="model.id"
              />
            </el-select>
            <div class="model-tip">
              已就绪模型：{{ readyModelNames }}
            </div>
          </el-form-item>
        </el-form>
      </div>

      <!-- 离线转写进度 -->
      <div
        v-if="offlineStarted"
        class="status-section offline"
      >
        <div class="progress-head">
          <el-tag :type="progressTagType">
            {{ stageLabel }}
          </el-tag>
          <span class="progress-message">{{ offlineProgress.message }}</span>
        </div>
        <el-progress
          :percentage="progressPercent"
          :status="progressStatus"
          :stroke-width="10"
        />
        <div class="progress-meta">
          <span>已处理 {{ formatSrtTime(offlineProgress.processedMs) }} / {{ formatSrtTime(offlineProgress.totalMs) }}</span>
          <span v-if="offlineProgress.segmentTotal > 0">
            语音段 {{ offlineProgress.segmentIndex }}/{{ offlineProgress.segmentTotal }}
          </span>
        </div>

        <div
          v-if="offlineSegments.length > 0"
          class="segment-section"
        >
          <div class="segment-header">
            <span>已识别 {{ offlineSegments.length }} 条字幕</span>
            <el-button
              size="small"
              type="primary"
              :disabled="offlineRunning"
              @click="exportSrt"
            >
              导出 SRT
            </el-button>
          </div>
          <div class="segment-list">
            <div
              v-for="seg in offlineSegments"
              :key="seg.index"
              class="segment-item"
            >
              <span class="segment-time">[{{ formatSrtTime(seg.startMs) }} → {{ formatSrtTime(seg.endMs) }}]</span>
              <span class="segment-text">{{ seg.text }}</span>
            </div>
          </div>
        </div>
      </div>


    </div>

    <template #footer>
      <el-button @click="handleClose">
        关闭
      </el-button>
      <el-button
        v-if="offlineRunning"
        type="danger"
        @click="handleCancelOffline"
      >
        取消转写
      </el-button>
      <el-button
        v-else
        type="primary"
        :disabled="!canStart"
        @click="handleStartOffline"
      >
        开始转写
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { useSubtitleStore } from '@/stores/subtitleStore'
import { AVAILABLE_MODELS, resolveModelType } from '@/utils/whisperModelManager'
import { buildSrt, formatSrtTime } from '@/services/videoToSubtitleService'

const props = defineProps({
  modelValue: Boolean,
  videoSources: {
    type: Array,
    default: () => []
  },
  videoToSubtitleService: {
    type: Object,
    required: true
  }
})

const emit = defineEmits(['update:modelValue'])

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
})

const service = computed(() => props.videoToSubtitleService)

// ==================== 状态 ====================

const offlineVideoPath = ref('')
const offlineStarted = ref(false)
const subtitleLanguage = ref('zh')
const subtitleModel = ref(resolveModelType('small'))

const subtitleStore = useSubtitleStore()
const currentSubtitles = ref([])
let subtitleIndexCounter = 0

// ==================== 计算属性 ====================

const previewVideos = computed(() => {
  return props.videoSources.filter(source =>
    ['video', 'local', 'network', 'rtsp', 'onvif', 'camera'].includes(source.type)
  )
})

const readyModelNames = computed(() => {
  const ready = AVAILABLE_MODELS.filter(model => model.downloaded)
  return ready.length > 0 ? ready.map(model => model.name).join(' / ') : '暂无（请先在 Whisper 模型管理中准备）'
})

const offlineRunning = computed(() => service.value?.offlineRunning?.value === true)
const offlineProgress = computed(() => service.value?.offlineProgress?.value || {
  stage: 'idle',
  percent: 0,
  message: '',
  processedMs: 0,
  totalMs: 0,
  segmentIndex: 0,
  segmentTotal: 0
})
const offlineSegments = computed(() => service.value?.offlineSegments?.value || [])

const busy = computed(() => offlineRunning.value)

const canStart = computed(() => !!offlineVideoPath.value && !busy.value)

const progressPercent = computed(() => {
  const percent = offlineProgress.value.percent || 0
  return Math.max(0, Math.min(100, Math.round(percent * 100)))
})

const progressStatus = computed(() => {
  const stage = offlineProgress.value.stage
  if (stage === 'done') { return 'success' }
  if (stage === 'error' || stage === 'canceled') { return 'exception' }
  return undefined
})

const progressTagType = computed(() => {
  const stage = offlineProgress.value.stage
  if (stage === 'done') { return 'success' }
  if (stage === 'error' || stage === 'canceled') { return 'danger' }
  if (stage === 'extracting') { return 'warning' }
  return 'primary'
})

const stageLabel = computed(() => {
  const map = {
    idle: '待开始',
    preparing: '准备中',
    extracting: '抽取音轨',
    recognizing: '语音识别',
    done: '已完成',
    canceled: '已取消',
    error: '失败'
  }
  return map[offlineProgress.value.stage] || '处理中'
})

// ==================== 方法 ====================

const modelLabel = (model) => {
  const suffix = model.downloaded ? '' : '（未就绪）'
  return `${model.name} (${model.size})${suffix}`
}

const chooseVideoFile = async () => {
  try {
    const selected = await open({
      multiple: false,
      filters: [{ name: '视频文件', extensions: ['mp4', 'mkv', 'mov', 'avi', 'flv', 'ts', 'webm', 'm4v'] }]
    })
    if (!selected) { return }
    offlineVideoPath.value = typeof selected === 'string' ? selected : selected[0]
  } catch (error) {
    console.error('[VideoToSubtitle] 选择文件失败:', error)
    ElMessage.error('选择视频文件失败: ' + error.message)
  }
}

const pickPreviewVideo = (video) => {
  if (!video?.path) {
    ElMessage.warning('该视频源没有本地文件路径，请手动选择视频文件')
    return
  }
  offlineVideoPath.value = video.path
}

const handleStartOffline = async () => {
  try {
    offlineStarted.value = true
    currentSubtitles.value = []
    subtitleIndexCounter = 0

    await service.value.startOfflineJob(offlineVideoPath.value, {
      language: subtitleLanguage.value,
      modelType: subtitleModel.value,
      onSegment: (segment) => {
        subtitleIndexCounter += 1
        currentSubtitles.value.push({
          index: subtitleIndexCounter,
          startTime: formatSrtTime(segment.startMs),
          endTime: formatSrtTime(segment.endMs),
          text: segment.text
        })
      },
      onDone: (payload) => {
        if (payload?.canceled) {
          ElMessage.info('视频转字幕已取消')
          return
        }
        ElMessage.success(`转写完成，共 ${offlineSegments.value.length} 条字幕`)
        currentSubtitles.value.forEach((entry) => {
          subtitleStore.addSubtitle({
            startTime: entry.startTime,
            endTime: entry.endTime,
            text: entry.text
          })
        })
      },
      onError: (payload) => {
        ElMessage.error('转写失败: ' + (payload?.message || '未知错误'))
      }
    })

    ElMessage.success('已开始离线转写')
  } catch (error) {
    console.error('[VideoToSubtitle] 离线转写启动失败:', error)
    offlineStarted.value = false
    ElMessage.error('启动失败: ' + error.message)
  }
}

const handleCancelOffline = async () => {
  await service.value.cancelOfflineJob()
}

const getVideoName = (path) => {
  if (!path) { return '视频' }
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] || '视频'
}

const exportSrt = async () => {
  if (offlineSegments.value.length === 0) {
    ElMessage.warning('暂无可导出的字幕')
    return
  }
  try {
    const defaultPath = getVideoName(offlineVideoPath.value).replace(/\.\w+$/, '') + '.srt'
    const target = await save({
      defaultPath,
      filters: [{ name: 'SRT 字幕', extensions: ['srt'] }]
    })
    if (!target) { return }
    await invoke('write_file', {
      path: target,
      content: buildSrt(offlineSegments.value)
    })
    ElMessage.success('SRT 字幕已导出')
  } catch (error) {
    console.error('[VideoToSubtitle] 导出 SRT 失败:', error)
    ElMessage.error('导出失败: ' + error.message)
  }
}

const handleClose = () => {
  if (offlineRunning.value) {
    service.value.cancelOfflineJob()
  }
  visible.value = false
}

watch(() => props.modelValue, (val) => {
  if (!val && offlineRunning.value) {
    service.value.cancelOfflineJob()
  }
})
</script>

<style lang="scss" scoped>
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

.video-subtitle-dialog-wrapper {
  :deep(.el-dialog__body) {
    height: calc(100vh - 56px);
    max-height: none;
    overflow-y: auto;
    padding: 8px 12px;
    @include custom-scrollbar;
  }
}

.video-to-subtitle-dialog {
  .mode-switch {
    margin-bottom: 16px;
  }

  .video-list {
    margin-bottom: 12px;

    h4 {
      margin-bottom: 6px;
      color: #fff;
      font-size: 13px;
    }

    :deep(.el-radio-group) {
      display: flex;
      flex-direction: column;
      gap: 6px;
    }
  }

  .no-video {
    margin-bottom: 20px;
  }

  .subtitle-options {
    margin-bottom: 20px;

    h4 {
      margin-bottom: 10px;
      color: #fff;
    }
  }

  .file-row {
    display: flex;
    gap: 8px;
    align-items: center;

    :deep(.el-input) {
      flex: 1;
    }
  }

  .quick-pick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 10px;

    .quick-pick-label {
      color: var(--oem-text-dim, #7d8da1);
      font-size: 12px;
    }

    .quick-pick-tag {
      cursor: pointer;
    }
  }

  .model-tip {
    margin-top: 4px;
    color: var(--oem-text-dim, #7d8da1);
    font-size: 12px;
  }

  .status-section {
    margin-top: 20px;
    padding: 15px;
    background: rgba(0, 255, 0, 0.1);
    border-radius: 4px;

    &.offline {
      background: rgba(64, 158, 255, 0.12);
    }

    .progress-head {
      display: flex;
      align-items: center;
      gap: 10px;
      margin-bottom: 12px;

      .progress-message {
        color: #fff;
        font-size: 13px;
      }
    }

    .progress-meta {
      display: flex;
      justify-content: space-between;
      margin-top: 8px;
      color: var(--oem-text-dim, #7d8da1);
      font-size: 12px;
    }

    .segment-section {
      margin-top: 14px;

      .segment-header {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-bottom: 8px;
        color: #fff;
        font-size: 13px;
      }

      .segment-list {
        max-height: 320px;
        overflow-y: auto;
        @include custom-scrollbar;

        .segment-item {
          display: flex;
          gap: 8px;
          padding: 4px 0;
          border-bottom: 1px dashed rgba(255, 255, 255, 0.12);

          .segment-time {
            flex-shrink: 0;
            color: #79bbff;
            font-size: 12px;
          }

          .segment-text {
            color: #fff;
            font-size: 13px;
            word-break: break-all;
          }
        }
      }
    }

    .subtitle-preview {
      margin-top: 10px;
      padding: 10px;
      background: rgba(0, 0, 0, 0.3);
      border-radius: 4px;
      color: #fff;
      min-height: 40px;
      word-wrap: break-word;
    }
  }
}
</style>