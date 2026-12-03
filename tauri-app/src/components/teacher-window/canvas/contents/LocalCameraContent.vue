<template>
  <div class="local-camera-content">
    <!-- 原始视频画面（隐藏） -->
    <video
      v-if="canShowVideo && !error"
      :ref="bindVideoEl"
      class="camera-video"
      autoplay
      playsinline
      muted
      :class="{ 'hidden': enableSegmentation }"
    />

    <!-- 抠像后画面（Canvas） -->
    <canvas
      v-if="canShowVideo && !error && enableSegmentation"
      ref="segmentCanvas"
      class="camera-canvas"
      :class="{ 'target-picking': targetPicking }"
      @click="onCanvasClick"
    />

    <!-- 🎯 目标人锁定交互入口（AI 抠像重识别） -->
    <div
      v-if="enableSegmentation && segmentationMode === 'ai'"
      class="target-lock-bar"
      @mousedown.stop
      @mouseup.stop
      @click.stop
    >
      <span
        v-if="!targetLocked"
        class="mode-badge target-lock"
        @click="startTargetPick"
      >
        {{ targetPicking ? '点击画面人物' : '🎯 锁定目标' }}
      </span>
      <span
        v-else
        class="mode-badge target-locked"
        @click="unlockTarget"
      >
        {{ targetLost ? `⚠目标丢失 ${(targetConfidence*100).toFixed(0)}%` : '✅已锁定 (解除)' }}
      </span>
    </div>

    <!-- 加载状态（覆盖层，不销毁 video 元素） -->
    <div
      v-if="isLoading"
      class="state-container loading loading-overlay"
    >
      <el-icon
        class="is-loading"
        :size="48"
      >
        <Loading />
      </el-icon>
      <p>{{ loadingText }}</p>
    </div>

    <!-- 错误状态 -->
    <div
      v-if="error && !canShowVideo"
      class="state-container error"
    >
      <el-icon :size="48">
        <Warning />
      </el-icon>
      <p>{{ error }}</p>
      <el-button
        size="small"
        @click="startCamera"
      >
        重新启动
      </el-button>
    </div>

    <!-- 空状态 -->
    <div
      v-if="!canShowVideo && !error && !isLoading"
      class="state-container empty"
    >
      <el-icon :size="48">
        <Camera />
      </el-icon>
      <p>本地摄像头</p>
      <small>请选择摄像头设备</small>
    </div>
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onUnmounted, computed, nextTick } from 'vue';
import { Camera, Loading, Warning, MagicStick, VideoCamera, VideoPause, Aim, Lock, Unlock } from '@element-plus/icons-vue';
import { useSourceStore } from '@/stores/sourceStore';
import {
  isSharedStreamUsable as isUsableStream,
  acquireSharedCameraStream as acquireGlobalSharedStream,
  releaseSharedCameraStream as releaseGlobalSharedStream,
  cloneMediaStream,
  buildLocalCameraVideoConstraints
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
// ===== 多维度目标人锁定状态（AI 抠像重识别）=====
const targetLocked = ref(false);
const targetLocking = ref(false);
const targetLost = ref(false);
const targetConfidence = ref(0);
const targetPicking = ref(false);
const targetError = ref('');

const sourceId = computed(() => {
  return props.source.properties?.sourceId ||
    props.source.originalStreamId ||
    props.source.streamId ||
    props.source.id;
});

const originalSource = computed(() => {
  if (!sourceId.value) {return null;}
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
  // 不强制宽高比，交给设备返回真实原生分辨率
  return buildLocalCameraVideoConstraints(
    deviceId.value ? { deviceId: deviceId.value } : {}
  );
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
  if (!activeSharedKey.value) {return;}
  releaseGlobalSharedStream(activeSharedKey.value);
  activeSharedKey.value = '';
};

const bindVideoEl = (el) => {
  videoEl.value = el;
  if (el && stream.value && el.srcObject !== stream.value) {
    el.srcObject = stream.value;
    el.play().catch(() => {});
  }
};

const stopCamera = () => {
  // 不直接 stop track：
  // stream.value 可能是共享流的 clone，也可能是共享流本身（clone 失败时降级）
  // 无论哪种情况，都不应在组件卸载时 stop track：
  // - 共享流由 releaseSharedCameraStream 引用计数管理
  // - sourceStore 中的原始流由 sourceStore 管理生命周期
  // - clone 的 track 在 srcObject 断开后不再渲染，由 GC 回收
  stream.value = null;
  if (videoEl.value) {
    videoEl.value.srcObject = null;
  }
  releaseSharedCameraStream();
};

const startCamera = async () => {
  console.log('[LocalCameraContent] startCamera 开始:', {
    deviceId: deviceId.value,
    hasSourceStream: !!sourceStream.value,
    sourceStreamUsable: sourceStream.value ? isUsableStream(sourceStream.value) : false,
    canShowVideo: canShowVideo.value,
    videoElExists: !!videoEl.value
  });

  if (!deviceId.value && !sourceStream.value) {
    console.warn('[LocalCameraContent] 无 deviceId 和 sourceStream，放弃启动');
    return;
  }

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

    // 🎯 关键修复：只在需要换流时才断开旧流，避免频繁 stopCamera 导致共享流被错误释放
    if (needNewStream || !stream.value || stream.value !== inputStream) {
      // 先断开旧流引用（不 stop track，因为 stream.value 可能是共享流或其 clone）
      // 共享流由 releaseSharedCameraStream 管理引用计数
      if (stream.value && stream.value !== inputStream) {
        stream.value = null;
      }
      if (videoEl.value && videoEl.value.srcObject !== inputStream) {
        videoEl.value.srcObject = null;
      }
    }

    const nextStream = cloneMediaStream(inputStream) || inputStream;
    stream.value = nextStream;

    console.log('[LocalCameraContent] 流获取成功:', {
      nextStreamId: nextStream?.id,
      tracks: nextStream?.getVideoTracks()?.length || 0,
      videoElExists: !!videoEl.value
    });

    if (videoEl.value) {
      videoEl.value.srcObject = nextStream;
      console.log('[LocalCameraContent] 已设置 srcObject');
    } else {
      console.warn('[LocalCameraContent] videoEl 为 null，无法设置 srcObject');
    }

    await nextTick();

    if (videoEl.value) {
      await videoEl.value.play().catch(() => {});
      console.log('[LocalCameraContent] play() 已调用');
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

// ===== 多维度目标人锁定 / 重识别（AI 抠像）=====
const startTargetPick = async () => {
  targetError.value = '';
  if (!segmentationController) {
    targetError.value = 'AI 抠像未启用';
    return;
  }
  targetPicking.value = true;
  targetLocking.value = false;
  // 开启目标跟踪模式（只输出目标人物）
  if (segmentationController.setTrackTarget) {
    segmentationController.setTrackTarget(true);
  }
  console.log('[LocalCameraContent] 进入目标选择模式，请点击画面中的人物');
};

const cancelTargetPick = () => {
  targetPicking.value = false;
};

const onCanvasClick = async (event) => {
  if (!targetPicking.value || !segmentCanvas.value) {return;}
  const canvas = segmentCanvas.value;
  const rect = canvas.getBoundingClientRect();
  // 将 DOM 坐标映射到原始帧像素坐标（canvas 为 object-fit: contain，需扣除黑边偏移）
  const frameWidth = canvas.width;
  const frameHeight = canvas.height;
  if (!frameWidth || !frameHeight) {return;}
  const scale = Math.min(rect.width / frameWidth, rect.height / frameHeight);
  const displayWidth = frameWidth * scale;
  const displayHeight = frameHeight * scale;
  const offsetX = (rect.width - displayWidth) / 2;
  const offsetY = (rect.height - displayHeight) / 2;
  const localX = event.clientX - rect.left - offsetX;
  const localY = event.clientY - rect.top - offsetY;
  if (localX < 0 || localY < 0 || localX > displayWidth || localY > displayHeight) {return;}
  const x = localX / scale;
  const y = localY / scale;

  targetPicking.value = false;
  targetLocking.value = true;
  try {
    const result = await segmentationController.lockTarget(x, y);
    if (result && result.success) {
      targetLocked.value = true;
      targetLost.value = false;
      targetConfidence.value = 1.0;
      targetError.value = '';
      console.log('[LocalCameraContent] 目标已锁定:', result.bbox);
    } else {
      targetError.value = result?.message || '锁定目标失败';
      console.error('[LocalCameraContent] 锁定目标失败:', result);
    }
  } catch (err) {
    targetError.value = typeof err === 'string' ? err : (err?.message || String(err));
    console.error('[LocalCameraContent] 锁定目标异常:', err);
  } finally {
    targetLocking.value = false;
  }
};

const unlockTarget = async () => {
  if (!segmentationController) {return;}
  try {
    const result = await segmentationController.unlockTarget();
    targetLocked.value = false;
    targetLost.value = false;
    targetConfidence.value = 0;
    if (segmentationController.setTrackTarget) {
      segmentationController.setTrackTarget(false);
    }
    if (result && !result.success) {
      targetError.value = result.message || '';
    }
  } catch (err) {
    console.error('[LocalCameraContent] 解除目标失败:', err);
  }
};

// 轮询目标跟踪状态（更新置信度 / 丢失指示）
let targetStatusTimer = null;
const pollTargetStatus = () => {
  if (targetStatusTimer) {clearInterval(targetStatusTimer);}
  targetStatusTimer = setInterval(async () => {
    if (!targetLocked.value || !segmentationController?.getTrackStatus) {return;}
    try {
      const s = await segmentationController.getTrackStatus();
      if (s) {
        targetLost.value = !!s.lost;
        if (s.confidence !== undefined) {targetConfidence.value = s.confidence;}
        if (!s.locked) {
          targetLocked.value = false;
          targetLost.value = false;
        }
      }
    } catch (e) {
      // 忽略轮询错误
    }
  }, 800);
};

const stopTargetStatusPoll = () => {
  if (targetStatusTimer) {
    clearInterval(targetStatusTimer);
    targetStatusTimer = null;
  }
};

const toggleSegmentation = async (mode = 'ai', options = {}) => {
  if (segmentLoading.value) {return;}

  if (enableSegmentation.value) {
    if (segmentationController) {
      segmentationController.stop();
      segmentationController = null;
    }
    stopTargetStatusPoll();
    targetLocked.value = false;
    targetLost.value = false;
    targetConfidence.value = 0;
    targetPicking.value = false;
    targetLocking.value = false;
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
        // 注意：不能用 willReadFrequently，否则 canvas 不合成到 DOM 层（WebView2 bug）
        const drawCtx = templateCanvas.getContext('2d');

        // 诊断计数器：前10帧检查 srcCanvas 的 alpha 通道是否有透明像素
        let frameDiagCount = 0;
        const frameDiagMax = 10;

        const drawFrame = () => {
          if (!enableSegmentation.value || !segmentationController) {return;}
          if (srcCanvas.width > 0 && srcCanvas.height > 0) {
            if (templateCanvas.width !== srcCanvas.width) {templateCanvas.width = srcCanvas.width;}
            if (templateCanvas.height !== srcCanvas.height) {templateCanvas.height = srcCanvas.height;}
            // 先清除 templateCanvas，避免旧内容残留（与主 canvas 同样的问题）
            drawCtx.clearRect(0, 0, templateCanvas.width, templateCanvas.height);
            drawCtx.drawImage(srcCanvas, 0, 0);

            // 前10帧诊断：检查 srcCanvas 的 alpha 值，确认合成代码是否真的写出了透明背景
            if (frameDiagCount < frameDiagMax) {
              try {
                const diagW = Math.min(templateCanvas.width, 640);
                const diagH = Math.min(templateCanvas.height, 360);
                const diagCtx = templateCanvas.getContext('2d', { willReadFrequently: true });
                const diag = diagCtx.getImageData(0, 0, diagW, diagH);
                let alphaSum = 0, alphaNon0Count = 0, alpha0Count = 0;
                const step = Math.max(1, Math.floor((diagW * diagH) / 1024));
                for (let i = 3; i < diag.data.length; i += 4 * step) {
                  const a = diag.data[i];
                  alphaSum += a;
                  if (a > 0) {alphaNon0Count++;}
                  else {alpha0Count++;}
                }
                const sampled = Math.ceil((diagW * diagH) / step);
                const avgAlpha = alphaSum / sampled;
                const transparentRatio = alpha0Count / sampled;
                const verdict =
                  avgAlpha < 10 ? '❌ alpha全0=画布全透明' :
                  transparentRatio < 0.05 ? '❌ 透明像素<5%=背景没去掉' :
                  transparentRatio > 0.7 ? '✅ 透明像素>70%=背景已去掉' :
                  `✅ 透明像素${(transparentRatio*100).toFixed(0)}%=正常`;
                if (frameDiagCount === 0 || frameDiagCount === frameDiagMax - 1) {
                  console.log(
                    `[Diag:DrawFrame] #${frameDiagCount} | ` +
                    `avgAlpha=${avgAlpha.toFixed(1)} | ` +
                    `透明占比=${(transparentRatio*100).toFixed(1)}% → ${verdict}`
                  );
                }
              } catch (e) { /* ignore */ }
              frameDiagCount++;
            }
          }
          requestAnimationFrame(drawFrame);
        };
        requestAnimationFrame(drawFrame);
      } else {
        console.warn('[LocalCameraContent] segmentCanvas 未就绪，画布无法显示');
      }

      console.log(`[LocalCameraContent] ${mode === 'ai' ? 'AI' : '绿幕'}抠像功能已启用${virtualBackground.value ? ' (含虚拟背景)' : ''}`);

      // 启动目标跟踪状态轮询（仅 AI 模式）
      if (mode === 'ai') {
        pollTargetStatus();
      }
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
  if (bgType === 'none') {return null;}

  switch (bgType) {
    case 'image':
      return options.background_image ? { type: 'image', src: options.background_image } : null;
    case 'video':
      return options.background_video ? { type: 'video', src: options.background_video, loop: options.background_loop !== false } : null;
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
  if (!videoComposer) {return;}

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

// 监听 AI 抠像切换事件（来自 ChromakeyDialog / VirtualBackgroundDialog）
watch(() => sourceStore.aiKeyingToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return}
  console.log('[LocalCameraContent] 收到 AI 抠像切换事件:', newEvent)
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'ai')) {
    toggleSegmentation('ai', {
      fps: newEvent.fps,
      background_type: newEvent.background_type,
      background_image: newEvent.background_image,
      background_video: newEvent.background_video,
      background_loop: newEvent.background_loop,
      blur_intensity: newEvent.blur_intensity,
      background_color: newEvent.background_color,
    })
  } else if (!newEvent.enabled && segmentationMode.value === 'ai') {
    toggleSegmentation()
  }
}, { deep: true })

// 监听虚拟背景动态切换事件（抠像已开启时切换背景类型）
watch(() => sourceStore.virtualBackgroundEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return}
  console.log('[LocalCameraContent] 收到虚拟背景切换事件:', newEvent)
  const bgConfig = buildBackgroundConfig(newEvent)
  if (bgConfig && enableSegmentation.value) {
    switchBackground(bgConfig)
  } else if (!bgConfig && enableSegmentation.value) {
    clearBackground()
  }
}, { deep: true })

// 监听绿幕抠像切换事件（来自 ChromakeyDialog）
watch(() => sourceStore.chromakeyToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return}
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

// 监听右键菜单触发的抠像切换
watch(() => sourceStore.segmentationToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return}
  const sourceIdValue = sourceId.value
  if (newEvent.sourceId !== sourceIdValue && newEvent.sourceId !== props.source.id) {return}
  console.log('[LocalCameraContent] 收到右键菜单抠像切换事件:', newEvent)
  toggleSegmentation()
})

// 同步抠像状态到 sourceStore
watch(enableSegmentation, (enabled) => {
  sourceStore.setSegmentationEnabled(props.source.id, enabled)
})

onMounted(() => {
  startCamera();
});

onUnmounted(() => {
  stopTargetStatusPoll();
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
  object-fit: contain;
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
  object-fit: contain;
}

/* 目标人锁定选择模式：准星光标 + 高亮边框 */
.camera-canvas.target-picking {
  cursor: crosshair;
  outline: 2px solid #ffd04b;
  outline-offset: -2px;
}

/* 🎯 目标人锁定交互入口（AI 抠像重识别） */
.target-lock-bar {
  position: absolute;
  top: 10px;
  right: 10px;
  z-index: 7;
  display: flex;
  align-items: center;
  gap: 6px;
}

.mode-badge.target-lock {
  background: rgba(64, 158, 255, 0.9);
  color: #fff;
  padding: 4px 12px;
  border-radius: 12px;
  font-size: 12px;
  cursor: pointer;
  user-select: none;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35);
  transition: background 0.2s;
}

.mode-badge.target-lock:hover {
  background: rgba(64, 158, 255, 1);
}

.mode-badge.target-locked {
  background: rgba(103, 194, 58, 0.9);
  color: #fff;
  padding: 4px 12px;
  border-radius: 12px;
  font-size: 12px;
  cursor: pointer;
  user-select: none;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35);
  transition: background 0.2s;
}

.mode-badge.target-locked:hover {
  background: rgba(103, 194, 58, 1);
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

.loading-overlay {
  position: absolute;
  inset: 0;
  z-index: 5;
  background: rgba(0, 0, 0, 0.6);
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
