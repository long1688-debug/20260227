<template>
  <div class="local-camera-content">
    <!-- 原始视频画面（隐藏） -->
    <video
      v-if="canShowVideo && !isLoading && !error"
      ref="bindVideoEl"
      class="camera-video"
      autoplay
      playsinline
      :class="{ 'hidden': enableSegmentation }"
    />

    <!-- 抠像后画面（Canvas） -->
    <canvas
      v-if="canShowVideo && !isLoading && !error && enableSegmentation"
      ref="segmentCanvas"
      class="camera-canvas"
    />

    <!-- 加载状态 -->
    <div v-else-if="isLoading" class="state-container loading">
      <el-icon class="is-loading" :size="48"><Loading /></el-icon>
      <p>{{ loadingText }}</p>
    </div>

    <!-- 错误状态 -->
    <div v-else-if="error" class="state-container error">
      <el-icon :size="48"><Warning /></el-icon>
      <p>{{ error }}</p>
      <el-button size="small" @click="startCamera">重新启动</el-button>
    </div>

    <!-- 空状态 -->
    <div v-else class="state-container empty">
      <el-icon :size="48"><Camera /></el-icon>
      <p>本地摄像头</p>
      <small>请选择摄像头设备</small>
    </div>

    <!-- 抠像控制按钮 -->
    <div
      v-if="canShowVideo && !isLoading && !error"
      class="segmentation-controls"
    >
      <el-button
        size="small"
        :type="enableSegmentation ? 'primary' : 'default'"
        @click="toggleSegmentation"
        :loading="segmentLoading"
      >
        <el-icon><MagicStick /></el-icon>
        {{ enableSegmentation ? '关闭抠像' : '开启抠像' }}
      </el-button>
      <el-button
        v-if="enableSegmentation && virtualBackground"
        size="small"
        type="warning"
        @click="clearBackground"
      >
        清除背景
      </el-button>
      <el-button
        v-if="enableSegmentation"
        size="small"
        :type="isRecording ? 'danger' : 'success'"
        @click="toggleRecording"
      >
        <el-icon><VideoCamera v-if="!isRecording" /><VideoPause v-else /></el-icon>
        {{ isRecording ? `录制中 ${formatDuration(recordingDuration)}` : '录制视频' }}
      </el-button>
    </div>
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onUnmounted, computed, nextTick } from 'vue';
import { Camera, Loading, Warning, MagicStick, VideoCamera, VideoPause } from '@element-plus/icons-vue';
import { useSourceStore } from '@/stores/sourceStore';
import {
  isSharedStreamUsable as isUsableStream,
  acquireSharedCameraStream as acquireGlobalSharedStream,
  releaseSharedCameraStream as releaseGlobalSharedStream,
  cloneMediaStream
} from '@/utils/sharedCameraStream';
import {
  createSegmentedStream,
  createChromakeyStream,
  createSegmentedStreamWithBackground,
  getSegmenterStatus,
  isSegmenterAvailable
} from '@/utils/backgroundSegmentation';
import { createVideoComposer, saveVideoBlob } from '@/utils/videoComposer';

const props = defineProps({
  source: {
    type: Object,
    required: true
  }
});

const sourceStore = useSourceStore();
const videoEl = ref(null);
const segmentCanvas = ref(null);
const stream = ref(null);
const isLoading = ref(false);
const error = ref('');
const activeSharedKey = ref('');
const enableSegmentation = ref(false);
const segmentLoading = ref(false);
const loadingText = ref('正在启动摄像头...');
const segmentationMode = ref(null);
// 虚拟背景配置
const virtualBackground = ref(null);
// 录制状态
const isRecording = ref(false);
const recordingDuration = ref(0);
let recordingTimer = null;
let videoComposer = null;
let startToken = 0;
let segmentationController = null;

const sourceId = computed(() => {
  return props.source.properties?.sourceId ||
    props.source.originalStreamId ||
    props.source.streamId ||
    props.source.id;
});

const originalSource = computed(() => {
  if (!sourceId.value) return null;
  // 优先精确匹配 ID，再匹配 streamId
  return sourceStore.sources.find(source =>
    source.id === sourceId.value || source.streamId === sourceId.value
  ) || null;
});

const deviceId = computed(() => {
  return props.source.properties?.deviceId ||
    props.source.deviceId ||
    props.source.device?.deviceId ||
    originalSource.value?.deviceId ||
    originalSource.value?.device?.deviceId ||
    '';
});

const sourceStream = computed(() => {
  // 1. 克隆源自身的 stream（由 cloneSourceForCanvas 设置）
  if (props.source.stream && isUsableStream(props.source.stream)) {
    return props.source.stream;
  }
  // 2. properties 中的 stream
  if (props.source.properties?.stream && isUsableStream(props.source.properties.stream)) {
    return props.source.properties.stream;
  }
  // 3. 原始源（预览区）的 stream
  if (originalSource.value?.stream && isUsableStream(originalSource.value.stream)) {
    return originalSource.value.stream;
  }
  // 4. 降级：返回可能已失效的流，让 acquireSharedCameraStream 兜底
  return props.source.stream ||
    props.source.properties?.stream ||
    originalSource.value?.stream ||
    null;
});

const canShowVideo = computed(() => {
  return Boolean(deviceId.value || sourceStream.value);
});

const createVideoConstraints = () => {
  return deviceId.value
    ? {
        deviceId: deviceId.value,
        width: { ideal: 1920, min: 640 },
        height: { ideal: 1080, min: 480 },
        frameRate: { ideal: 30 }
      }
    : {
        width: { ideal: 1920, min: 640 },
        height: { ideal: 1080, min: 480 },
        frameRate: { ideal: 30 }
      };
};

const acquireSharedCameraStream = async () => {
  const key = deviceId.value || 'default-camera';
  const stream = await acquireGlobalSharedStream(key, createVideoConstraints());
  if (stream) {
    activeSharedKey.value = key;
  }
  return stream;
};

const releaseSharedCameraStream = () => {
  if (!activeSharedKey.value) return;
  releaseGlobalSharedStream(activeSharedKey.value);
  activeSharedKey.value = '';
};

const bindVideoEl = (el) => {
  videoEl.value = el;
  if (el && stream.value && el.srcObject !== stream.value) {
    el.srcObject = stream.value;
  }
};

const stopCamera = () => {
  if (stream.value) {
    stream.value.getTracks().forEach(track => track.stop());
    stream.value = null;
  }
  if (videoEl.value) {
    videoEl.value.srcObject = null;
  }
  releaseSharedCameraStream();
};

const startCamera = async () => {
  if (!deviceId.value && !sourceStream.value) return;

  const token = ++startToken;
  isLoading.value = true;
  error.value = '';

  let usedSharedStream = false;
  let needNewStream = false;

  try {
    let inputStream = sourceStream.value;

    if (!inputStream || !isUsableStream(inputStream)) {
      needNewStream = true;
      inputStream = await acquireSharedCameraStream();
      usedSharedStream = true;
    }

    if (token !== startToken) {
      if (usedSharedStream) {
        releaseSharedCameraStream();
      }
      return;
    }

    if (!inputStream) {
      throw new Error('无法获取摄像头流');
    }

    // 🎯 关键修复：只在需要换流时才停止旧流，避免频繁 stopCamera 导致共享流被错误释放
    if (needNewStream || !stream.value || stream.value !== inputStream) {
      // 先断开旧流（不释放共享引用，因为 acquireSharedCameraStream 已经 +1）
      if (stream.value && stream.value !== inputStream) {
        stream.value.getTracks().forEach(track => track.stop());
      }
      if (videoEl.value && videoEl.value.srcObject !== inputStream) {
        videoEl.value.srcObject = null;
      }
    }

    const nextStream = cloneMediaStream(inputStream) || inputStream;
    stream.value = nextStream;

    if (videoEl.value) {
      videoEl.value.srcObject = nextStream;
    }

    await nextTick();

    if (videoEl.value) {
      await videoEl.value.play().catch(() => {});
    }

    isLoading.value = false;
  } catch (err) {
    if (usedSharedStream) {
      releaseSharedCameraStream();
    }

    if (token === startToken) {
      isLoading.value = false;
      error.value = err instanceof Error ? err.message : '摄像头启动失败';
      console.error('[LocalCameraContent] 摄像头启动失败:', err);
    }
  }
};

const toggleSegmentation = async (mode = 'ai', options = {}) => {
  if (segmentLoading.value) return;

  if (enableSegmentation.value) {
    if (segmentationController) {
      segmentationController.stop();
      segmentationController = null;
    }
    enableSegmentation.value = false;
    segmentationMode.value = null;
    virtualBackground.value = null;
    // 停止录制
    if (isRecording.value) {
      await stopRecording();
    }
  } else {
    segmentLoading.value = true;

    try {
      if (mode === 'ai') {
        loadingText.value = '正在加载AI模型...';
        const status = getSegmenterStatus();
        if (status === 'not_loaded') {
          loadingText.value = '正在下载AI模型，请稍候...';
        } else if (status === 'loading') {
          loadingText.value = 'AI模型加载中...';
        }
      } else {
        loadingText.value = '正在启动绿幕抠像...';
      }

      await nextTick();

      if (!videoEl.value) {
        throw new Error('视频元素未就绪');
      }

      // 构建虚拟背景配置
      const bgConfig = buildBackgroundConfig(options);

      // AI模式：如果有虚拟背景，使用 createSegmentedStreamWithBackground
      if (mode === 'ai' && bgConfig && bgConfig.type !== 'none') {
        segmentationController = createSegmentedStreamWithBackground(videoEl.value, {
          fps: options.fps || 15,
          background: bgConfig,
          onProgress: () => {},
          onError: (err) => {
            console.error('[LocalCameraContent] AI抠像+虚拟背景错误:', err);
          }
        });
        virtualBackground.value = bgConfig;
      } else if (mode === 'ai') {
        segmentationController = createSegmentedStream(videoEl.value, {
          fps: options.fps || 15,
          onProgress: () => {},
          onError: (err) => {
            console.error('[LocalCameraContent] AI抠像错误:', err);
          }
        });
      } else {
        // 绿幕模式：构建背景配置
        const chromaBgImage = options.background_type === 'image' ? options.background_image : null;
        segmentationController = createChromakeyStream(videoEl.value, {
          fps: 15,
          color: options.color || '0x00FF00',
          similarity: options.similarity || 0.4,
          blend: options.blend || 0.1,
          backgroundImage: chromaBgImage,
          onProgress: () => {},
          onError: (err) => {
            console.error('[LocalCameraContent] 绿幕抠像错误:', err);
          }
        });
        if (bgConfig && bgConfig.type !== 'none') {
          virtualBackground.value = bgConfig;
        }
      }

      await segmentationController.start();

      enableSegmentation.value = true;
      segmentationMode.value = mode;
      await nextTick();

      if (segmentCanvas.value) {
        const templateCanvas = segmentCanvas.value;
        const srcCanvas = segmentationController.canvas;
        templateCanvas.width = srcCanvas.width || 640;
        templateCanvas.height = srcCanvas.height || 480;
        templateCanvas.style.width = '100%';
        templateCanvas.style.height = '100%';
        const drawCtx = templateCanvas.getContext('2d');

        const drawFrame = () => {
          if (!enableSegmentation.value || !segmentationController) return;
          if (srcCanvas.width > 0 && srcCanvas.height > 0) {
            if (templateCanvas.width !== srcCanvas.width) templateCanvas.width = srcCanvas.width;
            if (templateCanvas.height !== srcCanvas.height) templateCanvas.height = srcCanvas.height;
            drawCtx.drawImage(srcCanvas, 0, 0);
          }
          requestAnimationFrame(drawFrame);
        };
        requestAnimationFrame(drawFrame);
      } else {
        console.warn('[LocalCameraContent] segmentCanvas 未就绪，画布无法显示');
      }

      console.log(`[LocalCameraContent] ${mode === 'ai' ? 'AI' : '绿幕'}抠像功能已启用${virtualBackground.value ? ' (含虚拟背景)' : ''}`);
    } catch (err) {
      console.error('[LocalCameraContent] 启用抠像失败:', err);
      error.value = '启用抠像失败: ' + (err instanceof Error ? err.message : '未知错误');
    } finally {
      segmentLoading.value = false;
      loadingText.value = '正在启动摄像头...';
    }
  }
};

/**
 * 从抠像选项构建虚拟背景配置
 */
const buildBackgroundConfig = (options) => {
  const bgType = options.background_type || 'none';
  if (bgType === 'none') return null;

  switch (bgType) {
    case 'image':
      return options.background_image ? { type: 'image', src: options.background_image } : null;
    case 'video':
      return options.background_video ? { type: 'video', src: options.background_video, loop: true } : null;
    case 'blur':
      return { type: 'blur', blurIntensity: options.blur_intensity || 15 };
    case 'color':
      return { type: 'color', color: options.background_color || '#000000' };
    default:
      return null;
  }
};

/**
 * 清除虚拟背景
 */
const clearBackground = async () => {
  virtualBackground.value = null;
  if (segmentationController && segmentationController.setBackground) {
    await segmentationController.setBackground({ type: 'none' });
  }
  console.log('[LocalCameraContent] 虚拟背景已清除');
};

/**
 * 动态切换虚拟背景
 */
const switchBackground = async (bgConfig) => {
  if (!segmentationController || !segmentationController.setBackground) {
    console.warn('[LocalCameraContent] 当前抠像模式不支持动态切换背景');
    return;
  }
  await segmentationController.setBackground(bgConfig);
  virtualBackground.value = bgConfig;
  console.log('[LocalCameraContent] 虚拟背景已切换:', bgConfig.type);
};

/**
 * 格式化录制时长
 */
const formatDuration = (seconds) => {
  const m = Math.floor(seconds / 60).toString().padStart(2, '0');
  const s = (seconds % 60).toString().padStart(2, '0');
  return `${m}:${s}`;
};

/**
 * 切换录制状态
 */
const toggleRecording = async () => {
  if (isRecording.value) {
    await stopRecording();
  } else {
    await startRecording();
  }
};

/**
 * 开始录制
 */
const startRecording = async () => {
  if (!segmentationController || !segmentationController.canvas) {
    console.error('[LocalCameraContent] 无法录制：抠像画布未就绪');
    return;
  }

  try {
    const canvas = segmentationController.canvas;
    const stream = canvas.captureStream(15);

    videoComposer = createVideoComposer(stream, {
      format: 'webm',
      videoBitsPerSecond: 2500000,
      onProgress: (progress) => {
        // 录制进度回调
      },
      onError: (err) => {
        console.error('[LocalCameraContent] 录制错误:', err);
        stopRecording();
      }
    });

    videoComposer.start();
    isRecording.value = true;
    recordingDuration.value = 0;

    // 录制计时器
    recordingTimer = setInterval(() => {
      recordingDuration.value++;
    }, 1000);

    console.log('[LocalCameraContent] 视频录制已开始');
  } catch (e) {
    console.error('[LocalCameraContent] 启动录制失败:', e);
  }
};

/**
 * 停止录制
 */
const stopRecording = async () => {
  if (!videoComposer) return;

  try {
    const blob = await videoComposer.stop();
    videoComposer = null;

    if (recordingTimer) {
      clearInterval(recordingTimer);
      recordingTimer = null;
    }
    isRecording.value = false;

    // 保存视频文件
    if (blob && blob.size > 0) {
      const timestamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
      const filename = `virtual-background-${timestamp}.webm`;
      await saveVideoBlob(blob, filename);
      console.log('[LocalCameraContent] 视频已保存:', filename);
    }

    recordingDuration.value = 0;
  } catch (e) {
    console.error('[LocalCameraContent] 停止录制失败:', e);
    isRecording.value = false;
    if (recordingTimer) {
      clearInterval(recordingTimer);
      recordingTimer = null;
    }
  }
};

watch([deviceId, sourceStream], () => {
  // 🎯 修复：不再无条件 stopCamera，由 startCamera 内部判断是否需要换流
  startCamera();
});

// 监听 AI 抠像切换事件（来自 ChromakeyDialog）
watch(() => sourceStore.aiKeyingToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) return
  console.log('[LocalCameraContent] 收到 AI 抠像切换事件:', newEvent)
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'ai')) {
    toggleSegmentation('ai', { fps: newEvent.fps })
  } else if (!newEvent.enabled && segmentationMode.value === 'ai') {
    toggleSegmentation()
  }
}, { deep: true })

// 监听绿幕抠像切换事件（来自 ChromakeyDialog）
watch(() => sourceStore.chromakeyToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) return
  console.log('[LocalCameraContent] 收到绿幕抠像切换事件:', newEvent)
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'chroma')) {
    toggleSegmentation('chroma', {
      color: newEvent.color,
      similarity: newEvent.similarity,
      blend: newEvent.blend,
      background_image: newEvent.background_image,
      background_video: newEvent.background_video,
      background_type: newEvent.background_type,
      blur_intensity: newEvent.blur_intensity,
      background_color: newEvent.background_color,
    })
  } else if (!newEvent.enabled && segmentationMode.value === 'chroma') {
    toggleSegmentation()
  }
}, { deep: true })

onMounted(() => {
  startCamera();
});

onUnmounted(() => {
  startToken++;
  if (segmentationController) {
    segmentationController.stop();
    segmentationController = null;
  }
  // 清理录制
  if (isRecording.value) {
    stopRecording();
  }
  if (recordingTimer) {
    clearInterval(recordingTimer);
    recordingTimer = null;
  }
  stopCamera();
});
</script>

<style scoped lang="scss">
.local-camera-content {
  width: 100%;
  height: 100%;
  background: #000;
  position: relative;
}

.camera-video {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.camera-video.hidden {
  position: absolute;
  top: 0;
  left: 0;
  width: 1px;
  height: 1px;
  visibility: hidden;
  pointer-events: none;
  opacity: 0;
}

.camera-canvas {
  width: 100%;
  height: 100%;
  object-fit: cover;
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

.segmentation-controls {
  position: absolute;
  bottom: 12px;
  right: 12px;
  z-index: 10;
  display: flex;
  gap: 6px;
  align-items: center;
}
</style>
