/**
 * 统一视频源管理器
 * 
 * 支持多种播放模式：
 * 1. 低延迟模式（LowLatency）- 使用 Rust FFmpeg/GStreamer 解码，< 50ms 延迟
 * 2. WebRTC 模式 - 使用 ZLMediaKit WebRTC，< 500ms 延迟
 * 3. FLV 模式 - 使用 FLV.js，< 1s 延迟
 * 4. 标准模式 - 使用原生 video 标签
 * 
 * 根据网络状况和延迟要求自动选择最佳模式
 */

import { LowLatencyPlayer } from './low-latency-player.js';
import { ZLMediaKitWebRTCPlayer } from './zlm-webrtc-player.js';
import flvjs from 'flv.js';

// ==================== 播放模式 ====================

export const PlayMode = {
  /** 低延迟模式 - Rust FFmpeg/GStreamer 解码 */
  LOW_LATENCY: 'low_latency',
  /** WebRTC 模式 - ZLMediaKit WebRTC */
  WEBRTC: 'webrtc',
  /** FLV 模式 - FLV.js 播放 */
  FLV: 'flv',
  /** 标准模式 - 原生 video 标签 */
  NATIVE: 'native'
};

// ==================== 延迟级别 ====================

export const LatencyLevel = {
  /** 超低延迟 < 50ms */
  ULTRA_LOW: { max: 50, mode: PlayMode.LOW_LATENCY },
  /** 低延迟 < 500ms */
  LOW: { max: 500, mode: PlayMode.WEBRTC },
  /** 中等延迟 < 2s */
  MEDIUM: { max: 2000, mode: PlayMode.FLV },
  /** 标准延迟 */
  STANDARD: { max: Infinity, mode: PlayMode.NATIVE }
};

// ==================== 配置 ====================

const defaultConfig = {
  /** 首选播放模式 */
  preferredMode: PlayMode.LOW_LATENCY,
  /** 最大延迟容忍（毫秒） */
  maxLatency: 100,
  /** 启用硬件加速 */
  enableHardwareAccel: true,
  /** 回退到其他模式 */
  enableFallback: true,
  /** 心跳间隔（毫秒） */
  heartbeatInterval: 5000,
  /** 重连次数 */
  maxRetries: 3,
  /** 重连延迟（毫秒） */
  retryDelay: 2000
};

// ==================== 统一播放器类 ====================

export class UnifiedVideoPlayer {
  constructor(config = {}) {
    this.config = { ...defaultConfig, ...config };
    this.currentMode = null;
    this.sessionId = null;
    this.isPlaying = false;
    this.stats = {
      latency: 0,
      fps: 0,
      droppedFrames: 0,
      bitrate: 0
    };
    
    // 各模式播放器实例
    this.lowLatencyPlayer = null;
    this.webrtcPlayer = null;
    this.flvPlayer = null;
    this.videoElement = null;
    this.canvas = null;
    this.ctx = null;
    
    // 回调函数
    this.callbacks = new Map();
    
    // 心跳定时器
    this.heartbeatTimer = null;
    this.retryCount = 0;
  }

  // ==================== 事件处理 ====================

  on(event, callback) {
    this.callbacks.set(event, callback);
  }

  emit(event, data) {
    const callback = this.callbacks.get(event);
    if (callback) {
      callback(data);
    }
  }

  // ==================== 初始化 ====================

  /**
   * 初始化播放器
   */
  async initialize(videoElement, canvas) {
    this.videoElement = videoElement;
    this.canvas = canvas;
    if (canvas) {
      this.ctx = canvas.getContext('2d');
    }

    // 检查低延迟模式支持
    const llpSupport = await LowLatencyPlayer.checkSupport();
    this.lowLatencySupported = llpSupport.supported;

    console.log('[UnifiedVideoPlayer] 初始化完成:', {
      lowLatencySupported: this.lowLatencySupported,
      preferredMode: this.config.preferredMode
    });
  }

  // ==================== 播放控制 ====================

  /**
   * 开始播放
   * @param url 视频 URL
   * @param options 播放选项
   */
  async play(url, options = {}) {
    const {
      mode = this.config.preferredMode,
      enableHwAccel = this.config.enableHardwareAccel,
      username,
      password,
      windowLabel = 'main'
    } = options;

    this.retryCount = 0;

    try {
      return await this._playWithMode(url, mode, {
        enableHwAccel,
        username,
        password,
        windowLabel
      });
    } catch (error) {
      console.error('[UnifiedVideoPlayer] 播放失败:', error);
      
      // 尝试降级
      if (this.config.enableFallback) {
        return await this._fallbackPlay(url, options);
      }
      
      throw error;
    }
  }

  /**
   * 使用指定模式播放
   */
  async _playWithMode(url, mode, options) {
    console.log('[UnifiedVideoPlayer] 尝试播放模式:', mode, url);

    // 停止当前播放
    await this.stop();

    switch (mode) {
      case PlayMode.LOW_LATENCY:
        return await this._playLowLatency(url, options);
      case PlayMode.WEBRTC:
        return await this._playWebRTC(url, options);
      case PlayMode.FLV:
        return await this._playFLV(url, options);
      case PlayMode.NATIVE:
        return await this._playNative(url, options);
      default:
        throw new Error(`不支持的播放模式: ${mode}`);
    }
  }

  /**
   * 低延迟播放
   */
  async _playLowLatency(url, options) {
    if (!this.lowLatencySupported) {
      throw new Error('低延迟播放模式不支持');
    }

    this.currentMode = PlayMode.LOW_LATENCY;
    
    // 创建低延迟播放器
    this.lowLatencyPlayer = new LowLatencyPlayer();
    
    if (this.canvas) {
      this.lowLatencyPlayer.bindCanvas(this.canvas);
    }
    
    if (this.videoElement) {
      this.lowLatencyPlayer.bindVideoElement(this.videoElement);
    }

    // 注册事件
    this.lowLatencyPlayer.on('ready', () => {
      this.isPlaying = true;
      this.emit('ready');
      this.startHeartbeat();
    });

    this.lowLatencyPlayer.on('firstFrame', (frame) => {
      this.emit('firstFrame', { mode: PlayMode.LOW_LATENCY, frame });
    });

    this.lowLatencyPlayer.on('stats', (stats) => {
      this.stats = stats;
      this.emit('stats', stats);
    });

    this.lowLatencyPlayer.on('error', (error) => {
      this.emit('error', { mode: PlayMode.LOW_LATENCY, error });
    });

    // 启动播放
    this.sessionId = await this.lowLatencyPlayer.startPlayback({
      url: options.url || url,
      windowLabel: options.windowLabel,
      enableHwAccel: options.enableHwAccel,
      username: options.username,
      password: options.password
    });

    console.log('[UnifiedVideoPlayer] 低延迟播放已启动:', this.sessionId);
    return this.sessionId;
  }

  /**
   * WebRTC 播放
   */
  async _playWebRTC(url, options) {
    this.currentMode = PlayMode.WEBRTC;

    // 从 URL 提取 ZLMediaKit 信息
    const webrtcUrl = this._convertToWebRTCUrl(url);
    if (!webrtcUrl) {
      throw new Error('无法转换为 WebRTC URL');
    }

    this.webrtcPlayer = new ZLMediaKitWebRTCPlayer();

    // 注册事件
    this.webrtcPlayer.on('ready', () => {
      this.isPlaying = true;
      this.emit('ready');
    });

    this.webrtcPlayer.on('stats', (stats) => {
      this.stats = { ...this.stats, ...stats };
      this.emit('stats', this.stats);
    });

    this.webrtcPlayer.on('error', (error) => {
      this.emit('error', { mode: PlayMode.WEBRTC, error });
    });

    // 播放
    await this.webrtcPlayer.play(webrtcUrl);
    
    this.sessionId = `webrtc_${Date.now()}`;
    return this.sessionId;
  }

  /**
   * FLV 播放
   */
  async _playFLV(url, options) {
    this.currentMode = PlayMode.FLV;

    if (!flvjs.isSupported()) {
      throw new Error('FLV.js 不支持');
    }

    const flvUrl = this._convertToFlvUrl(url);
    if (!flvUrl) {
      throw new Error('无法转换为 FLV URL');
    }

    this.flvPlayer = flvjs.createPlayer({
      type: 'flv',
      url: flvUrl,
      isLive: true,
      hasAudio: false,
      enableStashBuffer: false,
      stashInitialSize: 128
    });

    if (this.videoElement) {
      this.flvPlayer.attachMediaElement(this.videoElement);
    }

    // 事件监听
    this.flvPlayer.on(flvjs.Events.ERROR, (errorType, errorDetail, error) => {
      this.emit('error', { mode: PlayMode.FLV, error });
    });

    this.flvPlayer.on(flvjs.Events.METADATA_ARRIVED', () => {
      this.isPlaying = true;
      this.emit('ready');
    });

    await this.flvPlayer.load();
    await this.flvPlayer.play();

    this.sessionId = `flv_${Date.now()}`;
    return this.sessionId;
  }

  /**
   * 原生播放
   */
  async _playNative(url, options) {
    this.currentMode = PlayMode.NATIVE;

    if (!this.videoElement) {
      throw new Error('视频元素未设置');
    }

    this.videoElement.src = url;
    this.videoElement.muted = true;
    await this.videoElement.play();

    this.sessionId = `native_${Date.now()}`;
    this.isPlaying = true;
    this.emit('ready');

    return this.sessionId;
  }

  // ==================== 降级播放 ====================

  /**
   * 降级到其他播放模式
   */
  async _fallbackPlay(url, options) {
    const modeOrder = [
      PlayMode.LOW_LATENCY,
      PlayMode.WEBRTC,
      PlayMode.FLV,
      PlayMode.NATIVE
    ];

    const currentIndex = modeOrder.indexOf(this.currentMode);
    const fallbackModes = modeOrder.slice(currentIndex + 1);

    for (const mode of fallbackModes) {
      try {
        console.log(`[UnifiedVideoPlayer] 尝试降级到模式: ${mode}`);
        return await this._playWithMode(url, mode, options);
      } catch (error) {
        console.warn(`[UnifiedVideoPlayer] 模式 ${mode} 降级失败:`, error.message);
        continue;
      }
    }

    throw new Error('所有播放模式均失败');
  }

  // ==================== 停止播放 ====================

  /**
   * 停止播放
   */
  async stop() {
    this.stopHeartbeat();

    if (this.lowLatencyPlayer) {
      await this.lowLatencyPlayer.destroy();
      this.lowLatencyPlayer = null;
    }

    if (this.webrtcPlayer) {
      this.webrtcPlayer.stop();
      this.webrtcPlayer = null;
    }

    if (this.flvPlayer) {
      this.flvPlayer.pause();
      this.flvPlayer.unload();
      this.flvPlayer.detachMediaElement();
      this.flvPlayer = null;
    }

    if (this.videoElement) {
      this.videoElement.pause();
      this.videoElement.src = '';
    }

    this.isPlaying = false;
    this.currentMode = null;
    this.sessionId = null;
    this.emit('stop');
  }

  // ==================== 暂停/恢复 ====================

  async pause() {
    if (!this.isPlaying) return;

    switch (this.currentMode) {
      case PlayMode.LOW_LATENCY:
        await this.lowLatencyPlayer?.pause();
        break;
      case PlayMode.WEBRTC:
        // WebRTC 不支持暂停
        break;
      case PlayMode.FLV:
        this.flvPlayer?.pause();
        break;
      case PlayMode.NATIVE:
        this.videoElement?.pause();
        break;
    }

    this.emit('pause');
  }

  async resume() {
    switch (this.currentMode) {
      case PlayMode.LOW_LATENCY:
        await this.lowLatencyPlayer?.resume();
        break;
      case PlayMode.FLV:
        await this.flvPlayer?.play();
        break;
      case PlayMode.NATIVE:
        await this.videoElement?.play();
        break;
    }

    this.emit('resume');
  }

  // ==================== 心跳检测 ====================

  startHeartbeat() {
    this.stopHeartbeat();
    
    this.heartbeatTimer = setInterval(async () => {
      if (!this.isPlaying) return;

      try {
        const sessionInfo = await this.lowLatencyPlayer?.getSessionInfo();
        if (sessionInfo) {
          this.stats.latency = sessionInfo.latency_ms || 0;
          this.emit('stats', this.stats);

          // 检查延迟是否超过阈值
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

  // ==================== URL 转换 ====================

  /**
   * 转换为 WebRTC URL
   */
  _convertToWebRTCUrl(rtspUrl) {
    // 从 rtsp://example.com:554/stream 提取信息
    // 转换为 WebRTC 流地址
    // 需要 ZLMediaKit 服务器支持
    // 例如: http://zlmediakit:8080/webrtc/play?url=rtsp://...
    
    const match = rtspUrl.match(/rtsp:\/\/([^:]+):(\d+)\/(.+)/);
    if (!match) return null;

    const [, host, port, path] = match;
    
    // 这里需要根据实际的 ZLMediaKit 地址进行转换
    // 默认使用相对路径
    return `/webrtc/play?app=live&stream=${path.replace(/\//g, '_')}`;
  }

  /**
   * 转换为 FLV URL
   */
  _convertToFlvUrl(url) {
    // 类似 WebRTC URL 转换
    // 返回 ZLMediaKit 的 FLV 流地址
    // 例如: http://zlmediakit:8085/live/stream.flv
    
    const match = url.match(/rtsp:\/\/([^:]+):(\d+)\/(.+)/);
    if (!match) return null;

    const [, host, port, path] = match;
    return `/live/${path.replace(/\//g, '_')}.flv`;
  }

  // ==================== 销毁 ====================

  async destroy() {
    await this.stop();
    this.callbacks.clear();
    this.videoElement = null;
    this.canvas = null;
    this.ctx = null;
  }

  // ==================== 工具方法 ====================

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

// ==================== 创建实例 ====================

export function createUnifiedPlayer(config) {
  return new UnifiedVideoPlayer(config);
}

// ==================== 自动模式选择 ====================

/**
 * 根据 URL 类型和配置自动选择最佳播放模式
 */
export function selectBestMode(url, config = {}) {
  const { maxLatency = 100, preferLowLatency = true } = config;

  // RTSP 流
  if (url.startsWith('rtsp://')) {
    if (preferLowLatency && maxLatency < 50) {
      return PlayMode.LOW_LATENCY;
    } else if (maxLatency < 500) {
      return PlayMode.WEBRTC;
    } else {
      return PlayMode.FLV;
    }
  }

  // FLV 流
  if (url.includes('.flv') || url.includes('/live/')) {
    return PlayMode.FLV;
  }

  // 普通视频
  return PlayMode.NATIVE;
}
