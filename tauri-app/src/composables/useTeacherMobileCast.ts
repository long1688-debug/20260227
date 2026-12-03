import type { Ref } from 'vue'

interface MobileCastSource {
  id: string
  connectionType: 'wifi' | 'usb' | 'qrcode'
  deviceIp?: string
  adbPort?: string | number
  resolution?: string
  fps?: number
}

interface StreamMeta {
  wsFlvUrl?: string
  flvUrl?: string
  ws_flv_url?: string
  flv_url?: string
}

export function useTeacherMobileCast(
  _sourceStore?: unknown,
  _addVideoSource?: (stream: MediaStream, source: MobileCastSource) => void,
  _showScreenShareDialog?: Ref<boolean>
) {
  async function startMobileScreenCapture(source: MobileCastSource): Promise<MediaStream> {
    console.log('[TeacherWindow] 开始手机屏幕捕获:', source)

    try {
      if (source.connectionType === 'wifi') {
        return await captureMobileScreenViaWiFi(source)
      } else if (source.connectionType === 'usb') {
        return await captureMobileScreenViaUSB(source)
      } else if (source.connectionType === 'qrcode') {
        return await captureMobileScreenViaQRCode(source)
      }
      throw new Error('不支持的连接方式: ' + source.connectionType)
    } catch (error) {
      console.error('[TeacherWindow] 手机屏幕捕获失败:', error)
      throw error
    }
  }

  async function captureMobileScreenViaWiFi(source: MobileCastSource): Promise<MediaStream> {
    console.log('[TeacherWindow] 通过WiFi捕获手机屏幕:', source.deviceIp)

    try {
      const { createMobileScreenStream } = await import('@/services/webRTCService')

      const streamMeta: StreamMeta = await createMobileScreenStream(source.id, {
        connectionType: 'wifi',
        deviceIp: source.deviceIp,
        resolution: source.resolution || '1920x1080',
        framerate: source.fps || 30,
        enableAudio: true
      })

      console.log('[TeacherWindow] 手机投屏流创建成功:', streamMeta)

      const videoElement = document.createElement('video')
      videoElement.src = streamMeta.wsFlvUrl || streamMeta.flvUrl || streamMeta.ws_flv_url || streamMeta.flv_url
      videoElement.autoplay = true
      videoElement.muted = false
      videoElement.playsInline = true

      await new Promise<void>((resolve, reject) => {
        videoElement.onloadeddata = () => resolve()
        videoElement.onerror = () => reject(new Error('视频加载失败'))
        setTimeout(resolve, 3000)
      })

      if (videoElement.captureStream) {
        const mediaStream = videoElement.captureStream()
        console.log('[TeacherWindow] 成功获取WiFi屏幕流')
        return mediaStream
      } else if (videoElement.mozCaptureStream) {
        const mediaStream = videoElement.mozCaptureStream()
        console.log('[TeacherWindow] 成功获取WiFi屏幕流 (Firefox)')
        return mediaStream
      }
      throw new Error('浏览器不支持captureStream API')
    } catch (err) {
      console.error('[TeacherWindow] WiFi屏幕捕获失败:', err)
      throw new Error('WiFi投屏失败: ' + (err as Error).message)
    }
  }

  async function captureMobileScreenViaUSB(source: MobileCastSource): Promise<MediaStream> {
    console.log('[TeacherWindow] 通过USB捕获手机屏幕:', source.adbPort)

    try {
      const { createMobileScreenStream } = await import('@/services/webRTCService')

      const streamMeta: StreamMeta = await createMobileScreenStream(source.id, {
        connectionType: 'usb',
        adbPort: parseInt(String(source.adbPort)) || 5555,
        resolution: source.resolution || '1920x1080',
        framerate: source.fps || 30,
        enableAudio: false
      })

      console.log('[TeacherWindow] USB手机投屏流创建成功:', streamMeta)

      const videoElement = document.createElement('video')
      videoElement.src = streamMeta.wsFlvUrl || streamMeta.flvUrl || streamMeta.ws_flv_url || streamMeta.flv_url
      videoElement.autoplay = true
      videoElement.muted = true
      videoElement.playsInline = true

      await new Promise<void>((resolve, reject) => {
        videoElement.onloadeddata = () => resolve()
        videoElement.onerror = () => reject(new Error('视频加载失败'))
        setTimeout(resolve, 3000)
      })

      if (videoElement.captureStream) {
        const mediaStream = videoElement.captureStream()
        console.log('[TeacherWindow] 成功获取USB屏幕流')
        return mediaStream
      } else if (videoElement.mozCaptureStream) {
        const mediaStream = videoElement.mozCaptureStream()
        console.log('[TeacherWindow] 成功获取USB屏幕流 (Firefox)')
        return mediaStream
      }
      throw new Error('浏览器不支持captureStream API')
    } catch (err) {
      console.error('[TeacherWindow] USB屏幕捕获失败:', err)
      throw new Error('USB投屏失败，请确认ADB连接正常: ' + (err as Error).message)
    }
  }

  async function captureMobileScreenViaQRCode(source: MobileCastSource): Promise<MediaStream> {
    console.log('[TeacherWindow] 通过二维码捕获手机屏幕')

    try {
      const { createMobileScreenStream } = await import('@/services/webRTCService')

      const streamMeta: StreamMeta = await createMobileScreenStream(source.id, {
        connectionType: 'qrcode',
        resolution: source.resolution || '1920x1080',
        framerate: source.fps || 30,
        enableAudio: true
      })

      console.log('[TeacherWindow] 二维码手机投屏流创建成功:', streamMeta)

      const videoElement = document.createElement('video')
      videoElement.src = streamMeta.wsFlvUrl || streamMeta.flvUrl || streamMeta.ws_flv_url || streamMeta.flv_url
      videoElement.autoplay = true
      videoElement.muted = false
      videoElement.playsInline = true

      await new Promise<void>((resolve, reject) => {
        videoElement.onloadeddata = () => resolve()
        videoElement.onerror = () => reject(new Error('视频加载失败'))
        setTimeout(resolve, 5000)
      })

      if (videoElement.captureStream) {
        const mediaStream = videoElement.captureStream()
        console.log('[TeacherWindow] 成功获取二维码屏幕流')
        return mediaStream
      } else if (videoElement.mozCaptureStream) {
        const mediaStream = videoElement.mozCaptureStream()
        console.log('[TeacherWindow] 成功获取二维码屏幕流 (Firefox)')
        return mediaStream
      }
      throw new Error('浏览器不支持captureStream API')
    } catch (err) {
      console.error('[TeacherWindow] 二维码屏幕捕获失败:', err)
      throw new Error('二维码投屏失败，请确认手机已扫描并连接: ' + (err as Error).message)
    }
  }

  return {
    startMobileScreenCapture,
    captureMobileScreenViaWiFi,
    captureMobileScreenViaUSB,
    captureMobileScreenViaQRCode
  }
}
