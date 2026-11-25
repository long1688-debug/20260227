/**
 * 上传队列管理器
 *
 * 职责：
 *   - 接收 MediaRecorder 产出的分片，按序号排队上传
 *   - 断网时缓存到内存队列，网络恢复后自动续传
 *   - 提供实时进度（已上传分片数 / 总分片数 / 已上传字节数）
 *   - 全部分片传完后调用 completeUpload 合并校验
 *
 * 用法：
 *   const queue = new UploadQueueManager({ studentNo, filename, totalChunks });
 *   queue.enqueueChunk(0, blob0);
 *   queue.enqueueChunk(1, blob1);
 *   // ...
 *   await queue.finalize(fileHash, durationSec);
 */

import { uploadChunk, getUploadStatus, completeUpload } from './videoUploadService';
import { useUploadNetworkMonitor } from '../composables/useUploadNetworkMonitor';

const QUEUE_STORAGE_KEY = 'exam_video_upload_queue';

export class UploadQueueManager {
  /**
   * @param {Object} opts
   * @param {string} opts.studentNo - 学号
   * @param {string} opts.filename - 目标文件名
   * @param {number} [opts.totalChunks] - 预期总分片数（未知则动态增长）
   * @param {boolean} [opts.autoStart] - 是否自动开始上传，默认 true
   * @param {Function} [opts.onProgress] - 进度回调 ({ uploadedChunks, totalChunks, uploadedBytes, status })
   */
  constructor(opts = {}) {
    this.studentNo = opts.studentNo;
    this.filename = opts.filename;
    this.totalChunks = opts.totalChunks || 0;
    this.onProgress = opts.onProgress || null;

    this.queue = [];           // 待上传分片 [{ index, blob, size }]
    this.uploadedSet = new Set(); // 已上传分片序号
    this.uploadedBytes = 0;
    this.isUploading = false;
    this.isFinalized = false;
    this.isDestroyed = false;
    this.lastError = null;

    this._abortController = new AbortController();
    this._resolveFinalize = null;
    this._finalizePromise = null;

    // 网络监控
    this._netMonitor = useUploadNetworkMonitor({
      autoStart: true,
      intervalMs: 5000,
    });
    this._unsubReconnect = this._netMonitor.onReconnect(() => {
      console.log('[UploadQueue] 网络恢复，继续上传');
      this._processQueue();
    });
    this._unsubDisconnect = this._netMonitor.onDisconnect(() => {
      console.log('[UploadQueue] 网络断开，暂停上传');
    });

    if (opts.autoStart !== false) {
      this._init().catch((e) => {
        console.error('[UploadQueue] 初始化失败:', e);
      });
    }
  }

  /**
   * 初始化：查询已上传分片（断点续传）
   */
  async _init() {
    try {
      const status = await getUploadStatus(this.studentNo, this.filename);
      if (status.receivedChunks && status.receivedChunks.length > 0) {
        status.receivedChunks.forEach((idx) => this.uploadedSet.add(idx));
        console.log(`[UploadQueue] 断点续传: 已有 ${this.uploadedSet.size} 个分片`);
        this._notifyProgress();
      }
      if (status.totalChunks) {
        this.totalChunks = status.totalChunks;
      }
    } catch {
      // 查询失败不阻断
    }
    this._processQueue();
  }

  /**
   * 入队一个分片
   *
   * @param {number} index - 分片序号
   * @param {Blob} blob - 分片数据
   */
  enqueueChunk(index, blob) {
    if (this.isDestroyed || this.isFinalized) {
      return;
    }
    if (this.uploadedSet.has(index)) {
      // 已上传（断点续传场景），跳过
      this.uploadedBytes += blob.size;
      this._notifyProgress();
      return;
    }
    this.queue.push({ index, blob, size: blob.size });
    if (index + 1 > this.totalChunks) {
      this.totalChunks = index + 1;
    }
    this._notifyProgress();
    this._processQueue();
  }

  /**
   * 处理队列：按序号顺序上传，断网时暂停
   */
  async _processQueue() {
    if (this.isUploading || this.isDestroyed || this.isFinalized) {
      return;
    }
    if (!this._netMonitor.isOnline.value) {
      return;
    }
    this.isUploading = true;
    try {
      while (this.queue.length > 0 && !this.isDestroyed && !this.isFinalized) {
        if (!this._netMonitor.isOnline.value) {
          break;
        }
        const chunk = this.queue.shift();
        try {
          await uploadChunk(this.studentNo, this.filename, chunk.index, chunk.blob, this.totalChunks, {
            signal: this._abortController.signal,
          });
          this.uploadedSet.add(chunk.index);
          this.uploadedBytes += chunk.size;
          this._notifyProgress();
        } catch (e) {
          if (this._abortController.signal.aborted || this.isDestroyed) {
            break;
          }
          // 上传失败（已重试 5 次），放回队列头部，暂停等待网络恢复
          this.queue.unshift(chunk);
          this.lastError = e;
          console.error(`[UploadQueue] 分片 ${chunk.index} 上传失败，放回队列:`, e.message);
          break;
        }
      }
    } finally {
      this.isUploading = false;
    }

    // 检查是否所有分片都已上传且已标记完成
    this._checkFinalize();
  }

  /**
   * 通知进度
   */
  _notifyProgress() {
    if (this.onProgress) {
      this.onProgress({
        uploadedChunks: this.uploadedSet.size,
        totalChunks: this.totalChunks,
        uploadedBytes: this.uploadedBytes,
        pendingChunks: this.queue.length,
        status: this.getStatus(),
      });
    }
  }

  /**
   * 获取当前状态
   */
  getStatus() {
    if (this.isFinalized) { return 'completed'; }
    if (this.isDestroyed) { return 'destroyed'; }
    if (!this._netMonitor.isOnline.value) { return 'offline'; }
    if (this.isUploading) { return 'uploading'; }
    if (this.queue.length > 0) { return 'pending'; }
    return 'idle';
  }

  /**
   * 标记所有分片已入队，准备合并
   *
   * @param {number} totalChunks - 最终总分片数
   */
  markComplete(totalChunks) {
    this.totalChunks = totalChunks;
    this._checkFinalize();
  }

  /**
   * 检查是否可以合并
   */
  _checkFinalize() {
    if (this.isFinalized || this.isDestroyed) { return; }
    if (this.totalChunks > 0 && this.uploadedSet.size >= this.totalChunks && this.queue.length === 0) {
      if (this._resolveFinalize) {
        this._resolveFinalize();
      }
    }
  }

  /**
   * 等待所有分片上传完成并合并
   *
   * @param {string} fileHash - 整文件 SHA-256
   * @param {number} [durationSec] - 录制时长
   * @param {number} [timeoutMs] - 超时（默认 60s）
   * @returns {Promise<Object>} completeUpload 结果
   */
  async finalize(fileHash, durationSec = 0, timeoutMs = 60000) {
    if (this.isFinalized) {
      throw new Error('已合并');
    }
    if (this.isDestroyed) {
      throw new Error('已销毁');
    }

    // 等待所有分片上传完成
    if (this.uploadedSet.size < this.totalChunks || this.queue.length > 0) {
      this._finalizePromise = new Promise((resolve, reject) => {
        this._resolveFinalize = resolve;
        const timer = setTimeout(() => {
          reject(new Error(`等待上传完成超时（${timeoutMs / 1000}s），已上传 ${this.uploadedSet.size}/${this.totalChunks}`));
        }, timeoutMs);
        this._resolveFinalize = () => {
          clearTimeout(timer);
          resolve();
        };
      });
      await this._finalizePromise;
    }

    // 合并
    const result = await completeUpload(this.studentNo, this.filename, this.totalChunks, fileHash, durationSec);
    this.isFinalized = true;
    this._notifyProgress();
    return result;
  }

  /**
   * 销毁：取消上传、清理网络监控
   */
  destroy() {
    this.isDestroyed = true;
    this._abortController.abort();
    if (this._unsubReconnect) { this._unsubReconnect(); }
    if (this._unsubDisconnect) { this._unsubDisconnect(); }
    this._netMonitor.stop();
    this.queue = [];
  }
}

/**
 * 持久化队列状态到 localStorage（应用重启后恢复）
 *
 * 注意：只持久化元数据（序号、大小），不持久化 Blob 数据。
 * 重启后需要重新录制或从本地录制文件恢复。
 */
export function saveQueueState(studentNo, filename, state) {
  try {
    const key = `${QUEUE_STORAGE_KEY}_${studentNo}_${filename}`;
    localStorage.setItem(key, JSON.stringify(state));
  } catch (e) {
    console.warn('[UploadQueue] 保存队列状态失败:', e);
  }
}

export function loadQueueState(studentNo, filename) {
  try {
    const key = `${QUEUE_STORAGE_KEY}_${studentNo}_${filename}`;
    const data = localStorage.getItem(key);
    return data ? JSON.parse(data) : null;
  } catch {
    return null;
  }
}

export function clearQueueState(studentNo, filename) {
  try {
    const key = `${QUEUE_STORAGE_KEY}_${studentNo}_${filename}`;
    localStorage.removeItem(key);
  } catch {
    // ignore
  }
}
