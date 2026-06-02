/**
 * ZLMediaKit WebRTC 播放器
 *
 * 通过 RTCPeerConnection 与 ZLMediaKit 内置的 WebRTC 服务器交互
 * 延迟 <200ms，无需后端视频处理代码
 *
 * ZLMediaKit WebRTC 信令流程（HTTP + SDP 交换）：
 * 1. 前端创建 RTCPeerConnection，生成 offer SDP
 * 2. 将 offer SDP 通过 HTTP POST 发送给 ZLMediaKit
 * 3. ZLMediaKit 返回 answer SDP
 * 4. 前端设置 answer SDP，建立 WebRTC 连接
 */

// ZLMediaKit 默认配置
const ZLM_DEFAULT_HOST = '127.0.0.1'
const ZLM_DEFAULT_HTTP_PORT = 801
const ZLM_DEFAULT_SECRET = '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3'

// WebRTC 低延迟优化配置
// 🔧 修复：浏览器 WebRTC 仅支持 H.264（不支持 H.265）
// 🔧 修复：移除 codecPreferences（RTCPeerConnection 不支持此参数，会导致配置被忽略或报错）
const WEBRTC_CONFIG = {
  // 禁用 STUN/TURN（本地网络无需）
  iceServers: [],
  // 合并所有轨道到单个传输通道
  bundlePolicy: 'max-bundle',
  // 强制 RTCP 和 RTP 复用
  rtcpMuxPolicy: 'require',
  // 不预分配 ICE candidates（本地网络更快）
  iceCandidatePoolSize: 0,
  // 使用 unified-plan SDP 语义（现代 WebRTC 标准）
  sdpSemantics: 'unified-plan'
  // 🔧 移除以下无效配置：
  // - iceTransportPolicy: 'all' 是默认值，无需显式设置
  // - secure: true 不是 RTCPeerConnection 配置项
  // - codecPreferences: 不是 RTCPeerConnection 配置项
  //   编解码器偏好应通过 transceiver.setCodecPreferences() 设置
  //   且浏览器 WebRTC 不支持 H.265 解码
}

/**
 * ZLMediaKit WebRTC 播放器类
 */
export class ZLMediaKitWebRTCPlayer {
  /**
   * @param {HTMLVideoElement} videoElement - 视频元素
   * @param {Object} options - 配置选项
   * @param {string} [options.host] - ZLMediaKit 服务器地址
   * @param {number} [options.httpPort] - ZLMediaKit HTTP API 端口
   * @param {string} [options.secret] - ZLMediaKit API 密钥
   * @param {string} options.streamId - 流 ID（如 "live/camera1"）
   * @param {boolean} [options.enableAudio] - 是否启用音频（默认 true）
   * @param {boolean} [options.enableVideo] - 是否启用视频（默认 true）
   * @param {Function} [options.onStats] - 统计信息回调
   * @param {Function} [options.onError] - 错误回调
   * @param {Function} [options.onConnected] - 连接成功回调
   * @param {Function} [options.onDisconnected] - 断开连接回调
   */
  constructor(videoElement, options = {}) {
    this._videoElement = videoElement
    this._host = options.host || ZLM_DEFAULT_HOST
    this._httpPort = options.httpPort || ZLM_DEFAULT_HTTP_PORT
    this._secret = options.secret || ZLM_DEFAULT_SECRET
    this._streamId = options.streamId || ''
    this._enableAudio = options.enableAudio !== false
    this._enableVideo = options.enableVideo !== false
    this._onStats = options.onStats || null
    this._onError = options.onError || null
    this._onConnected = options.onConnected || null
    this._onDisconnected = options.onDisconnected || null

    this._pc = null
    this._isConnected = false
    this._isDestroyed = false
    this._statsInterval = null
    this._reconnectTimer = null
    this._reconnectAttempts = 0
    this._maxReconnectAttempts = 5
    this._reconnectDelay = 3000

    // 帧捕获相关
    this._canvas = null
    this._canvasCtx = null

    // 配置视频元素以降低延迟
    this._configureVideoElementForLowLatency()
  }

  /**
   * 配置视频元素以降低延迟
   * 🔧 修复：移除 buffered 属性覆盖（会导致 flv.js/WebRTC 播放器状态检测异常，引起黑屏）
   */
  _configureVideoElementForLowLatency() {
    if (!this._videoElement) return

    // 禁用预加载
    this._videoElement.preload = 'none'

    // 启用自动播放
    this._videoElement.autoplay = true

    // 启用 playsinline（避免全屏自动切换）
    this._videoElement.playsInline = true

    // 🔧 关键修复：WebRTC 自动播放需要 muted，否则浏览器会阻止播放导致黑屏
    // 先静音自动播放，用户可以手动取消静音
    this._videoElement.muted = true

    // 设置低延迟模式
    if (typeof this._videoElement.setSinkId === 'function') {
      try {
        this._videoElement.setSinkId('default')
      } catch (e) {
        // 忽略错误
      }
    }

    // 🔧 移除 buffered 属性覆盖：
    // 之前的代码覆盖了 buffered 属性使其始终返回 {length: 0}，
    // 这会导致 flv.js 和 WebRTC 播放器无法正确检测缓冲状态，
    // 从而引发播放器内部逻辑异常，最终导致黑屏。
  }

  /**
   * 获取 WebRTC 播放 URL
   * 🔧 修复：在 Tauri 生产环境中（无 Vite 代理），使用完整 URL
   */
  get webrtcPlayUrl() {
    const isTauri = typeof window !== 'undefined' && window.__TAURI__ !== undefined
    const baseUrl = isTauri ? `http://${this._host}:${this._httpPort}` : ''
    return `${baseUrl}/index/api/webrtc?app=live&stream=${this._streamId}&type=play&secret=${this._secret}`
  }

  /**
   * 连接并播放 WebRTC 流
   */
  async connect() {
    if (this._isDestroyed) {
      throw new Error('播放器已销毁')
    }

    // 关闭已有连接
    await this.disconnect()

    console.log(`[ZLM-WebRTC] ============================================`)
    console.log(`[ZLM-WebRTC] 🎯 开始 WebRTC 连接`)
    console.log(`[ZLM-WebRTC] Stream ID: ${this._streamId}`)
    console.log(`[ZLM-WebRTC] Host: ${this._host}:${this._httpPort}`)
    console.log(`[ZLM-WebRTC] Enable Audio: ${this._enableAudio}`)
    console.log(`[ZLM-WebRTC] Enable Video: ${this._enableVideo}`)
    console.log(`[ZLM-WebRTC] ============================================`)

    try {
      // 0. 等待流就绪（确保 RTSP 流已被成功拉取）
      console.log(`[ZLM-WebRTC] ⏳ 步骤0: 等待流就绪...`)
      await this._waitForStreamReady(15000)
      console.log(`[ZLM-WebRTC] ✅ 步骤0完成: 流已就绪`)

      // 1. 创建 RTCPeerConnection（使用低延迟优化配置）
      console.log(`[ZLM-WebRTC] 🛠️ 步骤1: 创建 RTCPeerConnection...`)
      this._pc = new RTCPeerConnection(WEBRTC_CONFIG)
      console.log(`[ZLM-WebRTC] ✅ 步骤1完成: RTCPeerConnection 创建成功`)

      // 2. 添加 transceiver（接收音视频），并确保至少有一个 active track（recvonly）
      console.log(`[ZLM-WebRTC] 🎤 步骤2: 添加音视频 transceiver...`)
      const existingTransceivers = this._pc.getTransceivers ? this._pc.getTransceivers() : []
      if (this._enableAudio) {
        const audioTr = existingTransceivers.find(t => t && (t.receiver?.track?.kind === 'audio' || t.kind === 'audio'))
        if (!audioTr) {
          this._pc.addTransceiver('audio', { direction: 'recvonly' })
          console.log(`[ZLM-WebRTC]  - 添加音频 transceiver`)
        } else {
          try { audioTr.direction = 'recvonly' } catch (e) { }
          console.log(`[ZLM-WebRTC]  - 确保音频 transceiver 为 recvonly`)
        }
      }
      if (this._enableVideo) {
        const videoTr = existingTransceivers.find(t => t && (t.receiver?.track?.kind === 'video' || t.kind === 'video'))
        if (!videoTr) {
          this._pc.addTransceiver('video', { direction: 'recvonly' })
          console.log(`[ZLM-WebRTC]  - 添加视频 transceiver`)
        } else {
          try { videoTr.direction = 'recvonly' } catch (e) { }
          console.log(`[ZLM-WebRTC]  - 确保视频 transceiver 为 recvonly`)
        }
      }
      console.log(`[ZLM-WebRTC] ✅ 步骤2完成: transceiver 添加成功`)

      // 3. 监听 track 事件
      console.log(`[ZLM-WebRTC] 🔍 步骤3: 设置事件监听器...`)
      this._pc.ontrack = (event) => {
        console.log(`[ZLM-WebRTC] 🎬 收到 ${event.track.kind} track, enabled: ${event.track.enabled}, readyState: ${event.track.readyState}`)
        if (event.streams && event.streams[0]) {
          console.log(`[ZLM-WebRTC] 📺 设置视频源，流ID: ${event.streams[0].id}`)
          this._videoElement.srcObject = event.streams[0]
          // 🔧 关键修复：设置 srcObject 后必须主动调用 play()
          // 浏览器自动播放策略要求：muted 的视频可以自动播放
          this._videoElement.play().catch(err => {
            console.warn(`[ZLM-WebRTC] 自动播放被阻止（可能需要用户交互）:`, err.message)
            // 🔧 尝试静音后播放
            this._videoElement.muted = true
            this._videoElement.play().catch(e => {
              console.warn(`[ZLM-WebRTC] 静音播放也失败:`, e.message)
            })
          })
        } else {
          // 🔧 修复：如果没有 streams，手动创建 MediaStream
          console.log(`[ZLM-WebRTC] ⚠️ track 事件没有 streams，手动添加到 MediaStream`)
          if (!this._videoElement.srcObject) {
            this._videoElement.srcObject = new MediaStream()
          }
          this._videoElement.srcObject.addTrack(event.track)
          this._videoElement.play().catch(() => { })
        }
      }

      // 4. 监听连接状态
      this._pc.onconnectionstatechange = () => {
        const state = this._pc?.connectionState
        console.log(`[ZLM-WebRTC] 🔗 连接状态变更: ${state}`)

        switch (state) {
          case 'connected':
            this._isConnected = true
            this._reconnectAttempts = 0
            this._startStatsMonitor()
            this._onConnected?.()
            console.log(`[ZLM-WebRTC] 🎉 WebRTC 连接成功！`)
            break
          case 'disconnected':
          case 'failed':
            this._isConnected = false
            this._stopStatsMonitor()
            this._onDisconnected?.()
            console.log(`[ZLM-WebRTC] ⚠️ WebRTC 连接断开，尝试重连...`)
            this._attemptReconnect()
            break
          case 'closed':
            this._isConnected = false
            this._stopStatsMonitor()
            console.log(`[ZLM-WebRTC] 🚪 WebRTC 连接已关闭`)
            break
        }
      }

      this._pc.oniceconnectionstatechange = () => {
        const state = this._pc?.iceConnectionState
        console.log(`[ZLM-WebRTC] ❄️ ICE 连接状态: ${state}`)

        if (state === 'failed' || state === 'disconnected') {
          this._isConnected = false
          this._stopStatsMonitor()
          this._onDisconnected?.()
          console.log(`[ZLM-WebRTC] ⚠️ ICE 连接失败`)
          this._attemptReconnect()
        }
      }
      console.log(`[ZLM-WebRTC] ✅ 步骤3完成: 事件监听器设置成功`)

      // 5. 创建并设置本地 offer（不使用 legacy offerToReceive 参数，保证 unified-plan 下 m= 行由 transceiver 决定）
      console.log(`[ZLM-WebRTC] 📝 步骤4: 创建 offer SDP...`)
      const offer = await this._pc.createOffer()
      console.log(`[ZLM-WebRTC]  - Offer SDP 长度: ${offer.sdp.length}`)
      await this._pc.setLocalDescription(offer)
      console.log(`[ZLM-WebRTC] ✅ 步骤4完成: offer SDP 创建并设置成功`)

      // 6. 等待 ICE gathering 完成（或超时）
      console.log(`[ZLM-WebRTC] ❄️ 步骤5: 等待 ICE gathering...`)
      await this._waitForIceGathering(2000)
      console.log(`[ZLM-WebRTC] ✅ 步骤5完成: ICE gathering 完成`)

      // 7. 获取本地 SDP（优化后）
      console.log(`[ZLM-WebRTC] ⚡ 步骤6: 优化 SDP 以降低延迟...`)
      let localSdp = this._pc.localDescription.sdp

      // 🔍 调试：查看从 RTCPeerConnection 获取的原始 SDP
      console.log(`[ZLM-WebRTC] 🔍 原始 SDP 长度: ${localSdp.length}`)
      console.log(`[ZLM-WebRTC] 🔍 原始 SDP 前 200 字符:\n${localSdp.substring(0, Math.min(200, localSdp.length))}...`)
      const rawOrigin = localSdp.match(/^o=[^\r\n]*/m)
      console.log(`[ZLM-WebRTC] 🔍 原始 SDP 中的 origin: "${rawOrigin ? rawOrigin[0] : '未找到'}"`)

      localSdp = this._optimizeSdpForLowLatency(localSdp)
      console.log(`[ZLM-WebRTC] ✅ 步骤6完成: SDP 优化完成`)

      // 8. POST offer SDP 到 ZLMediaKit，获取 answer（大多数 ZLMediaKit 版本支持）
      console.log(`[ZLM-WebRTC] 📤 步骤7: 发送 offer SDP 到 ZLMediaKit...`)
      console.log(`[ZLM-WebRTC]  - URL: ${this.webrtcPlayUrl}`)

      let answerSdp = null
      try {
        const answerResponse = await this._exchangeSDP(localSdp)
        answerSdp = answerResponse.sdp
        console.log(`[ZLM-WebRTC] ✅ 步骤7完成: 收到 answer SDP，长度: ${answerSdp.length}`)

        // 9. 设置远端描述（answer）
        console.log(`[ZLM-WebRTC] 📥 步骤8: 设置远端描述...`)
        await this._pc.setRemoteDescription(
          new RTCSessionDescription({ type: 'answer', sdp: answerSdp })
        )
        console.log(`[ZLM-WebRTC] ✅ 步骤8完成: 远端描述设置成功`)
      } catch (err) {
        // 如果 ZLMediaKit 返回类似 "have_active_media" 的断言错误，说明服务端期望由服务端发起 offer（GET），
        // 此时回退到先 GET server-offer -> createAnswer -> POST answer 的流程以兼容不同版本或配置的 ZLMediaKit。
        const msg = err && err.message ? err.message : String(err)
        if (msg.includes('have_active_media') || msg.includes('必须确保最少有一个活跃的track') || msg.includes('active')) {
          console.warn('[ZLM-WebRTC] 检测到服务器要求服务端发起 offer，尝试回退到 GET-offer -> POST-answer 流程')

          // 获取服务端 offer
          const serverOffer = await this._getOfferFromZLM()

          // 设置远端描述为服务端 offer
          await this._pc.setRemoteDescription(new RTCSessionDescription({ type: 'offer', sdp: serverOffer.sdp }))

          // 创建 answer 并设置本地描述
          const answer = await this._pc.createAnswer()
          await this._pc.setLocalDescription(answer)

          // 等待 ICE gathering（短超时）并优化 answer
          await this._waitForIceGathering(2000)
          let answerLocalSdp = this._pc.localDescription.sdp
          answerLocalSdp = this._optimizeSdpForLowLatency(answerLocalSdp)

          // 将 answer 发回 ZLMediaKit（使用 JSON 格式）
          await this._sendAnswerToZLM(answerLocalSdp)

          console.log('[ZLM-WebRTC] ✅ 回退流程完成：已发送 answer 给 ZLMediaKit')
        } else {
          throw err
        }
      }

      console.log(`[ZLM-WebRTC] ============================================`)
      console.log(`[ZLM-WebRTC] 🎉 WebRTC 信令交换完成，等待媒体流...`)
      console.log(`[ZLM-WebRTC] ============================================`)

      // 10. 等待视频播放
      console.log(`[ZLM-WebRTC] ⏳ 步骤9: 等待视频播放...`)
      await this._waitForPlayback(10000)
      console.log(`[ZLM-WebRTC] ✅ 步骤9完成: 视频开始播放`)

    } catch (error) {
      console.error(`[ZLM-WebRTC] 连接失败:`, error)
      this._onError?.(error)
      throw error
    }
  }

  /**
   * 从 ZLMediaKit 获取 offer SDP（HTTP GET）
   */
  async _getOfferFromZLM() {
    const url = this.webrtcPlayUrl

    console.log(`[ZLM-WebRTC] GET offer from: ${url}`)

    const response = await fetch(url, {
      method: 'GET',
      headers: {
        'Accept': 'application/json'
      }
    })

    if (!response.ok) {
      const errorText = await response.text()
      console.error(`[ZLM-WebRTC] ❌ ZLMediaKit GET offer 失败:`, {
        status: response.status,
        statusText: response.statusText,
        error: errorText
      })
      throw new Error(`ZLMediaKit 获取 offer 失败 (HTTP ${response.status}): ${errorText}`)
    }

    const result = await response.json()

    if (result.code !== 0) {
      console.error(`[ZLM-WebRTC] ❌ ZLMediaKit 业务错误:`, result)
      throw new Error(`ZLMediaKit 获取 offer 错误: ${result.msg || '未知错误'}`)
    }

    if (!result.sdp) {
      throw new Error('ZLMediaKit 未返回 offer SDP')
    }

    console.log(`[ZLM-WebRTC] ✅ 获取 offer SDP 成功`)
    return { sdp: result.sdp, id: result.id }
  }

  /**
   * 向 ZLMediaKit 发送 answer SDP（HTTP POST）
   */
  async _sendAnswerToZLM(answerSdp) {
    const url = this.webrtcPlayUrl

    console.log(`[ZLM-WebRTC] POST answer to: ${url}`)
    console.log(`[ZLM-WebRTC] Answer SDP 长度: ${answerSdp.length}`)

    // 🔧 关键修复：确保 SDP 包含有效的 origin 字段（ZLMediaKit 要求）
    answerSdp = this._ensureSdpOrigin(answerSdp)

    // 🔧 关键修复：ZLMediaKit 官方客户端使用 text/plain 格式发送 SDP
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'text/plain;charset=utf-8'
      },
      body: answerSdp
    })

    if (!response.ok) {
      const errorText = await response.text()
      console.error(`[ZLM-WebRTC] ❌ ZLMediaKit POST answer 失败:`, {
        status: response.status,
        statusText: response.statusText,
        error: errorText
      })
      throw new Error(`ZLMediaKit 发送 answer 失败 (HTTP ${response.status}): ${errorText}`)
    }

    const result = await response.json()

    if (result.code !== 0) {
      console.error(`[ZLM-WebRTC] ❌ ZLMediaKit 业务错误:`, result)
      throw new Error(`ZLMediaKit 发送 answer 错误: ${result.msg || '未知错误'}`)
    }

    console.log(`[ZLM-WebRTC] ✅ 发送 answer SDP 成功`)
    return result
  }

  /**
   * 与 ZLMediaKit 交换 SDP（HTTP POST）
   * 🔧 修复：ZLMediaKit WebRTC 接口要求 text/plain 格式发送纯 SDP内容
   * 与官方 ZLMRTCClient.js 保持一致
   */
  async _exchangeSDP(offerSdp) {
    const url = this.webrtcPlayUrl

    console.log(`[ZLM-WebRTC] 发送 offer SDP 到: ${url}`)
    console.log(`[ZLM-WebRTC] Offer SDP 长度: ${offerSdp.length}`)
    console.log(`[ZLM-WebRTC] streamId: ${this._streamId}`)
    console.log(`[ZLM-WebRTC] host: ${this._host}:${this._httpPort}`)

    // � 调试：发送前检查原始 SDP
    console.log(`[ZLM-WebRTC] 📤 原始 SDP 前 300 字符:\n${offerSdp.substring(0, Math.min(300, offerSdp.length))}...`)
    const originBefore = offerSdp.match(/^o=[^\r\n]*/m)
    console.log(`[ZLM-WebRTC] 📤 原始 origin 行: "${originBefore ? originBefore[0] : '未找到'}"`)

    // � 关键修复：确保 SDP 包含有效的 origin 字段（ZLMediaKit 要求）
    // 如果 origin 字段为空或缺失，ZLMediaKit 会报错: Assertion failed: (!origin.empty())
    offerSdp = this._ensureSdpOrigin(offerSdp)

    // 🔍 强制验证：再次检查 origin 字段是否存在且有效
    const originAfter = offerSdp.match(/^o=[^\r\n]*/m)
    if (!originAfter) {
      console.error('[ZLM-WebRTC] ❌ 严重错误：_ensureSdpOrigin 未能添加 origin 字段！')
      throw new Error('SDP 缺少必需的 origin 字段，无法连接到 ZLMediaKit')
    }

    const originLine = originAfter[0]
    const originParts = originLine.split(/\s+/)
    if (originParts.length < 6 || originParts[1] === '' || originParts[1] === '0' || originParts[5] === '' || originParts[5] === '0.0.0.0') {
      console.error('[ZLM-WebRTC] ❌ 严重错误：_ensureSdpOrigin 未能生成有效的 origin 字段！')
      console.error('[ZLM-WebRTC] origin 行:', originLine)
      console.error('[ZLM-WebRTC] origin 字段拆分:', originParts)
      throw new Error('SDP 的 origin 字段无效，无法连接到 ZLMediaKit')
    }

    console.log(`[ZLM-WebRTC] 📤 发送前验证 - origin 行: "${originLine}"`)
    console.log(`[ZLM-WebRTC] 📤 发送前 SDP 前 500 字符:\n${offerSdp.substring(0, Math.min(500, offerSdp.length))}...`)

    // 🔍 调试：检查 SDP 是否包含正确的换行符
    const hasNewlines = offerSdp.includes('\n') || offerSdp.includes('\r')
    console.log(`[ZLM-WebRTC] 📤 SDP 包含换行符: ${hasNewlines}`)

    // 🔍 调试：准备发送的数据（纯文本格式）
    console.log(`[ZLM-WebRTC] 📤 发送的数据长度: ${offerSdp.length}`)

    // 🔧 关键修复：ZLMediaKit 官方客户端使用 text/plain 格式发送 SDP
    // 之前使用 JSON 格式可能导致服务端无法正确解析
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'Content-Type': 'text/plain;charset=utf-8'
      },
      body: offerSdp
    })

    if (!response.ok) {
      const errorText = await response.text()
      console.error(`[ZLM-WebRTC] ❌ ZLMediaKit 返回错误:`, {
        status: response.status,
        statusText: response.statusText,
        error: errorText
      })
      throw new Error(`ZLMediaKit WebRTC 信令交换失败 (HTTP ${response.status}): ${errorText}`)
    }

    const result = await response.json()

    if (result.code !== 0) {
      console.error(`[ZLM-WebRTC] ❌ ZLMediaKit 业务错误:`, result)
      throw new Error(`ZLMediaKit WebRTC 错误: ${result.msg || '未知错误'}`)
    }

    if (!result.sdp) {
      throw new Error('ZLMediaKit 未返回 answer SDP')
    }

    console.log(`[ZLM-WebRTC] 收到 answer SDP，长度: ${result.sdp.length}`)
    return { sdp: result.sdp, id: result.id }
  }

  /**
   * 等待流就绪（带重试机制）
   * @param {number} timeout - 超时时间（毫秒）
   */
  async _waitForStreamReady(timeout = 15000) {
    const startTime = Date.now()
    const checkInterval = 500 // 检查间隔

    return new Promise((resolve, reject) => {
      const check = async () => {
        if (this._isDestroyed) {
          reject(new Error('播放器已销毁'))
          return
        }

        const elapsed = Date.now() - startTime
        if (elapsed >= timeout) {
          // 🔧 修复：超时时输出诊断信息，帮助定位问题
          console.error(`[ZLM-WebRTC] ❌ 等待流就绪超时 (${timeout}ms)`, {
            streamId: this._streamId,
            host: this._host,
            httpPort: this._httpPort
          })
          reject(new Error(`等待流就绪超时 (${timeout}ms)，请检查：1) ZLMediaKit是否运行 2) RTSP地址是否正确 3) 摄像头是否在线`))
          return
        }

        const ready = await this._checkStreamReady()
        if (ready) {
          resolve()
          return
        }

        // 🔧 修复：更详细的等待日志
        if (elapsed % 3000 < checkInterval) {
          console.log(`[ZLM-WebRTC] ⏳ 流 ${this._streamId} 尚未就绪，等待中... (${Math.round(elapsed / 1000)}s/${Math.round(timeout / 1000)}s)`)
          console.log(`[ZLM-WebRTC] 提示：如果持续超时，请检查 RTSP 地址是否正确、摄像头是否在线、ZLMediaKit 是否运行`)
        }
        setTimeout(check, checkInterval)
      }

      check()
    })
  }

  /**
   * 检查流是否在 ZLMediaKit 中就绪
   */
  async _checkStreamReady() {
    try {
      // 🔧 修复：Tauri 环境中使用完整 URL
      const isTauri = typeof window !== 'undefined' && window.__TAURI__ !== undefined
      const baseUrl = isTauri ? `http://${this._host}:${this._httpPort}` : ''
      const apiUrl = `${baseUrl}/index/api/getMediaList?secret=${this._secret}`
      console.log(`[ZLM-WebRTC] 检查流是否就绪: ${this._streamId}`)

      const response = await fetch(apiUrl)
      if (!response.ok) {
        console.warn(`[ZLM-WebRTC] getMediaList 请求失败: ${response.status}`)
        return false
      }

      const data = await response.json()
      console.log(`[ZLM-WebRTC] getMediaList 响应:`, data)

      if (data.code !== 0 || !data.data) {
        return false
      }

      // 提取流ID的前缀（去除时间戳后缀）
      const streamPrefix = this._streamId?.split('_')[0] || this._streamId

      // 查找匹配的流（支持多种匹配方式）
      const stream = data.data.find(s => {
        const streamName = s.stream || s.app + '/' + s.streamId

        // 精确匹配
        if (streamName === this._streamId) return true

        // 前缀匹配（处理流ID生成差异）
        if (streamName?.startsWith(streamPrefix)) return true

        // 包含匹配
        if (streamName?.includes(this._streamId) || this._streamId?.includes(streamName)) return true

        return false
      })

      if (!stream) {
        console.warn(`[ZLM-WebRTC] 流 ${this._streamId} 未在列表中找到`)
        console.warn(`[ZLM-WebRTC] 可用流列表:`, data.data.map(s => s.stream || (s.app + '/' + s.streamId)))

        // 🎯 如果没有找到精确匹配的流，但存在其他流，则可能是流ID生成问题
        // 尝试检查是否有任何活跃的流，避免过于严格的检查导致无法播放
        if (data.data.length > 0) {
          console.log(`[ZLM-WebRTC] ℹ️ 检测到 ${data.data.length} 个可用流，尝试继续连接...`)
          return true  // 允许继续尝试，让 ZLMediaKit 处理
        }

        return false
      }

      console.log(`[ZLM-WebRTC] 找到流:`, stream)

      // 检查流状态
      const isAlive = stream.aliveSecond > 0 || stream.bytesSpeed > 0

      // 检查视频轨道是否就绪
      const hasReadyVideo = stream.tracks?.some(t => {
        const isVideo = t.codec_id === 0 || t.type === 'video' || t.codec_type === 'video'
        const isReady = t.ready !== false || t.isReady === true
        return isVideo && isReady
      })

      // 🎯 更宽松的检查：只要流存在且有数据传输，就认为就绪
      // 视频轨道可能需要一点时间才能准备好
      if (!hasReadyVideo && !isAlive) {
        console.warn(`[ZLM-WebRTC] 流 ${this._streamId} 的视频轨道未就绪，bytesSpeed=${stream.bytesSpeed}, aliveSecond=${stream.aliveSecond}`)

        // 如果流刚创建（createStamp 接近当前时间），允许等待
        const ageSeconds = Date.now() / 1000 - (stream.createStamp || 0)
        if (ageSeconds < 5) {
          console.log(`[ZLM-WebRTC] ℹ️ 流刚创建(${ageSeconds.toFixed(1)}s前)，继续等待...`)
          return false
        }

        // 🎯 如果流存在超过5秒但视频轨道未就绪，可能是RTSP拉流问题
        // 但仍然允许继续，让WebRTC尝试连接
        console.log(`[ZLM-WebRTC] ℹ️ 流存在但视频轨道未就绪，尝试继续连接...`)
        return true
      }

      console.log(`[ZLM-WebRTC] ✅ 流 ${this._streamId} 已就绪`)
      return true
    } catch (e) {
      console.warn(`[ZLM-WebRTC] 检查流就绪失败:`, e.message)
      return false
    }
  }

  /**
   * 等待 ICE gathering 完成
   */
  _waitForIceGathering(timeout = 2000) {
    return new Promise((resolve) => {
      let candidateCount = 0

      if (this._pc?.iceGatheringState === 'complete') {
        console.log(`[ZLM-WebRTC] ❄️ ICE gathering 已完成`)
        resolve()
        return
      }

      const timer = setTimeout(() => {
        console.log(`[ZLM-WebRTC] ❄️ ICE gathering 超时 (${timeout}ms)，已收集 ${candidateCount} 个候选者`)
        resolve()
      }, timeout)

      const onStateChange = () => {
        if (this._pc?.iceGatheringState === 'complete') {
          clearTimeout(timer)
          this._pc?.removeEventListener('icegatheringstatechange', onStateChange)
          console.log(`[ZLM-WebRTC] ❄️ ICE gathering 完成，共收集 ${candidateCount} 个候选者`)
          resolve()
        }
      }

      this._pc?.addEventListener('icegatheringstatechange', onStateChange)

      // 也监听 ICE candidate 事件
      this._pc?.addEventListener('icecandidate', (event) => {
        if (!event.candidate) {
          // null candidate 表示 gathering 完成
          clearTimeout(timer)
          console.log(`[ZLM-WebRTC] ❄️ ICE candidate 收集完成，共 ${candidateCount} 个候选者`)
          resolve()
        } else {
          candidateCount++
          const candidateType = event.candidate.type
          const candidateIp = event.candidate.address
          console.log(`[ZLM-WebRTC] ❄️ 收到 ICE candidate #${candidateCount}: ${candidateType} ${candidateIp}`)
        }
      })
    })
  }

  /**
   * 等待视频开始播放
   * 🔧 修复：增加视频尺寸检测（videoWidth > 0），确保真正有画面而非只是连接成功
   * 之前只检查 readyState，可能连接成功但无画面（黑屏）
   */
  _waitForPlayback(timeout = 10000) {
    return new Promise((resolve, reject) => {
      const startTime = Date.now()
      const checkInterval = 300
      let lastLogTime = 0

      const check = () => {
        if (this._isDestroyed) {
          reject(new Error('播放器已销毁'))
          return
        }

        const elapsed = Date.now() - startTime

        // 🔍 定期输出调试信息（每2秒一次）
        if (elapsed - lastLogTime > 2000) {
          lastLogTime = elapsed
          console.log(`[ZLM-WebRTC] 📊 等待播放中 (${elapsed}ms)`, {
            videoWidth: this._videoElement.videoWidth,
            videoHeight: this._videoElement.videoHeight,
            readyState: this._videoElement.readyState,
            paused: this._videoElement.paused,
            pcConnectionState: this._pc?.connectionState,
            pcIceConnectionState: this._pc?.iceConnectionState,
            iceGatheringState: this._pc?.iceGatheringState,
            hasSrcObject: !!this._videoElement.srcObject,
            numTracks: this._videoElement.srcObject?.getTracks().length || 0
          })
        }

        if (elapsed >= timeout) {
          // 🔧 超时时输出完整诊断信息
          console.warn(`[ZLM-WebRTC] ⚠️ 等待视频播放超时 (${timeout}ms)`, {
            paused: this._videoElement.paused,
            readyState: this._videoElement.readyState,
            videoWidth: this._videoElement.videoWidth,
            videoHeight: this._videoElement.videoHeight,
            srcObject: !!this._videoElement.srcObject,
            muted: this._videoElement.muted,
            pcConnectionState: this._pc?.connectionState,
            pcIceConnectionState: this._pc?.iceConnectionState,
            iceGatheringState: this._pc?.iceGatheringState,
            numTracks: this._videoElement.srcObject?.getTracks().length || 0,
            elapsed: elapsed
          })
          reject(new Error(`等待视频播放超时 (${timeout}ms)`))
          return
        }

        // 🔧 关键修复：检查视频尺寸而非仅 readyState
        // videoWidth > 0 表示解码器已收到首帧并成功解码
        const hasVideo = this._videoElement.videoWidth > 0 && this._videoElement.videoHeight > 0
        const isPlaying = !this._videoElement.paused && this._videoElement.readyState >= 2

        if (hasVideo && isPlaying) {
          console.log(`[ZLM-WebRTC] ✅ 视频开始播放, 分辨率: ${this._videoElement.videoWidth}x${this._videoElement.videoHeight}`)
          resolve()
          return
        }

        // 如果 readyState >= 2 但 videoWidth 为 0，可能是 H.265 编码不被浏览器支持
        if (isPlaying && !hasVideo && elapsed > 3000) {
          console.warn(`[ZLM-WebRTC] ⚠️ 连接成功但无画面，可能是 H.265 编码不被浏览器支持`)
          reject(new Error('H265_CODEC_UNSUPPORTED: 浏览器不支持 H.265/HEVC 编码，请降级到 FLV 或切换摄像头为 H.264'))
          return
        }

        // 🔍 检查 ICE 连接状态，如果 ICE 失败则提前终止等待
        const iceState = this._pc?.iceConnectionState
        if (iceState === 'failed') {
          console.error(`[ZLM-WebRTC] ❌ ICE 连接失败，终止等待`)
          reject(new Error('ICE 连接失败，请检查网络配置或 STUN/TURN 服务器设置'))
          return
        }

        setTimeout(check, checkInterval)
      }

      check()
    })
  }

  /**
   * 断开连接
   */
  async disconnect() {
    this._stopStatsMonitor()

    if (this._reconnectTimer) {
      clearTimeout(this._reconnectTimer)
      this._reconnectTimer = null
    }

    if (this._pc) {
      try {
        this._pc.ontrack = null
        this._pc.onconnectionstatechange = null
        this._pc.oniceconnectionstatechange = null
        this._pc.close()
      } catch (e) {
        console.warn('[ZLM-WebRTC] 关闭 PeerConnection 异常:', e)
      }
      this._pc = null
    }

    if (this._videoElement) {
      this._videoElement.srcObject = null
    }

    this._isConnected = false
  }

  /**
   * 优化 SDP 以降低延迟
   * 🔧 修复：移除手动注入 abs-send-time 扩展的逻辑
   * 原因：手动注入 SDP 扩展可能破坏 SDP 格式，导致 ZLMediaKit 解析失败
   * ZLMediaKit 的 answer SDP 已包含必要的 RTP 扩展
   * @param {string} sdp - 原始 SDP
   * @returns {string} 优化后的 SDP
   */
  _optimizeSdpForLowLatency(sdp) {
    if (!sdp) return sdp

    let optimized = sdp

    // 🔧 移除手动注入 abs-send-time 扩展的逻辑
    // 之前的代码在 SDP 中手动插入 a=extmap:2 行，
    // 但这可能导致 SDP 格式错误（如 extmap ID 冲突、位置错误），
    // ZLMediaKit 返回的 answer SDP 已包含必要的 RTP 扩展。
    //
    // 如果确实需要低延迟优化，应通过 ZLMediaKit 配置文件调整，
    // 而非在前端修改 SDP。

    return optimized
  }

  /**
   * 确保 SDP 包含有效的 origin 字段
   * ZLMediaKit 要求 SDP 必须包含非空的 origin 字段，否则会报错:
   * Assertion failed: (!origin.empty()), function mediakit::RtcSession::checkValid
   *
   * SDP 标准结构要求:
   * v=0 (版本)
   * o=<username> <sess-id> <sess-version> <nettype> <addrtype> <unicast-address> (源)
   * s=<session name> (会话名)
   *
   * @param {string} sdp - 原始 SDP
   * @returns {string} 确保包含有效 origin 的 SDP
   */
  _ensureSdpOrigin(sdp) {
    if (!sdp || typeof sdp !== 'string') {
      console.error('[ZLM-WebRTC] ❌ SDP 为空或不是字符串')
      return sdp
    }

    console.log(`[ZLM-WebRTC] 🔍 _ensureSdpOrigin - SDP 长度: ${sdp.length}`)
    console.log(`[ZLM-WebRTC] 🔍 SDP 完整内容:\n"${sdp}"`)

    // 将 SDP 按行分割，支持 \r\n 和 \n 两种格式
    const lines = sdp.split(/\r?\n/)

    // 输出所有行进行调试
    console.log(`[ZLM-WebRTC] 🔍 SDP 行数: ${lines.length}`)
    for (let i = 0; i < Math.min(lines.length, 10); i++) {
      console.log(`[ZLM-WebRTC] 🔍 行 ${i}: "${lines[i]}"`)
    }

    let originIndex = -1

    // 查找 origin 行（允许行首有空格）
    for (let i = 0; i < lines.length; i++) {
      const trimmedLine = lines[i].trim()
      if (trimmedLine.startsWith('o=')) {
        originIndex = i
        break
      }
    }

    // 检查是否存在无效的 origin（如 o= 或 o=0 0 IN IP4 0.0.0.0）
    let needsFix = false
    let existingOriginLine = ''

    if (originIndex >= 0) {
      existingOriginLine = lines[originIndex].trim()
      console.log(`[ZLM-WebRTC] 🔍 发现 origin 行 (索引: ${originIndex}): "${existingOriginLine}"`)

      // 检查 origin 行是否完整（有效的 origin 应该至少有 6 个字段）
      const originParts = existingOriginLine.split(/\s+/)
      console.log(`[ZLM-WebRTC] 🔍 origin 字段拆分: `, originParts)

      // 验证 origin 字段：至少6个字段，且关键字段不为空或无效值
      const isValidOrigin = originParts.length >= 6 &&
        originParts[1] !== '' &&
        originParts[1] !== '0' &&
        originParts[5] !== '' &&
        originParts[5] !== '0.0.0.0' &&
        originParts[5] !== '::'

      if (!isValidOrigin) {
        needsFix = true
        console.warn(`[ZLM-WebRTC] ⚠️ SDP origin 字段无效（字段数: ${originParts.length}），需要修复`)
      } else {
        console.log(`[ZLM-WebRTC] ✅ SDP origin 字段有效`)
        return sdp
      }
    } else {
      needsFix = true
      console.warn(`[ZLM-WebRTC] ⚠️ SDP 缺少 origin 字段，需要添加`)
    }

    // 生成有效的 origin 字段
    // origin 格式: o=<username> <sess-id> <sess-version> <nettype> <addrtype> <unicast-address>
    const username = '-'
    const sessId = Math.floor(Math.random() * 1000000000)
    const sessVersion = Math.floor(Date.now() / 1000)
    const nettype = 'IN'
    const addrtype = 'IP4'
    const unicastAddress = '127.0.0.1'

    const newOrigin = `o=${username} ${sessId} ${sessVersion} ${nettype} ${addrtype} ${unicastAddress}`
    console.log(`[ZLM-WebRTC] 🔧 生成新的 origin 字段: "${newOrigin}"`)

    // 使用数组操作替换或插入 origin 行
    if (originIndex >= 0) {
      // 替换旧的 origin 行
      lines[originIndex] = newOrigin
    } else {
      // 严格按照 SDP 标准顺序插入：在 v= 之后，s= 之前
      const vIndex = lines.findIndex(line => line.trim().startsWith('v='))
      const sIndex = lines.findIndex(line => line.trim().startsWith('s='))

      let insertIndex = 0
      if (sIndex >= 0) {
        // 在 s= 之前插入
        insertIndex = sIndex
      } else if (vIndex >= 0) {
        // 在 v= 之后插入
        insertIndex = vIndex + 1
      }

      lines.splice(insertIndex, 0, newOrigin)
      console.log(`[ZLM-WebRTC] 🔧 在索引 ${insertIndex} 处插入 origin 行`)
    }

    // 重新组合 SDP，使用 \n 作为换行符
    const fixedSdp = lines.join('\n')

    // 验证修复是否成功
    console.log(`[ZLM-WebRTC] 🔍 修复后的 SDP 前 300 字符:\n"${fixedSdp.substring(0, Math.min(300, fixedSdp.length))}..."`)

    const newOriginMatch = fixedSdp.match(/^o=[^\r\n]*/m)
    if (newOriginMatch && newOriginMatch[0] === newOrigin) {
      console.log(`[ZLM-WebRTC] ✅ SDP origin 修复成功`)
    } else {
      console.error(`[ZLM-WebRTC] ❌ SDP origin 修复失败，修复后找到: "${newOriginMatch ? newOriginMatch[0] : '未找到'}"`)
    }

    return fixedSdp
  }

  /**
   * 销毁播放器
   */
  async destroy() {
    this._isDestroyed = true
    await this.disconnect()
    this._canvas = null
    this._canvasCtx = null
  }

  /**
   * 自动重连
   */
  _attemptReconnect() {
    if (this._isDestroyed) return
    if (this._reconnectAttempts >= this._maxReconnectAttempts) {
      console.error(`[ZLM-WebRTC] 达到最大重连次数 (${this._maxReconnectAttempts})`)
      this._onError?.(new Error('WebRTC 连接失败，已达到最大重连次数'))
      return
    }

    this._reconnectAttempts++
    const delay = Math.min(this._reconnectDelay * this._reconnectAttempts, 15000)

    console.log(`[ZLM-WebRTC] 尝试重连 (${this._reconnectAttempts}/${this._maxReconnectAttempts})，${delay}ms 后重试...`)

    this._reconnectTimer = setTimeout(async () => {
      if (!this._isDestroyed) {
        try {
          await this.connect()
        } catch (e) {
          console.warn(`[ZLM-WebRTC] 重连失败:`, e.message)
        }
      }
    }, delay)
  }

  /**
   * 启动统计信息监控
   */
  _startStatsMonitor() {
    this._stopStatsMonitor()

    this._statsInterval = setInterval(async () => {
      if (!this._pc || this._isDestroyed) {
        this._stopStatsMonitor()
        return
      }

      try {
        const stats = await this._pc.getStats()
        const statsData = {
          timestamp: Date.now(),
          video: { bytesReceived: 0, packetsReceived: 0, packetsLost: 0, framesPerSecond: 0, jitter: 0 },
          audio: { bytesReceived: 0, packetsReceived: 0, packetsLost: 0, jitter: 0 },
          transport: { bytesReceived: 0, bytesSent: 0, rtt: 0 }
        }

        stats.forEach((report) => {
          if (report.type === 'inbound-rtp' && report.kind === 'video') {
            statsData.video.bytesReceived = report.bytesReceived || 0
            statsData.video.packetsReceived = report.packetsReceived || 0
            statsData.video.packetsLost = report.packetsLost || 0
            statsData.video.framesPerSecond = report.framesPerSecond || 0
            statsData.video.jitter = report.jitter || 0
          } else if (report.type === 'inbound-rtp' && report.kind === 'audio') {
            statsData.audio.bytesReceived = report.bytesReceived || 0
            statsData.audio.packetsReceived = report.packetsReceived || 0
            statsData.audio.packetsLost = report.packetsLost || 0
            statsData.audio.jitter = report.jitter || 0
          } else if (report.type === 'candidate-pair' && report.state === 'succeeded') {
            statsData.transport.bytesReceived = report.bytesReceived || 0
            statsData.transport.bytesSent = report.bytesSent || 0
            statsData.transport.rtt = report.currentRoundTripTime
              ? Math.round(report.currentRoundTripTime * 1000)
              : 0
          }
        })

        this._onStats?.(statsData)
      } catch (e) {
        // 忽略统计信息获取失败
      }
    }, 1000)
  }

  /**
   * 停止统计信息监控
   */
  _stopStatsMonitor() {
    if (this._statsInterval) {
      clearInterval(this._statsInterval)
      this._statsInterval = null
    }
  }

  /**
   * 从 video 元素捕获当前帧（用于 AI 分析）
   * @param {number} [width] - 输出宽度
   * @param {number} [height] - 输出高度
   * @returns {ImageData|null}
   */
  captureFrame(width, height) {
    if (!this._videoElement || this._videoElement.readyState < 2) {
      return null
    }

    const w = width || this._videoElement.videoWidth
    const h = height || this._videoElement.videoHeight

    if (!this._canvas) {
      this._canvas = document.createElement('canvas')
      this._canvasCtx = this._canvas.getContext('2d')
    }

    this._canvas.width = w
    this._canvas.height = h
    this._canvasCtx.drawImage(this._videoElement, 0, 0, w, h)
    return this._canvasCtx.getImageData(0, 0, w, h)
  }

  /**
   * 捕获帧为 Base64 图片（用于 AI 分析上传）
   * @param {string} [format='image/jpeg'] - 图片格式
   * @param {number} [quality=0.8] - 图片质量
   * @returns {string|null} Base64 编码的图片
   */
  captureFrameAsBase64(format = 'image/jpeg', quality = 0.8) {
    if (!this._videoElement || this._videoElement.readyState < 2) {
      return null
    }

    if (!this._canvas) {
      this._canvas = document.createElement('canvas')
      this._canvasCtx = this._canvas.getContext('2d')
    }

    this._canvas.width = this._videoElement.videoWidth
    this._canvas.height = this._videoElement.videoHeight
    this._canvasCtx.drawImage(this._videoElement, 0, 0)
    return this._canvas.toDataURL(format, quality)
  }

  /**
   * 使用 requestVideoFrameCallback 捕获帧（更高效，与视频帧同步）
   * @param {Function} callback - 帧回调 (videoElement, metadata) => void
   * @returns {number|null} 回调 ID（用于取消）
   */
  onVideoFrame(callback) {
    if (!this._videoElement || typeof this._videoElement.requestVideoFrameCallback !== 'function') {
      console.warn('[ZLM-WebRTC] requestVideoFrameCallback 不支持，使用 canvas 方式捕获帧')
      return null
    }

    return this._videoElement.requestVideoFrameCallback((now, metadata) => {
      callback(this._videoElement, metadata)
    })
  }

  /**
   * 取消帧回调
   * @param {number} id - 回调 ID
   */
  cancelVideoFrame(id) {
    if (this._videoElement && typeof this._videoElement.cancelVideoFrameCallback === 'function') {
      this._videoElement.cancelVideoFrameCallback(id)
    }
  }

  /**
   * 获取连接状态
   */
  get isConnected() {
    return this._isConnected
  }

  /**
   * 获取连接统计
   */
  get peerConnection() {
    return this._pc
  }
}

/**
 * 快速创建 WebRTC 播放器并连接
 * @param {HTMLVideoElement} videoElement - 视频元素
 * @param {string} streamId - 流 ID
 * @param {Object} [options] - 配置选项
 * @returns {Promise<ZLMediaKitWebRTCPlayer>}
 */
export async function createWebRTCPlayer(videoElement, streamId, options = {}) {
  const player = new ZLMediaKitWebRTCPlayer(videoElement, {
    ...options,
    streamId
  })
  await player.connect()
  return player
}

/**
 * 检查浏览器是否支持 WebRTC
 * WebRTC 提供低延迟（<200ms）播放体验，对时间戳同步问题更健壮
 * 优先使用 WebRTC，FLV 作为降级方案
 * @returns {boolean}
 */
export function isWebRTCSupported() {
  // 🔧 强制 WebRTC 模式（优先级最高）
  // 设置 window.__FORCE_WEBRTC__ = true 可强制使用 WebRTC
  if (window.__FORCE_WEBRTC__) {
    console.log('[ZLM-WebRTC] ⚡ 检测到强制 WebRTC 标志，强制使用 WebRTC 播放')
    // 即使基础检查失败也尝试使用
    return typeof RTCPeerConnection !== 'undefined'
  }

  // 基础检查：RTCPeerConnection 是否可用
  if (typeof RTCPeerConnection === 'undefined') {
    console.warn('[ZLM-WebRTC] RTCPeerConnection 不可用，将使用 FLV 播放')
    return false
  }

  // 🔧 检测 Tauri 环境
  const isTauri = typeof window !== 'undefined' && window.__TAURI__ !== undefined

  if (isTauri) {
    // 🎯 推荐：Tauri 环境中优先使用 WebRTC
    // WebRTC 对时间戳同步问题更健壮，能更好处理 RTSP 流的时间戳不稳定问题
    console.log('[ZLM-WebRTC] ✅ Tauri 环境检测：优先使用 WebRTC（低延迟，时间戳处理更健壮）')

    // 如果需要强制使用 FLV（调试用），可以设置 window.__FORCE_FLV__ = true
    if (window.__FORCE_FLV__) {
      console.log('[ZLM-WebRTC] 检测到强制 FLV 标志，使用 FLV 播放')
      return false
    }
    return true
  }

  // 非 Tauri 环境（普通浏览器），正常检测 WebRTC 支持
  return typeof navigator.mediaDevices !== 'undefined'
}

/**
 * 检查 ZLMediaKit WebRTC 服务是否可用
 * @param {string} [host] - 服务器地址
 * @param {number} [port] - HTTP 端口
 * @returns {Promise<boolean>}
 */
export async function checkZLMWebRTCAvailable(host = ZLM_DEFAULT_HOST, port = ZLM_DEFAULT_HTTP_PORT) {
  try {
    // 使用 getApiList 代替 getServerInfo（新版ZLMediaKit API）
    const response = await fetch(`/index/api/getApiList`, {
      method: 'GET',
      signal: AbortSignal.timeout(3000)
    })
    if (response.ok) {
      const data = await response.json()
      return data.code === 0
    }
    return false
  } catch {
    return false
  }
}

export default ZLMediaKitWebRTCPlayer
