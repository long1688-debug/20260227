/**
 * Tauri API 封装 - 视频文件命名和策略管理
 */

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/**
 * 生成标准化录制文件名
 * @param {string} context - 上下文: "preview" 或 "main"
 * @param {string} sourceName - 信号源名称
 * @param {string} extension - 文件扩展名 (如 "mp4", "webm")
 * @returns {Promise<string>} 生成的文件名
 */
export async function generateVideoFilename(context, sourceName, extension) {
  try {
    console.log('[Video Naming API] 生成文件名:', { context, sourceName, extension });
    const filename = await invoke('generate_video_filename_cmd', {
      context,
      sourceName,
      extension
    });
    console.log('[Video Naming API] 生成的文件名:', filename);
    return filename;
  } catch (error) {
    console.error('[Video Naming API] 生成文件名失败:', error);
    throw error;
  }
}

/**
 * 保存前端 MediaRecorder 生成的视频 Blob 到录制目录
 * @param {Blob} blob - 视频 Blob 数据
 * @param {string} filename - 目标文件名
 * @param {string} source - 来源标识，如 "mediarecorder"
 * @param {number} durationSec - 录制时长（秒）
 * @returns {Promise<Object>} 视频元数据
 */
export async function savePreviewVideoBlob(blob, filename, source, durationSec) {
  try {
    console.log('[Video Policy API] 保存预览视频 Blob:', { filename, source, durationSec, size: blob.size });

    // 将 Blob 转为 base64
    const base64Data = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onloadend = () => resolve(reader.result);
      reader.onerror = reject;
      reader.readAsDataURL(blob);
    });

    const metadata = await invoke('save_preview_video_blob', {
      base64Data,
      filename,
      source,
      durationSec
    });

    console.log('[Video Policy API] 预览视频保存成功:', metadata);
    return metadata;
  } catch (error) {
    console.error('[Video Policy API] 保存预览视频失败:', error);
    throw error;
  }
}

/**
 * 开始写入录制文件（分片落盘第 1 步）
 * @param {string} filename - 目标文件名（不含路径）
 * @returns {Promise<string>} 文件的绝对路径
 */
export async function beginVideoBlobFile(filename) {
  console.log('[Video Blob API] 开始写入录制文件:', filename);
  return invoke('begin_video_blob_file', { filename });
}

/**
 * 追加一个录制分片（分片落盘第 2 步）
 * @param {string} filename - 目标文件名（不含路径）
 * @param {string} base64Chunk - 分片数据的 base64
 * @returns {Promise<number>} 追加后的文件大小（字节）
 */
export async function appendVideoBlobChunk(filename, base64Chunk) {
  return invoke('append_video_blob_chunk', { filename, base64Chunk });
}

/**
 * 结束写入并注册到视频索引（分片落盘第 3 步）
 * @param {string} filename - 目标文件名（不含路径）
 * @param {string} source - 来源标识，如 "canvas"
 * @param {number} durationSec - 录制时长（秒）
 * @returns {Promise<Object>} 视频元数据
 */
export async function finishVideoBlobFile(filename, source, durationSec) {
  console.log('[Video Blob API] 结束写入录制文件:', { filename, source, durationSec });
  return invoke('finish_video_blob_file', { filename, source, durationSec });
}

/**
 * Blob → base64（去掉 data URL 前缀，后端只接受裸 base64）
 */
async function blobToBase64(blob) {
  const buffer = await blob.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  let binary = '';
  const CHUNK = 0x8000; // 分块拼接，避免超长参数导致栈溢出
  for (let i = 0; i < bytes.length; i += CHUNK) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + CHUNK));
  }
  return btoa(binary);
}

/**
 * 创建「录制文件分片写入器」
 *
 * 区域流录制（前端 MediaRecorder）产出的分片按时间顺序到达，
 * 这里保证串行写入，避免 IPC 并发导致分片顺序错乱。
 *
 * @param {string} filename - 目标文件名（不含路径）
 * @returns {Promise<Object>} 写入器实例
 */
export async function createRecordingFileWriter(filename) {
  const outputPath = await beginVideoBlobFile(filename);
  let queue = Promise.resolve();
  let totalBytes = 0;
  let failed = null;

  const append = (blob) => {
    if (!blob || blob.size === 0) {return queue;}
    queue = queue
      .then(async () => {
        if (failed) {return;}
        const base64 = await blobToBase64(blob);
        totalBytes = await appendVideoBlobChunk(filename, base64);
      })
      .catch((error) => {
        failed = error;
        console.error('[Video Blob API] 分片写入失败:', error);
      });
    return queue;
  };

  const finish = async (source, durationSec) => {
    await queue;
    if (failed) {throw failed;}
    return finishVideoBlobFile(filename, source, durationSec);
  };

  const abort = async () => {
    await queue;
    try {
      await finishVideoBlobFile(filename, 'canvas', 0);
    } catch (e) {
      console.warn('[Video Blob API] 清理未完成文件失败:', e);
    }
  };

  return {
    filename,
    outputPath,
    append,
    finish,
    abort,
    get totalBytes() {
      return totalBytes;
    },
    get hasError() {
      return !!failed;
    }
  };
}

/**
 * 获取录制目录路径
 * @returns {Promise<string>} 录制目录的绝对路径
 */
export async function getVideoDir() {
  try {
    console.log('[Video Policy API] 获取录制目录');
    const dir = await invoke('get_video_dir');
    console.log('[Video Policy API] 录制目录:', dir);
    return dir;
  } catch (error) {
    console.error('[Video Policy API] 获取录制目录失败:', error);
    throw error;
  }
}

/**
 * 完成视频录制并注册到策略引擎
 * @param {string} filename - 文件名
 * @param {string} source - 来源 ("ffmpeg", "mediarecorder", "canvas" 等)
 * @param {number} durationSec - 录制时长(秒)
 * @returns {Promise<Object>} 视频元数据
 */
export async function finalizeVideo(filename, source, durationSec) {
  try {
    console.log('[Video Policy API] 注册视频:', { filename, source, durationSec });
    const metadata = await invoke('finalize_video', {
      filename,
      source,
      durationSec
    });
    console.log('[Video Policy API] 视频注册成功:', metadata);
    return metadata;
  } catch (error) {
    console.error('[Video Policy API] 注册视频失败:', error);
    throw error;
  }
}

/**
 * 获取所有录制的视频列表
 * @returns {Promise<Array>} 视频元数据列表
 */
export async function listRecordedVideos() {
  try {
    console.log('[Video Policy API] 获取视频列表');
    const videos = await invoke('list_recorded_videos');
    console.log('[Video Policy API] 视频列表:', videos);
    return videos;
  } catch (error) {
    console.error('[Video Policy API] 获取视频列表失败:', error);
    throw error;
  }
}

/**
 * 把本地绝对路径转成 webview 可以加载的 URL
 *
 * 注意：`<video src="E:\视频录制\a.mp4">` 会被当作相对 http 路径（404 → 黑屏 0:00），
 * `file://` 在 webview 里同样被禁止，必须走 Tauri 的 asset 协议（convertFileSrc）。
 * 后端 `list_recorded_videos` 已把录制目录动态加入 asset 作用域。
 * @param {string} filePath - 本地绝对路径，或已经是可用的 URL
 * @returns {Promise<string>} 可直接赋给 img/video 的 URL
 */
export async function toPlayableUrl(filePath) {
  if (!filePath) {return '';}
  let p = String(filePath);
  // 已经是可用 URL（含后端返回的 asset URL）直接放行
  if (/^(https?|blob|data|asset|tauri|rtsp|rtsps):/i.test(p)) {return p;}
  // file:///E:/x.mp4 → E:/x.mp4
  if (/^file:\/\//i.test(p)) {
    p = decodeURIComponent(p.replace(/^file:\/\//i, ''));
  }
  try {
    const { convertFileSrc } = await import('@tauri-apps/api/core');
    const url = convertFileSrc(p);
    console.log('[Video Policy API] 播放 URL:', p, '->', url);
    return url;
  } catch (error) {
    console.warn('[Video Policy API] convertFileSrc 失败，回退原始路径:', error);
    return p;
  }
}

/**
 * 启动文件分享服务器
 * @returns {Promise<Object>} 服务器信息 { ip, port, url, recording_dir }
 */
export async function startFileShareServer() {
  try {
    console.log('[File Share API] 启动文件分享服务器');
    const info = await invoke('start_file_share_server');
    console.log('[File Share API] 服务器信息:', info);
    return info;
  } catch (error) {
    console.error('[File Share API] 启动服务器失败:', error);
    throw error;
  }
}

/**
 * 停止文件分享服务器
 * @returns {Promise<void>}
 */
export async function stopFileShareServer() {
  try {
    console.log('[File Share API] 停止文件分享服务器');
    await invoke('stop_file_share_server');
    console.log('[File Share API] 服务器已停止');
  } catch (error) {
    console.error('[File Share API] 停止服务器失败:', error);
    throw error;
  }
}

/**
 * 获取文件分享服务器信息
 * @returns {Promise<Object|null>} 服务器信息或 null
 */
export async function getFileShareServerInfo() {
  try {
    const info = await invoke('get_file_share_server_info');
    return info;
  } catch (error) {
    console.error('[File Share API] 获取服务器信息失败:', error);
    return null;
  }
}

/**
 * 删除指定的录制视频
 * @param {string} filename - 要删除的文件名
 * @returns {Promise<void>}
 */
export async function deleteRecordedVideo(filename) {
  try {
    console.log('[Video Policy API] 删除视频:', filename);
    await invoke('delete_recorded_video', { filename });
    console.log('[Video Policy API] 视频删除成功:', filename);
  } catch (error) {
    console.error('[Video Policy API] 删除视频失败:', error);
    throw error;
  }
}

/**
 * 获取当前清理策略
 * @returns {Promise<Object>} 清理策略配置
 */
export async function getCleanupPolicy() {
  try {
    console.log('[Video Policy API] 获取清理策略');
    const policy = await invoke('get_cleanup_policy');
    console.log('[Video Policy API] 清理策略:', policy);
    return policy;
  } catch (error) {
    console.error('[Video Policy API] 获取清理策略失败:', error);
    throw error;
  }
}

/**
 * 更新清理策略
 * @param {Object} policy - 策略配置
 * @param {number} policy.maxVideos - 最大保留视频数量
 * @param {number} policy.maxAgeDays - 最大保留天数
 * @param {number} policy.maxTotalSizeMb - 最大总大小(MB)
 * @param {boolean} policy.autoCleanup - 是否自动清理
 * @returns {Promise<void>}
 */
export async function setCleanupPolicy({ maxVideos, maxAgeDays, maxTotalSizeMb, autoCleanup }) {
  try {
    console.log('[Video Policy API] 更新清理策略:', { maxVideos, maxAgeDays, maxTotalSizeMb, autoCleanup });
    await invoke('set_cleanup_policy', {
      maxVideos,
      maxAgeDays,
      maxTotalSizeMb,
      autoCleanup
    });
    console.log('[Video Policy API] 清理策略更新成功');
  } catch (error) {
    console.error('[Video Policy API] 更新清理策略失败:', error);
    throw error;
  }
}

/**
 * 监听视频完成事件
 * @param {Function} callback - 回调函数，接收视频元数据
 * @returns {Function} 取消监听的函数
 */
export function onVideoFinalized(callback) {
  console.log('[Video Policy API] 监听视频完成事件');
  return listen('video_finalized', (event) => {
    console.log('[Video Policy Event] 视频完成:', event.payload);
    callback(event.payload);
  });
}

/**
 * 监听视频清理事件
 * @param {Function} callback - 回调函数，接收被删除的文件名列表
 * @returns {Function} 取消监听的函数
 */
export function onVideosCleaned(callback) {
  console.log('[Video Policy API] 监听视频清理事件');
  return listen('videos_cleaned', (event) => {
    console.log('[Video Policy Event] 视频清理完成:', event.payload);
    callback(event.payload);
  });
}
