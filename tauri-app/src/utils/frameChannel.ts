/**
 * 本地二进制帧通道（教师端前端单例）
 *
 * 连接 Rust h264_stream_service 的 WebSocket 帧通道（仅 127.0.0.1，
 * 端口 = 流端口 19282 + 1 起探测），以裸二进制接收视频/音频/旧链路帧，
 * 替代 base64 + Tauri IPC 事件——后者在 WebView 主线程反序列化，
 * 30fps 视频 + 高频音频包会把 UI 线程灌满（投屏卡顿的主因）。
 *
 * 帧格式：[类型(1)][标志(1)][负载]
 * 负载布局见各 FrameKind 注释，与 Rust h264_stream_service.rs 保持一致。
 */

/** WS 帧通道端口探测列表（Rust 侧绑定 流端口+1 起连续 4 个之一） */
const WS_PORTS = [19283, 19284, 19285, 19286]

/** 帧类型（与 Rust h264_stream_service::FRAME_KIND_* 对应） */
export const FrameKind = {
  /** H.264 NALU（新链路 TCP 19282）：负载 = Annex-B 裸流 */
  VIDEO_H264: 0x01,
  /** AAC 帧（新链路）：负载 = AAC 裸数据 */
  AUDIO_AAC: 0x02,
  /** 摄像头 JPEG（旧链路 WS 19281）：负载 = [deviceId u64 LE][JPEG] */
  JPEG_CAMERA: 0x10,
  /** 桌面 JPEG（旧链路）：负载 = [deviceId u64 LE][JPEG] */
  JPEG_SCREEN: 0x11,
  /** PCM16 音频（旧链路）：负载 = [deviceId u64 LE][采样率 u32 LE][PCM16] */
  PCM_AUDIO: 0x12,
} as const

export type FrameHandler = (kind: number, flags: number, payload: Uint8Array) => void

class LocalFrameChannel {
  private ws: WebSocket | null = null
  private everOpened = false
  private started = false
  private handlers = new Set<FrameHandler>()

  get connected(): boolean {
    return this.ws !== null
  }

  /** 订阅帧；WS 未连通期间不丢订阅，连上后自动生效 */
  subscribe(handler: FrameHandler): () => void {
    this.handlers.add(handler)
    this.ensureConnected()
    return () => {
      this.handlers.delete(handler)
    }
  }

  private ensureConnected(): void {
    if (this.started || this.ws) {return}
    this.started = true
    this.connect(0)
  }

  private connect(idx: number): void {
    if (idx >= WS_PORTS.length) {
      console.warn('[FrameChannel] 本地二进制帧通道不可用，相关功能回退 Tauri 事件(base64)')
      // 稍后重试（服务可能还没启动）
      setTimeout(() => this.connect(0), 3000)
      return
    }
    let ws: WebSocket
    try {
      ws = new WebSocket(`ws://127.0.0.1:${WS_PORTS[idx]}`)
    } catch {
      this.connect(idx + 1)
      return
    }
    ws.binaryType = 'arraybuffer'
    ws.onopen = () => {
      this.ws = ws
      this.everOpened = true
      console.log('[FrameChannel] 已连接本地二进制帧通道 ws://127.0.0.1:' + WS_PORTS[idx])
    }
    ws.onmessage = (ev) => {
      const buf = ev.data as ArrayBuffer
      if (buf.byteLength < 3) {return}
      const head = new Uint8Array(buf, 0, 2)
      const payload = new Uint8Array(buf, 2)
      this.handlers.forEach((handler) => {
        try {
          handler(head[0], head[1], payload)
        } catch {
          /* 单个订阅者出错不影响其它订阅者 */
        }
      })
    }
    ws.onclose = () => {
      if (this.ws === ws) {this.ws = null}
      if (this.everOpened) {
        // 中途断开：1 秒后从头重试
        setTimeout(() => this.connect(0), 1000)
      } else {
        // 该端口连不上：试下一个
        this.connect(idx + 1)
      }
    }
  }
}

/** 全局单例：多处订阅共用一条连接（Rust 侧 broadcast 按客户端数复制） */
export const frameChannel = new LocalFrameChannel()

/** 读取 [deviceId u64 LE] 头 */
export function readDeviceId(payload: Uint8Array): number {
  const dv = new DataView(payload.buffer, payload.byteOffset, Math.min(payload.byteLength, 8))
  return Number(dv.getBigUint64(0, true))
}

/** 读取 [deviceId u64 LE][采样率 u32 LE] 头 */
export function readDeviceIdAndRate(payload: Uint8Array): { deviceId: number; sampleRate: number } {
  const dv = new DataView(payload.buffer, payload.byteOffset, payload.byteLength)
  return {
    deviceId: Number(dv.getBigUint64(0, true)),
    sampleRate: dv.getUint32(8, true),
  }
}
