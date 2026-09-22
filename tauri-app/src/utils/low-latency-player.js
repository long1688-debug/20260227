/**
 * 低延迟视频播放器 API 包装器（MJPEG HTTP 推流版）
 *
 * 使用 Rust 端 GStreamer 解码 → JPEG 编码 → MJPEG HTTP 推流，
 * 前端通过 <img> 标签直接加载 MJPEG URL，零 JS 渲染开销。
 *
 * @example
 * import { LowLatencyPlayer } from '@/utils/low-latency-player';
 *
 * const player = new LowLatencyPlayer();
 * const sessionId = await player.startPlayback({
 *   url: 'rtsp://camera.example.com:554/stream',
 *   targetElement: document.getElementById('video-container'),
 * });
 */

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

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
    this.mjpegUrl = null;
    this.isPlaying = false;
    this.callbacks = new Map();
    this.unlistenError = null;
    this.statsInterval = null;
    this.imgElement = null;
    this._targetElement = null;
    this._reconnectTimer = null;
    this._firstFrameReceived = false;
    // 🎯 自动重连状态
    this._reconnectAttempts = 0;
    this._maxReconnectAttempts = 5;
    this._reconnectDelay = 2000;  // 初始重连延迟 2 秒
    this._reconnectMaxDelay = 15000;  // 最大重连延迟 15 秒
    this._isAutoReconnecting = false;
    this._lastOptions = null;  // 保存启动参数，供重连使用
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
   * 注册事件回调
   * 支持的事件：ready, error, stop, streamInfo, stats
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
   * @param {Object} options
   * @param {string} options.url - RTSP 地址
   * @param {HTMLElement} options.targetElement - 挂载 <img> 的容器元素
   * @param {string} [options.windowLabel='main']
   * @param {boolean} [options.enableHwAccel=true]
   * @param {number} [options.videoWidth=640]
   * @param {number} [options.videoHeight=480]
   * @param {number} [options.frameRate=15]
   * @param {string} [options.username]
   * @param {string} [options.password]
   * @param {boolean} [options.useTcp=true]
   * @param {number} [options.bufferSize=10]
   * @param {number} [options.maxDelay=50]
   * @param {boolean} [options.nativeResolution=false]
   */
  async startPlayback(options) {
    const {
      url,
      targetElement,
      windowLabel = 'main',
      enableHwAccel = true,
      videoWidth = 640,
      videoHeight = 480,
      frameRate = 15,
      username,
      password,
      useTcp = true,
      bufferSize = 10,
      maxDelay = 50,
      nativeResolution = false
    } = options;

    this._targetElement = targetElement || null;
    this._firstFrameReceived = false;
    this.isPlaying = false;
    this._lastOptions = options;  // 🎯 保存参数供重连使用
    this._reconnectAttempts = 0;
    this._isAutoReconnecting = false;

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

      // 注册错误事件监听器（含自动重连逻辑）
      this.unlistenError = await listen('llp_error', (event) => {
        const errSessionId = event.payload?.session_id || event.payload?.sessionId;
        if (this.sessionId && errSessionId && errSessionId !== this.sessionId) {
          return;
        }
        console.error('[LowLatencyPlayer] 收到 llp_error 事件:', event.payload);
        this.emit('error', new Error(`播放错误: ${event.payload.error}`));
        // 🎯 自动重连：收到致命错误后尝试重新建立流
        this._scheduleReconnect();
      });

      // 调用后端命令
      const invokeWidth = nativeResolution ? 0 : (videoWidth || undefined);
      const invokeHeight = nativeResolution ? 0 : (videoHeight || undefined);

      this.sessionId = await safeInvoke('llp_start_playback', {
        url: finalUrl,
        windowLabel,
        enableHwAccel,
        previewWidth: invokeWidth,
        previewHeight: invokeHeight,
        fps: frameRate || undefined,
      });

      console.log('[LowLatencyPlayer] 播放已启动，会话 ID:', this.sessionId);

      // 获取 MJPEG URL
      const sessionInfo = await this.getSessionInfo();
      if (sessionInfo?.mjpeg_url) {
        this.mjpegUrl = sessionInfo.mjpeg_url;
        console.log('[LowLatencyPlayer] MJPEG URL:', this.mjpegUrl);
        this._attachImage();
      } else {
        console.warn('[LowLatencyPlayer] 后端未返回 mjpeg_url，尝试轮询获取');
        await this._pollMjpegUrl();
      }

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
   * 轮询获取 MJPEG URL（后端启动 HTTP 服务需要时间）
   */
  async _pollMjpegUrl(retries = 10, interval = 500) {
    for (let i = 0; i < retries; i++) {
      const info = await this.getSessionInfo();
      if (info?.mjpeg_url) {
        this.mjpegUrl = info.mjpeg_url;
        console.log('[LowLatencyPlayer] MJPEG URL (轮询获取):', this.mjpegUrl);
        this._attachImage();
        return;
      }
      await new Promise(r => setTimeout(r, interval));
    }
    console.error('[LowLatencyPlayer] 未能获取 MJPEG URL');
    this.emit('error', new Error('未能获取 MJPEG 推流地址'));
  }

  /**
   * 创建/挂载 <img> 元素到目标容器
   */
  _attachImage() {
    if (!this.mjpegUrl) {return;}

    // 如果外部已提供 targetElement，创建 img 并挂载
    if (this._targetElement) {
      if (!this.imgElement) {
        this.imgElement = document.createElement('img');
        this.imgElement.style.width = '100%';
        this.imgElement.style.height = '100%';
        this.imgElement.style.objectFit = 'contain';
        this.imgElement.style.display = 'block';
        this.imgElement.alt = '低延迟视频流';
        this.imgElement.onload = () => {
          if (!this._firstFrameReceived) {
            this._firstFrameReceived = true;
            this.isPlaying = true;
            console.log('[LowLatencyPlayer] 首帧已加载');
            this.emit('firstFrame', { mjpegUrl: this.mjpegUrl });
          }
        };
        this.imgElement.onerror = () => {
          // MJPEG 流断开后自动重连（浏览器会重试 multipart 流）
          console.debug('[LowLatencyPlayer] img 加载错误，等待自动重连');
        };
      }
      this.imgElement.src = this.mjpegUrl;

      // 只在尚未挂载时插入
      if (!this.imgElement.parentNode) {
        this._targetElement.innerHTML = '';
        this._targetElement.appendChild(this.imgElement);
      }
    }
  }

  /**
   * 🎯 调度自动重连（指数退避）
   * 收到 llp_error 致命错误后调用，尝试重新建立 GStreamer 管道
   */
  _scheduleReconnect() {
    // 防止重复调度
    if (this._isAutoReconnecting || this._reconnectTimer) {return;}

    if (this._reconnectAttempts >= this._maxReconnectAttempts) {
      console.warn(`[LowLatencyPlayer] 已达最大重连次数 (${this._maxReconnectAttempts})，停止自动重连`);
      this._isAutoReconnecting = false;
      return;
    }

    this._isAutoReconnecting = true;
    this._reconnectAttempts++;

    // 指数退避: 2s, 4s, 8s, 15s (cap), 15s
    const delay = Math.min(
      this._reconnectDelay * Math.pow(2, this._reconnectAttempts - 1),
      this._reconnectMaxDelay
    );

    console.log(`[LowLatencyPlayer] 🔁 将在 ${delay}ms 后尝试第 ${this._reconnectAttempts} 次重连...`);
    this.emit('reconnecting', { attempt: this._reconnectAttempts, delay });

    this._reconnectTimer = setTimeout(() => {
      this._reconnectTimer = null;
      this._doReconnect();
    }, delay);
  }

  /**
   * 🎯 执行重连：清理旧会话 → 重新启动播放
   */
  async _doReconnect() {
    if (!this._lastOptions) {
      console.warn('[LowLatencyPlayer] 无可用的启动参数，无法重连');
      this._isAutoReconnecting = false;
      return;
    }

    console.log(`[LowLatencyPlayer] 🔁 开始第 ${this._reconnectAttempts} 次重连...`);

    try {
      // 1. 清理旧的错误监听器
      if (this.unlistenError) {
        try { await this.unlistenError(); } catch (e) { /* ignore */ }
        this.unlistenError = null;
      }

      // 2. 停止旧的后端会话（如果还存在）
      if (this.sessionId) {
        await safeInvoke('llp_stop_playback', { sessionId: this.sessionId });
        this.sessionId = null;
      }

      // 3. 停止统计轮询
      if (this.statsInterval) {
        clearInterval(this.statsInterval);
        this.statsInterval = null;
      }

      // 4. 重置播放状态（保留 DOM 元素和参数）
      this.isPlaying = false;
      this._firstFrameReceived = false;
      this.mjpegUrl = null;

      // 5. 短暂等待，让 GStreamer 管道完全释放
      await new Promise(r => setTimeout(r, 500));

      // 6. 重新启动播放（不重置 _reconnectAttempts，startPlayback 中成功后会重置）
      await this.startPlayback(this._lastOptions);

      // 7. 重连成功
      console.log('[LowLatencyPlayer] ✅ 重连成功');
      this._isAutoReconnecting = false;
      this._reconnectAttempts = 0;
      this.emit('reconnected');

    } catch (error) {
      console.error(`[LowLatencyPlayer] ❌ 第 ${this._reconnectAttempts} 次重连失败:`, error);
      this._isAutoReconnecting = false;
      // 继续尝试下一次重连
      this._scheduleReconnect();
    }
  }

  /**
   * 获取 MJPEG URL（供外部组件自行创建 <img> 标签）
   */
  getMjpegUrl() {
    return this.mjpegUrl;
  }

  /**
   * 获取 <img> 元素引用（供外部组件直接使用）
   */
  getImgElement() {
    return this.imgElement;
  }

  /**
   * 启动性能统计轮询
   */
  startStatsPolling() {
    this.statsInterval = setInterval(async () => {
      if (!this.sessionId) {return;}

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
        // 忽略统计轮询错误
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

      // 停止重连定时器
      if (this._reconnectTimer) {
        clearTimeout(this._reconnectTimer);
        this._reconnectTimer = null;
      }

      // 移除 img 元素
      if (this.imgElement) {
        this.imgElement.src = '';
        if (this.imgElement.parentNode) {
          this.imgElement.parentNode.removeChild(this.imgElement);
        }
        this.imgElement = null;
      }

      // 移除错误监听器
      if (this.unlistenError) {
        await this.unlistenError();
        this.unlistenError = null;
      }

      // 调用后端命令
      await safeInvoke('llp_stop_playback', {
        sessionId: this.sessionId
      });

      this.isPlaying = false;
      this.sessionId = null;
      this.mjpegUrl = null;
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
    if (!this.sessionId) {return;}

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
    if (!this.sessionId) {return;}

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
    if (!this.sessionId) {return null;}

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
    if (!sessionInfo) {return null;}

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

    // 清理回调
    this.callbacks.clear();
    this._targetElement = null;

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
