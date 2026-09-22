<template>
  <div class="mobile-screen-panel">
    <div class="panel-header">
      <h3>📱 手机投屏（多设备）</h3>
      <el-button size="small" @click="loadDevices">🔄 刷新设备</el-button>
    </div>

    <div class="panel-content">
      <!-- 设备列表和投屏控制 -->
      <div class="devices-grid">
        <div
          v-for="device in connectedDevices"
          :key="device.serial"
          class="device-card"
          :class="{ 'active': isDeviceActive(device.serial) }"
        >
          <div class="device-header">
            <div class="device-icon">
              <span v-if="device.model?.toLowerCase().includes('iphone')">🍎</span>
              <span v-else>🤖</span>
            </div>
            <div class="device-info">
              <div class="device-name">{{ device.model || device.serial }}</div>
              <div class="device-serial">{{ device.serial }}</div>
            </div>
            <el-tag :type="device.status === 'device' ? 'success' : 'info'" size="small">
              {{ device.status === 'device' ? '已连接' : device.status }}
            </el-tag>
          </div>

          <div v-if="getDeviceSession(device.serial)" class="session-info">
            <el-alert
              :title="getSessionStatusText(device.serial)"
              :type="getSessionStatusType(device.serial)"
              :closable="false"
              :show-icon="false"
              style="padding: 8px 12px; margin-bottom: 8px;"
            />
            <div class="stream-urls">
              <div class="url-row">
                <span class="url-label">FLV:</span>
                <code class="url-code">{{ getSessionStreamUrl(device.serial) }}</code>
              </div>
            </div>
            <el-button
              type="danger"
              size="small"
              style="margin-top: 8px; width: 100%;"
              @click="stopDeviceCapture(device.serial)"
            >
              停止投屏
            </el-button>
          </div>

          <div v-else class="device-controls">
            <div class="control-group">
              <span class="control-label">投屏内容：</span>
              <el-radio-group :model-value="getDeviceCaptureType(device.serial)" @change="(val) => updateCaptureType(device.serial, val)">
                <el-radio value="screen" size="small">桌面</el-radio>
                <el-radio value="camera" size="small">摄像头</el-radio>
              </el-radio-group>
            </div>

            <div v-if="getDeviceCaptureType(device.serial) === 'camera'" class="control-group">
              <span class="control-label">摄像头：</span>
              <el-radio-group :model-value="getDeviceCameraId(device.serial)" @change="(val) => updateCameraId(device.serial, val)">
                <el-radio value="back" size="small">后置</el-radio>
                <el-radio value="front" size="small">前置</el-radio>
              </el-radio-group>
            </div>

            <div class="control-group">
              <span class="control-label">分辨率：</span>
              <el-select :model-value="getDeviceResolution(device.serial)" @change="(val) => updateResolution(device.serial, val)" size="small" style="width: 120px;">
                <el-option label="1280x720" value="1280x720" />
                <el-option label="1920x1080" value="1920x1080" />
                <el-option label="854x480" value="854x480" />
              </el-select>
            </div>

            <el-button
              type="primary"
              size="small"
              style="width: 100%; margin-top: 8px;"
              @click="startDeviceCapture(device)"
              :disabled="device.status !== 'device'"
            >
              开始投屏
            </el-button>
          </div>
        </div>
      </div>

      <!-- AirPlay镜像投屏区域 -->
      <div class="wifi-section">
        <div style="display: flex; justify-content: space-between; align-items: center;">
          <h4>🍎 AirPlay 镜像投屏</h4>
          <el-button
            type="primary"
            size="small"
            @click="toggleAirPlay"
            :loading="airPlayLoading"
          >
            {{ airPlayStatus.is_running ? '⏹ 停止服务' : '▶ 启动服务' }}
          </el-button>
        </div>

        <div v-if="airPlayStatus.is_running" class="airplay-service-info">
          <el-tag type="success" size="small">服务运行中</el-tag>
          <span style="margin-left: 8px; font-size: 12px; color: #606266;">
            当前活跃会话: {{ airPlayStatus.active_sessions }}
          </span>
        </div>

        <div class="airplay-info">
          <p>📱 <strong>苹果设备（iPhone/iPad/Mac）</strong>可直接使用系统镜像功能投屏：</p>
          <ol style="margin: 8px 0 8px 24px; padding: 0;">
            <li>确保苹果设备和教室电脑连接<strong>同一WiFi网络</strong></li>
            <li>从屏幕底部上滑打开<strong>控制中心</strong></li>
            <li>点击<strong>屏幕镜像</strong>（或 AirPlay）</li>
            <li>选择名为<strong>"实训教学系统"</strong>的设备</li>
          </ol>
          <p class="airplay-note">💡 提示：AirPlay 镜像会自动在大屏上显示您的整个屏幕内容</p>
        </div>

        <!-- AirPlay活跃会话列表 -->
        <div v-if="airPlaySessions.length > 0" class="airplay-sessions">
          <div
            v-for="session in airPlaySessions"
            :key="session.session_id"
            class="session-item"
          >
            <div class="session-info">
              <span class="session-label">🍎</span>
              <span>{{ session.device_name || session.device_ip || 'AirPlay设备' }}</span>
              <el-tag :type="session.status === 'active' ? 'success' : 'warning'" size="small">
                {{ session.status === 'active' ? '投屏中' : session.status }}
              </el-tag>
            </div>
            <div class="session-actions">
              <el-button type="text" size="small" @click="playAirPlayStream(session)">播放</el-button>
              <el-button type="danger" size="small" @click="disconnectAirPlay(session.session_id)">断开</el-button>
            </div>
          </div>
        </div>
      </div>

      <!-- WiFi投屏区域 -->
      <div class="wifi-section">
        <h4>🌐 WiFi投屏</h4>
        <div class="wifi-form">
          <el-input
            v-model="wifiDeviceIp"
            placeholder="输入手机IP地址"
            style="width: 200px; margin-right: 8px;"
          />
          <el-input-number
            v-model="wifiPort"
            :min="1024"
            :max="65535"
            style="width: 120px; margin-right: 8px;"
          />
          <el-select v-model="wifiCaptureType" style="width: 100px; margin-right: 8px;">
            <el-option label="桌面" value="screen" />
            <el-option label="摄像头" value="camera" />
          </el-select>
          <el-button type="primary" size="small" @click="startWifiCapture" :disabled="!wifiDeviceIp">
            开始接收
          </el-button>
        </div>

        <!-- WiFi设备列表 -->
        <div v-if="wifiSessions.length > 0" class="wifi-sessions">
          <div
            v-for="session in wifiSessions"
            :key="session.stream_id"
            class="session-item"
          >
            <div class="session-info">
              <span class="session-label">📱</span>
              <span>{{ session.device_ip }}</span>
              <el-tag :type="session.status === 'active' ? 'success' : 'warning'" size="small">
                {{ session.status === 'active' ? '推流中' : '等待' }}
              </el-tag>
            </div>
            <div class="session-actions">
              <el-button type="primary" size="small" @click="playWifiStream(session)">播放到画布</el-button>
              <el-button type="danger" size="small" @click="stopWifiCapture(session.stream_id)">停止</el-button>
            </div>
          </div>
        </div>
      </div>

      <!-- 所有活跃会话 -->
      <div v-if="allActiveSessions.length > 0" class="active-sessions">
        <h4>📺 活跃投屏会话 ({{ allActiveSessions.length }})</h4>
        <div class="sessions-grid">
          <div
            v-for="session in allActiveSessions"
            :key="session.stream_id"
            class="session-card"
          >
            <div class="session-header">
              <span class="session-type">
                {{ session.connection_type === 'usb' ? '🔌' : '🌐' }}
                {{ session.capture_type === 'screen' ? '桌面' : '摄像头' }}
              </span>
              <el-tag :type="getSessionStatusTypeFromSession(session)" size="small">
                {{ session.status }}
              </el-tag>
            </div>
            <div class="session-details">
              <div class="detail-item">
                <span>设备：</span>
                <span>{{ session.device_serial || session.device_ip || '未知' }}</span>
              </div>
              <div class="detail-item">
                <span>流ID：</span>
                <code>{{ session.stream_id }}</code>
              </div>
            </div>
            <div class="session-actions">
              <el-button type="primary" size="small" @click="playWifiStream(session)">播放到画布</el-button>
              <el-button size="small" @click="copyStreamUrl(session.stream_id)">复制URL</el-button>
              <el-button type="danger" size="small" @click="stopSession(session.stream_id)">停止</el-button>
            </div>
          </div>
        </div>
      </div>

      <!-- 空状态 -->
      <div v-if="connectedDevices.length === 0 && wifiSessions.length === 0" class="empty-state">
        <el-empty description="暂无连接的设备" :image-size="80" />
        <p style="color: #909399; font-size: 13px; text-align: center; margin-top: 8px;">
          使用USB连接手机或在上方输入WiFi地址进行投屏
        </p>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { useCanvasStore } from '@/stores/canvasStore'
import { useSourceStore } from '@/stores/sourceStore'
import { SOURCE_TYPES } from '@/constants/canvasSourceTypes'
import {
  listAdbDevices,
  startMobileScreenCapture,
  stopMobileScreenCapture,
  getAllMobileScreenSessions,
  generateStreamId,
  type AdbDevice,
  type MobileScreenStatus,
  type MobileScreenOptions
} from '@/services/mobileScreenService'

const canvasStore = useCanvasStore()
const sourceStore = useSourceStore()

interface AirPlayStatus {
  is_running: boolean
  active_sessions: number
}

interface AirPlaySession {
  session_id: string
  stream_id: string
  device_name: string | null
  device_ip: string | null
  status: string
  flv_url: string
  ws_flv_url: string
  webrtc_url: string
  created_at: number
}

// 设备列表
const devices = ref<AdbDevice[]>([])
const loadingDevices = ref(false)

// 只显示已连接的设备
const connectedDevices = computed(() => {
  return devices.value.filter(d => d.status === 'device')
})

// WiFi配置
const wifiDeviceIp = ref('')
const wifiPort = ref(8554)
const wifiCaptureType = ref<'screen' | 'camera'>('screen')

// AirPlay配置
const airPlayStatus = ref<AirPlayStatus>({ is_running: false, active_sessions: 0 })
const airPlaySessions = ref<AirPlaySession[]>([])
const airPlayLoading = ref(false)

// 设备配置（每个设备独立配置）
interface DeviceConfig {
  captureType: 'screen' | 'camera'
  cameraId: 'front' | 'back'
  resolution: string
}

const deviceConfigs = ref<Map<string, DeviceConfig>>(new Map())

// 活跃会话
const allSessions = ref<MobileScreenStatus[]>([])

// 定时器
let refreshTimer: number | null = null

// 获取设备配置
function getDeviceConfig(serial: string): DeviceConfig {
  return deviceConfigs.value.get(serial) || {
    captureType: 'screen',
    cameraId: 'back',
    resolution: '1280x720'
  }
}

function getDeviceCaptureType(serial: string): 'screen' | 'camera' {
  return getDeviceConfig(serial).captureType
}

function getDeviceCameraId(serial: string): 'front' | 'back' {
  return getDeviceConfig(serial).cameraId
}

function getDeviceResolution(serial: string): string {
  return getDeviceConfig(serial).resolution
}

function updateCaptureType(serial: string, value: string) {
  const config = getDeviceConfig(serial)
  deviceConfigs.value.set(serial, { ...config, captureType: value as 'screen' | 'camera' })
}

function updateCameraId(serial: string, value: string) {
  const config = getDeviceConfig(serial)
  deviceConfigs.value.set(serial, { ...config, cameraId: value as 'front' | 'back' })
}

function updateResolution(serial: string, value: string) {
  const config = getDeviceConfig(serial)
  deviceConfigs.value.set(serial, { ...config, resolution: value })
}

// 检查设备是否有活跃会话
function isDeviceActive(serial: string): boolean {
  return allSessions.value.some(
    s => s.device_serial === serial && (s.status === 'starting' || s.status === 'active')
  )
}

// 获取设备会话（只返回活跃会话）
function getDeviceSession(serial: string): MobileScreenStatus | undefined {
  return allSessions.value.find(
    s => s.device_serial === serial && (s.status === 'starting' || s.status === 'active')
  )
}

// 获取会话状态文本
function getSessionStatusText(serial: string): string {
  const session = getDeviceSession(serial)
  if (!session) return ''
  switch (session.status) {
    case 'starting': return '正在启动...'
    case 'active': return '投屏进行中'
    case 'stopped': return '已停止'
    case 'error': return '发生错误'
    default: return session.status
  }
}

function getSessionStatusType(serial: string): string {
  const session = getDeviceSession(serial)
  if (!session) return 'info'
  switch (session.status) {
    case 'active': return 'success'
    case 'error': return 'error'
    case 'starting': return 'warning'
    default: return 'info'
  }
}

function getSessionStatusTypeFromSession(session: MobileScreenStatus): string {
  switch (session.status) {
    case 'active': return 'success'
    case 'error': return 'error'
    case 'starting': return 'warning'
    default: return 'info'
  }
}

// 获取会话流URL（优先使用 ZLMediaKit 返回的真实地址）
function getSessionStreamUrl(serial: string): string {
  const session = getDeviceSession(serial)
  if (!session) return ''
  return session.ws_flv_url || session.flv_url || `http://${window.location.hostname || 'localhost'}:801/live/${session.stream_id}.live.flv`
}

// WiFi会话列表（只显示活跃会话）
const wifiSessions = computed(() => {
  return allSessions.value.filter(s =>
    s.connection_type === 'wifi' && (s.status === 'starting' || s.status === 'active')
  )
})

// 所有活跃会话
const allActiveSessions = computed(() => {
  return allSessions.value.filter(s => s.status === 'starting' || s.status === 'active')
})

// 加载设备列表
async function loadDevices() {
  loadingDevices.value = true
  try {
    devices.value = await listAdbDevices()
    console.log('[手机投屏] 设备列表:', devices.value)
  } catch (error) {
    console.error('[手机投屏] 加载设备失败:', error)
    ElMessage.error('加载设备列表失败')
  } finally {
    loadingDevices.value = false
  }
}

// 启动USB设备投屏
async function startDeviceCapture(device: AdbDevice) {
  const config = getDeviceConfig(device.serial)

  try {
    const streamId = generateStreamId('usb_screen')

    const options: MobileScreenOptions = {
      connection_type: 'usb',
      device_serial: device.serial,
      capture_type: config.captureType,
      camera_id: config.cameraId,
      resolution: config.resolution,
      framerate: 30,
      bitrate: 4000
    }

    await startMobileScreenCapture(streamId, options)
    ElMessage.success(`${device.model || device.serial} 投屏已启动`)
    await refreshSessions()
  } catch (error: any) {
    ElMessage.error(`启动投屏失败: ${error}`)
  }
}

// 停止设备投屏
async function stopDeviceCapture(serial: string) {
  const session = getDeviceSession(serial)
  if (!session) return

  try {
    await stopMobileScreenCapture(session.stream_id)
    ElMessage.success('投屏已停止')
    await refreshSessions()
  } catch (error: any) {
    ElMessage.error(`停止投屏失败: ${error}`)
  }
}

// 启动WiFi接收
async function startWifiCapture() {
  if (!wifiDeviceIp.value) {
    ElMessage.warning('请输入手机IP地址')
    return
  }

  try {
    const streamId = generateStreamId('wifi_screen')

    const options: MobileScreenOptions = {
      connection_type: 'wifi',
      device_ip: wifiDeviceIp.value,
      capture_type: wifiCaptureType.value,
      adb_port: wifiPort.value
    }

    await startMobileScreenCapture(streamId, options)
    ElMessage.success('WiFi接收已启动')
    await refreshSessions()
  } catch (error: any) {
    ElMessage.error(`启动WiFi接收失败: ${error}`)
  }
}

// 停止WiFi接收
async function stopWifiCapture(streamId: string) {
  try {
    await stopMobileScreenCapture(streamId)
    ElMessage.success('WiFi接收已停止')
    await refreshSessions()
  } catch (error: any) {
    ElMessage.error(`停止失败: ${error}`)
  }
}

// 停止指定会话
async function stopSession(streamId: string) {
  try {
    await stopMobileScreenCapture(streamId)
    await refreshSessions()
  } catch (error: any) {
    ElMessage.error(`停止失败: ${error}`)
  }
}

// 复制流URL
function copyStreamUrl(streamId: string) {
  const session = allSessions.value.find(s => s.stream_id === streamId)
  const url = session?.ws_flv_url || session?.flv_url || `http://localhost:801/live/${streamId}.live.flv`
  navigator.clipboard.writeText(url).then(() => {
    ElMessage.success('URL已复制')
  }).catch(() => {
    ElMessage.error('复制失败')
  })
}

// 刷新会话列表
async function refreshSessions() {
  try {
    allSessions.value = await getAllMobileScreenSessions()
  } catch (error) {
    console.error('[手机投屏] 刷新会话失败:', error)
  }
}

// 启动定时刷新
function startRefreshTimer() {
  stopRefreshTimer()
  refreshTimer = window.setInterval(refreshSessions, 3000)
}

function stopRefreshTimer() {
  if (refreshTimer) {
    clearInterval(refreshTimer)
    refreshTimer = null
  }
}

// AirPlay 相关函数
async function toggleAirPlay() {
  airPlayLoading.value = true
  try {
    if (airPlayStatus.value.is_running) {
      await invoke('stop_airplay_service')
      ElMessage.success('AirPlay服务已停止')
    } else {
      const result: any = await invoke('start_airplay_service')
      if (result.success) {
        ElMessage.success(result.message)
      } else {
        ElMessage.error(result.message || '启动失败')
      }
    }
    await refreshAirPlayStatus()
  } catch (error: any) {
    ElMessage.error(`操作失败: ${error}`)
  } finally {
    airPlayLoading.value = false
  }
}

async function refreshAirPlayStatus() {
  try {
    const result: any = await invoke('get_airplay_status')
    airPlayStatus.value = {
      is_running: result.is_running,
      active_sessions: result.active_sessions
    }
  } catch (error) {
    console.error('[AirPlay] 获取状态失败:', error)
  }
}

async function refreshAirPlaySessions() {
  try {
    const result: any = await invoke('get_airplay_sessions')
    airPlaySessions.value = result
  } catch (error) {
    console.error('[AirPlay] 获取会话失败:', error)
  }
}

async function disconnectAirPlay(sessionId: string) {
  try {
    await invoke('disconnect_airplay_session', { session_id: sessionId })
    ElMessage.success('已断开AirPlay连接')
    await refreshAirPlaySessions()
    await refreshAirPlayStatus()
  } catch (error: any) {
    ElMessage.error(`断开失败: ${error}`)
  }
}

async function playAirPlayStream(session: AirPlaySession) {
  try {
    const deviceName = session.device_name || session.device_ip || 'AirPlay设备'

    const existingSource = sourceStore.sources.find(
      s => s.type === SOURCE_TYPES.AIRPLAY && s.properties?.streamId === session.stream_id
    )

    if (existingSource) {
      if (existingSource.addedToPreview) {
        ElMessage.success(`${deviceName} 已在预览区域`)
      } else {
        sourceStore.setSourcePreviewStatus(existingSource.id, true)
        ElMessage.success(`${deviceName} 已添加到预览区域`)
      }
      return
    }

    const flvUrl = session.flv_url

    sourceStore.addSource({
      id: `airplay_${session.stream_id}`,
      name: deviceName,
      type: SOURCE_TYPES.AIRPLAY,
      url: flvUrl,
      status: 'online',
      addedToPreview: true,
      properties: {
        streamId: session.stream_id,
        sessionId: session.session_id,
        deviceName: deviceName,
        flvUrl: flvUrl,
        wsFlvUrl: session.ws_flv_url,
        webrtcUrl: session.webrtc_url,
        status: session.status
      }
    })

    ElMessage.success(`${deviceName} 已添加到预览区域，请拖拽到画布`)
  } catch (error: any) {
    ElMessage.error(`添加失败: ${error}`)
    console.error('[AirPlay] 播放失败:', error)
  }
}

async function playWifiStream(session: any) {
  try {
    const deviceName = session.device_name || '手机投屏'

    const existingSource = sourceStore.sources.find(
      s => s.type === SOURCE_TYPES.MOBILE_CAST && s.properties?.streamId === session.stream_id
    )

    if (existingSource) {
      if (existingSource.addedToPreview) {
        ElMessage.success(`${deviceName} 已在预览区域`)
      } else {
        sourceStore.setSourcePreviewStatus(existingSource.id, true)
        ElMessage.success(`${deviceName} 已添加到预览区域`)
      }
      return
    }

    // 优先使用 WebSocket + MSE 方案（如果后端提供了 ws_play_url）
    const wsPlayUrl = session.ws_play_url || ''
    const flvUrl = session.ws_flv_url || session.flv_url || `http://localhost:801/live/${session.stream_id}.live.flv`

    sourceStore.addSource({
      id: `mobile_${session.stream_id}`,
      name: deviceName,
      type: SOURCE_TYPES.MOBILE_CAST,
      url: wsPlayUrl || flvUrl,
      status: 'online',
      addedToPreview: true,
      properties: {
        streamId: session.stream_id,
        deviceName: deviceName,
        wsPlayUrl: wsPlayUrl,
        flvUrl: flvUrl,
        wsFlvUrl: session.ws_flv_url,
        webrtcUrl: session.webrtc_url,
        status: session.status
      }
    })

    ElMessage.success(`${deviceName} 已添加到预览区域，请拖拽到画布`)
  } catch (error: any) {
    ElMessage.error(`添加失败: ${error}`)
    console.error('[WiFi] 播放失败:', error)
  }
}

// 生命周期
onMounted(() => {
  loadDevices()
  refreshSessions()
  refreshAirPlayStatus()
  refreshAirPlaySessions()
  startRefreshTimer()
})

onUnmounted(() => {
  stopRefreshTimer()
})
</script>

<style scoped>
.mobile-screen-panel {
  background: white;
  border-radius: 8px;
  padding: 16px;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
  padding-bottom: 12px;
  border-bottom: 1px solid #e4e7ed;
}

.panel-header h3 {
  margin: 0;
  font-size: 16px;
  color: #303133;
}

.devices-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
  gap: 12px;
  margin-bottom: 20px;
}

.device-card {
  border: 1px solid #e4e7ed;
  border-radius: 8px;
  padding: 12px;
  transition: all 0.3s ease;
}

.device-card:hover {
  border-color: #409EFF;
  box-shadow: 0 2px 12px rgba(64, 158, 255, 0.15);
}

.device-card.active {
  border-color: #67C23A;
  background: #f0f9ff;
}

.device-header {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;
}

.device-icon {
  font-size: 24px;
}

.device-info {
  flex: 1;
}

.device-name {
  font-size: 14px;
  font-weight: 500;
  color: #303133;
}

.device-serial {
  font-size: 12px;
  color: #909399;
}

.control-group {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}

.control-label {
  font-size: 12px;
  color: #606266;
  min-width: 70px;
}

.session-info {
  margin-top: 8px;
}

.stream-urls {
  margin-top: 8px;
}

.url-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.url-label {
  font-size: 11px;
  color: #909399;
}

.url-code {
  flex: 1;
  font-size: 11px;
  background: #f5f7fa;
  padding: 4px 6px;
  border-radius: 4px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.wifi-section {
  margin-bottom: 20px;
  padding: 12px;
  background: #fafafa;
  border-radius: 8px;
}

.wifi-section h4 {
  margin: 0 0 12px 0;
  font-size: 14px;
  color: #303133;
}

.airplay-info {
  font-size: 13px;
  color: #606266;
  line-height: 1.6;
}

.airplay-info p {
  margin: 0 0 6px 0;
}

.airplay-info ol {
  font-size: 12px;
}

.airplay-info ol li {
  margin-bottom: 4px;
}

.airplay-note {
  background: #fffbe6;
  border-left: 3px solid #e6a23c;
  padding: 8px 12px;
  margin-top: 8px !important;
  border-radius: 0 4px 4px 0;
  font-size: 12px;
}

.airplay-service-info {
  display: flex;
  align-items: center;
  margin-bottom: 12px;
}

.airplay-sessions {
  margin-top: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.session-actions {
  display: flex;
  gap: 4px;
}

.wifi-form {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.wifi-sessions {
  margin-top: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.session-item {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 8px 12px;
  background: white;
  border-radius: 6px;
  border: 1px solid #e4e7ed;
}

.session-info {
  display: flex;
  align-items: center;
  gap: 8px;
}

.session-label {
  font-size: 16px;
}

.active-sessions {
  margin-top: 20px;
}

.active-sessions h4 {
  margin: 0 0 12px 0;
  font-size: 14px;
  color: #303133;
}

.sessions-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 12px;
}

.session-card {
  border: 1px solid #e4e7ed;
  border-radius: 8px;
  padding: 12px;
}

.session-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}

.session-type {
  font-size: 13px;
  font-weight: 500;
}

.session-details {
  margin-bottom: 12px;
}

.detail-item {
  display: flex;
  font-size: 12px;
  color: #606266;
  margin-bottom: 4px;
}

.detail-item code {
  font-size: 11px;
  background: #f5f7fa;
  padding: 2px 4px;
  border-radius: 3px;
}

.session-actions {
  display: flex;
  gap: 8px;
}

.empty-state {
  padding: 40px 0;
  text-align: center;
}
</style>
