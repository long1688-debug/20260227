/**
 * ZLMediaKit WebRTC 播放器
 * 通过 ZLMediaKit 的 WebRTC（WHEP）接口拉流播放
 *
 * 协商流程：
 *  1. 创建 RTCPeerConnection，添加音视频 recvonly transceiver
 *  2. createOffer + setLocalDescription，等待 ICE 候选收集完成
 *  3. POST offer SDP 到 ZLM WHEP 端点（Content-Type: application/sdp）
 *  4. 解析响应（兼容纯 SDP 与 ZLM JSON {code,sdp} 两种格式）
 *  5. setRemoteDescription(answer)，ontrack 接收 MediaStream 并绑定到 video 元素
 */

export default class ZlmWebRTCPlayer {
  constructor(url, options = {}) {
    this.url = url
    this.videoElement = options.videoElement || null
    this.iceServers = options.iceServers || [{ urls: 'stun:stun.l.google.com:19302' }]
    this.pc = null
    this.stream = null
    this.ontrack = options.ontrack || null
    this.onstatechange = options.onstatechange || null
    this._state = 'idle'
  }

  _setState(state) {
    this._state = state
    if (this.onstatechange) {
      try { this.onstatechange(state) } catch (e) { /* ignore */ }
    }
  }

  get state() {
    return this._state
  }

  async play() {
    this._setState('connecting')
    this.pc = new RTCPeerConnection({ iceServers: this.iceServers })

    this.pc.ontrack = (event) => {
      this.stream = event.streams[0]
      if (this.videoElement) {
        this.videoElement.srcObject = this.stream
        this.videoElement.play().catch(() => { /* autoplay 可能被拦截 */ })
      }
      if (this.ontrack) {
        try { this.ontrack(this.stream) } catch (e) { /* ignore */ }
      }
    }

    this.pc.oniceconnectionstatechange = () => {
      const state = this.pc?.iceConnectionState
      if (state === 'connected' || state === 'completed') this._setState('connected')
      else if (state === 'failed' || state === 'disconnected') this._setState('failed')
    }

    this.pc.addTransceiver('video', { direction: 'recvonly' })
    this.pc.addTransceiver('audio', { direction: 'recvonly' })

    const offer = await this.pc.createOffer()
    await this.pc.setLocalDescription(offer)

    // 等待 ICE 候选收集完成（带 2s 兜底，避免无 STUN 响应时卡死）
    await this._waitIceComplete()

    // WHEP 协商：POST offer SDP
    const response = await fetch(this.url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/sdp' },
      body: this.pc.localDescription.sdp
    })

    if (!response.ok) {
      const text = await response.text().catch(() => '')
      throw new Error(`ZLM WebRTC 协商失败: HTTP ${response.status} ${text.slice(0, 200)}`)
    }

    const answerSdp = await this._parseAnswerSdp(response)
    await this.pc.setRemoteDescription({ type: 'answer', sdp: answerSdp })
  }

  /**
   * 等待 ICE 候选收集完成
   */
  async _waitIceComplete() {
    if (!this.pc || this.pc.iceGatheringState === 'complete') return
    return new Promise((resolve) => {
      const check = () => {
        if (this.pc?.iceGatheringState === 'complete') {
          this.pc.removeEventListener('icegatheringstatechange', check)
          resolve()
        }
      }
      this.pc.addEventListener('icegatheringstatechange', check)
      setTimeout(() => {
        this.pc?.removeEventListener('icegatheringstatechange', check)
        resolve()
      }, 2000)
    })
  }

  /**
   * 解析应答 SDP，兼容纯 SDP（WHEP 标准）与 ZLM JSON（{code, sdp, msg}）
   */
  async _parseAnswerSdp(response) {
    const contentType = response.headers.get('content-type') || ''
    const text = await response.text()
    if (contentType.includes('application/json') || text.trim().startsWith('{')) {
      try {
        const json = JSON.parse(text)
        if (json && typeof json.sdp === 'string') return json.sdp
        if (json && json.code != null && json.code !== 0) {
          throw new Error(`ZLM 返回错误码 ${json.code}: ${json.msg || ''}`)
        }
        throw new Error('ZLM 返回 JSON 但无 sdp 字段')
      } catch (e) {
        if (e instanceof SyntaxError) return text
        throw e
      }
    }
    return text
  }

  stop() {
    if (this.stream) {
      this.stream.getTracks().forEach(t => t.stop())
      this.stream = null
    }
    if (this.videoElement) {
      this.videoElement.srcObject = null
    }
    if (this.pc) {
      this.pc.ontrack = null
      this.pc.oniceconnectionstatechange = null
      this.pc.close()
      this.pc = null
    }
    this._setState('closed')
  }
}
