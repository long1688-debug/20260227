/**
 * 统一流媒体路由 - 前端接口
 *
 * 通过 stream_router.rs 统一管理所有流媒体操作
 * 替代直接调用 start_tcp_live_streaming / start_canvas_live_streaming 等底层命令
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 启动流媒体
 * @param {Object} params
 * @param {'tcp_mjpeg'|'rtmp'|'flv'|'webrtc'} params.streamType - 流媒体类型
 * @param {Object} [params.config] - 流媒体配置
 * @returns {Promise<Object>} 流媒体响应
 */
export async function startStream({ streamType, config = {} }) {
  try {
    const response = await invoke('start_stream', {
      streamType,
      config: Object.keys(config).length > 0 ? config : null,
    })
    console.log(`[StreamRouter] ${streamType} 流已启动:`, response)
    return response
  } catch (error) {
    console.error(`[StreamRouter] 启动 ${streamType} 流失败:`, error)
    throw error
  }
}

/**
 * 停止流媒体
 * @param {Object} params
 * @param {'tcp_mjpeg'|'rtmp'|'flv'|'webrtc'} params.streamType - 流媒体类型
 * @param {string} [params.streamId] - 流 ID（默认 'canvas'）
 * @returns {Promise<Object>} 流媒体响应
 */
export async function stopStream({ streamType, streamId = 'canvas' }) {
  try {
    const response = await invoke('stop_stream', {
      streamType,
      streamId,
    })
    console.log(`[StreamRouter] ${streamType} 流已停止:`, response)
    return response
  } catch (error) {
    console.error(`[StreamRouter] 停止 ${streamType} 流失败:`, error)
    throw error
  }
}

/**
 * 获取流媒体状态
 * @param {Object} params
 * @param {'tcp_mjpeg'|'rtmp'|'flv'|'webrtc'} params.streamType - 流媒体类型
 * @param {string} [params.streamId] - 流 ID（默认 'canvas'）
 * @returns {Promise<Object>} 流媒体响应
 */
export async function getStreamStatus({ streamType, streamId = 'canvas' }) {
  try {
    const response = await invoke('get_stream_status', {
      streamType,
      streamId,
    })
    console.log(`[StreamRouter] ${streamType} 流状态:`, response)
    return response
  } catch (error) {
    console.error(`[StreamRouter] 获取 ${streamType} 流状态失败:`, error)
    throw error
  }
}

/**
 * 智能启动流媒体（自动选择最佳模式）
 * 优先 TCP MJPEG（低延迟），失败回退 RTMP
 * @param {Object} config - 流媒体配置
 * @returns {Promise<Object>} 流媒体响应
 */
export async function startSmartStream(config = {}) {
  // 优先尝试 TCP MJPEG
  try {
    console.log('[StreamRouter] 尝试启动 TCP MJPEG 流...')
    const response = await startStream({
      streamType: 'tcp_mjpeg',
      config,
    })
    return response
  } catch (tcpError) {
    console.warn('[StreamRouter] TCP MJPEG 失败，回退到 RTMP:', tcpError.message)
  }

  // 回退到 RTMP
  try {
    console.log('[StreamRouter] 尝试启动 RTMP 流...')
    const response = await startStream({
      streamType: 'rtmp',
      config,
    })
    return response
  } catch (rtmpError) {
    console.error('[StreamRouter] RTMP 也失败:', rtmpError.message)
    throw new Error(`所有流媒体模式均失败: TCP(${tcpError?.message || 'unknown'}), RTMP(${rtmpError.message})`)
  }
}
