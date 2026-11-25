<template>
  <div class="forced-live-player">
    <div ref="playerContainer" class="player-container" />
    <div v-if="loading" class="player-loading">
      <div class="loading-spinner" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { PlayerModule, MjpegPlayerPlugin, H264PlayerPlugin } from '../plugins/capacitor-plugins';
import type { LiveMode, HardwareDecodeType } from '../types/receiver';

const props = defineProps<{
  url: string;
  mode: LiveMode;
  hardwareDecode: HardwareDecodeType;
}>();

const emit = defineEmits<{
  playing: [];
  error: [message: string];
}>();

const playerContainer = ref<HTMLElement | null>(null);
const loading = ref(true);
let playerEventListener: any = null;
let mjpegFrameListener: any = null;
let mjpegErrorListener: any = null;
let mjpegConnectedListener: any = null;
let mjpegImg: HTMLImageElement | null = null;
let h264FirstFrameListener: any = null;
let h264ErrorListener: any = null;
let h264ConnectedListener: any = null;
let h264MediaStartListener: any = null;
let h264ReadyListener: any = null;
let h264DisconnectedListener: any = null;
let h264FirstFrameSeen = false;
let h264Watchdog: ReturnType<typeof setTimeout> | null = null;
let exoPlayerReady = false;

function isH264TcpSource(url = props.url, mode = props.mode): boolean {
  // 不只依赖 mode：旧版信令/旧 APK 可能把 TCP 直播标成 tcp 或 flv，
  // 但 URL 的 tcp:// 已经明确表示这是私有 H.264 协议。
  const normalizedUrl = (url || '').trim();
  const normalizedMode = String(mode || '').trim().toLowerCase();
  return normalizedMode === 'h264_tcp' || /^tcp:\/\//i.test(normalizedUrl);
}

onMounted(async () => {
  // 所有源路由集中在 loadSource()，避免 H.264 TCP 在这里被 ExoPlayer 抢先初始化。
  await loadSource();
});

onUnmounted(async () => {
  stopMjpeg();
  stopH264();
  await releaseExoPlayer();
});

watch(() => [props.url, props.mode], async ([newUrl]) => {
  if (newUrl) {
    stopMjpeg();
    stopH264();
    await loadSource();
  }
});

async function releaseExoPlayer() {
  if (playerEventListener) {
    playerEventListener.remove();
    playerEventListener = null;
  }
  try {
    await PlayerModule.release();
  } catch (e) {
    console.warn('[播放器] 释放 ExoPlayer 失败:', e);
  }
  exoPlayerReady = false;
}

async function initPlayer(): Promise<boolean> {
  // 初始化前先释放旧实例，避免旧 source/listener 在切到 tcp:// 后继续运行。
  await releaseExoPlayer();
  try {
    console.log('[播放器] 初始化...');
    await PlayerModule.initPlayer({ hardwareDecode: props.hardwareDecode });
    exoPlayerReady = true;
    console.log('[播放器] 初始化成功');
    playerEventListener = await PlayerModule.addListener('player-event', (event: any) => {
      console.log('[播放器] 事件:', JSON.stringify(event));
      if (event.event === 'onPlaying') {
        loading.value = false;
        emit('playing');
      } else if (event.event === 'onError') {
        loading.value = false;
        emit('error', event.message || '播放错误');
      } else if (event.event === 'onLoadingChanged') {
        loading.value = event.loading;
      }
    });
    return true;
  } catch (e) {
    console.error('[播放器] 初始化失败:', e);
    exoPlayerReady = false;
    return false;
  }
}

async function loadSource() {
  if (!props.url) return;
  console.log('[播放器] 加载源 URL:', props.url, '模式:', props.mode);
  loading.value = true;
  try {
    if (isH264TcpSource()) {
      console.log('[播放器] 使用 H.264 TCP 原生插件 (mode=' + props.mode + ')');
      // 必须在 H.264 分支释放 ExoPlayer，否则旧实例可能继续解析
      // 旧 source，并把 tcp:// 误交给 MediaCodecVideoRenderer。
      await releaseExoPlayer();
      await startH264Tcp();
    } else if (props.mode === 'mjpeg' || props.mode === 'tcp' || props.url.includes('.mjpeg')) {
      console.log('[播放器] 使用原生 MJPEG 插件');
      await releaseExoPlayer();
      await startNativeMjpeg();
    } else {
      console.log('[播放器] 使用 ExoPlayer');
      if (!exoPlayerReady && !(await initPlayer())) {
        throw new Error('ExoPlayer 初始化失败');
      }
      await PlayerModule.setSource({ url: props.url });
      await PlayerModule.play();
    }
  } catch (e) {
    console.error('[播放器] 加载失败:', e);
    loading.value = false;
    emit('error', '加载流失败');
  }
}

async function startNativeMjpeg() {
  if (!playerContainer.value) return;
  stopMjpeg();
  playerContainer.value.innerHTML = '';

  const img = document.createElement('img');
  img.style.width = '100%';
  img.style.height = '100%';
  img.style.objectFit = 'contain';
  playerContainer.value.appendChild(img);
  mjpegImg = img;

  let firstFrame = true;

  mjpegFrameListener = await MjpegPlayerPlugin.addListener('mjpeg-frame', (data: any) => {
    if (mjpegImg && data.data) {
      mjpegImg.src = 'data:image/jpeg;base64,' + data.data;
      if (firstFrame) {
        firstFrame = false;
        loading.value = false;
        emit('playing');
        console.log('[播放器] 首帧已渲染, size=', data.size);
      }
    }
  });

  mjpegErrorListener = await MjpegPlayerPlugin.addListener('mjpeg-error', (data: any) => {
    console.error('[播放器] 原生MJPEG错误:', data.message);
    emit('error', `MJPEG错误: ${data.message}`);
  });

  mjpegConnectedListener = await MjpegPlayerPlugin.addListener('mjpeg-connected', (data: any) => {
    console.log('[播放器] 原生MJPEG已连接:', data.url);
  });

  await MjpegPlayerPlugin.start({ url: props.url });
  console.log('[播放器] 原生MJPEG已启动');
}

function stopMjpeg() {
  MjpegPlayerPlugin.stop().catch(() => {});
  if (mjpegFrameListener) { mjpegFrameListener.remove(); mjpegFrameListener = null; }
  if (mjpegErrorListener) { mjpegErrorListener.remove(); mjpegErrorListener = null; }
  if (mjpegConnectedListener) { mjpegConnectedListener.remove(); mjpegConnectedListener = null; }
  mjpegImg = null;
}

async function startH264Tcp() {
  stopH264();
  const endpointUrl = (props.url || '').trim();
  const match = endpointUrl.match(/^tcp:\/\/(\[[^\]]+\]|[^/:]+):(\d+)/i);
  if (!match) {
    loading.value = false;
    emit('error', '无效的 TCP URL');
    return;
  }
  const host = match[1].replace(/^\[|\]$/g, '');
  const port = parseInt(match[2], 10);
  console.log('[播放器] H.264 TCP 连接:', host, port);

  h264FirstFrameListener = await H264PlayerPlugin.addListener('h264-first-frame', () => {
    h264FirstFrameSeen = true;
    if (h264Watchdog) {
      clearTimeout(h264Watchdog);
      h264Watchdog = null;
    }
    loading.value = false;
    emit('playing');
    console.log('[播放器] H.264 首帧已渲染');
  });

  h264ErrorListener = await H264PlayerPlugin.addListener('h264-error', (data: any) => {
    console.error('[播放器] H.264 错误:', data.message);
    if (h264Watchdog) {
      clearTimeout(h264Watchdog);
      h264Watchdog = null;
    }
    loading.value = false;
    emit('error', `H.264: ${data.message}`);
    // codec 初始化/解码错误后立即释放旧 session，避免下一次切源复用坏状态。
    stopH264();
  });

  h264ConnectedListener = await H264PlayerPlugin.addListener('h264-connected', (data: any) => {
    console.log('[播放器] H.264 TCP 已连接:', data.host, data.port);
  });

  h264MediaStartListener = await H264PlayerPlugin.addListener('h264-media-start', (data: any) => {
    console.log('[播放器] H.264 media-start:', data.width, 'x', data.height, data.fps, 'fps');
  });

  h264ReadyListener = await H264PlayerPlugin.addListener('h264-ready', (data: any) => {
    console.log('[播放器] MediaCodec 已就绪:', data.width, 'x', data.height, data.csd);
  });

  h264DisconnectedListener = await H264PlayerPlugin.addListener('h264-disconnected', () => {
    console.warn('[播放器] H.264 TCP 已断开');
    if (h264Watchdog) {
      clearTimeout(h264Watchdog);
      h264Watchdog = null;
    }
    loading.value = false;
    emit('error', 'H.264 TCP 连接已断开');
    stopH264();
  });

  h264FirstFrameSeen = false;
  h264Watchdog = setTimeout(() => {
    if (!h264FirstFrameSeen) {
      loading.value = false;
      emit('error', 'H.264 已连接但 15 秒内没有渲染首帧');
      stopH264();
    }
  }, 15_000);

  await H264PlayerPlugin.start({ host, port });
}

function stopH264() {
  H264PlayerPlugin.stop().catch(() => {});
  if (h264FirstFrameListener) { h264FirstFrameListener.remove(); h264FirstFrameListener = null; }
  if (h264ErrorListener) { h264ErrorListener.remove(); h264ErrorListener = null; }
  if (h264ConnectedListener) { h264ConnectedListener.remove(); h264ConnectedListener = null; }
  if (h264MediaStartListener) { h264MediaStartListener.remove(); h264MediaStartListener = null; }
  if (h264ReadyListener) { h264ReadyListener.remove(); h264ReadyListener = null; }
  if (h264DisconnectedListener) { h264DisconnectedListener.remove(); h264DisconnectedListener = null; }
  if (h264Watchdog) {
    clearTimeout(h264Watchdog);
    h264Watchdog = null;
  }
  h264FirstFrameSeen = false;
}
</script>

<style scoped>
.forced-live-player {
  width: 100%;
  height: 100%;
  position: relative;
  background: var(--oem-canvas-bg, #060A10);
}
.player-container {
  width: 100%;
  height: 100%;
}
.player-loading {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--oem-canvas-bg, #060A10);
}
.loading-spinner {
  width: 48px;
  height: 48px;
  border: 4px solid var(--oem-border, #1B2432);
  border-top-color: var(--oem-primary, #3B82F6);
  border-radius: 50%;
  animation: spin 1s linear infinite;
}
@keyframes spin {
  to { transform: rotate(360deg); }
}
</style>
