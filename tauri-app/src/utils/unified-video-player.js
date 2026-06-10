/**
 * 统一视频源管理器
 * 
 * 统一使用 LowLatencyPlayer
 */

import { LowLatencyPlayer } from './low-latency-player.js';

export const PlayMode = {
  LOW_LATENCY: 'low_latency'
};

export const LatencyLevel = {
  ULTRA_LOW: { max: 50, mode: PlayMode.LOW_LATENCY }
};

const defaultConfig = {
  preferredMode: PlayMode.LOW_LATENCY,
  maxLatency: 100,
  enableHardwareAccel: true,
  enableFallback: false,
  heartbeatInterval: 5000,
  maxRetries: 3,
  retryDelay: 2000
};

export class UnifiedVideoPlayer {
  constructor(config = {}) {
    this.config = { ...defaultConfig, ...config };
    this.currentMode = PlayMode.LOW_LATENCY;
    this.sessionId = null;
    this.isPlaying = false;
    this.stats = {
      latency: 0,
      fps: 0,
      droppedFrames: 0,
      bitrate: 0
    };

    this.player = null;
    this.videoElement = null;
    this.canvas = null;
    this.ctx = null;

    this.callbacks = new Map();
    this.heartbeatTimer = null;
    this.retryCount = 0;
  }

  on(event, callback) {
    this.callbacks.set(event, callback);
  }

  emit(event, data) {
    const callback = this.callbacks.get(event);
    if (callback) {
      callback(data);
    }
  }

  async initialize(videoElement, canvas) {
    this.videoElement = videoElement;
    this.canvas = canvas;
    if (canvas) {
      this.ctx = canvas.getContext('2d');
    }

    const llpSupport = await LowLatencyPlayer.checkSupport();
    this.lowLatencySupported = llpSupport.supported;

    console.log('[UnifiedVideoPlayer] 初始化完成:', {
      lowLatencySupported: this.lowLatencySupported
    });
  }

  async play(url, options = {}) {
    const {
      enableHwAccel = this.config.enableHardwareAccel,
      username,
      password,
      windowLabel = 'main'
    } = options;

    this.retryCount = 0;

    try {
      return await this._playLowLatency(url, {
        enableHwAccel,
        username,
        password,
        windowLabel
      });
    } catch (error) {
      console.error('[UnifiedVideoPlayer] 播放失败:', error);
      throw error;
    }
  }

  async _playLowLatency(url, options) {
    if (!this.lowLatencySupported) {
      throw new Error('低延迟播放模式不支持');
    }

    await this.stop();

    this.player = new LowLatencyPlayer();

    this.player.on('ready', () => {
      this.isPlaying = true;
      this.emit('ready');
      this.startHeartbeat();
    });

    this.player.on('firstFrame', (frame) => {
      this.emit('firstFrame', { mode: PlayMode.LOW_LATENCY, frame });
    });

    this.player.on('stats', (stats) => {
      this.stats = stats;
      this.emit('stats', stats);
    });

    this.player.on('error', (error) => {
      this.emit('error', { mode: PlayMode.LOW_LATENCY, error });
    });

    this.sessionId = await this.player.startPlayback({
      url: options.url || url,
      windowLabel: options.windowLabel,
      enableHwAccel: options.enableHwAccel,
      username: options.username,
      password: options.password
    });

    console.log('[UnifiedVideoPlayer] 低延迟播放已启动:', this.sessionId);
    return this.sessionId;
  }

  async stop() {
    this.stopHeartbeat();

    if (this.player) {
      await this.player.destroy();
      this.player = null;
    }

    if (this.videoElement) {
      this.videoElement.pause();
      this.videoElement.src = '';
    }

    this.isPlaying = false;
    this.sessionId = null;
    this.emit('stop');
  }

  async pause() {
    if (!this.isPlaying) return;

    await this.player?.pause();
    this.emit('pause');
  }

  async resume() {
    await this.player?.resume();
    this.emit('resume');
  }

  startHeartbeat() {
    this.stopHeartbeat();

    this.heartbeatTimer = setInterval(async () => {
      if (!this.isPlaying) return;

      try {
        const sessionInfo = await this.player?.getSessionInfo();
        if (sessionInfo) {
          this.stats.latency = sessionInfo.latency_ms || 0;
          this.emit('stats', this.stats);

          if (this.stats.latency > this.config.maxLatency) {
            console.warn(`[UnifiedVideoPlayer] 延迟过高: ${this.stats.latency}ms`);
            this.emit('latencyWarning', this.stats.latency);
          }
        }
      } catch (error) {
        console.debug('[UnifiedVideoPlayer] 心跳检测失败:', error.message);
      }
    }, this.config.heartbeatInterval);
  }

  stopHeartbeat() {
    if (this.heartbeatTimer) {
      clearInterval(this.heartbeatTimer);
      this.heartbeatTimer = null;
    }
  }

  async destroy() {
    await this.stop();
    this.callbacks.clear();
    this.videoElement = null;
    this.canvas = null;
    this.ctx = null;
  }

  getCurrentMode() {
    return this.currentMode;
  }

  getStats() {
    return { ...this.stats };
  }

  isLowLatencyMode() {
    return this.currentMode === PlayMode.LOW_LATENCY;
  }
}

export function createUnifiedPlayer(config) {
  return new UnifiedVideoPlayer(config);
}

export function selectBestMode(url, config = {}) {
  return PlayMode.LOW_LATENCY;
}
