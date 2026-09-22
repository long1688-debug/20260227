/**
 * 安卓端音频回放（移动操控）
 *
 * 安卓「桌面投屏」开启后，会把系统声音以 PCM16 单声道原始数据
 * （0x03 帧 + 4 字节小端采样率）回传到教师端，这里用 Web Audio
 * 顺序调度播放，避免块与块之间的断续或延迟累积。
 */

let ctx = null
let ctxRate = 0
/** 下一块的期望开始时间（音频时间轴） */
let nextStart = 0
let queuedChunks = 0

function ensureContext(rate) {
  if (ctx && ctxRate === rate) {
    if (ctx.state === 'suspended') {void ctx.resume()}
    return ctx
  }
  destroyContext()
  try {
    const Ctor = window.AudioContext || window.webkitAudioContext
    if (!Ctor) {return null}
    ctx = new Ctor({ sampleRate: rate, latencyHint: 'interactive' })
    ctxRate = rate
    nextStart = 0
    queuedChunks = 0
    void ctx.resume()
    return ctx
  } catch (e) {
    console.warn('[MobileCastAudio] 创建 AudioContext 失败:', e)
    ctx = null
    ctxRate = 0
    return null
  }
}

function destroyContext() {
  if (ctx) {
    try {
      void ctx.close()
    } catch {
      /* 忽略 */
    }
  }
  ctx = null
  ctxRate = 0
  nextStart = 0
  queuedChunks = 0
}

/** 推入一块 base64 编码的 PCM16 单声道音频 */
export function pushMobileAudio(base64, sampleRate) {
  const rate = sampleRate > 0 ? sampleRate : 48000
  const audio = ensureContext(rate)
  if (!audio) {return}

  try {
    const binary = atob(base64)
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < binary.length; i += 1) {
      bytes[i] = binary.charCodeAt(i)
    }
    const samples = bytes.byteLength >> 1
    if (samples < 1) {return}

    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
    const buffer = audio.createBuffer(1, samples, rate)
    const channel = buffer.getChannelData(0)
    for (let i = 0; i < samples; i += 1) {
      channel[i] = view.getInt16(i << 1, true) / 32768
    }

    const source = audio.createBufferSource()
    source.buffer = buffer
    source.connect(audio.destination)

    const now = audio.currentTime
    // 卡顿时重新对齐，避免延迟无限累积
    if (nextStart < now || nextStart > now + 0.6) {
      nextStart = now + 0.08
    }
    source.start(nextStart)
    nextStart += samples / rate
    queuedChunks += 1

    source.onended = () => {
      queuedChunks = Math.max(0, queuedChunks - 1)
    }
  } catch (e) {
    console.warn('[MobileCastAudio] 播放音频块失败:', e)
  }
}

/** 停止并释放音频播放资源 */
export function stopMobileAudio() {
  destroyContext()
}

export function isMobileAudioActive() {
  return ctx !== null && queuedChunks > 0
}
