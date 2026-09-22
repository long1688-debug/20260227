/**
 * 视频合成导出模块
 *
 * 功能：
 * - 从 Canvas/MediaStream 录制视频
 * - 支持 WebM (VP8/VP9) 和 MP4 (H.264) 格式
 * - 支持音频混合（可选）
 * - 进度回调
 * - 帧精确控制
 *
 * 使用方式：
 * 1. 创建录制器：const recorder = createVideoComposer(canvas, options)
 * 2. 开始录制：recorder.start()
 * 3. 停止录制：await recorder.stop() → 返回 Blob
 * 4. 保存文件：saveVideoBlob(blob, filename)
 */

import { save } from '@tauri-apps/plugin-dialog'

// ==================== 格式检测 ====================

/**
 * 检测浏览器支持的视频编码格式
 * @returns {Object} 支持的编码格式
 */
export function detectSupportedCodecs() {
  const codecs = {
    vp8: false,
    vp9: false,
    h264: false,
    h265: false,
    av1: false,
  }

  if (typeof MediaRecorder === 'undefined') {
    return codecs
  }

  // 检测各编码格式
  const testMimeTypes = {
    vp8: 'video/webm;codecs=vp8',
    vp9: 'video/webm;codecs=vp9',
    h264: 'video/mp4;codecs=avc1.42E01E',
    h265: 'video/mp4;codecs=hvc1.1.6.L93.B0',
    av1: 'video/webm;codecs=av01.0.01M.08',
  }

  for (const [key, mimeType] of Object.entries(testMimeTypes)) {
    try {
      if (MediaRecorder.isTypeSupported(mimeType)) {
        codecs[key] = true
      }
    } catch {
      // 忽略
    }
  }

  return codecs
}

/**
 * 获取最佳录制格式
 * @param {string} [preferredFormat] - 偏好格式 'webm' | 'mp4'
 * @returns {{ mimeType: string, extension: string, codecName: string }}
 */
export function getBestRecordingFormat(preferredFormat = 'webm') {
  const codecs = detectSupportedCodecs()

  if (preferredFormat === 'mp4' && codecs.h264) {
    return {
      mimeType: 'video/mp4;codecs=avc1.42E01E',
      extension: 'mp4',
      codecName: 'H.264',
    }
  }

  // 优先 VP9（更好压缩），回退 VP8
  if (codecs.vp9) {
    return {
      mimeType: 'video/webm;codecs=vp9',
      extension: 'webm',
      codecName: 'VP9',
    }
  }

  if (codecs.vp8) {
    return {
      mimeType: 'video/webm;codecs=vp8',
      extension: 'webm',
      codecName: 'VP8',
    }
  }

  // 最后回退：不指定编码
  return {
    mimeType: 'video/webm',
    extension: 'webm',
    codecName: 'Auto',
  }
}

// ==================== 视频录制器 ====================

/**
 * 创建视频录制器
 * @param {HTMLCanvasElement|MediaStream} source - 画布元素或媒体流
 * @param {Object} options - 配置选项
 * @param {number} [options.fps=30] - 帧率
 * @param {number} [options.videoBitsPerSecond=5000000] - 视频码率 (5Mbps)
 * @param {string} [options.format='webm'] - 输出格式 'webm' | 'mp4'
 * @param {MediaStream} [options.audioStream] - 音频流（可选，用于混合音频）
 * @param {Function} [options.onProgress] - 进度回调 ({ duration, size, frameCount })
 * @param {Function} [options.onError] - 错误回调
 * @param {Function} [options.onChunk] - 分片回调 (Blob)，用于「边录边落盘」，避免长视频撑爆内存
 * @param {boolean} [options.retainChunks=true] - 是否在内存中保留全部分片（配合 onChunk 时可置 false）
 * @param {number} [options.maxDuration=0] - 最大录制时长（秒），0=无限
 * @returns {Object} 录制器实例
 */
export function createVideoComposer(source, options = {}) {
  const {
    fps = 30,
    videoBitsPerSecond = 5000000,
    format = 'webm',
    audioStream = null,
    onProgress = null,
    onError = null,
    onChunk = null,
    retainChunks = true,
    maxDuration = 0,
  } = options

  // 获取媒体流
  let mediaStream
  if (source instanceof HTMLCanvasElement) {
    mediaStream = source.captureStream(fps)
  } else if (source instanceof MediaStream) {
    mediaStream = source
  } else {
    throw new Error('source 必须是 HTMLCanvasElement 或 MediaStream')
  }

  // 混合音频流（如果有）
  if (audioStream) {
    const audioTracks = audioStream.getAudioTracks()
    audioTracks.forEach(track => {
      mediaStream.addTrack(track)
    })
  }

  // 获取最佳格式
  const recordingFormat = getBestRecordingFormat(format)

  // 创建 MediaRecorder
  let recorder = null
  let chunks = []
  let streamedBytes = 0 // 未在内存保留分片时，用于统计已写入的字节数
  let isRecording = false
  let isPaused = false
  let startTime = 0
  let pausedDuration = 0
  let pauseStartTime = 0
  let frameCount = 0
  let progressTimer = null

  // 事件回调
  let onStopResolve = null
  let onStopReject = null

  /**
   * 初始化录制器
   */
  function initRecorder() {
    try {
      recorder = new MediaRecorder(mediaStream, {
        mimeType: recordingFormat.mimeType,
        videoBitsPerSecond,
      })
    } catch (e) {
      // 回退到默认格式
      console.warn('[VideoComposer] 指定格式不支持，使用默认格式:', e)
      recorder = new MediaRecorder(mediaStream, {
        videoBitsPerSecond,
      })
    }

    recorder.ondataavailable = (event) => {
      if (event.data && event.data.size > 0) {
        if (retainChunks) {
          chunks.push(event.data)
        } else {
          streamedBytes += event.data.size
        }
        // 边录边落盘：分片直接交给外部写入器，长视频不再堆积在内存里
        if (onChunk) {
          try {
            onChunk(event.data)
          } catch (e) {
            console.warn('[VideoComposer] onChunk 回调异常:', e)
          }
        }
      }
    }

    recorder.onstop = () => {
      isRecording = false
      stopProgressTimer()

      if (onStopResolve) {
        const blob = createOutputBlob()
        onStopResolve(blob)
        onStopResolve = null
        onStopReject = null
      }
    }

    recorder.onerror = (event) => {
      console.error('[VideoComposer] 录制错误:', event.error)
      if (onError) {
        onError(event.error)
      }
      if (onStopReject) {
        onStopReject(event.error)
        onStopReject = null
        onStopResolve = null
      }
    }

    recorder.onpause = () => {
      isPaused = true
      pauseStartTime = Date.now()
    }

    recorder.onresume = () => {
      if (isPaused) {
        pausedDuration += Date.now() - pauseStartTime
        isPaused = false
      }
    }
  }

  /**
   * 创建输出 Blob
   */
  function createOutputBlob() {
    if (chunks.length === 0) {
      return new Blob([], { type: recorder?.mimeType || 'video/webm' })
    }
    return new Blob(chunks, { type: recorder?.mimeType || 'video/webm' })
  }

  /**
   * 已产出的数据总大小（分片落盘模式下也能正确统计）
   */
  function getTotalSize() {
    if (!retainChunks) {return streamedBytes}
    return chunks.reduce((sum, chunk) => sum + chunk.size, 0)
  }

  /**
   * 开始录制
   * @param {number} [timeslice=100] - 数据收集间隔（毫秒）
   */
  function start(timeslice = 100) {
    if (isRecording) {
      console.warn('[VideoComposer] 已在录制中')
      return
    }

    chunks = []
    streamedBytes = 0
    frameCount = 0
    pausedDuration = 0
    startTime = Date.now()

    initRecorder()
    recorder.start(timeslice)
    isRecording = true

    // 启动进度定时器
    startProgressTimer()

    // 最大时长限制
    if (maxDuration > 0) {
      setTimeout(() => {
        if (isRecording) {
          console.log('[VideoComposer] 达到最大录制时长，自动停止')
          stop()
        }
      }, maxDuration * 1000)
    }

    console.log('[VideoComposer] 开始录制', {
      format: recordingFormat.codecName,
      fps,
      bitrate: videoBitsPerSecond,
    })
  }

  /**
   * 停止录制
   * @returns {Promise<Blob>} 录制的视频 Blob
   */
  function stop() {
    if (!isRecording || !recorder) {
      return Promise.resolve(createOutputBlob())
    }

    return new Promise((resolve, reject) => {
      onStopResolve = resolve
      onStopReject = reject

      if (recorder.state === 'recording') {
        recorder.stop()
      } else if (recorder.state === 'paused') {
        recorder.resume()
        recorder.stop()
      }
    })
  }

  /**
   * 暂停录制
   */
  function pause() {
    if (recorder && recorder.state === 'recording') {
      recorder.pause()
    }
  }

  /**
   * 恢复录制
   */
  function resume() {
    if (recorder && recorder.state === 'paused') {
      recorder.resume()
    }
  }

  /**
   * 启动进度定时器
   */
  function startProgressTimer() {
    if (progressTimer) {clearInterval(progressTimer)}
    progressTimer = setInterval(() => {
      if (!isRecording || isPaused) {return}

      const elapsed = (Date.now() - startTime - pausedDuration) / 1000
      const totalSize = getTotalSize()

      frameCount = Math.round(elapsed * fps)

      if (onProgress) {
        onProgress({
          duration: elapsed,
          size: totalSize,
          sizeMB: (totalSize / (1024 * 1024)).toFixed(2),
          frameCount,
          bitrate: totalSize * 8 / elapsed, // 实际码率
        })
      }

      // 最大时长检查
      if (maxDuration > 0 && elapsed >= maxDuration) {
        stop()
      }
    }, 500)
  }

  /**
   * 停止进度定时器
   */
  function stopProgressTimer() {
    if (progressTimer) {
      clearInterval(progressTimer)
      progressTimer = null
    }
  }

  /**
   * 获取录制状态
   */
  function getState() {
    return {
      isRecording,
      isPaused,
      duration: isRecording ? (Date.now() - startTime - pausedDuration) / 1000 : 0,
      size: getTotalSize(),
      frameCount,
      format: recordingFormat,
    }
  }

  /**
   * 释放资源
   */
  function dispose() {
    if (isRecording) {
      recorder?.stop()
    }
    stopProgressTimer()
    chunks = []
    streamedBytes = 0
    recorder = null
  }

  return {
    start,
    stop,
    pause,
    resume,
    getState,
    dispose,
    get isRecording() { return isRecording },
    get isPaused() { return isPaused },
    get format() { return recordingFormat },
  }
}

// ==================== 文件保存 ====================

/**
 * 保存视频 Blob 到文件（Tauri 环境）
 * @param {Blob} blob - 视频 Blob
 * @param {string} [filename] - 文件名
 * @returns {Promise<string|null>} 保存的文件路径，取消返回 null
 */
export async function saveVideoBlob(blob, filename = 'composed_video.webm') {
  // Tauri 环境：使用文件对话框保存
  if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeFile } = await import('@tauri-apps/plugin-fs')

      // 确定文件扩展名
      const ext = blob.type.includes('mp4') ? 'mp4' : 'webm'
      const defaultName = filename.endsWith(`.${ext}`) ? filename : `composed_video.${ext}`

      const filePath = await save({
        defaultPath: defaultName,
        filters: [
          { name: '视频文件', extensions: [ext] },
          { name: '所有文件', extensions: ['*'] },
        ],
      })

      if (filePath) {
        const arrayBuffer = await blob.arrayBuffer()
        const uint8Array = new Uint8Array(arrayBuffer)
        await writeFile(filePath, uint8Array)
        console.log('[VideoComposer] 视频已保存:', filePath)
        return filePath
      }
      return null
    } catch (e) {
      console.error('[VideoComposer] Tauri 保存失败，尝试浏览器下载:', e)
    }
  }

  // 浏览器环境：使用下载链接
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  document.body.appendChild(a)
  a.click()
  document.body.removeChild(a)
  URL.revokeObjectURL(url)

  return filename
}

/**
 * 从 Blob 获取视频 URL（用于预览）
 * @param {Blob} blob - 视频 Blob
 * @returns {string} Object URL
 */
export function getVideoPreviewUrl(blob) {
  return URL.createObjectURL(blob)
}

/**
 * 释放预览 URL
 * @param {string} url - Object URL
 */
export function releaseVideoPreviewUrl(url) {
  URL.revokeObjectURL(url)
}

// ==================== 帧截图 ====================

/**
 * 从画布截取当前帧为图片
 * @param {HTMLCanvasElement} canvas - 画布元素
 * @param {string} [format='image/png'] - 图片格式
 * @param {number} [quality=0.95] - 图片质量 (JPEG/WebP)
 * @returns {string} Data URL
 */
export function captureFrame(canvas, format = 'image/png', quality = 0.95) {
  return canvas.toDataURL(format, quality)
}

/**
 * 保存帧截图到文件
 * @param {HTMLCanvasElement} canvas - 画布元素
 * @param {string} [filename='screenshot.png'] - 文件名
 * @returns {Promise<string|null>} 保存路径
 */
export async function saveFrameCapture(canvas, filename = 'screenshot.png') {
  // Tauri 环境
  if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeFile } = await import('@tauri-apps/plugin-fs')

      const ext = filename.endsWith('.jpg') || filename.endsWith('.jpeg') ? 'jpg' : 'png'
      const mimeType = ext === 'jpg' ? 'image/jpeg' : 'image/png'

      const filePath = await save({
        defaultPath: filename,
        filters: [
          { name: '图片文件', extensions: [ext] },
          { name: '所有文件', extensions: ['*'] },
        ],
      })

      if (filePath) {
        const dataUrl = canvas.toDataURL(mimeType, 0.95)
        const base64Data = dataUrl.split(',')[1]
        const binaryString = atob(base64Data)
        const uint8Array = new Uint8Array(binaryString.length)
        for (let i = 0; i < binaryString.length; i++) {
          uint8Array[i] = binaryString.charCodeAt(i)
        }
        await writeFile(filePath, uint8Array)
        return filePath
      }
      return null
    } catch (e) {
      console.error('[VideoComposer] 截图保存失败:', e)
    }
  }

  // 浏览器回退
  const dataUrl = canvas.toDataURL('image/png')
  const a = document.createElement('a')
  a.href = dataUrl
  a.download = filename
  document.body.appendChild(a)
  a.click()
  document.body.removeChild(a)
  return filename
}
