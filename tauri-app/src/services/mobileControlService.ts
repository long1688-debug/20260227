/**
 * 移动操控服务（教师端）
 *
 * 教师端 Rust 侧启动一个 WebSocket 服务（默认 19281 端口）：
 *  - 安卓端扫描面板二维码后连接该服务，即可在手机上查看教师端桌面并反向操控
 *  - 安卓端的摄像头 / 桌面画面通过 `mobile-control://frame` 事件回传，由本面板展示
 *
 * 二维码负载格式：{"t":"mctrl","v":1,"ip":"...","port":19281,"token":"..."}
 */
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export interface MobileController {
  id: number
  name: string
  camera: boolean
  screen: boolean
  connectedAt: number
}

export interface MobileControlStatus {
  running: boolean
  port: number
  token: string
  qrPayload: string
  desktopWidth: number
  desktopHeight: number
  framesSent: number
  mediaFrames: number
  controllers: MobileController[]
}

export interface MobileFrameEvent {
  deviceId: number
  deviceName: string
  kind: 'camera' | 'screen' | 'audio'
  /** Base64 编码的 JPEG 数据（不含 data:image 前缀）；音频为 PCM16 单声道原始数据 */
  data: string
  /** 仅音频帧：采样率（Hz） */
  sampleRate?: number
  ts: number
}

export const MOBILE_CONTROL_DEFAULT_PORT = 19281

/** 启动移动操控服务 */
export async function startMobileControl(port?: number): Promise<MobileControlStatus> {
  return await invoke<MobileControlStatus>('start_mobile_control', {
    port: port ?? MOBILE_CONTROL_DEFAULT_PORT
  })
}

/** 停止移动操控服务 */
export async function stopMobileControl(): Promise<MobileControlStatus> {
  return await invoke<MobileControlStatus>('stop_mobile_control')
}

/** 查询移动操控状态 */
export async function getMobileControlStatus(): Promise<MobileControlStatus> {
  return await invoke<MobileControlStatus>('get_mobile_control_status')
}

/** 刷新访问令牌（重新生成二维码） */
export async function refreshMobileControlToken(): Promise<MobileControlStatus> {
  return await invoke<MobileControlStatus>('refresh_mobile_control_token')
}

/** 面板是否正在观看安卓回传画面（决定 Rust 侧是否转发帧，避免无谓开销） */
export async function setMobileControlWatching(watching: boolean): Promise<void> {
  await invoke('set_mobile_control_watching', { watching })
}

/** 设置桌面采集参数 */
export async function setMobileControlConfig(config: {
  fps?: number
  quality?: number
  maxWidth?: number
}): Promise<void> {
  await invoke('set_mobile_control_config', {
    fps: config.fps ?? null,
    quality: config.quality ?? null,
    maxWidth: config.maxWidth ?? null
  })
}

/** 按指定 IP 重建二维码负载 */
export function buildQrPayload(ip: string, status: MobileControlStatus): string {
  return JSON.stringify({
    t: 'mctrl',
    v: 1,
    ip,
    port: status.port,
    token: status.token
  })
}

/** 订阅安卓回传的摄像头 / 桌面帧事件 */
export async function onMobileFrame(
  callback: (frame: MobileFrameEvent) => void
): Promise<UnlistenFn> {
  return await listen<MobileFrameEvent>('mobile-control://frame', (event) => {
    callback(event.payload)
  })
}

// ============================================================================
// 全局帧桥：面板关闭时也要能拿到安卓回传画面（供全屏展示组件使用）
// ============================================================================

type FrameHandler = (frame: MobileFrameEvent) => void

const frameHandlers = new Set<FrameHandler>()
let bridgeStart: Promise<void> | null = null

function ensureFrameBridge(): Promise<void> {
  if (!bridgeStart) {
    bridgeStart = listen<MobileFrameEvent>('mobile-control://frame', (event) => {
      frameHandlers.forEach((handler) => {
        try {
          handler(event.payload)
        } catch {
          /* 单个订阅者出错不影响其它订阅者 */
        }
      })
    }).then(() => undefined)
  }
  return bridgeStart
}

/**
 * 订阅安卓回传帧（摄像头 JPEG / 桌面 JPEG / 音频 PCM）。
 * 监听器为全局共享，无论移动操控面板是否打开都能收到。
 */
export function subscribeMobileFrames(callback: FrameHandler): () => void {
  frameHandlers.add(callback)
  ensureFrameBridge()
  return () => {
    frameHandlers.delete(callback)
  }
}
