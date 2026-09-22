/**
 * 直播管理 Store
 *
 * 职责：
 * - 管理 RTMP 推流状态和配置
 * - 管理直播开始/停止
 * - 管理直播统计信息
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { startSmartStream, stopStream as routerStopStream, getStreamStatus } from '@/composables/useStreamRouter'

export const useLiveStreamingStore = defineStore('liveStreaming', () => {
  // ============================================
  // 状态定义
  // ============================================

  /** 是否正在直播 */
  const isStreaming = ref(false)

  /** 直播开始时间戳 */
  const startTime = ref(null)

  /** 直播持续时间（秒） */
  const duration = ref(0)

  /** 当前观众数 */
  const viewers = ref(0)

  /** 当前推流码率 (kbps) */
  const currentBitrate = ref(0)

  /** RTMP 推流配置 */
  const rtmpConfig = ref({
    url: '',
    streamKey: '',
    bitrate: 2500,
    resolution: '1920x1080',
    fps: 30
  })

  /** 直播历史记录 */
  const streamingHistory = ref([])

  /** 直播错误信息 */
  const errorMessage = ref('')

  /** 当前直播流信息 */
  const currentStreamInfo = ref(null)

  // ============================================
  // Actions
  // ============================================

  /**
   * 确保 ZLMediaKit 流媒体服务器已启动
   * GStreamer 推流需要 ZLMediaKit 作为 RTMP 接收端
   */
  const ensureZLMediaKitRunning = async () => {
    try {
      // 先通过 HTTP 快速检查 ZLMediaKit 是否在运行（端口默认801，从统一配置读取）
      try {
        let zlmBase = 'http://127.0.0.1:801'
        try {
          const { getServiceUrl } = await import('../utils/networkConfig.js')
          zlmBase = await getServiceUrl('zlmediakit') || zlmBase
        } catch (e) {
          console.warn('[LiveStreamingStore] 读取 ZLM 配置失败，使用默认地址:', e?.message)
        }
        const resp = await fetch(`${zlmBase}/api/getServerConfig`, {
          method: 'GET',
          signal: AbortSignal.timeout(2000)
        })
        if (resp.ok) {
          console.log('[LiveStreamingStore] ZLMediaKit 已在运行')
          return
        }
      } catch {
        // HTTP 检查失败，可能未运行，继续尝试 Tauri API
      }

      // 通过 Tauri API 检查状态
      const status = await invoke('check_zlmediakit_status')
      if (status?.running) {
        console.log('[LiveStreamingStore] ZLMediaKit 已在运行 (Tauri检测)')
        return
      }

      // 启动 ZLMediaKit
      console.log('[LiveStreamingStore] 正在启动 ZLMediaKit...')
      await invoke('start_zlmediakit')

      // 等待服务完全启动（给 ZLMediaKit 3 秒初始化时间）
      await new Promise(resolve => setTimeout(resolve, 3000))
      console.log('[LiveStreamingStore] ZLMediaKit 启动完成')
    } catch (error) {
      console.error('[LiveStreamingStore] ZLMediaKit 启动失败:', error)
      throw new Error('流媒体服务启动失败，请检查 ZLMediaKit 是否已安装。' + (error?.message || ''))
    }
  }

  /**
    * 开始直播
    * 使用 stream_router 统一管理，自动选择最佳流媒体模式
    * @param {Object} config - 推流配置
    * @returns {Promise<Object>} 直播流信息
    */
  const startStream = async (config) => {
    try {
      console.log('[LiveStreamingStore] 开始直播:', config)

      // 更新配置
      rtmpConfig.value = { ...rtmpConfig.value, ...config }

      // 使用 stream_router 智能启动（自动 TCP → RTMP 回退）
      const streamInfo = await startSmartStream({
        stream_id: 'canvas',
        resolution: config?.resolution || rtmpConfig.value.resolution || '1920x1080',
        fps: config?.fps || rtmpConfig.value.fps || 30,
        bitrate: config?.bitrate || rtmpConfig.value.bitrate || 2500,
        enable_audio: true,
        enable_system_audio: config?.enable_system_audio ?? true,
        enable_microphone: config?.enable_microphone ?? true,
        audio_bitrate: config?.audio_bitrate_kbps || 128,
        crop_x: config?.crop_x ?? 0,
        crop_y: config?.crop_y ?? 0,
        crop_width: config?.crop_width ?? 1920,
        crop_height: config?.crop_height ?? 1080,
        window_title: '实训教学实践系统 - 教师端',
        av_sync_ms: config?.av_sync_ms ?? 0,
      })

      console.log('[LiveStreamingStore] 直播已启动:', streamInfo)

      // 统一流信息格式（兼容 TCP H.264 和 RTMP）
      const isTcpStream = streamInfo.stream_type === 'tcp_mjpeg'
        || String(streamInfo.mjpeg_url || '').startsWith('tcp://');
      const unifiedInfo = {
        stream_id: streamInfo.stream_id || 'canvas',
        status: streamInfo.success ? 'running' : 'stopped',
        stream_type: streamInfo.stream_type || (isTcpStream ? 'tcp_mjpeg' : 'rtmp'),
        tcp_url: streamInfo.tcp_url || null,
        mjpeg_url: streamInfo.mjpeg_url || null,
        flv_url: streamInfo.flv_url || streamInfo.mjpeg_url || null,
        ws_flv_url: streamInfo.ws_flv_url || null,
        webrtc_url: streamInfo.webrtc_url || null,
        viewers: streamInfo.viewer_count || 0,
        started_at: streamInfo.started_at || Date.now(),
        // Store 内部使用 tcp；广播层会转换成 h264_tcp。
        mode: isTcpStream ? 'tcp' : 'rtmp',
        teacher_ip: streamInfo.teacher_ip || null,
        port: streamInfo.port || null,
      }

      // 通过 Tauri 事件广播直播流信息给学生端
      broadcastStreamInfo(unifiedInfo)

      // 更新状态
      isStreaming.value = true
      startTime.value = Date.now()
      duration.value = 0
      errorMessage.value = ''
      currentStreamInfo.value = unifiedInfo

      // 启动计时器
      startDurationTimer()

      console.log(`[LiveStreamingStore] ${unifiedInfo.mode.toUpperCase()} 直播已开始`)
      return unifiedInfo
    } catch (error) {
      console.error('[LiveStreamingStore] 开始直播失败:', error)
      errorMessage.value = error.message || '开始直播失败'
      throw error
    }
  }

  /**
    * 停止直播（使用 stream_router 统一管理）
    * @returns {Promise<void>}
    */
  const stopStream = async () => {
    try {
      if (!isStreaming.value) {
        console.warn('[LiveStreamingStore] 当前未在直播')
        return
      }

      console.log('[LiveStreamingStore] 停止直播')

      // 使用 stream_router 统一停止（自动识别模式）
      if (currentStreamInfo.value) {
        const mode = ['h264_tcp', 'tcp', 'tcp_mjpeg'].includes(currentStreamInfo.value.mode)
          || currentStreamInfo.value.stream_type === 'tcp_mjpeg'
          ? 'tcp_mjpeg'
          : 'rtmp'
        const streamId = currentStreamInfo.value.stream_id || 'canvas'

        console.log(`[LiveStreamingStore] 停止 ${mode} 直播, stream_id: ${streamId}`)
        await routerStopStream({ streamType: mode, streamId })
      }

      // 通过 Tauri 事件通知服务端直播已停止
      broadcastStreamStop()

      // 记录到历史
      const historyItem = {
        id: Date.now(),
        startTime: startTime.value,
        endTime: Date.now(),
        duration: duration.value,
        config: { ...rtmpConfig.value },
        maxViewers: viewers.value,
        streamInfo: currentStreamInfo.value
      }
      streamingHistory.value.unshift(historyItem)

      // 重置状态
      isStreaming.value = false
      startTime.value = null
      duration.value = 0
      viewers.value = 0
      currentBitrate.value = 0
      errorMessage.value = ''
      currentStreamInfo.value = null

      // 停止计时器
      stopDurationTimer()

      console.log('[LiveStreamingStore] 直播已停止')
    } catch (error) {
      console.error('[LiveStreamingStore] 停止直播失败:', error)
      errorMessage.value = error.message || '停止直播失败'
      throw error
    }
  }

  /**
   * 保存 RTMP 配置
   * @param {Object} config - RTMP 配置
   */
  const saveRtmpConfig = (config) => {
    rtmpConfig.value = { ...rtmpConfig.value, ...config }
    console.log('[LiveStreamingStore] 保存 RTMP 配置:', rtmpConfig.value)

    // 持久化保存到本地存储
    try {
      localStorage.setItem('rtmpConfig', JSON.stringify(rtmpConfig.value))
    } catch (e) {
      console.error('[LiveStreamingStore] 持久化保存失败:', e)
    }
  }

  /**
   * 加载保存的 RTMP 配置
   */
  const loadRtmpConfig = () => {
    try {
      const saved = localStorage.getItem('rtmpConfig')
      if (saved) {
        rtmpConfig.value = JSON.parse(saved)
        console.log('[LiveStreamingStore] 加载 RTMP 配置:', rtmpConfig.value)
      }
    } catch (error) {
      console.error('[LiveStreamingStore] 加载 RTMP 配置失败:', error)
    }
  }

  /**
   * 更新观众数
   * @param {number} count - 观众数量
   */
  const updateViewers = (count) => {
    viewers.value = count
  }

  /**
   * 更新推流码率
   * @param {number} bitrate - 码率 (kbps)
   */
  const updateBitrate = (bitrate) => {
    currentBitrate.value = bitrate
  }

  /**
   * 清除错误信息
   */
  const clearError = () => {
    errorMessage.value = ''
  }

  /**
   * 清空直播历史
   */
  const clearHistory = () => {
    streamingHistory.value = []
    console.log('[LiveStreamingStore] 清空直播历史')
  }

  /**
   * 重置所有状态
   */
  const resetState = () => {
    isStreaming.value = false
    startTime.value = null
    duration.value = 0
    viewers.value = 0
    currentBitrate.value = 0
    errorMessage.value = ''
    stopDurationTimer()
    console.log('[LiveStreamingStore] 重置所有状态')
  }

  // ============================================
  // 内部方法
  // ============================================

  let durationTimer = null

  /**
   * 通过 Node.js 服务端广播直播流信息给学生端
   * 学生端收到后可用 FLV/WebRTC/MJPEG 地址拉流
   */
  const broadcastStreamInfo = async (streamInfo) => {
    try {
      // 通过 Node.js HTTP API 通知服务端直播已开始
      // ⚠️ 默认用 127.0.0.1：Tauri 生产环境 window.location.hostname 为 tauri.localhost，
      // 会导致 fetch 失败而收不到 live_stream_started 广播；Node 服务在本机且已放开 CORS。
      // 服务地址与端口从统一配置读取（config/network.ini）
      let serverBase = 'http://127.0.0.1:8080'
      try {
        const { getServiceUrl } = await import('../utils/networkConfig.js')
        serverBase = await getServiceUrl('server') || serverBase
      } catch (e) {
        console.warn('[LiveStreamingStore] 读取网络配置失败，使用默认广播地址:', e?.message)
      }
      const serverUrl = `${serverBase}/api/live/broadcast`

      // 对外协议使用 h264_tcp；Store 内部仍保留 tcp 以兼容教师端状态逻辑。
      const broadcastMode = ['tcp', 'tcp_mjpeg', 'h264_tcp'].includes(streamInfo.mode)
        ? 'h264_tcp'
        : (streamInfo.mode || 'rtmp');
      // 🎯 构建完整的广播消息，包含 TCP 模式所需的所有字段
      const broadcastData = {
        action: 'start',
        mode: broadcastMode,
        streamInfo: {
          stream_id: streamInfo.stream_id,
          status: streamInfo.status,
          // TCP/MJPEG 模式字段
          mjpeg_url: streamInfo.mjpeg_url || '',
          tcp_url: streamInfo.tcp_url || '',
          teacher_ip: streamInfo.teacher_ip || '',
          port: streamInfo.port || 0,
          codec: streamInfo.mode === 'tcp' || streamInfo.mode === 'h264_tcp' ? 'avc' : '',
          stream_format: streamInfo.mode === 'tcp' || streamInfo.mode === 'h264_tcp' ? 'annex-b' : '',
          // RTMP 模式字段（兼容旧版）
          flv_url: streamInfo.flv_url || '',
          ws_flv_url: streamInfo.ws_flv_url || '',
          webrtc_url: streamInfo.webrtc_url || '',
          // 元数据
          mode: broadcastMode,
          viewers: streamInfo.viewers || 0
        }
      }

      const response = await fetch(serverUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(broadcastData)
      })

      if (!response.ok) {
        const errorText = await response.text()
        throw new Error(`广播失败: HTTP ${response.status}${errorText ? ` - ${errorText}` : ''}`)
      }

      console.log('[LiveStreamingStore] 已广播流信息到服务端:', broadcastData)
    } catch (error) {
      // 广播失败不影响直播，只记录日志
      console.warn('[LiveStreamingStore] 广播流信息失败（不影响直播）:', error?.message || error)
    }
  }

  /**
   * 通知服务端直播已停止
   */
  const broadcastStreamStop = async () => {
    try {
      let serverBase = 'http://127.0.0.1:8080'
      try {
        const { getServiceUrl } = await import('../utils/networkConfig.js')
        serverBase = await getServiceUrl('server') || serverBase
      } catch (e) {
        console.warn('[LiveStreamingStore] 读取网络配置失败，使用默认广播地址:', e?.message)
      }
      const serverUrl = `${serverBase}/api/live/broadcast`
      const response = await fetch(serverUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'stop',
          streamInfo: { stream_id: 'canvas' }
        })
      })

      if (!response.ok) {
        const errorText = await response.text()
        throw new Error(`停止广播失败: HTTP ${response.status}${errorText ? ` - ${errorText}` : ''}`)
      }

      console.log('[LiveStreamingStore] 已通知服务端直播停止')
    } catch (error) {
      console.warn('[LiveStreamingStore] 通知停止失败:', error?.message || error)
    }
  }

  /**
   * 启动持续时间计时器
   */
  const startDurationTimer = () => {
    stopDurationTimer()
    durationTimer = setInterval(() => {
      if (startTime.value) {
        duration.value = Math.floor((Date.now() - startTime.value) / 1000)
      }
    }, 1000)
  }

  /**
   * 停止持续时间计时器
   */
  const stopDurationTimer = () => {
    if (durationTimer) {
      clearInterval(durationTimer)
      durationTimer = null
    }
  }

  // ============================================
  // Getters
  // ============================================

  /** 格式化的直播持续时间 */
  const formattedDuration = computed(() => {
    const hours = Math.floor(duration.value / 3600)
    const minutes = Math.floor((duration.value % 3600) / 60)
    const seconds = duration.value % 60

    if (hours > 0) {
      return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`
    }
    return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`
  })

  /** 直播状态文本 */
  const statusText = computed(() => {
    if (isStreaming.value) {
      return `直播中 ${formattedDuration.value}`
    }
    return '未直播'
  })

  /** 是否有错误 */
  const hasError = computed(() => {
    return errorMessage.value !== ''
  })

  return {
    // State
    isStreaming,
    startTime,
    duration,
    viewers,
    currentBitrate,
    rtmpConfig,
    streamingHistory,
    errorMessage,
    currentStreamInfo,

    // Actions
    startStream,
    stopStream,
    saveRtmpConfig,
    loadRtmpConfig,
    updateViewers,
    updateBitrate,
    clearError,
    clearHistory,
    resetState,

    // Getters
    formattedDuration,
    statusText,
    hasError
  }
})
