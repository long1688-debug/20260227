<template>
  <div
    ref="containerRef"
    class="low-latency-player"
  >
    <!-- 加载状态 -->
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
      <p>正在连接低延迟流...</p>
      <small>{{ loadingMessage }}</small>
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
        @click="reconnect"
      >
        重新连接
      </el-button>
      <el-button
        v-if="fallbackEnabled"
        size="small"
        @click="useFallback"
      >
        使用标准模式
      </el-button>
    </div>

    <!-- 播放状态 -->
    <div
      v-else-if="status === 'playing'"
      class="player-container"
    >
      <!-- MJPEG 流渲染（<img> 直接加载 MJPEG HTTP 推流） -->
      <img
        ref="imgRef"
        class="render-img"
        :src="mjpegSrc"
        alt="低延迟视频流"
      >

      <!-- 视频信息覆盖层 -->
      <div class="info-overlay">
        <div class="info-row">
          <span class="badge low-latency">⚡ 低延迟</span>
          <span class="badge mode">{{ playMode }}</span>
        </div>
        <div class="stats-row">
          <span class="stat">
            <span class="label">延迟:</span>
            <span
              class="value"
              :class="{ 'good': latency < 50, 'warning': latency >= 50 && latency < 100 }"
            >
              {{ latency }}ms
            </span>
          </span>
          <span class="stat">
            <span class="label">分辨率:</span>
            <span class="value">{{ width }}x{{ height }}</span>
          </span>
          <span class="stat">
            <span class="label">帧率:</span>
            <span class="value">{{ fps }} fps</span>
          </span>
        </div>
      </div>

      <!-- 控制栏 -->
      <div
        v-if="showControls"
        class="control-bar"
      >
        <el-button-group>
          <el-button
            size="small"
            :icon="isPaused ? 'VideoPlay' : 'VideoPause'"
            @click="togglePlay"
          >
            {{ isPaused ? '播放' : '暂停' }}
          </el-button>
          <el-button
            size="small"
            icon="VideoPause"
            @click="stop"
          >
            停止
          </el-button>
        </el-button-group>

        <el-switch
          v-model="hardwareAccelEnabled"
          active-text="硬件加速"
          inactive-text="软件解码"
          @change="onHwAccelChange"
        />

        <el-button
          size="small"
          type="primary"
          link
          @click="showSettings = true"
        >
          设置
        </el-button>
      </div>
    </div>

    <!-- 空状态 -->
    <div
      v-else
      class="state-container empty"
    >
      <el-icon :size="48">
        <VideoCamera />
      </el-icon>
      <p>低延迟播放器</p>
      <small>配置视频源以开始播放</small>
      <el-button
        v-if="fallbackEnabled"
        size="small"
        @click="useFallback"
      >
        使用标准模式
      </el-button>
    </div>

    <!-- 设置对话框 -->
    <el-dialog
      v-model="showSettings"
      title="低延迟播放设置"
      width="400px"
    >
      <el-form label-width="120px">
        <el-form-item label="最大延迟">
          <el-input-number
            v-model="settings.maxDelay"
            :min="10"
            :max="200"
            :step="10"
          />
          <span class="form-tip">ms，值越小延迟越低但可能卡顿</span>
        </el-form-item>

        <el-form-item label="缓冲区大小">
          <el-input-number
            v-model="settings.bufferSize"
            :min="1"
            :max="30"
          />
          <span class="form-tip">帧数，越小延迟越低</span>
        </el-form-item>

        <el-form-item label="使用 TCP">
          <el-switch v-model="settings.useTcp" />
          <span class="form-tip">TCP 更稳定但略慢，UDP 更快</span>
        </el-form-item>

        <el-form-item label="硬件加速">
          <el-switch v-model="hardwareAccelEnabled" />
          <span class="form-tip">启用 GPU 加速解码</span>
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="showSettings = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="applySettings"
        >
          应用
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onBeforeUnmount, nextTick } from 'vue';
import { Loading, Warning, VideoCamera } from '@element-plus/icons-vue';
import { ElMessage } from 'element-plus';
import { LowLatencyPlayer } from '@/utils/low-latency-player.js';

const props = defineProps({
  /** 视频源 URL */
  sourceUrl: {
    type: String,
    default: ''
  },
  /** 源名称 */
  sourceName: {
    type: String,
    default: 'Camera'
  },
  /** 是否显示控制栏 */
  showControls: {
    type: Boolean,
    default: true
  },
  /** 是否启用降级方案 */
  fallbackEnabled: {
    type: Boolean,
    default: true
  },
  /** 认证用户名 */
  username: {
    type: String,
    default: ''
  },
  /** 认证密码 */
  password: {
    type: String,
    default: ''
  },
  /** 窗口标签 */
  windowLabel: {
    type: String,
    default: 'main'
  }
});

const emit = defineEmits([
  'ready',
  'playing',
  'paused',
  'stopped',
  'error',
  'stats',
  'fallback'
]);

// 状态
const status = ref('idle'); // idle, loading, playing, error
const loadingMessage = ref('正在初始化...');
const errorMessage = ref('');
const latency = ref(0);
const width = ref(0);
const height = ref(0);
const fps = ref(0);
const isPaused = ref(false);
const playMode = ref('低延迟');

// 设置
const showSettings = ref(false);
const settings = ref({
  maxDelay: 50,
  bufferSize: 10,
  useTcp: true
});
const hardwareAccelEnabled = ref(true);

// MJPEG 流地址（用于模板中的 <img> 渲染）
const mjpegSrc = ref('');

// DOM 引用
const containerRef = ref(null);
const canvasRef = ref(null);

// 播放器实例
let player = null;

/**
 * 初始化播放器
 */
const initPlayer = async () => {
  try {
    // 检查支持
    const { supported, reason } = await LowLatencyPlayer.checkSupport();
    if (!supported) {
      console.warn('[LowLatencyPlayer] 低延迟播放不支持:', reason);
      if (props.fallbackEnabled) {
        emit('fallback', { reason });
      }
      return false;
    }

    // 创建播放器
    player = new LowLatencyPlayer();

    // 注册事件回调
    player.on('ready', () => {
      console.log('[LowLatencyPlayer] 播放器就绪');
      emit('ready');
    });

    player.on('firstFrame', (frame) => {
      console.log('[LowLatencyPlayer] 第一帧:', frame.width, 'x', frame.height);
      mjpegSrc.value = player.mjpegUrl || '';
      status.value = 'playing';
      width.value = frame.width;
      height.value = frame.height;
      emit('playing');
    });

    player.on('frame', (frame) => {
      // 帧回调，用于调试
    });

    player.on('stats', (stats) => {
      latency.value = stats.latency_ms || 0;
      fps.value = stats.fps || 0;
      if (stats.width) {width.value = stats.width;}
      if (stats.height) {height.value = stats.height;}
      emit('stats', stats);
    });

    player.on('error', (error) => {
      console.error('[LowLatencyPlayer] 播放器错误:', error);
      errorMessage.value = error?.message || error?.toString() || '播放错误';
      status.value = 'error';
      emit('error', error);
    });

    player.on('stop', () => {
      console.log('[LowLatencyPlayer] 播放已停止');
      status.value = 'idle';
      emit('stopped');
    });

    player.on('pause', () => {
      isPaused.value = true;
      emit('paused');
    });

    player.on('resume', () => {
      isPaused.value = false;
      emit('playing');
    });

    return true;

  } catch (error) {
    console.error('[LowLatencyPlayer] 初始化失败:', error);
    errorMessage.value = error?.message || '初始化失败';
    status.value = 'error';
    return false;
  }
};

/**
 * 开始播放
 */
const startPlay = async () => {
  if (!props.sourceUrl) {
    errorMessage.value = '请配置视频源 URL';
    status.value = 'error';
    return;
  }

  // 检测 ONVIF 设备服务端点，阻止将其作为视频流地址传给 GStreamer
  if (/^https?:\/\/[^/]+\/onvif\//i.test(props.sourceUrl)) {
    console.error('[LowLatencyPlayer] 检测到 ONVIF 设备服务端点，不是有效的视频流地址:', props.sourceUrl);
    errorMessage.value = 'ONVIF 设备服务端点不是视频流地址，请配置正确的 RTSP 地址';
    status.value = 'error';
    emit('error', new Error('无效的 URL: ONVIF 设备服务端点不能作为视频流播放'));
    return;
  }

  status.value = 'loading';
  loadingMessage.value = '正在连接流...';

  try {
    // 初始化播放器（如果尚未初始化）
    if (!player) {
      const initialized = await initPlayer();
      if (!initialized) {
        return;
      }
    }

    // 启动播放
    await player.startPlayback({
      url: props.sourceUrl,
      windowLabel: props.windowLabel,
      enableHwAccel: hardwareAccelEnabled.value,
      username: props.username,
      password: props.password,
      useTcp: settings.value.useTcp,
      bufferSize: settings.value.bufferSize,
      maxDelay: settings.value.maxDelay
    });

    // 获取 MJPEG URL 并立即开始渲染
    if (player.mjpegUrl) {
      mjpegSrc.value = player.mjpegUrl;
      status.value = 'playing';
      console.log('[LowLatencyPlayer] 使用 MJPEG URL 渲染:', player.mjpegUrl);
    }

    playMode.value = hardwareAccelEnabled.value ? '低延迟 GPU' : '低延迟 CPU';
    ElMessage.success('低延迟播放已启动');

  } catch (error) {
    console.error('[LowLatencyPlayer] 启动播放失败:', error);
    errorMessage.value = error?.message || '启动播放失败';
    status.value = 'error';
  }
};

/**
 * 停止播放
 */
const stop = async () => {
  if (player) {
    await player.stop();
  }
  status.value = 'idle';
  latency.value = 0;
  width.value = 0;
  height.value = 0;
  fps.value = 0;
  isPaused.value = false;
};

/**
 * 切换播放/暂停
 */
const togglePlay = async () => {
  if (!player) {return;}

  if (isPaused.value) {
    await player.resume();
  } else {
    await player.pause();
  }
};

/**
 * 重新连接
 */
const reconnect = () => {
  stop();
  nextTick(() => {
    startPlay();
  });
};

/**
 * 使用降级方案
 */
const useFallback = () => {
  emit('fallback', { reason: '切换到标准播放模式' });
};

/**
 * 硬件加速开关变化
 */
const onHwAccelChange = async (enabled) => {
  if (status.value === 'playing') {
    // 重新启动以应用更改
    await stop();
    await startPlay();
  }
};

/**
 * 应用设置
 */
const applySettings = async () => {
  showSettings.value = false;
  
  if (status.value === 'playing') {
    // 重新启动以应用新设置
    await stop();
    await startPlay();
  }
};

// 监听 sourceUrl 变化
watch(() => props.sourceUrl, (newUrl, oldUrl) => {
  if (newUrl && newUrl !== oldUrl) {
    stop();
    nextTick(() => {
      startPlay();
    });
  }
});

// 生命周期
onMounted(async () => {
  if (props.sourceUrl) {
    await startPlay();
  }
});

onBeforeUnmount(async () => {
  if (player) {
    await player.destroy();
    player = null;
  }
});

// 暴露方法
defineExpose({
  startPlay,
  stop,
  togglePlay,
  reconnect,
  getPlayer: () => player,
  getImgElement: () => imgRef.value
});
</script>

<style scoped>
.low-latency-player {
  width: 100%;
  height: 100%;
  position: relative;
  overflow: hidden;
  background: #000;
  border-radius: 8px;
}

.state-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: #fff;
  background: #1a1a1a;
}

.loading {
  color: #409eff;
}

.error {
  color: #f56c6c;
}

.empty {
  color: #909399;
}

.state-container p {
  margin: 16px 0 8px 0;
  font-size: 16px;
}

.state-container small {
  font-size: 12px;
  opacity: 0.8;
}

.state-container .el-button {
  margin-top: 12px;
}

.player-container {
  width: 100%;
  height: 100%;
  position: relative;
}

.render-canvas {
  width: 100%;
  height: 100%;
  object-fit: contain;
  background: #000;
}

.render-img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  background: #000;
  display: block;
}

.info-overlay {
  position: absolute;
  top: 8px;
  right: 8px;
  background: rgba(0, 0, 0, 0.75);
  padding: 8px 12px;
  border-radius: 6px;
  font-size: 12px;
  color: #fff;
}

.info-row {
  display: flex;
  gap: 6px;
  margin-bottom: 6px;
}

.badge {
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 11px;
  font-weight: 500;
}

.badge.low-latency {
  background: linear-gradient(135deg, #67c23a, #85ce61);
  color: #fff;
}

.badge.mode {
  background: #409eff;
  color: #fff;
}

.stats-row {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.stat {
  display: flex;
  justify-content: space-between;
  gap: 12px;
}

.stat .label {
  color: #909399;
}

.stat .value {
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}

.stat .value.good {
  color: #67c23a;
}

.stat .value.warning {
  color: #e6a23c;
}

.control-bar {
  position: absolute;
  bottom: 8px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 12px;
  background: rgba(0, 0, 0, 0.75);
  padding: 8px 12px;
  border-radius: 6px;
}

.form-tip {
  display: block;
  font-size: 11px;
  color: #909399;
  margin-top: 2px;
}
</style>
