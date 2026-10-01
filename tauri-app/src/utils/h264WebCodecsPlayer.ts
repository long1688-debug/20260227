/**
 * H.264 WebCodecs 播放器（教师端移动操控全屏回显用）
 *
 * 取代旧的 h264MsePlayer.ts——那个实现是"简化版"，手写的 moof 没有
 * ftyp/moov init segment、trun 结构也是错的，MSE 根本解不出画面。
 * 这里改用 WebCodecs VideoDecoder 直接解 Annex-B 裸流并绘制到 canvas
 * （解码逻辑与 ReceiverView.vue 中已验证可用的实现一致）。
 *
 * 数据通路：Rust h264_stream_service（TCP 19282 起）→ Tauri 事件
 * `h264-stream://frame`（base64 NALU，Annex-B）→ 本类 → canvas。
 */

import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { frameChannel, FrameKind } from '@/utils/frameChannel'

export interface H264WebCodecsPlayerOptions {
  /** 解码积压超过该阈值时丢弃增量帧，防止延迟累积 */
  maxQueueDepth?: number
}

/**
 * 强制色彩矩阵（null = 沿用 SPS VUI 里手机声明的矩阵）。
 *
 * 安卓这条链路走的是 ByteBuffer 输入：App 把 NV21 直接喂给编码器，
 * 编码器**不做** RGB→YUV 转换，所以 SPS VUI 里的 color 描述只是个标签，
 * 标签写对不对取决于上游 ImageReader/VirtualDisplay 的转换矩阵
 * （SurfaceFlinger 通常按 BT.601）。标签一旦写错，Chrome 就会用错矩阵 → 偏色。
 *
 * 运行时可切换，不用重新编译：
 *   localStorage.setItem('h264.forceMatrix', 'smpte170m')  // BT.601（默认）
 *   localStorage.setItem('h264.forceMatrix', 'bt709')      // BT.709
 *   localStorage.setItem('h264.forceMatrix', 'off')        // 关闭，交给 VUI
 * 刷新页面生效。
 */
const FORCE_MATRIX_KEY = 'h264.forceMatrix'

function resolveForcedMatrix(): VideoMatrixCoefficients | null {
  let v: string | null = 'smpte170m'
  try { v = localStorage.getItem(FORCE_MATRIX_KEY) } catch { /* 忽略 */ }
  if (v === null) { return 'smpte170m' } // 未设置：默认按 BT.601 解释
  if (v === '' || v === 'off' || v === 'auto') { return null }
  return v as VideoMatrixCoefficients
}

function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i)
  }
  return out
}

export class H264WebCodecsPlayer {
  private canvas: HTMLCanvasElement
  private ctx: CanvasRenderingContext2D | null = null
  private decoder: VideoDecoder | null = null
  private configured = false
  /** 收到过含切片数据（type 1/5）的访问单元——首个送入解码器的块必须是 key */
  private sawSliceData = false
  /** 暂存的纯参数集 NALU（SPS/PPS，MediaCodec 会单独输出一帧 CSD），
   *  拼到下一个带切片数据的访问单元前面，避免以 delta 块开头触发解码错误 */
  private pendingConfig: Uint8Array[] = []
  private unlistenFrame: UnlistenFn | null = null
  private unlistenAudio: UnlistenFn | null = null
  /** 本地 WebSocket 二进制帧通道订阅退订函数 */
  private unsubChannel: (() => void) | null = null
  private onFrameDecoded: (() => void) | null = null
  /** 强制矩阵（null=用 VUI），见文件顶部说明 */
  private forcedMatrix: VideoMatrixCoefficients | null = resolveForcedMatrix()
  private forcedMatrixLogged = false
  private maxQueueDepth: number
  private frameCount = 0
  private dropCount = 0
  /** 诊断：收到的事件数 / 解码输出帧数 */
  private eventsReceived = 0
  private decodedCount = 0
  private debugTimer: ReturnType<typeof setInterval> | null = null

  constructor(canvas: HTMLCanvasElement, options: H264WebCodecsPlayerOptions = {}) {
    this.canvas = canvas
    this.maxQueueDepth = options.maxQueueDepth ?? 8
  }

  /** WebView2（Chromium）支持 WebCodecs */
  static isSupported(): boolean {
    return typeof VideoDecoder !== 'undefined' && typeof EncodedVideoChunk !== 'undefined'
  }

  init(): void {
    if (!H264WebCodecsPlayer.isSupported()) {
      throw new Error('当前环境不支持 WebCodecs VideoDecoder')
    }
    this.ctx = this.canvas.getContext('2d')
    this.createDecoder()
  }

  private createDecoder(): void {
    this.decoder = new VideoDecoder({
      output: (frame) => this.drawFrame(frame),
      // 解码错误会让 VideoDecoder 进入 closed 状态（之后 decode 全部无效），
      // 必须重建并等下一个 I 帧 + SPS 重新配置
      error: (e) => {
        console.warn('[H264WebCodecs] 解码错误，重建解码器:', e)
        this.recoverDecoder()
      },
    })
  }

  private recoverDecoder(): void {
    if (this.decoder) {
      try {
        if (this.decoder.state !== 'closed') { this.decoder.close() }
      } catch {
        /* 忽略 */
      }
      this.decoder = null
    }
    this.configured = false
    this.sawSliceData = false
    this.pendingConfig = []
    try {
      this.createDecoder()
    } catch (e) {
      console.error('[H264WebCodecs] 重建解码器失败:', e)
    }
  }

  /** 解码出画面时的回调（用于 UI 置 hasImage） */
  setFrameDecodedCallback(cb: (() => void) | null): void {
    this.onFrameDecoded = cb
  }

  /** 重新绑定输出画布（叠加层 v-if 重建 DOM 后调用，解码器状态保持连续） */
  setCanvas(canvas: HTMLCanvasElement): void {
    this.canvas = canvas
    this.ctx = canvas.getContext('2d')
  }

  /** 订阅 Rust 侧转发的 H.264 帧事件 */
  async subscribeTauriEvents(): Promise<void> {
    // 幂等：重复调用（如画布重建）不重复订阅
    if (this.unsubChannel || this.unlistenFrame) { return }
    // 优先走本地 WebSocket 二进制帧通道（frameChannel 单例）：
    // 无 base64/JSON、不经 Tauri IPC——高频大负载 IPC 事件会在 WebView
    // 主线程反序列化，是投屏时教师端卡顿的主因。
    this.unsubChannel = frameChannel.subscribe((kind, flags, payload) => {
      if (kind !== FrameKind.VIDEO_H264) { return }
      this.eventsReceived++
      if (this.eventsReceived === 1) {
        console.log('[H264WebCodecs] 收到首帧(WS二进制):', payload.length, 'bytes, key=', !!(flags & 1))
      }
      this.feedAnnexB(payload)
    })

    // Tauri 事件作为回退（WS 通道不可用时仍能出画面）
    this.unlistenFrame = await listen('h264-stream://frame', (event: any) => {
      if (frameChannel.connected) { return } // WS 已连通，忽略 IPC 事件避免重复喂帧
      const payload = event.payload
      if (!payload || payload.kind !== 'video' || typeof payload.data !== 'string') {
        this.eventsReceived++
        return
      }
      this.eventsReceived++
      if (this.eventsReceived === 1) {
        console.log('[H264WebCodecs] 收到首个帧事件(IPC回退):', payload.data.length, 'chars (base64), key=', payload.isKeyFrame)
      }
      this.feedAnnexB(base64ToBytes(payload.data))
    })
    // 诊断：每 10 秒输出一次链路状态，定位断点在哪一环
    if (!this.debugTimer) {
      this.debugTimer = setInterval(() => {
        console.log(
          '[H264WebCodecs] 状态: 通道=' + (frameChannel.connected ? 'WS' : 'IPC') +
          ', 收到事件=' + this.eventsReceived +
          ', 送入解码=' + this.frameCount +
          ', 解码输出=' + this.decodedCount +
          ', 丢弃=' + this.dropCount +
          ', decoder=' + (this.decoder ? this.decoder.state : 'null') +
          ', configured=' + this.configured
        )
      }, 10000)
    }
  }

  unsubscribeTauriEvents(): void {
    this.unlistenFrame?.()
    this.unlistenAudio?.()
    this.unlistenFrame = null
    this.unlistenAudio = null
  }

  /** 喂入一帧 Annex-B 访问单元（可含多个 NALU，带 00 00 00 01 起始码） */
  feedAnnexB(data: Uint8Array): void {
    const decoder = this.decoder
    if (!decoder || decoder.state === 'closed') { return }

    // 扫描 NALU：分类切片数据（1=非 I 切片 / 5=IDR）与参数集（7=SPS / 8=PPS）
    let hasSlice = false
    let isKeyFrame = false
    let hasParamSet = false
    let spsOffset = -1
    let naluCount = 0
    const naluTypes: number[] = []
    for (let i = 0; i + 4 < data.length; i++) {
      if (data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 0 && data[i + 3] === 1) {
        const naluType = data[i + 4] & 0x1f
        naluTypes.push(naluType)
        naluCount++
        if (naluCount <= 10) {
          console.log(`[H264WebCodecs] NALU #${naluCount}: type=${naluType} at offset ${i}`)
        }
        if (naluType === 1 || naluType === 5) { hasSlice = true }
        if (naluType === 5) { isKeyFrame = true }
        if (naluType === 7 || naluType === 8) { hasParamSet = true }
        if (naluType === 7 && spsOffset === -1) { spsOffset = i }
      }
    }
    if (this.eventsReceived <= 5) {
      console.log(`[H264WebCodecs] 帧分析: ${data.length} bytes, ${naluCount} NALUs, types=[${naluTypes.join(',')}]`)
    }

    // 纯参数集（MediaCodec 的 CSD，通常 20~30 字节，无切片数据）：
    // 绝不能作为 delta 块喂入——WebCodecs 要求首个块是 key，否则直接解码错误并关闭。
    // 暂存起来，拼到下一个带切片数据的访问单元前面一起送入。
    if (!hasSlice) {
      if (hasParamSet) {
        this.pendingConfig.push(data)
        if (this.pendingConfig.length > 4) { this.pendingConfig.shift() }
      }
      return
    }

    // 解码器未配置：必须等 SPS（可以在本帧或暂存的 CSD 里）
    if (!this.configured) {
      let sps = spsOffset >= 0 ? data : null
      if (!sps) {
        for (const p of this.pendingConfig) {
          for (let i = 0; i + 4 < p.length; i++) {
            if (p[i] === 0 && p[i + 1] === 0 && p[i + 2] === 0 && p[i + 3] === 1 && (p[i + 4] & 0x1f) === 7) {
              sps = p
              break
            }
          }
          if (sps) { break }
        }
      }

      // 如果收到 IDR 帧（type 5）但仍无 SPS，使用默认配置
      if (!sps && isKeyFrame) {
        console.warn('[H264WebCodecs] 收到 IDR 帧但无 SPS，使用默认配置 avc1.64001E')
        try {
          decoder.configure({ codec: 'avc1.64001E', optimizeForLatency: true })
          this.configured = true
          console.log('[H264WebCodecs] 解码器已配置（默认）: avc1.64001E')
        } catch (e) {
          console.error('[H264WebCodecs] 解码器默认配置失败:', e)
          return
        }
      }

      if (!sps && !this.configured) {
        this.dropCount++
        if (this.dropCount <= 3) {
          console.log('[H264WebCodecs] 未配置且无 SPS，丢弃', data.length, 'bytes')
        }
        return
      }

      // 如果有 SPS，解析并配置
      if (sps && !this.configured) {
        const s = spsOffset >= 0
          ? spsOffset + 4
          : (() => {
            for (let i = 0; i + 4 < sps!.length; i++) {
              if (sps![i] === 0 && sps![i + 1] === 0 && sps![i + 2] === 0 && sps![i + 3] === 1 && (sps![i + 4] & 0x1f) === 7) { return i + 4 }
            }
            return -1
          })()
        if (s < 0 || s + 3 >= sps!.length) { return }
        const profileIdc = sps![s + 1]
        const levelIdc = sps![s + 3]
        const profile = profileIdc === 100 ? '6400' : profileIdc === 77 ? '4D00' : '4200'
        const level = levelIdc.toString(16).toUpperCase().padStart(2, '0')
        const codecString = `avc1.${profile}${level}`
        try {
          decoder.configure({ codec: codecString, optimizeForLatency: true })
          this.configured = true
          console.log('[H264WebCodecs] 解码器已配置:', codecString)
        } catch (e) {
          try {
            decoder.configure({ codec: 'avc1.64001E', optimizeForLatency: true })
            this.configured = true
            console.warn('[H264WebCodecs] 解码器降级配置 avc1.64001E，原因:', e)
          } catch (e2) {
            console.error('[H264WebCodecs] 解码器配置失败:', e2)
            return
          }
        }
      }
    }

    // 没收到过 IDR 之前，非关键帧无法解码（尤其是断线重连后的中段 P 帧），丢弃等 I 帧
    if (!this.sawSliceData && !isKeyFrame) {
      this.dropCount++
      return
    }
    this.sawSliceData = true

    // 拼接暂存的参数集前缀
    let payload = data
    if (this.pendingConfig.length > 0) {
      let total = data.length
      for (const p of this.pendingConfig) { total += p.length }
      const merged = new Uint8Array(total)
      let off = 0
      for (const p of this.pendingConfig) {
        merged.set(p, off)
        off += p.length
      }
      merged.set(data, off)
      payload = merged
      this.pendingConfig = []
    }

    // 解码积压过多时丢增量帧（等下一个 I 帧自动恢复），保持低延迟
    if (decoder.decodeQueueSize > this.maxQueueDepth && !isKeyFrame) { return }

    const chunk = new EncodedVideoChunk({
      type: isKeyFrame ? 'key' : 'delta',
      timestamp: performance.now() * 1000,
      data: payload,
    })
    try {
      decoder.decode(chunk)
      this.frameCount++
      if (this.frameCount === 1) {
        console.log('[H264WebCodecs] 首帧已送入解码器:', payload.length, 'bytes, key=', isKeyFrame)
      }
    } catch (e) {
      console.warn('[H264WebCodecs] decode 失败:', e)
      this.recoverDecoder()
    }
  }

  private drawFrame(frame: VideoFrame): void {
    try {
      if (this.canvas.width !== frame.displayWidth) { this.canvas.width = frame.displayWidth }
      if (this.canvas.height !== frame.displayHeight) { this.canvas.height = frame.displayHeight }

      // 色彩诊断：Chrome 是按 SPS 的 VUI（或其默认值）来把 YUV 转成 RGB 的。
      // 安卓编码器不声明矩阵时会对 >720p 默认按 BT.709 解释，而实际可能是 BT.601，
      // 表现为整幅画面偏蓝偏绿。这里把浏览器实际采用的色彩空间打出来便于核对。
      if (this.decodedCount === 0) {
        const cs = frame.colorSpace
        console.log('[H264WebCodecs] 解码色彩空间:', JSON.stringify({
          primaries: cs?.primaries,
          transfer: cs?.transfer,
          matrix: cs?.matrix,
          fullRange: cs?.fullRange,
        }), '分辨率:', frame.displayWidth + 'x' + frame.displayHeight)
      }

      // 强制矩阵：把帧按指定矩阵重新解释（new VideoFrame 带 colorSpace 会做色彩空间转换）
      let source: CanvasImageSource = frame
      let converted: VideoFrame | null = null
      if (this.forcedMatrix) {
        try {
          converted = new VideoFrame(frame, {
            colorSpace: {
              primaries: 'bt709',
              transfer: 'bt709',
              matrix: this.forcedMatrix,
              fullRange: false,
            },
          })
          source = converted
          if (!this.forcedMatrixLogged) {
            this.forcedMatrixLogged = true
            console.log('[H264WebCodecs] 强制按矩阵解释画面:', this.forcedMatrix,
              '（localStorage.' + FORCE_MATRIX_KEY + " 可改：smpte170m / bt709 / off）")
          }
        } catch (e) {
          this.forcedMatrix = null
          console.warn('[H264WebCodecs] 强制矩阵转换失败，回退直接绘制:', e)
        }
      }

      try {
        this.ctx?.drawImage(source, 0, 0)
      } finally {
        converted?.close()
      }
      this.decodedCount++
      if (this.onFrameDecoded) { this.onFrameDecoded() }
    } finally {
      frame.close()
    }
  }

  destroy(): void {
    this.unsubscribeTauriEvents()
    if (this.unsubChannel) {
      this.unsubChannel()
      this.unsubChannel = null
    }
    if (this.debugTimer) {
      clearInterval(this.debugTimer)
      this.debugTimer = null
    }
    this.onFrameDecoded = null
    if (this.decoder) {
      try {
        if (this.decoder.state !== 'closed') { this.decoder.close() }
      } catch {
        /* 忽略 */
      }
      this.decoder = null
    }
    this.ctx = null
    this.configured = false
    this.pendingConfig = []
    this.sawSliceData = false
  }
}
