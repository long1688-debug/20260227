/**
 * RenderSourceCamera - 本地摄像头数据源
 */
import { RenderSource } from './RenderSource.js';
import { VideoSegmentationPipeline } from '@/utils/VideoSegmentationPipeline.js';
import { createChromakeyStream, getSegmenter } from '@/utils/backgroundSegmentation.js';
import { buildLocalCameraVideoConstraints } from '@/utils/sharedCameraStream.js';

const sharedCameraStreams = new Map();

const isUsableStream = (stream) => {
  return Boolean(stream && stream.getVideoTracks().some(track => track.readyState === 'live'));
};

const cloneMediaStream = (stream) => {
  if (!stream || typeof stream.getTracks !== 'function') {return null;}

  try {
    const clonedStream = new MediaStream();
    stream.getTracks().forEach(track => clonedStream.addTrack(track.clone()));
    return clonedStream;
  } catch (error) {
    console.error('[RenderSourceCamera] 克隆摄像头流失败:', error);
    return stream;
  }
};

const acquireSharedCameraStream = async (deviceId, constraints) => {
  const key = deviceId || 'default-camera';
  const existing = sharedCameraStreams.get(key);

  if (existing && isUsableStream(existing.stream)) {
    existing.users += 1;
    return existing.stream;
  }

  if (existing) {
    existing.stream.getTracks().forEach(track => track.stop());
    sharedCameraStreams.delete(key);
  }

  const stream = await navigator.mediaDevices.getUserMedia(constraints);
  sharedCameraStreams.set(key, { stream, users: 1 });
  return stream;
};

const releaseSharedCameraStream = (deviceId, stream) => {
  const key = deviceId || 'default-camera';
  const record = sharedCameraStreams.get(key);

  if (!record || record.stream !== stream) {return;}

  record.users -= 1;

  if (record.users <= 0) {
    record.stream.getTracks().forEach(track => track.stop());
    sharedCameraStreams.delete(key);
  }
};

export class RenderSourceCamera extends RenderSource {
  constructor(options = {}) {
    super({ ...options, type: 'camera' });

    this._deviceId = options.deviceId || '';
    // 不强制宽高比，由设备返回其真实支持的分辨率（可能是 16:9，也可能是 4:3）
    this._constraints = options.constraints || {
      video: buildLocalCameraVideoConstraints(),
      audio: false
    };

    if (this._deviceId) {
      if (this._constraints.video === true) {
        this._constraints.video = { deviceId: this._deviceId };
      } else if (this._constraints.video) {
        this._constraints.video.deviceId = this._deviceId;
      }
    }

    // 视频元素用于预览
    this._videoElement = null;
    this._sharedStream = null;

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

  /**
   * 初始化摄像头
   */
  async _initialize() {
    if (this._stream && (!this._deviceId || isUsableStream(this._stream))) {
      this._stream = cloneMediaStream(this._stream) || this._stream;
      this._videoElement = document.createElement('video');
      this._videoElement.srcObject = this._stream;
      this._videoElement.muted = true;
      this._videoElement.autoplay = true;
      this._videoElement.playsinline = true;
      const videoTrack = this._stream.getVideoTracks()[0];
      if (videoTrack) {
        const settings = videoTrack.getSettings();
        this._properties.width = settings.width;
        this._properties.height = settings.height;
        this._properties.frameRate = settings.frameRate;
      }
      console.log(`[RenderSourceCamera] 复用已有流: ${this._deviceId || '默认设备'}`);
      return;
    }

    if (this._stream && !isUsableStream(this._stream)) {
      this._stream.getTracks().forEach(track => track.stop());
      this._stream = null;
    }

    this._sharedStream = await acquireSharedCameraStream(this._deviceId, this._constraints);
    this._stream = cloneMediaStream(this._sharedStream) || this._sharedStream;
    this._videoElement = document.createElement('video');
    this._videoElement.srcObject = this._stream;
    this._videoElement.muted = true;
    this._videoElement.autoplay = true;
    this._videoElement.playsinline = true;

    this._stream.getTracks().forEach(track => {
      track.addEventListener('ended', () => {
        this._isPlaying = false;
        this._emit('ended');
      });

      track.addEventListener('mute', () => {
        console.log('[RenderSourceCamera] 轨道静音');
      });

      track.addEventListener('unmute', () => {
        console.log('[RenderSourceCamera] 轨道取消静音');
      });
    });

    const videoTrack = this._stream.getVideoTracks()[0];
    if (videoTrack) {
      const settings = videoTrack.getSettings();
      this._properties.width = settings.width;
      this._properties.height = settings.height;
      this._properties.frameRate = settings.frameRate;
    }

    console.log(`[RenderSourceCamera] 摄像头初始化成功: ${this._deviceId || '默认设备'}`);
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
        console.warn('[RenderSourceCamera] 播放失败:', error);
      }
    }

    this._isPlaying = true;
    this._emit('play');
  }

  /**
   * 暂停
   */
  pause() {
    if (this._stream) {
      this._stream.getVideoTracks().forEach(track => {
        track.enabled = false;
      });
    }
    super.pause();
  }

  /**
   * 停止
   */
  stop() {
    if (this._stream) {
      this._stream.getVideoTracks().forEach(track => {
        track.enabled = true;
      });
    }
    super.stop();
  }

  /**
   * 切换摄像头
   */
  async switchCamera(deviceId) {
    // 停止当前流
    if (this._stream) {
      this.dispose();
    }

    // 设置新设备ID
    this._deviceId = deviceId;
    if (this._constraints.video === true) {
      this._constraints.video = { deviceId };
    } else if (this._constraints.video) {
      this._constraints.video.deviceId = deviceId;
    }
    this._isReady = false;
    this._stream = null;
    this._sharedStream = null;

    // 重新初始化
    await this.init();
    await this.play();
  }

  /**
   * 获取视频元素
   */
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
      console.warn('[RenderSourceCamera] 模型预加载失败，将在推理时自动加载:', e.message);
    }

    // 创建或获取抠像管道
    if (!this._segmentationPipeline) {
      this._segmentationPipeline = new VideoSegmentationPipeline({
        videoElement: this._videoElement,
        fps: options.fps ?? 30,
        minSize: 256,
        maxSize: 512
      });
      this._segmentationCanvas = this._segmentationPipeline.outputCanvas;
    }

    // 启动抠像
    this._segmentationPipeline.start();
    this._segmentationMode = 'ai';
    this._aiKeyingEnabled = true;
    this._chromakeyEnabled = false;

    console.log('[RenderSourceCamera] AI抠像已启用, 模型:', modelType);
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
        console.error('[RenderSourceCamera] 绿幕抠像错误:', err);
      }
    });

    await this._segmentationController.start();
    this._segmentationCanvas = this._segmentationController.canvas;
    this._segmentationMode = 'chroma';
    this._chromakeyEnabled = true;
    this._aiKeyingEnabled = false;

    console.log('[RenderSourceCamera] 绿幕抠像已启用');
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

    console.log('[RenderSourceCamera] 抠像已关闭');
  }

  /**
   * 获取设备ID
   */
  get deviceId() {
    return this._deviceId;
  }

  /**
   * 释放资源
   */
  dispose() {
    if (this._segmentationPipeline) {
      this._segmentationPipeline.dispose();
      this._segmentationPipeline = null;
    }

    if (this._chromakeyController) {
      this._chromakeyController.stop();
      this._chromakeyController = null;
    }

    if (this._stream) {
      this._stream.getTracks().forEach(track => track.stop());
      this._stream = null;
    }

    if (this._sharedStream) {
      releaseSharedCameraStream(this._deviceId, this._sharedStream);
      this._sharedStream = null;
    }

    if (this._videoElement) {
      this._videoElement.srcObject = null;
      this._videoElement = null;
    }

    this._segmentationCanvas = null;
    this._segmentationMode = null;
    this._aiKeyingEnabled = false;
    this._chromakeyEnabled = false;

    super.dispose();
  }

  /**
   * 静态方法：获取可用摄像头列表
   */
  static async getDevices() {
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      return devices.filter(device => device.kind === 'videoinput');
    } catch (error) {
      console.error('[RenderSourceCamera] 获取设备列表失败:', error);
      return [];
    }
  }
}
