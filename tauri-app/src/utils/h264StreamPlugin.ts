/**
 * H.264 屏幕流 Capacitor 插件接口
 *
 * 用于在 Android 端启动/停止 H.264 屏幕流
 */

import { Capacitor } from '@capacitor/core'

export interface H264StreamPlugin {
  startStream(options: {
    serverIp?: string
    serverPort?: number
    width?: number
    height?: number
    deviceId?: string
  }): Promise<{ success: boolean; message: string }>

  stopStream(): Promise<{ success: boolean; message: string }>

  getStatus(): Promise<{ streaming: boolean; mediaProjectionReady: boolean }>
}

export interface MediaProjectionPlugin {
  requestPermission(): Promise<void>
  getProjection(): Promise<void>
}

/**
 * 请求屏幕录制权限并获取 MediaProjection 实例
 */
export async function requestMediaProjection(): Promise<void> {
  if (!Capacitor.isNativePlatform()) {
    console.warn('[H264Stream] 仅在原生平台支持屏幕录制')
    return
  }

  const { MediaProjection } = Capacitor.Plugins as any

  if (!MediaProjection) {
    throw new Error('MediaProjection 插件未注册')
  }

  // 请求权限
  await MediaProjection.requestProjection()

  // 获取 MediaProjection 实例供 H264Stream 使用
  await MediaProjection.getProjection()

  console.log('[H264Stream] MediaProjection 已就绪')
}

/**
 * 启动 H.264 屏幕流
 */
export async function startH264Stream(options: {
  serverIp?: string
  serverPort?: number
  width?: number
  height?: number
  deviceId?: string
} = {}): Promise<void> {
  if (!Capacitor.isNativePlatform()) {
    console.warn('[H264Stream] 仅在原生平台支持 H.264 流')
    return
  }

  const { H264Stream } = Capacitor.Plugins as any

  if (!H264Stream) {
    throw new Error('H264Stream 插件未注册')
  }

  const result = await H264Stream.startStream({
    serverIp: options.serverIp || '127.0.0.1',
    serverPort: options.serverPort || 19282,
    width: options.width || 1280,
    height: options.height || 720,
    deviceId: options.deviceId || 'android-device'
  })

  console.log('[H264Stream] 流已启动:', result)
}

/**
 * 停止 H.264 屏幕流
 */
export async function stopH264Stream(): Promise<void> {
  if (!Capacitor.isNativePlatform()) {
    return
  }

  const { H264Stream } = Capacitor.Plugins as any

  if (!H264Stream) {
    return
  }

  const result = await H264Stream.stopStream()
  console.log('[H264Stream] 流已停止:', result)
}

/**
 * 获取 H.264 流状态
 */
export async function getH264StreamStatus(): Promise<{ streaming: boolean; mediaProjectionReady: boolean }> {
  if (!Capacitor.isNativePlatform()) {
    return { streaming: false, mediaProjectionReady: false }
  }

  const { H264Stream } = Capacitor.Plugins as any

  if (!H264Stream) {
    return { streaming: false, mediaProjectionReady: false }
  }

  return await H264Stream.getStatus()
}
