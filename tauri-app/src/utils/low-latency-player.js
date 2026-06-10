/**
 * 低延迟视频播放器 API 包装器
 * 
 * 用于在 Tauri 桌面应用中实现 < 50ms 延迟的视频播放
 * 使用 Rust 端的 FFmpeg/GStreamer 解码，直接写入窗口表面
 * 
 * @example
 * import { LowLatencyPlayer } from '@/utils/low-latency-player';
 * 
 * const player = new LowLatencyPlayer();
 * await player.initialize();
 * const sessionId = await player.startPlayback({
 *   url: 'rtsp://camera.example.com:554/stream',
 *   windowLabel: 'main',
 *   enableHwAccel: true
 * });
 */

import { invoke, Channel } from '@tauri-apps/api/core';
import { listen, emit } from '@tauri-apps/api/event';

// ==================== 类型定义 ====================

/**
 * 像素格式
 */
export const PixelFormat = {
  RGBA: 'rgba',
  BGRA: 'bgra',
  YUV420P: 'yuv420p',
  NV12: 'nv12'
};

// ==================== 类型定义（注释形式） ====================
// VideoFrame: 视频帧数据
//   width: number, height: number, stride: number, data: number[], format: PixelFormat

// LowLatencySession: 低延迟播放会话
//   session_id: string, url: string, is_playing: boolean, is_paused: boolean
//   width: number, height: number, framerate: number, latency_ms: number
//   status: string, error_message?: string

// PlaybackOptions: 播放选项
//   url: string, windowLabel?: string, enableHwAccel?: boolean
//   videoWidth?: number, videoHeight?: number, frameRate?: number
//   username?: string, password?: string, useTcp?: boolean
//   bufferSize?: number, maxDelay?: number

// PerformanceStats: 性能统计
//   latency_ms: number, fps: number, dropped_frames: number
//   bitrate: number, buffer_health: number

// ==================== 安全 Invoke 包装 ====================

/**
 * 安全调用 Tauri 命令，消除回调 ID 错误
 */
async function safeInvoke(command, args = {}) {
  try {
    return await invoke(command, args);
  } catch (error) {
    const errMsg = error?.message || error?.toString?.() || String(error) || '';
    if (errMsg.includes('callback id') || errMsg.includes('Couldn\'t find callback')) {
      console.debug(`[LowLatencyPlayer] 忽略回调 ID 错误 (命令: ${command})`);
      return null;
    }
    throw error;
  }
}

// ==================== 低延迟播放器类 ====================

export class LowLatencyPlayer {
  constructor() {
    this.sessionId = null;
    this.isPlaying = false;
    this.callbacks = new Map();
    this.frameChannel = null;
    this.unlistenFrame = null;
    this.unlistenError = null;
    this.unlistenStats = null;
    this.statsInterval = null;
    this.canvas = null;
    this.ctx = null;
    this.videoElement = null;
    this._firstFrameReceived = false;
  }

  /**
   * 检查是否在 Tauri 环境中
   */
  static isAvailable() {
    return typeof window !== 'undefined' && window.__TAURI__ !== undefined;
  }

  /**
   * 检查后端是否支持低延迟播放
   */
  static async checkSupport() {
    if (!LowLatencyPlayer.isAvailable()) {
      return { supported: false, reason: '非 Tauri 环境' };
    }

    try {
      await safeInvoke('llp_get_active_sessions');
      return { supported: true };
    } catch (error) {
      const errMsg = error?.message || error?.toString?.() || String(error) || '';
      if (errMsg.includes('not a function') || errMsg.includes('Unknown command')) {
        return { supported: false, reason: '后端不支持低延迟播放器模块' };
      }
      return { supported: true };
    }
  }

  /**
   * 绑定视频元素
   */
  bindVideoElement(videoElement) {
    this.videoElement = videoElement;
  }

  /**
   * 绑定 Canvas 元素用于渲染
   */
  bindCanvas(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
  }

  /**
   * 注册事件回调
   */
  on(event, callback) {
    this.callbacks.set(event, callback);
  }

  /**
   * 触发事件
   */
  emit(event, data) {
    const callback = this.callbacks.get(event);
    if (callback) {
      callback(data);
    }
  }

  /**
   * 启动低延迟播放
   */
  async startPlayback(options) {
    const {
      url,
      windowLabel = 'main',
      enableHwAccel = true,
      videoWidth = 1920,
      videoHeight = 1080,
      frameRate = 30,
      username,
      password,
      useTcp = true,
      bufferSize = 10,
      maxDelay = 50
    } = options;

    // 生成会话 ID
    this.sessionId = `llp_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`;
    this._firstFrameReceived = false;
    this.isPlaying = false;

    try {
      // 处理认证信息
      let finalUrl = url;
      if (username && password) {
        const hasAuth = url.includes('@');
        if (!hasAuth) {
          const pos = url.indexOf('://');
          if (pos !== -1) {
            finalUrl = `${url.substring(0, pos + 3)}${username}:${password}@${url.substring(pos + 3)}`;
            console.log('[LowLatencyPlayer] 已添加认证信息到 URL');
          }
        }
      }

      console.log('[LowLatencyPlayer] 启动低延迟播放:', {
        url: finalUrl,
        windowLabel,
        enableHwAccel,
        bufferSize,
        maxDelay
      });

      // 创建帧数据接收 Channel
      this.frameChannel = new Channel((frameData) => {
        this.handleFrame(frameData);
      });

      // 调用后端命令
      this.sessionId = await safeInvoke('llp_start_playback', {
        url: finalUrl,
        windowLabel,
        enableHwAccel
      });

      console.log('[LowLatencyPlayer] 播放已启动，会话 ID:', this.sessionId);

      // 启动性能统计轮询
      this.startStatsPolling();

      // 触发就绪事件
      this.emit('ready');

      return this.sessionId;

    } catch (error) {
      console.error('[LowLatencyPlayer] 启动播放失败:', error);
      this.emit('error', error);
      throw error;
    }
  }

  /**
   * 处理接收到的视频帧
   */
  handleFrame(frameData) {
    if (!this._firstFrameReceived) {
      this._firstFrameReceived = true;
      this.isPlaying = true;
      console.log('[LowLatencyPlayer] 第一帧到达:', frameData.width, 'x', frameData.height);
      this.emit('firstFrame', frameData);
    }

    // 渲染帧到 Canvas
    this.renderFrame(frameData);

    // 触发帧事件
    this.emit('frame', frameData);
  }

  /**
   * 渲染视频帧到 Canvas
   */
  renderFrame(frameData) {
    // 如果绑定了 Canvas，使用 Canvas 渲染
    if (this.canvas && this.ctx) {
      this.renderToCanvas(frameData);
      return;
    }

    // 如果绑定了视频元素，尝试渲染到视频元素（可能不生效）
    if (this.videoElement) {
      this.renderToVideoElement(frameData);
    }
  }

  /**
   * 渲染帧到 Canvas
   */
  renderToCanvas(frameData) {
    if (!this.canvas || !this.ctx) return;

    try {
      const { width, height, data, format } = frameData;

      // 设置 Canvas 尺寸
      if (this.canvas.width !== width || this.canvas.height !== height) {
        this.canvas.width = width;
        this.canvas.height = height;
      }

      // 创建 ImageData
      const imageData = this.ctx.createImageData(width, height);
      const outputData = imageData.data;

      // 根据格式转换数据
      switch (format) {
        case PixelFormat.RGBA:
          this.copyRgbaData(data, outputData);
          break;
        case PixelFormat.BGRA:
          this.convertBgraToRgba(data, outputData);
          break;
        case PixelFormat.YUV420P:
          this.convertYuv420pToRgba(data, width, height, outputData);
          break;
        case PixelFormat.NV12:
          this.convertNv12ToRgba(data, width, height, outputData);
          break;
        default:
          this.copyRgbaData(data, outputData);
      }

      // 绘制到 Canvas
      this.ctx.putImageData(imageData, 0, 0);

    } catch (error) {
      console.warn('[LowLatencyPlayer] Canvas 渲染失败:', error);
    }
  }

  /**
   * 复制 RGBA 数据
   */
  copyRgbaData(data, outputData) {
    const minLen = Math.min(outputData.length, data.length);
    for (let i = 0; i < minLen; i++) {
      outputData[i] = data[i];
    }
    // 确保 alpha 通道
    for (let i = 3; i < outputData.length; i += 4) {
      if (i >= data.length) {
        outputData[i] = 255;
      }
    }
  }

  /**
   * BGRA 转 RGBA
   */
  convertBgraToRgba(data, outputData) {
    const pixelCount = Math.min(data.length / 4, outputData.length / 4);
    
    for (let i = 0; i < pixelCount; i++) {
      const srcIdx = i * 4;
      const dstIdx = i * 4;
      
      outputData[dstIdx] = data[srcIdx + 2];     // R
      outputData[dstIdx + 1] = data[srcIdx + 1]; // G
      outputData[dstIdx + 2] = data[srcIdx];     // B
      outputData[dstIdx + 3] = data[srcIdx + 3]; // A
    }
  }

  /**
   * YUV420P 转 RGBA
   */
  convertYuv420pToRgba(data, width, height, outputData) {
    const ySize = width * height;
    const uSize = Math.floor(width / 2) * Math.floor(height / 2);

    if (data.length < ySize * 1.5) return;

    const yData = data.slice(0, ySize);
    const uData = data.slice(ySize, ySize + uSize);
    const vData = data.slice(ySize + uSize, ySize + uSize + uSize);

    const halfWidth = Math.floor(width / 2);
    const halfHeight = Math.floor(height / 2);

    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const yIdx = y * width + x;
        const uIdx = Math.floor(y / 2) * halfWidth + Math.floor(x / 2);
        const vIdx = uIdx;

        const Y = yData[yIdx] || 0;
        const U = (uData[uIdx] || 0) - 128;
        const V = (vData[vIdx] || 0) - 128;

        // YUV 转 RGB
        const R = Math.round(Y + 1.402 * V);
        const G = Math.round(Y - 0.34414 * U - 0.71414 * V);
        const B = Math.round(Y + 1.772 * U);

        const dstIdx = (y * width + x) * 4;
        outputData[dstIdx] = Math.max(0, Math.min(255, R));
        outputData[dstIdx + 1] = Math.max(0, Math.min(255, G));
        outputData[dstIdx + 2] = Math.max(0, Math.min(255, B));
        outputData[dstIdx + 3] = 255;
      }
    }
  }

  /**
   * NV12 转 RGBA
   */
  convertNv12ToRgba(data, width, height, outputData) {
    const ySize = width * height;
    const uvSize = Math.floor(width / 2) * Math.floor(height / 2) * 2;

    if (data.length < ySize + uvSize) return;

    const yData = data.slice(0, ySize);
    const uvData = data.slice(ySize, ySize + uvSize);

    const halfWidth = Math.floor(width / 2);

    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const yIdx = y * width + x;
        const uvIdx = Math.floor(y / 2) * halfWidth * 2 + Math.floor(x / 2) * 2;

        const Y = yData[yIdx] || 0;
        const U = (uvData[uvIdx] || 0) - 128;
        const V = (uvData[uvIdx + 1] || 0) - 128;

        // YUV 转 RGB
        const R = Math.round(Y + 1.402 * V);
        const G = Math.round(Y - 0.34414 * U - 0.71414 * V);
        const B = Math.round(Y + 1.772 * U);

        const dstIdx = (y * width + x) * 4;
        outputData[dstIdx] = Math.max(0, Math.min(255, R));
        outputData[dstIdx + 1] = Math.max(0, Math.min(255, G));
        outputData[dstIdx + 2] = Math.max(0, Math.min(255, B));
        outputData[dstIdx + 3] = 255;
      }
    }
  }

  /**
   * 渲染到视频元素（备选方案）
   */
  renderToVideoElement(frameData) {
    // 注意：video 元素不支持直接写入像素数据
    // 这里只是记录，实际渲染需要通过 Canvas
    console.debug('[LowLatencyPlayer] 视频元素不支持直接渲染，使用 Canvas');
  }

  /**
   * 启动性能统计轮询
   */
  startStatsPolling() {
    this.statsInterval = setInterval(async () => {
      if (!this.sessionId) return;

      try {
        const sessionInfo = await this.getSessionInfo();
        if (sessionInfo) {
          this.emit('stats', {
            latency_ms: sessionInfo.latency_ms,
            fps: sessionInfo.framerate,
            width: sessionInfo.width,
            height: sessionInfo.height,
            status: sessionInfo.status
          });
        }
      } catch (error) {
        // 忽略错误
      }
    }, 1000);
  }

  /**
   * 停止播放
   */
  async stop() {
    if (!this.sessionId) {
      console.warn('[LowLatencyPlayer] 没有活跃的会话');
      return;
    }

    try {
      // 停止统计轮询
      if (this.statsInterval) {
        clearInterval(this.statsInterval);
        this.statsInterval = null;
      }

      // 调用后端命令
      await safeInvoke('llp_stop_playback', {
        sessionId: this.sessionId
      });

      this.isPlaying = false;
      this.sessionId = null;
      this._firstFrameReceived = false;

      console.log('[LowLatencyPlayer] 播放已停止');

      this.emit('stop');

    } catch (error) {
      console.error('[LowLatencyPlayer] 停止播放失败:', error);
      this.emit('error', error);
      throw error;
    }
  }

  /**
   * 暂停播放
   */
  async pause() {
    if (!this.sessionId) return;

    try {
      await safeInvoke('llp_pause_playback', {
        sessionId: this.sessionId
      });

      this.isPlaying = false;
      console.log('[LowLatencyPlayer] 播放已暂停');

      this.emit('pause');

    } catch (error) {
      console.error('[LowLatencyPlayer] 暂停播放失败:', error);
      throw error;
    }
  }

  /**
   * 恢复播放
   */
  async resume() {
    if (!this.sessionId) return;

    try {
      await safeInvoke('llp_resume_playback', {
        sessionId: this.sessionId
      });

      this.isPlaying = true;
      console.log('[LowLatencyPlayer] 播放已恢复');

      this.emit('resume');

    } catch (error) {
      console.error('[LowLatencyPlayer] 恢复播放失败:', error);
      throw error;
    }
  }

  /**
   * 获取会话信息
   */
  async getSessionInfo() {
    if (!this.sessionId) return null;

    try {
      return await safeInvoke('llp_get_session_info', {
        sessionId: this.sessionId
      });
    } catch (error) {
      console.debug('[LowLatencyPlayer] 获取会话信息失败:', error);
      return null;
    }
  }

  /**
   * 获取性能统计
   */
  async getPerformanceStats() {
    const sessionInfo = await this.getSessionInfo();
    if (!sessionInfo) return null;

    return {
      latency_ms: sessionInfo.latency_ms,
      fps: sessionInfo.framerate,
      dropped_frames: 0,
      bitrate: 0,
      buffer_health: 1.0
    };
  }

  /**
   * 获取活跃会话列表
   */
  static async getActiveSessions() {
    try {
      return await safeInvoke('llp_get_active_sessions');
    } catch (error) {
      console.error('[LowLatencyPlayer] 获取活跃会话失败:', error);
      return [];
    }
  }

  /**
   * 获取当前会话 ID
   */
  getSessionId() {
    return this.sessionId;
  }

  /**
   * 检查是否正在播放
   */
  getIsPlaying() {
    return this.isPlaying;
  }

  /**
   * 销毁播放器实例
   */
  async destroy() {
    await this.stop();

    // 清理事件监听器
    if (this.unlistenFrame) {
      this.unlistenFrame();
      this.unlistenFrame = null;
    }
    if (this.unlistenError) {
      this.unlistenError();
      this.unlistenError = null;
    }
    if (this.unlistenStats) {
      this.unlistenStats();
      this.unlistenStats = null;
    }

    // 清理回调
    this.callbacks.clear();

    // 清理画布
    this.canvas = null;
    this.ctx = null;
    this.videoElement = null;

    console.log('[LowLatencyPlayer] 播放器已销毁');
  }
}

// ==================== 工具函数 ====================

/**
 * 创建低延迟播放器实例
 */
export function createLowLatencyPlayer() {
  return new LowLatencyPlayer();
}

/**
 * 检查低延迟播放是否可用
 */
export async function isLowLatencyAvailable() {
  const result = await LowLatencyPlayer.checkSupport();
  return result.supported;
}

/**
 * 导出默认播放器类
 */
export default LowLatencyPlayer;
