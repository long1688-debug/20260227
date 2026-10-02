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
import { frameChannel, FrameKind, readDeviceId, readDeviceIdAndRate } from '@/utils/frameChannel'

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
  /** H.264 流媒体接收端口（0 = 未启动，随移动操控服务联动启停） */
  streamPort: number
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
  /** JPEG 图片原始字节（用于 Blob 展示）；音频为 PCM16 单声道原始字节 */
  data: Uint8Array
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

/** 上行播放状态：原生显示窗口是否已开 */
export interface McUplinkStatus {
  /** 原生窗口已开 → WebView 必须退出全屏让位 */
  display_on: boolean
  audio_on: boolean
  video_frames: number
  audio_frames: number
  capability: string
}

/**
 * 查询上行（手机画面/音频）播放状态。
 *
 * 判定权在 Rust：收到手机第一帧就开原生窗口，断流 3s 就关。
 * 前端不自己推断，只跟随这个状态——单一裁决源，避免两边各判一次打架。
 */
export async function getMcUplinkStatus(): Promise<McUplinkStatus> {
  return await invoke<McUplinkStatus>('get_mc_uplink_status')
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
  return await listen('mobile-control://frame', (event) => {
    const frame = event.payload as any
    // IPC 回退路径：data 是 base64 字符串，解码为二进制统一给消费方
    if (typeof frame?.data === 'string') {
      frame.data = base64ToBytes(frame.data)
    }
    callback(frame)
  })
}

function base64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i)
  }
  return out
}

// ============================================================================
// 全局帧桥：面板关闭时也要能拿到安卓回传画面（供全屏展示组件使用）
// ============================================================================

type FrameHandler = (frame: MobileFrameEvent) => void

const frameHandlers = new Set<FrameHandler>()

function dispatchFrame(frame: MobileFrameEvent): void {
  frameHandlers.forEach((handler) => {
    try {
      handler(frame)
    } catch {
      /* 单个订阅者出错不影响其它订阅者 */
    }
  })
}

/** WS 二进制通道（优先）：旧链路 JPEG / PCM 帧 */
function ensureChannelBridge(): void {
  frameChannel.subscribe((kind, _flags, payload) => {
    switch (kind) {
      case FrameKind.JPEG_CAMERA:
      case FrameKind.JPEG_SCREEN:
        if (payload.length <= 8) {return}
        dispatchFrame({
          deviceId: readDeviceId(payload),
          deviceName: '',
          kind: kind === FrameKind.JPEG_CAMERA ? 'camera' : 'screen',
          data: payload.subarray(8),
          ts: Date.now(),
        })
        break
      case FrameKind.PCM_AUDIO:
        if (payload.length <= 12) {return}
        {
          const { deviceId, sampleRate } = readDeviceIdAndRate(payload)
          dispatchFrame({
            deviceId,
            deviceName: '',
            kind: 'audio',
            data: payload.subarray(12),
            sampleRate,
            ts: Date.now(),
          })
        }
        break
      default:
        break
    }
  })
}

/** Tauri 事件回退（WS 通道不可用时） */
let ipcBridgeStart: Promise<void> | null = null

function ensureIpcBridge(): Promise<void> {
  if (!ipcBridgeStart) {
    ipcBridgeStart = listen('mobile-control://frame', (event) => {
      if (frameChannel.connected) {return} // WS 已连通，忽略 IPC 事件
      const frame = event.payload as any
      if (typeof frame?.data === 'string') {
        frame.data = base64ToBytes(frame.data)
      }
      dispatchFrame(frame)
    }).then(() => undefined)
  }
  return ipcBridgeStart
}

/**
 * 订阅安卓回传帧（摄像头 JPEG / 桌面 JPEG / 音频 PCM）。
 * 监听器为全局共享，无论移动操控面板是否打开都能收到。
 */
export function subscribeMobileFrames(callback: FrameHandler): () => void {
  frameHandlers.add(callback)
  ensureChannelBridge()
  void ensureIpcBridge()
  return () => {
    frameHandlers.delete(callback)
  }
}
