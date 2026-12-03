/**
 * 视频分片上传服务
 *
 * 职责：
 *   - 将 Blob 分片并计算 SHA-256
 *   - 上传单个分片到 /api/exam/upload-chunk（raw binary body）
 *   - 查询已上传分片（断点续传）
 *   - 合并分片并校验整文件 SHA-256
 *
 * 不负责：队列调度、断网检测、重试策略（由 uploadQueueManager 负责）
 */

import { getServiceUrl } from '../utils/networkConfig';

const DEFAULT_CHUNK_SIZE = 1024 * 1024; // 1MB
const MAX_RETRIES = 5;
const RETRY_BASE_MS = 1000;

let baseUrlCache = null;

async function getBaseUrl() {
  if (!baseUrlCache) {
    try {
      baseUrlCache = await getServiceUrl('server');
    } catch {
      baseUrlCache = `http://${window.location.hostname || '127.0.0.1'}:8080`;
    }
  }
  return baseUrlCache;
}

/**
 * 计算 Blob 的 SHA-256（hex）
 */
async function sha256(blob) {
  const buffer = await blob.arrayBuffer();
  const hashBuffer = await crypto.subtle.digest('SHA-256', buffer);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map((b) => b.toString(16).padStart(2, '0')).join('');
}

/**
 * 指数退避延迟
 */
function backoffDelay(attempt) {
  return RETRY_BASE_MS * Math.pow(2, attempt);
}

/**
 * 上传单个分片（带重试）
 *
 * @param {string} studentNo - 学号
 * @param {string} filename - 目标文件名
 * @param {number} chunkIndex - 分片序号（0-based）
 * @param {Blob} chunkBlob - 分片数据
 * @param {number} totalChunks - 总分片数
 * @param {Object} [opts] - 选项
 * @param {AbortSignal} [opts.signal] - 取消信号
 * @param {Function} [opts.onProgress] - 进度回调 (chunkIndex, bytes)
 * @returns {Promise<Object>} { chunkIndex, receivedBytes }
 */
export async function uploadChunk(studentNo, filename, chunkIndex, chunkBlob, totalChunks, opts = {}) {
  const { signal, onProgress } = opts;
  const base = await getBaseUrl();
  const chunkHash = await sha256(chunkBlob);

  let lastError = null;
  for (let attempt = 0; attempt < MAX_RETRIES; attempt++) {
    if (signal?.aborted) {
      throw new Error('上传已取消');
    }
    try {
      const url = `${base}/api/exam/upload-chunk?studentNo=${encodeURIComponent(studentNo)}&filename=${encodeURIComponent(filename)}&chunkIndex=${chunkIndex}&totalChunks=${totalChunks}&chunkHash=${chunkHash}`;
      const resp = await fetch(url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/octet-stream' },
        body: chunkBlob,
        signal,
      });
      const json = await resp.json();
      if (!resp.ok || json.success === false) {
        throw new Error(json.message || `分片上传失败 (HTTP ${resp.status})`);
      }
      if (onProgress) {
        onProgress(chunkIndex, chunkBlob.size);
      }
      return json.data;
    } catch (e) {
      if (signal?.aborted) {
        throw e;
      }
      lastError = e;
      if (attempt < MAX_RETRIES - 1) {
        const delay = backoffDelay(attempt);
        console.warn(`[VideoUpload] 分片 ${chunkIndex} 上传失败(第${attempt + 1}次)，${delay}ms 后重试:`, e.message);
        await new Promise((r) => setTimeout(r, delay));
      }
    }
  }
  throw new Error(`分片 ${chunkIndex} 上传失败（已重试 ${MAX_RETRIES} 次）: ${lastError?.message || '未知错误'}`);
}

/**
 * 查询已上传的分片（断点续传）
 *
 * @param {string} studentNo
 * @param {string} filename
 * @returns {Promise<{receivedChunks: number[], totalChunks: number}>}
 */
export async function getUploadStatus(studentNo, filename) {
  const base = await getBaseUrl();
  const url = `${base}/api/exam/upload-status?studentNo=${encodeURIComponent(studentNo)}&filename=${encodeURIComponent(filename)}`;
  const resp = await fetch(url, { method: 'GET' });
  const json = await resp.json();
  if (!resp.ok || json.success === false) {
    throw new Error(json.message || '查询上传状态失败');
  }
  return json.data;
}

/**
 * 合并分片并校验整文件
 *
 * @param {string} studentNo
 * @param {string} filename
 * @param {number} totalChunks
 * @param {string} fileHash - 整文件 SHA-256（hex）
 * @param {number} [durationSec]
 * @returns {Promise<Object>} { filename, fileSize, hash, hashMatches }
 */
export async function completeUpload(studentNo, filename, totalChunks, fileHash, durationSec = 0) {
  const base = await getBaseUrl();
  const resp = await fetch(`${base}/api/exam/upload-complete`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ studentNo, filename, totalChunks, fileHash, durationSec }),
  });
  const json = await resp.json();
  if (!resp.ok || json.success === false) {
    throw new Error(json.message || '合并分片失败');
  }
  return json.data;
}

/**
 * 将 Blob 切分为分片数组
 *
 * @param {Blob} blob
 * @param {number} [chunkSize] - 默认 1MB
 * @returns {Array<{index: number, blob: Blob}>}
 */
export function splitBlob(blob, chunkSize = DEFAULT_CHUNK_SIZE) {
  const chunks = [];
  const total = Math.ceil(blob.size / chunkSize);
  for (let i = 0; i < total; i++) {
    const start = i * chunkSize;
    const end = Math.min(start + chunkSize, blob.size);
    chunks.push({ index: i, blob: blob.slice(start, end) });
  }
  return chunks;
}

/**
 * 上传完整 Blob（分片 + 合并 + 校验）
 *
 * 适用于录制结束后整文件上传场景。
 *
 * @param {string} studentNo
 * @param {string} filename
 * @param {Blob} blob
 * @param {Object} [opts] - { signal, onProgress, durationSec, chunkSize }
 * @returns {Promise<Object>} completeUpload 结果
 */
export async function uploadBlob(studentNo, filename, blob, opts = {}) {
  const { signal, onProgress, durationSec = 0, chunkSize = DEFAULT_CHUNK_SIZE } = opts;
  const chunks = splitBlob(blob, chunkSize);
  const totalChunks = chunks.length;
  const fileHash = await sha256(blob);

  // 断点续传：查询已上传分片
  let skipSet = new Set();
  try {
    const status = await getUploadStatus(studentNo, filename);
    if (status.receivedChunks && status.receivedChunks.length > 0) {
      skipSet = new Set(status.receivedChunks);
      console.log(`[VideoUpload] 断点续传: 跳过 ${skipSet.size}/${totalChunks} 个已上传分片`);
    }
  } catch {
    // 查询失败不阻断，从头传
  }

  let uploadedBytes = 0;
  for (const chunk of chunks) {
    if (skipSet.has(chunk.index)) {
      uploadedBytes += chunk.blob.size;
      if (onProgress) { onProgress(uploadedBytes, blob.size); }
      continue;
    }
    await uploadChunk(studentNo, filename, chunk.index, chunk.blob, totalChunks, {
      signal,
      onProgress: () => {
        uploadedBytes += chunk.blob.size;
        if (onProgress) { onProgress(uploadedBytes, blob.size); }
      },
    });
  }

  return completeUpload(studentNo, filename, totalChunks, fileHash, durationSec);
}

/**
 * 查询学生已上传的视频列表
 *
 * @param {string} studentNo
 * @returns {Promise<Array<{filename, size, uploadedAt}>>}
 */
export async function listUploadedVideos(studentNo) {
  const base = await getBaseUrl();
  const url = `${base}/api/exam/videos?studentNo=${encodeURIComponent(studentNo)}`;
  const resp = await fetch(url, { method: 'GET' });
  const json = await resp.json();
  if (!resp.ok || json.success === false) {
    throw new Error(json.message || '查询视频列表失败');
  }
  return json.data;
}

/**
 * 获取服务端视频文件访问地址（支持 Range 分段播放）
 *
 * @param {string} studentNo
 * @param {string} filename
 * @returns {Promise<string>}
 */
export async function getVideoFileUrl(studentNo, filename) {
  const base = await getBaseUrl();
  return `${base}/api/exam/video-file?studentNo=${encodeURIComponent(studentNo)}&filename=${encodeURIComponent(filename)}`;
}

export { sha256, DEFAULT_CHUNK_SIZE };
