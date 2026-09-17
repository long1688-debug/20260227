/**
 * 帧录制 API 接口
 * 用于与 Rust 后端进行通信
 */

import { invoke } from '@tauri-apps/api/core';

/**
 * 开始帧录制
 * @param {Object} options - 录制选项
 * @param {string} options.sessionId - 会话 ID
 * @param {string} options.outputPath - 输出路径
 * @param {number} options.width - 宽度
 * @param {number} options.height - 高度
 * @param {number} options.frameRate - 帧率
 * @param {number} [options.bitrate] - 码率 (kbps)，不传时使用 CRF 模式
 * @returns {Promise<string>} 输出路径
 */
export async function startFrameRecording(options) {
  try {
    console.log('[帧录制 API] 开始帧录制:', options);

    const result = await invoke('start_frame_recording', {
      sessionId: options.sessionId,
      outputPath: options.outputPath,
      width: options.width,
      height: options.height,
      frameRate: options.frameRate,
      bitrate: options.bitrate || null
    });

    console.log('[帧录制 API] 帧录制开始成功:', result);
    return result;
  } catch (error) {
    console.error('[帧录制 API] 开始帧录制失败:', error);
    throw error;
  }
}

/**
 * 停止帧录制
 * @param {string} sessionId - 会话 ID
 * @returns {Promise<string>} 输出文件路径
 */
export async function stopFrameRecording(sessionId) {
  try {
    console.log('[帧录制 API] 停止帧录制:', sessionId);

    const result = await invoke('stop_frame_recording', {
      sessionId
    });

    console.log('[帧录制 API] 帧录制已停止:', result);
    return result;
  } catch (error) {
    console.error('[帧录制 API] 停止帧录制失败:', error);
    throw error;
  }
}

/**
 * 推送帧到后端
 * @param {Object} frameData - 帧数据
 * @param {string} frameData.sessionId - 会话 ID
 * @param {number} frameData.frameIndex - 帧索引
 * @param {number} frameData.timestamp - 时间戳
 * @param {number} frameData.width - 宽度
 * @param {number} frameData.height - 高度
 * @param {string} frameData.format - 格式
 * @param {number} frameData.quality - 质量
 * @param {Uint8Array} frameData.data - 帧数据
 * @returns {Promise<void>}
 */
export async function pushCanvasFrame(frameData) {
  try {
    await invoke('push_canvas_frame', {
      sessionId: frameData.sessionId,
      frameIndex: frameData.frameIndex,
      timestamp: frameData.timestamp,
      width: frameData.width,
      height: frameData.height,
      format: frameData.format,
      quality: frameData.quality,
      data: Array.from(frameData.data)
    });
  } catch (error) {
    console.error('[帧录制 API] 推送帧失败:', error);
    throw error;
  }
}

/**
 * 获取活跃的帧录制会话
 * @returns {Promise<Array>} 活跃会话列表
 */
export async function getActiveFrameSessions() {
  try {
    const result = await invoke('get_active_frame_sessions');
    return result || [];
  } catch (error) {
    console.error('[帧录制 API] 获取活跃会话失败:', error);
    return [];
  }
}
