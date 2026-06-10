/**
 * ZLMediaKit 流媒体服务前端接口
 */

import { invoke } from '@tauri-apps/api/core'

// 🎯 安全 invoke 包装，消除回调 ID 错误
async function safeInvoke(command, args) {
  try {
    return await invoke(command, args)
  } catch (error) {
    const errMsg = error?.message || error?.toString?.() || String(error) || ''
    if (errMsg.includes('callback id') || errMsg.includes('Couldn\'t find callback')) {
      console.debug(`[RTSP Proxy API] 忽略回调 ID 错误 (命令: ${command})`)
      return null
    }
    throw error
  }
}

/**
 * 启动 ZLMediaKit 流媒体服务
 */
export async function startZLMediaKit() {
  return await safeInvoke('start_zlmediakit')
}

/**
 * 停止 ZLMediaKit 流媒体服务
 */
export async function stopZLMediaKit() {
  return await safeInvoke('stop_zlmediakit')
}

/**
 * 检查 ZLMediaKit 流媒体服务状态
 */
export async function checkZLMediaKitStatus() {
  return await safeInvoke('check_zlmediakit_status')
}

/**
 * 启动 RTSP 流代理（通过 ZLMediaKit addStreamProxy）
 * @param {string} rtspUrl - RTSP 流地址
 * @param {string} [streamId] - 可选的流 ID
 * @param {Object} [options] - 可选参数
 * @param {string} [options.username] - RTSP 用户名
 * @param {string} [options.password] - RTSP 密码
 * @returns {Promise<{success: boolean, streamId: string, flvUrl: string, wsUrl: string, rtspUrl: string, hlsUrl: string, webrtcUrl: string, backend: string, playMode: string}>}
 */
export async function startRtspStreamProxy(rtspUrl, streamId, options = {}) {
  const status = await checkZLMediaKitStatus()
  const httpPort = status?.port || 801
  const rtspPort = status?.rtsp_port || 554

  const result = await safeInvoke('proxy_network_stream', {
    streamUrl: rtspUrl,
    streamId: streamId,
    streamType: 'NetworkCamera',
    options: {
      username: options.username,
      password: options.password,
      enableRetry: true
    }
  })

  if (!result) {
    return { success: false, streamId: null }
  }

  return {
    success: true,
    streamId: result.id,
    streamUrl: result.flv_url,
    flvUrl: result.flv_url,
    wsUrl: result.ws_flv_url,
    wsFlvUrl: result.ws_flv_url,
    rtspUrl: `rtsp://127.0.0.1:${rtspPort}/live/${result.id}`,
    hlsUrl: `http://127.0.0.1:${httpPort}/live/${result.id}/hls.m3u8`,
    webrtcUrl: result.webrtc_url,
    status: result.status,
    backend: 'ZLMediaKit',
    playMode: 'webrtc',
    httpPort,
    rtspPort
  }
}

/**
 * 停止 RTSP 流代理（通过 ZLMediaKit delStreamProxy）
 * @param {string} streamId - 流 ID
 */
export async function stopRtspStreamProxy(streamId) {
  // 使用新版 stop_stream_proxy 命令替代旧版 stop_rtsp_stream_proxy
  const result = await safeInvoke('stop_stream_proxy', { streamId: streamId })
  return result || { success: true }
}

/**
 * 获取所有活跃的 RTSP 流（通过 ZLMediaKit getMediaList）
 * @returns {Promise<Array>}
 */
export async function getRtspStreams() {
  // 使用新版 get_active_streams 命令替代旧版 get_rtsp_streams
  return await safeInvoke('get_active_streams') || []
}

/**
 * 通过 ONVIF GetStreamUri 解析真实 RTSP 流地址
 * @param {string} ip - 摄像机 IP
 * @param {number} port - ONVIF 端口（默认 80）
 * @param {string} [username] - 认证用户名
 * @param {string} [password] - 认证密码
 * @returns {Promise<{uri: string, protocol: string, timeout: string}>}
 */
export async function getOnvifStreamUri(ip, port, username, password) {
  return await safeInvoke('get_onvif_stream_uri', { ip, port, username, password }) || null
}

/**
 * 确保 ZLMediaKit 流媒体服务已启动
 */
export async function ensureZLMediaKitRunning() {
  const status = await checkZLMediaKitStatus()
  if (!status || !status.running) {
    console.log('[ZLMediaKit] 服务未运行或检测失败，尝试启动...')
    await startZLMediaKit()
    // 等待服务启动
    await new Promise(resolve => setTimeout(resolve, 2000));
    console.log('[ZLMediaKit] 服务已启动')
  }
  return status || { running: false }
}
