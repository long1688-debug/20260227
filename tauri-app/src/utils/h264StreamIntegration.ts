/**
 * H.264 流媒体集成示例 (教师端前端)
 *
 * 演示如何在 Tauri 教师端集成 H.264 MSE 播放器，
 * 接收安卓端推送的 H.264/AAC 流并播放。
 *
 * 使用方式:
 * 1. 在 Vue 组件中导入 H264MsePlayer
 * 2. 在 mounted 时初始化播放器
 * 3. 订阅 Tauri 事件
 * 4. 在 unmounted 时销毁播放器
 */

import { ref, onMounted, onUnmounted } from 'vue';
import { H264MsePlayer } from '@/utils/h264MsePlayer';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/**
 * Vue Composable: 使用 H.264 流媒体播放器
 *
 * @example
 * ```vue
 * <template>
 *   <div>
 *     <video ref="videoEl" autoplay muted></video>
 *     <div>延迟: {{ stats.currentLatency }}ms</div>
 *   </div>
 * </template>
 *
 * <script setup>
 * const { videoEl, stats, error, start, stop } = useH264Stream();
 * </script>
 * ```
 */
export function useH264Stream(options = {}) {
  const videoEl = ref(null);
  const stats = ref({
    framesReceived: 0,
    framesDecoded: 0,
    bytesReceived: 0,
    bufferLength: 0,
    currentLatency: 0,
  });
  const error = ref(null);
  const isPlaying = ref(false);
  const isReady = ref(false);

  let player = null;
  let unlistenFrame = null;
  let unlistenAudio = null;
  let statsInterval = null;

  /** 启动流媒体服务 */
  async function start() {
    try {
      // 启动 Rust 端的 TCP 接收服务
      await invoke('start_stream_service', { port: 19282 });

      // 等待 video 元素就绪
      if (!videoEl.value) {
        throw new Error('video 元素未找到');
      }

      // 创建播放器
      player = new H264MsePlayer(videoEl.value, {
        enableAudio: true,
        audioSampleRate: 44100,
        audioChannelCount: 1,
        maxBufferDuration: 5,
        targetLatency: 0.3,
        ...options,
      });

      // 初始化播放器
      await player.init();
      isReady.value = true;

      // 订阅 Tauri 事件
      await player.subscribeTauriEvents();

      // 监听事件
      player.on('ready', () => {
        console.log('[H264Stream] 播放器就绪');
        isPlaying.value = true;
      });

      player.on('error', (err) => {
        console.error('[H264Stream] 播放错误:', err);
        error.value = err;
        isPlaying.value = false;
      });

      player.on('stats', (newStats) => {
        stats.value = newStats;
      });

      // 定期更新统计
      statsInterval = setInterval(() => {
        if (player) {
          stats.value = player.getStats();
        }
      }, 1000);

      console.log('[H264Stream] 流媒体已启动');

    } catch (err) {
      console.error('[H264Stream] 启动失败:', err);
      error.value = err;
      throw err;
    }
  }

  /** 停止流媒体 */
  async function stop() {
    try {
      // 停止统计更新
      if (statsInterval) {
        clearInterval(statsInterval);
        statsInterval = null;
      }

      // 销毁播放器
      if (player) {
        player.destroy();
        player = null;
      }

      // 停止 Rust 端服务
      await invoke('stop_stream_service');

      isReady.value = false;
      isPlaying.value = false;

      console.log('[H264Stream] 流媒体已停止');

    } catch (err) {
      console.error('[H264Stream] 停止失败:', err);
      error.value = err;
    }
  }

  /** 请求 I 帧 */
  async function requestIFrame(deviceId) {
    try {
      await invoke('request_iframe', { deviceId });
      console.log('[H264Stream] 已请求 I 帧');
    } catch (err) {
      console.error('[H264Stream] 请求 I 帧失败:', err);
    }
  }

  // 生命周期
  onMounted(() => {
    // 自动启动 (可选)
    // start();
  });

  onUnmounted(() => {
    stop();
  });

  return {
    videoEl,
    stats,
    error,
    isPlaying,
    isReady,
    start,
    stop,
    requestIFrame,
  };
}

/**
 * Vue 组件示例: MobileCastH264.vue
 *
 * 完整的 H.264 投屏组件，替代原有的 JPEG 逐帧方案
 */
export const MobileCastH264Component = {
  template: `
    <div class="mobile-cast-h264">
      <video
        ref="videoEl"
        autoplay
        muted
        playsinline
        class="cast-video"
      ></video>

      <div class="stats-overlay" v-if="showStats">
        <div>延迟: {{ stats.currentLatency.toFixed(0) }}ms</div>
        <div>帧率: {{ stats.framesDecoded }} fps</div>
        <div>码率: {{ (stats.bytesReceived * 8 / 1000000).toFixed(2) }} Mbps</div>
        <div>缓冲: {{ stats.bufferLength.toFixed(2) }}s</div>
      </div>

      <div class="controls" v-if="showControls">
        <button @click="requestIFrame(deviceId)">请求 I 帧</button>
        <button @click="toggleStats">{{ showStats ? '隐藏统计' : '显示统计' }}</button>
      </div>
    </div>
  `,

  setup(props) {
    const { videoEl, stats, error, isPlaying, isReady, start, stop, requestIFrame } = useH264Stream({
      enableAudio: props.enableAudio,
      targetLatency: props.targetLatency,
    });

    const showStats = ref(false);
    const showControls = ref(true);

    function toggleStats() {
      showStats.value = !showStats.value;
    }

    return {
      videoEl,
      stats,
      error,
      isPlaying,
      isReady,
      start,
      stop,
      requestIFrame,
      showStats,
      showControls,
      toggleStats,
    };
  },

  props: {
    deviceId: {
      type: String,
      default: 'unknown',
    },
    enableAudio: {
      type: Boolean,
      default: true,
    },
    targetLatency: {
      type: Number,
      default: 0.3,
    },
  },
};
