import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export class MediaLibPlayer {
  constructor(videoElement) {
    this.videoElement = videoElement
    this.sessionId = null
    this.isPlaying = false
    this.callbacks = {}
    this.unlisten = null
    this.canvas = null
    this.ctx = null
  }

  async initialize() {
    try {
      await invoke('medialib_initialize')
      console.log('[MediaLibPlayer] 初始化成功')
      return true
    } catch (error) {
      console.error('[MediaLibPlayer] 初始化失败:', error)
      return false
    }
  }

  async supportsCodec(codec) {
    return ['h264', 'h265', 'hevc'].includes(codec.toLowerCase())
  }

  async play(rtspUrl, options = {}) {
    const { enableHardwareAccel = true, username, password } = options

    this.sessionId = `medialib_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`

    try {
      // 🎯 如果有认证信息，添加到 RTSP URL
      let finalUrl = rtspUrl
      if (username && password) {
        const hasAuth = rtspUrl.includes('@')
        if (!hasAuth) {
          const pos = rtspUrl.indexOf('://')
          if (pos !== -1) {
            finalUrl = `${rtspUrl.substring(0, pos + 3)}${encodeURIComponent(username)}:${encodeURIComponent(password)}@${rtspUrl.substring(pos + 3)}`
            console.log('[MediaLibPlayer] 添加认证信息到 URL')
          }
        } else {
          console.log('[MediaLibPlayer] URL 已包含认证信息，跳过添加')
        }
      }

      await invoke('medialib_start_playback', {
        sessionId: this.sessionId,
        url: finalUrl,
        enableHwAccel: enableHardwareAccel,
      })

      this.isPlaying = true

      // 立即触发 play 回调（因为 Rust 后端不发送实际 play 事件）
      if (this.callbacks['play']) {
        this.callbacks['play']()
      }

      console.log('[MediaLibPlayer] 开始播放:', finalUrl)
      return this.sessionId
    } catch (error) {
      console.error('[MediaLibPlayer] 播放失败:', error)
      if (this.callbacks['error']) {
        this.callbacks['error'](error)
      }
      throw error
    }
  }

  async on(event, callback) {
    this.callbacks[event] = callback

    // 监听 Tauri 后端发出的视频帧事件
    if (event === 'frame' && !this.unlisten) {
      this.unlisten = await listen('medialib-frame', (event) => {
        const frameData = event.payload
        this._renderFrame(frameData)
        if (callback) callback(frameData)
      })
    }
  }



  _renderFrame(frameData) {
    if (!this.videoElement || !frameData) return

    try {
      // 检查是否有实际的视频数据
      if (!frameData.data || frameData.data.length === 0) {
        console.debug('[MediaLibPlayer] 空帧数据，跳过渲染')
        return
      }

      // 创建或重用 canvas
      if (!this.canvas) {
        this.canvas = document.createElement('canvas')
        this.ctx = this.canvas.getContext('2d')

        // 🎯 确保父容器有 position: relative
        const parentEl = this.videoElement.parentElement
        if (parentEl) {
          // 设置父容器为相对定位
          const parentStyle = window.getComputedStyle(parentEl)
          if (parentStyle.position === 'static') {
            parentEl.style.position = 'relative'
          }

          // 隐藏 video 元素
          this.videoElement.style.display = 'none'

          // 将 canvas 插入到 video 前面（作为第一个子元素）
          parentEl.insertBefore(this.canvas, parentEl.firstChild)
        }

        // 保存原始 video 元素引用
        this.originalVideoElement = this.videoElement

        // 🎯 设置 canvas 样式（确保覆盖整个容器）
        this.canvas.style.width = '100%'
        this.canvas.style.height = '100%'
        this.canvas.style.objectFit = 'contain'
        this.canvas.style.backgroundColor = '#000'
        this.canvas.style.position = 'absolute'
        this.canvas.style.top = '0'
        this.canvas.style.left = '0'
        this.canvas.style.zIndex = '10'
        this.canvas.style.pointerEvents = 'none'

        console.log('[MediaLibPlayer] Canvas 已创建并插入')
      }

      // 设置 canvas 尺寸
      const { width, height, stride } = frameData

      // 🎯 验证尺寸有效性
      if (!width || !height || width <= 0 || height <= 0) {
        console.warn('[MediaLibPlayer] 无效的帧尺寸:', width, 'x', height)
        return
      }

      this.canvas.width = width
      this.canvas.height = height

      // 🎯 处理帧数据 - 支持多种格式
      try {
        this._drawFrame(frameData)
      } catch (e) {
        console.warn('[MediaLibPlayer] 视频帧渲染失败:', e)
      }
    } catch (e) {
      console.error('[MediaLibPlayer] 视频帧渲染异常:', e)
    }
  }

  // 绘制视频帧（支持多种像素格式）
  _drawFrame(frameData) {
    const { width, height, stride, data, format } = frameData

    console.debug('[MediaLibPlayer._drawFrame] 帧数据:', { width, height, stride, dataLength: data?.length, format })

    if (!data || !width || !height) {
      console.warn('[MediaLibPlayer._drawFrame] 无效的帧数据')
      return
    }

    // 尝试检测格式并绘制
    const imageData = this.ctx.createImageData(width, height)
    const outputData = imageData.data

    // 🎯 方案1: 使用服务端指定的格式
    if (format === 'rgba') {
      console.debug('[MediaLibPlayer._drawFrame] 使用服务端指定的 RGBA 格式')
      const minLen = Math.min(outputData.length, data.length)
      for (let i = 0; i < minLen; i++) {
        outputData[i] = data[i]
      }
      // 确保 alpha 通道为 255（如果数据不足）
      for (let i = 3; i < outputData.length; i += 4) {
        if (i >= data.length) outputData[i] = 255
      }
      this.ctx.putImageData(imageData, 0, 0)
      return
    }

    // 🎯 方案2: 尝试作为 BGRA 格式处理（Windows DirectShow 常用格式）
    if (stride >= width * 4 && data.length >= height * stride) {
      this._drawBgraFrame(data, width, height, stride, outputData)
      this.ctx.putImageData(imageData, 0, 0)
      return
    }

    // 🎯 方案3: 尝试作为 YUV420P 格式处理（最常见的视频格式）
    if (data.length >= width * height * 1.5) {
      this._drawYuv420pFrame(data, width, height, outputData)
      this.ctx.putImageData(imageData, 0, 0)
      return
    }

    // 🎯 方案4: 尝试作为灰度格式处理
    if (stride >= width && data.length >= height * stride) {
      this._drawGrayscaleFrame(data, width, height, stride, outputData)
      this.ctx.putImageData(imageData, 0, 0)
      return
    }

    // 🎯 方案5: 默认尝试直接绘制（RGBA）
    console.warn('[MediaLibPlayer._drawFrame] 无法识别像素格式，尝试默认绘制')
    const minLen = Math.min(outputData.length, data.length)
    for (let i = 0; i < minLen; i++) {
      outputData[i] = data[i]
    }
    // 确保 alpha 通道为 255
    for (let i = 3; i < outputData.length; i += 4) {
      outputData[i] = 255
    }
    this.ctx.putImageData(imageData, 0, 0)
  }

  // BGRA 格式转 RGBA 并绘制
  _drawBgraFrame(data, width, height, stride, outputData) {
    console.debug('[MediaLibPlayer._drawBgraFrame] 使用 BGRA 格式')
    const bytesPerPixel = 4

    for (let y = 0; y < height; y++) {
      const srcOffset = y * stride
      const dstOffset = y * width * bytesPerPixel

      for (let x = 0; x < width; x++) {
        const pixelOffset = x * bytesPerPixel
        const srcIdx = srcOffset + pixelOffset

        if (srcIdx + 3 < data.length) {
          // BGRA -> RGBA
          outputData[dstOffset + pixelOffset] = data[srcIdx + 2]     // R
          outputData[dstOffset + pixelOffset + 1] = data[srcIdx + 1] // G
          outputData[dstOffset + pixelOffset + 2] = data[srcIdx]     // B
          outputData[dstOffset + pixelOffset + 3] = data[srcIdx + 3] // A
        } else {
          outputData[dstOffset + pixelOffset] = 0
          outputData[dstOffset + pixelOffset + 1] = 0
          outputData[dstOffset + pixelOffset + 2] = 0
          outputData[dstOffset + pixelOffset + 3] = 255
        }
      }
    }
  }

  // YUV420P 格式转 RGBA 并绘制
  _drawYuv420pFrame(data, width, height, outputData) {
    console.debug('[MediaLibPlayer._drawYuv420pFrame] 使用 YUV420P 格式')

    const ySize = width * height
    const uSize = Math.floor(width / 2) * Math.floor(height / 2)
    const vSize = uSize

    if (data.length < ySize + uSize + vSize) {
      console.warn('[MediaLibPlayer._drawYuv420pFrame] YUV数据不足')
      return
    }

    const yData = data.slice(0, ySize)
    const uData = data.slice(ySize, ySize + uSize)
    const vData = data.slice(ySize + uSize, ySize + uSize + vSize)

    const halfWidth = Math.floor(width / 2)
    const halfHeight = Math.floor(height / 2)

    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const yIdx = y * width + x
        const uIdx = Math.floor(y / 2) * halfWidth + Math.floor(x / 2)
        const vIdx = uIdx

        const Y = yData[yIdx] || 0
        const U = (uData[uIdx] || 0) - 128
        const V = (vData[vIdx] || 0) - 128

        // YUV转RGB公式
        const R = Math.round(Y + 1.402 * V)
        const G = Math.round(Y - 0.34414 * U - 0.71414 * V)
        const B = Math.round(Y + 1.772 * U)

        const dstIdx = (y * width + x) * 4
        outputData[dstIdx] = Math.max(0, Math.min(255, R))
        outputData[dstIdx + 1] = Math.max(0, Math.min(255, G))
        outputData[dstIdx + 2] = Math.max(0, Math.min(255, B))
        outputData[dstIdx + 3] = 255
      }
    }
  }

  // 灰度格式转 RGBA 并绘制
  _drawGrayscaleFrame(data, width, height, stride, outputData) {
    console.debug('[MediaLibPlayer._drawGrayscaleFrame] 使用灰度格式')

    for (let y = 0; y < height; y++) {
      const srcOffset = y * stride
      const dstOffset = y * width * 4

      for (let x = 0; x < width; x++) {
        const srcIdx = srcOffset + x
        const dstIdx = dstOffset + x * 4
        const gray = data[srcIdx] || 0

        outputData[dstIdx] = gray     // R
        outputData[dstIdx + 1] = gray // G
        outputData[dstIdx + 2] = gray // B
        outputData[dstIdx + 3] = 255  // A
      }
    }
  }

  async stop() {
    if (!this.sessionId) {
      return
    }

    try {
      await invoke('medialib_stop_playback', {
        sessionId: this.sessionId
      })

      this.isPlaying = false
      this.sessionId = null
      console.log('[MediaLibPlayer] 停止播放')
    } catch (error) {
      console.error('[MediaLibPlayer] 停止播放失败:', error)
      throw error
    }
  }

  async pause() {
    if (!this.sessionId) {
      console.warn('[MediaLibPlayer] 没有活跃的会话')
      return
    }

    try {
      await invoke('medialib_pause_playback', {
        sessionId: this.sessionId
      })

      this.isPlaying = false

      if (this.callbacks['pause']) {
        this.callbacks['pause']()
      }

      console.log('[MediaLibPlayer] 暂停播放')
    } catch (error) {
      console.error('[MediaLibPlayer] 暂停播放失败:', error)
      if (this.callbacks['error']) {
        this.callbacks['error'](error)
      }
      throw error
    }
  }

  async resume() {
    if (!this.sessionId) {
      console.warn('[MediaLibPlayer] 没有活跃的会话')
      return
    }

    try {
      await invoke('medialib_resume_playback', {
        sessionId: this.sessionId
      })

      this.isPlaying = true

      if (this.callbacks['resume']) {
        this.callbacks['resume']()
      }

      console.log('[MediaLibPlayer] 恢复播放')
    } catch (error) {
      console.error('[MediaLibPlayer] 恢复播放失败:', error)
      if (this.callbacks['error']) {
        this.callbacks['error'](error)
      }
      throw error
    }
  }

  async destroy() {
    await this.stop()

    // 恢复原始 video 元素
    if (this.canvas && this.canvas.parentElement && this.originalVideoElement) {
      this.canvas.parentElement.replaceChild(this.originalVideoElement, this.canvas)
    }

    // 清理资源
    this.canvas = null
    this.ctx = null
    this.originalVideoElement = null
  }

  async getSessionInfo() {
    if (!this.sessionId) {
      return null
    }
    return invoke('medialib_get_session_info', { sessionId: this.sessionId })
  }
}

let medialibPlayerInstance = null

export function getMediaLibPlayer(videoElement) {
  if (!medialibPlayerInstance) {
    medialibPlayerInstance = new MediaLibPlayer(videoElement)
  }
  return medialibPlayerInstance
}

export async function isMediaLibAvailable() {
  try {
    const isTauriEnv = typeof window !== 'undefined' && window.__TAURI__ !== undefined
    if (!isTauriEnv) {
      console.log('[MediaLibPlayer] 非 Tauri 环境，MediaLib 不可用')
      return false
    }

    // 先检查 invoke 是否可用
    if (typeof invoke !== 'function') {
      console.log('[MediaLibPlayer] invoke 不可用')
      return false
    }

    console.log('[MediaLibPlayer] 尝试初始化 MediaLib...')
    await invoke('medialib_initialize')
    console.log('[MediaLibPlayer] MediaLib 初始化成功')
    return true
  } catch (error) {
    // 安全提取错误消息
    const errMsg = error?.message || error?.toString?.() || String(error) || '未知错误'
    console.warn('[MediaLibPlayer] MediaLib 不可用:', errMsg)
    console.warn('[MediaLibPlayer] 完整错误对象:', error)
    return false
  }
}
