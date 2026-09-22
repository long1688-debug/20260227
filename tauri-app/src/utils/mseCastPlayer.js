/**
 * MSE 投屏播放器
 *
 * 通过 WebSocket 拉取手机端 MediaRecorder 推送的视频分片，
 * 用 Media Source Extensions (MSE) + SourceBuffer 拼接播放。
 */

export function createMseCastPlayer(videoEl, wsUrl) {
  let ws = null
  let mediaSource = null
  let sourceBuffer = null
  let codec = ''
  let codecCandidates = []
  let currentCodecIndex = -1
  let queue = []
  let stopped = false
  let firstChunkReceived = false
  let setupInProgress = false
  let fallbackPending = false
  let isFallingBack = false
  let displayMode = 'unknown'
  let jpegImgEl = null
  let jpegBlobUrl = null
  const listeners = { error: [], waiting: [], ready: [], ended: [], stats: [] }

  function emit(event, data) {
    (listeners[event] || []).forEach(cb => {
      try { cb(data) } catch (e) { console.error('[MSE投屏] 监听器异常:', e) }
    })
  }

  function on(event, cb) {
    if (!listeners[event]) {listeners[event] = []}
    listeners[event].push(cb)
  }

  function generateCodecCandidates(rawCodec) {
    const candidates = []
    const normalized = rawCodec.trim()
    candidates.push(normalized)

    // Strip audio codec for video-only variants
    const videoOnly = normalized
      .replace(/,opus$/, '')
      .replace(/,mp4a\.40\.2$/, '')
    if (videoOnly !== normalized) {
      candidates.push(videoOnly)
    }

    // Add quoted variants
    const quotedMatch = normalized.match(/^([^;]+);codecs=(.+)$/)
    if (quotedMatch) {
      const base = quotedMatch[1]
      const codecs = quotedMatch[2]
      candidates.push(`${base};codecs="${codecs}"`)
      if (videoOnly !== normalized) {
        const voMatch = videoOnly.match(/^([^;]+);codecs=(.+)$/)
        if (voMatch) {
          candidates.push(`${voMatch[1]};codecs="${voMatch[2]}"`)
        }
      }
    }

    // WebM fallback (no codecs specified)
    if (normalized.startsWith('video/webm')) {
      candidates.push('video/webm')
    }

    // Generic fallback (no codecs)
    if (normalized.startsWith('video/')) {
      candidates.push(normalized.split(';')[0])
    }

    // Cross-container fallback:
    // If mobile sends WebM with H.264, also try MP4 with H.264 (different container)
    // If mobile sends MP4, also try WebM variant
    const isWebM = normalized.startsWith('video/webm')
    const isMP4 = normalized.startsWith('video/mp4')
    const hasH264 = normalized.includes('h264') || normalized.includes('avc1')
    const hasVP8 = normalized.includes('vp8')
    const hasVP9 = normalized.includes('vp9')
    const hasOpus = normalized.includes('opus')
    const hasMP4A = normalized.includes('mp4a')

    if (isWebM && hasH264) {
      candidates.push('video/mp4;codecs=avc1' + (hasMP4A || hasOpus ? ',mp4a.40.2' : ''))
      candidates.push('video/mp4;codecs=avc1')
    }
    if (isMP4 && hasH264) {
      candidates.push('video/webm;codecs=h264' + (hasOpus || hasMP4A ? ',opus' : ''))
      candidates.push('video/webm;codecs=h264')
    }
    if (isWebM && hasVP8) {
      candidates.push('video/mp4;codecs=vp8')
    }
    if (isWebM && hasVP9) {
      candidates.push('video/mp4;codecs=vp9')
    }

    // CRITICAL: Always append VP8/VP9 WebM fallbacks
    // The desktop WebView2 MSE only supports VP8/VP9 in WebM
    // If the mobile sends H.264 or MP4, these fallbacks give us a chance
    candidates.push('video/webm;codecs=vp8,opus')
    candidates.push('video/webm;codecs=vp9,opus')
    candidates.push('video/webm;codecs=vp8')
    candidates.push('video/webm;codecs=vp9')

    return [...new Set(candidates)]
  }

  function tryNextCodec() {
    currentCodecIndex++
    if (currentCodecIndex >= codecCandidates.length) {
      setupInProgress = false
      emit('error', new Error('所有 codec 均不支持: ' + codecCandidates.join(', ')))
      return false
    }
    codec = codecCandidates[currentCodecIndex]
    console.log('[MSE投屏] 尝试 codec:', codec, `(${currentCodecIndex + 1}/${codecCandidates.length})`)
    return true
  }

  function tryPlayVideo() {
    if (!videoEl) {return}
    try {
      const p = videoEl.play()
      if (p && p.catch) {
        p.catch(err => {
          console.warn('[MSE投屏] 自动播放被阻止:', err.message)
        })
      }
    } catch (e) {
      console.warn('[MSE投屏] play() 异常:', e.message)
    }
  }

  function setupJpegMode() {
    displayMode = 'jpeg'
    console.log('[MSE投屏] 切换到 JPEG 帧模式')

    const parent = videoEl.parentElement
    if (parent) {
      const parentPos = getComputedStyle(parent).position
      if (parentPos === 'static') {
        parent.style.position = 'relative'
      }

      jpegImgEl = document.createElement('img')
      jpegImgEl.style.cssText = 'position:absolute;top:0;left:0;width:100%;height:100%;object-fit:contain;z-index:2;background:#000;pointer-events:none;'
      jpegImgEl.alt = '投屏画面'
      jpegImgEl.draggable = false

      videoEl.style.display = 'none'

      if (videoEl.nextSibling) {
        parent.insertBefore(jpegImgEl, videoEl.nextSibling)
      } else {
        parent.appendChild(jpegImgEl)
      }
    }

    emit('ready', { mode: 'jpeg' })
  }

  function handleJpegFrame(data) {
    if (!jpegImgEl) {return}

    if (jpegBlobUrl) {
      URL.revokeObjectURL(jpegBlobUrl)
    }

    const blob = new Blob([data], { type: 'image/jpeg' })
    jpegBlobUrl = URL.createObjectURL(blob)
    jpegImgEl.src = jpegBlobUrl

    if (!firstChunkReceived) {
      firstChunkReceived = true
      console.log('[MSE投屏] JPEG 首帧渲染成功')
      tryPlayVideo()
    }

    emit('stats', { queued: 0, mode: 'jpeg', frameSize: data.byteLength })
  }

  function createSourceBufferWithCodec() {
    sourceBuffer = mediaSource.addSourceBuffer(codec)
    // segments 模式更符合实时 WebM 流的时间戳处理
    sourceBuffer.mode = 'segments'

    sourceBuffer.addEventListener('updateend', () => {
      pumpQueue()
      try {
        if (sourceBuffer.buffered.length > 0 &&
            videoEl.currentTime > 5 &&
            sourceBuffer.buffered.start(0) < videoEl.currentTime - 5) {
          sourceBuffer.remove(0, Math.max(0, videoEl.currentTime - 3))
        }
      } catch (e) { /* ignore */ }

      if (!firstChunkReceived && !isFallingBack) {
        firstChunkReceived = true
        tryPlayVideo()
        emit('ready', { codec })
      }
    })

    sourceBuffer.addEventListener('error', (e) => {
      const err = e.target?.error
      const sb = e.target
      const state = sb ? {
        updating: sb.updating,
        buffered: sb.buffered?.length + ' ranges',
        mode: sb.mode,
        timestampOffset: sb.timestampOffset
      } : null
      console.warn('[MSE投屏] SourceBuffer 错误 code:', err?.code, 'msg:', err?.message, 'codec:', codec, 'state:', JSON.stringify(state))
      console.warn('[MSE投屏] 事件对象:', e.type, 'target error:', err)
      console.warn('[MSE投屏] MediaSource readyState:', mediaSource?.readyState)
      // 提供下载诊断数据的提示
      console.warn('[MSE投屏] 💡 在控制台执行 __mseCastDownloadDebug() 可下载录制数据用 ffprobe 分析')
      scheduleFallback()
    })
  }

  function dumpHex(buf, maxLen = 16) {
    const u8 = new Uint8Array(buf)
    let hex = ''
    const len = Math.min(u8.length, maxLen)
    for (let i = 0; i < len; i++) {
      hex += u8[i].toString(16).padStart(2, '0') + ' '
    }
    return hex.trim()
  }

  function isWebMData(buf) {
    if (!buf || buf.byteLength < 4) {return false}
    const u8 = new Uint8Array(buf)
    return u8[0] === 0x1A && u8[1] === 0x45 && u8[2] === 0xDF && u8[3] === 0xA3
  }

  function isMP4Data(buf) {
    if (!buf || buf.byteLength < 8) {return false}
    const u8 = new Uint8Array(buf)
    // ftyp box: 00 00 00 XX 66 74 79 70
    return u8[4] === 0x66 && u8[5] === 0x74 && u8[6] === 0x79 && u8[7] === 0x70
  }

  let chunkCount = 0
  let firstChunkLogged = false
  let recordedChunks = [] // 用于诊断：录制接收到的数据
  let initSegmentFound = false

  // 诊断：将录制的 chunks 下载为 WebM 文件
  function downloadRecordedData() {
    if (recordedChunks.length === 0) {
      console.warn('[MSE投屏] 无录制数据可下载')
      return
    }
    const blob = new Blob(recordedChunks, { type: 'video/webm' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `mse-debug-${Date.now()}.webm`
    document.body.appendChild(a)
    a.click()
    document.body.removeChild(a)
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    console.log('[MSE投屏] 已下载录制数据:', recordedChunks.length, '个chunk, 总大小:', blob.size, '字节')
  }

  // 暴露到 window 供手动触发
  if (typeof window !== 'undefined') {
    window.__mseCastDownloadDebug = downloadRecordedData
  }

  function processChunk(chunk) {
    // 录制数据用于诊断（最多保留 200 个 chunk）
    if (recordedChunks.length < 200) {
      recordedChunks.push(chunk)
    }

    // 首个 chunk 必须是 WebM 初始化段（EBML 头）
    if (!initSegmentFound) {
      if (isWebMData(chunk)) {
        initSegmentFound = true
        console.log('[MSE投屏] ✅ 找到 WebM 初始化段, 大小:', chunk.byteLength)
      } else {
        console.warn('[MSE投屏] ⚠️ 跳过非初始化段 chunk, 大小:', chunk.byteLength, 'hex:', dumpHex(chunk, 16))
        return false // 跳过这个 chunk
      }
    }

    if (!firstChunkLogged) {
      firstChunkLogged = true
      console.log('[MSE投屏] 首个有效数据块大小:', chunk.byteLength, '字节')
      console.log('[MSE投屏] 数据前16字节:', dumpHex(chunk, 16))
    }
    return true
  }

  function pumpQueue() {
    if (!sourceBuffer || sourceBuffer.updating) {return}
    if (queue.length === 0) {return}
    if (isFallingBack) {return}

    const chunk = queue.shift()
    chunkCount++

    // 验证数据完整性
    if (!processChunk(chunk)) {
      // 跳过了非初始化段，继续处理下一个
      setTimeout(pumpQueue, 0)
      return
    }

    try {
      sourceBuffer.appendBuffer(chunk)
      emit('stats', { queued: queue.length })
    } catch (e) {
      console.warn('[MSE投屏] appendBuffer 失败:', e.message, e.name, 'chunk大小:', chunk.byteLength)
      if (e.name === 'QuotaExceededError') {
        queue = queue.slice(-20)
      }
      if (e.name === 'InvalidStateError' || e.name === 'NotSupportedError') {
        scheduleFallback()
        return
      }
      setTimeout(pumpQueue, 0)
    }
  }

  function handleBinary(data) {
    if (displayMode === 'jpeg') {
      handleJpegFrame(data)
      return
    }

    if (isFallingBack) {
      queue.push(data)
      return
    }
    if (!sourceBuffer || !mediaSource || mediaSource.readyState !== 'open') {
      queue.push(data)
      return
    }
    if (sourceBuffer.updating) {
      queue.push(data)
      // 丢帧：队列超过 10 个时只保留最新的 2 个 chunk
      if (queue.length > 10) {
        queue = queue.slice(-2)
      }
      return
    }
    // 丢帧：队列超过 10 个时只保留最新的 2 个 chunk
    if (queue.length > 10) {
      queue = queue.slice(-2)
    }

    // 验证数据完整性
    if (!processChunk(data)) {
      return // 跳过非初始化段
    }

    try {
      sourceBuffer.appendBuffer(data)
      emit('stats', { queued: queue.length })
    } catch (e) {
      console.warn('[MSE投屏] appendBuffer 失败:', e.message, e.name)
      if (e.name === 'InvalidStateError' || e.name === 'NotSupportedError') {
        scheduleFallback()
        return
      }
      queue.push(data)
    }
  }

  function scheduleFallback() {
    if (stopped || fallbackPending) {return}
    fallbackPending = true
    isFallingBack = true

    if (firstChunkReceived) {
      firstChunkReceived = false
    }

    // Delay to let MediaSource fully transition state
    setTimeout(() => {
      fallbackPending = false
      recoverFromError()
    }, 200)
  }

  function recoverFromError() {
    if (stopped) {
      isFallingBack = false
      return
    }

    // 重置初始化段标志，新 MediaSource 需要重新接收初始化段
    initSegmentFound = false
    firstChunkLogged = false

    // Always clean up what we can
    try {
      if (sourceBuffer) {
        sourceBuffer.abort()
        sourceBuffer = null
      }
    } catch (e) { /* ignore */ }

    if (mediaSource) {
      try {
        if (mediaSource.readyState === 'open') {
          mediaSource.endOfStream()
        }
      } catch (e) { /* ignore */ }
      // Discard the old MediaSource entirely
      mediaSource = null
    }

    // Detach the old blob URL
    if (videoEl && videoEl.src && videoEl.src.startsWith('blob:')) {
      try {
        URL.revokeObjectURL(videoEl.src)
        videoEl.src = ''
      } catch (e) { /* ignore */ }
    }

    setupInProgress = false

    // Advance to next codec
    if (!tryNextCodec()) {
      isFallingBack = false
      return
    }

    // Create completely new MediaSource
    try {
      mediaSource = new MediaSource()
      videoEl.src = URL.createObjectURL(mediaSource)

      mediaSource.addEventListener('sourceopen', () => {
        if (stopped) {
          isFallingBack = false
          return
        }
        try {
          createSourceBufferWithCodec()
          pumpQueue()
        } catch (e) {
          console.warn('[MSE投屏] addSourceBuffer 失败:', e.message)
          // The new codec also failed, try next
          if (currentCodecIndex < codecCandidates.length) {
            setupInProgress = false
            // Don't set isFallingBack again, just retry with next codec
            mediaSource = null
            if (videoEl && videoEl.src && videoEl.src.startsWith('blob:')) {
              try { URL.revokeObjectURL(videoEl.src); videoEl.src = '' } catch (e) {}
            }
            setTimeout(() => {
              tryNextCodec()
              if (!codec) {return}
              mediaSource = new MediaSource()
              videoEl.src = URL.createObjectURL(mediaSource)
              mediaSource.addEventListener('sourceopen', () => {
                if (stopped) {return}
                try {
                  createSourceBufferWithCodec()
                  pumpQueue()
                } catch (e) {
                  console.warn('[MSE投屏] 重试 addSourceBuffer 也失败:', e.message)
                  emit('error', new Error('所有 codec 均创建 SourceBuffer 失败'))
                }
              })
              mediaSource.addEventListener('sourceclose', (e) => {
                if (e.target === mediaSource) {
                  isFallingBack = false
                  mediaSource = null
                  setupInProgress = false
                }
              })
            }, 100)
          }
          return
        }
        pumpQueue()
        isFallingBack = false
      })

      mediaSource.addEventListener('sourceclose', (e) => {
        if (e.target === mediaSource) {
          console.log('[MSE投屏] MediaSource closed (recovery)')
          mediaSource = null
          sourceBuffer = null
          setupInProgress = false
        }
      })

      mediaSource.addEventListener('sourceended', () => {
        console.warn('[MSE投屏] MediaSource ended during recovery')
      })

      return true
    } catch (e) {
      console.warn('[MSE投屏] MediaSource 创建失败:', e.message)
      isFallingBack = false
      setupInProgress = false
      return false
    }
  }

  function setupMediaSource() {
    if (setupInProgress) {return false}
    if (!window.MediaSource || !window.MediaSource.isTypeSupported) {
      emit('error', new Error('浏览器不支持 MediaSource'))
      return false
    }
    if (!codecCandidates.length) {return false}
    if (mediaSource && mediaSource.readyState === 'open') {return true}

    setupInProgress = true

    currentCodecIndex = -1
    if (!tryNextCodec()) {return false}

    mediaSource = new MediaSource()
    videoEl.src = URL.createObjectURL(mediaSource)

    mediaSource.addEventListener('sourceopen', () => {
      try {
        createSourceBufferWithCodec()

        // 监听 video 元素错误 — 这可能是 MediaSource 意外关闭的根因
        const onVideoError = (e) => {
          const err = videoEl.error
          console.error('[MSE投屏] Video 元素错误 code:', err?.code, 'msg:', err?.message, 'src:', videoEl.src?.substring(0, 50))
          // 错误码: 1=ABORTED 2=NETWORK 3=DECODE 4=SRC_NOT_SUPPORTED
        }
        videoEl.addEventListener('error', onVideoError, { once: false })

        videoEl.addEventListener('loadedmetadata', () => {
          console.log('[MSE投屏] loadedmetadata')
          tryPlayVideo()
        }, { once: true })

        videoEl.addEventListener('canplay', () => {
          console.log('[MSE投屏] canplay')
          tryPlayVideo()
        }, { once: true })

        videoEl.addEventListener('playing', () => {
          console.log('[MSE投屏] 视频开始播放')
        }, { once: true })

        pumpQueue()
      } catch (e) {
        console.warn('[MSE投屏] addSourceBuffer 失败:', e.message)
        recoverFromError()
      }
    })

    mediaSource.addEventListener('sourceclose', (e) => {
      if (e.target === mediaSource) {
        console.log('[MSE投屏] MediaSource closed')
        mediaSource = null
        sourceBuffer = null
        setupInProgress = false
      }
    })

    mediaSource.addEventListener('sourceended', (e) => {
      console.warn('[MSE投屏] MediaSource ended')
      if (!stopped && !isFallingBack && !firstChunkReceived && e.target === mediaSource) {
        setupInProgress = false
        recoverFromError()
      }
    })

    return true
  }

  function connectWs() {
    return new Promise((resolve, reject) => {
      try {
        ws = new WebSocket(wsUrl)
      } catch (e) {
        reject(new Error('WebSocket 创建失败: ' + e.message))
        return
      }
      ws.binaryType = 'arraybuffer'

      // 诊断：检查桌面端 MSE codec 支持情况
      console.log('[MSE投屏] 桌面端 MSE codec 支持检测:')
      const testCodecs = [
        'video/webm;codecs=vp8',
        'video/webm;codecs=vp8,opus',
        'video/webm;codecs=vp9',
        'video/webm;codecs=vp9,opus',
        'video/webm;codecs=h264',
        'video/webm;codecs=h264,opus',
        'video/mp4;codecs=avc1',
        'video/mp4;codecs=avc1,mp4a.40.2',
        'video/webm',
        'video/mp4'
      ]
      testCodecs.forEach(c => {
        try {
          console.log('[MSE投屏]   ', c, '→', MediaSource.isTypeSupported(c) ? '✅' : '❌')
        } catch (e) {
          console.log('[MSE投屏]   ', c, '→ ❌ (异常)')
        }
      })

      const timer = setTimeout(() => {
        if (ws.readyState !== 1) {
          reject(new Error('WebSocket 连接超时（10秒）'))
        }
      }, 10000)

      ws.onopen = () => {
        clearTimeout(timer)
        console.log('[MSE投屏] WebSocket 已连接:', wsUrl)
        resolve()
      }

      ws.onmessage = (ev) => {
        if (typeof ev.data === 'string') {
          try {
            const msg = JSON.parse(ev.data)
            if (msg.type === 'init') {
              if (msg.mode === 'jpeg') {
                console.log('[MSE投屏] 收到 init (JPEG 模式):', msg.width + 'x' + msg.height, '@' + msg.fps + 'fps')
                setupJpegMode()
              } else {
                const rawCodec = msg.codec || 'video/webm;codecs=vp8'
                console.log('[MSE投屏] 收到 init, codec:', rawCodec)
                codecCandidates = generateCodecCandidates(rawCodec)
                console.log('[MSE投屏] 生成 codec 候选:', codecCandidates)
                codecCandidates = codecCandidates.filter(c => {
                  try { return window.MediaSource.isTypeSupported(c) } catch (e) { return false }
                })
                console.log('[MSE投屏] 过滤后可用 codec 候选:', codecCandidates)
                if (codecCandidates.length === 0) {
                  emit('error', new Error('桌面端 MSE 不支持手机端编码: ' + rawCodec + '。请检查编码兼容性。'))
                  return
                }
                setupMediaSource()
              }
            } else if (msg.type === 'waiting') {
              emit('waiting', { message: '等待手机端推流...' })
            } else if (msg.type === 'ended') {
              emit('ended', { message: '手机端已断开' })
            }
          } catch (e) { /* ignore parse errors */ }
        } else if (ev.data instanceof ArrayBuffer) {
          handleBinary(ev.data)
        } else if (ev.data instanceof Blob) {
          ev.data.arrayBuffer().then(handleBinary).catch(() => {})
        }
      }

      ws.onerror = (ev) => {
        clearTimeout(timer)
        console.error('[MSE投屏] WebSocket 错误:', ev)
        if (ws.readyState !== 1) {
          reject(new Error('WebSocket 连接失败'))
        } else {
          emit('error', new Error('WebSocket 错误'))
        }
      }

      ws.onclose = (ev) => {
        clearTimeout(timer)
        console.log('[MSE投屏] WebSocket 关闭:', ev.code, ev.reason)
        if (!stopped) {
          emit('ended', { message: '连接已关闭 (code=' + ev.code + ')' })
        }
      }
    })
  }

  async function start() {
    stopped = false
    firstChunkReceived = false
    isFallingBack = false
    fallbackPending = false
    firstChunkLogged = false
    chunkCount = 0
    initSegmentFound = false
    recordedChunks = []
    displayMode = 'unknown'
    jpegImgEl = null
    jpegBlobUrl = null
    if (videoEl) {
      videoEl.style.display = ''
    }
    if (typeof WebSocket === 'undefined') {
      throw new Error('浏览器不支持 WebSocket')
    }
    await connectWs()
  }

  function stop() {
    stopped = true
    fallbackPending = false
    isFallingBack = false

    if (jpegBlobUrl) {
      URL.revokeObjectURL(jpegBlobUrl)
      jpegBlobUrl = null
    }
    if (jpegImgEl && jpegImgEl.parentNode) {
      jpegImgEl.parentNode.removeChild(jpegImgEl)
      jpegImgEl = null
    }
    if (videoEl) {
      videoEl.style.display = ''
    }

    if (ws) {
      try { ws.close(1000, 'normal') } catch (e) {}
      ws = null
    }
    if (sourceBuffer) {
      try {
        sourceBuffer.abort()
      } catch (e) {}
      sourceBuffer = null
    }
    if (mediaSource) {
      try {
        if (mediaSource.readyState === 'open') {
          mediaSource.endOfStream()
        }
      } catch (e) {}
      mediaSource = null
    }
    if (videoEl && videoEl.src && videoEl.src.startsWith('blob:')) {
      try {
        URL.revokeObjectURL(videoEl.src)
        videoEl.src = ''
      } catch (e) {}
    }
    setupInProgress = false
    queue = []
    codecCandidates = []
    currentCodecIndex = -1
  }

  return { start, stop, on }
}

export default createMseCastPlayer