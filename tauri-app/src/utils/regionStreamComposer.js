/**
 * 区域视频流合成器（Region Stream Composer）
 *
 * 目标：让「视频展示区域」(.video-area) 自己生成一条独立的视频流用于录制，
 * 全程不使用桌面/窗口捕获（d3d11screencapturesrc），因此：
 *   - 不受窗口遮挡、最小化、缩放、多显示器、DPI 影响
 *   - 录到的就是该区域真实显示的画面（含布局、画中画、批注等）
 *
 * 实现：
 *   1. 遍历区域内可见的 video / img / canvas 元素
 *   2. 每个动画帧按元素在区域内的位置、object-fit、圆角、镜像状态，
 *      把它们绘制到一块独立的离屏画布上（等价于「区域截图」，但走 GPU 合成，不抓屏）
 *   3. canvas.captureStream(fps) 输出视频轨
 *   4. 另提供音频采集：麦克风 / 区域内视频声音 / 混音器总输出 → 一条音频轨
 *
 * 注意：DOM 文本类覆盖层（如字幕条、纯 CSS 元素）不参与合成，
 * 需要录进画面的元素请使用 canvas 实现；反之可用 data-recording-ignore 主动排除。
 */
import { audioMixer } from '@/utils/audioMixer'

/** 默认录制区域：视频展示区域 */
export const VIDEO_DISPLAY_AREA_SELECTOR = '.video-area'

/** 可被合成的「画面元素」 */
const DRAWABLE_SELECTOR = 'video, img, canvas'

/** 数据集标记：带此属性的元素不参与合成 / 不采集其声音 */
const IGNORE_ATTR = 'data-recording-ignore'

const log = (...args) => console.log('[RegionStream]', ...args)

/**
 * 解析录制区域元素
 * @param {string} selector
 * @returns {HTMLElement|null}
 */
export function resolveRegionElement(selector = VIDEO_DISPLAY_AREA_SELECTOR) {
  if (typeof document === 'undefined') { return null }
  return document.querySelector(selector)
}

/**
 * 计算「源图 → 目标框」的映射（等价于 CSS object-fit）
 */
function fitSourceToDest(fit, sw, sh, dw, dh) {
  if (fit === 'cover') {
    const scale = Math.max(dw / sw, dh / sh)
    const cropW = Math.min(sw, dw / scale)
    const cropH = Math.min(sh, dh / scale)
    return {
      sx: (sw - cropW) / 2,
      sy: (sh - cropH) / 2,
      sw: cropW,
      sh: cropH,
      dx: 0,
      dy: 0,
      dw,
      dh
    }
  }

  if (fit === 'contain' || fit === 'scale-down') {
    const scale = fit === 'scale-down'
      ? Math.min(1, dw / sw, dh / sh)
      : Math.min(dw / sw, dh / sh)
    const drawW = sw * scale
    const drawH = sh * scale
    return {
      sx: 0,
      sy: 0,
      sw,
      sh,
      dx: (dw - drawW) / 2,
      dy: (dh - drawH) / 2,
      dw: drawW,
      dh: drawH
    }
  }

  // fill（默认）
  return { sx: 0, sy: 0, sw, sh, dx: 0, dy: 0, dw, dh }
}

/** 圆角矩形路径（兼容不支持 ctx.roundRect 的 WebView） */
function pathRoundRect(ctx, x, y, w, h, r) {
  const radius = Math.max(0, Math.min(r, w / 2, h / 2))
  ctx.beginPath()
  if (radius <= 0.5) {
    ctx.rect(x, y, w, h)
    return
  }
  if (typeof ctx.roundRect === 'function') {
    ctx.roundRect(x, y, w, h, radius)
    return
  }
  ctx.moveTo(x + radius, y)
  ctx.arcTo(x + w, y, x + w, y + h, radius)
  ctx.arcTo(x + w, y + h, x, y + h, radius)
  ctx.arcTo(x, y + h, x, y, radius)
  ctx.arcTo(x, y, x + w, y, radius)
  ctx.closePath()
}

/** 判断元素是否可见（display/visibility/opacity/主动排除） */
function isElementVisible(el) {
  if (!el.isConnected) { return false }
  if (el.hasAttribute(IGNORE_ATTR)) { return false }
  const cs = window.getComputedStyle(el)
  if (!cs) { return false }
  if (cs.display === 'none' || cs.visibility === 'hidden') { return false }
  const opacity = parseFloat(cs.opacity)
  if (!Number.isNaN(opacity) && opacity <= 0.02) { return false }
  return true
}

/** 元素尺寸/就绪状态是否可绘制 */
function isRenderableMedia(el, rect) {
  if (rect.width < 2 || rect.height < 2) { return false }

  if (el.tagName === 'VIDEO') {
    if (el.readyState < 2) { return false }
    if (!el.videoWidth || !el.videoHeight) { return false }
  } else if (el.tagName === 'IMG') {
    if (!el.complete) { return false }
    if (!el.naturalWidth || !el.naturalHeight) { return false }
  } else if (el.tagName === 'CANVAS') {
    if (!el.width || !el.height) { return false }
  }

  return true
}

/** 原始画面尺寸 */
function getSourceSize(el) {
  if (el.tagName === 'VIDEO') { return { w: el.videoWidth, h: el.videoHeight } }
  if (el.tagName === 'IMG') { return { w: el.naturalWidth, h: el.naturalHeight } }
  return { w: el.width, h: el.height }
}

/** 是否被水平镜像（摄像头预览常见 transform: scaleX(-1)） */
function isMirrored(cs) {
  const transform = cs.transform
  if (!transform || transform === 'none') { return false }
  const matched = transform.match(/^matrix\(([^)]+)\)$/)
  if (!matched) { return false }
  const parts = matched[1].split(',').map((v) => parseFloat(v.trim()))
  return parts.length >= 4 && parts[0] < 0
}

/**
 * 绘制水印
 */
function drawWatermark(ctx, width, height, watermark) {
  if (!watermark || watermark.enabled === false) { return }
  const text = watermark.text
  if (!text) { return }

  const fontSize = Number(watermark.fontSize || watermark.font_size || 24)
  const opacity = watermark.opacity === undefined ? 0.8 : Number(watermark.opacity)
  const position = watermark.position || 'bottom-right'
  const margin = Math.round(fontSize * 0.6)

  ctx.save()
  ctx.globalAlpha = Math.max(0, Math.min(1, opacity))
  ctx.font = `${fontSize}px "Microsoft YaHei", "PingFang SC", sans-serif`
  ctx.textBaseline = 'middle'
  ctx.fillStyle = watermark.color || '#FFFFFF'
  ctx.shadowColor = 'rgba(0,0,0,0.6)'
  ctx.shadowBlur = 4

  const textWidth = ctx.measureText(text).width
  let x = width - margin - textWidth
  let y = height - margin - fontSize / 2

  if (position.includes('left')) { x = margin }
  if (position.includes('center')) { x = (width - textWidth) / 2 }
  if (position.includes('top')) { y = margin + fontSize / 2 }

  ctx.fillText(text, x, y)
  ctx.restore()
}

/**
 * 文本按最大宽度折行（逐字符测量，中英文都适用）
 */
function wrapText(ctx, text, maxWidth) {
  const lines = []
  if (!text) { return lines }
  let current = ''
  for (const ch of text) {
    const test = current + ch
    if (current && ctx.measureText(test).width > maxWidth) {
      lines.push(current)
      current = ch
    } else {
      current = test
    }
  }
  if (current) { lines.push(current) }
  return lines
}

/**
 * 绘制字幕（底部居中，可双行：原文 + 译文）
 *
 * @param {CanvasRenderingContext2D} ctx
 * @param {number} width
 * @param {number} height
 * @param {Object} subtitle - { original, translated, showOriginal }
 */
function drawSubtitle(ctx, width, height, subtitle) {
  if (!subtitle) { return }

  const original = String(subtitle.original || '').trim()
  const translated = String(subtitle.translated || '').trim()
  const showOriginal = subtitle.showOriginal !== false

  // 仅显示译文模式下，译文未就绪时不回退显示原文（与画布显示保持一致）
  const lines = []
  if (showOriginal && original) {
    lines.push(original)
    if (translated && translated !== original) { lines.push(translated) }
  } else if (translated) {
    lines.push(translated)
  }
  if (lines.length === 0) { return }

  const fontSize = Math.max(16, Math.min(44, Math.round(height / 26)))
  const lineHeight = Math.round(fontSize * 1.45)
  const padX = Math.round(fontSize * 0.9)
  const padY = Math.round(fontSize * 0.55)
  const maxTextWidth = width * 0.86

  ctx.save()
  ctx.font = `500 ${fontSize}px "Microsoft YaHei", "PingFang SC", "Noto Sans SC", sans-serif`
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'

  // 折行，最多保留 6 行，避免长句把画面占满
  let wrapped = []
  for (const line of lines) {
    wrapped = wrapped.concat(wrapText(ctx, line, maxTextWidth))
  }
  if (wrapped.length > 6) { wrapped = wrapped.slice(0, 6) }

  const textWidth = Math.max(...wrapped.map((l) => ctx.measureText(l).width))
  const boxW = Math.min(width * 0.94, textWidth + padX * 2)
  const boxH = wrapped.length * lineHeight + padY * 2
  const bottomMargin = Math.max(12, Math.round(height * 0.035))
  const boxX = (width - boxW) / 2
  const boxY = height - bottomMargin - boxH

  // 半透明黑底 + 圆角
  ctx.fillStyle = 'rgba(0, 0, 0, 0.75)'
  pathRoundRect(ctx, boxX, boxY, boxW, boxH, Math.round(fontSize * 0.3))
  ctx.fill()

  // 文本
  const centerX = width / 2
  let textY = boxY + padY + lineHeight / 2
  for (let i = 0; i < wrapped.length; i++) {
    const isTranslationLine = !showOriginal || (original && i > 0)
    ctx.fillStyle = isTranslationLine ? '#D7E3F4' : '#FFFFFF'
    ctx.shadowColor = 'rgba(0, 0, 0, 0.9)'
    ctx.shadowBlur = 4
    ctx.fillText(wrapped[i], centerX, textY)
    textY += lineHeight
  }
  ctx.restore()
}

/**
 * 创建区域流合成器
 *
 * @param {Object} options
 * @param {HTMLElement} [options.region] - 录制区域元素（默认 .video-area）
 * @param {string} [options.regionSelector='.video-area'] - 区域选择器
 * @param {number} [options.fps=30] - 输出帧率
 * @param {number} [options.maxWidth=1920] - 输出最大宽度
 * @param {string} [options.background='#000000'] - 画布底色
 * @param {Object} [options.watermark] - 水印配置 { text, position, fontSize, color, opacity }
 * @param {Function} [options.subtitleProvider] - 字幕提供函数，返回 { original, translated, showOriginal }
 * @returns {Object} 合成器实例
 */
export function createRegionStreamComposer(options = {}) {
  const {
    region = null,
    regionSelector = VIDEO_DISPLAY_AREA_SELECTOR,
    fps = 30,
    maxWidth = 1920,
    // 固定输出分辨率（宽高都 > 0 时生效）：按比例缩放并居中，多余区域补黑边，
    // 用于保证录制文件固定为 1920x1080 这类标准分辨率
    outputWidth = 0,
    outputHeight = 0,
    background = '#000000',
    watermark = null,
    subtitleProvider = null,
    layerRefreshInterval = 30
  } = options

  const regionEl = region || resolveRegionElement(regionSelector)
  if (!regionEl) {
    throw new Error(`找不到录制区域元素: ${regionSelector}`)
  }

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { alpha: false })
  if (!ctx) {
    throw new Error('无法创建 2D 画布上下文')
  }

  // 挂载到界面右下角（2x2，不可见、不可点击）：
  // 保持画布处于「已显示」状态，避免个别 WebView 对完全离屏画布降频 / 不产出帧
  canvas.setAttribute('aria-hidden', 'true')
  canvas.style.cssText =
    'position:fixed;right:0;bottom:0;width:2px;height:2px;opacity:0.01;pointer-events:none;z-index:0;'
  document.body.appendChild(canvas)

  let layers = []
  let layersTick = 0
  let stream = null
  let running = false
  let rafId = null
  let timerId = null
  let lastDrawAt = 0
  let frames = 0
  let width = 0
  let height = 0

  /**
   * 收集区域内可绘制的元素（元素列表按固定间隔刷新，位置每帧读取）
   */
  function collectLayers() {
    const next = []
    let nodes = []

    try {
      nodes = regionEl.querySelectorAll(DRAWABLE_SELECTOR)
    } catch (e) {
      nodes = []
    }

    nodes.forEach((el) => {
      if (el === canvas) { return }
      if (!isElementVisible(el)) { return }

      const cs = window.getComputedStyle(el)
      const fit = cs.objectFit && cs.objectFit !== 'fill' ? cs.objectFit : 'fill'

      next.push({
        el,
        tag: el.tagName,
        fit,
        radius: parseFloat(cs.borderTopLeftRadius) || 0,
        mirrored: isMirrored(cs)
      })
    })

    layers = next
    return layers
  }

  /**
   * 绘制一帧
   */
  function drawFrame() {
    lastDrawAt = performance.now()

    ctx.save()
    ctx.fillStyle = background
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    ctx.restore()

    let regionRect
    try {
      regionRect = regionEl.getBoundingClientRect()
    } catch (e) {
      return
    }
    if (regionRect.width < 1 || regionRect.height < 1 || width < 1) { return }

    if (layersTick++ % layerRefreshInterval === 0) {
      collectLayers()
    }

    // 该区域当前显示内容的 CSS 尺寸 → 画布像素的缩放比例
    // 固定分辨率模式下使用 cover：等比放大铺满画布，超出部分裁掉（无黑边）
    const outputFixed = outputWidth > 0 && outputHeight > 0
    const scale = outputFixed
      ? Math.max(canvas.width / regionRect.width, canvas.height / regionRect.height)
      : canvas.width / regionRect.width
    // cover 时偏移为负值，表示画面左右/上下被裁掉的部分，居中裁切
    const offsetX = outputFixed ? (canvas.width - regionRect.width * scale) / 2 : 0
    const offsetY = outputFixed ? (canvas.height - regionRect.height * scale) / 2 : 0

    for (const layer of layers) {
      const el = layer.el
      if (!el.isConnected) { continue }

      let rect
      try {
        rect = el.getBoundingClientRect()
      } catch (e) {
        continue
      }
      if (!isRenderableMedia(el, rect)) { continue }

      // 完全在区域外 → 跳过
      if (rect.right <= regionRect.left || rect.left >= regionRect.right) { continue }
      if (rect.bottom <= regionRect.top || rect.top >= regionRect.bottom) { continue }

      const src = getSourceSize(el)
      if (!src.w || !src.h) { continue }

      const destX = (rect.left - regionRect.left) * scale + offsetX
      const destY = (rect.top - regionRect.top) * scale + offsetY
      const destW = rect.width * scale
      const destH = rect.height * scale
      if (destW < 1 || destH < 1) { continue }

      const mapping = fitSourceToDest(layer.fit, src.w, src.h, destW, destH)

      ctx.save()
      // 圆角裁剪，保持与界面一致的视觉
      if (layer.radius > 0.5) {
        pathRoundRect(ctx, destX, destY, destW, destH, layer.radius * scale)
        ctx.clip()
      }
      // 镜像（摄像头预览）
      if (layer.mirrored) {
        const centerX = destX + destW / 2
        ctx.translate(centerX, 0)
        ctx.scale(-1, 1)
        ctx.translate(-centerX, 0)
      }

      try {
        ctx.drawImage(
          el,
          mapping.sx,
          mapping.sy,
          mapping.sw,
          mapping.sh,
          destX + mapping.dx,
          destY + mapping.dy,
          mapping.dw,
          mapping.dh
        )
      } catch (e) {
        // 极少数跨域/已释放的元素会失败，跳过即可，不影响整帧
      }
      ctx.restore()
    }

    drawWatermark(ctx, canvas.width, canvas.height, watermark)

    // 字幕叠加：每帧向外部获取当前字幕状态，保证与语音转写同步
    if (subtitleProvider) {
      try {
        drawSubtitle(ctx, canvas.width, canvas.height, subtitleProvider())
      } catch (e) {
        // 字幕绘制异常不应中断录制
      }
    }
    frames++
  }

  function loop() {
    if (!running) { return }
    drawFrame()
    rafId = requestAnimationFrame(loop)
  }

  /**
   * 开始合成，返回（仅含视频轨的）MediaStream
   * @returns {MediaStream}
   */
  function start() {
    if (running) { return stream }
    if (typeof canvas.captureStream !== 'function') {
      throw new Error('当前环境不支持 canvas.captureStream()，无法进行区域流录制')
    }

    const rect = regionEl.getBoundingClientRect()
    if (rect.width < 2 || rect.height < 2) {
      throw new Error('录制区域尺寸为 0，请确认视频展示区域可见')
    }

    // 尺寸：优先使用固定输出分辨率；否则按区域 CSS 尺寸 × 设备像素比，限制最大宽度，
    // 保证偶数（编码器要求）
    if (outputWidth > 0 && outputHeight > 0) {
      width = Math.max(2, Math.round(outputWidth) - (Math.round(outputWidth) % 2))
      height = Math.max(2, Math.round(outputHeight) - (Math.round(outputHeight) % 2))
    } else {
      const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1))
      let w = Math.round(rect.width * dpr)
      let h = Math.round(rect.height * dpr)
      if (w > maxWidth) {
        const k = maxWidth / w
        w = Math.round(w * k)
        h = Math.round(h * k)
      }
      width = Math.max(2, w - (w % 2))
      height = Math.max(2, h - (h % 2))
    }
    canvas.width = width
    canvas.height = height

    layersTick = 0
    collectLayers()
    drawFrame()

    stream = canvas.captureStream(fps)
    running = true

    rafId = requestAnimationFrame(loop)
    // 兜底：窗口被遮挡/最小化时 rAF 会被浏览器节流，用定时器保证仍有帧产出
    timerId = setInterval(() => {
      if (!running) { return }
      if (performance.now() - lastDrawAt > Math.max(50, 1000 / fps)) {
        drawFrame()
      }
    }, Math.max(16, Math.round(1000 / fps)))

    log(`区域流已启动 ${width}x${height}@${fps}fps`, {
      region: regionEl.className,
      layers: layers.length
    })
    return stream
  }

  /**
   * 停止合成（请在 MediaRecorder 停止之后调用）
   */
  function stop() {
    if (!running) { return }

    running = false
    if (rafId) { cancelAnimationFrame(rafId) }
    rafId = null
    if (timerId) { clearInterval(timerId) }
    timerId = null

    if (stream) {
      stream.getTracks().forEach((track) => {
        try {
          track.stop()
        } catch (e) {
          /* ignore */
        }
      })
    }
    stream = null
    layers = []
    log('区域流已停止', getStats())
  }

  /**
   * 释放资源（含离屏画布）
   */
  function dispose() {
    stop()
    try {
      canvas.remove()
    } catch (e) {
      /* ignore */
    }
  }

  function getStats() {
    return {
      running,
      width,
      height,
      frames,
      fps: Math.round(fps),
      layers: layers.length
    }
  }

  return {
    canvas,
    region: regionEl,
    start,
    stop,
    dispose,
    drawNow: drawFrame,
    getStats,
    get stream() {
      return stream
    },
    get isRunning() {
      return running
    }
  }
}

/**
 * 创建区域音频流（麦克风 / 区域内视频声音 / 混音器总输出 → 一条音轨）
 *
 * @param {Object} options
 * @param {HTMLElement} [options.region] - 录制区域元素，用于查找其中的视频声音
 * @param {boolean} [options.microphone=true] - 采集麦克风
 * @param {boolean} [options.videoAudio=false] - 采集区域内视频声音
 * @param {boolean} [options.mixedAudio=false] - 采集混音器总输出（即当前所有可听音频）
 * @param {string} [options.micDeviceId=''] - 指定麦克风设备
 * @returns {Promise<Object|null>} { stream, tracks, sources, dispose }
 */
export async function createRegionAudioStream(options = {}) {
  const {
    region = null,
    regionSelector = VIDEO_DISPLAY_AREA_SELECTOR,
    microphone = true,
    videoAudio = false,
    mixedAudio = false,
    micDeviceId = ''
  } = options

  if (!microphone && !videoAudio && !mixedAudio) {
    log('未启用任何音频源，录制将无声')
    return null
  }
  if (typeof navigator === 'undefined' || !navigator.mediaDevices) {
    log('当前环境不支持音频采集')
    return null
  }

  await audioMixer.resume()
  const ctx = audioMixer.context
  if (!ctx) {
    log('AudioContext 不可用，录制将无声')
    return null
  }

  const regionEl = region || resolveRegionElement(regionSelector)
  const destination = ctx.createMediaStreamDestination()
  const connectedNodes = [] // 已连到录制 destination 的节点
  const ownedStreams = [] // 本次录制自己创建的流
  const rawTracks = [] // 只能直接挂到输出流的音轨
  const sources = []
  let mixerTapped = false

  const tapMixerMaster = (reason) => {
    if (mixerTapped || !audioMixer.masterGain) { return }
    try {
      audioMixer.masterGain.connect(destination)
      connectedNodes.push(audioMixer.masterGain)
      mixerTapped = true
      sources.push(`mixer-master(${reason})`)
    } catch (e) {
      console.warn('[RegionStream] 接入混音器主输出失败:', e)
    }
  }

  // ─── 1) 麦克风 ───
  if (microphone) {
    const existing = audioMixer.sourceNodes.get('microphone')
    if (existing) {
      // 复用已经打开的麦克风，避免二次占用设备
      try {
        existing.connect(destination)
        connectedNodes.push(existing)
        sources.push('microphone(reuse)')
      } catch (e) {
        console.warn('[RegionStream] 复用麦克风失败:', e)
      }
    } else {
      try {
        const audioConstraints = micDeviceId
          ? {
            deviceId: { exact: micDeviceId },
            echoCancellation: true,
            noiseSuppression: true,
            autoGainControl: true
          }
          : { echoCancellation: true, noiseSuppression: true, autoGainControl: true }

        const micStream = await navigator.mediaDevices.getUserMedia({
          audio: audioConstraints,
          video: false
        })
        ownedStreams.push(micStream)
        const node = ctx.createMediaStreamSource(micStream)
        node.connect(destination)
        connectedNodes.push(node)
        sources.push('microphone')
      } catch (e) {
        console.warn('[RegionStream] 麦克风采集失败:', e)
      }
    }
  }

  // ─── 2) 区域内视频的声音 ───
  if (videoAudio && regionEl) {
    const seenStreamIds = new Set()

    regionEl.querySelectorAll('video').forEach((el) => {
      if (el.hasAttribute(IGNORE_ATTR)) { return }

      const mediaStream = el.srcObject instanceof MediaStream ? el.srcObject : null
      try {
        if (mediaStream) {
          // 摄像头 / 远程流：直接取音频轨
          if (!mediaStream.getAudioTracks().length) { return }
          if (seenStreamIds.has(mediaStream.id)) { return }
          seenStreamIds.add(mediaStream.id)
          const node = ctx.createMediaStreamSource(mediaStream)
          node.connect(destination)
          connectedNodes.push(node)
          sources.push('video-stream')
          return
        }

        if (el.muted || el.volume <= 0) { return }

        if (mixedAudio) {
          // 混合音频已覆盖本地视频文件（它们由 audioMixer 统一接管），此处避免重复计权
          return
        }

        // 本地视频文件：走 Web Audio 取声
        const node = ctx.createMediaElementSource(el)
        node.connect(destination)
        connectedNodes.push(node)
        sources.push('video-element')
      } catch (e) {
        // 元素的音频已被混音器接管（createMediaElementSource 只能调用一次）
        tapMixerMaster('video-fallback')
      }
    })
  }

  // ─── 3) 混合音频（混音器总输出） ───
  if (mixedAudio) {
    tapMixerMaster('mixed')
  }

  const mixedTracks = destination.stream.getAudioTracks()
  const stream = new MediaStream([...mixedTracks, ...rawTracks])
  if (stream.getAudioTracks().length === 0) {
    log('没有采集到任何音频轨，录制将无声')
    connectedNodes.forEach((node) => {
      try {
        node.disconnect(destination)
      } catch (e) {
        /* ignore */
      }
    })
    ownedStreams.forEach((s) => s.getTracks().forEach((t) => t.stop()))
    return null
  }

  log('区域音频已就绪:', sources)

  const dispose = () => {
    // 只断开与录制 destination 的连接，不影响正常播放链路
    connectedNodes.forEach((node) => {
      try {
        node.disconnect(destination)
      } catch (e) {
        /* ignore */
      }
    })
    ownedStreams.forEach((s) => {
      s.getTracks().forEach((t) => {
        try {
          t.stop()
        } catch (e) {
          /* ignore */
        }
      })
    })
    rawTracks.forEach((t) => {
      try {
        t.stop()
      } catch (e) {
        /* ignore */
      }
    })
    try {
      destination.disconnect()
    } catch (e) {
      /* ignore */
    }
  }

  return {
    stream,
    tracks: stream.getAudioTracks(),
    sources,
    dispose
  }
}
