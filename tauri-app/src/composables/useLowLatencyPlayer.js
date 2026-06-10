/**
 * 低延迟播放器 Composable
 * 
 * 在 Vue 组件中使用的组合式函数
 * 
 * @example
 * import { useLowLatencyPlayer } from '@/composables/useLowLatencyPlayer';
 * 
 * const {
 *   player,
 *   status,
 *   stats,
 *   isPlaying,
 *   error,
 *   play,
 *   stop,
 *   pause,
 *   resume
 * } = useLowLatencyPlayer();
 */

import { ref, onBeforeUnmount, shallowRef } from 'vue';
import { LowLatencyPlayer } from '@/utils/low-latency-player.js';
import { ElMessage } from 'element-plus';

// ==================== 类型定义 ====================

/**
 * 播放器状态
 */
export const PlayerStatus = {
  IDLE: 'idle',
  LOADING: 'loading',
  PLAYING: 'playing',
  PAUSED: 'paused',
  ERROR: 'error'
};

// ==================== Composable ====================

/**
 * 低延迟播放器 Composable
 * 
 * @param {Object} options 配置选项
 * @param {string} options.windowLabel 窗口标签
 * @param {boolean} options.enableHwAccel 默认是否启用硬件加速
 * @param {number} options.maxDelay 最大延迟（毫秒）
 * @param {number} options.bufferSize 缓冲区大小
 * @param {boolean} options.enableFallback 是否启用降级方案
 */
export function useLowLatencyPlayer(options = {}) {
  // ==================== 状态 ====================

  /** 播放器状态 */
  const status = ref(PlayerStatus.IDLE);

  /** 错误信息 */
  const error = ref(null);

  /** 性能统计 */
  const stats = ref({
    latency_ms: 0,
    fps: 0,
    width: 0,
    height: 0
  });

  /** 是否正在播放 */
  const isPlaying = ref(false);

  /** 是否暂停 */
  const isPaused = ref(false);

  /** 会话 ID */
  const sessionId = ref(null);

  /** 是否支持低延迟模式 */
  const isSupported = ref(false);

  /** 检查支持状态 */
  const checkSupport = async () => {
    const result = await LowLatencyPlayer.checkSupport();
    isSupported.value = result.supported;
    if (!result.supported) {
      console.warn('[useLowLatencyPlayer] 低延迟模式不支持:', result.reason);
    }
    return result.supported;
  };

  // ==================== 播放器实例 ====================

  /** 播放器实例（使用 shallowRef 避免深度响应） */
  const player = shallowRef(null);

  /** Canvas 引用 */
  const canvasRef = ref(null);

  /** 视频元素引用 */
  const videoRef = ref(null);

  // ==================== 方法 ====================

  /**
   * 初始化播放器
   */
  const initialize = async () => {
    try {
      await checkSupport();
      
      if (!isSupported.value) {
        return false;
      }

      // 创建播放器实例
      player.value = new LowLatencyPlayer();

      // 绑定 Canvas
      if (canvasRef.value) {
        player.value.bindCanvas(canvasRef.value);
      }

      // 绑定视频元素
      if (videoRef.value) {
        player.value.bindVideoElement(videoRef.value);
      }

      // 注册事件
      player.value.on('ready', () => {
        status.value = PlayerStatus.PLAYING;
        isPlaying.value = true;
        isPaused.value = false;
      });

      player.value.on('firstFrame', (frame) => {
        stats.value.width = frame.width;
        stats.value.height = frame.height;
      });

      player.value.on('stats', (newStats) => {
        stats.value = { ...stats.value, ...newStats };
      });

      player.value.on('error', (err) => {
        error.value = err;
        status.value = PlayerStatus.ERROR;
        isPlaying.value = false;
        console.error('[useLowLatencyPlayer] 播放错误:', err);
      });

      player.value.on('stop', () => {
        status.value = PlayerStatus.IDLE;
        isPlaying.value = false;
        isPaused.value = false;
        sessionId.value = null;
      });

      player.value.on('pause', () => {
        isPaused.value = true;
        status.value = PlayerStatus.PAUSED;
      });

      player.value.on('resume', () => {
        isPaused.value = false;
        status.value = PlayerStatus.PLAYING;
      });

      console.log('[useLowLatencyPlayer] 播放器已初始化');
      return true;

    } catch (err) {
      console.error('[useLowLatencyPlayer] 初始化失败:', err);
      error.value = err;
      return false;
    }
  };

  /**
   * 开始播放
   * 
   * @param {string} url 视频 URL
   * @param {Object} playOptions 播放选项
   */
  const play = async (url, playOptions = {}) => {
    if (!player.value) {
      const initialized = await initialize();
      if (!initialized) {
        throw new Error('播放器初始化失败');
      }
    }

    status.value = PlayerStatus.LOADING;
    error.value = null;

    try {
      const session = await player.value.startPlayback({
        url,
        windowLabel: options.windowLabel || 'main',
        enableHwAccel: playOptions.enableHwAccel ?? options.enableHwAccel ?? true,
        username: playOptions.username,
        password: playOptions.password,
        useTcp: playOptions.useTcp ?? true,
        bufferSize: playOptions.bufferSize ?? options.bufferSize ?? 10,
        maxDelay: playOptions.maxDelay ?? options.maxDelay ?? 50
      });

      sessionId.value = session;
      console.log('[useLowLatencyPlayer] 播放已开始:', session);
      
      return session;

    } catch (err) {
      console.error('[useLowLatencyPlayer] 播放失败:', err);
      error.value = err;
      status.value = PlayerStatus.ERROR;
      throw err;
    }
  };

  /**
   * 停止播放
   */
  const stop = async () => {
    if (!player.value) return;

    try {
      await player.value.stop();
      status.value = PlayerStatus.IDLE;
      isPlaying.value = false;
      isPaused.value = false;
      sessionId.value = null;
      stats.value = { latency_ms: 0, fps: 0, width: 0, height: 0 };

    } catch (err) {
      console.error('[useLowLatencyPlayer] 停止播放失败:', err);
      error.value = err;
    }
  };

  /**
   * 暂停播放
   */
  const pause = async () => {
    if (!player.value || !isPlaying.value) return;

    try {
      await player.value.pause();
    } catch (err) {
      console.error('[useLowLatencyPlayer] 暂停失败:', err);
      error.value = err;
    }
  };

  /**
   * 恢复播放
   */
  const resume = async () => {
    if (!player.value || !isPaused.value) return;

    try {
      await player.value.resume();
    } catch (err) {
      console.error('[useLowLatencyPlayer] 恢复失败:', err);
      error.value = err;
    }
  };

  /**
   * 切换播放/暂停
   */
  const togglePlayPause = async () => {
    if (isPaused.value) {
      await resume();
    } else if (isPlaying.value) {
      await pause();
    }
  };

  /**
   * 获取会话信息
   */
  const getSessionInfo = async () => {
    if (!player.value) return null;
    return await player.value.getSessionInfo();
  };

  /**
   * 获取性能统计
   */
  const getStats = async () => {
    if (!player.value) return null;
    return await player.value.getPerformanceStats();
  };

  /**
   * 设置 Canvas 引用
   */
  const setCanvasRef = (el) => {
    canvasRef.value = el;
    if (player.value && el) {
      player.value.bindCanvas(el);
    }
  };

  /**
   * 设置视频元素引用
   */
  const setVideoRef = (el) => {
    videoRef.value = el;
    if (player.value && el) {
      player.value.bindVideoElement(el);
    }
  };

  // ==================== 生命周期 ====================

  onBeforeUnmount(async () => {
    await destroy();
  });

  /**
   * 销毁播放器
   */
  const destroy = async () => {
    if (player.value) {
      await player.value.destroy();
      player.value = null;
    }
    status.value = PlayerStatus.IDLE;
    isPlaying.value = false;
    isPaused.value = false;
    sessionId.value = null;
    stats.value = { latency_ms: 0, fps: 0, width: 0, height: 0 };
    error.value = null;
  };

  // ==================== 返回 ====================

  return {
    // 状态
    status,
    error,
    stats,
    isPlaying,
    isPaused,
    sessionId,
    isSupported,
    
    // 播放器实例
    player,
    canvasRef,
    videoRef,
    
    // 方法
    initialize,
    play,
    stop,
    pause,
    resume,
    togglePlayPause,
    getSessionInfo,
    getStats,
    setCanvasRef,
    setVideoRef,
    destroy,
    
    // 工具
    checkSupport,
    
    // 状态常量
    PlayerStatus
  };
}

// ==================== 批量播放器 Composable ====================

/**
 * 批量低延迟播放器 Composable
 * 
 * 用于管理多个低延迟播放器实例
 */
export function useMultiLowLatencyPlayer(options = {}) {
  const players = ref(new Map());
  const activeCount = ref(0);

  /**
   * 创建播放器
   */
  const createPlayer = (id) => {
    if (players.value.has(id)) {
      return players.value.get(id);
    }

    const playerState = useLowLatencyPlayer(options);
    players.value.set(id, playerState);
    return playerState;
  };

  /**
   * 获取播放器
   */
  const getPlayer = (id) => {
    return players.value.get(id);
  };

  /**
   * 移除播放器
   */
  const removePlayer = async (id) => {
    const playerState = players.value.get(id);
    if (playerState) {
      await playerState.destroy();
      players.value.delete(id);
    }
  };

  /**
   * 销毁所有播放器
   */
  const destroyAll = async () => {
    for (const [id, playerState] of players.value) {
      await playerState.destroy();
    }
    players.value.clear();
    activeCount.value = 0;
  };

  onBeforeUnmount(async () => {
    await destroyAll();
  });

  return {
    players,
    activeCount,
    createPlayer,
    getPlayer,
    removePlayer,
    destroyAll
  };
}
