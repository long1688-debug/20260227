/**
 * 区域直播推流 Composable
 *
 * 教师端：将视频展示区域（.video-area）合成为独立视频流，推送到 ZLMediaKit
 * 优势：
 *   - 不受 DPI/多显示器/窗口裁剪影响
 *   - 自动包含批注、字幕、画中画等所有叠加层
 *   - 无需安装 GStreamer
 *   - GPU 加速合成，性能更好
 *
 * 学生端：从 ZLMediaKit 拉流，全屏显示无边框画面
 */

import { ref, computed, onUnmounted } from 'vue'
import { createRegionStreamComposer, createRegionAudioStream } from '@/utils/regionStreamComposer'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export function useRegionLiveStreaming() {
  // ============================================
  // 状态定义
  // ============================================

  const streamStatus = ref('idle') // idle / preparing / streaming / error
  const streamInfo = ref(null)
  const error = ref(null)
  const viewers = ref(0)
  const streamStartTime = ref(null)
  const composer = ref(null)
  const peerConnection = ref(null)
  const dataChannel = ref(null)

  const isStreaming = computed(() => streamStatus.value === 'streaming')
  const isPreparing = computed(() => streamStatus.value === 'preparing')
  const isIdle = computed(() => streamStatus.value === 'idle')
  const hasError = computed(() => !!error.value)

  const streamDuration = computed(() => {
    if (!streamStartTime.value) {return '00:00:00'}
    const seconds = Math.floor((Date.now() - streamStartTime.value) / 1000)
    const h = Math.floor(seconds / 3600)
    const m = Math.floor((seconds % 3600) / 60)
    const s = seconds % 60
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  })

  // ============================================
  // 直播控制
  // ============================================

  /**
   * 开始区域直播
   *
   * @param {Object} options - 直播配置
   * @param {string} options.streamId - 流 ID（默认 'canvas'）
   * @param {number} options.fps - 帧率（默认 30）
   * @param {number} options.maxWidth - 最大宽度（默认 1920）
   * @param {boolean} options.enableAudio - 是否启用音频（默认 true）
   * @param {boolean} options.enableMicrophone - 是否启用麦克风（默认 false）
   * @param {boolean} options.enableVideoAudio - 是否启用视频声音（默认 true）
   * @param {Object} options.watermark - 水印配置 { text, position, fontSize, color, opacity }
   * @returns {Promise<Object>} 直播流信息
   */
  const startStream = async (options = {}) => {
    const {
      streamId = 'canvas',
      fps = 30,
      maxWidth = 1920,
      enableAudio = true,
      enableMicrophone = false,
      enableVideoAudio = true,
      watermark = null
    } = options

    try {
      streamStatus.value = 'preparing'
      error.value = null

      console.log('[区域直播] 开始准备区域流...')

      // 1. 创建区域流合成器
      composer.value = createRegionStreamComposer({
        regionSelector: '.video-area',
        fps,
        maxWidth,
        background: '#000000',
        watermark
      })

      // 2. 启动区域视频流合成
      const videoStream = composer.value.start()
      console.log('[区域直播] 区域视频流已启动:', videoStream.getVideoTracks()[0]?.getSettings())

      // 3. 创建音频流（如果启用）
      let audioStream = null
      if (enableAudio) {
        try {
          const audioOptions = {
            microphone: enableMicrophone,
            videoAudio: enableVideoAudio,
            mixedAudio: false
          }
          audioStream = await createRegionAudioStream(audioOptions)
          if (audioStream && audioStream.stream) {
            // 将音频轨添加到视频流
            audioStream.stream.getAudioTracks().forEach(track => {
              videoStream.addTrack(track)
            })
            console.log('[区域直播] 区域音频流已启动')
          }
        } catch (audioError) {
          console.warn('[区域直播] 音频流启动失败，继续纯视频直播:', audioError)
        }
      }

      // 4. 调用后端创建 ZLMediaKit 推流会话
      const streamMeta = await invoke('proxy_webrtc_push', {
        streamId,
        options: {
          app: 'live',
          enableAudio: enableAudio,
          enableVideo: true
        }
      })

      console.log('[区域直播] ZLMediaKit 推流会话已创建:', streamMeta)

      // 5. 通过 WebRTC 推流到 ZLMediaKit
      await pushToZLMediaKit(videoStream, streamMeta)

      // 6. 更新状态
      streamInfo.value = {
        stream_id: streamId,
        status: 'streaming',
        stream_type: 'region_webrtc',
        flv_url: streamMeta.flv_url,
        ws_flv_url: streamMeta.ws_flv_url,
        webrtc_url: streamMeta.webrtc_url,
        viewer_count: 0,
        started_at: Date.now(),
        mode: 'region_webrtc'
      }

      streamStatus.value = 'streaming'
      streamStartTime.value = Date.now()

      // 7. 广播直播开始
      await broadcastStreamStart(streamInfo.value)

      console.log('[区域直播] 直播已启动，等待学生端连接...')
      return streamInfo.value

    } catch (err) {
      console.error('[区域直播] 启动失败:', err)
      streamStatus.value = 'error'
      error.value = err.message || '启动区域直播失败'

      // 清理资源
      cleanup()
      throw new Error(error.value)
    }
  }

  /**
   * 通过 WebRTC 推流到 ZLMediaKit
   */
  const pushToZLMediaKit = async (mediaStream, streamMeta) => {
    const pushUrl = streamMeta.source_url // WebRTC 推流地址

    console.log('[区域直播] 正在连接 ZLMediaKit:', pushUrl)

    // 解析推流 URL 参数
    const urlParams = new URL(pushUrl)
    const app = urlParams.searchParams.get('app') || 'live'
    const stream = urlParams.searchParams.get('stream') || 'canvas'
    const host = urlParams.origin

    // 创建 RTCPeerConnection
    peerConnection.value = new RTCPeerConnection({
      iceServers: [{ urls: 'stun:stun.l.google.com:19302' }]
    })

    // 添加媒体轨道
    mediaStream.getTracks().forEach(track => {
      peerConnection.value.addTrack(track)
      console.log('[区域直播] 已添加轨道:', track.kind, track.label)
    })

    // 创建数据通道（用于接收观众数量等元数据）
    dataChannel.value = peerConnection.value.createDataChannel('metadata')
    dataChannel.value.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data)
        if (data.viewer_count !== undefined) {
          viewers.value = data.viewer_count
        }
      } catch (e) {
        // 忽略解析错误
      }
    }

    // 监听连接状态
    peerConnection.value.onconnectionstatechange = () => {
      console.log('[区域直播] WebRTC 连接状态:', peerConnection.value.connectionState)
      if (peerConnection.value.connectionState === 'connected') {
        console.log('[区域直播] ✅ 已成功推流到 ZLMediaKit')
      } else if (peerConnection.value.connectionState === 'disconnected' ||
        peerConnection.value.connectionState === 'failed') {
        console.error('[区域直播] ❌ WebRTC 连接断开')
        streamStatus.value = 'error'
        error.value = 'WebRTC 连接断开'
      }
    }

    // 监听 ICE 候选
    peerConnection.value.onicecandidate = (event) => {
      if (event.candidate) {
        console.log('[区域直播] ICE 候选:', event.candidate)
      }
    }

    // 创建 Offer
    const offer = await peerConnection.value.createOffer({
      offerToReceiveAudio: false,
      offerToReceiveVideo: false
    })
    await peerConnection.value.setLocalDescription(offer)

    console.log('[区域直播] 正在发送 Offer 到 ZLMediaKit...')

    // 发送 Offer 到 ZLMediaKit，获取 Answer
    const answer = await fetch(`${host}/index/api/webrtc`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        type: 'offer',
        sdp: offer.sdp,
        app,
        stream,
        push: true
      })
    }).then(res => res.json())

    console.log('[区域直播] 收到 ZLMediaKit Answer')

    // 设置远程描述
    await peerConnection.value.setRemoteDescription(new RTCSessionDescription({
      type: 'answer',
      sdp: answer.sdp
    }))

    console.log('[区域直播] ✅ WebRTC 推流已建立')
  }

  /**
   * 停止直播
   */
  const stopStream = async () => {
    if (streamStatus.value !== 'streaming' && streamStatus.value !== 'error') {
      return
    }

    try {
      console.log('[区域直播] 正在停止直播...')

      // 1. 关闭 WebRTC 连接
      if (peerConnection.value) {
        peerConnection.value.close()
        peerConnection.value = null
      }

      // 2. 停止区域流合成器
      if (composer.value) {
        composer.value.stop()
        composer.value.dispose()
        composer.value = null
      }

      // 3. 调用后端停止推流
      const streamId = streamInfo.value?.stream_id || 'canvas'
      await invoke('stop_stream', {
        streamType: 'webrtc',
        streamId
      })

      // 4. 广播直播停止
      await broadcastStreamStop()

      console.log('[区域直播] 直播已停止')
    } catch (err) {
      console.error('[区域直播] 停止失败:', err)
    }

    // 重置状态
    cleanup()
  }

  /**
   * 清理资源
   */
  const cleanup = () => {
    if (peerConnection.value) {
      peerConnection.value.close()
      peerConnection.value = null
    }
    if (composer.value) {
      composer.value.dispose()
      composer.value = null
    }
    streamStatus.value = 'idle'
    streamInfo.value = null
    streamStartTime.value = null
    viewers.value = 0
    error.value = null
  }

  /**
   * 广播直播开始（通知学生端）
   */
  const broadcastStreamStart = async (info) => {
    try {
      // 通过 Tauri 事件或 HTTP API 广播
      const { getServiceUrl } = await import('../utils/networkConfig.js')
      const serverBase = await getServiceUrl('server') || 'http://127.0.0.1:8080'

      const response = await fetch(`${serverBase}/api/live/broadcast`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'start',
          mode: 'region_webrtc',
          streamInfo: {
            stream_id: info.stream_id,
            status: info.status,
            flv_url: info.flv_url,
            ws_flv_url: info.ws_flv_url,
            webrtc_url: info.webrtc_url,
            teacher_ip: '',
            port: 0,
            mode: 'region_webrtc',
            viewers: 0
          }
        })
      })

      if (!response.ok) {
        console.warn('[区域直播] 广播失败:', response.status)
      } else {
        console.log('[区域直播] ✅ 已广播直播信息')
      }
    } catch (err) {
      console.warn('[区域直播] 广播失败（不影响直播）:', err)
    }
  }

  /**
   * 广播直播停止
   */
  const broadcastStreamStop = async () => {
    try {
      const { getServiceUrl } = await import('../utils/networkConfig.js')
      const serverBase = await getServiceUrl('server') || 'http://127.0.0.1:8080'

      await fetch(`${serverBase}/api/live/broadcast`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'stop',
          mode: 'region_webrtc',
          streamInfo: {
            stream_id: streamInfo.value?.stream_id || 'canvas'
          }
        })
      })
    } catch (err) {
      console.warn('[区域直播] 广播停止失败:', err)
    }
  }

  // ============================================
  // 事件监听
  // ============================================

  const unlistenFns = []

  // 监听观众数量变化
  listen('region_live_viewer_count_changed', (event) => {
    console.log('[区域直播] 观众数量变化:', event.payload)
    viewers.value = event.payload?.viewer_count || 0
  }).then(fn => unlistenFns.push(fn))

  // 清理
  onUnmounted(() => {
    unlistenFns.forEach(fn => fn())
    cleanup()
  })

  return {
    // 状态
    streamStatus,
    streamInfo,
    error,
    viewers,
    streamStartTime,
    streamDuration,
    isStreaming,
    isPreparing,
    isIdle,
    hasError,

    // 控制
    startStream,
    stopStream,
    cleanup
  }
}
