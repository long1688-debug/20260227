<template>
  <div class="local-video-content">
    <!-- 视频播放器 -->
    <video
      v-if="hasVideoSource"
      ref="videoRef"
      class="video-element"
      :controls="showControls"
      autoplay
      playsinline
      :muted="isMuted"
      @loadedmetadata="onLoadedMetadata"
      @timeupdate="onTimeUpdate"
      @play="onPlay"
      @pause="onPause"
      @ended="onEnded"
    />


    <!-- 错误状态 -->
    <div
      v-if="error && !hasVideoSource"
      class="state-container error"
    >
      <el-icon :size="48">
        <Warning />
      </el-icon>
      <p>{{ error }}</p>
      <el-button
        size="small"
        @click="loadVideo"
      >
        重新加载
      </el-button>
    </div>

    <!-- 空状态 -->
    <div
      v-if="!hasVideoSource && !error"
      class="state-container empty"
    >
      <el-icon :size="48">
        <VideoPlay />
      </el-icon>
      <p>本地视频</p>
      <small>请选择视频文件</small>
    </div>
  </div>
</template>

<script setup>import { ref, watch, onMounted, onUnmounted, nextTick, computed } from 'vue';
import { VideoPlay, Loading, Warning } from '@element-plus/icons-vue';
import { useVideoSync } from '@/composables/useVideoSync';

const props = defineProps({
  source: {
    type: Object,
    required: true
  },
  showControls: {
    type: Boolean,
    default: true
  }
});
const emit = defineEmits(['loaded', 'timeupdate', 'play', 'pause', 'ended']);
const videoRef = ref(null);
const isLoading = ref(false);
const error = ref('');
const blobUrl = ref('');
const isMuted = ref(true);

const hasVideoSource = computed(() => {
  const s = props.source;
  return Boolean(
    s.url ||
    s.file ||
    s.filePath ||
    s.properties?.url ||
    s.properties?.file ||
    s.properties?.filePath
  );
});

// 🎯 视频同步支持
const { registerSlaveVideo, unregisterSlaveVideo } = useVideoSync();
let isSyncRegistered = false;

// 加载视频
const loadVideo = async () => {
  const s = props.source;
  console.log('[LocalVideoContent] loadVideo 开始, source:', {
    id: s.id,
    type: s.type,
    hasUrl: !!s.url,
    hasFile: !!s.file,
    fileIsFile: s.file instanceof File,
    hasFilePath: !!s.filePath,
    hasPropUrl: !!s.properties?.url,
    hasPropFile: !!s.properties?.file,
    propFileIsFile: s.properties?.file instanceof File,
    hasPropFilePath: !!s.properties?.filePath,
    hasVideoSource: hasVideoSource.value,
    videoRefExists: !!videoRef.value
  });

  if (!videoRef.value) {
    await nextTick();
  }
  if (!videoRef.value) {
    console.error('[LocalVideoContent] videoRef 为 null，无法加载视频');
    return;
  }
  isLoading.value = true;
  error.value = '';
  try {
    const fileObj = s.file || s.properties?.file;
    const filePath = s.filePath || s.properties?.filePath;
    const url = s.url || s.properties?.url;

    console.log('[LocalVideoContent] 加载源:', { fileObj: !!fileObj, fileObjIsFile: fileObj instanceof File, url, filePath });

    if (fileObj && fileObj instanceof File) {
      blobUrl.value = URL.createObjectURL(fileObj);
      videoRef.value.src = blobUrl.value;
      console.log('[LocalVideoContent] 使用 File 对象加载, blobUrl:', blobUrl.value);
    }
    else if (url) {
      videoRef.value.src = url;
      console.log('[LocalVideoContent] 使用 URL 加载:', url);
    }
    else if (filePath) {
      const isTauri = typeof window !== 'undefined' && window.__TAURI__ !== undefined;
      videoRef.value.src = isTauri ? `tauri://localhost/${filePath}` : filePath;
      console.log('[LocalVideoContent] 使用 filePath 加载:', videoRef.value.src);
    }
    else {
      console.warn('[LocalVideoContent] 没有可用的视频源');
    }
    videoRef.value.load();
    videoRef.value.play().catch(() => {});
    isLoading.value = false;
  }
  catch (err) {
    isLoading.value = false;
    error.value = err instanceof Error ? err.message : '视频加载失败';
    console.error('[LocalVideoContent] 视频加载失败:', err);
  }
};

// 清理Blob URL
const cleanupBlobUrl = () => {
  if (blobUrl.value && blobUrl.value.startsWith('blob:')) {
    URL.revokeObjectURL(blobUrl.value);
    blobUrl.value = '';
  }
};

// 🎯 注册视频到同步系统
const registerToSyncSystem = () => {
  if (!videoRef.value || !props.source.id || isSyncRegistered) {return;}

  // 使用 source.id 作为 canvasId（FreeCanvas 中每个源有唯一 ID）
  const canvasId = props.source.id;
  registerSlaveVideo(videoRef.value, canvasId, props.source);
  isSyncRegistered = true;
  console.log(`[LocalVideoContent] 已注册到同步系统: ${props.source.id}`);
};

// 🎯 从同步系统注销
const unregisterFromSyncSystem = () => {
  if (!isSyncRegistered) {return;}

  const canvasId = props.source.id;
  unregisterSlaveVideo(canvasId, props.source);
  isSyncRegistered = false;
  console.log(`[LocalVideoContent] 已从同步系统注销: ${props.source.id}`);
};

// 事件处理
const onLoadedMetadata = () => {
  emit('loaded');

  // 🎯 关键修复：本地视频拖拽同步 - 使用 videoState 进行初始 seek
  if (props.source.videoState && videoRef.value) {
    const { currentTime, paused, playbackRate } = props.source.videoState;
    if (currentTime && currentTime > 0) {
      console.log(`[LocalVideoContent] 本地视频初始 seek: currentTime=${currentTime.toFixed(2)}s`);
      videoRef.value.currentTime = currentTime;
      if (playbackRate && playbackRate !== 1) {
        videoRef.value.playbackRate = playbackRate;
      }
    }
  }

  // 🎯 注册到同步系统
  registerToSyncSystem();
};

const onTimeUpdate = () => {
  if (videoRef.value) {
    emit('timeupdate', {
      currentTime: videoRef.value.currentTime,
      duration: videoRef.value.duration
    });
  }
};

const onPlay = () => {
  emit('play');
};

const onPause = () => {
  emit('pause');
};

const onEnded = () => {
  emit('ended');
};

// 监听source变化
watch(() => [
  props.source.url,
  props.source.file,
  props.source.filePath,
  props.source.properties?.file,
  props.source.properties?.filePath,
  props.source.properties?.url
], () => {
  // 🎯 源变化时先注销同步
  unregisterFromSyncSystem();
  cleanupBlobUrl();
  loadVideo();
});

onMounted(() => {
  loadVideo();
});

onUnmounted(() => {
  // 🎯 组件卸载时注销同步
  unregisterFromSyncSystem();
  cleanupBlobUrl();
});
</script>

<style scoped lang="scss">
.local-video-content {
  width: 100%;
  height: 100%;
  background: #000;
  position: relative;
}

.video-element {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.state-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: #999;

  p {
    margin: 0;
    font-size: 14px;
  }

  small {
    font-size: 12px;
    opacity: 0.7;
  }

  &.loading {
    color: #4299e1;
  }

  &.error {
    color: #f56c6c;
  }

  &.empty {
    color: #666;
  }
}
</style>
