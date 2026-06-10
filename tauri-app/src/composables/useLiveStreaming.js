/**
 * TCP 直播管理 Composable
 *
 * 教师端：点击"开始直播" → 调用 Rust 后端 Tauri 命令启动 TCP 直播
 *   - GStreamer 屏幕采集 → MJPEG 编码 → TCP 服务端单播到多个学生端
 *   - 优先使用 TCP 直播（低延迟、单播、强制推送）
 *   - ZLMediaKit RTMP/FLV 作为回退方案
 *
 * 学生端：自动连接 TCP 直播流 → 强制全屏显示
 */

import { ref, computed, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export function useLiveStreaming() {
  // ============================================
  // 状态定义
  // ============================================

  /** 直播状态: idle / connecting / streaming / error */
  const streamStatus = ref('idle')

  /** TCP 直播流信息（从 Rust 后端返回） */
  const tcpLiveInfo = ref(null)

  /** ZLMediaKit 直播流信息（回退方案） */
  const rtmpLiveInfo = ref(null)

  /** 直播模式: tcp / rtmp */
  const streamMode = ref('tcp')

  /** 当前观众数 */
  const viewers = ref(0)

  /** 直播开始时间 */
  const streamStartTime = ref(null)

  /** 错误信息 */
  const error = ref(null)

  /** 直播持续时间文本 */
  const streamDuration = computed(() => {
    if (!streamStartTime.value) return '00:00:00'
    const seconds = Math.floor((Date.now() - streamStartTime.value) / 1000)
    const h = Math.floor(seconds / 3600)
    const m = Math.floor((seconds % 3600) / 60)
    const s = seconds % 60
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  })

  const isStreaming = computed(() => streamStatus.value === 'streaming')
  const isConnecting = computed(() => streamStatus.value === 'connecting')
  const isIdle = computed(() => streamStatus.value === 'idle')
  const hasError = computed(() => !!error.value)

  /** MJPEG 播放地址（学生端直接用 <img> 加载） */
  const mjpegUrl = computed(() => {
    if (streamMode.value === 'tcp' && tcpLiveInfo.value) {
      return tcpLiveInfo.value.mjpeg_url
    }
    return ''
  })

  /** TCP 连接地址 */
  const tcpUrl = computed(() => {
    if (streamMode.value === 'tcp' && tcpLiveInfo.value) {
      return tcpLiveInfo.value.tcp_url
    }
    return ''
  })

  /** FLV 播放地址（回退方案） */
  const flvUrl = computed(() => {
    if (rtmpLiveInfo.value) {
      return rtmpLiveInfo.value.flv_url
    }
    return ''
  })

  /** WebSocket-FLV 播放地址（回退方案） */
  const wsFlvUrl = computed(() => {
    if (rtmpLiveInfo.value) {
      return rtmpLiveInfo.value.ws_flv_url
    }
    return ''
  })

  // ============================================
  // 事件监听
  // ============================================

  let unlistenFns = []

  /** 监听 TCP 直播错误 */
  listen('tcp_live_error', (event) => {
    console.error('[TCP直播] Rust 后端错误:', event.payload)
    error.value = event.payload?.error || 'TCP 直流出错'
    if (streamStatus.value === 'streaming') {
      streamStatus.value = 'error'
    }
  }).then(fn => unlistenFns.push(fn))

  /** 监听观众数量变化 */
  listen('tcp_live_viewer_count_changed', (event) => {
    console.log('[TCP直播] 观众数量变化:', event.payload)
    viewers.value = event.payload?.viewer_count || 0
  }).then(fn => unlistenFns.push(fn))

  /** 监听新学生端连接 */
  listen('tcp_live_viewer_joined', (event) => {
    console.log('[TCP直播] 新学生端连接:', event.payload)
    viewers.value = event.payload?.viewer_count || 0
  }).then(fn => unlistenFns.push(fn))

  // ============================================
  // 直播控制
  // ============================================

  /**
   * 开始直播
   * 优先使用 TCP 直播协议，如果失败则回退到 ZLMediaKit RTMP
   *
   * @param {Object} options - 直播配置
   * @param {string} options.resolution - 分辨率 (如 '1920x1080')
   * @param {number} options.fps - 帧率
   * @param {number} options.bitrate - 码率 (kbps)
   * @param {boolean} options.enable_audio - 是否启用音频
   * @param {boolean} options.enable_system_audio - 是否启用系统音频
   * @param {boolean} options.enable_microphone - 是否启用麦克风
   */
  const startStream = async (options = {}) => {
    streamStatus.value = 'connecting'
    error.value = null

    const config = {
      stream_id: 'canvas',
      resolution: options.resolution || '1920x1080',
      framerate: options.fps || 30,
      bitrate_kbps: options.bitrate || 2500,
      enable_audio: options.enable_audio !== false,
      enable_system_audio: options.enable_system_audio !== false,
      enable_microphone: options.enable_microphone || false,
      audio_bitrate_kbps: options.audio_bitrate_kbps || 128,
    }

    try {
      // 优先尝试 TCP 直播
      console.log('[直播] 尝试启动 TCP 直播...')
      const info = await invoke('start_tcp_live_streaming', { config })
      console.log('[直播] TCP 直播已启动:', info)

      tcpLiveInfo.value = info
      streamMode.value = 'tcp'
      streamStatus.value = 'streaming'
      streamStartTime.value = Date.now()
      viewers.value = info.viewer_count || 0

      // 通知 Node.js 服务端广播直播流信息
      broadcastTcpStreamInfo(info)

      return info
    } catch (tcpError) {
      console.warn('[直播] TCP 直播启动失败，尝试 ZLMediaKit RTMP 回退:', tcpError)

      // 回退到 ZLMediaKit RTMP
      try {
        console.log('[直播] 尝试 ZLMediaKit RTMP 推流...')
        const info = await invoke('start_canvas_live_streaming', { config })
        console.log('[直播] RTMP 直播已启动:', info)

        rtmpLiveInfo.value = info
        streamMode.value = 'rtmp'
        streamStatus.value = 'streaming'
        streamStartTime.value = Date.now()
        viewers.value = 0

        // 通知 Node.js 服务端广播直播流信息
        broadcastRtmpStreamInfo(info)

        return info
      } catch (rtmpError) {
        console.error('[直播] RTMP 直播也启动失败:', rtmpError)
        streamStatus.value = 'idle'
        error.value = `TCP 直播失败: ${tcpError}\nRTMP 直播失败: ${rtmpError}`
        throw new Error(error.value)
      }
    }
  }

  /**
   * 停止直播
   */
  const stopStream = async () => {
    if (streamStatus.value !== 'streaming' && streamStatus.value !== 'error') return

    try {
      if (streamMode.value === 'tcp' && tcpLiveInfo.value) {
        console.log('[直播] 停止 TCP 直播')
        await invoke('stop_tcp_live_streaming', {
          streamId: tcpLiveInfo.value.stream_id
        })
      } else if (streamMode.value === 'rtmp' && rtmpLiveInfo.value) {
        console.log('[直播] 停止 RTMP 直播')
        await invoke('stop_canvas_live_streaming', {
          streamId: rtmpLiveInfo.value.stream_id
        })
      }
    } catch (err) {
      console.error('[直播] 停止直播失败:', err)
    }

    // 通知服务端直播停止
    broadcastStreamStop()

    // 重置状态
    streamStatus.value = 'idle'
    streamStartTime.value = null
    viewers.value = 0
    tcpLiveInfo.value = null
    rtmpLiveInfo.value = null
    error.value = null
  }

  /**
   * 更新观众数量（从 Tauri 事件中更新）
   */
  const updateViewers = (count) => {
    viewers.value = count
  }

  /**
   * 获取当前直播流信息
   */
  const getStreamInfo = () => {
    if (streamMode.value === 'tcp') {
      return tcpLiveInfo.value
    }
    return rtmpLiveInfo.value
  }

  // ============================================
  // 服务端广播
  // ============================================

  /**
   * 通过 Node.js 服务端广播 TCP 直播流信息给学生端
   */
  const broadcastTcpStreamInfo = async (info) => {
    try {
      const serverUrl = `http://127.0.0.1:8080/api/live/broadcast`
      await fetch(serverUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'start',
          mode: 'tcp',
          streamInfo: {
            stream_id: info.stream_id,
            tcp_url: info.tcp_url,
            mjpeg_url: info.mjpeg_url,
            port: info.port,
            teacher_ip: info.teacher_ip,
            status: info.status
          }
        })
      })
      console.log('[直播] 已广播 TCP 流信息到服务端')
    } catch (error) {
      console.warn('[直播] 广播流信息失败（不影响直播）:', error.message)
    }
  }

  /**
   * 通过 Node.js 服务端广播 RTMP 直播流信息
   */
  const broadcastRtmpStreamInfo = async (info) => {
    try {
      const serverUrl = `http://127.0.0.1:8080/api/live/broadcast`
      await fetch(serverUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'start',
          mode: 'rtmp',
          streamInfo: {
            stream_id: info.stream_id,
            flv_url: info.flv_url,
            ws_flv_url: info.ws_flv_url,
            webrtc_url: info.webrtc_url,
            status: info.status
          }
        })
      })
      console.log('[直播] 已广播 RTMP 流信息到服务端')
    } catch (error) {
      console.warn('[直播] 广播流信息失败（不影响直播）:', error.message)
    }
  }

  /**
   * 通知服务端直播已停止
   */
  const broadcastStreamStop = async () => {
    try {
      const serverUrl = `http://127.0.0.1:8080/api/live/broadcast`
      await fetch(serverUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'stop',
          streamInfo: { stream_id: 'canvas' }
        })
      })
    } catch (error) {
      console.warn('[直播] 通知停止失败:', error.message)
    }
  }

  // ============================================
  // 清理
  // ============================================

  onUnmounted(() => {
    // 清理事件监听
    for (const fn of unlistenFns) {
      fn()
    }
    unlistenFns = []
  })

  return {
    // 状态
    streamStatus,
    streamMode,
    tcpLiveInfo,
    rtmpLiveInfo,
    viewers,
    streamStartTime,
    error,
    streamDuration,

    // 计算属性
    isStreaming,
    isConnecting,
    isIdle,
    hasError,
    mjpegUrl,
    tcpUrl,
    flvUrl,
    wsFlvUrl,

    // 方法
    startStream,
    stopStream,
    updateViewers,
    getStreamInfo,
  }
}
