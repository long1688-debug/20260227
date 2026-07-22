/**
 * RenderSourceAirplay - AirPlay 投屏数据源
 */
import { RenderSource } from './RenderSource.js';

export class RenderSourceAirplay extends RenderSource {
  constructor(options = {}) {
    super({ ...options, type: 'airplay' });
    
    this._deviceId = options.deviceId || '';
    this._airplaySession = null;
    
    // 视频元素用于预览
    this._videoElement = null;
    
    // 状态
    this._isConnecting = false;
  }
  
  /**
   * 初始化 AirPlay 连接
   */
  async _initialize() {
    this._isConnecting = true;
    
    try {
      // 创建视频元素
      this._videoElement = document.createElement('video');
      this._videoElement.muted = true;
      this._videoElement.autoplay = true;
      this._videoElement.playsinline = true;
      
      // 尝试建立 AirPlay 连接
      // 实际项目中需要使用原生 AirPlay API 或第三方库
      await this._establishConnection();
      
      this._isConnecting = false;
      this._isReady = true;
      this._emit('ready');
      
      console.log(`[RenderSourceAirplay] AirPlay 连接成功: ${this._deviceId}`);
    } catch (error) {
      this._isConnecting = false;
      throw error;
    }
  }
  
  /**
   * 建立 AirPlay 连接
   */
  async _establishConnection() {
    if (typeof window.WebKitPlaybackTargetAvailabilityEvent === 'undefined') {
      throw new Error('当前浏览器不支持 AirPlay 投屏，请使用 Safari 浏览器');
    }
  }
  
  /**
   * 播放
   */
  async play() {
    if (!this._isReady) {
      await this.init();
    }
    
    if (this._videoElement) {
      try {
        await this._videoElement.play();
      } catch (error) {
        console.warn('[RenderSourceAirplay] 播放失败:', error);
      }
    }
    
    this._isPlaying = true;
    this._emit('play');
  }
  
  /**
   * 暂停
   */
  pause() {
    if (this._videoElement) {
      this._videoElement.pause();
    }
    super.pause();
  }
  
  /**
   * 停止
   */
  stop() {
    if (this._videoElement) {
      this._videoElement.pause();
      this._videoElement.currentTime = 0;
    }
    super.stop();
  }
  
  /**
   * 断开连接
   */
  disconnect() {
    this._isPlaying = false;
    this._isReady = false;
    
    if (this._airplaySession) {
      // 断开 AirPlay 会话
      this._airplaySession = null;
    }
    
    this._emit('stop');
    console.log('[RenderSourceAirplay] AirPlay 连接已断开');
  }
  
  /**
   * 获取视频元素
   */
  get videoElement() {
    return this._videoElement;
  }
  
  /**
   * 获取设备ID
   */
  get deviceId() {
    return this._deviceId;
  }
  
  /**
   * 是否正在连接
   */
  get isConnecting() {
    return this._isConnecting;
  }
  
  /**
   * 释放资源
   */
  dispose() {
    this.disconnect();
    
    if (this._videoElement) {
      this._videoElement.src = '';
      this._videoElement = null;
    }
    
    super.dispose();
  }
  
  /**
   * 静态方法：获取可用的 AirPlay 设备列表
   * AirPlay 设备发现需要原生平台 API 支持，Web 环境下无法自动发现
   * 用户通过浏览器原生的 AirPlay 按钮手动选择设备
   */
  static async getDevices() {
    // Web 环境下无法自动发现 AirPlay 设备
    // 检查浏览器是否支持 AirPlay
    if (typeof window !== 'undefined' && window.WebKitPlaybackTargetAvailabilityEvent) {
      console.log('[RenderSourceAirplay] 浏览器支持 AirPlay，请通过原生 AirPlay 按钮选择设备');
    } else {
      console.warn('[RenderSourceAirplay] 当前环境不支持 AirPlay 自动发现');
    }
    return [];
  }
}
