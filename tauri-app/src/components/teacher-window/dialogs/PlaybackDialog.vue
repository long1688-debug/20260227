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
          @error="onVideoError"
        />

        <!-- 标记点列表 -->
        <div
          v-if="markers.length > 0"
          class="markers-panel"
        >
          <div class="markers-header">
            <span class="markers-title">打点标记 ({{ markers.length }})</span>
          </div>
          <div class="markers-list">
            <div
              v-for="marker in markers"
              :key="marker.id"
              class="marker-item"
              :class="{ active: isMarkerActive(marker.timestamp), editing: editingId === marker.id }"
              @click="handleMarkerClick(marker)"
            >
              <span class="marker-icon">📍</span>

              <!-- 内联重命名：Enter 保存 / Esc 取消 / 失焦保存 -->
              <el-input
                v-if="editingId === marker.id"
                :ref="setLabelInputRef"
                v-model="editingLabel"
                class="marker-label-input"
                size="small"
                maxlength="50"
                @click.stop
                @keydown.enter.stop.prevent="saveMarkerLabel(marker)"
                @keydown.esc="cancelEditMarker"
                @blur="saveMarkerLabel(marker)"
              />
              <template v-else>
                <span
                  class="marker-label"
                  title="双击可重命名"
                  @dblclick.stop="startEditMarker(marker)"
                >{{ marker.label }}</span>
                <el-icon
                  class="marker-edit"
                  title="重命名"
                  @click.stop="startEditMarker(marker)"
                >
                  <Edit />
                </el-icon>
              </template>

              <span class="marker-time">{{ marker.timestamp_formatted }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  </el-dialog>
</template>

<script setup>
import { ref, watch, nextTick, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ElMessage } from 'element-plus'
import { Edit } from '@element-plus/icons-vue'

const props = defineProps({
  modelValue: {
    type: Boolean,
    default: false
  },
  // 可播放的 URL（asset 协议），赋给 <video>
  videoUrl: {
    type: String,
    default: ''
  },
  // 视频绝对路径，用于查同目录的 <视频名>.markers.json 旁车文件
  videoPath: {
    type: String,
    default: ''
  }
})

const emit = defineEmits(['update:modelValue'])

const visible = ref(props.modelValue)
const videoRef = ref(null)
const currentTime = ref(0)
const markers = ref([])

// 标记重命名状态
const editingId = ref('')
const editingLabel = ref('')
let labelInputEl = null
// el-input 在 v-for 里用函数 ref，避免 ref 收到数组
const setLabelInputRef = (el) => {
  labelInputEl = el
}

// 加载当前视频的标记（Tauri 原生）
const loadMarkersForVideo = async (filePath) => {
  editingId.value = '' // 切换视频时退出编辑态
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

// 标记查询优先用绝对路径（后端按路径找旁车文件），没有则退回 URL
const markerPath = () => props.videoPath || props.videoUrl

// 把当前 URL 应用到 <video>
const applyVideoSrc = () => {
  const el = videoRef.value
  if (!el) {return}
  if (!props.videoUrl) {
    el.removeAttribute('src')
    el.load()
    return
  }
  el.pause()
  el.src = props.videoUrl
  el.load() // 切换地址后必须 load()，否则可能仍显示上一个视频
  el.currentTime = 0
  currentTime.value = 0
  el.play().catch(err => console.warn('[PlaybackDialog] 自动播放被阻止:', err))
}

// 监听视频URL变化，加载对应标记
watch(() => props.videoUrl, async () => {
  if (!visible.value) {return}
  applyVideoSrc()
  await loadMarkersForVideo(markerPath())
})

watch(() => props.videoPath, async () => {
  if (visible.value) {
    await loadMarkersForVideo(markerPath())
  }
})

watch(() => props.modelValue, async (val) => {
  visible.value = val
  if (val) {
    await nextTick()
    applyVideoSrc()
    await loadMarkersForVideo(markerPath())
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

// 视频加载失败时打印原因（黑屏 0:00 一般是 src 不是可加载的 asset URL）
const onVideoError = () => {
  const err = videoRef.value && videoRef.value.error
  console.error('[PlaybackDialog] 视频加载失败:', {
    src: videoRef.value && videoRef.value.currentSrc,
    path: props.videoPath,
    code: err && err.code,
    message: err && err.message
  })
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

// 点击标记行：编辑中不跳转，避免输入时画面乱跳
const handleMarkerClick = (marker) => {
  if (editingId.value) {return}
  jumpToMarker(marker)
}

// 进入重命名（双击名称 / 点铅笔图标）
const startEditMarker = (marker) => {
  editingId.value = marker.id
  editingLabel.value = marker.label
  nextTick(() => {
    if (labelInputEl && labelInputEl.focus) {
      labelInputEl.focus()
      if (labelInputEl.select) {labelInputEl.select()}
    }
  })
}

// 取消重命名（Esc）
const cancelEditMarker = () => {
  editingId.value = ''
}

// 保存新名称（Enter 或失焦），同步到后端旁车文件
const saveMarkerLabel = async (marker) => {
  if (editingId.value !== marker.id) {return} // 已经保存/取消过，忽略重复触发
  const next = (editingLabel.value || '').trim()
  editingId.value = ''
  if (!next || next === marker.label) {return}

  try {
    await invoke('update_recording_marker_label', { markerId: marker.id, label: next })
    marker.label = next
    ElMessage.success('标记已重命名为「' + next + '」')
    console.log('[PlaybackDialog] 标记重命名:', marker.id, '->', next)
  } catch (error) {
    console.error('[PlaybackDialog] 重命名标记失败:', error)
    ElMessage.error('重命名失败: ' + (error.message || error))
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
  background: var(--oem-panel-bg, #0A0F18);
  border-left: 1px solid var(--oem-border, #1B2432);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.markers-header {
  padding: 16px;
  border-bottom: 1px solid var(--oem-border, #1B2432);
  flex-shrink: 0;

  .markers-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }
}

.markers-list {
  flex: 1;
  overflow: hidden;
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
  background: var(--oem-app-bg, #05070C);
  border-radius: 6px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    background: var(--oem-hover, #16202E);
    transform: translateX(4px);
  }

  &.active {
    background: #F59E0B;
    color: #fff;

    .marker-time {
      background: rgba(0, 0, 0, 0.3);
    }
  }

  &.editing {
    background: var(--oem-hover, #16202E);
    transform: none;
  }

  &:hover .marker-edit {
    opacity: 1;
  }

  .marker-icon {
    font-size: 18px;
    flex-shrink: 0;
  }

  .marker-label {
    flex: 1;
    font-size: 13px;
    font-weight: 500;
    color: var(--oem-text, #D6DFE9);
  }

  .marker-label-input {
    flex: 1;
    min-width: 0;
  }

  .marker-edit {
    flex-shrink: 0;
    font-size: 14px;
    color: var(--oem-text-dim, #7D8DA1);
    opacity: 0;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      color: #F59E0B;
    }
  }

  .marker-time {
    font-size: 12px;
    font-family: 'Courier New', monospace;
    color: var(--oem-text-dim, #7D8DA1);
    background: rgba(255, 255, 255, 0.1);
    padding: 4px 8px;
    border-radius: 4px;
    flex-shrink: 0;
  }
}
</style>
