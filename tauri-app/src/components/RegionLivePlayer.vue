<template>
  <div
    class="region-live-player"
    :class="{ fullscreen: isFullscreen, connected: isConnected }"
  >
    <!-- 直播视频容器 -->
    <div class="video-container">
      <!-- FLV 播放器 -->
      <video
        v-if="playMode === 'flv' || playMode === 'ws-flv'"
        ref="videoRef"
        class="live-video"
        autoplay
        playsinline
        @loadedmetadata="onVideoLoaded"
        @play="onPlay"
        @error="onError"
      />

      <!-- WebRTC 播放器 -->
      <video
        v-else-if="playMode === 'webrtc'"
        ref="videoRef"
        class="live-video"
        autoplay
        playsinline
        @loadedmetadata="onVideoLoaded"
        @play="onPlay"
        @error="onError"
      />

      <!-- 直播状态叠加层 -->
      <div class="live-overlay">
        <div class="live-badge">
          <span class="live-dot" />
          <span class="live-text">LIVE</span>
        </div>

        <div class="live-info">
          <span class="teacher-name">{{ teacherName }}</span>
          <span
            v-if="streamDuration"
            class="live-duration"
          >{{ streamDuration }}</span>
        </div>
      </div>

      <!-- 连接状态 -->
      <div
        v-if="!isConnected"
        class="connection-status"
      >
        <el-icon class="loading-icon">
          <Loading />
        </el-icon>
        <span class="status-text">{{ connectionText }}</span>
      </div>

      <!-- 错误状态 -->
      <div
        v-if="hasError"
        class="error-status"
      >
        <el-icon class="error-icon">
          <CircleClose />
        </el-icon>
        <span class="error-text">{{ errorMessage }}</span>
        <el-button
          type="primary"
          size="small"
          @click="reconnect"
        >
          重新连接
        </el-button>
      </div>

      <!-- 退出全屏按钮 -->
      <button
        v-if="isFullscreen"
        class="exit-btn"
        @click="exitFullscreen"
      >
        <el-icon><Close /></el-icon>
        <span>退出全屏</span>
      </button>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { Loading, CircleClose, Close } from '@element-plus/icons-vue'
import { listen } from '@tauri-apps/api/event'
import flvjs from 'flv.js'

const props = defineProps({
  autoConnect: {
    type: Boolean,
    default: true
  },
  teacherName: {
    type: String,
    default: '教师'
  }
})

const emit = defineEmits(['connected', 'disconnected', 'error'])

const videoRef = ref(null)
const playMode = ref('') // 'flv' | 'ws-flv' | 'webrtc'
const isConnected = ref(false)
const isFullscreen = ref(false)
const hasError = ref(false)
const errorMessage = ref('')
const streamDuration = ref('')
const flvPlayer = ref(null)
const streamInfo = ref(null)
let startTime = null

const connectionText = computed(() => {
  if (hasError.value) {return '连接失败'}
  if (!streamInfo.value) {return '等待直播...'}
  return '正在连接...'
})

// 监听直播开始广播
const unlistenFns = []

onMounted(async () => {
  // 监听直播开始
  const unlistenStart = await listen('live_stream_started', (event) => {
    console.log('[区域直播] 收到直播开始广播:', event.payload)
    const data = event.payload

    // 检查是否是区域直播模式
    if (data.mode === 'region_webrtc' || data.streamInfo?.mode === 'region_webrtc') {
      handleStreamStart(data.streamInfo || data)
    }
  })
  unlistenFns.push(unlistenStart)

  // 监听直播停止
  const unlistenStop = await listen('live_stream_stopped', (event) => {
    console.log('[区域直播] 收到直播停止广播:', event.payload)
    handleStreamStop()
  })
  unlistenFns.push(unlistenStop)

  // 自动连接
  if (props.autoConnect) {
    connectToStream()
  }
})

onUnmounted(() => {
  unlistenFns.forEach(fn => fn())
  cleanup()
})

const connectToStream = async () => {
  try {
    console.log('[区域直播] 正在连接直播流...')

    // 等待流信息
    if (!streamInfo.value) {
      console.log('[区域直播] 等待流信息...')
      return
    }

    const info = streamInfo.value

    // 优先使用 WebRTC（低延迟）
    if (info.webrtc_url) {
      await connectWebRTC(info.webrtc_url)
    }
    // 其次使用 WS-FLV
    else if (info.ws_flv_url) {
      await connectFlv(info.ws_flv_url, 'ws-flv')
    }
    // 最后使用 HTTP-FLV
    else if (info.flv_url) {
      await connectFlv(info.flv_url, 'flv')
    }
    else {
      throw new Error('没有可用的播放地址')
    }

  } catch (err) {
    console.error('[区域直播] 连接失败:', err)
    hasError.value = true
    errorMessage.value = err.message || '连接直播失败'
    emit('error', err)
  }
}

const connectFlv = async (url, mode) => {
  console.log('[区域直播] 使用 FLV 播放:', url)
  playMode.value = mode

  if (flvjs.isSupported()) {
    flvPlayer.value = flvjs.createPlayer({
      type: 'flv',
      url: url,
      isLive: true,
      hasAudio: true,
      hasVideo: true
    }, {
      enableWorker: true,
      enableStashBuffer: false, // 低延迟模式
      stashInitialSize: 128,
      lazyLoad: false
    })

    flvPlayer.value.attachMediaElement(videoRef.value)
    flvPlayer.value.load()
    await flvPlayer.value.play()

    isConnected.value = true
    startTime = Date.now()
    updateDuration()
    emit('connected')
    enterFullscreen()
  } else {
    throw new Error('浏览器不支持 FLV 播放')
  }
}

const connectWebRTC = async (url) => {
  console.log('[区域直播] 使用 WebRTC 播放:', url)
  playMode.value = 'webrtc'

  const pc = new RTCPeerConnection({
    iceServers: [{ urls: 'stun:stun.l.google.com:19302' }]
  })

  pc.ontrack = (event) => {
    console.log('[区域直播] 收到远程轨道:', event.track.kind)
    if (videoRef.value) {
      videoRef.value.srcObject = event.streams[0]
      isConnected.value = true
      startTime = Date.now()
      updateDuration()
      emit('connected')
      enterFullscreen()
    }
  }

  pc.onconnectionstatechange = () => {
    console.log('[区域直播] WebRTC 状态:', pc.connectionState)
    if (pc.connectionState === 'disconnected' || pc.connectionState === 'failed') {
      hasError.value = true
      errorMessage.value = 'WebRTC 连接断开'
      emit('disconnected')
    }
  }

  const offer = await pc.createOffer()
  await pc.setLocalDescription(offer)

  const response = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      type: 'offer',
      sdp: offer.sdp
    })
  })

  const answer = await response.json()
  await pc.setRemoteDescription(new RTCSessionDescription({
    type: 'answer',
    sdp: answer.sdp
  }))
}

const handleStreamStart = (info) => {
  console.log('[区域直播] 流信息:', info)
  streamInfo.value = info
  hasError.value = false
  errorMessage.value = ''

  if (isConnected.value) {
    cleanup()
  }

  connectToStream()
}

const handleStreamStop = () => {
  console.log('[区域直播] 直播已停止')
  cleanup()
  exitFullscreen()
}

const onVideoLoaded = () => {
  console.log('[区域直播] 视频已加载')
}

const onPlay = () => {
  console.log('[区域直播] 视频开始播放')
}

const onError = (event) => {
  console.error('[区域直播] 视频错误:', event)
  hasError.value = true
  errorMessage.value = '视频播放错误'
}

const reconnect = () => {
  hasError.value = false
  errorMessage.value = ''
  cleanup()
  connectToStream()
}

const cleanup = () => {
  if (flvPlayer.value) {
    flvPlayer.value.pause()
    flvPlayer.value.unload()
    flvPlayer.value.detachMediaElement()
    flvPlayer.value.destroy()
    flvPlayer.value = null
  }

  if (videoRef.value) {
    videoRef.value.srcObject = null
  }

  isConnected.value = false
  startTime = null
  streamDuration.value = ''
}

const updateDuration = () => {
  if (!startTime) {return}

  const interval = setInterval(() => {
    if (!startTime) {
      clearInterval(interval)
      return
    }

    const seconds = Math.floor((Date.now() - startTime) / 1000)
    const h = Math.floor(seconds / 3600)
    const m = Math.floor((seconds % 3600) / 60)
    const s = seconds % 60
    streamDuration.value = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }, 1000)
}

const enterFullscreen = () => {
  if (document.documentElement.requestFullscreen) {
    document.documentElement.requestFullscreen()
    isFullscreen.value = true
  }
}

const exitFullscreen = () => {
  if (document.exitFullscreen) {
    document.exitFullscreen()
    isFullscreen.value = false
  }
}

watch(isFullscreen, (fullscreen) => {
  if (!fullscreen) {
    emit('disconnected')
  }
})
</script>

<style scoped>
.region-live-player {
  width: 100%;
  height: 100%;
  background: #000;
  position: relative;
}

.region-live-player.fullscreen {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 9999;
}

.video-container {
  width: 100%;
  height: 100%;
  position: relative;
}

.live-video {
  width: 100%;
  height: 100%;
  object-fit: contain;
  background: #000;
}

.live-overlay {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  padding: 16px;
  background: linear-gradient(to bottom, rgba(0,0,0,0.6), transparent);
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  pointer-events: none;
  z-index: 10;
}

.live-badge {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(244, 67, 54, 0.9);
  padding: 6px 12px;
  border-radius: 4px;
}

.live-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #fff;
  animation: pulse 1.5s infinite;
}

.live-text {
  color: #fff;
  font-weight: bold;
  font-size: 14px;
}

.live-info {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 4px;
}

.teacher-name {
  color: #fff;
  font-size: 14px;
  font-weight: 500;
}

.live-duration {
  color: rgba(255, 255, 255, 0.8);
  font-size: 12px;
  font-family: monospace;
}

.connection-status {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  color: #fff;
}

.loading-icon {
  font-size: 48px;
  animation: spin 1s linear infinite;
}

.status-text {
  font-size: 16px;
}

.error-status {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  color: #fff;
}

.error-icon {
  font-size: 48px;
  color: #f44336;
}

.error-text {
  font-size: 16px;
}

.exit-btn {
  position: absolute;
  top: 16px;
  right: 16px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  background: rgba(0, 0, 0, 0.6);
  border: 1px solid rgba(255, 255, 255, 0.3);
  border-radius: 4px;
  color: #fff;
  cursor: pointer;
  transition: background 0.2s;
  z-index: 20;
}

.exit-btn:hover {
  background: rgba(0, 0, 0, 0.8);
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}
</style>
