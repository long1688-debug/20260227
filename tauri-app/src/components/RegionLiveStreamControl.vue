<template>
  <div class="region-live-stream-control">
    <!-- 直播状态指示器 -->
    <div class="status-bar">
      <div
        class="status-indicator"
        :class="streamStatus"
      >
        <span
          class="dot"
          :class="{ active: isStreaming }"
        />
        <span class="text">{{ statusText }}</span>
      </div>

      <div
        v-if="isStreaming"
        class="stream-info"
      >
        <span class="duration">{{ streamDuration }}</span>
        <span class="viewers">👥 {{ viewers }}</span>
      </div>
    </div>

    <!-- 直播控制按钮 -->
    <div class="controls">
      <el-button
        v-if="!isStreaming"
        type="danger"
        size="small"
        :loading="isPreparing"
        :disabled="isPreparing"
        @click="handleStartStream"
      >
        <el-icon><VideoCamera /></el-icon>
        <span>{{ isPreparing ? '准备中...' : '开始直播' }}</span>
      </el-button>

      <el-button
        v-else
        type="warning"
        size="small"
        @click="handleStopStream"
      >
        <el-icon><SwitchButton /></el-icon>
        <span>停止直播</span>
      </el-button>
    </div>

    <!-- 直播设置 -->
    <el-dialog
      v-model="showSettings"
      title="直播设置"
      width="500px"
      :close-on-click-modal="false"
    >
      <el-form
        :model="settings"
        label-width="120px"
      >
        <el-form-item label="帧率">
          <el-slider
            v-model="settings.fps"
            :min="15"
            :max="60"
            :step="5"
            show-input
          />
        </el-form-item>

        <el-form-item label="最大宽度">
          <el-select
            v-model="settings.maxWidth"
            style="width: 100%"
          >
            <el-option
              label="1280 (HD)"
              :value="1280"
            />
            <el-option
              label="1920 (Full HD)"
              :value="1920"
            />
            <el-option
              label="2560 (2K)"
              :value="2560"
            />
          </el-select>
        </el-form-item>

        <el-form-item label="启用音频">
          <el-switch v-model="settings.enableAudio" />
        </el-form-item>

        <el-form-item
          v-if="settings.enableAudio"
          label="启用麦克风"
        >
          <el-switch v-model="settings.enableMicrophone" />
        </el-form-item>

        <el-form-item
          v-if="settings.enableAudio"
          label="视频声音"
        >
          <el-switch v-model="settings.enableVideoAudio" />
        </el-form-item>

        <el-form-item label="水印文字">
          <el-input
            v-model="settings.watermarkText"
            placeholder="可选，例如：实训教学系统"
          />
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="showSettings = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="confirmStart"
        >
          开始直播
        </el-button>
      </template>
    </el-dialog>

    <!-- 错误提示 -->
    <el-dialog
      v-model="showError"
      title="直播错误"
      width="400px"
    >
      <el-alert
        :title="error"
        type="error"
        :closable="false"
        show-icon
      />
      <template #footer>
        <el-button
          type="primary"
          @click="showError = false"
        >
          确定
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { VideoCamera, SwitchButton } from '@element-plus/icons-vue'
import { useRegionLiveStreaming } from '@/composables/useRegionLiveStreaming'
import { ElMessage } from 'element-plus'

const props = defineProps({
  autoStart: {
    type: Boolean,
    default: false
  }
})

const emit = defineEmits(['stream-started', 'stream-stopped', 'error'])

const showSettings = ref(false)
const showError = ref(false)

const settings = ref({
  fps: 30,
  maxWidth: 1920,
  enableAudio: true,
  enableMicrophone: false,
  enableVideoAudio: true,
  watermarkText: ''
})

const {
  streamStatus,
  streamInfo,
  error,
  viewers,
  streamDuration,
  isStreaming,
  isPreparing,
  isIdle,
  hasError,
  startStream,
  stopStream
} = useRegionLiveStreaming()

const statusText = computed(() => {
  switch (streamStatus.value) {
    case 'idle': return '未直播'
    case 'preparing': return '准备中...'
    case 'streaming': return '直播中'
    case 'error': return '错误'
    default: return '未知'
  }
})

watch(hasError, (hasErr) => {
  if (hasErr && error.value) {
    showError.value = true
    ElMessage.error(error.value)
  }
})

const handleStartStream = () => {
  showSettings.value = true
}

const confirmStart = async () => {
  showSettings.value = false

  try {
    const watermark = settings.value.watermarkText
      ? {
          text: settings.value.watermarkText,
          position: 'bottom-right',
          fontSize: 24,
          color: '#FFFFFF',
          opacity: 0.8
        }
      : null

    const info = await startStream({
      fps: settings.value.fps,
      maxWidth: settings.value.maxWidth,
      enableAudio: settings.value.enableAudio,
      enableMicrophone: settings.value.enableMicrophone,
      enableVideoAudio: settings.value.enableVideoAudio,
      watermark
    })

    ElMessage.success('直播已启动')
    emit('stream-started', info)
  } catch (err) {
    console.error('[区域直播] 启动失败:', err)
    ElMessage.error('启动直播失败: ' + err.message)
    emit('error', err)
  }
}

const handleStopStream = async () => {
  try {
    await stopStream()
    ElMessage.success('直播已停止')
    emit('stream-stopped')
  } catch (err) {
    console.error('[区域直播] 停止失败:', err)
    ElMessage.error('停止直播失败')
  }
}
</script>

<style scoped>
.region-live-stream-control {
  padding: 12px;
  background: #1a1a1a;
  border-radius: 8px;
}

.status-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 12px;
}

.status-indicator {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  background: #2a2a2a;
  border-radius: 4px;
}

.status-indicator .dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #666;
  transition: background 0.3s;
}

.status-indicator .dot.active {
  background: #f44336;
  animation: pulse 1.5s infinite;
}

.status-indicator.streaming .dot {
  background: #4caf50;
}

.status-indicator.error .dot {
  background: #f44336;
}

.status-indicator .text {
  color: #fff;
  font-size: 14px;
}

.stream-info {
  display: flex;
  gap: 16px;
  color: #aaa;
  font-size: 13px;
}

.stream-info .duration {
  font-family: monospace;
}

.controls {
  display: flex;
  justify-content: center;
}

.controls .el-button {
  min-width: 140px;
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}
</style>
