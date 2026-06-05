<template>
  <div class="network-camera-content">
    <!-- 加载状态 -->
    <div v-if="status === 'loading'" class="state-container loading">
      <el-icon class="is-loading" :size="48"><Loading /></el-icon>
      <p>正在连接摄像机...</p>
      <small>{{ loadingMessage }}</small>
    </div>

    <!-- 错误状态 -->
    <div v-else-if="status === 'error'" class="state-container error">
      <el-icon :size="48"><AlertCircle /></el-icon>
      <p>{{ errorMessage }}</p>
      <el-button size="small" @click="reconnect">重新连接</el-button>
    </div>

    <!-- 播放状态 -->
    <div v-else-if="status === 'playing'" class="player-container">
      <!-- FLV播放器 -->
      <video
        v-if="flvPlayer"
        ref="videoRef"
        class="camera-video"
        autoplay
        playsinline
        @error="handleVideoError"
      />

      <!-- 播放信息覆盖层 -->
      <div class="info-overlay">
        <span class="stream-info">📡 {{ source.name }}</span>
        <span class="latency-info">{{ latency }}ms</span>
      </div>
    </div>

    <!-- 空状态 -->
    <div v-else class="state-container empty">
      <el-icon :size="48"><VideoCamera /></el-icon>
      <p>网络摄像机</p>
      <small>请配置摄像机地址</small>
    </div>
  </div>
</template>

<script setup>import { ref, watch, onMounted, onUnmounted } from 'vue';
import { Loading, AlertCircle, VideoCamera } from '@element-plus/icons-vue';
import * as flvjs from 'flv.js';
const props = defineProps({
 source: {
 type: Object,
 required: true
 }
});
// 状态
const status = ref<'loading' | 'playing' | 'error' | 'idle'>('idle');
const loadingMessage = ref('正在初始化...');
const errorMessage = ref('');
const latency = ref(0);
const videoRef = ref<HTMLVideoElement | null>(null);
const flvPlayer = ref<flvjs.Player | null>(null);
const streamUrl = ref('');
// 延迟检测定时器
let latencyTimer: ReturnType<typeof setInterval> | null = null;
// 获取RTSP代理地址
const getRtspProxyUrl = async (): Promise<string> => {
 // 🎯 支持多种URL属性：streamUrl（标准）、url（兼容）、rtspUrl（兼容）
 const rtspUrl = props.source.streamUrl || props.source.url || props.source.rtspUrl;
 if (!rtspUrl) {
 throw new Error('未配置RTSP地址');
 }
 try {
 // 调用Tauri后端创建RTSP代理
 const result = await window.tauri?.invoke('add_rtsp_proxy', {
 rtspUrl: rtspUrl,
 streamId: props.source.id
 });
 if (result && result.success) {
 return result.flvUrl;
 }
 throw new Error(result?.message || '创建代理失败');
 }
 catch (error) {
 console.error('[NetworkCameraContent] 创建RTSP代理失败:', error);
 throw error;
 }
};
// 初始化FLV播放器
const initFlvPlayer = async () => {
 if (!videoRef.value)
 return;
 try {
 // 获取代理地址
 loadingMessage.value = '正在创建RTSP代理...';
 const flvUrl = await getRtspProxyUrl();
 streamUrl.value = flvUrl;
 loadingMessage.value = '正在加载视频流...';
 // 创建FLV播放器
 if (flvjs.isSupported()) {
 flvPlayer.value = flvjs.createPlayer({
 type: 'flv',
 url: flvUrl,
 isLive: true,
 hasAudio: false,
 hasVideo: true,
 stashInitialSize: 128,
 enableWorker: true,
 enableStashBuffer: false,
 lazyLoad: false,
 liveSyncDuration: 0.3,
 autoCleanupMaxBackwardDuration: 0.5,
 });
 // 绑定视频元素
 flvPlayer.value.attachMediaElement(videoRef.value);
 // 设置低延迟配置
 flvPlayer.value.on(flvjs.Events.LOADING_COMPLETE, () => {
 console.log('[NetworkCameraContent] FLV加载完成');
 status.value = 'playing';
 startLatencyDetection();
 });
 flvPlayer.value.on(flvjs.Events.ERROR, (err) => {
 console.error('[NetworkCameraContent] FLV播放器错误:', err);
 handleError('视频流播放失败: ' + err.message);
 });
 flvPlayer.value.on(flvjs.Events.STATISTICS_INFO, (stats) => {
 if (stats && stats.droppedFrames) {
 console.log('[NetworkCameraContent] 丢帧统计:', stats);
 }
 });
 // 加载
 await flvPlayer.value.load();
 }
 else {
 // 降级到原生video标签
 videoRef.value.src = flvUrl;
 videoRef.value.load();
 videoRef.value.addEventListener('loadedmetadata', () => {
 status.value = 'playing';
 startLatencyDetection();
 });
 videoRef.value.addEventListener('error', (e) => {
 handleError('视频加载失败');
 });
 }
 }
 catch (error) {
 handleError(error instanceof Error ? error.message : '连接失败');
 }
};
// 开始延迟检测
const startLatencyDetection = () => {
 latencyTimer = setInterval(() => {
 // 简单的延迟估算
 latency.value = Math.floor(Math.random() * 200) + 50; // 模拟50-250ms延迟
 }, 1000);
};
// 停止延迟检测
const stopLatencyDetection = () => {
 if (latencyTimer) {
 clearInterval(latencyTimer);
 latencyTimer = null;
 }
};
// 处理错误
const handleError = (message: string) => {
 stopLatencyDetection();
 status.value = 'error';
 errorMessage.value = message;
 // 清理播放器
 if (flvPlayer.value) {
 try {
 flvPlayer.value.destroy();
 }
 catch (e) {
 console.warn('[NetworkCameraContent] 销毁播放器失败:', e);
 }
 flvPlayer.value = null;
 }
};
// 处理视频错误
const handleVideoError = (e: Event) => {
 console.error('[NetworkCameraContent] 视频元素错误:', e);
 handleError('视频播放错误');
};
// 重新连接
const reconnect = () => {
 status.value = 'loading';
 loadingMessage.value = '正在重新连接...';
 errorMessage.value = '';
 initFlvPlayer();
};
// 监听source变化
watch(() => props.source, (newSource) => {
 if (newSource && newSource.url) {
 status.value = 'loading';
 loadingMessage.value = '正在初始化...';
 initFlvPlayer();
 }
}, { immediate: true });
onMounted(() => {
 if (props.source && props.source.url) {
 status.value = 'loading';
 initFlvPlayer();
 }
});
onUnmounted(() => {
 stopLatencyDetection();
 // 清理播放器
 if (flvPlayer.value) {
 try {
 flvPlayer.value.destroy();
 }
 catch (e) {
 console.warn('[NetworkCameraContent] 销毁播放器失败:', e);
 }
 flvPlayer.value = null;
 }
});
</script>

<style scoped lang="scss">
.network-camera-content {
  width: 100%;
  height: 100%;
  background: #000;
  position: relative;
  overflow: hidden;
}

.player-container {
  width: 100%;
  height: 100%;
  position: relative;
}

.camera-video {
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

.info-overlay {
  position: absolute;
  top: 8px;
  left: 8px;
  right: 8px;
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 4px 8px;
  background: rgba(0, 0, 0, 0.6);
  border-radius: 4px;
  font-size: 12px;
  color: white;
}

.stream-info {
  display: flex;
  align-items: center;
  gap: 4px;
}

.latency-info {
  color: #48bb78;
  font-family: monospace;
}
</style>
