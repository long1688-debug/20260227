/**
 * Canvas 帧捕获和推送模块
 * 参考备份项目的直接帧编码方式，避免屏幕捕获带来的延迟
 *
 * 架构：
 * Canvas渲染 → canvas.toBlob() → Tauri IPC → Rust后端 → FFmpeg编码 → 文件
 */

import { invoke } from '@tauri-apps/api/core';

/**
 * Canvas 帧捕获器
 */
export class CanvasFrameCapturer {
  constructor(canvasElement, options = {}) {
    this.canvas = canvasElement;
    this.options = {
      frameRate: options.frameRate || 30,
      quality: options.quality || 0.8,
      format: options.format || 'image/jpeg',
      ...options
    };

    // 固定输出分辨率：把源画布等比缩放绘制到输出画布，保证录制文件分辨率与设置一致
    this.outputWidth = Math.max(0, Math.round(Number(options.outputWidth) || 0));
    this.outputHeight = Math.max(0, Math.round(Number(options.outputHeight) || 0));
    if (this.outputWidth && this.outputHeight) {
      this.outputCanvas = document.createElement('canvas');
      this.outputCanvas.width = this.outputWidth - (this.outputWidth % 2);
      this.outputCanvas.height = this.outputHeight - (this.outputHeight % 2);
      this.outputCtx = this.outputCanvas.getContext('2d', { alpha: false });
    }

    this.isCapturing = false;
    this.captureInterval = null;
    this.frameCount = 0;
    this.startTime = null;
    this.onFrameCaptured = options.onFrameCaptured || null;
  }

  /**
   * 开始捕获帧
   */
  start() {
    if (this.isCapturing) {
      console.warn('[帧捕获] 已经在捕获中');
      return;
    }

    this.isCapturing = true;
    this.frameCount = 0;
    this.startTime = Date.now();

    const intervalMs = 1000 / this.options.frameRate;

    this.captureInterval = setInterval(() => {
      this.captureFrame();
    }, intervalMs);

    console.log(`[帧捕获] 开始捕获，帧率: ${this.options.frameRate}fps`);
  }

  /**
   * 停止捕获帧
   */
  stop() {
    if (!this.isCapturing) {
      return;
    }

    this.isCapturing = false;
    if (this.captureInterval) {
      clearInterval(this.captureInterval);
      this.captureInterval = null;
    }

    const duration = Date.now() - this.startTime;
    console.log(`[帧捕获] 停止捕获，共捕获 ${this.frameCount} 帧，耗时 ${duration}ms`);
  }

  /**
   * 捕获单帧
   */
  captureFrame() {
    if (!this.isCapturing || !this.canvas) {
      return;
    }

    try {
      let targetCanvas = this.canvas;

      // 有固定输出尺寸时，把源画布等比放大铺满输出画布（cover），超出部分居中裁掉
      if (this.outputCanvas && this.outputCtx) {
        const sw = this.canvas.width;
        const sh = this.canvas.height;
        if (!sw || !sh) { return }

        const ow = this.outputCanvas.width;
        const oh = this.outputCanvas.height;
        const scale = Math.max(ow / sw, oh / sh);
        const dw = sw * scale;
        const dh = sh * scale;
        // 负偏移 = 居中裁掉的部分，不产生黑边
        const dx = (ow - dw) / 2;
        const dy = (oh - dh) / 2;

        this.outputCtx.fillStyle = '#000000';
        this.outputCtx.fillRect(0, 0, ow, oh);
        this.outputCtx.drawImage(this.canvas, 0, 0, sw, sh, dx, dy, dw, dh);
        targetCanvas = this.outputCanvas;
      }

      // 使用 toBlob 获取帧数据
      targetCanvas.toBlob(
        (blob) => {
          if (!blob) {
            console.error('[帧捕获] 无法获取 Blob 数据');
            return;
          }

          // 转换为 ArrayBuffer
          const reader = new FileReader();
          reader.onloadend = () => {
            const frameData = {
              sessionId: this.options.sessionId || 'default',
              frameIndex: this.frameCount,
              timestamp: Date.now() - this.startTime,
              width: targetCanvas.width,
              height: targetCanvas.height,
              format: this.options.format,
              quality: this.options.quality,
              data: reader.result // ArrayBuffer
            };

            this.frameCount++;

            // 调用回调函数（推送到后端）
            if (this.onFrameCaptured) {
              this.onFrameCaptured(frameData);
            }
          };
          reader.readAsArrayBuffer(blob);
        },
        this.options.format,
        this.options.quality
      );
    } catch (error) {
      console.error('[帧捕获] 捕获帧失败:', error);
    }
  }

  /**
   * 获取捕获状态
   */
  getStatus() {
    return {
      isCapturing: this.isCapturing,
      frameCount: this.frameCount,
      frameRate: this.options.frameRate,
      duration: this.startTime ? Date.now() - this.startTime : 0
    };
  }
}

/**
 * 帧推送管理器
 * 负责将捕获的帧推送到 Rust 后端
 */
export class FramePushManager {
  constructor(options = {}) {
    this.sessionId = options.sessionId;
    this.pushQueue = [];
    this.isPushing = false;
    this.pushInterval = null;
    this.stats = {
      totalFrames: 0,
      pushedFrames: 0,
      failedFrames: 0,
      startTime: null
    };
  }

  /**
   * 开始推送
   */
  start() {
    if (this.isPushing) {
      console.warn('[帧推送] 已经在推送中');
      return;
    }

    this.isPushing = true;
    this.stats.startTime = Date.now();

    // 每 100ms 检查一次队列
    this.pushInterval = setInterval(() => {
      this.processQueue();
    }, 100);

    console.log('[帧推送] 开始推送');
  }

  /**
   * 停止推送
   */
  stop() {
    if (!this.isPushing) {
      return;
    }

    this.isPushing = false;
    if (this.pushInterval) {
      clearInterval(this.pushInterval);
      this.pushInterval = null;
    }

    // 处理剩余队列
    this.processQueue();

    console.log(`[帧推送] 停止推送，成功: ${this.stats.pushedFrames}, 失败: ${this.stats.failedFrames}`);
  }

  /**
   * 添加帧到队列
   */
  enqueueFrame(frameData) {
    this.pushQueue.push(frameData);
    this.stats.totalFrames++;
  }

  /**
   * 处理队列中的帧
   */
  async processQueue() {
    if (this.pushQueue.length === 0) {
      return;
    }

    // 批量处理（每次最多处理 5 帧）
    const batchSize = Math.min(5, this.pushQueue.length);
    const batch = this.pushQueue.splice(0, batchSize);

    for (const frameData of batch) {
      try {
        await this.pushFrameToBackend(frameData);
        this.stats.pushedFrames++;
      } catch (error) {
        console.error('[帧推送] 推送帧失败:', error);
        this.stats.failedFrames++;
      }
    }
  }

  /**
   * 推送单帧到后端
   */
  async pushFrameToBackend(frameData) {
    try {
      // 调用 Tauri 命令推送帧
      await invoke('push_canvas_frame', {
        sessionId: frameData.sessionId,
        frameIndex: frameData.frameIndex,
        timestamp: frameData.timestamp,
        width: frameData.width,
        height: frameData.height,
        format: frameData.format,
        quality: frameData.quality,
        data: new Uint8Array(frameData.data)
      });
    } catch (error) {
      console.error('[帧推送] 调用后端失败:', error);
      throw error;
    }
  }

  /**
   * 获取推送统计
   */
  getStats() {
    return {
      ...this.stats,
      queueLength: this.pushQueue.length,
      duration: this.stats.startTime ? Date.now() - this.stats.startTime : 0
    };
  }
}

/**
 * 创建画布帧录制会话
 * @param {HTMLCanvasElement} canvasElement - Canvas 元素
 * @param {Object} options - 配置选项
 * @returns {Object} 录制会话对象
 */
export function createCanvasFrameRecording(canvasElement, options = {}) {
  const sessionId = options.sessionId || `canvas_frame_${Date.now()}`;

  // 创建帧推送管理器
  const pushManager = new FramePushManager({ sessionId });

  // 创建帧捕获器
  const capturer = new CanvasFrameCapturer(canvasElement, {
    frameRate: options.frameRate || 30,
    quality: options.quality || 0.8,
    format: options.format || 'image/jpeg',
    sessionId,
    onFrameCaptured: (frameData) => {
      pushManager.enqueueFrame(frameData);
    }
  });

  return {
    sessionId,
    capturer,
    pushManager,

    start() {
      console.log(`[帧录制] 开始录制会话: ${sessionId}`);
      pushManager.start();
      capturer.start();
    },

    stop() {
      console.log(`[帧录制] 停止录制会话: ${sessionId}`);
      capturer.stop();
      pushManager.stop();
    },

    getStatus() {
      return {
        sessionId,
        captureStatus: capturer.getStatus(),
        pushStats: pushManager.getStats()
      };
    }
  };
}
