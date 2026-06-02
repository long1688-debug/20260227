import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export class MediaLibPlayer {
  constructor(videoElement) {
    this.videoElement = videoElement
    this.sessionId = null
    this.isPlaying = false
    this.callbacks = {}
    this.unlisten = null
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
    // MediaLib 应该支持 H.264 和 H.265
    return ['h264', 'h265', 'hevc'].includes(codec.toLowerCase())
  }

  async play(rtspUrl, options = {}) {
    const { enableHardwareAccel = true, onPlaying, onError, onFrame } = options

    // 生成唯一的会话ID
    this.sessionId = `medialib_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`

    try {
      // 启动播放
      await invoke('medialib_start_playback', {
        sessionId: this.sessionId,
        url: rtspUrl,
        enableHwAccel: enableHardwareAccel
      })

      this.isPlaying = true

      // 设置帧监听
      this.unlisten = await listen('medialib-frame', (event) => {
        if (onFrame) {
          onFrame(event.payload)
        }
      })

      // 播放开始回调
      if (onPlaying) {
        onPlaying()
      }

      console.log('[MediaLibPlayer] 开始播放:', rtspUrl)
      return this.sessionId
    } catch (error) {
      console.error('[MediaLibPlayer] 播放失败:', error)
      if (onError) {
        onError(error)
      }
      throw error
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

      if (this.unlisten) {
        this.unlisten()
        this.unlisten = null
      }

      this.isPlaying = false
      this.sessionId = null
      console.log('[MediaLibPlayer] 停止播放')
    } catch (error) {
      console.error('[MediaLibPlayer] 停止播放失败:', error)
      throw error
    }
  }

  async pause() {
    // 暂不实现暂停
    console.log('[MediaLibPlayer] pause not implemented')
  }

  async resume() {
    // 暂不实现恢复
    console.log('[MediaLibPlayer] resume not implemented')
  }

  async destroy() {
    await this.stop()
  }

  on(event, callback) {
    this.callbacks[event] = callback
  }

  async getSessionInfo() {
    if (!this.sessionId) {
      return null
    }
    return invoke('medialib_get_session_info', { sessionId: this.sessionId })
  }
}

// 单例实例
let medialibPlayerInstance = null

export function getMediaLibPlayer(videoElement) {
  if (!medialibPlayerInstance) {
    medialibPlayerInstance = new MediaLibPlayer(videoElement)
  }
  return medialibPlayerInstance
}

// 检查 MediaLib 是否可用
export async function isMediaLibAvailable() {
  try {
    const isTauriEnv = typeof window !== 'undefined' && window.__TAURI__ !== undefined
    if (!isTauriEnv) {
      return false
    }

    await invoke('medialib_initialize')
    return true
  } catch (error) {
    console.warn('[MediaLibPlayer] MediaLib 不可用:', error.message)
    return false
  }
}
