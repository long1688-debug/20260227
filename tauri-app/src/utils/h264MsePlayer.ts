/**
 * H.264 MSE 播放器
 *
 * 使用 Media Source Extensions (MSE) 播放 H.264 over ISO-BMFF (MP4) 流。
 * 适用于教师端接收安卓端推送的 H.264 视频流。
 *
 * 架构:
 *  - 接收 Base64 编码的 H.264 NALU 帧
 *  - 封装为 ISO-BMFF (fMP4) 格式
 *  - 通过 SourceBuffer 喂给 <video> 元素
 *
 * @example
 * ```typescript
 * const player = new H264MsePlayer(videoElement);
 * player.on('ready', () => console.log('播放器就绪'));
 * player.on('error', (err) => console.error('播放错误', err));
 *
 * // 接收 Tauri 事件
 * listen('h264-stream://frame', (event) => {
 *   player.feedNalu(event.payload.data, event.payload.isKeyFrame);
 * });
 * ```
 */

import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface H264MsePlayerOptions {
  /** 是否启用音频 */
  enableAudio?: boolean;
  /** 音频采样率 */
  audioSampleRate?: number;
  /** 音频声道数 */
  audioChannelCount?: number;
  /** 最大缓冲时长 (秒) */
  maxBufferDuration?: number;
  /** 目标延迟 (秒) */
  targetLatency?: number;
}

export type H264MsePlayerEvent = 'ready' | 'error' | 'stats' | 'ended' | 'frame-received';

type EventCallback = (data?: any) => void;

export class H264MsePlayer {
  private videoEl: HTMLVideoElement;
  private mediaSource: MediaSource | null = null;
  private videoSourceBuffer: SourceBuffer | null = null;
  private audioSourceBuffer: SourceBuffer | null = null;
  private options: Required<H264MsePlayerOptions>;
  private isReady = false;
  private isUpdating = false;
  private bufferQueue: Uint8Array[] = [];
  private audioBufferQueue: Uint8Array[] = [];
  private stats = {
    framesReceived: 0,
    framesDecoded: 0,
    bytesReceived: 0,
    bufferLength: 0,
    currentLatency: 0,
  };
  private eventListeners = new Map<string, EventCallback[]>();
  private unlistenFrame: UnlistenFn | null = null;
  private unlistenAudio: UnlistenFn | null = null;
  private latencyTimer: ReturnType<typeof setInterval> | null = null;
  private onFrameReceived: (() => void) | null = null;

  constructor(videoEl: HTMLVideoElement, options: H264MsePlayerOptions = {}) {
    this.videoEl = videoEl;
    this.options = {
      enableAudio: options.enableAudio ?? true,
      audioSampleRate: options.audioSampleRate ?? 44100,
      audioChannelCount: options.audioChannelCount ?? 1,
      maxBufferDuration: options.maxBufferDuration ?? 5,
      targetLatency: options.targetLatency ?? 0.3,
    };
  }

  /** 检查浏览器是否支持 MSE + H.264 */
  static isSupported(): boolean {
    if (typeof MediaSource === 'undefined') {
      return false;
    }

    const video = document.createElement('video');
    return video.canPlayType('video/mp4; codecs="avc1.42E01E"') !== '';
  }

  /** 初始化播放器 */
  async init(): Promise<void> {
    if (!H264MsePlayer.isSupported()) {
      throw new Error('浏览器不支持 MSE 或 H.264');
    }

    this.mediaSource = new MediaSource();
    this.videoEl.src = URL.createObjectURL(this.mediaSource);

    return new Promise((resolve, reject) => {
      this.mediaSource!.addEventListener('sourceopen', () => {
        try {
          this.createSourceBuffers();
          this.isReady = true;
          this.emit('ready');
          this.startLatencyMonitor();
          resolve();
        } catch (err) {
          reject(err);
        }
      });

      this.mediaSource!.addEventListener('error', (err) => {
        this.emit('error', err);
        reject(err);
      });
    });
  }

  /** 创建 SourceBuffer */
  private createSourceBuffers(): void {
    // 视频 SourceBuffer (H.264 Baseline Profile Level 3.1)
    const videoCodec = 'video/mp4; codecs="avc1.42E01E"';
    if (!MediaSource.isTypeSupported(videoCodec)) {
      throw new Error(`不支持的视频编码: ${videoCodec}`);
    }
    this.videoSourceBuffer = this.mediaSource!.addSourceBuffer(videoCodec);
    this.videoSourceBuffer.mode = 'segments';
    this.videoSourceBuffer.addEventListener('updateend', () => {
      this.pumpVideoQueue();
      this.trimBuffer();
    });
    this.videoSourceBuffer.addEventListener('error', (err) => {
      this.emit('error', err);
    });

    // 音频 SourceBuffer (AAC-LC)
    if (this.options.enableAudio) {
      const audioCodec = `audio/mp4; codecs="mp4a.40.2"`;
      if (MediaSource.isTypeSupported(audioCodec)) {
        this.audioSourceBuffer = this.mediaSource!.addSourceBuffer(audioCodec);
        this.audioSourceBuffer.mode = 'segments';
        this.audioSourceBuffer.addEventListener('updateend', () => {
          this.pumpAudioQueue();
        });
      }
    }
  }

  /** 设置帧接收回调 */
  setFrameReceivedCallback(callback: () => void): void {
    this.onFrameReceived = callback;
  }

  /** 订阅 Tauri 事件 */
  async subscribeTauriEvents(): Promise<void> {
    // 订阅视频帧
    this.unlistenFrame = await listen('h264-stream://frame', (event: any) => {
      const payload = event.payload;
      if (payload.kind === 'video') {
        this.feedNalu(payload.data, payload.isKeyFrame);
        this.stats.framesReceived++;
      }
    });

    // 订阅音频帧
    if (this.options.enableAudio) {
      this.unlistenAudio = await listen('h264-stream://audio', (event: any) => {
        const payload = event.payload;
        if (payload.kind === 'audio') {
          this.feedAac(payload.data);
        }
      });
    }
  }

  /** 取消订阅 */
  unsubscribeTauriEvents(): void {
    this.unlistenFrame?.();
    this.unlistenAudio?.();
    this.unlistenFrame = null;
    this.unlistenAudio = null;
  }

  /** 喂入 H.264 NALU 数据 (Base64) */
  feedNalu(base64Data: string, isKeyFrame: boolean): void {
    if (!this.isReady || !this.videoSourceBuffer) {
      return;
    }

    try {
      // Base64 解码
      const binary = atob(base64Data);
      const nalu = new Uint8Array(binary.length);
      for (let i = 0; i < binary.length; i++) {
        nalu[i] = binary.charCodeAt(i);
      }

      this.stats.bytesReceived += nalu.length;

      // 封装为 fMP4
      const fmp4Segment = this.wrapNaluToMp4(nalu, isKeyFrame);
      this.bufferQueue.push(fmp4Segment);

      // 通知帧接收回调
      if (this.onFrameReceived) {
        this.onFrameReceived();
      }

      // 如果 SourceBuffer 空闲，立即推送
      if (!this.videoSourceBuffer.updating) {
        this.pumpVideoQueue();
      }

      // 尝试自动播放
      if (this.videoEl.paused && this.mediaSource?.readyState === 'open') {
        this.videoEl.play().catch(() => {
          // 自动播放被阻止，忽略
        });
      }
    } catch (err) {
      console.warn('[H264MsePlayer] 处理 NALU 失败:', err);
    }
  }

  /** 喂入 AAC 音频数据 (Base64) */
  feedAac(base64Data: string): void {
    if (!this.isReady || !this.audioSourceBuffer) {
      return;
    }

    try {
      const binary = atob(base64Data);
      const aacFrame = new Uint8Array(binary.length);
      for (let i = 0; i < binary.length; i++) {
        aacFrame[i] = binary.charCodeAt(i);
      }

      this.audioBufferQueue.push(aacFrame);

      if (!this.audioSourceBuffer.updating) {
        this.pumpAudioQueue();
      }
    } catch (err) {
      console.warn('[H264MsePlayer] 处理 AAC 失败:', err);
    }
  }

  /** 推送视频队列 */
  private pumpVideoQueue(): void {
    if (this.isUpdating || this.bufferQueue.length === 0 || !this.videoSourceBuffer) {
      return;
    }

    this.isUpdating = true;

    try {
      const segment = this.bufferQueue.shift()!;
      this.videoSourceBuffer.appendBuffer(segment);
    } catch (err) {
      console.warn('[H264MsePlayer] appendBuffer 失败:', err);
      this.bufferQueue = [];  // 清空队列
    } finally {
      this.isUpdating = false;
    }
  }

  /** 推送音频队列 */
  private pumpAudioQueue(): void {
    if (this.audioBufferQueue.length === 0 || !this.audioSourceBuffer) {
      return;
    }

    try {
      const frame = this.audioBufferQueue.shift()!;
      this.audioSourceBuffer.appendBuffer(frame);
    } catch (err) {
      console.warn('[H264MsePlayer] 音频 appendBuffer 失败:', err);
      this.audioBufferQueue = [];
    }
  }

  /** 将 NALU 封装为 fMP4 片段 */
  private wrapNaluToMp4(nalu: Uint8Array, isKeyFrame: boolean): Uint8Array {
    // 简化版 fMP4 封装
    // 实际生产环境应使用 mp4box.js 或类似库

    // 确保 NALU 以 0x00 0x00 0x00 0x01 开头
    let naluData = nalu;
    if (nalu[0] !== 0x00 || nalu[1] !== 0x00) {
      // 添加起始码
      const withStartCode = new Uint8Array(nalu.length + 4);
      withStartCode[0] = 0x00;
      withStartCode[1] = 0x00;
      withStartCode[2] = 0x00;
      withStartCode[3] = 0x01;
      withStartCode.set(nalu, 4);
      naluData = withStartCode;
    }

    // 转换为 AVCC 格式 (长度前缀)
    const avcc = this.naluToAvcc(naluData);

    // 构造简化的 fMP4 moof + mdat
    return this.createMp4Segment(avcc, isKeyFrame);
  }

  /** NALU → AVCC 格式 (4 字节长度前缀) */
  private naluToAvcc(nalu: Uint8Array): Uint8Array {
    // 跳过起始码 0x00 0x00 0x00 0x01
    let start = 0;
    if (nalu[0] === 0x00 && nalu[1] === 0x00) {
      if (nalu[2] === 0x00 && nalu[3] === 0x01) {
        start = 4;
      } else if (nalu[2] === 0x01) {
        start = 3;
      }
    }

    const payload = nalu.slice(start);
    const avcc = new Uint8Array(4 + payload.length);

    // 4 字节大端长度
    avcc[0] = (payload.length >> 24) & 0xFF;
    avcc[1] = (payload.length >> 16) & 0xFF;
    avcc[2] = (payload.length >> 8) & 0xFF;
    avcc[3] = payload.length & 0xFF;

    avcc.set(payload, 4);
    return avcc;
  }

  /** 创建 fMP4 片段 (moof + mdat) */
  private createMp4Segment(avcc: Uint8Array, isKeyFrame: boolean): Uint8Array {
    // 这是一个简化实现
    // 生产环境应使用完整的 fMP4 封装库

    const moofSize = 52;  // moof 固定大小
    const mdatSize = 8 + avcc.length;  // mdat header + data
    const totalSize = moofSize + mdatSize;

    const buffer = new Uint8Array(totalSize);
    const view = new DataView(buffer.buffer);

    // moof box
    view.setUint32(0, moofSize);  // size
    buffer.set([0x6d, 0x6f, 0x6f, 0x66], 4);  // 'moof'

    // mfhd
    view.setUint32(8, 16);  // size
    buffer.set([0x6d, 0x66, 0x68, 0x64], 12);  // 'mfhd'
    view.setUint32(16, 0);  // version + flags
    view.setUint32(20, 1);  // sequence number

    // traf
    view.setUint32(24, 28);  // size
    buffer.set([0x74, 0x72, 0x61, 0x66], 28);  // 'traf'

    // tfhd
    view.setUint32(32, 20);  // size
    buffer.set([0x74, 0x66, 0x68, 0x64], 36);  // 'tfhd'
    view.setUint32(40, 0x20000);  // flags (default-base-is-moof)

    // trun
    view.setUint32(44, 8);  // size (简化)
    buffer.set([0x74, 0x72, 0x75, 0x6e], 52 - 8);  // 'trun' (位置需要调整)

    // mdat box
    const mdatOffset = moofSize;
    view.setUint32(mdatOffset, mdatSize);  // size
    buffer.set([0x6d, 0x64, 0x61, 0x74], mdatOffset + 4);  // 'mdat'
    buffer.set(avcc, mdatOffset + 8);  // NALU data

    return buffer;
  }

  /** 裁剪缓冲，保持低延迟 */
  private trimBuffer(): void {
    if (!this.videoSourceBuffer || !this.videoEl.duration) {
      return;
    }

    const currentTime = this.videoEl.currentTime;
    const targetStart = Math.max(0, currentTime - this.options.targetLatency);

    try {
      if (this.videoSourceBuffer.buffered.length > 0) {
        const bufferedStart = this.videoSourceBuffer.buffered.start(0);
        if (bufferedStart < targetStart) {
          this.videoSourceBuffer.remove(0, targetStart);
        }
      }
    } catch (err) {
      // 忽略 remove 错误
    }
  }

  /** 启动延迟监控 */
  private startLatencyMonitor(): void {
    this.latencyTimer = setInterval(() => {
      if (!this.videoEl.duration || !this.videoEl.currentTime) {
        return;
      }

      // 计算缓冲延迟
      if (this.videoSourceBuffer?.buffered.length) {
        const bufferedEnd = this.videoSourceBuffer.buffered.end(
          this.videoSourceBuffer.buffered.length - 1
        );
        this.stats.currentLatency = (bufferedEnd - this.videoEl.currentTime) * 1000;
        this.stats.bufferLength = bufferedEnd - this.videoEl.currentTime;
      }

      this.stats.framesDecoded = this.videoEl.getVideoPlaybackQuality?.().totalVideoFrames ?? 0;

      this.emit('stats', { ...this.stats });
    }, 1000);
  }

  /** 停止延迟监控 */
  private stopLatencyMonitor(): void {
    if (this.latencyTimer) {
      clearInterval(this.latencyTimer);
      this.latencyTimer = null;
    }
  }

  /** 注册事件监听 */
  on(event: H264MsePlayerEvent, callback: EventCallback): void {
    if (!this.eventListeners.has(event)) {
      this.eventListeners.set(event, []);
    }
    this.eventListeners.get(event)!.push(callback);
  }

  /** 移除事件监听 */
  off(event: H264MsePlayerEvent, callback: EventCallback): void {
    const listeners = this.eventListeners.get(event);
    if (listeners) {
      const index = listeners.indexOf(callback);
      if (index !== -1) {
        listeners.splice(index, 1);
      }
    }
  }

  /** 触发事件 */
  private emit(event: string, data?: any): void {
    const listeners = this.eventListeners.get(event);
    if (listeners) {
      listeners.forEach((cb) => {
        try {
          cb(data);
        } catch (err) {
          console.error(`[H264MsePlayer] 事件回调错误 (${event}):`, err);
        }
      });
    }
  }

  /** 销毁播放器 */
  destroy(): void {
    this.unsubscribeTauriEvents();
    this.stopLatencyMonitor();

    if (this.mediaSource) {
      try {
        if (this.mediaSource.readyState === 'open') {
          this.mediaSource.endOfStream();
        }
      } catch (err) {
        // 忽略
      }
      URL.revokeObjectURL(this.videoEl.src);
      this.videoEl.src = '';
      this.mediaSource = null;
    }

    this.videoSourceBuffer = null;
    this.audioSourceBuffer = null;
    this.bufferQueue = [];
    this.audioBufferQueue = [];
    this.isReady = false;
  }

  /** 获取统计信息 */
  getStats() {
    return { ...this.stats };
  }

  /** 获取播放状态 */
  get isPlaying(): boolean {
    return this.isReady && !this.videoEl.paused;
  }
}
