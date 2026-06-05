<template>
  <div class="media-controls">
    <!-- 播放/暂停按钮 -->
    <el-button
      size="small"
      :icon="isPlaying ? 'VideoPause' : 'VideoPlay'"
      @click="togglePlayPause"
    />

    <!-- 进度条 -->
    <div class="progress-container">
      <el-slider
        v-model="progress"
        :max="duration"
        :step="0.1"
        @change="onSeek"
      />
    </div>

    <!-- 时间显示 -->
    <span class="time-display">
      {{ formatTime(currentTime) }} / {{ formatTime(duration) }}
    </span>

    <!-- 音量控制 -->
    <div class="volume-container">
      <el-button
        size="small"
        :icon="isMuted ? 'VolumeMute' : 'Volume'"
        @click="toggleMute"
      />
      <el-slider
        v-model="volume"
        :max="100"
        :step="1"
        class="volume-slider"
        @change="onVolumeChange"
      />
    </div>
  </div>
</template>

<script setup>import { ref } from 'vue';
const props = defineProps({
 source: {
 type: Object,
 required: true
 }
});
const emit = defineEmits(['play', 'pause', 'seek', 'volume-change']);
// 状态
const isPlaying = ref(false);
const isMuted = ref(false);
const volume = ref(100);
const currentTime = ref(0);
const duration = ref(100);
// 格式化时间
const formatTime = (seconds: number): string => {
 if (seconds === Infinity)
 return 'Live';
 const mins = Math.floor(seconds / 60);
 const secs = Math.floor(seconds % 60);
 return `${mins}:${secs.toString().padStart(2, '0')}`;
};
// 切换播放/暂停
const togglePlayPause = () => {
 if (isPlaying.value) {
 emit('pause');
 }
 else {
 emit('play');
 }
 isPlaying.value = !isPlaying.value;
};
// 切换静音
const toggleMute = () => {
 isMuted.value = !isMuted.value;
};
// 进度条拖动
const onSeek = (value: number) => {
 currentTime.value = value;
 emit('seek', value);
};
// 音量变化
const onVolumeChange = (value: number) => {
 volume.value = value;
 emit('volume-change', value);
};
</script>

<style scoped lang="scss">
.media-controls {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 8px 16px;
  background: rgba(0, 0, 0, 0.8);
  border-radius: 4px;
}

.progress-container {
  flex: 1;
  min-width: 100px;
}

.time-display {
  font-family: monospace;
  font-size: 12px;
  color: #ddd;
  min-width: 80px;
  text-align: center;
}

.volume-container {
  display: flex;
  align-items: center;
  gap: 8px;
}

.volume-slider {
  width: 60px;
}
</style>