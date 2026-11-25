<template>
  <div class="region-live-demo">
    <h1>区域直播方案演示</h1>

    <div class="demo-section">
      <h2>教师端</h2>
      <RegionLiveStreamControl
        @stream-started="onTeacherStreamStarted"
        @stream-stopped="onTeacherStreamStopped"
      />

      <!-- 模拟视频展示区域 -->
      <div
        class="video-area"
        style="height: 400px; background: #1a1a1a; margin-top: 20px;"
      >
        <div class="demo-content">
          <h3>视频展示区域 (.video-area)</h3>
          <p>这里可以放置：</p>
          <ul>
            <li>视频播放器</li>
            <li>画布批注</li>
            <li>字幕叠加层</li>
            <li>画中画窗口</li>
          </ul>
          <p style="color: #4caf50;">
            ✅ 所有这些内容都会被合成为独立视频流
          </p>
        </div>
      </div>
    </div>

    <div class="demo-section">
      <h2>学生端</h2>
      <RegionLivePlayer
        :auto-connect="true"
        teacher-name="演示教师"
        @connected="onStudentConnected"
        @disconnected="onStudentDisconnected"
      />
    </div>

    <div class="demo-section">
      <h2>直播状态</h2>
      <div class="status-grid">
        <div class="status-item">
          <label>状态</label>
          <span>{{ streamStatus }}</span>
        </div>
        <div class="status-item">
          <label>观众数</label>
          <span>{{ viewers }}</span>
        </div>
        <div class="status-item">
          <label>直播时长</label>
          <span>{{ streamDuration }}</span>
        </div>
        <div class="status-item">
          <label>播放模式</label>
          <span>{{ playMode || '-' }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref } from 'vue'
import RegionLiveStreamControl from '@/components/RegionLiveStreamControl.vue'
import RegionLivePlayer from '@/components/RegionLivePlayer.vue'
import { useRegionLiveStreaming } from '@/composables/useRegionLiveStreaming'

const streamStatus = ref('idle')
const viewers = ref(0)
const streamDuration = ref('00:00:00')
const playMode = ref('')

const {
  streamStatus: teacherStatus,
  viewers: teacherViewers,
  streamDuration: teacherDuration
} = useRegionLiveStreaming()

const onTeacherStreamStarted = (info) => {
  console.log('教师端直播已启动:', info)
  streamStatus.value = 'streaming'
}

const onTeacherStreamStopped = () => {
  console.log('教师端直播已停止')
  streamStatus.value = 'idle'
}

const onStudentConnected = () => {
  console.log('学生端已连接')
  playMode.value = 'webrtc'
}

const onStudentDisconnected = () => {
  console.log('学生端已断开')
  playMode.value = ''
}
</script>

<style scoped>
.region-live-demo {
  max-width: 1200px;
  margin: 0 auto;
  padding: 20px;
}

.demo-section {
  margin-bottom: 40px;
  padding: 20px;
  background: #f5f5f5;
  border-radius: 8px;
}

.demo-section h2 {
  margin-top: 0;
  color: #333;
}

.video-area {
  border: 2px dashed #4caf50;
  border-radius: 8px;
  padding: 20px;
}

.demo-content {
  text-align: center;
  color: #666;
}

.demo-content ul {
  text-align: left;
  display: inline-block;
}

.status-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: 16px;
}

.status-item {
  display: flex;
  flex-direction: column;
  padding: 16px;
  background: #fff;
  border-radius: 8px;
}

.status-item label {
  font-size: 12px;
  color: #999;
  margin-bottom: 4px;
}

.status-item span {
  font-size: 24px;
  font-weight: bold;
  color: #333;
}
</style>
