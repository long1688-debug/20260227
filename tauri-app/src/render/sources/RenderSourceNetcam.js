/**
 * RenderSourceNetcam - 网络摄像头数据源
 * 统一使用 LowLatencyPlayer
 */
import { RenderSource } from './RenderSource.js';
import { LowLatencyPlayer, isLowLatencyAvailable } from '../../utils/low-latency-player.js';
import { VideoSegmentationPipeline } from '@/utils/VideoSegmentationPipeline.js';
import { createChromakeyStream, getSegmenter } from '@/utils/backgroundSegmentation.js';

export class RenderSourceNetcam extends RenderSource {
  constructor(options = {}) {
    super({ ...options, type: 'netcam' });

    const propsCredentials = options.properties?.credentials || options.properties || {};
    this._protocol = options.protocol || options.properties?.protocol || 'rtsp';
    this._credentials = {
      username: options.username || propsCredentials.username || '',
      password: options.password || propsCredentials.password || ''
    };
    this._streamType = options.streamType || 'tcp';

    // 使用探测到的原始分辨率作为目标分辨率（上限 1920x1080 以保障 IPC 传输性能）
    this._targetWidth = Math.min(options.originalWidth || options.properties?.originalWidth || 1920, 1920);
    this._targetHeight = Math.min(options.originalHeight || options.properties?.originalHeight || 1080, 1080);

    this._videoElement = null;
    this._playMode = 'low_latency';

    this._reconnectAttempts = 0;
    this._maxReconnectAttempts = 5;
    this._reconnectDelay = 3000;
    this._reconnectTimer = null;

    // 抠像相关
    this._segmentationPipeline = null;
    this._chromakeyController = null;
    this._segmentationMode = null;
    this._segmentationCanvas = null;
    this._aiKeyingEnabled = false;
    this._chromakeyEnabled = false;
    this._chromakeyConfig = {
      color: '0x00FF00',
      similarity: 0.4,
      blend: 0.1
    };
  }

  async _initialize() {
    return new Promise((resolve, reject) => {
      if (!this._videoElement) {
        this._videoElement = document.createElement('video');
        this._videoElement.muted = this._isMuted;
        this._videoElement.volume = this._volume;
        this._videoElement.autoplay = true;
        this._videoElement.playsinline = true;
      }

      if (this._protocol === 'rtsp') {
        this._setupRtspStream(resolve, reject);
      } else {
        reject(new Error('当前仅支持 RTSP 协议'));
      }
    });
  }

  async _setupRtspStream(resolve, reject) {
    try {
      const supported = await isLowLatencyAvailable();
      if (!supported) {
        reject(new Error('LowLatencyPlayer 不可用'));
        return;
      }
    } catch (e) {
      reject(new Error('检查 LowLatencyPlayer 失败: ' + e.message));
      return;
    }

    let rtspUrl = this._url;
    const addrMatch = rtspUrl.match(/^https?:\/\/([^:/]+)(?::(\d+))?/);
    if (addrMatch) {
      const ip = addrMatch[1];
      const port = parseInt(addrMatch[2] || '80', 10);
      const creds = this._properties?.credentials || this._properties || {};
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const uriResult = await invoke('get_onvif_stream_uri', {
          ip,
          port,
          username: creds.username || '',
          password: creds.password || ''
        });
        if (uriResult?.uri) {
          rtspUrl = uriResult.uri;
        }
      } catch (e) {
        console.warn('[RenderSourceNetcam] ONVIF 解析失败，使用原地址:', e.message);
      }
    }

    const streamId = this._properties?.networkCamera?.streamId || String(this.id);

    try {
      await this._startLowLatency(rtspUrl, streamId, resolve, reject);
    } catch (e) {
      reject(new Error('启动 LowLatencyPlayer 失败: ' + e.message));
    }
  }

  async _startLowLatency(rtspUrl, streamId, resolve, reject) {
    const parentEl = this._videoElement.parentElement;
    const canvas = document.createElement('canvas');
    if (parentEl) {
      const style = window.getComputedStyle(parentEl);
      if (style.position === 'static') {
        parentEl.style.position = 'relative';
      }
      this._videoElement.style.display = 'none';
      parentEl.insertBefore(canvas, parentEl.firstChild);
    }

    canvas.style.width = '100%';
    canvas.style.height = '100%';
    canvas.style.objectFit = 'contain';
    canvas.style.backgroundColor = '#000';
    canvas.style.position = 'absolute';
    canvas.style.top = '0';
    canvas.style.left = '0';
    canvas.style.zIndex = '10';
    canvas.style.pointerEvents = 'none';

    const player = new LowLatencyPlayer();

    player.on('firstFrame', () => {
      this._isReady = true;
      this._emit('ready');
      resolve();
    });

    // 🆕 添加帧事件监听，触发重绘
    player.on('frame', () => {
      this._emit('updated');
    });

    player.on('error', (error) => {
      console.error('[RenderSourceNetcam] LowLatencyPlayer 错误:', error);
      this._emit('error', { error });
      reject(new Error('播放错误'));
    });

    const sessionId = await player.startPlayback({
      url: rtspUrl,
      windowLabel: 'main',
      enableHwAccel: true,
      videoWidth: this._targetWidth,
      videoHeight: this._targetHeight,
      frameRate: 30,
      maxFps: 15,
      username: this._credentials.username,
      password: this._credentials.password,
      useTcp: true,
      bufferSize: 10,
      maxDelay: 50
    });

    this._player = player;
    this._canvas = canvas;
    this._sessionId = sessionId;
    this._playMode = 'low_latency';
  }

  async play() {
    if (!this._isReady) {
      await this.init();
    }

    if (this._player) {
      try {
        await this._player.resume();
      } catch (e) {
        console.warn('[RenderSourceNetcam] 恢复播放失败:', e);
        this._attemptReconnect();
      }
    }

    if (this._videoElement) {
      try {
        await this._videoElement.play();
      } catch (e) {
        console.warn('[RenderSourceNetcam] 原生播放失败:', e);
      }
    }

    this._isPlaying = true;
    this._emit('play');
  }

  async pause() {
    if (this._player) {
      try {
        await this._player.pause();
      } catch (e) {
        console.warn('[RenderSourceNetcam] 暂停失败:', e);
      }
    }

    if (this._videoElement) {
      this._videoElement.pause();
    }

    super.pause();
  }

  async stop() {
    if (this._videoElement) {
      this._videoElement.pause();
      this._videoElement.currentTime = 0;
    }

    if (this._player) {
      try {
        await this._player.destroy();
      } catch (e) {
        console.warn('[RenderSourceNetcam] 停止播放器失败:', e);
      } finally {
        this._player = null;
      }
    }

    if (this._canvas && this._canvas.parentElement) {
      this._canvas.parentElement.removeChild(this._canvas);
      this._canvas = null;
    }

    super.stop();
  }

  _attemptReconnect() {
    if (this._reconnectAttempts >= this._maxReconnectAttempts) {
      console.error('[RenderSourceNetcam] 达到最大重连次数');
      this._emit('error', { error: new Error('无法连接到网络摄像头') });
      return;
    }

    this._reconnectAttempts++;
    console.log(`[RenderSourceNetcam] 尝试重新连接 (${this._reconnectAttempts}/${this._maxReconnectAttempts})`);

    this._reconnectTimer = setTimeout(() => {
      this.stop().then(() => this.init().then(() => this.play()).catch(() => this._attemptReconnect()));
    }, this._reconnectDelay);
  }

  get videoElement() {
    return this._videoElement;
  }

  /**
   * 获取抠像画布
   */
  get segmentationCanvas() {
    return this._segmentationCanvas;
  }

  /**
   * 启用AI抠像
   */
  async enableAIKeying(options = {}) {
    if (!this._videoElement) {
      await this.init();
    }

    // 停止绿幕抠像
    if (this._chromakeyController) {
      this._chromakeyController.stop();
      this._chromakeyController = null;
    }

    // 预初始化指定模型（确保使用正确的模型类型）
    const modelType = options.model || 'isnet';
    try {
      await getSegmenter(modelType);
    } catch (e) {
      console.warn('[RenderSourceNetcam] 模型预加载失败，将在推理时自动加载:', e.message);
    }

    // 创建或获取抠像管道
    if (!this._segmentationPipeline) {
      this._segmentationPipeline = new VideoSegmentationPipeline({
        videoElement: this._videoElement,
        fps: options.fps || 15,
        minSize: 256,
        maxSize: 1024
      });
      this._segmentationCanvas = this._segmentationPipeline.outputCanvas;
    }

    // 启动抠像
    this._segmentationPipeline.start();
    this._segmentationMode = 'ai';
    this._aiKeyingEnabled = true;
    this._chromakeyEnabled = false;

    console.log('[RenderSourceNetcam] AI抠像已启用, 模型:', modelType);
  }

  /**
   * 启用绿幕抠像
   */
  async enableChromakey(options = {}) {
    if (!this._videoElement) {
      await this.init();
    }

    if (this._segmentationController) {
      this._segmentationController.stop();
      this._segmentationController = null;
    }

    this._chromakeyConfig = {
      color: options.color || '0x00FF00',
      similarity: options.similarity || 0.4,
      blend: options.blend || 0.1,
      backgroundImage: options.background_image || options.backgroundImage || null
    };

    this._segmentationController = createChromakeyStream(this._videoElement, {
      fps: 15,
      color: this._chromakeyConfig.color,
      similarity: this._chromakeyConfig.similarity,
      blend: this._chromakeyConfig.blend,
      backgroundImage: this._chromakeyConfig.backgroundImage,
      onProgress: () => { },
      onError: (err) => {
        console.error('[RenderSourceNetcam] 绿幕抠像错误:', err);
      }
    });

    await this._segmentationController.start();
    this._segmentationCanvas = this._segmentationController.canvas;
    this._segmentationMode = 'chroma';
    this._chromakeyEnabled = true;
    this._aiKeyingEnabled = false;

    console.log('[RenderSourceNetcam] 绿幕抠像已启用');
  }

  /**
   * 关闭抠像
   */
  disableSegmentation() {
    if (this._segmentationPipeline) {
      this._segmentationPipeline.stop();
    }

    if (this._chromakeyController) {
      this._chromakeyController.stop();
      this._chromakeyController = null;
    }

    this._segmentationCanvas = null;
    this._segmentationMode = null;
    this._aiKeyingEnabled = false;
    this._chromakeyEnabled = false;

    console.log('[RenderSourceNetcam] 抠像已关闭');
  }

  async dispose() {
    if (this._segmentationPipeline) {
      this._segmentationPipeline.dispose();
      this._segmentationPipeline = null;
    }

    if (this._chromakeyController) {
      this._chromakeyController.stop();
      this._chromakeyController = null;
    }

    if (this._reconnectTimer) {
      clearTimeout(this._reconnectTimer);
      this._reconnectTimer = null;
    }

    await this.stop();

    if (this._videoElement) {
      this._videoElement.src = '';
      this._videoElement.srcObject = null;
      this._videoElement = null;
    }

    this._segmentationCanvas = null;
    this._segmentationMode = null;
    this._aiKeyingEnabled = false;
    this._chromakeyEnabled = false;

    super.dispose();
  }

  get protocol() { return this._protocol; }
}
