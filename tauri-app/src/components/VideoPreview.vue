<template>
  <div
    class="video-preview"
    @drop.prevent="onContainerDrop"
    @dragover.prevent="onContainerDragOver"
    @dragenter.prevent="onContainerDragEnter"
  >
    <!-- 视频预览区域 -->
    <PtzVideoControl
      :device-id="ptzDeviceId"
      :ptz-enabled="isPtzEnabled"


      :min-zoom="1"
      :max-zoom="10"
      @error="handlePtzError"
      @status-update="handlePtzStatusUpdate"
    >
      <div
        class="video-container"
        @dblclick="onCanvasDoubleClick"
      >
        <!-- 🎯 ZLMediaKit 流媒体播放 -->
        <video
          v-if="!useNativeVideo"
          ref="videoRef"
          class="video-element"
          autoplay
          playsinline
          muted
          :style="{ filter: sourceFilterCSS }"
          :class="{ 'segmentation-hidden': enableSegmentation }"
          @loadedmetadata="onVideoLoadedMetadata"
          @play="onVideoPlay"
        />

        <!-- 🎯 本地视频/摄像头（原生 video 标签） -->
        <video
          v-else
          ref="videoRef"
          class="video-element"
          autoplay
          playsinline
          muted
          :style="{ filter: sourceFilterCSS }"
          @loadedmetadata="onVideoLoadedMetadata"
          @play="onVideoPlay"
          :class="{ 'segmentation-hidden': enableSegmentation }"
          @pause="onVideoPause"
          @error="onVideoError"
          @canplay="onVideoCanPlay"
          @waiting="onVideoWaiting"
          @stalled="onVideoStalled"
          @ended="onVideoEnded"
        />

        <!-- 🎬 蓝绿背景抠像（滤镜 → 背景抠像）：与视频元素严格对齐，结果带透明通道 -->
        <ChromaKeyLayer
          v-if="chromaKeyEnabled"
          :source="videoSource"
          :filter-css="sourceFilterCSS"
        />

        <!-- 🎯 AI 抠像画布（覆盖在视频之上） -->
        <canvas
          v-if="enableSegmentation"
          ref="segmentCanvasRef"
          class="video-element segmentation-canvas"
          :class="{ 'target-picking': targetPicking }"
          @click="onCanvasClick"
        />

        <!-- 🎯 目标人锁定交互入口（AI 抠像重识别） -->
        <div
          v-if="enableSegmentation && segmentationMode === 'ai' && isCameraType"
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
            {{ targetLost ? `⚠目标丢失 ${(targetConfidence*100).toFixed(0)}%` : `✅已锁定 (解除)` }}
          </span>
        </div>

        <!-- 🎯 思维导图渲染（mindmap 源直接在格子内显示，双击打开编辑弹窗） -->
        <div
          v-if="videoSource && videoSource.type === 'mindmap'"
          class="mindmap-preview-wrapper"
          style="position: absolute; inset: 0; z-index: 6; background: #f7f8fa"
          @dblclick.stop="onMindmapDblClick"
        >
          <MindmapContent
            :source="videoSource"
            @upload-mindmap="() => {}"
            @request-edit="onMindmapDblClick"
          />
        </div>

        <!-- 🎯 思维导图编辑弹窗 -->
        <el-dialog
          v-model="showMindmapEdit"
          title="思维导图编辑"
          width="90%"
          :close-on-click-modal="false"
          destroy-on-close
          append-to-body
        >
          <MindMapEditor
            v-if="showMindmapEdit"
            :initial-data="mindmapEditData"
            @save="onMindmapSave"
          />
        </el-dialog>


        <!-- 🎯 视频错误状态指示器 -->
        <div
          v-if="videoError"
          class="video-error"
        >
          <span class="error-icon">⚠️</span>
          <span class="error-text">{{ videoError }}</span>
        </div>

        <!-- 实时字幕叠加层 - 显示在视频区域内下方 -->
        <div
          v-if="showRealtimeSubtitle && (subtitleText || realtimeSubtitleText)"
          class="subtitle-overlay"
        >
          <div class="subtitle-text">
            {{ realtimeSubtitleText || subtitleText }}
          </div>
        </div>

        <!-- 🎯 流媒体状态指示器 -->
        <div
          v-if="isStreaming"
          class="streaming-indicator"
        >
          <span
            class="stream-dot"
            :class="{ 'connected': streamConnected }"
          />
          <span class="stream-text">{{ streamConnected ? '流已连接' : '连接中...' }}</span>
        </div>

        <!-- 录制指示器 -->
        <div
          v-if="isRecording"
          class="recording-indicator"
        >
          <span class="rec-dot" />
          <span class="rec-text">录制中 {{ recordingTime }}</span>
        </div>

        <!-- PTZ 控制按钮（仅网络摄像头显示） -->
        <div
          v-if="sourceType === 'networkCamera' && onvifConfig"
          class="ptz-toggle-btn"
          @mousedown.stop
          @mouseup.stop
          @click.stop="togglePtzPanel"
        >
          <span class="ptz-icon">🎥</span>
        </div>



        <!-- PTZ 控制面板 -->
        <PtzControlPanel
          v-if="showPtzPanel"
          :visible="showPtzPanel"
          :device-config="onvifConfig"
          @close="showPtzPanel = false"
        />

        <!-- 批注画布 -->
        <canvas
          v-if="annotationEnabled"
          ref="annotationCanvasRef"
          class="annotation-canvas"
          @mousedown="startAnnotation"
          @mousemove="drawAnnotation"
          @mouseup="stopAnnotation"
          @mouseleave="stopAnnotation"
        />
      </div>
    </PtzVideoControl>

    <!-- 控制栏 -->
    <div
      v-if="showControls"
      class="control-bar"
    >
      <!-- 🎯 流媒体信息 -->
      <div
        v-if="isStreaming"
        class="stream-info"
      >
        <el-tag
          size="small"
          type="success"
        >
          ZLMediaKit
        </el-tag>
        <el-tag
          v-if="streamType"
          size="small"
          type="info"
        >
          {{ streamType }}
        </el-tag>
      </div>

      <!-- 视频播放控制 -->
      <div
        v-if="videoRef && !isStreaming"
        class="playback-controls"
      >
        <!-- 播放/暂停按钮 -->
        <el-button
          :icon="isPaused ? 'VideoPlay' : 'VideoPause'"
          circle
          size="small"
          @click="togglePlayPause"
        />

        <!-- 时间显示 -->
        <span class="time-display">
          {{ formatTime(videoRef.currentTime) }} / {{ formatTime(videoRef.duration) }}
        </span>

        <!-- 进度条 -->
        <el-slider
          v-model="progress"
          :max="100"
          class="progress-slider"
          :show-tooltip="false"
          @change="onProgressChange"
          @input="onProgressInput"
        />

        <!-- 播放速度 -->
        <el-select
          v-model="playbackRate"
          size="small"
          style="width: 80px"
          @change="changePlaybackRate"
        >
          <el-option
            label="0.5x"
            :value="0.5"
          />
          <el-option
            label="1.0x"
            :value="1.0"
          />
          <el-option
            label="1.5x"
            :value="1.5"
          />
          <el-option
            label="2.0x"
            :value="2.0"
          />
        </el-select>
      </div>

      <!-- 录制控制 - 预览区域统一录制已移至 SourcePreviewBar -->
      <div class="record-controls">
        <!-- 实时字幕控制 -->
        <el-button
          :type="isRecognizing ? 'warning' : 'success'"
          @click="toggleRealtimeSubtitle"
        >
          {{ isRecognizing ? '停止字幕' : '实时字幕' }}
        </el-button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, nextTick, watch, readonly } from 'vue';
import { ElMessage } from 'element-plus';
import PtzControlPanel from './PtzControlPanel.vue';
import PtzVideoControl from './PtzVideoControl.vue';
import MindmapContent from './teacher-window/canvas/contents/MindmapContent.vue';
import MindMapEditor from './teacher-window/canvas/contents/MindMapEditor.vue';
// 🎬 蓝绿背景抠像（滤镜 → 背景抠像）
import ChromaKeyLayer from './teacher-window/canvas/ChromaKeyLayer.vue';
import { buildFilterCSS } from '@/constants/canvasSourceTypes';
import { usePtzStore } from '@/composables/usePtzStore';
import { useVideoSync } from '@/composables/useVideoSync';
import { useVideoSourceManager } from '@/utils/videoSource';
import { useSourceStore } from '@/stores/sourceStore';
import { useSettingsStore } from '@/stores/settings';
import { useRealtimeSubtitle } from '@/composables/useRealtimeSubtitle';
import {
  isSharedStreamUsable as isUsableStream,
  acquireSharedCameraStream,
  releaseSharedCameraStream,
  cloneMediaStream
} from '@/utils/sharedCameraStream';
import flvjs from 'flv.js';
import LowLatencyPlayer from '@/utils/low-latency-player.js';
import { createMseCastPlayer } from '@/utils/mseCastPlayer.js';
import { sanitizeSdp as sanitizeSdpUtil } from '@/utils/sdp-sanitizer';
import { validateSdp as validateSdpUtil } from '@/utils/sdp-validator';
import {
  createSegmentedStream,
  createSegmentedStreamWithBackground,
  createSegmentedStreamFromImgWithBackground,
  createChromakeyStream,
  getSegmenterStatus,
  isSegmenterAvailable,
  getSegmenter,
  segmentPerson
} from '@/utils/backgroundSegmentation';

// 🎯 初始化视频源管理器
const videoSourceManager = useVideoSourceManager();
const sourceStore = useSourceStore();
const settingsStore = useSettingsStore();

// 🎯 ONVIF 设备配置缓存 — 用于设备配置持久化
const deviceConfigCache = new Map();
const getCachedDeviceConfig = (key) => deviceConfigCache.get(key) || null;
const setCachedDeviceConfig = (key, config) => { deviceConfigCache.set(key, config); };
const saveDeviceConfigCache = () => {
  try {
    const cacheObj = Object.fromEntries(deviceConfigCache.entries());
    localStorage.setItem('deviceConfigCache', JSON.stringify(cacheObj));
  } catch (e) {
    console.error('[VideoPreview] 设备配置缓存保存失败:', e);
  }
};
const registerCameraToDeviceManager = async (config) => {
  console.log('[VideoPreview] 注册摄像机到设备管理器:', config?.ip);
  if (config?.ip) {
    setCachedDeviceConfig(config.ip, config);
    saveDeviceConfigCache();
  }
};
const tryGenericRtspTemplates = async (ip, sourceData) => {
  // 通用 RTSP URL 模板探测
  const templates = [
    `rtsp://${ip}:554/stream1`,
    `rtsp://${ip}:554/live/ch0`,
    `rtsp://${ip}:554/h264/ch1/main/av_stream`,
    `rtsp://${ip}:8554/live`,
    `rtsp://${ip}/live/0/H.264`
  ];

  for (const url of templates) {
    try {
      console.log('[VideoPreview] 尝试 RTSP 模板:', url);
      const fullUrl = sourceData?.username
        ? `rtsp://${sourceData.username}:${sourceData.password || ''}@${url.replace('rtsp://', '')}`
        : url;
      return { url: fullUrl, template: url };
    } catch (e) {
      continue;
    }
  }
  console.warn('[VideoPreview] 通用 RTSP 模板探测未找到可用地址');
  return null;
};

const props = defineProps({
  index: {
    type: Number,
    required: true
  },
  initialSource: {
    type: String,
    default: 'usb'
  },
  showControls: {
    type: Boolean,
    default: true
  },
  sourceId: {
    type: String,
    default: ''
  },
  videoSource: {
    type: Object,
    default: null
  },
  autoStart: {
    type: Boolean,
    default: true
  },
  subtitleText: {
    type: String,
    default: ''
  },
  annotationEnabled: {
    type: Boolean,
    default: false
  },
  annotationColor: {
    type: String,
    default: '#FF0000'
  },
  annotationBrushSize: {
    type: Number,
    default: 5
  },
  annotationBrushType: {
    type: String,
    default: 'pen'
  },
  onvifConfig: {
    type: Object,
    default: null
  },
  showRealtimeSubtitle: {
    type: Boolean,
    default: false
  }
});

// ============================================
// 🎬 滤镜与蓝绿背景抠像
// ============================================
// 网格信号源的滤镜配置存放在 source.filters 上（与自由布局画布同一套字段）
const chromaKeyEnabled = computed(() => !!props.videoSource?.filters?.chromaKey?.enabled);
// CSS 滤镜（亮度/对比度等）：全默认值时返回 'none'，不影响既有渲染
const sourceFilterCSS = computed(() => buildFilterCSS(props.videoSource?.filters));

// 思维导图编辑弹窗
const showMindmapEdit = ref(false);
const mindmapEditData = ref(null);
function onMindmapDblClick() {
  if (!props.videoSource || props.videoSource.type !== 'mindmap') {return;}
  let data = null;
  try { data = props.videoSource.content ? JSON.parse(props.videoSource.content) : null; } catch (e) { console.warn('[VideoPreview] 解析思维导图数据失败', e); }
  mindmapEditData.value = data;
  showMindmapEdit.value = true;
}
function onMindmapSave(data) {
  if (props.videoSource) {
    sourceStore.updateSource(props.sourceId, { content: JSON.stringify(data) });
    ElMessage.success('思维导图已保存');
  }
  showMindmapEdit.value = false;
}

// 组件销毁状态
const isComponentDestroyed = ref(false);
// 🎯 调用代数计数器：每次 startNetworkCamera 调用递增，用于检测过期的异步调用
let cameraGenerationId = 0;

// 🎯 全局 PTZ store（与 PtzControlPanel 共享设备状态）
const ptzStore = usePtzStore();

// PTZ 控制相关计算属性
const ptzDeviceId = computed(() => {
  // 🎯 优先使用源对象本身记录的 PTZ 设备 ID（如果已经注册过，直接复用稳定的 onvif_* ID）
  const sourcePtzDeviceId = props.videoSource?.ptzDeviceId || props.videoSource?.properties?.ptzDeviceId || props.videoSource?.deviceId;
  if (sourcePtzDeviceId) {
    console.log('[VideoPreview] 使用源对象 PTZ 设备ID:', sourcePtzDeviceId, 'sourceId=', props.videoSource?.id);
    return sourcePtzDeviceId;
  }

  // 🎯 然后再看当前源对应的 PTZ 映射（避免不同 source 共享一个全局活动设备导致命令错发到另一台摄像头）
  if (props.videoSource?.id) {
    const mappedId = ptzStore.getOnvifId(props.videoSource.id);
    if (mappedId) {
      console.log('[VideoPreview] 从映射获取设备ID:', mappedId);
      return mappedId;
    }
  }

  // 兜底：使用全局 store 中的活动设备（由 PtzControlPanel 选择）
  if (ptzStore.activeDeviceId.value) {
    return ptzStore.activeDeviceId.value;
  }

  if (props.onvifConfig?.deviceId) {
    return props.onvifConfig.deviceId;
  }
  if (props.videoSource?.type === 'networkCamera') {
    const sourceAddr = props.videoSource.address || '';
    const rtspUrl = props.videoSource.rtspUrl || props.videoSource.streamUrl || '';

    // 改进的 IP 提取函数，支持带认证信息的 URL
    const extractIp = (url) => {
      if (!url) {return null;}

      // 先移除认证信息部分（如 admin:password@）
      const cleanUrl = url.replace(/\/\/[^@]+@/, '//');

      // 优先匹配标准 IP 格式
      const ipMatch = cleanUrl.match(/\/\/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/);
      if (ipMatch) {return ipMatch[1];}

      // 再匹配不带协议的 IP
      const genericMatch = cleanUrl.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/);
      if (genericMatch) {return genericMatch[1];}

      return null;
    };

    let ip = null;
    if (sourceAddr) {ip = extractIp(sourceAddr);}
    if (!ip && rtspUrl) {ip = extractIp(rtspUrl);}

    if (ip) {
      // 🎯 关键修复：后端注册设备使用 onvif_<ip> 作为稳定 ID，前端回退值必须一致
      return `onvif_${ip.replace(/\./g, '_')}`;
    }
  }
  return '';
});

const isPtzEnabled = computed(() => {
  const hasDeviceId = !!ptzDeviceId.value;
  const isNetworkCamera = props.videoSource?.type === 'networkCamera';
  const hasOnvif = !!props.onvifConfig;
  return hasDeviceId && (isNetworkCamera || hasOnvif);
});

const emit = defineEmits([
  'sourceChanged',
  'recordingChanged',
  'canvasDoubleClick',
  'videoDrop',
  'videoDragOver',
  'videoPlay'  // 添加视频播放事件
]);

// 拖曳事件处理 - 容器层级
const onContainerDrop = (event) => {
  console.log('[VideoPreview] 容器 drop 事件触发');
  emit('videoDrop', event);
};

const onContainerDragOver = (event) => {
  event.preventDefault();
  console.log('[VideoPreview] 容器 dragover 事件触发');
  emit('videoDragOver', event);
};

const onContainerDragEnter = (event) => {
  event.preventDefault();
  console.log('[VideoPreview] 容器 dragenter 事件触发');
  emit('videoDragOver', event);
};

// 视频播放事件 - 触发音频互斥
const onVideoPlay = () => {
  console.log(`[VideoPreview] 视频播放事件: index=${props.index}, sourceId=${props.sourceId}`);
  isPaused.value = false;
  emit('videoPlay', {
    index: props.index,
    sourceId: props.sourceId
  });

  // 注意：不再自动互斥，由 SourceManager 的音频选择器控制
  // 支持多个视频同时发声（虽然实际应用中不会全选）
};

// 视频暂停事件
const onVideoPause = () => {
  console.log(`[VideoPreview] 视频暂停事件: index=${props.index}, sourceId=${props.sourceId}`);
  isPaused.value = true;
};

// 视频同步
const { registerMasterVideo, registerSlaveVideo, unregisterSlaveVideo, clearMasterVideo } = useVideoSync();

// 实时字幕
const { subtitleText: realtimeSubtitleText, isRecognizing, startRealtimeSubtitle, stopRealtimeSubtitle } = useRealtimeSubtitle();

const toggleRealtimeSubtitle = async () => {
  if (isRecognizing.value) {
    await stopRealtimeSubtitle();
  } else {
    await startRealtimeSubtitle();
  }
};

// 视频元素
const videoRef = ref(null);

// 跟踪是否已注册
const isRegistered = ref(false);

// 🎯 关键修复：监听 sourceId 变化，确保在 sourceId 更新后重新注册
let lastRegisteredSourceId = '';

watch(() => props.sourceId, (newSourceId, oldSourceId) => {
  console.log(`[VideoPreview.watch] sourceId 变化:`, {
    index: props.index,
    oldSourceId,
    newSourceId,
    hasVideo: !!videoRef.value,
    hasVideoSource: videoRef.value?.src || !!videoRef.value?.srcObject
  });

  // 如果 sourceId 从空变为有效，且视频已加载但未注册，则重新注册
  if (newSourceId && !lastRegisteredSourceId && videoRef.value) {
    // flv.js 通过 SourceBuffer 推送数据，不设置 src/srcObject，
    // _flvPlayer 存在即为有效流，不可因为 src 为空而跳过注册。
    const hasFlvPlayer = videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function';
    const hasVideoSource = videoRef.value.src || videoRef.value.srcObject || hasFlvPlayer;
    if (hasVideoSource && !isRegistered.value) {
      console.log(`[VideoPreview.watch] sourceId 已设置，触发重新注册`);
      registerVideoToSyncSystem();
    }
  }

  // 如果 sourceId 变化，重置注册状态
  if (oldSourceId && newSourceId && oldSourceId !== newSourceId) {
    console.log(`[VideoPreview.watch] sourceId 变化，重置注册状态`);
    isRegistered.value = false;
    lastRegisteredSourceId = '';

    // ⚠️ 延迟注册：给 flvPlayer 挂载留出时间（200ms）。
    // flvPlayer 加载后（主路径 ~1100 行或 _flvPlayer watcher）会完成注册。
    setTimeout(() => {
      if (!isRegistered.value && props.sourceId && videoRef.value) {
        const hasFlvPlayer = videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function';
        if (hasFlvPlayer || videoRef.value.src || videoRef.value.srcObject) {
          console.log(`[VideoPreview.watch] sourceId 切换后延迟注册: ${props.sourceId}`);
          registerVideoToSyncSystem();
        } else {
          console.warn(`[VideoPreview.watch] sourceId 切换 200ms 后仍无源，放弃延迟注册: ${props.sourceId}`);
        }
      }
    }, 200);
  }
});

// ======================================================
// 🎯 _flvPlayer 赋值后补注册（时序兜底 - 独立 watcher）
// ======================================================
// 画布 VideoPreview 挂载时，sourceId watcher 先触发，
// 此时 flv.js 刚 attachMediaElement，_flvPlayer 尚未来得及写入。
// 此 watcher 在 _flvPlayer 同步赋值后立即触发，消除时序差。
let _flvPlayerWatcherTriggered = false;
watch(
  () => videoRef.value?._flvPlayer,
  (newPlayer, oldPlayer) => {
    if (!newPlayer || !props.sourceId) {return;}
    if (isRegistered.value) {return;}
    if (_flvPlayerWatcherTriggered) {return;}
    _flvPlayerWatcherTriggered = true;
    console.log(`[VideoPreview.watch] _flvPlayer 已赋值（时序兜底），触发注册: ${props.sourceId}`);
    nextTick(() => registerVideoToSyncSystem());
  }
);

// 🎯 手动注册视频到同步系统
// 用于在设置视频源后确保注册到 SyncStateReplicator
const registerVideoToSyncSystem = () => {
  // 简化检查：确保有视频元素、源ID，且未注册
  if (!videoRef.value || !props.sourceId || isRegistered.value) {
    console.log(`[VideoPreview.registerVideoToSyncSystem] 跳过注册`);
    return;
  }

  // 检查是否有有效的视频源（含 FLV 播放器实例）
  const hasVideoSource =
    videoRef.value.src ||
    videoRef.value.srcObject ||
    (videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function');

  if (!hasVideoSource) {
    console.log(`[VideoPreview.registerVideoToSyncSystem] 视频元素无有效源，跳过注册: ${props.sourceId}`);
    return;
  }

  console.log(`[VideoPreview.registerVideoToSyncSystem] 注册视频: ${props.sourceId}, index: ${props.index}`);

  // 根据索引决定是主控还是从属
  if (props.index === 0) {
    registerMasterVideo(videoRef.value, props.videoSource || props.sourceId);
  } else {
    registerSlaveVideo(videoRef.value, props.index, props.videoSource || props.sourceId);
  }

  isRegistered.value = true;
  lastRegisteredSourceId = props.sourceId;
};

// 视频元数据加载完成
const onVideoLoadedMetadata = () => {
  videoLoading.value = false;
  videoError.value = null;

  if (!videoRef.value || !props.sourceId || isRegistered.value) {return;}

  // 🎯 关键修复：只有当 video 元素真正有视频源时才注册
  // 避免空 video 元素误注册到同步系统
  // flv.js：通过播放器实例检测有效流（其 src/srcObject 始终为空）
  const hasVideoSourceFromFlv = !!videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function';
  const hasVideoSource = videoRef.value.src || videoRef.value.srcObject || hasVideoSourceFromFlv;
  if (!hasVideoSource) {
    console.log(`[VideoPreview] 视频元素无有效源，跳过注册: ${props.sourceId}`);
    return;
  }

  // 🎯 关键修复：本地视频拖拽同步 - 使用 videoState 进行初始 seek
  // 当从预览区域拖拽本地视频到画布时，SourcePreviewBar 已捕获 videoState（含 currentTime）
  // 在注册同步系统之前，先 seek 到正确位置，避免视频从头播放
  if (props.videoSource?.videoState && props.videoSource.type === 'localVideo') {
    const { currentTime, paused, playbackRate } = props.videoSource.videoState;
    if (currentTime && currentTime > 0 && videoRef.value.readyState >= 1) {
      console.log(`[VideoPreview] 本地视频初始 seek: currentTime=${currentTime.toFixed(2)}s, paused=${paused}, playbackRate=${playbackRate}`);
      videoRef.value.currentTime = currentTime;
      if (playbackRate && playbackRate !== 1) {
        videoRef.value.playbackRate = playbackRate;
      }
      // 如果源视频已暂停，也暂停画布视频
      if (paused) {
        videoRef.value.pause();
      }
    }
  }

  console.log(`[VideoPreview.onVideoLoadedMetadata] 视频元数据加载完成，准备注册: ${props.sourceId}`);

  // 🎯 关键修复：立即注册，同时优化同步机制
  // 避免延迟注册导致的同步不及时问题
  if (!videoRef.value || isRegistered.value) {return;}

  // 计算视频加载完成到注册的时间，用于延迟评估
  const loadTime = Date.now();

  if (props.index === 0) {
    registerMasterVideo(videoRef.value, props.videoSource || props.sourceId);
    console.log(`[VideoPreview] 主控视频已注册: ${props.sourceId}, 加载耗时: ${Date.now() - loadTime}ms`);
  } else {
    // 🎯 关键修复：传递完整的 videoSource 对象，而不是仅传递 sourceId
    // 这样 useVideoSync 可以检测到 isClone 和 originalStreamId 属性
    const sourceToRegister = props.videoSource || props.sourceId;
    registerSlaveVideo(videoRef.value, props.index, sourceToRegister);
    console.log(`[VideoPreview] 从属视频已注册: ${props.sourceId}, isClone: ${props.videoSource?.isClone || false}, 加载耗时: ${Date.now() - loadTime}ms`);
  }

  isRegistered.value = true;
  console.log(`[VideoPreview] ${props.index === 0 ? '主控' : '从属'} 已注册: ${props.sourceId}`);
};

// 视频可以播放
const onVideoCanPlay = () => {
  console.log(`[VideoPreview] 视频可以播放: ${props.sourceId}`);
  videoLoading.value = false;

  // 确保视频尺寸正确设置
  if (videoRef.value) {
    // 🎯 修复：确保视频元素尺寸正确
    const video = videoRef.value;
    if (video.videoWidth && video.videoHeight) {
      console.log(`[VideoPreview] 视频尺寸: ${video.videoWidth}x${video.videoHeight}`);
    }

    // 尝试播放视频
    if (!isPaused.value) {
      video.play().catch(err => {
        console.warn(`[VideoPreview] 自动播放失败: ${err.message}`);
      });
    }
  }
};

// 视频缓冲中
const onVideoWaiting = () => {
  // 🎯 MSE投屏模式下忽略 video 元素的 waiting 事件（JPEG 模式下 video 元素隐藏但事件仍会触发）
  if (_mobileCastReadyFired) {
    console.log(`[VideoPreview] MSE模式忽略 waiting 事件: ${props.sourceId}`);
    return;
  }
  console.log(`[VideoPreview] 视频缓冲中: ${props.sourceId}`);
  videoLoading.value = true;
};

// 视频流停滞
const onVideoStalled = () => {
  // 🎯 MSE投屏模式下忽略 video 元素的 stalled 事件
  if (_mobileCastReadyFired) {
    console.log(`[VideoPreview] MSE模式忽略 stalled 事件: ${props.sourceId}`);
    return;
  }
  console.warn(`[VideoPreview] 视频流停滞: ${props.sourceId}`);
  videoLoading.value = true;
};

// 视频播放结束
const onVideoEnded = () => {
  console.log(`[VideoPreview] 视频播放结束: ${props.sourceId}`);
  isPaused.value = true;
};

// 🎯 视频错误处理
const onVideoError = (event) => {
  console.error('[VideoPreview] 视频加载错误:', event);
  videoLoading.value = false;

  // 🎯 关键修复：立即停止 FLV 播放器，防止继续向错误状态的视频元素写入数据
  if (videoRef.value && videoRef.value._flvPlayer) {
    try {
      console.log('[VideoPreview] 视频元素出错，正在停止 FLV 播放器...');
      videoRef.value._flvPlayer.stop();
      videoRef.value._flvPlayer.unload();
    } catch (e) {
      console.warn('[VideoPreview] 停止 FLV 播放器时出错:', e);
    }
  }

  // 获取错误信息
  const error = videoRef.value?.error;
  let errorMessage = '视频加载失败';

  if (error) {
    switch (error.code) {
      case error.MEDIA_ERR_ABORTED:
        errorMessage = '视频加载被中止';
        break;
      case error.MEDIA_ERR_NETWORK:
        errorMessage = '网络错误导致视频下载失败';
        break;
      case error.MEDIA_ERR_DECODE:
        errorMessage = '视频解码错误';
        break;
      case error.MEDIA_ERR_SRC_NOT_SUPPORTED:
        errorMessage = '不支持的视频格式';
        break;
      default:
        errorMessage = `视频加载错误 (code: ${error.code})`;
    }
  }

  videoError.value = errorMessage;
  ElMessage.error(errorMessage);
};

// 批注画布
const annotationCanvasRef = ref(null);
let annotationCtx = null;
let isAnnotationDrawing = false;
let lastAnnotationPos = null;

// 🎯 ZLMediaKit 流媒体状态
const isStreaming = ref(false);        // 是否正在播放流媒体
const streamConnected = ref(false);    // 流连接状态
const streamType = ref('');            // 流类型（FLV/WebRTC）
const useNativeVideo = ref(true);      // 是否使用原生 video 标签
let flvPlayer = null;                  // FLV.js 播放器实例
let currentStreamUrl = null;           // 当前流 URL

// 🎯 chase-to-live 追帧和卡顿检测定时器（模块级别，方便全局清理）
let chaseToLiveTimer = null;
let stallDetectionTimer = null;
let lastStallCurrentTime = -1;
let stallCount = 0;

const stopChaseToLive = () => {
  if (chaseToLiveTimer) {
    clearInterval(chaseToLiveTimer);
    chaseToLiveTimer = null;
  }
  if (stallDetectionTimer) {
    clearInterval(stallDetectionTimer);
    stallDetectionTimer = null;
  }
};

const startChaseToLive = (videoEl) => {
  stopChaseToLive();

  // 🎯 追帧定时器：每秒检查并追赶直播边缘
  chaseToLiveTimer = setInterval(() => {
    try {
      if (!videoEl || videoEl.paused || videoEl.ended) {return;}
      const buffered = videoEl.buffered;
      if (buffered.length === 0) {return;}
      const bufferEnd = buffered.end(buffered.length - 1);
      const delay = bufferEnd - videoEl.currentTime;

      // 延迟超过0.3秒，直接跳到缓冲边缘前0.2秒
      if (delay > 0.3) {
        videoEl.currentTime = bufferEnd - 0.2;
      }

      // 延迟超过0.5秒，微加速播放
      if (delay > 0.5 && videoEl.playbackRate <= 1.0) {
        videoEl.playbackRate = 1.05;
      } else if (delay <= 0.2 && videoEl.playbackRate > 1.0) {
        videoEl.playbackRate = 1.0;
      }
    } catch (e) { /* 忽略DOM异常 */ }
  }, 1000);

  // 🎯 卡顿检测定时器：每2秒检查视频是否卡住
  stallDetectionTimer = setInterval(() => {
    try {
      if (!videoEl || videoEl.paused || videoEl.ended) {return;}

      const currentTime = videoEl.currentTime;
      if (currentTime === lastStallCurrentTime && videoEl.readyState >= 2) {
        stallCount++;
        console.warn(`[VideoPreview] ⚠️ 检测到视频卡顿 (${stallCount}次), currentTime: ${currentTime.toFixed(2)}`);

        if (stallCount >= 2) {
          console.log('[VideoPreview] 🔧 尝试恢复卡顿的视频...');
          const buffered = videoEl.buffered;
          if (buffered.length > 0) {
            const bufferEnd = buffered.end(buffered.length - 1);
            videoEl.currentTime = Math.max(bufferEnd - 0.3, 0);
            console.log('[VideoPreview] ✅ 已seek到缓冲边缘:', (bufferEnd - 0.3).toFixed(2));
          }
          if (videoEl.paused) {
            videoEl.play().catch(() => {});
          }
          stallCount = 0;
        }
      } else {
        stallCount = 0;
      }
      lastStallCurrentTime = currentTime;
    } catch (e) { /* 忽略DOM异常 */ }
  }, 2000);
};

// 状态
const stream = ref(null);
const isRecording = ref(false);
const isRecordingPaused = ref(false);
const recordingTime = ref('00:00:00');
let recordingStartTime = null;
let mediaRecorder = null;
let recordedChunks = [];
const recordingId = null;

// 播放控制状态
const isPaused = ref(false);
const playbackRate = ref(1.0);
const progress = ref(0); // 进度条值（0-100）
let isDragging = false; // 是否正在拖动进度条
let progressAnimationId = null; // 用于取消requestAnimationFrame

/**
 * 🎯 自动播放兜底：WebView2（Chromium）在文档尚未被用户激活时会以 NotAllowedError
 *    拒绝 play()，表现为「视频停在第一帧 + 弹窗提示点击画面播放」。
 *    真正的解法是启动参数 --autoplay-policy=no-user-gesture-required（见 src-tauri 各 conf
 *    及 receiver_commands.rs 的 additional_browser_args）；
 *    这里再兜一层：被拒时挂一次性手势监听，用户点界面任意位置即自动续播，
 *    避免"必须精确点击视频画面"以及多宫格下弹出一排提示。
 */
function armGestureResume(element, label) {
  if (!element || element.__gestureArmed) {return;}
  element.__gestureArmed = true;

  const cleanup = () => {
    element.__gestureArmed = false;
    element.__gestureCleanup = null;
    window.removeEventListener('pointerdown', onGesture, true);
    window.removeEventListener('keydown', onGesture, true);
  };
  const onGesture = () => {
    cleanup();
    const result = element.play();
    if (result && typeof result.then === 'function') {
      result.catch((err) => {
        console.warn(`[VideoPreview] ${label}手势续播失败:`, err?.message || err);
        ElMessage.warning(`${label}仍无法播放，请点击画面上的播放按钮`);
      });
    }
  };

  element.__gestureCleanup = cleanup;
  window.addEventListener('pointerdown', onGesture, true);
  window.addEventListener('keydown', onGesture, true);
  console.log(`[VideoPreview] ${label}自动播放被浏览器策略拦下，已改为「点击界面任意处自动开播」`);
}

/** 安全播放：仅对真正的策略拦截（NotAllowedError）做手势兜底，其余错误只记录日志不弹窗 */
function playVideoSafely(element, label = '视频', allowRetry = true) {
  if (!element) {return;}
  let result;
  try {
    result = element.play();
  } catch (err) {
    console.warn(`[VideoPreview] ${label}调用 play() 异常:`, err?.message || err);
    return;
  }
  if (!result || typeof result.then !== 'function') {return;}
  result.catch((err) => {
    const name = err?.name || '';
    if (name === 'NotAllowedError') {
      armGestureResume(element, label);
      return;
    }
    if (name === 'AbortError' && allowRetry) {
      // 常见于 play() 被后续 load()/换源打断：等这次加载稳定后重试一次
      setTimeout(() => {
        if (element.paused && element.readyState >= 2 && !isPaused.value && !isComponentDestroyed.value) {
          playVideoSafely(element, label, false);
        }
      }, 350);
      return;
    }
    // NotSupportedError 等属于正常流程，不再打扰用户
    console.warn(`[VideoPreview] ${label}自动播放未成功(${name || 'unknown'}):`, err?.message || err);
  });
}

/** 卸载/换元素时清理手势监听，避免监听残留 */
function clearGestureResume(element) {
  if (element && typeof element.__gestureCleanup === 'function') {
    element.__gestureCleanup();
  }
}

// 🎯 视频加载和错误状态
const videoLoading = ref(false);
const videoError = ref(null);

// 信号源类型和 PTZ 面板
const sourceType = ref(props.initialSource);
const showPtzPanel = ref(false);

// ── AI 抠像 ──────────────────────────────────────
const CAMERA_TYPES = ['camera', 'usb', 'localCamera', 'localDevice', 'remoteCamera', 'mrCamera', 'mobileCamera', 'networkCamera'];
const isCameraType = computed(() => {
  return CAMERA_TYPES.includes(sourceType.value) || CAMERA_TYPES.includes(props.videoSource?.type);
});

const enableSegmentation = ref(false);
const segmentLoading = ref(false);
const segmentCanvasRef = ref(null);
let segmentationController = null;
// ===== 多维度目标人锁定状态（AI 抠像重识别）=====
const targetLocked = ref(false);
const targetLocking = ref(false);
const targetLost = ref(false);
const targetConfidence = ref(0);
const targetPicking = ref(false);
const targetError = ref('');

// 抠像模式和虚拟背景
const segmentationMode = ref(null); // 'ai' | 'chroma'
const virtualBackground = ref(null); // 当前虚拟背景配置
const chromakeyConfig = ref(null); // 绿幕抠像配置

/**
 * 从 <img> 元素创建抠像流（用于低延迟 MJPEG 模式）
 * 因为 createSegmentedStream 只支持 <video>，MJPEG 模式下 video 元素被隐藏无数据，
 * 需要从 <img> 元素读取帧进行分割
 */
const createSegmentedStreamFromImg = (imgElement, options = {}) => {
  const { fps = 15, onProgress, onError } = options;
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  let animationId = null;
  let isRunning = false;
  const frameInterval = 1000 / fps;
  let lastFrameTime = 0;

  const start = async () => {
    if (isRunning) {return;}
    isRunning = true;
    console.log('[VideoPreview] 开始 MJPEG 模式实时抠像');
    await getSegmenter();

    const processFrame = async (timestamp) => {
      if (!isRunning || !imgElement || !imgElement.complete || imgElement.naturalWidth === 0) {
        if (isRunning) {animationId = requestAnimationFrame(processFrame);}
        return;
      }
      if (timestamp - lastFrameTime < frameInterval) {
        animationId = requestAnimationFrame(processFrame);
        return;
      }
      lastFrameTime = timestamp;

      try {
        canvas.width = imgElement.naturalWidth || imgElement.clientWidth || 640;
        canvas.height = imgElement.naturalHeight || imgElement.clientHeight || 480;
        ctx.drawImage(imgElement, 0, 0, canvas.width, canvas.height);

        const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);
        const maskImageData = await segmentPerson(imageData);

        if (maskImageData) {
          const outputData = ctx.createImageData(canvas.width, canvas.height);
          const threshold = 30;
          for (let i = 0; i < imageData.data.length; i += 4) {
            const maskAlpha = maskImageData.data[i + 3];
            outputData.data[i] = imageData.data[i];
            outputData.data[i + 1] = imageData.data[i + 1];
            outputData.data[i + 2] = imageData.data[i + 2];
            outputData.data[i + 3] = maskAlpha > threshold ? maskAlpha : 0;
          }
          ctx.putImageData(outputData, 0, 0);
        }
        if (onProgress) {onProgress();}
      } catch (error) {
        console.error('[VideoPreview] MJPEG 抠像帧处理错误:', error);
        if (onError) {onError(error);}
      }
      if (isRunning) {animationId = requestAnimationFrame(processFrame);}
    };
    animationId = requestAnimationFrame(processFrame);
  };

  const stop = () => {
    isRunning = false;
    if (animationId) { cancelAnimationFrame(animationId); animationId = null; }
    console.log('[VideoPreview] 停止 MJPEG 模式抠像');
  };

  return { start, stop, getStream: () => canvas.captureStream(fps), canvas };
};

/**
 * 从抠像选项构建虚拟背景配置
 */
const buildBackgroundConfig = (options = {}) => {
  const bgType = options.background_type || options.bgType || 'none';
  if (bgType === 'none') {return null;}

  switch (bgType) {
    case 'image':
      return options.background_image || options.bgImage
        ? { type: 'image', src: options.background_image || options.bgImage }
        : null;
    case 'video':
      return options.background_video || options.bgVideo || options.background_image
        ? { type: 'video', src: options.background_video || options.bgVideo || options.background_image, loop: options.background_loop !== false }
        : null;
    case 'blur':
      return { type: 'blur', blurIntensity: options.blur_intensity || options.blurIntensity || 15 };
    case 'color':
      return { type: 'color', color: options.background_color || options.bgColor || '#000000' };
    default:
      return null;
  }
};

/**
 * 清除虚拟背景
 */
const clearVirtualBackground = async () => {
  virtualBackground.value = null;
  if (segmentationController && segmentationController.setBackground) {
    await segmentationController.setBackground({ type: 'none' });
  }
  console.log('[VideoPreview] 虚拟背景已清除');
};

/**
 * 切换虚拟背景
 */
const switchVirtualBackground = async (bgConfig) => {
  if (!segmentationController || !segmentationController.setBackground) {
    console.warn('[VideoPreview] 当前抠像模式不支持动态切换背景');
    return;
  }
  await segmentationController.setBackground(bgConfig);
  virtualBackground.value = bgConfig;
  console.log('[VideoPreview] 虚拟背景已切换:', bgConfig.type);
};

// ===== 多维度目标人锁定 / 重识别（AI 抠像）=====
const startTargetPick = () => {
  targetError.value = '';
  if (!segmentationController) {
    targetError.value = 'AI 抠像未启用';
    return;
  }
  targetPicking.value = true;
  if (segmentationController.setTrackTarget) {
    segmentationController.setTrackTarget(true);
  }
  console.log('[VideoPreview] 进入目标选择模式，请点击画面中的人物');
};

const onCanvasClick = async (event) => {
  if (!targetPicking.value || !segmentCanvasRef.value) {return;}
  const canvas = segmentCanvasRef.value;
  const rect = canvas.getBoundingClientRect();
  const scaleX = canvas.width / rect.width;
  const scaleY = canvas.height / rect.height;
  const x = (event.clientX - rect.left) * scaleX;
  const y = (event.clientY - rect.top) * scaleY;

  targetPicking.value = false;
  targetLocking.value = true;
  try {
    const result = await segmentationController.lockTarget(x, y);
    if (result && result.success) {
      targetLocked.value = true;
      targetLost.value = false;
      targetConfidence.value = 1.0;
      targetError.value = '';
    } else {
      targetError.value = result?.message || '锁定目标失败';
      console.error('[VideoPreview] 锁定目标失败:', result);
    }
  } catch (err) {
    targetError.value = typeof err === 'string' ? err : (err?.message || String(err));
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
    if (result && !result.success) {targetError.value = result.message || '';}
  } catch (err) {
    console.error('[VideoPreview] 解除目标失败:', err);
  }
};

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
    } catch (e) {}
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
    // 关闭抠像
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
    // 恢复 MJPEG 容器显示（低延迟模式下抠像关闭后需要重新显示原始画面）
    const mjpegContainer = videoRef.value?._llp_canvas;
    if (mjpegContainer) {
      mjpegContainer.style.visibility = 'visible';
      mjpegContainer.style.zIndex = '10';
    }
    console.log('[VideoPreview] 抠像已关闭');
  } else {
    // 开启抠像
    segmentLoading.value = true;
    try {
      if (mode === 'ai') {
        const status = getSegmenterStatus();
        console.log('[VideoPreview] 开始加载 AI 抠像, 模型状态:', status);
      }

      await nextTick();

      // 🎯 关键修复：检测是否为 LowLatencyPlayer (MJPEG) 模式
      // 网络摄像机在低延迟模式下 video 元素被隐藏，实际画面在 <img> 元素中
      const lowLatencyPlayer = videoRef.value?._lowLatencyPlayer;
      const isMjpegMode = lowLatencyPlayer && useNativeVideo.value === false;
      let imgElement = null;

      if (isMjpegMode) {
        // 获取 MJPEG <img> 元素
        if (lowLatencyPlayer.imgElement) {
          imgElement = lowLatencyPlayer.imgElement;
        } else {
          // 从容器 div 中查找 img 元素
          const container = videoRef.value?._llp_canvas;
          if (container) {
            imgElement = container.querySelector('img');
          }
        }
        console.log('[VideoPreview] 检测到 MJPEG 模式, imgElement:', !!imgElement);
      }

      // 构建背景配置
      const bgConfig = buildBackgroundConfig(options);

      if (isMjpegMode && imgElement) {
        // MJPEG 模式：使用 <img> 元素进行抠像
        if (mode === 'ai' && bgConfig && bgConfig.type !== 'none') {
          // MJPEG + AI + 虚拟背景
          segmentationController = createSegmentedStreamFromImgWithBackground(imgElement, {
            fps: options.fps || 15,
            background: bgConfig,
            onProgress: () => {},
            onError: (err) => {
              console.error('[VideoPreview] MJPEG AI抠像+背景错误:', err);
            }
          });
          virtualBackground.value = bgConfig;
        } else {
          // MJPEG + 透明抠像
          segmentationController = createSegmentedStreamFromImg(imgElement, {
            fps: options.fps || 15,
            onProgress: () => {},
            onError: (err) => {
              console.error('[VideoPreview] MJPEG 抠像帧处理错误:', err);
            }
          });
        }
      } else if (mode === 'ai' && bgConfig && bgConfig.type !== 'none') {
        // AI + 虚拟背景模式
        if (!videoRef.value) {
          throw new Error('视频元素未就绪');
        }
        segmentationController = createSegmentedStreamWithBackground(videoRef.value, {
          fps: options.fps || 15,
          background: bgConfig,
          onProgress: () => {},
          onError: (err) => {
            console.error('[VideoPreview] AI抠像+虚拟背景错误:', err);
          }
        });
        virtualBackground.value = bgConfig;
      } else if (mode === 'ai') {
        // AI 无背景模式
        if (!videoRef.value) {
          throw new Error('视频元素未就绪');
        }
        segmentationController = createSegmentedStream(videoRef.value, {
          fps: options.fps || 15,
          onProgress: () => {},
          onError: (err) => {
            console.error('[VideoPreview] 抠像帧处理错误:', err);
          }
        });
      } else if (mode === 'chroma') {
        // 绿幕抠像模式
        if (!videoRef.value) {
          throw new Error('视频元素未就绪');
        }
        const chromaBgImage = options.background_type === 'image' ? options.background_image : null;
        segmentationController = createChromakeyStream(videoRef.value, {
          fps: options.fps || 15,
          color: options.color || '0x00FF00',
          similarity: options.similarity || 0.4,
          blend: options.blend || 0.1,
          backgroundImage: chromaBgImage,
          onProgress: () => {},
          onError: (err) => {
            console.error('[VideoPreview] 绿幕抠像错误:', err);
          }
        });
        if (bgConfig && bgConfig.type !== 'none') {
          virtualBackground.value = bgConfig;
        }
      }

      await segmentationController.start();

      segmentationMode.value = mode;

      // 先启用分段标志，使 v-if 渲染 canvas 元素到 DOM
      enableSegmentation.value = true;
      await nextTick();

      // 🎯 关键修复：MJPEG 模式下隐藏原始画面容器，让抠像 canvas 可见
      if (isMjpegMode) {
        const mjpegContainer = videoRef.value?._llp_canvas;
        if (mjpegContainer) {
          mjpegContainer.style.visibility = 'hidden';
          mjpegContainer.style.zIndex = '0';
          console.log('[VideoPreview] MJPEG 容器已隐藏，抠像 canvas 可见');
        }
      }

      // 将控制器内部 canvas 每帧绘制到模板 DOM canvas
      if (segmentCanvasRef.value) {
        const templateCanvas = segmentCanvasRef.value;
        const srcCanvas = segmentationController.canvas;
        const drawCtx = templateCanvas.getContext('2d');

        const drawFrame = () => {
          if (!enableSegmentation.value || !segmentationController) {return;}
          if (srcCanvas.width > 0 && srcCanvas.height > 0) {
            if (templateCanvas.width !== srcCanvas.width) {templateCanvas.width = srcCanvas.width;}
            if (templateCanvas.height !== srcCanvas.height) {templateCanvas.height = srcCanvas.height;}
            drawCtx.clearRect(0, 0, templateCanvas.width, templateCanvas.height);
            drawCtx.drawImage(srcCanvas, 0, 0);
          }
          requestAnimationFrame(drawFrame);
        };
        requestAnimationFrame(drawFrame);
      } else {
        console.warn('[VideoPreview] segmentCanvasRef 未就绪，画布无法显示');
      }

      console.log(`[VideoPreview] ${mode === 'ai' ? 'AI' : '绿幕'}抠像已启用${virtualBackground.value ? ' (含虚拟背景)' : ''}`);

      // 启动目标跟踪状态轮询（仅 AI 模式）
      if (mode === 'ai') {
        pollTargetStatus();
      }
    } catch (err) {
      console.error('[VideoPreview] 启用抠像失败:', err);
      ElMessage.error('启用抠像失败: ' + (err instanceof Error ? err.message : '未知错误'));
    } finally {
      segmentLoading.value = false;
    }
  }
};

// 监听来自 ChromakeyDialog / VirtualBackgroundDialog 的 AI 抠像切换事件
watch(() => sourceStore.aiKeyingToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  // 只对摄像头类型的源响应
  if (!isCameraType.value) {return;}
  console.log('[VideoPreview] 收到 AI 抠像切换事件:', newEvent);
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'ai')) {
    toggleSegmentation('ai', {
      fps: newEvent.fps,
      background_type: newEvent.background_type,
      background_image: newEvent.background_image,
      background_video: newEvent.background_video,
      background_loop: newEvent.background_loop,
      blur_intensity: newEvent.blur_intensity,
      background_color: newEvent.background_color,
    });
  } else if (!newEvent.enabled && enableSegmentation.value) {
    toggleSegmentation();
  }
}, { deep: true });

// 监听来自 ChromakeyDialog 的绿幕抠像切换事件
watch(() => sourceStore.chromakeyToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  // 只对摄像头类型的源响应
  if (!isCameraType.value) {return;}
  console.log('[VideoPreview] 收到绿幕抠像切换事件:', newEvent);
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'chroma')) {
    toggleSegmentation('chroma', {
      color: newEvent.color,
      similarity: newEvent.similarity,
      blend: newEvent.blend,
      background_type: newEvent.background_type,
      background_image: newEvent.background_image,
      background_video: newEvent.background_video,
      blur_intensity: newEvent.blur_intensity,
      background_color: newEvent.background_color,
    });
  } else if (!newEvent.enabled && enableSegmentation.value) {
    toggleSegmentation();
  }
}, { deep: true });

// 监听虚拟背景切换事件
watch(() => sourceStore.virtualBackgroundEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  if (!isCameraType.value) {return;}
  console.log('[VideoPreview] 收到虚拟背景切换事件:', newEvent);
  const bgConfig = buildBackgroundConfig(newEvent);
  if (bgConfig && enableSegmentation.value) {
    switchVirtualBackground(bgConfig);
  }
}, { deep: true });

// 监听右键菜单触发的抠像切换
watch(() => sourceStore.segmentationToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) {return;}
  if (!isCameraType.value) {return;}
  const srcId = props.videoSource?.id || props.sourceId;
  if (newEvent.sourceId !== srcId) {return;}
  console.log('[VideoPreview] 收到右键菜单抠像切换事件:', newEvent);
  toggleSegmentation();
});

// 同步抠像状态到 sourceStore
watch(enableSegmentation, (enabled) => {
  const srcId = props.videoSource?.id || props.sourceId;
  if (srcId) {
    sourceStore.setSegmentationEnabled(srcId, enabled);
  }
});

// 切换 PTZ 面板
const togglePtzPanel = () => {
  showPtzPanel.value = !showPtzPanel.value;
};

// PTZ 错误处理
const handlePtzError = (err) => {
  if (err) {
    ElMessage.error(err.message);
  }
};

const handlePtzStatusUpdate = (status) => {
  console.debug('[VideoPreview] PTZ 状态更新:', status);
};

// 尝试自动注册摄像机（返回 true 表示注册成功，false 表示失败）
const tryRegisterCamera = async () => {
  const src = props.videoSource;
  if (!src || src.type !== 'networkCamera') {return false;}

  try {
    let ip = '';
    const user = src.username || 'admin';
    const pass = src.password || 'admin';

    // 改进的 IP 提取，支持带认证信息的 URL
    const extractRealIp = (url) => {
      if (!url) {return '';}
      const cleanUrl = url.replace(/\/\/[^@]+@/, '//');
      const ipMatch = cleanUrl.match(/\/\/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/);
      if (ipMatch) {return ipMatch[1];}
      const portMatch = cleanUrl.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}):\d+/);
      if (portMatch) {return portMatch[1];}
      return '';
    };

    ip = extractRealIp(src.address);
    if (!ip) {ip = extractRealIp(src.rtspUrl);}
    if (!ip) {ip = extractRealIp(src.streamUrl);}

    if (!ip) {
      console.warn('[VideoPreview] 无法提取 IP 地址，无法注册设备');
      return false;
    }

    const { invoke } = await import('@tauri-apps/api/core');

    // 先检查设备是否已注册
    let existingDevices = [];
    try {
      existingDevices = await invoke('ptz_list_devices');
    } catch (e) {
      console.warn('[VideoPreview] 获取已注册设备列表失败:', e);
    }

    const canonicalDeviceId = `onvif_${ip.replace(/\./g, '_')}`;
    const possibleIds = [
      canonicalDeviceId,
      `auto_${ip.replace(/\./g, '_')}`,
      `ONVIF_${ip}`,
      ip.replace(/\./g, '_')
    ];

    // 检查是否已有匹配的设备
    let existingMatch = false;
    for (const candidateId of possibleIds) {
      if (existingDevices.includes(candidateId)) {
        console.log(`[VideoPreview] 设备已注册: ${candidateId}，将重新验证PTZ配置`);
        existingMatch = true;
        break;
      }
    }
    // 模糊匹配
    const fuzzyMatch = existingDevices.find(d => d.includes(ip));
    if (fuzzyMatch) {
      console.log(`[VideoPreview] 模糊匹配到已注册设备: ${fuzzyMatch}，将重新验证PTZ配置`);
      existingMatch = true;
    }
    // 🎯 如果设备已存在，先注销再重新注册，确保 PTZ 配置正确
    if (existingMatch) {
      try {
        await invoke('remove_camera_device', { deviceId: possibleIds[0] });
        console.log(`[VideoPreview] 已注销旧设备，将重新注册`);
      } catch (e) {
        console.warn('[VideoPreview] 注销旧设备失败（可能已被移除）:', String(e));
      }
    }

    const deviceId = canonicalDeviceId;
    console.log(`[VideoPreview] 尝试自动注册设备: ${deviceId}, ip=${ip}`);

    // 🎯 获取前端 sourceId，用于建立映射关系
    const sourceId = props.videoSource?.id || deviceId;
    console.log('[VideoPreview] tryRegisterCamera: sourceId=', sourceId, ', deviceId=', deviceId, ', videoSource=', props.videoSource);

    // 🎯 从 src 或 RTSP URL 中尝试提取端口
    const extractPort = (url) => {
      if (!url) {return null;}
      const portMatch = url.match(/rtsp:\/\/[^\/]+:(\d+)/);
      if (portMatch) {return parseInt(portMatch[1]);}
      const httpMatch = url.match(/https?:\/\/[^\/]+:(\d+)/);
      if (httpMatch) {return parseInt(httpMatch[1]);}
      return null;
    };
    const detectedPort = extractPort(src.address) || extractPort(src.rtspUrl) || extractPort(src.streamUrl);
    // 🎯 优先使用用户配置的 ONVIF 端口，再尝试检测到的端口，最后降级到常见端口
    // RTSP 端口 554 不等于 ONVIF HTTP 端口
    const userPort = src.onvifPort
      || (src.onvifUrl ? (() => { try { return parseInt(new URL(src.onvifUrl).port) || null } catch { return null } })() : null)
      || src.port || null;
    const portsToTry = [];
    if (userPort) {portsToTry.push(parseInt(userPort));}
    if (detectedPort && detectedPort !== 554 && detectedPort !== 8554) {portsToTry.push(detectedPort);}
    // 🎯 常见 ONVIF 端口作为兜底
    // 注意：2000 在 80 之前，因为海康/大华等国产设备 ONVIF 端口通常是 2000
    // 80 端口虽然是 HTTP 默认端口，但很多摄像头的 80 端口并不提供 ONVIF 服务
    for (const p of [2000, 80, 8080]) {
      if (!portsToTry.includes(p)) {portsToTry.push(p);}
    }

    // 🎯 优先使用 ptz_register_device（内部 register_discovered 会验证 PTZ 可用性）
    // 只有 PTZ 验证通过（stop 命令成功）才算注册成功
    for (const tryPort of portsToTry) {
      try {
        console.log(`[VideoPreview] 尝试注册设备: port=${tryPort}`);
        const result = await invoke('ptz_register_device', {
          ip: ip,
          username: user,
          password: pass,
          name: deviceId,
          port: tryPort
        });
        if (result) {
          // 🎯 保存设备映射关系：前端sourceId -> 后端onvifId
          ptzStore.registerPtzDevice(sourceId, result);
          sourceStore.updateSource(sourceId, {
            ptzDeviceId: result,
            deviceId: result,
            properties: {
              ...(props.videoSource?.properties || {}),
              ptzDeviceId: result,
              deviceId: result
            }
          });
          ptzStore.setActiveDevice(result);
          ptzStore.notifyDeviceListUpdated(); // 通知右侧面板刷新设备列表
          ElMessage.success(`设备 ${ip} 已自动注册 (端口 ${tryPort})`);
          console.log(`[VideoPreview] 自动注册成功: result=${result}, sourceId=${sourceId}, port=${tryPort}`);
          return true;
        }
      } catch (e1) {
        console.warn(`[VideoPreview] 注册失败 (port=${tryPort}):`, String(e1));
      }
    }

    // 方式2: 降级使用 register_onvif_device_with_rtsp
    for (const tryPort of portsToTry) {
      try {
        console.log(`[VideoPreview] 尝试完整注册(降级): port=${tryPort}`);
        const result = await invoke('register_onvif_device_with_rtsp', {
          deviceName: deviceId,
          ip: ip,
          port: tryPort,
          username: user,
          password: pass,
          profileToken: 'profile_1'
        });
        if (result && result.registered) {
          const regId = result.device_id || deviceId;
          // 🎯 保存设备映射关系：前端sourceId -> 后端onvifId
          ptzStore.registerPtzDevice(sourceId, regId);
          sourceStore.updateSource(sourceId, {
            ptzDeviceId: regId,
            deviceId: regId,
            properties: {
              ...(props.videoSource?.properties || {}),
              ptzDeviceId: regId,
              deviceId: regId
            }
          });
          ptzStore.setActiveDevice(regId);
          ptzStore.notifyDeviceListUpdated(); // 通知右侧面板刷新设备列表
          ElMessage.success(`设备 ${ip} 已自动注册 (端口 ${tryPort})`);
          console.log(`[VideoPreview] 自动注册成功(完整): regId=${regId}, sourceId=${sourceId}, port=${tryPort}`);
          return true;
        }
      } catch (e2) {
        console.warn(`[VideoPreview] 完整注册失败 (port=${tryPort}):`, String(e2));
      }
    }

    return false;
  } catch (err) {
    console.error('[VideoPreview] 自动注册失败:', err);
    return false;
  }
};

// 生命周期
onMounted(async () => {
  console.log(`[VideoPreview.onMounted] index=${props.index}, sourceId=${props.sourceId}, videoSource=`, props.videoSource ? { id: props.videoSource.id, type: props.videoSource.type, name: props.videoSource.name, isClone: props.videoSource.isClone } : 'null');
  await nextTick();

  // 🎯 注册组件实例到全局调试对象
  if (typeof window !== 'undefined') {
    window.__videoPreviews = window.__videoPreviews || {};
    window.__videoPreviews[props.index] = {
      useNativeVideo: useNativeVideo,
      isStreaming: isStreaming,
      streamConnected: streamConnected,
      streamType: streamType,
      videoLoading: videoLoading,
      videoError: videoError,
      isRecording: isRecording
    };
  }

  if (videoRef.value) {
    const videoElement = videoRef.value;
    console.log('[VideoPreview.onMounted] 视频元素已准备好');

    videoElement.style.width = '100%';
    videoElement.style.height = '100%';
    videoElement.style.objectFit = 'contain';
    videoElement.style.backgroundColor = '#000';

    videoElement.addEventListener('click', () => {
      if (videoElement.paused) {
        videoElement.play().catch(err => {
          console.warn('[VideoPreview] 点击播放失败:', err);
        });
      }
    });
  }

  if (props.videoSource) {
    console.log('[VideoPreview.onMounted] 检测到videoSource，准备加载:', props.videoSource.type, props.videoSource.name, 'isClone:', props.videoSource.isClone, 'hasStream:', !!props.videoSource.stream);

    const cameraTypes = ['camera', 'usb', 'localCamera', 'localDevice', 'remoteCamera', 'mrCamera', 'mobileCamera'];
    const isCameraSource = cameraTypes.includes(props.videoSource.type);

    if (props.videoSource.type === 'localVideo' && props.videoSource.file) {
      console.log('[VideoPreview.onMounted] 加载本地视频文件:', props.videoSource.name);
      await setVideoFile(props.videoSource.file, props.videoSource.url);
    } else if (props.videoSource.type === 'localVideo' && props.videoSource.url) {
      // 兼容克隆源（没有 file 字段但有 url）
      console.log('[VideoPreview.onMounted] 加载本地视频URL:', props.videoSource.url);
      await setVideoFile(null, props.videoSource.url);
    } else if (props.videoSource.type === 'screen' && props.videoSource.stream) {
      console.log('[VideoPreview.onMounted] 加载屏幕共享流:', props.videoSource.name);
      if (videoRef.value) {
        videoRef.value.srcObject = props.videoSource.stream;
        videoRef.value.play().catch(err => {
          console.warn('[VideoPreview] 屏幕共享播放失败:', err);
        });
        stream.value = props.videoSource.stream;
      }
    } else if (isCameraSource && props.videoSource.stream && isUsableStream(props.videoSource.stream)) {
      // 🎯 修复：摄像头有可用流时直接使用
      console.log('[VideoPreview.onMounted] 摄像头有可用流，直接使用:', props.videoSource.type);
      if (videoRef.value) {
        videoRef.value.srcObject = props.videoSource.stream;
        videoRef.value.play().catch(err => {
          if (err?.name !== 'AbortError') {
            console.warn('[VideoPreview] 摄像头播放失败:', err);
          }
        });
        stream.value = props.videoSource.stream;
      }
    } else if (isCameraSource) {
      console.log('[VideoPreview.onMounted] 启动摄像头:', props.videoSource.type);
      await startUSBCamera(props.videoSource);
    } else if (props.videoSource.type === 'networkCamera') {
      console.log('[VideoPreview.onMounted] 启动网络摄像头:', props.videoSource.name);
      await startNetworkCamera(props.videoSource);
    } else if (props.videoSource.type === 'mobileCast') {
      console.log('[VideoPreview.onMounted] 初始化手机 WiFi 投屏 MSE 流（等待源广播）:', props.videoSource.name);
      await initMobileCastMsePlayer(props.videoSource);
    }
  }
});

onUnmounted(() => {
  stopTargetStatusPoll();
  // 清理「点击任意处自动开播」的手势监听
  clearGestureResume(videoRef.value);
  // 清理 AI 抠像
  if (segmentationController) {
    segmentationController.stop();
    segmentationController = null;
  }

  // 🎯 清理手机投屏 MSE 播放器
  if (_mobileCastPlayer) {
    try { _mobileCastPlayer.stop(); } catch (e) {}
    _mobileCastPlayer = null;
  }
  if (_mobileCastLoadingTimer) {
    clearTimeout(_mobileCastLoadingTimer);
    _mobileCastLoadingTimer = null;
  }
  _mobileCastReadyFired = false;

  cleanup();

  // 清理全局调试引用
  if (typeof window !== 'undefined' && window.__videoPreviews) {
    delete window.__videoPreviews[props.index];
  }

  if (props.index === 0) {
    clearMasterVideo(props.sourceId);
  } else if (props.sourceId) {
    // 🎯 关键修复：传递完整的 videoSource 对象，以便正确移除克隆源
    const sourceToUnregister = props.videoSource || props.sourceId;
    unregisterSlaveVideo(props.index, sourceToUnregister);
  }
});

// 🎯 记录当前 VideoPreview 持有的共享流 key，用于组件卸载时释放
let _sharedCameraKey = null;

// 启动 USB 摄像头
async function startUSBCamera(sourceData = null) {
  try {
    // 🎯 修复：先断开现有流引用（不 stop track，共享流由 releaseSharedCameraStream 管理）
    if (stream.value) {
      stream.value = null;
    }

    const deviceId = sourceData?.deviceId || sourceData?.device?.deviceId;
    if (!deviceId) {
      throw new Error('未指定摄像头设备 ID');
    }

    // 🎯 使用 Tauri 原生摄像头播放，优化性能
    console.log('[VideoPreview] 使用 Tauri 原生播放摄像头:', deviceId);

    // 断开旧流引用（不 stop track，共享流由引用计数管理）
    if (stream.value) {
      stream.value = null;
    }

    // 使用 Tauri 原生低延迟播放器
    try {
      cleanupFlvPlayer();

      // 创建容器元素
      const container = videoRef.value.parentElement;

      // 启动原生播放
      const player = new LowLatencyPlayer(container);
      await player.startPlayback(`camera://${deviceId}`, {
        nativeResolution: true, // 使用摄像头原生分辨率
        enableHwAccel: true, // 启用硬件加速
      });

      // 保存播放器引用
      videoRef.value._nativePlayer = player;

      console.log('[VideoPreview] Tauri 原生摄像头播放启动成功');
    } catch (error) {
      console.error('[VideoPreview] Tauri 原生播放失败，回退到 Web API:', error);
      // 回退到 Web API
      const sharedStream = await acquireSharedCameraStream(deviceId);

      if (!sharedStream || !isUsableStream(sharedStream)) {
        throw new Error('无法获取摄像头流');
      }

      // 释放旧共享流引用
      if (_sharedCameraKey && _sharedCameraKey !== deviceId) {
        releaseSharedCameraStream(_sharedCameraKey);
      }
      _sharedCameraKey = deviceId;

      // 克隆流用于本组件，避免 track stop 影响其他使用者
      stream.value = cloneMediaStream(sharedStream) || sharedStream;
      console.log('[VideoPreview] 摄像头流获取成功（Web API 回退模式）');
    }

    // Web API 模式下的后续处理
    if (stream.value) {
      // 释放旧共享流引用
      if (_sharedCameraKey && _sharedCameraKey !== deviceId) {
        releaseSharedCameraStream(_sharedCameraKey);
      }
      _sharedCameraKey = deviceId;

      console.log('[VideoPreview] 摄像头流获取成功（共享模式）');
    }

    // 🎯 修复：确保视频元素存在且已准备好
    if (videoRef.value) {
      // 清除之前的错误状态
      videoError.value = null;

      // 设置视频源
      videoRef.value.srcObject = stream.value;

      // 设置加载状态
      videoLoading.value = true;

      // 设置元数据加载完成后的回调
      videoRef.value.onloadedmetadata = () => {
        console.log('[VideoPreview] 摄像头元数据加载完成');

        // 尝试播放视频（被策略拦截时改为「任意点击后自动开播」，不再弹提示）
        videoLoading.value = false;
        playVideoSafely(videoRef.value, '摄像头');
      };

      // 设置播放事件处理
      videoRef.value.onplay = () => {
        console.log('[VideoPreview] 摄像头开始播放');
        isPaused.value = false;
      };

      // 设置暂停事件处理
      videoRef.value.onpause = () => {
        console.log('[VideoPreview] 摄像头暂停');
        isPaused.value = true;
      };

      // 设置错误事件处理
      videoRef.value.onerror = (event) => {
        console.error('[VideoPreview] 摄像头错误:', event);
        onVideoError(event);
      };
    }

    emit('sourceChanged', {
      index: props.index,
      source: 'usb'
    });
  } catch (error) {
    console.error('启动摄像头失败:', error);
    videoLoading.value = false;
    videoError.value = `摄像头启动失败: ${error.message}`;
    ElMessage.error(`启动摄像头失败：${error.message}`);
  }
}

// 已验证的 RTSP 地址映射表（用于 ONVIF 失败时的回退）
const VERIFIED_RTSP_URLS = {
  // '192.168.5.165': 'rtsp://192.168.5.165:554/live/av0',  // 已通过 VLC 验证
  // 添加更多已验证的设备...
};

// 🚫 品牌 RTSP 地址模板库已删除，强制使用 ONVIF 协议获取真实 RTSP 地址
const BRAND_RTSP_TEMPLATES = {
  generic: [
    'rtsp://{ip}:554/stream',
    'rtsp://{ip}:554/live/av0'
  ]
};

// 尝试常见的RTSP地址模板（智能回退策略）
async function tryRtspTemplates(ip, username, password, sourceData) {
  console.log('[VideoPreview] 尝试RTSP地址模板:', ip);

  // 🎯 策略 0: 如果用户已经提供了具体的RTSP地址，优先使用用户输入的地址
  if (sourceData?.streamUrl && sourceData.streamUrl.startsWith('rtsp://')) {
    console.log('[VideoPreview] ✅ 策略0 - 使用用户输入的 RTSP 地址:', sourceData.streamUrl);
    return sourceData.streamUrl;
  }

  //  策略 1: 优先检查是否有已验证的 RTSP 地址
  if (VERIFIED_RTSP_URLS[ip]) {
    console.log('[VideoPreview] ✅ 策略1 - 使用已验证的 RTSP 地址:', VERIFIED_RTSP_URLS[ip]);
    return VERIFIED_RTSP_URLS[ip];
  }

  // 🚫 策略 2 已删除：不再基于品牌识别使用模板
  // 强制使用 ONVIF 协议获取真实 RTSP 地址

  // 🎯 策略 3: 使用通用模板
  console.log('[VideoPreview] 🔍 策略3 - 使用通用模板');
  const genericTemplates = BRAND_RTSP_TEMPLATES.generic;
  const url = genericTemplates[0].replace('{ip}', ip);
  console.log('[VideoPreview] ✅ 策略3 - 使用通用模板地址:', url);
  return url;
}

// 调试函数：测试ONVIF连接
async function testOnvifConnection(ip, port, username, password) {
  console.log('[VideoPreview] 开始测试ONVIF连接:', { ip, port, username: username || '空' });

  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const result = await invoke('test_onvif_connection', {
      ip,
      port,
      username: username || '',
      password: password || ''
    });

    console.log('[VideoPreview] ONVIF连接测试结果:', result);
    return result;
  } catch (e) {
    console.error('[VideoPreview] ONVIF连接测试失败:', e);
    throw e;
  }
}

// 🎯 新增：快速测试RTSP连接（TCP握手）
async function testRtspConnection(rtspUrl) {
  try {
    // 解析RTSP URL获取主机和端口
    const urlObj = new URL(rtspUrl);
    const hostname = urlObj.hostname;
    const port = urlObj.port || 554;  // RTSP默认端口

    console.log(`[VideoPreview] 测试RTSP连接: ${hostname}:${port}`);

    // 🎯 使用Tauri后端进行TCP连接测试（避免CORS问题）
    const { invoke } = await import('@tauri-apps/api/core');

    // 调用后端的TCP连接测试
    const result = await invoke('test_tcp_connection', {
      host: hostname,
      port: parseInt(port),
      timeout: 2000  // 2秒超时
    }).catch(err => {
      console.warn('[VideoPreview] TCP连接测试API调用失败，跳过验证:', err);
      return true;  // 如果API不可用，跳过验证（保守策略）
    });

    console.log(`[VideoPreview] RTSP连接测试结果:`, result);
    return result === true || result?.success === true;
  } catch (e) {
    console.warn('[VideoPreview] RTSP连接测试异常，跳过验证:', e);
    return true;  // 异常时跳过验证，避免误判
  }
}

// 🎯 新增：验证用户输入的RTSP地址
async function validateUserRtspUrl(rtspUrl, sourceData) {
  console.log('[VideoPreview] 🔍 开始验证用户输入的RTSP地址:', rtspUrl);

  // 1. 基本格式验证
  if (!rtspUrl || !rtspUrl.startsWith('rtsp://')) {
    console.error('[VideoPreview] ❌ RTSP地址格式错误:', rtspUrl);
    return {
      valid: false,
      error: 'RTSP地址格式错误，必须以 rtsp:// 开头'
    };
  }

  // 2. 解析URL检查基本结构
  try {
    const urlObj = new URL(rtspUrl);
    if (!urlObj.hostname) {
      return {
        valid: false,
        error: 'RTSP地址缺少主机名'
      };
    }
  } catch (e) {
    console.error('[VideoPreview] ❌ RTSP地址解析失败:', e);
    return {
      valid: false,
      error: `RTSP地址格式无效: ${e.message}`
    };
  }

  // 3. TCP连接测试（快速验证网络可达性）
  console.log('[VideoPreview] 📡 进行TCP连接测试...');
  const tcpResult = await testRtspConnection(rtspUrl);

  if (!tcpResult) {
    console.warn('[VideoPreview] ⚠️ TCP连接测试失败，但继续尝试播放');
    // TCP失败不一定代表RTSP无效，可能是防火墙阻止了TCP探测
    // 所以这里只警告，不直接返回失败
  }

  // 4. 🎯 使用后端ZLMediaKit进行完整RTSP验证（可选，耗时较长）
  // 这里我们选择先尝试播放，让FFmpeg来最终验证
  console.log('[VideoPreview] ✅ RTSP地址基础验证通过，将进行实际播放测试');

  return {
    valid: true,
    warning: tcpResult ? null : 'TCP连接测试失败，但将继续尝试播放'
  };
}

// 🎯 新增：智能RTSP URL处理，支持多种格式
function normalizeRtspUrl(rtspUrl, sourceData) {
  let normalizedUrl = rtspUrl;

  // 如果URL中没有端口号且不是标准554端口，尝试添加
  if (!normalizedUrl.includes(':554/') && !normalizedUrl.match(/:\d+\//)) {
    normalizedUrl = normalizedUrl.replace(/([^:])\/(.*)$/, '$1:554/$2');
  }

  // 如果提供了用户名密码，且URL中没有认证信息，添加认证
  if (sourceData?.username && sourceData?.password && !normalizedUrl.includes('@')) {
    const withoutProtocol = normalizedUrl.replace(/^rtsp:\/\//, '');
    normalizedUrl = `rtsp://${sourceData.username}:${sourceData.password}@${withoutProtocol}`;
  }

  return normalizedUrl;
}

// 🆕 确保 ZLMediaKit 流媒体服务已启动（WebRTC + FLV）
async function ensureZLMediaKitRunning(invoke) {
  console.log('[VideoPreview] 检查ZLMediaKit流媒体服务状态...');

  try {
    // 🎯 先通过HTTP健康检查判断服务是否真正运行
    let serviceRunning = false;

    try {
      console.log('[VideoPreview] 尝试HTTP健康检查...');
      // 使用 getApiList 代替 getServerInfo（新版ZLMediaKit API）
      const response = await fetch('/index/api/getApiList', {
        method: 'GET',
        mode: 'cors',
        signal: AbortSignal.timeout(3000)
      });

      if (response.ok) {
        const data = await response.json();
        console.log('[VideoPreview] ✅ ZLMediaKit服务已通过HTTP健康检查:', data);
        serviceRunning = true;
      } else {
        console.warn('[VideoPreview] ⚠️ HTTP健康检查失败，HTTP状态:', response.status);
      }
    } catch (e) {
      console.warn('[VideoPreview] ⚠️ HTTP健康检查异常:', e.message);
      console.warn('[VideoPreview] 将尝试通过Tauri API检查和启动...');
    }

    // 如果HTTP检查成功，直接返回
    if (serviceRunning) {
      return;
    }

    // 如果HTTP检查失败，再使用Tauri API
    console.log('[VideoPreview] 调用Tauri API检查ZLMediaKit状态...');
    const status = await invoke('check_zlmediakit_status');
    console.log('[VideoPreview] ZLMediaKit状态:', status);

    if (!status.running) {
      console.log('[VideoPreview] ZLMediaKit未运行，尝试启动...');
      const result = await invoke('start_zlmediakit');
      console.log('[VideoPreview] ZLMediaKit启动结果:', result);

      // 等待服务启动
      await new Promise(resolve => setTimeout(resolve, 3000));
    } else {
      console.log('[VideoPreview] ✅ Tauri API检测到服务已在运行');
    }
  } catch (e) {
    console.error('[VideoPreview] ❌ ZLMediaKit检查/启动失败:', e);
    // 即使检查失败，也继续尝试（可能服务已在外部运行）
    console.warn('[VideoPreview] 警告：服务检查失败，但仍将尝试连接...');
  }
}

// 启动网络摄像头（RTSP流或ONVIF流）
async function startNetworkCamera(sourceData) {
  try {
    // 🎯 递增调用代数，用于检测过期的异步调用
    const myGeneration = ++cameraGenerationId;
    console.log(`[VideoPreview] 启动网络摄像头 (gen:${myGeneration}):`, sourceData);

    // 🎯 生命周期守卫：检查组件是否已销毁或本次调用已过期
    const isStale = () => isComponentDestroyed.value || myGeneration !== cameraGenerationId;

    if (!videoRef.value || isStale()) {
      console.warn('[VideoPreview] 视频元素不存在或调用已过期，跳过');
      return;
    }

    videoLoading.value = true;
    videoError.value = null;

    // 🎯 关键修复：重新从store获取最新的源数据，确保使用更新后的数据
    const currentSource = sourceStore.sources.find(s => s.id === props.sourceId);
    if (currentSource) {
      sourceData = { ...sourceData, ...currentSource };
      console.log('[VideoPreview] ✅ 使用最新的源数据:', {
        id: sourceData.id,
        protocol: sourceData.protocol,
        streamUrl: sourceData.streamUrl
      });
    }

    const originalStreamId = sourceData.originalStreamId || sourceData.streamId || sourceData.id;
    const originalSource = originalStreamId
      ? sourceStore.sources.find(s => s.id === originalStreamId || s.streamId === originalStreamId)
      : null;
    if (originalSource && !sourceData._lowLatencyPlayer) {
      if (originalSource._lowLatencyPlayer) {
        Object.defineProperty(sourceData, '_lowLatencyPlayer', {
          value: originalSource._lowLatencyPlayer,
          writable: true,
          enumerable: false,
          configurable: true
        });
      }
      if (originalSource._llpSessionId) {
        Object.defineProperty(sourceData, '_llpSessionId', {
          value: originalSource._llpSessionId,
          writable: true,
          enumerable: false,
          configurable: true
        });
      }
    }

    // 🎯 完全集成 Tauri 原生播放 - 使用 LowLatencyPlayer
    try {
      console.log('[VideoPreview] 尝试使用 LowLatencyPlayer 播放 RTSP 流');

      // 清理旧播放器
      cleanupFlvPlayer();

      // 🎯 修复：创建容器 div 供 LowLatencyPlayer 挂载 MJPEG <img> 元素
      // （LowLatencyPlayer 通过 _attachImage() 在 targetElement 内创建 <img> 来显示 MJPEG 帧，
      //   之前创建 <canvas> 但未传 targetElement，导致 MJPEG 画面无法渲染）
      let targetElement = videoRef.value._llp_canvas;
      if (!targetElement) {
        targetElement = document.createElement('div');
        targetElement.style.width = '100%';
        targetElement.style.height = '100%';
        targetElement.style.objectFit = 'contain';
        targetElement.style.backgroundColor = '#000';
        targetElement.style.position = 'absolute';
        targetElement.style.top = '0';
        targetElement.style.left = '0';
        targetElement.style.zIndex = '10';
        targetElement.style.pointerEvents = 'none';

        const parentEl = videoRef.value.parentElement;
        if (parentEl) {
          const parentStyle = window.getComputedStyle(parentEl);
          if (parentStyle.position === 'static') {
            parentEl.style.position = 'relative';
          }
          videoRef.value.style.display = 'none';
          parentEl.insertBefore(targetElement, parentEl.firstChild);
          videoRef.value._llp_canvas = targetElement;
        }
      }

      // 🎯 关键修复：画布复用预览区已有的解码会话，避免双 RTSP 连接争用
      // 大多数 IP 摄像头只支持 1-2 个并发 RTSP 连接，
      // 如果画布和预览区各自创建独立会话，会导致两边都超时。
      let reusedSession = false;
      if (sourceData._lowLatencyPlayer && sourceData._llpSessionId) {
        const mjpegUrl = sourceData._lowLatencyPlayer.getMjpegUrl?.();
        if (mjpegUrl) {
          console.log(`[VideoPreview] ✅ 复用预览区解码会话: ${sourceData._llpSessionId}`);

          // 创建 <img> 元素加载同一个 MJPEG 流（浏览器原生 multipart 解码，零额外 RTSP 连接）
          const img = document.createElement('img');
          img.src = mjpegUrl;
          img.style.width = '100%';
          img.style.height = '100%';
          img.style.objectFit = 'contain';
          img.style.display = 'block';
          img.alt = '视频流';
          img.onerror = () => console.debug('[VideoPreview] 复用 MJPEG img 加载错误，等待自动重连');
          if (targetElement) {
            targetElement.innerHTML = '';
            targetElement.appendChild(img);
          }

          // 创建轻量包装器：清理时只移除 img，不停止共享的后端会话
          const canvasPlayer = {
            _isReusedSession: true,
            imgElement: img,
            async stop() {
              if (this.imgElement) {
                this.imgElement.src = '';
                if (this.imgElement.parentNode) {this.imgElement.parentNode.removeChild(this.imgElement);}
                this.imgElement = null;
              }
            },
            async destroy() { await this.stop(); },
            getMjpegUrl() { return mjpegUrl; },
            getSessionId() { return sourceData._llpSessionId; },
            getIsPlaying() { return true; }
          };

          videoRef.value._lowLatencyPlayer = canvasPlayer;
          videoLoading.value = false;
          useNativeVideo.value = false;
          reusedSession = true;
        } else {
          console.log('[VideoPreview] 预览区会话尚无 MJPEG URL，等待...');
          // 轮询等待 MJPEG URL 就绪（最多 3 秒）
          for (let attempt = 0; attempt < 15; attempt++) {
            await new Promise(r => setTimeout(r, 200));
            if (isComponentDestroyed.value) {break;}
            const url = sourceData._lowLatencyPlayer?.getMjpegUrl?.();
            if (url) {
              console.log(`[VideoPreview] ✅ MJPEG URL 已就绪 (等待了 ${(attempt + 1) * 200}ms)`);
              const img = document.createElement('img');
              img.src = url;
              img.style.width = '100%';
              img.style.height = '100%';
              img.style.objectFit = 'contain';
              img.style.display = 'block';
              img.alt = '视频流';
              img.onerror = () => console.debug('[VideoPreview] 复用 MJPEG img 加载错误，等待自动重连');
              if (targetElement) {
                targetElement.innerHTML = '';
                targetElement.appendChild(img);
              }
              const canvasPlayer = {
                _isReusedSession: true,
                imgElement: img,
                async stop() {
                  if (this.imgElement) {
                    this.imgElement.src = '';
                    if (this.imgElement.parentNode) {this.imgElement.parentNode.removeChild(this.imgElement);}
                    this.imgElement = null;
                  }
                },
                async destroy() { await this.stop(); },
                getMjpegUrl() { return url; },
                getSessionId() { return sourceData._llpSessionId; },
                getIsPlaying() { return true; }
              };
              videoRef.value._lowLatencyPlayer = canvasPlayer;
              videoLoading.value = false;
              useNativeVideo.value = false;
              reusedSession = true;
              break;
            }
          }
        }
      }

      if (reusedSession) {
        return; // 复用成功，不创建新会话
      }

      // 使用 LowLatencyPlayer（无预览区会话可复用时，创建独立解码会话）
      const { LowLatencyPlayer } = await import('@/utils/low-latency-player');
      const lowLatencyPlayer = new LowLatencyPlayer();

      // 🎯 调试日志：确认容器播放启动
      const parentRect = targetElement.parentElement?.getBoundingClientRect();
      console.log(`[VideoPreview] ✅ LowLatencyPlayer 容器创建: index=${props.index}, parent=${parentRect?.width}x${parentRect?.height}, isClone=${sourceData.isClone}, sourceId=${sourceData.id}`);

      // 🎯 关键修复：把容器引用暴露给 sourceData，便于其他渲染器（如 RenderBox）使用
      if (sourceData) {
        sourceData._llp_canvas = targetElement;
        sourceData._lowLatencyPlayer = lowLatencyPlayer;
        sourceData._videoElement = videoRef.value;
      }

      const rtspUrl = sourceData.rtspUrl || sourceData.streamUrl || sourceData.url;
      // 检测 ONVIF 设备服务端点，阻止将其作为视频流地址传给 GStreamer
      if (/^https?:\/\/[^/]+\/onvif\//i.test(rtspUrl)) {
        console.error('[VideoPreview] 检测到 ONVIF 设备服务端点，不是有效的视频流地址:', rtspUrl);
        throw new Error('ONVIF 设备服务端点不能作为视频流播放，请等待后台解析完成或手动配置 RTSP 地址');
      }
      // 🎯 嵌入认证信息到 RTSP URL（rtspsrc 不支持外部传递 username/password）
      let authRtspUrl = rtspUrl;
      if (sourceData.username && sourceData.password && rtspUrl.startsWith('rtsp://')) {
        const urlObj = new URL(rtspUrl);
        urlObj.username = encodeURIComponent(sourceData.username);
        urlObj.password = encodeURIComponent(sourceData.password);
        authRtspUrl = urlObj.toString();
        console.log('[VideoPreview] 已嵌入认证信息到 RTSP URL');
      }
      // 使用探测到的原始分辨率作为画布目标分辨率（上限 1920x1080 以保障 IPC 传输性能）
      const targetWidth = Math.min(sourceData.originalWidth || 1920, 1920);
      const targetHeight = Math.min(sourceData.originalHeight || 1080, 1080);
      console.log(`[VideoPreview] 画布目标分辨率: ${targetWidth}x${targetHeight} (原始: ${sourceData.originalWidth || '未知'}x${sourceData.originalHeight || '未知'})`);

      const sessionId = await lowLatencyPlayer.startPlayback({
        url: authRtspUrl,
        targetElement,  // 🎯 关键修复：传入容器元素，让 LowLatencyPlayer 挂载 MJPEG <img>
        windowLabel: 'main',
        enableHwAccel: true,
        videoWidth: targetWidth,
        videoHeight: targetHeight,
        frameRate: 30,
        maxFps: 15,
        username: sourceData.username,
        password: sourceData.password,
        useTcp: true,
        bufferSize: 10,
        maxDelay: 50
      });

      console.log('[VideoPreview] LowLatencyPlayer 播放启动成功:', sessionId);
      videoLoading.value = false;
      useNativeVideo.value = false;

      // 保存播放器引用
      videoRef.value._lowLatencyPlayer = lowLatencyPlayer;

      // 🎯 自动注册 PTZ 设备（在低延迟播放成功后）
      if (props.videoSource?.type === 'networkCamera' && !ptzDeviceId.value) {
        console.log('[VideoPreview] 低延迟播放成功，自动尝试注册PTZ设备...');
        tryRegisterCamera().then(success => {
          if (success) {
            console.log('[VideoPreview] PTZ设备自动注册成功，画面手势控制可用');
          } else {
            console.log('[VideoPreview] PTZ设备自动注册失败，画面手势控制不可用');
          }
        });
      }

      return;
    } catch (e) {
      console.error('[VideoPreview] LowLatencyPlayer 播放失败，回退到其他方案:', e);
    }

    // 获取RTSP URL
    let rtspUrl = sourceData?.streamUrl || sourceData?.url;
    // 检测 ONVIF 设备服务端点
    if (/^https?:\/\/[^/]+\/onvif\//i.test(rtspUrl)) {
      console.error('[VideoPreview] 检测到 ONVIF 端点，跳过播放:', rtspUrl);
      return;
    }

    // 🎯 修复：如果 streamUrl 是 ONVIF 端点但协议是 ONVIF，清空它让它走 ONVIF 获取流程
    if (sourceData?.protocol === 'onvif' && rtspUrl && /^https?:\/\/[^/]+\/onvif\//i.test(rtspUrl)) {
      console.warn('[VideoPreview] ⚠️ 检测到 streamUrl 是 ONVIF 端点，将通过 ONVIF 协议获取 RTSP 流地址');
      rtspUrl = '';
    }

    // 🎯 关键优化：如果用户已经提供了RTSP地址，直接播放，不需要ONVIF探测
    if (rtspUrl && rtspUrl.startsWith('rtsp://')) {
      console.log('[VideoPreview] ✅ 检测到用户提供的RTSP地址，直接播放:', rtspUrl);
      console.log('[VideoPreview] 💡 提示：如需云台控制，请确保摄像机支持ONVIF协议');

      // 直接跳转到播放流程，跳过ONVIF探测
      // 后续的代码会处理RTSP代理启动和FLV播放
    }
    // ONVIF协议处理：仅当没有RTSP地址时才通过ONVIF获取
    else if (sourceData?.protocol === 'onvif' && !rtspUrl) {
      console.log('[VideoPreview] 🔄 ONVIF协议，开始通过ONVIF获取RTSP流地址');
      console.log('[VideoPreview] 完整源数据:', JSON.stringify(sourceData, null, 2));

      // 获取IP地址
      let ip;
      let onvifPort;

      if (sourceData?.cameraIp) {
        ip = sourceData.cameraIp;
        console.log('[VideoPreview] 从 cameraIp 获取IP:', ip);
      } else if (sourceData?.onvifUrl) {
        const url = new URL(sourceData.onvifUrl);
        ip = url.hostname;
        onvifPort = url.port ? parseInt(url.port) : 2000;
        console.log('[VideoPreview] 从 onvifUrl 解析IP和端口:', { ip, onvifPort });
      } else {
        throw new Error('未提供摄像机IP地址');
      }

      // 优先使用用户配置的ONVIF端口
      if (sourceData?.onvifPort) {
        onvifPort = sourceData.onvifPort;
        console.log('[VideoPreview] 使用用户配置的ONVIF端口:', onvifPort);
      }

      // 🎯 关键修复：定义常见的ONVIF端口列表，但增加智能过滤
      // 优先尝试用户配置的端口，其他端口需要验证是否为真正的摄像机
      const onvifPorts = [
        onvifPort || sourceData?.onvifPort || 2000,  // 用户配置的端口或默认ONVIF端口（高优先级）
      ];

      // 🎯 只有在用户未配置端口时，才尝试其他常见端口（需要严格验证）
      if (!sourceData?.onvifPort) {
        // 添加其他常见端口，但会在后续步骤中严格验证
        const additionalPorts = [
          2000,  // 海康/大华等国产设备常用 ONVIF 端口
          80,    // HTTP默认端口
          8080,  // 常见替代端口
          8899,  // 常用端口
          5000,  // 常用端口
          8000,  // 其他品牌常用
          37777, // 常用端口
        ];
        onvifPorts.push(...additionalPorts);
      }

      console.log('[VideoPreview] ONVIF端口列表:', onvifPorts);
      console.log('[VideoPreview] 用户配置端口:', sourceData?.onvifPort || '未配置');

      // 去重并保持顺序
      const uniquePorts = [...new Set(onvifPorts)];
      console.log('[VideoPreview] 将尝试的ONVIF端口:', uniquePorts);

      // 🎯 显示ONVIF探测提示
      ElMessage.info({
        message: `正在通过ONVIF协议获取RTSP地址（最多15秒）...`,
        duration: 3000
      });

      // 尝试ONVIF协议获取RTSP流地址
      const { invoke } = await import('@tauri-apps/api/core');
      let onvifSuccess = false;
      let verifiedPort = null;  // 🎯 记录验证成功的端口

      // 🎯 优先检查缓存的设备配置
      const cachedConfig = getCachedDeviceConfig(`${ip}:${sourceData?.onvifPort || 2000}`);
      if (cachedConfig) {
        console.log('[VideoPreview] 发现缓存的设备配置:', cachedConfig);

        // 验证缓存的RTSP地址是否仍然可用
        const isCachedRtspValid = await testRtspConnection(cachedConfig.rtspUrl);
        if (isCachedRtspValid) {
          console.log('[VideoPreview] ✅ 使用缓存的有效RTSP地址:', cachedConfig.rtspUrl);
          rtspUrl = cachedConfig.rtspUrl;
          verifiedPort = cachedConfig.port;
          onvifSuccess = true;

          // 🎯 使用缓存配置时也注册到PTZ设备管理器
          await registerCameraToDeviceManager({
            id: sourceData?.id || `${ip}:${cachedConfig.port}`,
            ip,
            port: cachedConfig.port,
            rtspUrl: cachedConfig.rtspUrl,
            username: sourceData?.username,
            password: sourceData?.password,
            name: sourceData?.name || `ONVIF Camera ${ip}`
          });
        } else {
          console.log('[VideoPreview] 缓存的RTSP地址不可用，清除缓存并重新探测');
          deviceConfigCache.delete(`${ip}:${sourceData?.onvifPort || 2000}`);
          saveDeviceConfigCache();
        }
      }

      // 🎯 如果缓存无效，则进行智能ONVIF探测
      if (!onvifSuccess) {
        // 🎯 智能ONVIF探测：添加更全面的设备识别和错误处理
        for (const port of uniquePorts) {
        try {
          console.log(`[VideoPreview] 尝试ONVIF端口 ${port}...`);

          // 🎯 添加超时控制，避免长时间等待
          const timeoutPromise = new Promise((_, reject) =>
            setTimeout(() => reject(new Error('ONVIF请求超时')), 8000) // 增加超时时间
          );

          console.log(`[VideoPreview] 正在调用后端ONVIF服务，IP: ${ip}, 端口: ${port}`);
          console.log(`[VideoPreview] 认证信息: 用户名=${sourceData?.username || '未提供'}, 密码=${sourceData?.password ? '已提供' : '未提供'}`);

          const onvifPromise = invoke('get_onvif_stream_uri', {
            ip: ip,
            port: port,
            username: sourceData?.username || '',
            password: sourceData?.password || ''
          });

          let result;
          try {
            result = await Promise.race([onvifPromise, timeoutPromise]);
            console.log(`[VideoPreview] ONVIF调用成功，返回结果:`, result);
          } catch (error) {
            console.error(`[VideoPreview] ONVIF调用失败，端口 ${port}:`, error.message || error);
            if (error.message && error.message.includes('timeout')) {
              console.warn(`[VideoPreview] 端口 ${port} 请求超时，可能是网络连接慢或设备响应慢`);
            }
            continue; // 尝试下一个端口
          }

          console.log('[VideoPreview] ONVIF返回结果:', result);

          if (result && result.uri) {
            // 🎯 关键验证：检查返回的URI是否为有效的RTSP地址
            const rtspUri = result.uri;

            // 验证1：必须是rtsp://或rtsps://开头
            if (!rtspUri.startsWith('rtsp://') && !rtspUri.startsWith('rtsps://')) {
              console.warn(`[VideoPreview] ⚠️ 端口 ${port} 返回的不是RTSP地址:`, rtspUri);
              continue;
            }

            // 验证2：RTSP地址必须包含IP地址（不能是localhost或无效地址）
            try {
              const urlObj = new URL(rtspUri);
              const hostname = urlObj.hostname;

              // 排除本地地址和无效地址
              if (hostname === 'localhost' ||
                  hostname === '127.0.0.1' ||
                  hostname === '0.0.0.0' ||
                  !hostname.includes('.')) {
                console.warn(`[VideoPreview] ⚠️ 端口 ${port} 返回无效的RTSP主机:`, hostname);
                continue;
              }

              console.log(`[VideoPreview] ✅ 端口 ${port} 验证通过，RTSP地址有效`);
            } catch (e) {
              console.warn(`[VideoPreview] ⚠️ 端口 ${port} RTSP地址解析失败:`, e);
              continue;
            }

            // 验证3：可选 - 快速测试RTSP连接（TCP握手）
            // 🎯 修复：TCP探测失败不跳过该地址，可能是防火墙阻止了探测但RTSP实际可用
            const isRtspReachable = await testRtspConnection(rtspUri);
            if (!isRtspReachable) {
              console.warn(`[VideoPreview] ⚠️ 端口 ${port} RTSP地址TCP连接测试失败，但仍尝试使用:`, rtspUri);
              // 不再 continue，继续使用此地址（TCP探测不可靠，可能被防火墙拦截）
            }

            rtspUrl = rtspUri;
            verifiedPort = port;  // 🎯 记录验证成功的端口
            console.log('[VideoPreview] ✅ ONVIF获取RTSP流地址成功:', rtspUrl);
            console.log('[VideoPreview] ✅ 验证通过的端口:', verifiedPort);

            // 🎯 重要：尊重ONVIF返回的RTSP地址格式，不强制添加认证
            // ONVIF返回的地址可能已经包含认证，也可能是免密访问
            const hasAuthInUrl = rtspUrl.includes('@');
            if (hasAuthInUrl) {
              console.log('[VideoPreview] ℹ️ ONVIF返回的RTSP URL已包含认证信息');
            } else if (sourceData?.username || sourceData?.password) {
              // 🎯 修复：ONVIF返回的URL通常不含认证，需要手动注入用户名密码
              const username = sourceData.username || 'admin';
              const password = sourceData.password || '';
              rtspUrl = rtspUrl.replace('rtsp://', `rtsp://${username}:${password}@`);
              console.log('[VideoPreview] ✅ 已注入认证信息到ONVIF返回的RTSP URL:', username, '***');
            } else {
              console.log('[VideoPreview] ℹ️ ONVIF返回的RTSP URL无认证信息，尝试免密访问');
            }

            onvifSuccess = true;

            // 🎯 缓存成功的设备配置
            const deviceKey = `${ip}:${verifiedPort}`;
            const deviceConfig = {
              ip,
              port: verifiedPort,
              rtspUrl,
              timestamp: Date.now(),
              username: sourceData?.username,
              password: sourceData?.password ? '***' : '' // 不存储真实密码，仅标记存在
            };
            setCachedDeviceConfig(deviceKey, deviceConfig);
            console.log('[VideoPreview] 设备配置已缓存:', deviceKey);

            // 🎯 自动注册到PTZ设备管理器
            await registerCameraToDeviceManager({
              id: sourceData?.id || `${ip}:${verifiedPort}`,
              ip,
              port: verifiedPort,
              rtspUrl,
              username: sourceData?.username,
              password: sourceData?.password,
              name: sourceData?.name || `ONVIF Camera ${ip}`
            });

            break;
          }
        } catch (e) {
          console.warn(`[VideoPreview] ONVIF端口 ${port} 失败:`, e.message || e);

          // 🎯 智能错误分类：区分网络错误和认证错误
          if (e.message && (e.message.includes('timeout') || e.message.includes('ECONNREFUSED'))) {
            console.log(`[VideoPreview] 端口 ${port} 无响应，继续尝试下一个端口`);
          } else if (e.message && (e.message.includes('auth') || e.message.toLowerCase().includes('unauthorized'))) {
            console.warn(`[VideoPreview] 端口 ${port} 认证失败，用户名/密码可能错误`);
          } else {
            console.log(`[VideoPreview] 端口 ${port} 其他错误，继续尝试下一个端口`);
          }
        }
      }
    } // 结束 if (!onvifSuccess) 块

      // 如果ONVIF获取失败，尝试使用常见的RTSP地址模板
      if (!onvifSuccess) {
        console.warn('[VideoPreview] ⚠️ ONVIF所有端口均失败，回退到RTSP地址模板');

        // 🎯 关键修复：如果用户已经提供了有效的RTSP地址，不要覆盖它
        if (rtspUrl && rtspUrl.startsWith('rtsp://')) {
          // 🎯 应用标准化处理以优化RTSP URL
          rtspUrl = normalizeRtspUrl(rtspUrl, sourceData);
          console.log('[VideoPreview] ✅ 用户已提供RTSP地址，保持使用:', rtspUrl);
          ElMessage.success({
            message: `继续使用用户提供的RTSP地址`,
            duration: 2000
          });
        } else {
          // 显示更详细的错误提示
          ElMessage.warning({
            message: 'ONVIF协议获取失败，将尝试常见RTSP地址模板。\n\n建议：\n1. 确认设备支持ONVIF协议\n2. 检查用户名/密码是否正确\n3. 在摄像机Web界面启用ONVIF服务\n4. 或手动输入RTSP地址',
            duration: 8000,
            showClose: true
          });

          // 🎯 新增：先尝试智能验证 RTSP 地址
          try {
            const { invoke } = await import('@tauri-apps/api/core');
            console.log('[VideoPreview] 🔍 开始智能 RTSP 地址验证...');

            let verifiedUrl = null;
            try {
              verifiedUrl = await invoke('try_multiple_rtsp_templates_cmd', {
                ip: ip,
                brand: sourceData?.brand || null
              });
            } catch (err) {
              console.warn('[VideoPreview] 智能验证失败，回退到模板:', err);
              verifiedUrl = null;
            }

            if (verifiedUrl) {
              console.log('[VideoPreview] ✅ 智能验证成功，使用地址:', verifiedUrl);
              rtspUrl = verifiedUrl;
            } else {
              console.log('[VideoPreview] ⚠️ 智能验证失败，使用传统模板');
              rtspUrl = await tryRtspTemplates(ip, sourceData?.username, sourceData?.password, sourceData);
            }
          } catch (e) {
            console.error('[VideoPreview] RTSP 验证异常:', e);
            rtspUrl = await tryRtspTemplates(ip, sourceData?.username, sourceData?.password, sourceData);
          }
        }

        if (rtspUrl) {
          console.log('[VideoPreview] ✅ 最终使用的 RTSP 地址:', rtspUrl);
        } else {
          // 🎯 提供手动输入RTSP地址的选项
          console.log('[VideoPreview] 📝 ONVIF和RTSP模板均失败，提供手动配置选项');

          // 显示消息提示用户可以手动输入RTSP地址
          const userRtspInput = await new Promise(async (resolve) => {
            // 创建一个简单的用户输入界面（在实际实现中，您可能需要一个更优雅的UI组件）
            console.log('[VideoPreview] 用户可以在此处手动输入RTSP地址');

            // 实际应用中，您可以使用ElMessageBox或自定义对话框
            // 但现在我们尝试使用通用RTSP模板作为替代方案
            try {
              const genericRtspUrl = await tryGenericRtspTemplates(ip, sourceData);
              resolve(genericRtspUrl);
            } catch (e) {
              console.log('[VideoPreview] 通用RTSP模板也失败了');
              resolve(null);
            }
          });

          if (userRtspInput && userRtspInput.startsWith('rtsp://')) {
            rtspUrl = userRtspInput;
            console.log('[VideoPreview] ✅ 使用用户手动输入的RTSP地址:', rtspUrl);
          } else {
            throw new Error('ONVIF获取失败且RTSP模板也无法生成地址');
          }
        }
      }
    }

    if (!rtspUrl) {
      throw new Error('未提供视频流地址（RTSP或ONVIF服务地址）');
    }

    // 🎯 ONVIF/RTSP解析完成后检查：组件是否仍然有效
    if (isStale()) { console.log(`[VideoPreview] gen:${myGeneration} 已过期(ONVIF解析后)`); return; }

    // 🎯 参考eb4项目：检查连接状态，如果正在后台连接中，等待完成
    // 🎯 修复：克隆源（isClone）跳过此检查，因为克隆源有独立的 RTSP 会话，
    //    不会收到原始源的 reload-preview 事件，等待会导致永久黑屏
    const isClone = sourceData?.isClone === true;
    if (!isClone && (sourceData?.loading || sourceData?.connectionStatus === 'connecting')) {
      console.log('[VideoPreview] ⏳ 信号源正在后台连接中，等待ONVIF/RTSP解析完成...')

      // 🎯 监听重载事件，自动重新加载
      const reloadHandler = (event) => {
        if (event.detail.sourceId === props.sourceId) {
          console.log('[VideoPreview] 🔄 收到重载事件，重新加载视频流...')
          window.removeEventListener('reload-preview', reloadHandler)

          // 延迟后重新调用本函数
          setTimeout(() => {
            startNetworkCamera(sourceData)
          }, 500)
        }
      }

      window.addEventListener('reload-preview', reloadHandler)

      // 显示加载提示
      ElMessage.info({
        message: '正在连接网络摄像机...',
        duration: 3000
      })

      return  // 🎯 提前返回，不继续播放
    }

    console.log('[VideoPreview] 尝试加载视频流:', rtspUrl);

    // 🎯 新增：如果用户手动输入了RTSP地址，先进行验证
    const isUserProvided = sourceData?.streamUrl && sourceData.streamUrl.startsWith('rtsp://');
    if (isUserProvided) {
      console.log('[VideoPreview] 🔍 检测到用户输入的RTSP地址，开始验证...');

      // 显示加载提示
      ElMessage.info({
        message: '正在验证RTSP地址...',
        duration: 2000
      });

      try {
        const validationResult = await validateUserRtspUrl(rtspUrl, sourceData);

        if (!validationResult.valid) {
          console.error('[VideoPreview] ❌ RTSP地址验证失败:', validationResult.error);
          ElMessage.error({
            message: `RTSP地址验证失败：${validationResult.error}\n\n请检查：\n1. 地址格式是否正确\n2. 网络连接是否正常\n3. 用户名密码是否正确`,
            duration: 8000,
            showClose: true
          });
          videoLoading.value = false;
          videoError.value = validationResult.error;
          return; // 直接返回，不继续播放
        }

        // 如果有警告，显示给用户
        if (validationResult.warning) {
          console.warn('[VideoPreview] ⚠️ RTSP地址验证警告:', validationResult.warning);
          ElMessage.warning({
            message: validationResult.warning,
            duration: 5000,
            showClose: true
          });
        }

        console.log('[VideoPreview] ✅ RTSP地址验证通过');
      } catch (e) {
        console.error('[VideoPreview] ❌ RTSP地址验证过程出错:', e);
        // 验证过程出错，不阻止播放，但记录日志
        ElMessage.warning({
          message: 'RTSP地址验证过程出现异常，将尝试直接播放',
          duration: 3000
        });
      }
    }

    // 尝试使用 Tauri API 代理RTSP流
    try {
      const { invoke } = await import('@tauri-apps/api/core');

      // 🎯 关键修复：验证 URL 格式，确保不是 ONVIF 服务端点
      if (/^https?:\/\/[^/]+\/onvif\//i.test(rtspUrl)) {
        console.error('[VideoPreview] ❌ 无法使用 ONVIF 服务端点作为 RTSP 流地址:', rtspUrl);
        console.warn('[VideoPreview] ⚠️ 提示：请手动输入正确的 RTSP 地址');
        ElMessage.error({
          message: `ONVIF解析失败，无法获取RTSP流地址。请参考以下故障排除指南后重试：\n1. 确认摄像头ONVIF功能已启用\n2. 检查用户名和密码是否正确\n3. 确认网络连接正常\n4. 验证ONVIF端口设置是否正确\n5. 确认摄像头型号支持ONVIF协议\n6. 确认摄像头在线且运行正常\n\n请重新添加信号源并输入正确的RTSP地址。`,
          duration: 10000, // 延长显示时间以便用户阅读
          showClose: true
        });
        return;  // 🎯 直接返回，不继续尝试播放
      }

      // 🎯 使用 ZLMediaKit 处理 RTSP 流
      await ensureZLMediaKitRunning(invoke);

      // 🎯 ZLMediaKit启动后检查：组件是否仍然有效
      if (isStale()) { console.log(`[VideoPreview] gen:${myGeneration} 已过期(ZLM启动后)`); return; }

      // 尝试启动RTSP代理
      // 🎯 关键修复：优先使用克隆源的 originalStreamId，复用预览区域的RTSP代理
      let streamId;
      if (sourceData?.originalStreamId) {
        // 克隆源，使用原始streamId复用已有的RTSP代理
        streamId = sourceData.originalStreamId;
        console.log('[VideoPreview] 克隆源检测到，复用原始streamId:', streamId);
      } else {
        // 原始源，生成新的streamId
        streamId = sourceData?.id ? `camera_${sourceData.id.split('_').pop()}` : `camera_${Date.now()}`;
        console.log('[VideoPreview] 原始源，生成新streamId:', streamId);
      }

      console.log('[VideoPreview] 启动RTSP代理:', rtspUrl);
      console.log('[VideoPreview] 使用streamId:', streamId);
      console.log('[VideoPreview] 源数据认证信息:', {
        needAuth: sourceData?.needAuth,
        username: sourceData?.username ? '***' : '空',
        password: sourceData?.password ? '***' : '空'
      });

      // 🎯 重要：智能处理RTSP地址（补全端口 + 条件注入认证）
      let finalRtspUrl = rtspUrl;

      // 🎯 步骤1：补全端口号（如果缺失）
      // rtsp://192.168.5.163/live/av0 -> rtsp://192.168.5.163:554/live/av0
      const urlWithoutAuth = rtspUrl.replace(/rtsp:\/\/[^@]*@/, 'rtsp://');
      const hostPart = urlWithoutAuth.split('/')[2] || '';
      const hasPort = /:\d+/.test(hostPart);

      if (!hasPort) {
        // 在主机名后添加默认端口554
        finalRtspUrl = rtspUrl.replace(/(rtsp:\/\/[^:/]+)(\/)/, '$1:554$2');
        console.log('[VideoPreview] ✅ 已补全默认端口554:', finalRtspUrl);
      }

      // 🎯 步骤2：条件注入认证信息
      const hasAuthInUrl = finalRtspUrl.includes('@');
      if (hasAuthInUrl) {
        console.log('[VideoPreview] ℹ️ RTSP URL已包含认证信息，保持不变');
      } else if (sourceData?.protocol === 'onvif' && (sourceData?.username || sourceData?.password)) {
        // ONVIF协议：只要有凭据就注入认证（ONVIF设备通常需要认证）
        const username = sourceData.username || 'admin';
        const password = sourceData.password || '';
        finalRtspUrl = finalRtspUrl.replace('rtsp://', `rtsp://${username}:${password}@`);
        console.log('[VideoPreview] ✅ ONVIF协议：已注入认证信息:', username, '***');
      } else if (sourceData?.protocol === 'rtsp' && sourceData?.needAuth && (sourceData?.username || sourceData?.password)) {
        // RTSP协议：只有明确标记需要认证(needAuth=true)时才注入
        const username = sourceData.username || 'admin';
        const password = sourceData.password || '';
        finalRtspUrl = finalRtspUrl.replace('rtsp://', `rtsp://${username}:${password}@`);
        console.log('[VideoPreview] ✅ RTSP协议：已注入认证信息(needAuth=true):', username, '***');
      } else {
        // 免密访问或用户未提供凭据或未标记需要认证
        console.log('[VideoPreview] ℹ️ RTSP URL无认证信息，尝试免密访问');
      }

      // 🎯 使用 ZLMediaKit 处理 RTSP 流
      console.log('[VideoPreview] 🚀 使用ZLMediaKit处理RTSP流...');

      // 🎯 移除重复的 ensureZLMediaKitRunning 调用（已在上方调用过）

      // 准备代理选项（包含认证信息）
      const proxyOptions = {};
      if (sourceData?.username) {
        proxyOptions.username = sourceData.username;
      }
      if (sourceData?.password) {
        proxyOptions.password = sourceData.password;
      }

      // 🎯 启动 RTSP 代理（使用新版 proxy_network_stream 命令）
      let proxyResult;
      try {
        const result = await invoke('proxy_network_stream', {
          streamUrl: finalRtspUrl,
          streamId: streamId,
          streamType: 'NetworkCamera',
          options: {
            username: sourceData?.username,
            password: sourceData?.password,
            enableRetry: true
          }
        });

        // 将新版返回格式映射为旧版格式，保持兼容性
        proxyResult = {
          success: true,
          streamId: result.id,
          streamUrl: result.flv_url,
          flvUrl: result.flv_url,
          wsUrl: result.ws_flv_url,
          wsFlvUrl: result.ws_flv_url,
          rtspUrl: `rtsp://127.0.0.1:554/live/${result.id}`,
          hlsUrl: `http://127.0.0.1:801/live/${result.id}/hls.m3u8`,
          webrtcUrl: result.webrtc_url,
          status: result.status,
          backend: 'ZLMediaKit',
          playMode: 'webrtc'
        };

        // 🎯 proxy_network_stream 返回后检查：组件是否仍然有效
        if (isStale()) {
          console.log(`[VideoPreview] gen:${myGeneration} 已过期(proxy返回后)，放弃后续播放`);
          return;
        }
      } catch (err) {
        console.error('[VideoPreview] ZLMediaKit代理启动失败:', err);

        let errorMsg = 'RTSP流代理启动失败';
        if (typeof err === 'string') {
          if (err.includes('连接') || err.includes('connect')) {
            errorMsg = '无法连接到RTSP流，请检查地址和网络连接';
          } else {
            errorMsg = err;
          }
        }

        ElMessage.error({
          message: `${errorMsg}\n\n原始错误: ${err}`,
          duration: 8000,
          showClose: true
        });

        videoLoading.value = false;
        return;
      }

      // 检查代理结果是否有效
      if (!proxyResult) {
        console.error('[VideoPreview] ❌ ZLMediaKit代理未返回有效结果');
        videoLoading.value = false;
        videoError.value = 'RTSP代理启动失败';
        return;
      }

      console.log('[VideoPreview] ZLMediaKit代理返回结果:', JSON.stringify(proxyResult, null, 2));

      // 🎯 优化：优先使用 WebRTC（延迟 <200ms），其次 WebSocket-FLV，最后 HTTP-FLV
      const webrtcUrl = proxyResult.webrtcUrl || proxyResult.webrtc_url;
      const wsFlvUrl = proxyResult.wsFlvUrl || proxyResult.ws_flv_url;
      const httpFlvUrl = proxyResult.flvUrl || proxyResult.flv_url;

      // 🎯 优先使用 WebRTC 播放器：只要有 webrtcUrl 就使用 WebRTC
      // WebRTC 延迟最低（<200ms），是实时视频的最佳选择
      let selectedUrl = null;
      let playMode = 'flv';

      if (webrtcUrl) {
        selectedUrl = webrtcUrl;
        playMode = 'webrtc';
        console.log('[VideoPreview] 🚀 使用 WebRTC 模式，延迟最低 (<200ms)');
      } else if (wsFlvUrl) {
        selectedUrl = wsFlvUrl;
        playMode = 'ws-flv';
        console.log('[VideoPreview] 使用 WebSocket-FLV 模式，较低延迟');
      } else if (httpFlvUrl) {
        selectedUrl = httpFlvUrl;
        playMode = 'http-flv';
        console.log('[VideoPreview] 使用 HTTP-FLV 模式');
      }

      // 🎯 等待 FLV 流就绪（ZLMediaKit 需要时间准备流）
      if ((playMode === 'http-flv' || playMode === 'ws-flv') && selectedUrl) {
        console.log('[VideoPreview] ⏳ 等待 FLV 流就绪（0.8秒）...');
        ElMessage.info({
          message: '正在等待视频流就绪...',
          duration: 1000
        });
        // ZLMediaKit 需要时间准备流和转换格式（2s→0.8s）
        await new Promise(resolve => setTimeout(resolve, 800));

        // 🎯 FLV等待后检查
        if (isStale()) { console.log(`[VideoPreview] gen:${myGeneration} 已过期(FLV等待后)`); return; }

        console.log('[VideoPreview] FLV 流等待完成，准备初始化播放器');
      }

      // 🎯 初始化锁，防止并发初始化导致竞态条件
      let isFlvInitializing = false;
      let currentFlvUrl = '';
      let flvRetryCount = 0;  // 重试计数器，保持跨调用状态
      const FLV_MAX_RETRIES = 5;  // 最大重试次数增加到5次
      const FLV_INITIAL_RETRY_DELAY = 1500; // 初始重试延迟1.5秒，给流更多时间准备

      // Initialize FLV Player function
      async function initializeFlvPlayer(flvUrl) {
        // 🎯 竞态条件保护：如果正在初始化或URL相同，则跳过
        if (isFlvInitializing) {
          console.warn('[VideoPreview] ⚠️ FLV播放器正在初始化中，跳过重复调用')
          return
        }

        if (currentFlvUrl === flvUrl && videoRef.value?._flvPlayer) {
          console.warn('[VideoPreview] ⚠️ 相同URL的播放器已存在，跳过重复初始化')
          return
        }

        // 设置初始化锁
        isFlvInitializing = true
        currentFlvUrl = flvUrl

        try {
          // 🎯 关键修复：在初始化前检查并重置视频元素状态
          if (videoRef.value && videoRef.value.error) {
            console.log('[VideoPreview] 检测到视频元素错误状态，正在重置...')
            videoRef.value.pause()
            videoRef.value.src = ''
            videoRef.value.load()
            // 等待重置完成
            await new Promise(resolve => setTimeout(resolve, 200));
          }

          // 先清理现有的播放器
          cleanupFlvPlayer();

          const flvPlayer = flvjs.createPlayer({
            type: 'flv',
            url: flvUrl,
            isLive: true,
            hasAudio: true,
            hasVideo: true,
          }, {
            // 🎯 低延迟优化配置（与 useRtspPlayer.js 保持一致）
            enableWorker: true,                 // 开启Worker减轻主线程压力
            enableStashBuffer: true,
            stashInitialSize: 128,              // 减小初始缓冲，降低延迟（384→128）
            lazyLoad: false,
            lazyLoadMaxDuration: 0,
            deferLoadAfterSourceOpen: false,
            // 自动清理策略
            autoCleanupSourceBuffer: true,
            autoCleanupMaxBackwardDuration: 1,   // 缩短清理间隔（3→1秒）
            autoCleanupMinBackwardDuration: 0.5, // 最小保留时长（1→0.5秒）
            // 直播同步配置
            liveSyncDuration: 0.15,             // 直播同步阈值（0.3→0.15秒）
            liveSyncDurationCount: 2,
            liveBufferLatencyChasing: true,      // 启用缓冲延迟追赶
            liveBufferLatencyChasingOnPaused: false, // 暂停时不追赶，避免seek冲突
            maxBufferLength: 1.5,               // 限制最大缓冲1.5秒（3→1.5）
            minBufferLength: 0.1,               // 最小缓冲0.1秒（0.3→0.1）
            // 音频同步
            fixAudioTimestampGap: true,
            accurateSync: true,
            audioTimeGap: 0.2,
            maxAudioFrames: 3,
            accurateSeek: false,
            statisticsInfoReportInterval: 1000
          });

          videoRef.value._flvPlayer = flvPlayer;  // 🎯 保存播放器实例

          // ======================================================
          // 🎯 时序兜底：flvPlayer 已创建，立即尝试注册
          // ======================================================
          if (!isRegistered.value && props.sourceId && videoRef.value) {
            console.log(`[VideoPreview] FLV播放器已创建，时序兜底触发注册: ${props.sourceId}`);
            nextTick(() => {
              if (props.index === 0) {
                registerMasterVideo(videoRef.value, props.videoSource || props.sourceId);
              } else {
                registerSlaveVideo(videoRef.value, props.index, props.videoSource || props.sourceId);
              }
              isRegistered.value = true
              lastRegisteredSourceId = props.sourceId
            });
          }

          flvPlayer.attachMediaElement(videoRef.value);

          // 🎯 监听错误事件
          flvPlayer.on(flvjs.Events.ERROR, async (errorType, errorDetail, errorInfo) => {
            console.error('[VideoPreview] FLV播放错误:', errorType, errorDetail, errorInfo)

            // 🎯 关键修复：忽略播放器销毁过程中的错误
            if (isComponentDestroyed.value) {
              console.log('[VideoPreview] ℹ️ 组件已销毁，忽略错误')
              return
            }

            // 🎯 检测编解码器不支持错误
            if (errorDetail?.message?.includes('CodecUnsupported') ||
                errorInfo?.info?.includes('Unsupported codec') ||
                errorInfo?.info?.includes('codec in video frame')) {
              console.error('[VideoPreview] ❌ 编解码器不支持错误')
              console.warn('[VideoPreview] 提示：当前视频流的编解码器格式不被浏览器支持')
              ElMessage.warning({
                message: `视频流编解码器不支持，可能的原因：\n1. 摄像头使用了H.265/HEVC编码，浏览器不支持\n2. 视频编码格式超出浏览器支持范围\n3. 音频编码格式不兼容\n\n建议：尝试切换摄像头码流设置为H.264编码，或联系管理员调整摄像头编码参数。`,
                duration: 10000,
                showClose: true
              })
              videoLoading.value = false;
              videoError.value = '视频编解码器不支持'
              return
            }

            // 🎯 关键修复：处理FLV格式不支持错误（流可能还未准备好）
            if (errorType === 'MediaError' && errorDetail === 'FormatUnsupported') {
              console.warn('[VideoPreview] ⚠️ FLV格式不支持，可能是流还未准备好')

              // 释放初始化锁允许重试
              isFlvInitializing = false

              // 计算重试延迟（使用递增延迟，给流更多时间准备）
              if (flvRetryCount < FLV_MAX_RETRIES) {
                flvRetryCount++;
                // 🎯 关键修复：使用递增延迟，初始1.5秒
                const retryDelay = FLV_INITIAL_RETRY_DELAY + (flvRetryCount - 1) * 1000;
                console.warn(`[VideoPreview] FLV流未准备好，第${flvRetryCount}次重试（延迟${retryDelay}ms）...`);

                if (videoRef.value && !isComponentDestroyed.value) {
                  // 清理旧播放器
                  cleanupFlvPlayer();
                  // 延迟后重新创建播放器
                  setTimeout(() => {
                    if (!isComponentDestroyed.value) {
                      // 🎯 尝试回退到 WebRTC（如果可用）
                      if (webrtcUrl && window.ZLMediaKitWebRTCPlayer && flvRetryCount === 1) {
                        console.log('[VideoPreview] 🔁 首次 FLV 失败，尝试回退到 WebRTC');
                        // 使用 WebRTC 播放
                        const webrtcPlayer = new window.ZLMediaKitWebRTCPlayer();
                        videoRef.value._webrtcPlayer = webrtcPlayer;
                        webrtcPlayer.play(webrtcUrl, videoRef.value).then(() => {
                          console.log('[VideoPreview] WebRTC 回退播放成功');
                          // 注册到同步系统
                          if (!isRegistered.value && props.sourceId && videoRef.value) {
                            registerSlaveVideo(videoRef.value, props.index, props.videoSource || props.sourceId);
                            isRegistered.value = true;
                          }
                        }).catch(webrtcErr => {
                          console.error('[VideoPreview] WebRTC 回退也失败，继续 FLV 重试:', webrtcErr);
                          initializeFlvPlayer(flvUrl);
                        });
                      } else {
                        initializeFlvPlayer(flvUrl);
                      }
                    }
                  }, retryDelay);
                }
                return;
              } 
                console.error('[VideoPreview] ❌ 达到最大重试次数，FLV流仍然不可用');
                videoLoading.value = false;
                videoError.value = '视频流未准备好，请检查摄像头连接';
                ElMessage.error('视频流未准备好，请检查摄像头连接');
                return;
              
            }

            // 🎯 关键修复：遇到网络错误时尝试重新加载，最多重试5次
            if (errorType === 'NetworkError' && flvRetryCount < FLV_MAX_RETRIES) {
              // 释放初始化锁允许重试
              isFlvInitializing = false

              flvRetryCount++;
              const delay = Math.min(1000 * Math.pow(2, flvRetryCount - 1), 5000); // 指数退避
              console.warn(`[VideoPreview] 网络错误，第${flvRetryCount}次重试（延迟${delay}ms）...`);

              setTimeout(() => {
                if (videoRef.value && !isComponentDestroyed.value) {
                  // 重新创建播放器
                  initializeFlvPlayer(flvUrl);
                }
              }, delay);
            } else if (flvRetryCount >= FLV_MAX_RETRIES) {
              console.error('[VideoPreview] 达到最大重试次数，停止重试');
              videoLoading.value = false;
              videoError.value = `视频加载失败，已重试${FLV_MAX_RETRIES}次`;
              ElMessage.error('视频加载失败，请手动刷新后重试');
            }
          });

          // 监听播放准备就绪事件
          flvPlayer.on(flvjs.Events.LOAD_START, () => {
            console.log('[VideoPreview] FLV播放器开始加载');
            videoLoading.value = false;
          });

          flvPlayer.on(flvjs.Events.METADATA_ARRIVED, (metadata) => {
            console.log('[VideoPreview] FLV元数据到达:', metadata);
          });

          flvPlayer.on(flvjs.Events.STATISTICS_INFO, (stat) => {
            // console.log('[VideoPreview] FLV统计信息:', stat);
          });

// 开始加载
           try {
             // 🎯 再次检查视频元素状态
             if (videoRef.value && videoRef.value.error) {
               console.error('[VideoPreview] ❌ 视频元素仍处于错误状态，取消加载');
               videoError.value = '视频元素错误';
               return;
             }

             flvPlayer.load();
            console.log('[VideoPreview] FLV播放器加载完成');

            // 🎯 自动注册 PTZ 设备（在视频加载成功后）
            if (props.videoSource?.type === 'networkCamera' && !ptzDeviceId.value) {
              console.log('[VideoPreview] 视频加载成功，自动尝试注册PTZ设备...');
              tryRegisterCamera().then(success => {
                if (success) {
                  console.log('[VideoPreview] PTZ设备自动注册成功，画面手势控制可用');
                } else {
                  console.log('[VideoPreview] PTZ设备自动注册失败，画面手势控制不可用');
                }
              });
            }

            // 🎯 尝试播放并处理 AbortError
            try {
              const playPromise = flvPlayer.play();
              if (playPromise && playPromise.then) {
                playPromise.then(() => {
                  console.log('[VideoPreview] ✅ FLV播放已启动，启动追帧定时器');
                  // 🎯 播放成功后启动 chase-to-live 和卡顿检测
                  startChaseToLive(videoRef.value);
                }).catch(error => {
                   // 🎯 关键修复：忽略 AbortError（由暂停触发），不记录为错误
                   if (error.name === 'AbortError') {
                     console.log('[VideoPreview] ℹ️ 播放被暂停中断（正常流程）');
                   } else {
                     console.error('[VideoPreview] FLV播放启动失败:', error);
                     videoError.value = '播放启动失败: ' + error.message;
                   }
                 });
               } else {
                 // playPromise 不是 Promise 的情况，直接启动追帧
                 console.log('[VideoPreview] ✅ FLV播放已启动（同步），启动追帧定时器');
                 startChaseToLive(videoRef.value);
               }
             } catch (error) {
               console.error('[VideoPreview] FLV播放调用异常:', error);
             }
           } catch (error) {
             console.error('[VideoPreview] FLV播放器加载失败:', error);
             videoError.value = '播放器加载失败';
           } finally {
             // 🎯 释放初始化锁（延迟释放确保播放器稳定）
             setTimeout(() => {
               isFlvInitializing = false;
               console.log('[VideoPreview] FLV播放器初始化锁已释放');
             }, 300);
           }
         } catch (error) {
           console.error('[VideoPreview] FLV播放器创建失败:', error);
           videoError.value = '播放器创建失败';
           setTimeout(() => {
             isFlvInitializing = false;
           }, 300);
         }
      }

      if (selectedUrl) {
        console.log('[VideoPreview] 使用代理后的流 URL:', selectedUrl);
        console.log('[VideoPreview] 播放模式:', playMode);
        console.log('[VideoPreview] 代理返回结果:', JSON.stringify(proxyResult, null, 2));

        // 🎯 优先使用 WebRTC 播放器（如果支持且可用）
        console.log('[VideoPreview] WebRTC 检查:', {
          playMode: playMode,
          hasWebRTCPlayer: !!window.ZLMediaKitWebRTCPlayer,
          webrtcUrl: !!webrtcUrl
        });

        // 如果 WebRTC URL 存在但播放器未加载，显示警告
        if (webrtcUrl && !window.ZLMediaKitWebRTCPlayer) {
          console.warn('[VideoPreview] ⚠️ WebRTC URL 可用但播放器未加载，回退到 FLV');
          ElMessage.warning('WebRTC 播放器未加载，将使用 FLV 模式（延迟较高）');
        }

        if (playMode === 'webrtc' && window.ZLMediaKitWebRTCPlayer) {
          console.log('[VideoPreview] 🚀 创建 WebRTC 播放器...');

          // 如果已有播放器实例，先清理
          if (videoRef.value._webrtcPlayer) {
            try {
              await videoRef.value._webrtcPlayer.destroy();
            } catch (e) {
              console.warn('[VideoPreview] WebRTC播放器销毁失败:', e);
            }
          }

          // 创建 WebRTC 播放器
          const webrtcPlayer = new window.ZLMediaKitWebRTCPlayer();
          videoRef.value._webrtcPlayer = webrtcPlayer;

          try {
            await webrtcPlayer.play(selectedUrl, videoRef.value);
            console.log('[VideoPreview] WebRTC 播放器启动成功');

            // 🎯 关键修复：WebRTC 播放器创建成功后，立即注册到同步系统
            // 避免 Slave 注册时找不到 Master 的问题
            if (!isRegistered.value && props.sourceId && videoRef.value) {
              console.log(`[VideoPreview] WebRTC播放器已创建，触发注册: ${props.sourceId}`);
              if (props.index === 0) {
                registerMasterVideo(videoRef.value, props.videoSource || props.sourceId);
              } else {
                registerSlaveVideo(videoRef.value, props.index, props.videoSource || props.sourceId);
              }
              isRegistered.value = true;
              lastRegisteredSourceId = props.sourceId;
            }
          } catch (error) {
            console.error('[VideoPreview] WebRTC 播放失败，回退到 FLV:', error);
            // 6.3 统一降级目标为 FLV，并在 FLV 失败时展示统一提示
            try {
              await initializeFlvPlayer(httpFlvUrl || wsFlvUrl);
            } catch (flvError) {
              console.error('[VideoPreview] FLV 降级也失败:', flvError);
              ElMessage.error('投屏失败：媒体服务异常，请联系管理员');
            }
          }
        } else {
          // 使用 FLV 播放器
          await initializeFlvPlayer(selectedUrl);
        }
      } else if (rtspUrl && (rtspUrl.startsWith('http') || rtspUrl.startsWith('ws'))) {
        // 如果代理失败但是HTTP/WS流，直接播放
        videoRef.value.src = rtspUrl;
        videoRef.value.load();
        videoRef.value.play().catch(err => {
          console.warn('[VideoPreview] HTTP流播放失败:', err);
        });
      } else if (rtspUrl) {
        // RTSP 地址非空，走代理分支，给一个加载提示（正常流程，非错误）
        console.warn('[VideoPreview] RTSP流需要通过后端代理转换');
        ElMessage.warning({
          message: 'RTSP流加载中，请等待后端代理转换...',
          duration: 3000
        });
      } else {
        // 🚨 真正无有效流地址：rtspUrl 为空 且 flvUrl 也为空，给用户明确提示
        const errorMsg = '未获取到有效的视频流地址。请检查：\n' +
          '1. ONVIF/RTSP 地址是否正确\n' +
          '2. 网络摄像机是否在线\n' +
          '3. 用户名/密码是否正确（如需认证）';
        ElMessage.error({ message: errorMsg, duration: 6000, showClose: true });
        console.error('[VideoPreview] ❌ 无法获取视频流地址:', {
          protocol: sourceData?.protocol,
          rtspUrl, onvifUrl: sourceData?.onvifUrl, cameraIp: sourceData?.cameraIp
        });
      }

      videoLoading.value = false;

      // 🎯 兜底注册机制：确保网络摄像头无论使用哪种播放器都能注册到同步系统
      // 参考本地摄像头的 onloadedmetadata 回调机制
      if (!isRegistered.value && props.sourceId && videoRef.value) {
        // 检查是否有有效的视频源
        const hasFlvPlayer = videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function';
        const hasWebrtcPlayer = videoRef.value._webrtcPlayer && typeof videoRef.value._webrtcPlayer.destroy === 'function';
        const hasVideoSource = videoRef.value.src || videoRef.value.srcObject || hasFlvPlayer || hasWebrtcPlayer;

        if (hasVideoSource) {
          console.log(`[VideoPreview] 网络摄像头兜底注册触发: ${props.sourceId}, index: ${props.index}`);
          if (props.index === 0) {
            registerMasterVideo(videoRef.value, props.videoSource || props.sourceId);
          } else {
            registerSlaveVideo(videoRef.value, props.index, props.videoSource || props.sourceId);
          }
          isRegistered.value = true;
          lastRegisteredSourceId = props.sourceId;
        } else {
          console.log(`[VideoPreview] 网络摄像头暂无源，延迟1秒后重试注册: ${props.sourceId}`);
          // 延迟重试，给播放器初始化留出时间
          setTimeout(() => {
            if (!isRegistered.value && props.sourceId && videoRef.value) {
              const hasFlv = videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function';
              const hasWebrtc = videoRef.value._webrtcPlayer && typeof videoRef.value._webrtcPlayer.destroy === 'function';
              if (videoRef.value.src || videoRef.value.srcObject || hasFlv || hasWebrtc) {
                console.log(`[VideoPreview] 网络摄像头延迟注册成功: ${props.sourceId}`);
                if (props.index === 0) {
                  registerMasterVideo(videoRef.value, props.videoSource || props.sourceId);
                } else {
                  registerSlaveVideo(videoRef.value, props.index, props.videoSource || props.sourceId);
                }
                isRegistered.value = true;
                lastRegisteredSourceId = props.sourceId;
              }
            }
          }, 1000);
        }
      }

      // 🎯 捕获 Tauri API 调用失败
    } catch (apiError) {
      console.error('[VideoPreview] Tauri API调用失败:', apiError);
      videoLoading.value = false;
      videoError.value = `网络摄像头加载失败: ${apiError.message}`;
      ElMessage.error(`网络摄像头加载失败: ${apiError.message}`);
    }

  } catch (error) {
    console.error('[VideoPreview] 启动网络摄像头失败:', error);
    videoLoading.value = false;
    videoError.value = `网络摄像头启动失败: ${error.message}`;
    ElMessage.error(`网络摄像头启动失败: ${error.message}`);
  }
}

// 开始/停止录制
function sanitizeFileName(name) {
  return String(name || 'preview').replace(/[\\/:*?"<>|]/g, '_').replace(/\s+/g, '_').slice(0, 80);
}

function toggleRecording() {
  if (isRecording.value) {
    stopRecording();
  } else {
    startRecording();
  }
}

async function startRecording() {
  if (!stream.value) {
    ElMessage.warning('没有视频流');
    return;
  }

  try {
    const captureStream = videoRef.value.captureStream ?
      videoRef.value.captureStream() : stream.value;

    if (!captureStream) {
      ElMessage.error('无法获取视频流');
      return;
    }

    // 为录制功能添加异常保护
    try {
      mediaRecorder = new MediaRecorder(captureStream, {
        mimeType: 'video/webm;codecs=vp9'
      });
    } catch (e) {
      console.error('创建MediaRecorder失败:', e);
      ElMessage.error('无法创建录制器，可能是不支持的视频格式');
      return;
    }

    recordedChunks = [];

    // 添加异常处理
    try {
      mediaRecorder.ondataavailable = (event) => {
        if (event.data && event.data.size > 0) {
          recordedChunks.push(event.data);
        }
      };

      mediaRecorder.onstop = () => {
        try {
          const blob = new Blob(recordedChunks, { type: 'video/webm' });
          const url = URL.createObjectURL(blob);
          const a = document.createElement('a');
          const sourceName = props.videoSource?.name || sourceType.value || `预览${props.index}`;
          const timestamp = new Date().toISOString().replace(/[:.]/g, '-');
          a.href = url;
          a.download = `${timestamp}_${sanitizeFileName(sourceName)}.webm`;
          a.click();
          URL.revokeObjectURL(url);
          ElMessage.success('录制已保存');
        } catch (e) {
          console.error('保存录制文件失败:', e);
          ElMessage.error('录制文件保存失败');
        }
      };
    } catch (e) {
      console.error('设置MediaRecorder事件处理器失败:', e);
      ElMessage.error('录制功能初始化失败');
      return;
    }

    try {
      mediaRecorder.start(1000);
      isRecording.value = true;
      isRecordingPaused.value = false;
      recordingStartTime = Date.now();
      updateRecordingTime();

      emit('recordingChanged', { index: props.index, recording: true });
      ElMessage.success('开始录制');
    } catch (e) {
      console.error('开始录制失败:', e);
      ElMessage.error('开始录制失败：' + e.message);
    }
  } catch (error) {
    console.error('开始录制时发生错误:', error);
    ElMessage.error('开始录制失败：' + error.message);
  }
}

async function stopRecording() {
  try {
    if (mediaRecorder && mediaRecorder.state !== 'inactive') {
      mediaRecorder.stop();
      isRecording.value = false;
      isRecordingPaused.value = false;
      emit('recordingChanged', { index: props.index, recording: false });
      ElMessage.success('录制已停止，文件已保存');
    }
  } catch (error) {
    console.error('停止录制失败:', error);
    ElMessage.error('停止录制失败：' + error.message);
  }
}

function updateRecordingTime() {
  if (isRecording.value && recordingStartTime) {
    const elapsed = Date.now() - recordingStartTime;
    const hours = Math.floor(elapsed / 3600000);
    const minutes = Math.floor((elapsed % 3600000) / 60000);
    const seconds = Math.floor((elapsed % 60000) / 1000);
    recordingTime.value = `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
    setTimeout(updateRecordingTime, 1000);
  }
}

// 双击画布事件
const onCanvasDoubleClick = () => {
  emit('canvasDoubleClick', props.index);
};

// ========== 播放控制功能 ==========
// 播放/暂停切换
const togglePlayPause = () => {
  if (!videoRef.value) {return;}

  if (videoRef.value.paused) {
    videoRef.value.play();
    isPaused.value = false;
  } else {
    videoRef.value.pause();
    isPaused.value = true;
  }
};

// 改变播放速度
const changePlaybackRate = (rate) => {
  if (!videoRef.value) {return;}
  videoRef.value.playbackRate = rate;
  playbackRate.value = rate;
};

// 格式化时间显示
const formatTime = (seconds) => {
  if (!seconds || isNaN(seconds)) {return '00:00';}

  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
};

// 进度条输入事件（拖动中）
const onProgressInput = (value) => {
  isDragging = true;
  if (videoRef.value && videoRef.value.duration) {
    const currentTime = (value / 100) * videoRef.value.duration;
    videoRef.value.currentTime = currentTime;
  }
};

// 进度条改变事件（拖动结束）
const onProgressChange = (value) => {
  isDragging = false;
  if (videoRef.value && videoRef.value.duration) {
    const currentTime = (value / 100) * videoRef.value.duration;
    videoRef.value.currentTime = currentTime;
  }
};

// 更新进度条
const updateProgress = () => {
  if (videoRef.value && videoRef.value.duration && !isDragging) {
    progress.value = (videoRef.value.currentTime / videoRef.value.duration) * 100;
  }
  progressAnimationId = requestAnimationFrame(updateProgress);
};

// 启动进度条更新
updateProgress();

// ========== 批注功能 ==========
const initializeAnnotationCanvas = () => {
  if (!annotationCanvasRef.value) {return;}

  const canvas = annotationCanvasRef.value;
  const container = canvas.parentElement;
  if (!container) {return;}

  canvas.width = container.clientWidth;
  canvas.height = container.clientHeight;
  annotationCtx = canvas.getContext('2d');
};

const startAnnotation = (event) => {
  if (!annotationCtx) {return;}
  isAnnotationDrawing = true;
  lastAnnotationPos = { x: event.offsetX, y: event.offsetY };
};

const drawAnnotation = (event) => {
  if (!isAnnotationDrawing || !annotationCtx) {return;}

  const ctx = annotationCtx;
  const currentPos = { x: event.offsetX, y: event.offsetY };

  if (props.annotationBrushType === 'eraser') {
    ctx.globalCompositeOperation = 'destination-out';
    ctx.strokeStyle = 'rgba(0, 0, 0, 1)';
    ctx.lineWidth = props.annotationBrushSize * 3;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    ctx.beginPath();
    ctx.moveTo(lastAnnotationPos.x, lastAnnotationPos.y);
    ctx.lineTo(currentPos.x, currentPos.y);
    ctx.stroke();
    ctx.globalCompositeOperation = 'source-over';
  } else if (props.annotationBrushType === 'highlighter') {
    ctx.globalAlpha = 0.3;
    ctx.strokeStyle = props.annotationColor;
    ctx.lineWidth = props.annotationBrushSize * 2;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    ctx.beginPath();
    ctx.moveTo(lastAnnotationPos.x, lastAnnotationPos.y);
    ctx.lineTo(currentPos.x, currentPos.y);
    ctx.stroke();
    ctx.globalAlpha = 1.0;
  } else {
    ctx.strokeStyle = props.annotationColor;
    ctx.lineWidth = props.annotationBrushSize;
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';

    ctx.beginPath();
    ctx.moveTo(lastAnnotationPos.x, lastAnnotationPos.y);
    ctx.lineTo(currentPos.x, currentPos.y);
    ctx.stroke();
  }

  lastAnnotationPos = currentPos;
};

const stopAnnotation = () => {
  isAnnotationDrawing = false;
};

const clearAnnotation = () => {
  if (!annotationCtx || !annotationCanvasRef.value) {return;}
  annotationCtx.clearRect(0, 0, annotationCanvasRef.value.width, annotationCanvasRef.value.height);
};

const saveAnnotation = () => {
  if (!annotationCanvasRef.value) {return;}
  const link = document.createElement('a');
  link.download = `annotation_${props.index}_${Date.now()}.png`;
  link.href = annotationCanvasRef.value.toDataURL('image/png');
  link.click();
  ElMessage.success('批注已保存');
};

// 清理
function cleanup() {
  // 🎯 清理帧共享监听器
  const sd = props.videoSource || {};
  if (sd._canvasUnlisten) {
    sd._canvasUnlisten();
    sd._canvasUnlisten = null;
    console.log('[VideoPreview] 帧共享监听已清理');
  }

  // 🎯 清理 FLV 播放器
  cleanupFlvPlayer();

  // 🎯 清理手机 WiFi 投屏流监听
  if (_mobileCastStreamListener) {
    window.removeEventListener('mobileCast-stream-ready', _mobileCastStreamListener);
    _mobileCastStreamListener = null;
  }

  // 清理媒体流
  if (stream.value) {
    if (_sharedCameraKey) {
      // 共享摄像头流：不直接 stop track，由 releaseSharedCameraStream 引用计数管理
      // stream.value 可能是 clone 也可能是原始流（clone 失败时降级），统一不 stop
      console.log('[VideoPreview] 跳过 stop 共享摄像头流 track，交由引用计数管理');
    } else {
      // 非共享流（screen 等）：直接 stop
      stream.value.getTracks().forEach(track => track.stop());
    }
    stream.value = null;
  }

  // 🎯 释放全局共享摄像头流引用
  if (_sharedCameraKey) {
    releaseSharedCameraStream(_sharedCameraKey);
    _sharedCameraKey = null;
  }

  // 清理录制
  if (mediaRecorder && mediaRecorder.state !== 'inactive') {
    mediaRecorder.stop();
  }

  console.log('[VideoPreview] 清理完成');
}

// 🎯 手机 WiFi 投屏 MSE 播放器 — 独立 WebSocket 连接（支持 JPEG 和 WebM 模式）
let _mobileCastPlayer = null;
let _mobileCastLoadingTimer = null;
let _mobileCastReadyFired = false;
let _mobileCastStreamListener = null;

// 初始化手机 WiFi 投屏 MSE 流（独立 WebSocket 连接，自动识别 JPEG/WebM 模式）
async function initMobileCastMsePlayer(source) {
  if (!source) {return;}
  const sourceId = source.id;
  const videoEl = videoRef.value;
  if (!videoEl) {
    console.warn('[VideoPreview] videoRef 未就绪，重试');
    setTimeout(() => initMobileCastMsePlayer(source), 100);
    return;
  }

  // 🎯 关键修复：从 source.properties 中获取 wsPlayUrl
  const wsPlayUrl = source.properties?.wsPlayUrl || source.properties?.ws_play_url || source.url || '';
  if (!wsPlayUrl) {
    console.warn('[VideoPreview] mobileCast 源缺少 wsPlayUrl:', source);
    videoLoading.value = false;
    return;
  }

  console.log('[VideoPreview] 初始化独立 MSE 播放器:', sourceId, 'mode:', source.type);

  // 🎯 重置 MSE 就绪标志
  _mobileCastReadyFired = false;

  // 🎯 显示加载状态
  videoLoading.value = true;
  videoError.value = null;

  // 清理旧的 MSE 播放器
  if (_mobileCastPlayer) {
    try { _mobileCastPlayer.stop(); } catch (e) {
      console.warn('[VideoPreview] 清理旧 MSE 播放器失败:', e?.message);
    }
    _mobileCastPlayer = null;
  }

  try {
    const player = createMseCastPlayer(videoEl, wsPlayUrl);

    player.on('ready', (info) => {
      console.log('[VideoPreview] MSE 播放器就绪, mode:', info?.mode || 'webm', 'sourceId:', sourceId);
      // 🎯 关键修复：就绪后清除加载状态，设置标志防止 video 元素事件覆盖
      _mobileCastReadyFired = true;
      videoLoading.value = false;
      // 清除超时定时器
      if (_mobileCastLoadingTimer) {
        clearTimeout(_mobileCastLoadingTimer);
        _mobileCastLoadingTimer = null;
      }
    });

    player.on('waiting', (data) => {
      console.log('[VideoPreview] 等待手机端推流:', data?.message || data);
      // waiting 状态保持 loading
      videoLoading.value = true;
    });

    player.on('error', (err) => {
      console.error('[VideoPreview] MSE 播放失败:', err?.message || err);
      videoLoading.value = false;
      videoError.value = '手机投屏连接失败';
      if (_mobileCastLoadingTimer) {
        clearTimeout(_mobileCastLoadingTimer);
        _mobileCastLoadingTimer = null;
      }
    });

    player.on('ended', () => {
      console.log('[VideoPreview] 流已结束:', sourceId);
      videoLoading.value = false;
      if (_mobileCastLoadingTimer) {
        clearTimeout(_mobileCastLoadingTimer);
        _mobileCastLoadingTimer = null;
      }
    });

    _mobileCastPlayer = player;
    await player.start();
    console.log('[VideoPreview] MSE 播放器已启动:', sourceId);

    // 🎯 兜底：8秒后如果还在加载，强制清除（防止 ready 事件丢失）
    if (_mobileCastLoadingTimer) {clearTimeout(_mobileCastLoadingTimer);}
    _mobileCastLoadingTimer = setTimeout(() => {
      if (videoLoading.value) {
        console.warn('[VideoPreview] MSE 加载超时，强制清除 loading:', sourceId);
        videoLoading.value = false;
      }
    }, 8000);
  } catch (err) {
    console.error('[VideoPreview] 初始化 MSE 播放器失败:', err?.message || err);
    videoLoading.value = false;
    videoError.value = '手机投屏初始化失败';
  }
}

// 监听 annotationEnabled 变化，初始化画布
watch(() => props.annotationEnabled, (newVal) => {
  if (newVal) {
    nextTick(() => {
      initializeAnnotationCanvas();
    });
  }
});

// 🎯 记录上一次处理过的源 ID，避免 deep watch 导致的重复加载
let _lastProcessedSourceId = null;
let _lastProcessedStreamRef = null; // 用于跟踪 stream 对象引用变化

// 监听 videoSource 变化，根据源的类型加载对应的视频内容
watch(() => props.videoSource, async (newSource, oldSource) => {
  console.log('[VideoPreview] videoSource 变化:', {
    index: props.index,
    oldSource: oldSource?.id,
    newSource: newSource?.id,
    type: newSource?.type,
    isClone: newSource?.isClone,
    hasStream: !!newSource?.stream
  });

  if (!newSource) {
    console.log('[VideoPreview] videoSource 为空，跳过处理');
    _lastProcessedSourceId = null;
    _lastProcessedStreamRef = null;
    return;
  }

  const cameraTypes = ['camera', 'usb', 'localCamera', 'localDevice', 'remoteCamera', 'mrCamera', 'mobileCamera'];
  const isCameraSource = cameraTypes.includes(newSource.type);

  // 🎯 关键修复：对于摄像头类型，如果源 ID 没变且视频已经在播放同一个流，跳过重复加载
  // deep watch 会因对象内部属性变化反复触发，必须做去重
  if (isCameraSource) {
    const sameSourceId = _lastProcessedSourceId === newSource.id;
    const sameStreamRef = _lastProcessedStreamRef === newSource.stream;
    const alreadyPlaying = videoRef.value &&
      videoRef.value.srcObject === newSource.stream &&
      !videoRef.value.paused &&
      isUsableStream(newSource.stream);

    if (sameSourceId && sameStreamRef && alreadyPlaying) {
      console.log('[VideoPreview] 摄像头源未变化且已在播放，跳过重复加载:', newSource.id);
      return;
    }

    _lastProcessedSourceId = newSource.id;
    _lastProcessedStreamRef = newSource.stream;
  }

  // 根据源的类型加载对应的视频内容
  if (newSource.type === 'localVideo' && newSource.file) {
    console.log('[VideoPreview] 加载本地视频文件:', newSource.name);
    await setVideoFile(newSource.file, newSource.url);
  } else if (newSource.type === 'localVideo' && newSource.url) {
    console.log('[VideoPreview] 加载本地视频URL:', newSource.url);
    await setVideoFile(null, newSource.url);
  } else if (newSource.type === 'screen' && newSource.stream) {
    console.log('[VideoPreview] 加载屏幕共享流:', newSource.name);
    if (videoRef.value) {
      videoRef.value.srcObject = newSource.stream;
      videoRef.value.play();
      stream.value = newSource.stream;
    }
  } else if (isCameraSource && newSource.stream && isUsableStream(newSource.stream)) {
    // 🎯 修复：只有流可用时才直接使用
    console.log('[VideoPreview] 摄像头有可用流直接使用:', newSource.type, newSource.name);
    if (videoRef.value) {
      videoRef.value.srcObject = newSource.stream;
      videoRef.value.play().catch(err => {
        if (err?.name !== 'AbortError') {
          console.warn('[VideoPreview] 摄像头播放失败:', err);
        }
      });
      stream.value = newSource.stream;
    }
  } else if (isCameraSource && newSource.stream && !isUsableStream(newSource.stream)) {
    // 🎯 修复：流存在但已失效，重新获取
    console.log('[VideoPreview] 摄像头流已失效，重新获取:', newSource.type, newSource.name);
    await startUSBCamera(newSource);
  } else if (isCameraSource) {
    console.log('[VideoPreview] 启动摄像头:', newSource.type, newSource.name);
    await startUSBCamera(newSource);
  } else if (newSource.type === 'networkCamera') {
    console.log('[VideoPreview] 加载网络摄像头:', newSource.name);
    await startNetworkCamera(newSource);
  } else if (newSource.type === 'mobileCast') {
    console.log('[VideoPreview] 初始化手机 WiFi 投屏:', newSource.name);
    await initMobileCastMsePlayer(newSource);
  } else if (newSource.type === 'pdf' || newSource.type === 'ppt' || newSource.type === 'word') {
    console.log('[VideoPreview] 加载文档:', newSource.name);
    // 文档类型，暂时不处理，可以后续添加文档预览功能
  } else {
    console.warn('[VideoPreview] 未知的视频源类型:', newSource.type);
  }
}, { deep: true });

// 设置信号源类型
function setSourceType(type) {
  switch (type) {
    case 'usb':
      startUSBCamera();
      break;
    case 'local':
      ElMessage.info('请选择本地视频文件');
      break;
    case 'network':
      ElMessage.info('请配置网络摄像头地址');
      break;
    case 'remote':
      ElMessage.info('请配置远程桌面连接');
      break;
    default:
      startUSBCamera();
  }
}

// 设置本地视频文件
async function setVideoFile(file, blobUrl = null) {
  console.log('[VideoPreview.setVideoFile] 设置视频文件，index:', props.index, 'file:', file?.name, 'blobUrl:', blobUrl);

  // 🎯 设置加载状态
  videoLoading.value = true;
  videoError.value = null;

  // 等待videoRef准备好
  if (!videoRef.value) {
    await nextTick();
  }

  if (!file && !blobUrl || !videoRef.value) {
    console.warn('[VideoPreview.setVideoFile] file/blobUrl 或 videoRef 不存在');
    videoLoading.value = false;
    return;
  }

  // 停止之前的媒体流
  if (videoRef.value.srcObject) {
    videoRef.value.srcObject = null;
  }

  // 🎯 清除之前的视频源（添加竞态条件保护）
  if (videoRef.value.src) {
    // 检查是否有 FLV 播放器正在播放，避免中断 play() 调用
    const hasFlvPlayer = videoRef.value._flvPlayer && typeof videoRef.value._flvPlayer.destroy === 'function';
    if (!hasFlvPlayer || (videoRef.value._flvPlayer && videoRef.value._flvPlayer.isPlaying !== true)) {
      videoRef.value.pause();
    }
    videoRef.value.src = '';
  }

  // 🎯 关键修复：使用统一管理器管理 Blob URL
  // 如果 blobUrl 是从外部传入的，我们不应该释放它
  let url;
  if (blobUrl) {
    // 复用已有的 blob URL（确保预览和画布使用相同的源）
    url = blobUrl;
    console.log('[VideoPreview.setVideoFile] 复用已有 blob URL');
  } else {
    // 只有在没有提供 blobUrl 时才创建新的
    const { blobUrl: newUrl, fileId } = videoSourceManager.createBlobUrl(file);
    url = newUrl;
    // 保存 fileId 以便后续释放
    if (!videoRef.value._currentFileId) {
      videoRef.value._currentFileId = fileId;
    }
    console.log('[VideoPreview.setVideoFile] 创建新 blob URL');
  }

  // 🎯 关键修复：重置注册状态，等待 loadedmetadata 后再注册
  isRegistered.value = false;
  lastRegisteredSourceId = '';

  // 🎯 修复：确保视频元素尺寸正确设置
  const videoElement = videoRef.value;
  if (videoElement) {
    // 重置视频元素尺寸
    videoElement.style.width = '';
    videoElement.style.height = '';

    // 设置视频源
    videoElement.src = url;
    videoElement.load();

    // 🎯 音频路由：画布默认静音
    videoElement.muted = true;
    console.log('[VideoPreview.setVideoFile] 画布设置为静音');

    // 设置加载状态
    videoLoading.value = true;

    // 设置元数据加载完成后的回调
    videoElement.onloadedmetadata = () => {
      console.log('[VideoPreview] 视频元数据加载完成');

      // 🎯 关键修复：本地视频拖拽同步 - 使用 videoState 进行初始 seek
      // 当从预览区域拖拽本地视频到画布时，SourcePreviewBar 已捕获 videoState（含 currentTime）
      if (props.videoSource?.videoState && props.videoSource.type === 'localVideo') {
        const { currentTime, paused, playbackRate } = props.videoSource.videoState;
        if (currentTime && currentTime > 0) {
          console.log(`[VideoPreview.setVideoFile] 本地视频初始 seek: currentTime=${currentTime.toFixed(2)}s`);
          videoElement.currentTime = currentTime;
          if (playbackRate && playbackRate !== 1) {
            videoElement.playbackRate = playbackRate;
          }
        }
      }

      // 🎯 源视频本身就是暂停状态（如从预览区拖拽时是暂停的），画布视频保持暂停，不自动播
      //   —— 原先写在 play().then() 里属于"先播再暂停"，会闪一下并且此时 play 失败还会误报弹窗
      if (props.videoSource?.videoState?.paused && props.videoSource.type === 'localVideo') {
        isPaused.value = true;
        videoLoading.value = false;
        return;
      }

      // 尝试播放视频（被策略拦截时改为「任意点击后自动开播」，不再弹提示）
      playVideoSafely(videoElement, '视频');
    };

    // 设置播放事件处理
    videoElement.onplay = () => {
      console.log('[VideoPreview] 视频开始播放');
      isPaused.value = false;
      videoLoading.value = false;
    };

    // 设置暂停事件处理
    videoElement.onpause = () => {
      console.log('[VideoPreview] 视频暂停');
      isPaused.value = true;
    };

    // 设置错误事件处理
    videoElement.onerror = (event) => {
      console.error('[VideoPreview] 视频加载错误:', event);
      onVideoError(event);
    };

    // 设置缓冲事件处理
    videoElement.onwaiting = () => {
      console.log('[VideoPreview] 视频缓冲中');
      videoLoading.value = true;
    };

    videoElement.onstalled = () => {
      console.warn('[VideoPreview] 视频流停滞');
      videoLoading.value = true;
    };

    // 设置播放结束事件处理
    videoElement.onended = () => {
      console.log('[VideoPreview] 视频播放结束');
      isPaused.value = true;
    };
  }

  stream.value = null;

  // 🎯 不再手动注册，等待 onVideoLoadedMetadata 自然触发
  // registerVideoToSyncSystem(); // 删除这行，让事件自然触发
}

// 🎯 新增：清空视频源（用于布局切换时清理）
function clearVideoSource() {
  console.log('[VideoPreview.clearVideoSource] 清空视频源，index:', props.index);

  if (!videoRef.value) {
    console.warn('[VideoPreview.clearVideoSource] videoRef 不存在');
    return;
  }

  // 停止并清理媒体流
  if (videoRef.value.srcObject) {
    videoRef.value.srcObject = null;
  }

  // 🎯 使用统一管理器释放 Blob URL
  if (videoRef.value._currentFileId) {
    videoSourceManager.revokeBlobUrl(videoRef.value._currentFileId);
    videoRef.value._currentFileId = null;
    console.log('[VideoPreview.clearVideoSource] 释放 blob URL (通过管理器)');
  } else if (videoRef.value.src && videoRef.value.src.startsWith('blob:')) {
    // 兼容旧代码
    URL.revokeObjectURL(videoRef.value.src);
    console.log('[VideoPreview.clearVideoSource] 释放 blob URL (直接释放)');
  }

  // 清空视频源
  videoRef.value.src = '';
  videoRef.value.load();

  // 重置注册状态
  isRegistered.value = false;
  lastRegisteredSourceId = '';

  // 清理 FLV 播放器
  cleanupFlvPlayer();

  stream.value = null;

  console.log('[VideoPreview.clearVideoSource] 视频源已清空');
}

// 🎯 新增：清空视频源（用于布局切换时清理，不释放 blob URL）
function clearVideoSourceWithoutRevoke() {
  console.log('[VideoPreview.clearVideoSourceWithoutRevoke] 清空视频源（保留 blob URL），index:', props.index);

  if (!videoRef.value) {
    console.warn('[VideoPreview.clearVideoSourceWithoutRevoke] videoRef 不存在');
    return;
  }

  // 停止并清理媒体流
  if (videoRef.value.srcObject) {
    videoRef.value.srcObject = null;
  }

  // 🎯 不释放 blob URL，只清空 video 元素的 src
  if (videoRef.value.src && videoRef.value.src.startsWith('blob:')) {
    console.log('[VideoPreview.clearVideoSourceWithoutRevoke] 保留 blob URL:', videoRef.value.src);
  }

  // 清空 video 元素
  videoRef.value.src = '';
  videoRef.value.load();

  // 重置注册状态
  isRegistered.value = false;
  lastRegisteredSourceId = '';

  // 清理 FLV 播放器
  cleanupFlvPlayer();

  stream.value = null;

  console.log('[VideoPreview.clearVideoSourceWithoutRevoke] 视频源已清空（blob URL 保留）');
}

// 🎯 设置 ZLMediaKit 流 URL（FLV/WebRTC）
function setStreamUrl(streamUrl, zlStreamId = null, type = 'flv') {
  console.log('[VideoPreview.setStreamUrl] 设置流媒体 URL，index:', props.index, 'streamUrl:', streamUrl, 'type:', type);

  if (!streamUrl || !videoRef.value) {
    console.warn('[VideoPreview.setStreamUrl] streamUrl 或 videoRef 不存在');
    return;
  }

  // 停止并清理旧的播放器
  cleanupFlvPlayer();

  // 停止之前的媒体流
  if (videoRef.value.srcObject) {
    videoRef.value.srcObject = null;
  }



  // 🎯 使用统一管理器释放 Blob URL
  if (videoRef.value._currentFileId) {
    videoSourceManager.revokeBlobUrl(videoRef.value._currentFileId);
    videoRef.value._currentFileId = null;
  } else if (videoRef.value.src && videoRef.value.src.startsWith('blob:')) {
    URL.revokeObjectURL(videoRef.value.src);
  }

  // 重置注册状态
  isRegistered.value = false;

  // 根据类型选择播放方式
  if (type === 'flv' && streamUrl.includes('.flv')) {
    // 🎯 使用 FLV.js 播放 WebSocket-FLV 流
    initFlvPlayer(streamUrl);
    isStreaming.value = true;
    streamType.value = 'FLV';
    useNativeVideo.value = false;
  } else {
    // 🎯 使用原生 video 标签（适用于 HTTP-FLV 或其他格式）
    videoRef.value.src = streamUrl;
    videoRef.value.load();
    isStreaming.value = true;
    streamType.value = 'Native';
    useNativeVideo.value = true;
  }

  // 🎯 音频路由：画布默认静音
  videoRef.value.muted = true;
  console.log('[VideoPreview.setStreamUrl] 画布设置为静音');

  currentStreamUrl = streamUrl;
  stream.value = null;
  console.log('[VideoPreview.setStreamUrl] 流媒体 URL 设置完成:', streamUrl);

  // 🎯 关键修复：手动注册到视频同步系统
  registerVideoToSyncSystem();
}

// 🎯 初始化 FLV.js 播放器
function initFlvPlayer(streamUrl) {
  try {
    // 检查浏览器是否支持 FLV.js
    if (!flvjs.isSupported()) {
      console.warn('[VideoPreview] 浏览器不支持 FLV.js，回退到原生播放');
      videoRef.value.src = streamUrl;
      videoRef.value.load();
      useNativeVideo.value = true;
      return;
    }

    console.log('[VideoPreview] 初始化 FLV.js 播放器:', streamUrl);

    // 创建 FLV 播放器实例
    flvPlayer = flvjs.createPlayer({
      type: 'flv',
      url: streamUrl,
      isLive: false,  // 本地视频文件不是直播
      hasAudio: true,
      hasVideo: true,
    }, {
      enableWorker: true,              // 启用 Web Worker
      enableStashBuffer: false,        // 禁用缓存缓冲（降低延迟）
      stashInitialSize: 4096,           // 初始缓存大小 4KB
      lazyLoad: false,                 // 禁用延迟加载
      lazyLoadMaxDuration: 0,          // 不限制最大持续时间
      deferLoadAfterSourceOpen: false, // 不延迟加载
    });

    // 附加到 video 元素
    flvPlayer.attachMediaElement(videoRef.value);

    // 加载并播放
    flvPlayer.load();
    flvPlayer.play().then(() => {
      console.log('[VideoPreview] FLV 播放开始');
      streamConnected.value = true;
    }).catch(err => {
      console.error('[VideoPreview] FLV 播放失败:', err);
      streamConnected.value = false;
      // 回退到原生播放
      videoRef.value.src = streamUrl;
      videoRef.value.load();
      useNativeVideo.value = true;
    });

    // 监听事件
    flvPlayer.on(flvjs.Events.MEDIA_INFO, (mediaInfo) => {
      console.log('[VideoPreview] 媒体信息:', mediaInfo);
      streamConnected.value = true;
    });

    flvPlayer.on(flvjs.Events.STATISTICS_INFO, (stats) => {
      console.log('[VideoPreview] 统计信息:', stats);
    });

    flvPlayer.on(flvjs.Events.ERROR, (errorType, errorDetail, errorInfo) => {
      console.error('[VideoPreview] FLV 错误:', errorType, errorDetail, errorInfo);

      // 🎯 关键修复：忽略播放器销毁过程中的错误
      if (isComponentDestroyed.value) {
        console.log('[VideoPreview] ℹ️ 组件已销毁，忽略错误')
        return
      }

      // 🎯 检测编解码器不支持错误
      if (errorDetail?.message?.includes('CodecUnsupported') ||
          errorInfo?.info?.includes('Unsupported codec') ||
          errorInfo?.info?.includes('codec in video frame')) {
        console.error('[VideoPreview] ❌ 编解码器不支持错误')
        console.warn('[VideoPreview] 提示：当前视频流的编解码器格式不被浏览器支持')
        ElMessage.warning({
          message: `视频流编解码器不支持，可能的原因：\n1. 摄像头使用了H.265/HEVC编码，浏览器不支持\n2. 视频编码格式超出浏览器支持范围\n3. 音频编码格式不兼容\n\n建议：尝试切换摄像头码流设置为H.264编码，或联系管理员调整摄像头编码参数。`,
          duration: 10000,
          showClose: true
        })
        // 设置连接状态为失败
        streamConnected.value = false;
        return;
      }

      streamConnected.value = false;

      // 尝试重连
      setTimeout(() => {
        if (flvPlayer && !isComponentDestroyed.value) {
          try {
            flvPlayer.unload();
            flvPlayer.load();
            flvPlayer.play();
            console.log('[VideoPreview] FLV 重连成功');
            streamConnected.value = true;
          } catch (e) {
            console.error('[VideoPreview] FLV 重连失败:', e);
          }
        }
      }, 3000);
    });

  } catch (error) {
    console.error('[VideoPreview] 初始化 FLV 播放器失败:', error);
    // 回退到原生播放
    videoRef.value.src = streamUrl;
    videoRef.value.load();
    useNativeVideo.value = true;
  }
}

// 🎯 安全调用 flv.js 播放器方法（每个调用独立捕获异常，防止 flushStashedSamples 阻断后续清理）
function safeFlvCall(player, methodName, label) {
  if (!player) {return;}
  try {
    // 🎯 关键修复：检查播放器内部状态，避免调用已销毁对象的方法
    if (typeof player[methodName] === 'function' && !player.isDestroyed) {
      player[methodName]();
    }
  } catch (e) {
    // 🎯 静默处理 flv.js 已知的内部空指针错误（flushStashedSamples 等）
    const msg = e?._message || e?.message || '';
    if (msg.includes('flushStashedSamples') || msg.includes('null') || msg.includes('Cannot read properties of null')) {
      console.log(`[VideoPreview] ℹ️ ${label} ${methodName} 遇到 flv.js 内部错误，已忽略:`, msg);
    } else {
      console.warn(`[VideoPreview] ${label} ${methodName} 失败:`, e?.message || e);
    }
  }
}

// 🎯 清理 FLV 播放器
function cleanupFlvPlayer() {
  // 🎯 关键修复：清理追帧和卡顿检测定时器
  stopChaseToLive();

  // 🎯 内存优化：清理进度条动画
  if (progressAnimationId) {
    cancelAnimationFrame(progressAnimationId);
    progressAnimationId = null;
    console.log('[VideoPreview] 清理进度条动画');
  }

  // 清理 videoRef 中的播放器实例
  if (videoRef.value && videoRef.value._flvPlayer) {
    const player = videoRef.value._flvPlayer;
    console.log('[VideoPreview] 清理 videoRef 中的 FLV 播放器');
    safeFlvCall(player, 'stop', 'videoRef');
    safeFlvCall(player, 'pause', 'videoRef');
    safeFlvCall(player, 'unload', 'videoRef');
    safeFlvCall(player, 'detachMediaElement', 'videoRef');
    safeFlvCall(player, 'destroy', 'videoRef');
    videoRef.value._flvPlayer = null;
  }

  // 清理模块级别的播放器实例（兼容旧代码）
  if (flvPlayer) {
    console.log('[VideoPreview] 清理模块级别 FLV 播放器');
    safeFlvCall(flvPlayer, 'stop', 'module');
    safeFlvCall(flvPlayer, 'pause', 'module');
    safeFlvCall(flvPlayer, 'unload', 'module');
    safeFlvCall(flvPlayer, 'detachMediaElement', 'module');
    safeFlvCall(flvPlayer, 'destroy', 'module');
    flvPlayer = null;
  }

  isStreaming.value = false;
  streamConnected.value = false;

  // 清理 MediaLib/LowLatency 播放器
  if (videoRef.value && videoRef.value._lowLatencyPlayer) {
    console.log('[VideoPreview] 清理 LowLatency 播放器');
    try {
      videoRef.value._lowLatencyPlayer.destroy();
    } catch (e) {
      console.warn('[VideoPreview] 清理 LowLatency 播放器失败:', e);
    }
    videoRef.value._lowLatencyPlayer = null;
  }

  // 🎯 修复：清理 LowLatency 容器（div，用于挂载 MJPEG <img>）
  if (videoRef.value && videoRef.value._llp_canvas) {
    const container = videoRef.value._llp_canvas;
    if (container && container.parentNode) {
      container.parentNode.removeChild(container);
    }
    videoRef.value._llp_canvas = null;
  }

  // 🎯 内存优化：彻底清理 video 元素，防止 Detached HTMLVideoElement 泄漏
  if (videoRef.value) {
    console.log('[VideoPreview] 清理 video 元素资源');
    try {
      videoRef.value.pause();
    } catch (e) { /* 忽略暂停错误 */ }

    if (videoRef.value.src) {
      videoRef.value.src = '';
    }
    if (videoRef.value.srcObject) {
      // 不 stop track，共享流由 releaseSharedCameraStream 引用计数管理
      videoRef.value.srcObject = null;
    }

    try {
      videoRef.value.load();
    } catch (e) { /* 忽略加载错误 */ }

    videoRef.value._llp_canvas = null;
    videoRef.value._lowLatencyPlayer = null;
    videoRef.value._videoElement = null;
  }

  // 🎯 内存优化：清理 sourceData 中的播放器引用
  if (props.videoSource) {
    sourceStore.updateSource(props.sourceId, {
      _lowLatencyPlayer: null,
      _llp_canvas: null,
      _videoElement: null,
      _llpSessionId: null
    });
    console.log('[VideoPreview] 清理 sourceData 中的播放器引用');
  }
}

// ========== 同步更新方法 ==========
/**
 * 接收同步更新（已弃用）
 *
 * 注意：此方法已不再被调用。
 * 新架构使用 SyncStateReplicator 直接操作 DOM 视频元素进行同步。
 * 保留此方法仅为兼容性考虑。
 */
function onSyncUpdate(data) {
  try {
    const { currentTime, duration, isPlaying, percent, source } = data;

    if (!videoRef.value) {
      console.warn('[VideoPreview.onSyncUpdate] videoRef 不存在');
      return;
    }

    console.log(`[VideoPreview.onSyncUpdate] 画布 ${props.index} 收到同步数据:`, {
      currentTime: currentTime?.toFixed(2),
      duration: duration?.toFixed(2),
      isPlaying,
      source
    });

    // 同步时间点 - 优化：使用更智能的同步策略
    if (currentTime !== undefined && !isNaN(currentTime)) {
      const timeDiff = Math.abs(videoRef.value.currentTime - currentTime);

      // 根据当前视频源类型动态调整同步策略
      // 对于RTSP流（通常延迟较高），使用较宽松的同步策略
      const currentSrc = videoRef.value.src || (videoRef.value.srcObject ? 'srcObject' : (videoRef.value._flvPlayer ? 'flv' : 'unknown'));
      const isRtspStream = currentSrc.includes('rtsp') || currentSrc.includes('proxy') || currentSrc.includes('flv');

      // 对于RTSP代理流，使用更大的阈值以避免频繁跳转造成卡顿
      const syncThreshold = isRtspStream ? 0.8 : 0.2; // RTSP流使用0.8秒阈值，其他流使用0.2秒

      // 只在时间差大于阈值时才跳转，避免频繁操作
      if (timeDiff > syncThreshold) {
        console.log(`[VideoPreview.onSyncUpdate] 同步时间: ${videoRef.value.currentTime.toFixed(2)} -> ${currentTime.toFixed(2)}, 偏差: ${timeDiff.toFixed(2)}s, 阈值: ${syncThreshold}s, 源类型: ${currentSrc}`);

        // 使用 requestAnimationFrame 来平滑时间同步
        requestAnimationFrame(() => {
          try {
            videoRef.value.currentTime = currentTime;
          } catch (e) {
            console.warn('[VideoPreview.onSyncUpdate] 时间同步失败:', e);
          }
        });
      }
    }

    // 同步播放状态
    if (isPlaying !== undefined) {
      if (isPlaying && videoRef.value.paused) {
        videoRef.value.play().catch(err => {
          console.warn('[VideoPreview.onSyncUpdate] 播放失败:', err);
        });
        console.log(`[VideoPreview.onSyncUpdate] 同步播放状态: 播放`);
      } else if (!isPlaying && !videoRef.value.paused) {
        videoRef.value.pause();
        console.log(`[VideoPreview.onSyncUpdate] 同步播放状态: 暂停`);
      }
    }

  } catch (error) {
    console.error('[VideoPreview.onSyncUpdate] 同步更新失败:', error);
  }
}

// 暴露方法
defineExpose({
  useNativeVideo: readonly(useNativeVideo),
  refreshCamera: startUSBCamera,
  startRecording,
  stopRecording,
  isRecording: () => isRecording.value,
  isRecordingPaused: () => isRecordingPaused.value,
  setSourceType,
  setVideoFile,
  clearVideoSource, // 🎯 清空视频源（释放 blob URL）
  clearVideoSourceWithoutRevoke, // 🎯 清空视频源（保留 blob URL）
  setStreamUrl, // 🎯 新增：支持 ZLMediaKit 流
  setScreenStream: (screenStream) => {
    if (videoRef.value) {
      videoRef.value.srcObject = screenStream;
      videoRef.value.play();
    }
    stream.value = screenStream;
  },
  clearAnnotation,
  saveAnnotation,
  initializeAnnotationCanvas,
  onSyncUpdate,
  getCurrentTime: () => {
    // 获取当前视频播放时间（秒）
    return videoRef.value ? videoRef.value.currentTime : 0;
  },
  getVideoElement: () => videoRef.value,
  videoRef
});

// 🎯 组件卸载时清理播放器
onUnmounted(() => {
  console.log('[VideoPreview] 组件卸载，清理资源')
  isComponentDestroyed.value = true; // 设置组件销毁状态

  // 🎯 清理追帧和卡顿检测定时器
  stopChaseToLive();

  // 清理FLV播放器
  if (videoRef.value && videoRef.value._flvPlayer) {
    console.log('[VideoPreview] 销毁FLV播放器')
    // 🎯 关键修复：使用 safeFlvCall 独立捕获每个调用，防止 flushStashedSamples 阻断清理
    const player = videoRef.value._flvPlayer;
    safeFlvCall(player, 'stop', 'unmount');
    safeFlvCall(player, 'pause', 'unmount');
    safeFlvCall(player, 'unload', 'unmount');
    safeFlvCall(player, 'detachMediaElement', 'unmount');
    safeFlvCall(player, 'destroy', 'unmount');
    videoRef.value._flvPlayer = null
  }

  // 🎯 清理 WebRTC 播放器
  if (videoRef.value && videoRef.value._webrtcPlayer) {
    try {
      videoRef.value._webrtcPlayer.destroy();
    } catch (e) {
      console.warn('[VideoPreview] 清理WebRTC播放器失败:', e);
    }
    videoRef.value._webrtcPlayer = null;
  }

  // 清理进度条动画
  if (progressAnimationId) {
    cancelAnimationFrame(progressAnimationId);
    progressAnimationId = null;
  }

  // 清理录制资源
  if (mediaRecorder && mediaRecorder.state !== 'inactive') {
    try {
      mediaRecorder.stop();
    } catch (e) {
      console.warn('[VideoPreview] 停止录制器时出错:', e);
    }
  }

  // 清理 LowLatency 播放器
  if (videoRef.value && videoRef.value._lowLatencyPlayer) {
    try {
      videoRef.value._lowLatencyPlayer.destroy();
    } catch (e) {
      console.warn('[VideoPreview] 清理LowLatency播放器失败:', e);
    }
    videoRef.value._lowLatencyPlayer = null;
  }

  // 🎯 修复：清理 LowLatency 容器（div）
  if (videoRef.value && videoRef.value._llp_canvas) {
    const container = videoRef.value._llp_canvas;
    if (container && container.parentNode) {
      container.parentNode.removeChild(container);
    }
    videoRef.value._llp_canvas = null;
    videoRef.value.style.display = '';
  }

  // 断开视频流引用（不 stop track，共享流由引用计数管理）
  if (videoRef.value && videoRef.value.srcObject) {
    videoRef.value.srcObject = null;
  }
})
</script>

<style lang="scss" scoped>
.video-preview {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100%;
  width: 100%;
  min-height: 100px;
  background: #000;
  border-radius: 0;
  overflow: hidden;
  pointer-events: auto;
}

.video-preview > :deep(.ptz-video-control) {
  flex: 1;
  min-height: 0;
}

.video-container {
  flex: 1;
  position: relative;
  background: #000;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100px;  // 🎯 修复：避免父容器无高度时画布没画面
  min-width: 0;
  width: 100%;
  height: 100%;
  // 确保能接收拖曳事件
  pointer-events: auto;

  .video-element {
    width: 100%;        // 🎯 修复：使用 100% 填充容器
    height: 100%;       // 🎯 修复：使用 100% 填充容器
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    display: block;
    // 🎯 修复：确保视频元素有明确的尺寸
    min-width: 1px;
    min-height: 1px;
    // 🎯 修复：添加背景色以便调试
    background-color: #000;
    // video 元素不阻止拖曳事件
    pointer-events: none;
    // 🎯 修复：优化渲染性能
    transform: translateZ(0);
    will-change: transform;
  }

  // AI 抠像画布（覆盖视频）
  .segmentation-canvas {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    z-index: 5;
    pointer-events: none;

    // 目标人锁定选择模式：准星光标 + 高亮边框
    &.target-picking {
      cursor: crosshair;
      outline: 2px solid #ffd04b;
      outline-offset: -2px;
      pointer-events: auto;
    }
  }

  .segmentation-hidden {
    position: absolute;
    top: 0;
    left: 0;
    width: 1px;
    height: 1px;
    visibility: hidden;
    pointer-events: none;
    opacity: 0;
  }

  // 🎯 目标人锁定交互入口（AI 抠像重识别）
  .target-lock-bar {
    position: absolute;
    top: 10px;
    right: 10px;
    z-index: 7;
    display: flex;
    align-items: center;
    gap: 6px;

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

      &:hover {
        background: rgba(64, 158, 255, 1);
      }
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

      &:hover {
        background: rgba(103, 194, 58, 1);
      }
    }
  }

  // AI 抠像切换按钮
  .segmentation-toggle-btn {
    position: absolute;
    top: 8px;
    left: 8px;
    z-index: 50;
    pointer-events: auto;
    display: flex;
    gap: 6px;
    align-items: center;
  }

  // 🎯 视频加载状态
  .video-loading {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.7);
    z-index: 20;

    .loading-spinner {
      width: 40px;
      height: 40px;
      border: 4px solid rgba(255, 255, 255, 0.3);
      border-top-color: #fff;
      border-radius: 50%;
      animation: spin 1s linear infinite;
    }

    .loading-text {
      margin-top: 16px;
      color: #fff;
      font-size: 14px;
    }
  }

  // 🎯 视频错误状态
  .video-error {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.8);
    z-index: 20;

    .error-icon {
      font-size: 48px;
      margin-bottom: 16px;
    }

    .error-text {
      color: #fff;
      font-size: 16px;
      text-align: center;
      padding: 0 20px;
    }
  }

  .recording-indicator {
    position: absolute;
    top: 10px;
    right: 10px;
    background: rgba(230, 57, 70, 0.9);
    color: white;
    padding: 6px 12px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    z-index: 10;

    .rec-dot {
      width: 10px;
      height: 10px;
      background: #fff;
      border-radius: 50%;
      animation: pulse 1s infinite;
    }
  }

  // 字幕叠加层
  .subtitle-overlay {
    position: absolute;
    bottom: 60px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(0, 0, 0, 0.5); // 更透明的背景
    color: white;
    padding: 8px 20px; // 减小内边距
    border-radius: 6px;
    font-size: 18px;
    line-height: 1.5;
    text-align: center;
    max-width: 85%; // 调整宽度
    width: auto; // 宽度自适应
    min-width: 180px; // 最小宽度
    z-index: 15;
    pointer-events: none;
    height: auto; // 高度自适应

    .subtitle-text {
      word-wrap: break-word;
      white-space: pre-wrap;
    }
  }

  // 🎯 流媒体状态指示器
  .streaming-indicator {
    position: absolute;
    top: 10px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(40, 167, 69, 0.9);
    color: white;
    padding: 6px 12px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    z-index: 10;
    transition: all 0.3s;

    .stream-dot {
      width: 8px;
      height: 8px;
      background: rgba(255, 255, 255, 0.5);
      border-radius: 50%;
      animation: pulse 1.5s infinite;

      &.connected {
        background: #28a745;
        animation: none;
      }
    }
  }

  // PTZ 控制按钮
  .ptz-toggle-btn {
    position: absolute;
    top: 10px;
    right: 10px;
    width: 40px;
    height: 40px;
    background: rgba(76, 201, 240, 0.9);
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    z-index: 50;
    transition: all 0.2s;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.3);

    &:hover {
      background: rgba(76, 201, 240, 1);
      transform: scale(1.1);
    }

    &:active {
      transform: scale(0.95);
    }

    .ptz-icon {
      font-size: 20px;
    }
  }

  .annotation-canvas {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    z-index: 5;
    cursor: crosshair;
    pointer-events: auto;
  }
}

.control-bar {
  background: #1B263B;
  padding: 12px;
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  min-height: 60px;

  .stream-info {
    display: flex;
    gap: 8px;
    flex-shrink: 0;
  }

  .playback-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    flex: 1;

    .time-display {
      color: #fff;
      font-size: 14px;
      font-family: monospace;
      min-width: 100px;
      text-align: center;
    }

    .progress-slider {
      flex: 1;
      min-width: 200px;
      max-width: 400px;

      :deep(.el-slider__runway) {
        background-color: rgba(255, 255, 255, 0.3);
      }

      :deep(.el-slider__bar) {
        background-color: #409EFF;
      }

      :deep(.el-slider__button) {
        border-color: #409EFF;
      }
    }
  }

  .record-controls {
    flex-shrink: 0;
  }
}

@keyframes pulse {

  0%,
  100% {
    opacity: 1;
  }

  50% {
    opacity: 0.5;
  }
}

@keyframes spin {
  0% {
    transform: rotate(0deg);
  }

  100% {
    transform: rotate(360deg);
  }
}
</style>
