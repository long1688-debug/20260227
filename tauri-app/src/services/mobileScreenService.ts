/**
 * 手机屏幕/摄像头投屏服务
 * 支持USB和WiFi两种连接方式
 * 支持多设备同时投屏
 */

import { invoke } from '@tauri-apps/api/core'

export interface AdbDevice {
  serial: string
  status: string
  product: string | null
  model: string | null
}

export interface MobileScreenOptions {
  connection_type: 'wifi' | 'usb'
  device_ip?: string
  device_serial?: string
  adb_port?: number
  resolution?: string   // 如 "1280x720"
  framerate?: number    // 帧率，如 30
  bitrate?: number      // 码率 kbps，如 4000
  enable_audio?: boolean
  capture_type: 'screen' | 'camera'
  camera_id?: 'front' | 'back'
  app?: string
}

/**
 * 将简化的 width/height/fps 参数转换为 Rust 端所需的 resolution/framerate/bitrate 格式
 */
function normalizeOptions(opts: MobileScreenOptions & { width?: number; height?: number; fps?: number }): MobileScreenOptions {
  const normalized: MobileScreenOptions = {
    connection_type: opts.connection_type,
    capture_type: opts.capture_type,
    device_ip: opts.device_ip,
    device_serial: opts.device_serial,
    adb_port: opts.adb_port,
    enable_audio: opts.enable_audio,
    camera_id: opts.camera_id,
    app: opts.app,
  }

  // 如果传了 width/height，转换为 resolution 字符串
  if (opts.width && opts.height) {
    normalized.resolution = `${opts.width}x${opts.height}`
  } else if (opts.resolution) {
    normalized.resolution = opts.resolution
  }

  // fps → framerate
  if (opts.fps) {
    normalized.framerate = opts.fps
  } else if (opts.framerate) {
    normalized.framerate = opts.framerate
  }

  // bitrate 直接传递
  if (opts.bitrate) {
    normalized.bitrate = opts.bitrate
  }

  return normalized
}

export interface MobileScreenStatus {
  stream_id: string
  capture_type: string
  connection_type: string
  status: 'starting' | 'active' | 'stopped' | 'error'
  device_serial?: string
  device_ip?: string
  flv_url: string
  ws_flv_url: string
  webrtc_url: string
  error_message?: string
}

export interface StreamMeta {
  id: string
  stream_type: string
  source_url: string
  flv_url: string
  webrtc_url: string
  ws_flv_url: string
  status: string
  has_audio: boolean
  has_video: boolean
  created_at: number
}

/**
 * 检查ADB是否可用
 */
export async function checkAdbAvailable(): Promise<{ available: boolean; path?: string; version?: string; error?: string }> {
  try {
    return await invoke<{ available: boolean; path?: string; version?: string; error?: string }>('check_adb_available')
  } catch (error) {
    console.error('[手机投屏] 检查ADB可用性失败:', error)
    return { available: false, error: '检查失败' }
  }
}

/**
 * 列出所有ADB设备
 */
export async function listAdbDevices(): Promise<AdbDevice[]> {
  try {
    return await invoke<AdbDevice[]>('adb_list_devices')
  } catch (error) {
    console.error('[手机投屏] 获取ADB设备列表失败:', error)
    throw error
  }
}

/**
 * 连接指定IP的ADB设备（WiFi模式）
 */
export async function connectAdbDevice(ip: string, port: number = 5555): Promise<boolean> {
  try {
    return await invoke<boolean>('adb_connect_device', { ip, port })
  } catch (error) {
    console.error('[手机投屏] ADB连接失败:', error)
    throw error
  }
}

/**
 * 断开ADB设备连接
 */
export async function disconnectAdbDevice(ip: string, port: number = 5555): Promise<boolean> {
  try {
    return await invoke<boolean>('adb_disconnect_device', { ip, port })
  } catch (error) {
    console.error('[手机投屏] ADB断开失败:', error)
    throw error
  }
}

/**
 * 启动手机屏幕/摄像头捕获
 */
export async function startMobileScreenCapture(
  streamId: string,
  options: MobileScreenOptions & { width?: number; height?: number; fps?: number }
): Promise<StreamMeta> {
  try {
    // 将 width/height/fps 转换为 Rust 端所需的 resolution/framerate/bitrate
    const normalizedOptions = normalizeOptions(options)
    console.log('[手机投屏] 启动捕获:', { streamId, options: normalizedOptions })

    const meta = await invoke<StreamMeta>('start_mobile_screen_capture', {
      stream_id: streamId,
      options: normalizedOptions
    })

    console.log('[手机投屏] 捕获已启动:', meta)
    return meta
  } catch (error) {
    console.error('[手机投屏] 启动捕获失败:', error)
    throw error
  }
}

/**
 * 停止手机屏幕捕获
 */
export async function stopMobileScreenCapture(streamId: string): Promise<boolean> {
  try {
    console.log('[手机投屏] 停止捕获:', streamId)
    return await invoke<boolean>('stop_mobile_screen_capture', { stream_id: streamId })
  } catch (error) {
    console.error('[手机投屏] 停止捕获失败:', error)
    throw error
  }
}

/**
 * 获取手机屏幕捕获状态
 */
export async function getMobileScreenStatus(streamId: string): Promise<MobileScreenStatus | null> {
  try {
    return await invoke<MobileScreenStatus | null>('get_mobile_screen_status', { stream_id: streamId })
  } catch (error) {
    console.error('[手机投屏] 获取状态失败:', error)
    throw error
  }
}

/**
 * 获取所有活跃的捕获会话
 */
export async function getAllMobileScreenSessions(): Promise<MobileScreenStatus[]> {
  try {
    return await invoke<MobileScreenStatus[]>('get_all_mobile_screen_sessions')
  } catch (error) {
    console.error('[手机投屏] 获取会话列表失败:', error)
    throw error
  }
}

/**
 * 启动WiFi模式的手机投屏接收器
 */
export async function startMobileScreenWifiReceiver(
  streamId: string,
  deviceIp: string,
  port: number = 5555
): Promise<StreamMeta> {
  try {
    console.log('[手机投屏] 启动WiFi接收器:', { streamId, deviceIp, port })
    return await invoke<StreamMeta>('start_mobile_screen_wifi_receiver', {
      stream_id: streamId,
      device_ip: deviceIp,
      port
    })
  } catch (error) {
    console.error('[手机投屏] 启动WiFi接收器失败:', error)
    throw error
  }
}

/**
 * 生成唯一的流ID
 */
export function generateStreamId(prefix: string = 'mobile'): string {
  const timestamp = Date.now()
  return `${prefix}_${timestamp}`
}

// ==================== 设备扫描 ====================

export interface ScannedDevice {
  ip: string
  name: string | null
  model: string | null
  port: number
}

/**
 * 扫描局域网中开启了 ADB 无线调试的设备
 */
export async function scanNetworkDevices(port: number = 5555, timeout: number = 3000): Promise<ScannedDevice[]> {
  try {
    return await invoke<ScannedDevice[]>('scan_network_devices', { port, timeout })
  } catch (error) {
    console.error('[手机投屏] 扫描设备失败:', error)
    throw error
  }
}

// ==================== 二维码投屏 / WebRTC 推流 ====================

export interface QrCodeCastInfo {
  type: string
  session_id: string
  stream_id: string
  webrtc_push_url: string
  server_ip: string
  server_port: number
  cast_page_url: string
  timestamp: number
}

export interface CastSession {
  session_id: string
  stream_id: string
  device_name: string | null
  status: 'waiting' | 'connected' | 'disconnected'
  /** 新方案：手机端通过 WebSocket 推流地址（MediaRecorder + WS） */
  ws_push_url?: string
  /** 新方案：教师端通过 WebSocket 拉流并用 MSE 播放 */
  ws_play_url?: string
  /** 旧字段（保留兼容，新方案不再使用） */
  webrtc_push_url: string
  flv_url: string
  ws_flv_url: string
  webrtc_play_url: string
  created_at: number
}

// 服务器基础 URL（Node.js 服务器）
const SERVER_URL = `http://${window.location.hostname || 'localhost'}:8080`

// HTTPS 服务器配置 - 手机投屏必须使用 HTTPS 才能访问摄像头/屏幕共享
const HTTPS_PORT = 8443
const HTTP_PORT = 8080

// 服务器可用状态缓存
let _serverAvailable: boolean | null = null
let _serverCheckTime = 0
const SERVER_CHECK_INTERVAL = 10000 // 10秒内不重复检查

/**
 * 检查 HTTPS 服务器是否可用（手机投屏必须用 HTTPS）
 */
async function checkHttpsServerAvailable(hostname: string): Promise<boolean> {
  try {
    const controller = new AbortController()
    const timeout = setTimeout(() => controller.abort(), 2000)
    const url = `https://${hostname}:${HTTPS_PORT}/api/health`
    const response = await fetch(url, { signal: controller.signal })
    clearTimeout(timeout)
    return response.ok
  } catch (error) {
    console.warn(`[手机投屏] HTTPS 检查失败: https://${hostname}:${HTTPS_PORT}/api/health`, error)
    return false
  }
}

/**
 * 检查后端服务器是否可用
 */
async function checkServerAvailable(): Promise<boolean> {
  const now = Date.now()
  if (_serverAvailable !== null && (now - _serverCheckTime) < SERVER_CHECK_INTERVAL) {
    return _serverAvailable
  }
  try {
    const controller = new AbortController()
    const timeout = setTimeout(() => controller.abort(), 2000)
    const response = await fetch(`${SERVER_URL}/api/health`, { signal: controller.signal })
    clearTimeout(timeout)
    _serverAvailable = response.ok
    _serverCheckTime = now
    return _serverAvailable
  } catch {
    _serverAvailable = false
    _serverCheckTime = now
    return false
  }
}

/**
 * 生成本地唯一ID
 */
function generateLocalId(prefix: string): string {
  return `${prefix}_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`
}

/**
 * 获取本机局域网 IP（不依赖服务器）
 */
function getLocalIPFallback(): string {
  return window.location.hostname || 'localhost'
}

export interface LanIpCandidate {
  ip: string
  name: string
  is_wireless: boolean
}

/**
 * 获取本机所有可用局域网 IP 候选（WLAN 优先），供手机投屏时用户选择
 */
export async function getLanIpCandidates(): Promise<LanIpCandidate[]> {
  try {
    return await invoke<LanIpCandidate[]>('get_lan_ip_candidates')
  } catch (e) {
    console.warn('[手机投屏] 获取局域网IP候选失败', e)
    return []
  }
}

/**
 * 生成二维码投屏连接信息
 * 教师端调用后获取二维码内容，前端渲染二维码供手机扫描
 * 支持离线模式：后端不可用时本地生成会话信息
 *
 * ⚠️ 重要：手机投屏必须使用 HTTPS，因为 getUserMedia/getDisplayMedia
 *    在移动端浏览器中要求安全上下文（Secure Context）才能使用。
 *    HTTP 页面中 navigator.mediaDevices 为 undefined。
 */
export async function generateCastQrcode(deviceName?: string, preferredIp?: string): Promise<QrCodeCastInfo> {
  const serverStatus = await getServerStatus()
  const serverIp = preferredIp || serverStatus.server_ip || getLocalIPFallback()
  const httpsEnabled = !!serverStatus.https_enabled
  const httpsPort = serverStatus.https_port || HTTPS_PORT

  const serverAvailable = await checkServerAvailable()
  if (serverAvailable) {
    try {
      // 调用 Node.js 服务器 API 创建投屏会话
      const response = await fetch(`${SERVER_URL}/api/cast-sessions`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ device_name: deviceName || '移动设备' })
      })

      if (!response.ok) {
        throw new Error(`服务器返回错误: ${response.status}`)
      }

      const result = await response.json()
      if (!result.success || !result.data) {
        throw new Error(result.message || '创建会话失败')
      }

      const session = result.data
      const useHttps = httpsEnabled
      const protocol = useHttps ? 'https' : 'http'
      const port = useHttps ? httpsPort : HTTP_PORT

      const qrInfo: QrCodeCastInfo = {
        type: 'mobile_cast',
        session_id: session.session_id,
        stream_id: session.stream_id,
        webrtc_push_url: session.webrtc_push_url,
        server_ip: serverIp,
        server_port: port,
        cast_page_url: `${protocol}://${serverIp}:${port}/mobile-cast?session=${session.session_id}`,
        timestamp: Date.now()
      }

      console.log(`[手机投屏] 二维码URL: ${qrInfo.cast_page_url} (HTTPS enabled: ${httpsEnabled})`)
      return qrInfo
    } catch (error) {
      console.warn('[手机投屏] 服务器创建会话失败，切换到本地模式:', error)
      // 降级到本地模式
    }
  }

  // 本地离线模式：不依赖后端，本地生成会话信息
  console.log('[手机投屏] 使用本地模式生成二维码（后端服务未启动）')
  const sessionId = generateLocalId('cast')
  const streamId = generateLocalId('live')

  const useHttps = httpsEnabled
  const protocol = useHttps ? 'https' : 'http'
  const port = useHttps ? httpsPort : HTTP_PORT

  const qrInfo: QrCodeCastInfo = {
    type: 'mobile_cast',
    session_id: sessionId,
    stream_id: streamId,
    webrtc_push_url: `webrtc://${serverIp}:${port}/${streamId}`,
    server_ip: serverIp,
    server_port: port,
    cast_page_url: `${protocol}://${serverIp}:${port}/mobile-cast`,
    timestamp: Date.now()
  }

  console.log(`[手机投屏] 本地模式二维码URL: ${qrInfo.cast_page_url} (HTTPS: ${useHttps})`)
  return qrInfo
}

/**
 * 获取服务器 IP 地址（用于手机连接）
 */
interface ServerStatus {
  server_ip?: string
  https_enabled?: boolean
  https_port?: number
}

async function getServerStatus(): Promise<ServerStatus> {
  try {
    const response = await fetch(`${SERVER_URL}/api/status`)
    if (response.ok) {
      return await response.json()
    }
  } catch (e) {
    // 忽略错误
  }
  // 后端不可用：尝试通过 Tauri 命令获取本机局域网 IP，避免降级到 127.0.0.1 导致手机不可达
  let server_ip = window.location.hostname || 'localhost'
  try {
    const localIp = await invoke<string>('get_local_ip')
    if (localIp) server_ip = localIp
  } catch (e) {
    // 忽略，使用 hostname 兜底
  }
  return { server_ip, https_enabled: false }
}

async function getServerIP(): Promise<string> {
  const status = await getServerStatus()
  return status.server_ip || window.location.hostname || 'localhost'
}

/**
 * 获取所有投屏会话
 * 后端不可用时返回空数组而不抛出异常
 */
export async function getCastSessions(): Promise<CastSession[]> {
  try {
    const serverAvailable = await checkServerAvailable()
    if (!serverAvailable) {
      return [] // 后端不可用时静默返回空数组
    }
    const response = await fetch(`${SERVER_URL}/api/cast-sessions`)
    if (!response.ok) {
      throw new Error(`服务器返回错误: ${response.status}`)
    }
    const result = await response.json()
    return result.data || []
  } catch (error) {
    // 后端不可用时静默返回空数组，不抛出异常
    return []
  }
}

/**
 * 断开投屏会话
 */
export async function disconnectCastSession(sessionId: string): Promise<boolean> {
  try {
    const serverAvailable = await checkServerAvailable()
    if (!serverAvailable) {
      console.warn('[手机投屏] 后端不可用，无法断开会话')
      return false
    }
    const response = await fetch(`${SERVER_URL}/api/cast-session/${sessionId}/disconnect`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' }
    })
    if (!response.ok) {
      throw new Error(`服务器返回错误: ${response.status}`)
    }
    const result = await response.json()
    return result.success || false
  } catch (error) {
    console.warn('[手机投屏] 断开会话失败:', error)
    return false
  }
}

/**
 * 删除投屏会话
 */
export async function removeCastSession(sessionId: string): Promise<boolean> {
  try {
    const serverAvailable = await checkServerAvailable()
    if (!serverAvailable) {
      console.warn('[手机投屏] 后端不可用，无法删除会话')
      return false
    }
    // 先断开再删除
    await disconnectCastSession(sessionId)

    // 从 Node.js 服务器删除单个会话
    const response = await fetch(`${SERVER_URL}/api/cast-session/${sessionId}`, {
      method: 'DELETE'
    })
    if (!response.ok) {
      throw new Error(`服务器返回错误: ${response.status}`)
    }
    const result = await response.json()
    return result.success || false
  } catch (error) {
    console.warn('[手机投屏] 删除会话失败:', error)
    return false
  }
}

/**
 * 清除所有等待中的会话
 */
export async function clearWaitingCastSessions(): Promise<{ success: boolean; deletedCount: number }> {
  try {
    const serverAvailable = await checkServerAvailable()
    if (!serverAvailable) {
      console.warn('[手机投屏] 后端不可用，无法清除会话')
      return { success: false, deletedCount: 0 }
    }
    const response = await fetch(`${SERVER_URL}/api/cast-sessions?status=waiting`, {
      method: 'DELETE'
    })
    if (!response.ok) {
      throw new Error(`服务器返回错误: ${response.status}`)
    }
    const result = await response.json()
    return {
      success: result.success || false,
      deletedCount: result.deleted_count || 0
    }
  } catch (error) {
    console.warn('[手机投屏] 清除等待中会话失败:', error)
    return { success: false, deletedCount: 0 }
  }
}
