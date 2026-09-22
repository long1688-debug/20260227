<template>
  <div class="airplay-content">
    <video
      v-if="streamUrl"
      ref="videoRef"
      class="stream-video"
      autoplay
      playsinline
    />

    <div
      v-if="status === 'loading'"
      class="state-container loading"
    >
      <el-icon
        class="is-loading"
        :size="48"
      >
        <Loading />
      </el-icon>
      <p>{{ loadingText }}</p>
    </div>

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

    <div
      v-else-if="!streamUrl"
      class="state-container empty"
    >
      <el-icon :size="48">
        <VideoPlay />
      </el-icon>
      <p>{{ isMobileCast ? '手机投屏' : 'AirPlay 镜像投屏' }}</p>
      <small>等待设备连接...</small>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { VideoPlay, Loading, Warning } from '@element-plus/icons-vue'
import * as flvjs from 'flv.js'
import { createMseCastPlayer } from '@/utils/mseCastPlayer'

const props = defineProps({
  source: {
    type: Object,
    required: true
  }
})

const videoRef = ref(null)
const status = ref('idle')
const errorMessage = ref('')
const flvPlayer = ref(null)
const msePlayer = ref(null)

// 判断是否为手机投屏（MSE 方案）
const isMobileCast = computed(() => {
  return props.source.type === 'mobileCast' || !!props.source.properties?.wsPlayUrl
})

// WebSocket 拉流地址（新方案：MediaRecorder + WS + MSE）
const wsPlayUrl = computed(() => {
  return props.source.properties?.wsPlayUrl || props.source.properties?.ws_play_url || ''
})

// FLV 流地址（旧方案/回退）
const flvStreamUrl = computed(() => {
  return props.source.url || props.source.properties?.flvUrl || props.source.properties?.flv_url || ''
})

// 实际使用的流地址（用于 v-if 判断 video 是否显示）
const streamUrl = computed(() => {
  return wsPlayUrl.value || flvStreamUrl.value
})

const loadingText = computed(() => {
  if (wsPlayUrl.value) {return '正在连接手机投屏...'}
  return '正在连接 AirPlay 流...'
})

const connectStream = async () => {
  // 优先使用 MSE 方案（WebSocket + MediaRecorder）
  if (wsPlayUrl.value) {
    await connectMseStream()
    return
  }

  // 回退到 FLV 方案
  const url = flvStreamUrl.value
  if (!videoRef.value || !url)
    {return}
  status.value = 'loading'
  errorMessage.value = ''
  try {
    if (url.endsWith('.flv') || url.includes('/flv/')) {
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
        })
        flvPlayer.value.attachMediaElement(videoRef.value)
        flvPlayer.value.on(flvjs.Events.LOADING_COMPLETE, () => {
          status.value = 'playing'
        })
        flvPlayer.value.on(flvjs.Events.ERROR, (err) => {
          handleError('AirPlay流播放失败: ' + err.message)
        })
        await flvPlayer.value.load()
      }
      else {
        videoRef.value.src = url
        videoRef.value.load()
        videoRef.value.addEventListener('loadedmetadata', () => {
          status.value = 'playing'
        })
        videoRef.value.addEventListener('error', () => {
          handleError('视频加载失败')
        })
      }
    }
    else {
      videoRef.value.src = url
      videoRef.value.load()
      videoRef.value.addEventListener('loadedmetadata', () => {
        status.value = 'playing'
      })
      videoRef.value.addEventListener('error', () => {
        handleError('视频加载失败')
      })
    }
  }
  catch (err) {
    handleError(err instanceof Error ? err.message : '连接失败')
  }
}

// MSE 方案：通过 WebSocket 拉流 + MediaSource Extensions 播放
const connectMseStream = async () => {
  if (!videoRef.value || !wsPlayUrl.value) {return}
  status.value = 'loading'
  errorMessage.value = ''

  // 清理旧的 MSE 播放器
  destroyMsePlayer()

  try {
    const player = createMseCastPlayer(videoRef.value, wsPlayUrl.value)

    player.on('ready', () => {
      console.log('[投屏] MSE 播放器就绪')
      status.value = 'playing'
    })

    player.on('waiting', (data) => {
      console.log('[投屏] 等待手机端推流...', data)
      status.value = 'loading'
      errorMessage.value = data?.message || '等待手机端推流...'
    })

    player.on('error', (err) => {
      handleError(err instanceof Error ? err.message : 'MSE 播放失败')
    })

    player.on('ended', (data) => {
      console.log('[投屏] 流已结束:', data)
      // 不立即设为 error，保留最后的画面
    })

    msePlayer.value = player
    await player.start()
    // WebSocket 已连接，等待手机端推流...
    // ready 事件会在收到第一个视频分片时触发，此时才设为 playing
  } catch (err) {
    handleError(err instanceof Error ? err.message : '连接失败')
  }
}

const destroyMsePlayer = () => {
  if (msePlayer.value) {
    try {
      msePlayer.value.stop()
    } catch (e) {
      console.warn('[投屏] 销毁 MSE 播放器失败:', e)
    }
    msePlayer.value = null
  }
}

const handleError = (message) => {
  status.value = 'error'
  errorMessage.value = message
  if (flvPlayer.value) {
    try {
      flvPlayer.value.destroy()
    }
    catch (e) {
      console.warn('[AirPlayContent] 销毁FLV播放器失败:', e)
    }
    flvPlayer.value = null
  }
  destroyMsePlayer()
}

watch(streamUrl, async (newUrl) => {
  if (newUrl) {
    status.value = 'loading'
    await nextTick()
    connectStream()
  } else {
    destroyMsePlayer()
    if (flvPlayer.value) {
      try { flvPlayer.value.destroy() } catch (e) {}
      flvPlayer.value = null
    }
    status.value = 'idle'
  }
})

onMounted(() => {
  if (streamUrl.value) {
    status.value = 'loading'
    connectStream()
  }
})

onUnmounted(() => {
  if (flvPlayer.value) {
    try {
      flvPlayer.value.destroy()
    }
    catch (e) {
      console.warn('[AirPlayContent] 销毁FLV播放器失败:', e)
    }
    flvPlayer.value = null
  }
  destroyMsePlayer()
})
</script>

<style scoped lang="scss">
.airplay-content {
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
    position: absolute;
    top: 0;
    left: 0;
    background: rgba(0, 0, 0, 0.6);
    color: #4299e1;
    z-index: 10;
  }

  &.error {
    position: absolute;
    top: 0;
    left: 0;
    background: rgba(0, 0, 0, 0.7);
    color: #f56c6c;
    z-index: 10;
  }

  &.empty {
    color: #666;
  }
}
</style>