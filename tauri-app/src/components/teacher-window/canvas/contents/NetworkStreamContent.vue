<template>
  <div class="network-stream-content">
    <!-- 视频播放器 -->
    <video
      v-if="source.url && status === 'playing'"
      ref="videoRef"
      class="stream-video"
      autoplay
      playsinline
    />

    <!-- 加载状态 -->
    <div
      v-else-if="status === 'loading'"
      class="state-container loading"
    >
      <el-icon
        class="is-loading"
        :size="48"
      >
        <Loading />
      </el-icon>
      <p>正在连接视频流...</p>
    </div>

    <!-- 错误状态 -->
    <div
      v-else-if="status === 'error'"
      class="state-container error"
    >
      <el-icon :size="48">
        <Warning />
      </el-icon>
      <p>{{ errorMessage }}</p>
      <el-button
        size="small"
        @click="connectStream"
      >
        重新连接
      </el-button>
    </div>

    <!-- 空状态 -->
    <div
      v-else
      class="state-container empty"
    >
      <el-icon :size="48">
        <VideoPlay />
      </el-icon>
      <p>网络视频流</p>
      <small>请配置视频流地址</small>
    </div>
  </div>
</template>

<script setup>import { ref, watch, onMounted, onUnmounted } from 'vue';
import { VideoPlay, Loading, Warning } from '@element-plus/icons-vue';
import * as flvjs from 'flv.js';
const props = defineProps({
 source: {
 type: Object,
 required: true
 }
});
const videoRef = ref(null);
const status = ref('idle');
const errorMessage = ref('');
const flvPlayer = ref<flvjs.Player | null>(null);
// 连接视频流
const connectStream = async () => {
 if (!videoRef.value || !props.source.url)
 {return;}
 status.value = 'loading';
 errorMessage.value = '';
 try {
 const url = props.source.url;
 // 判断流类型
 if (url.endsWith('.flv') || url.includes('/flv/')) {
 // FLV流使用flv.js
 if (flvjs.isSupported()) {
 flvPlayer.value = flvjs.createPlayer({
 type: 'flv',
 url: url,
 isLive: true,
 hasAudio: true,
 hasVideo: true,
 stashInitialSize: 128,
 enableWorker: true,
 enableStashBuffer: false,
 liveSyncDuration: 0.3,
 });
 flvPlayer.value.attachMediaElement(videoRef.value);
 flvPlayer.value.on(flvjs.Events.LOADING_COMPLETE, () => {
 status.value = 'playing';
 });
 flvPlayer.value.on(flvjs.Events.ERROR, (err) => {
 handleError('视频流播放失败: ' + err.message);
 });
 await flvPlayer.value.load();
 }
 else {
 // 降级到原生video标签
 videoRef.value.src = url;
 videoRef.value.load();
 videoRef.value.addEventListener('loadedmetadata', () => {
 status.value = 'playing';
 });
 videoRef.value.addEventListener('error', () => {
 handleError('视频加载失败');
 });
 }
 }
 else {
 // 其他格式直接使用video标签
 videoRef.value.src = url;
 videoRef.value.load();
 videoRef.value.addEventListener('loadedmetadata', () => {
 status.value = 'playing';
 });
 videoRef.value.addEventListener('error', () => {
 handleError('视频加载失败');
 });
 }
 }
 catch (err) {
 handleError(err instanceof Error ? err.message : '连接失败');
 }
};
// 处理错误
const handleError = (message) => {
 status.value = 'error';
 errorMessage.value = message;
 // 清理播放器
 if (flvPlayer.value) {
 try {
 flvPlayer.value.destroy();
 }
 catch (e) {
 console.warn('[NetworkStreamContent] 销毁播放器失败:', e);
 }
 flvPlayer.value = null;
 }
};
// 监听source变化
watch(() => props.source.url, (newUrl) => {
 if (newUrl) {
 status.value = 'loading';
 connectStream();
 }
});
onMounted(() => {
 if (props.source.url) {
 status.value = 'loading';
 connectStream();
 }
});
onUnmounted(() => {
 // 清理播放器
 if (flvPlayer.value) {
 try {
 flvPlayer.value.destroy();
 }
 catch (e) {
 console.warn('[NetworkStreamContent] 销毁播放器失败:', e);
 }
 flvPlayer.value = null;
 }
});
</script>

<style scoped lang="scss">
.network-stream-content {
  width: 100%;
  height: 100%;
  background: #000;
  position: relative;
}

.stream-video {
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
