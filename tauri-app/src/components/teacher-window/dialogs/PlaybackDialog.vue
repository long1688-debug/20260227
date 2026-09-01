<template>
  <el-dialog
    v-model="visible"
    title="录制回放"
    width="100%"
    :fullscreen="true"
    class="playback-dialog"
  >
    <div class="playback-container">
      <div class="playback-wrapper">
        <video
          ref="videoRef"
          class="playback-video"
          controls
          autoplay
          @timeupdate="onTimeUpdate"
        ></video>

        <!-- 标记点列表 -->
        <div v-if="markers.length > 0" class="markers-panel">
          <div class="markers-header">
            <span class="markers-title">打点标记 ({{ markers.length }})</span>
          </div>
          <div class="markers-list">
            <div
              v-for="marker in markers"
              :key="marker.id"
              class="marker-item"
              :class="{ active: isMarkerActive(marker.timestamp) }"
              @click="jumpToMarker(marker)"
            >
              <span class="marker-icon">📍</span>
              <span class="marker-label">{{ marker.label }}</span>
              <span class="marker-time">{{ marker.timestamp_formatted }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  </el-dialog>
</template>

<script setup>
import { ref, watch, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

const props = defineProps({
  modelValue: {
    type: Boolean,
    default: false
  },
  videoUrl: {
    type: String,
    default: ''
  }
})

const emit = defineEmits(['update:modelValue'])

const visible = ref(props.modelValue)
const videoRef = ref(null)
const currentTime = ref(0)
const markers = ref([])

// 加载当前视频的标记（Tauri 原生）
const loadMarkersForVideo = async (filePath) => {
  if (!filePath) {
    markers.value = []
    return
  }
  try {
    const markersList = await invoke('get_markers_for_file', { filePath })
    markers.value = markersList
    console.log('[PlaybackDialog] 加载标记:', markers.value.length, '个')
  } catch (error) {
    console.error('[PlaybackDialog] 加载标记失败:', error)
    markers.value = []
  }
}

// 监听视频URL变化，加载对应标记
watch(() => props.videoUrl, async (newUrl) => {
  if (newUrl) {
    await loadMarkersForVideo(newUrl)
  }
})

watch(() => props.modelValue, async (val) => {
  visible.value = val
  if (val && props.videoUrl && videoRef.value) {
    videoRef.value.src = props.videoUrl
    await loadMarkersForVideo(props.videoUrl)
  }
})

watch(visible, (val) => {
  emit('update:modelValue', val)
  if (!val && videoRef.value) {
    videoRef.value.pause()
    videoRef.value.src = ''
  }
})

// 监听时间更新
const onTimeUpdate = () => {
  if (videoRef.value) {
    currentTime.value = videoRef.value.currentTime
  }
}

// 判断标记是否处于活跃状态（当前时间接近标记时间）
const isMarkerActive = (timestamp) => {
  return Math.abs(currentTime.value - timestamp) < 2
}

// 跳转到标记
const jumpToMarker = (marker) => {
  if (videoRef.value) {
    videoRef.value.currentTime = marker.timestamp
    console.log('[PlaybackDialog] 跳转到标记:', marker.label, '时间:', marker.timestamp_formatted)
  }
}

// 监听全局标记跳转事件
const handleMarkerJump = (event) => {
  const { timestamp } = event.detail
  if (videoRef.value) {
    videoRef.value.currentTime = timestamp
    console.log('[PlaybackDialog] 外部触发跳转到:', timestamp)
  }
}

onMounted(async () => {
  window.addEventListener('recording-marker-jump', handleMarkerJump)

  // 加载标记数据
  try {
    await invoke('load_markers')
  } catch (error) {
    console.error('[PlaybackDialog] 加载标记数据失败:', error)
  }
})

onUnmounted(() => {
  window.removeEventListener('recording-marker-jump', handleMarkerJump)
})
</script>

<style lang="scss" scoped>
.playback-dialog {
  :deep(.el-dialog__body) {
    padding: 0;
    height: calc(100vh - 60px);
  }
}

.playback-container {
  width: 100%;
  height: 100%;
  background: #000;
}

.playback-wrapper {
  display: flex;
  width: 100%;
  height: 100%;
}

.playback-video {
  flex: 1;
  max-width: calc(100% - 300px);
  height: 100%;
  outline: none;
  background: #000;
}

.markers-panel {
  width: 300px;
  height: 100%;
  background: #1B263B;
  border-left: 1px solid #2D3A4F;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.markers-header {
  padding: 16px;
  border-bottom: 1px solid #2D3A4F;
  flex-shrink: 0;

  .markers-title {
    font-size: 14px;
    font-weight: 600;
    color: #E0E1DD;
  }
}

.markers-list {
  flex: 1;
  overflow-y: auto;
  padding: 8px;

  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: transparent;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.2);
    border-radius: 3px;

    &:hover {
      background: rgba(255, 255, 255, 0.3);
    }
  }
}

.marker-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px;
  margin-bottom: 6px;
  background: #0D1B2A;
  border-radius: 6px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    background: #415A77;
    transform: translateX(4px);
  }

  &.active {
    background: #F59E0B;
    color: #fff;

    .marker-time {
      background: rgba(0, 0, 0, 0.3);
    }
  }

  .marker-icon {
    font-size: 18px;
    flex-shrink: 0;
  }

  .marker-label {
    flex: 1;
    font-size: 13px;
    font-weight: 500;
    color: #E0E1DD;
  }

  .marker-time {
    font-size: 12px;
    font-family: 'Courier New', monospace;
    color: #778DA9;
    background: rgba(255, 255, 255, 0.1);
    padding: 4px 8px;
    border-radius: 4px;
    flex-shrink: 0;
  }
}
</style>
