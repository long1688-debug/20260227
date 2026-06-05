<template>
  <div class="local-camera-content">
    <!-- 视频画面 -->
    <video
      v-if="source.properties?.deviceId && stream"
      :ref="videoRef"
      class="camera-video"
      autoplay
      playsinline
    />
    
    <!-- 加载状态 -->
    <div v-else-if="isLoading" class="state-container loading">
      <el-icon class="is-loading" :size="48"><Loading /></el-icon>
      <p>正在启动摄像头...</p>
    </div>

    <!-- 错误状态 -->
    <div v-else-if="error" class="state-container error">
      <el-icon :size="48"><AlertCircle /></el-icon>
      <p>{{ error }}</p>
      <el-button size="small" @click="startCamera">重新启动</el-button>
    </div>

    <!-- 空状态 -->
    <div v-else class="state-container empty">
      <el-icon :size="48"><Camera /></el-icon>
      <p>本地摄像头</p>
      <small>请选择摄像头设备</small>
    </div>
  </div>
</template>

<script setup>import { ref, watch, onMounted, onUnmounted } from 'vue';
import { Camera, Loading, AlertCircle } from '@element-plus/icons-vue';
const props = defineProps({
 source: {
 type: Object,
 required: true
 }
});
const videoRef = ref<HTMLVideoElement | null>(null);
const stream = ref<MediaStream | null>(null);
const isLoading = ref(false);
const error = ref('');
// 启动摄像头
const startCamera = async () => {
 if (!props.source.properties?.deviceId || !videoRef.value)
 return;
 isLoading.value = true;
 error.value = '';
 try {
 // 获取摄像头流
 const mediaStream = await navigator.mediaDevices.getUserMedia({
 video: {
 deviceId: props.source.properties.deviceId,
 width: { ideal: 1280 },
 height: { ideal: 720 },
 frameRate: { ideal: 30 }
 },
 audio: false
 });
 stream.value = mediaStream;
 videoRef.value.srcObject = mediaStream;
 isLoading.value = false;
 }
 catch (err) {
 isLoading.value = false;
 error.value = err instanceof Error ? err.message : '摄像头启动失败';
 console.error('[LocalCameraContent] 摄像头启动失败:', err);
 }
};
// 停止摄像头
const stopCamera = () => {
 if (stream.value) {
 stream.value.getTracks().forEach(track => track.stop());
 stream.value = null;
 }
};
// 监听设备ID变化
watch(() => props.source.properties?.deviceId, () => {
 stopCamera();
 startCamera();
});
onMounted(() => {
 startCamera();
});
onUnmounted(() => {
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