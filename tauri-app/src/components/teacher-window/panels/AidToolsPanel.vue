<template>
  <div class="aid-tools-panel">
    <div class="panel-content">
      <div class="tool-icons-grid">
        <div
          class="tool-icon-item"
          :class="{ active: aidToolsStore.timer.enabled }"
          @click="aidToolsStore.toggleTimer(!aidToolsStore.timer.enabled)"
          :title="aidToolsStore.timer.enabled ? '关闭计时器' : '打开计时器'"
        >
          <span class="icon">⏱️</span>
          <span class="label">计时器</span>
          <span v-if="aidToolsStore.timer.running" class="status-dot"></span>
        </div>

        <div
          class="tool-icon-item"
          :class="{ active: aidToolsStore.countdown.enabled }"
          @click="aidToolsStore.toggleCountdown(!aidToolsStore.countdown.enabled)"
          :title="aidToolsStore.countdown.enabled ? '关闭倒计时' : '打开倒计时'"
        >
          <span class="icon">⏳</span>
          <span class="label">倒计时</span>
          <span v-if="aidToolsStore.countdown.running" class="status-dot danger"></span>
        </div>

        <div
          class="tool-icon-item"
          :class="{ active: aidToolsStore.spotlight.enabled }"
          @click="aidToolsStore.toggleSpotlight(!aidToolsStore.spotlight.enabled)"
          :title="aidToolsStore.spotlight.enabled ? '关闭聚光灯' : '打开聚光灯'"
        >
          <span class="icon">💡</span>
          <span class="label">聚光灯</span>
        </div>

        <div
          class="tool-icon-item"
          :class="{ active: aidToolsStore.logo.enabled }"
          @click="showLogoDialog = true"
          :title="aidToolsStore.logo.enabled ? '关闭台标' : '设置台标'"
        >
          <span class="icon">🏷️</span>
          <span class="label">台标</span>
        </div>
      </div>

      <!-- 思维导图 -->
      <div class="tool-section">
        <div class="section-header">
          <h4 class="section-title">🧠 思维导图</h4>
        </div>
        <div class="mindmap-controls">
          <el-button type="primary" size="small" @click="loadMindmapFile">
            📂 加载思维导图
          </el-button>
          <el-button type="info" size="small" @click="clearMindmap" :disabled="!mindmapLoaded">
            🗑️ 清除
          </el-button>
        </div>
        <div class="mindmap-preview" v-if="mindmapLoaded">
          <div class="mindmap-info">
            <span>已加载: {{ mindmapFileName }}</span>
            <span class="hint">双击预览区域可编辑，编辑后拖到视频展示区域</span>
          </div>
        </div>
        <div class="mindmap-hint" v-else>
          <p>支持格式: JSON, XMind, PNG, JPG, SVG</p>
          <p>将自动渲染或显示为图片</p>
          <p>加载后在预览区域显示，双击可编辑</p>
        </div>
      </div>

      <!-- 📱 手机/平板投屏 -->
      <div class="tool-section">
        <div class="section-header">
          <h4 class="section-title">📱 手机投屏</h4>
          <el-tag size="small" :type="castStore.connectedCount > 0 ? 'success' : 'info'">
            {{ castStore.connectedCount > 0 ? `${castStore.connectedCount}个活跃` : '空闲' }}
          </el-tag>
        </div>

        <!-- 投屏开关按钮（类似倒计时功能） -->
        <div class="cast-toggle-section">
          <div
            class="tool-icon-item"
            :class="{ active: castStore.enabled }"
            @click="toggleCastOverlay"
            :title="castStore.enabled ? '关闭投屏' : '打开投屏'"
          >
            <span class="icon">📱</span>
            <span class="label">手机投屏</span>
            <span v-if="castStore.connectedCount > 0" class="status-dot success"></span>
          </div>
        </div>

        <!-- 投屏会话列表 -->
        <div class="cast-sessions-section" v-if="castSessions.length > 0">
          <div class="sessions-header">
            <span>📡 投屏设备</span>
            <el-button type="info" size="small" @click="refreshCastSessions" text>🔄</el-button>
          </div>
          <div
            v-for="session in castSessions"
            :key="session.session_id"
            class="cast-session-item"
          >
            <div class="session-info">
              <span class="session-icon">{{ session.status === 'connected' ? '🟢' : session.status === 'waiting' ? '🟡' : '⚪' }}</span>
              <div class="session-detail">
                <span class="session-name">{{ session.device_name || '等待连接...' }}</span>
                <span class="session-id">ID: {{ session.stream_id }}</span>
              </div>
            </div>
            <div class="session-actions">
              <el-tag size="small" :type="session.status === 'connected' ? 'success' : session.status === 'waiting' ? 'warning' : 'info'">
                {{ session.status === 'connected' ? '投屏中' : session.status === 'waiting' ? '等待中' : '已断开' }}
              </el-tag>
              <el-button
                v-if="session.status === 'connected'"
                type="danger"
                size="small"
                @click="disconnectCast(session.session_id)"
                plain
              >断开</el-button>
              <el-button
                v-if="session.status === 'disconnected'"
                type="info"
                size="small"
                @click="removeCast(session.session_id)"
                plain
              >移除</el-button>
              <el-button
                v-if="session.status === 'connected' && !isSessionInPreview(session.stream_id)"
                type="primary"
                size="small"
                @click="addCastToPreview(session)"
                plain
              >添加到预览</el-button>
            </div>
          </div>
        </div>

        <!-- ADB活跃会话列表 -->
        <div class="mobile-sessions" v-if="allActiveSessions.length > 0">
          <div class="sessions-header">
            <span>ADB活跃会话</span>
            <el-button type="info" size="small" @click="refreshSessions" text>🔄</el-button>
          </div>
          <div
            v-for="session in allActiveSessions"
            :key="session.stream_id"
            class="session-item"
          >
            <span class="session-icon">{{ session.connection_type === 'usb' ? '🔌' : '🌐' }}</span>
            <span class="session-device">{{ session.device_serial || session.device_ip || '未知' }}</span>
            <el-tag size="small" :type="session.status === 'active' ? 'success' : 'warning'">
              {{ session.status === 'active' ? '活跃' : session.status }}
            </el-tag>
            <el-button type="danger" size="small" @click="stopSession(session.stream_id)" plain>停止</el-button>
          </div>
        </div>
      </div>

      <!-- 🎯 PTZ 调试诊断工具 -->
      <div class="tool-section">
        <div class="section-header">
          <h4 class="section-title">🎥 PTZ 调试诊断</h4>
          <el-tag size="small" type="info">后台命令</el-tag>
        </div>
        <div class="ptz-debug-controls">
          <el-button type="primary" size="small" @click="runPtzSystemDiagnostic" :loading="ptzDiagnosticLoading">
            🔍 系统诊断
          </el-button>
          <el-button type="info" size="small" @click="downloadPtzLogs" :loading="ptzLogLoading">
            📥 下载日志
          </el-button>
          <el-button type="warning" size="small" @click="getPtzDebugInfo" :loading="ptzDebugLoading">
            ℹ️ 设备信息
          </el-button>
        </div>
        <div class="ptz-debug-result" v-if="ptzDiagnosticResult">
          <div class="result-header">
            <span>诊断结果</span>
            <el-tag :type="ptzDiagnosticResult.success ? 'success' : 'danger'">
              {{ ptzDiagnosticResult.success ? '通过' : '失败' }}
            </el-tag>
          </div>
          <div class="result-content">
            <pre>{{ JSON.stringify(ptzDiagnosticResult, null, 2) }}</pre>
          </div>
        </div>
        <div class="ptz-debug-info" v-if="ptzDebugInfo">
          <div class="result-header">
            <span>设备信息</span>
          </div>
          <div class="result-content">
            <pre>{{ JSON.stringify(ptzDebugInfo, null, 2) }}</pre>
          </div>
        </div>
      </div>
    </div>
  </div>

  <!-- 台标设置弹窗 -->
  <el-dialog v-model="showLogoDialog" title="设置台标" width="400px" destroy-on-close>
    <div class="logo-dialog-content">
      <div class="dialog-section">
        <label>台标类型</label>
        <el-radio-group v-model="logoType" size="small">
          <el-radio label="text">文字台标</el-radio>
          <el-radio label="icon">图标台标</el-radio>
        </el-radio-group>
      </div>

      <div class="dialog-section" v-if="logoType === 'text'">
        <label>台标文字</label>
        <el-input v-model="logoText" placeholder="输入台标文字" size="small" />
      </div>

      <div class="dialog-section" v-if="logoType === 'icon'">
        <label>图标URL</label>
        <el-input v-model="logoIconUrl" placeholder="输入图标URL或上传" size="small" />
        <el-button type="primary" size="small" @click="uploadLogoIcon" style="margin-top: 8px;">📤 上传图标</el-button>
        <img v-if="logoIconUrl" :src="logoIconUrl" class="logo-preview" />
      </div>

      <div class="dialog-section">
        <label>显示位置</label>
        <el-select v-model="logoPosition" size="small">
          <el-option label="左上" value="top-left" />
          <el-option label="右上" value="top-right" />
          <el-option label="左下" value="bottom-left" />
          <el-option label="右下" value="bottom-right" />
        </el-select>
      </div>

      <div class="dialog-section">
        <label>颜色</label>
        <el-color-picker v-model="logoColor" size="small" />
      </div>
    </div>
    <template #footer>
      <el-button type="primary" @click="applyLogo">应用</el-button>
      <el-button @click="showLogoDialog = false">取消</el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import { useAidToolsStore } from '@/stores/aidToolsStore'
import { useSourceStore } from '@/stores/sourceStore'
import { useCastStore } from '@/stores/castStore'
import {
  generateCastQrcode,
  getCastSessions,
  disconnectCastSession,
  removeCastSession,
  clearWaitingCastSessions,
  type QrCodeCastInfo,
  type CastSession
} from '@/services/mobileScreenService'
import { invoke } from '@tauri-apps/api/core'
import { generateQrCodeDataUrl } from '@/utils/qrcodeGenerator'

const aidToolsStore = useAidToolsStore()
const sourceStore = useSourceStore()
const castStore = useCastStore()

// 📱 手机投屏状态
const castSessions = ref<CastSession[]>([])
let castRefreshTimer = null

const allActiveSessions = ref([])

// 二维码投屏状态
const qrCodeData = ref<QrCodeCastInfo | null>(null)
const generatingQr = ref(false)

// 台标设置状态
const showLogoDialog = ref(false)
const logoType = ref('text')
const logoText = ref('')
const logoIconUrl = ref('')
const logoPosition = ref('top-right')
const logoColor = ref('#4ECDC4')

// 思维导图状态
const mindmapLoaded = ref(false)
const mindmapFileName = ref('')

// PTZ 诊断状态
const ptzDiagnosticLoading = ref(false)
const ptzDiagnosticResult = ref(null)
const ptzLogLoading = ref(false)
const ptzDebugLoading = ref(false)
const ptzDebugInfo = ref(null)

// 计算属性
const activeSessionsCount = computed(() => {
  return castSessions.value.filter(s => s.status === 'connected').length
})

const hasWaitingSessions = computed(() => {
  return castSessions.value.some(s => s.status === 'waiting')
})

// 清除所有等待中的会话
function toggleCastOverlay() {
  if (!castStore.enabled) {
    // 打开投屏时，自动显示并生成第一个二维码
    castStore.showCast()
    // 如果没有二维码，自动生成一个
    if (castStore.qrCodes.length === 0) {
      generateNewQrCode()
    }
  } else {
    castStore.hideCast()
  }
}

// 在覆盖层中生成新二维码
async function generateNewQrCode() {
  generatingQr.value = true
  try {
    const data = await generateCastQrcode()

    // 使用本地库生成二维码图片，替代外部API
    const imageUrl = await generateQrCodeDataUrl(data.cast_page_url, 300)

    const qrCode = {
      sessionId: data.session_id,
      streamId: data.stream_id,
      imageUrl: imageUrl,
      castPageUrl: data.cast_page_url,
      createdAt: Date.now(),
      connected: false
    }

    castStore.addQrCode(qrCode)

    // 自动刷新投屏会话列表
    startCastRefresh()

    console.log('[手机投屏] 新二维码已生成:', qrCode)
    ElMessage.success('新二维码已生成，请用手机扫描')
  } catch (error) {
    console.error('[手机投屏] 生成二维码失败:', error)
    ElMessage.error('生成二维码失败')
  } finally {
    generatingQr.value = false
  }
}

// 刷新投屏会话列表
let _castSessionErrorCount = 0
async function refreshCastSessions() {
  try {
    castSessions.value = await getCastSessions()
    _castSessionErrorCount = 0  // 重置错误计数

    // 更新 castStore 中的连接状态
    for (const session of castSessions.value) {
      if (session.status === 'connected') {
        castStore.markConnected(session.session_id, session.device_name)
        // 自动将已连接的投屏添加到预览区
        if (!isSessionInPreview(session.stream_id)) {
          addCastToPreview(session)
        }
      } else if (session.status === 'disconnected') {
        castStore.markDisconnected(session.session_id)
      }
    }
  } catch (error) {
    _castSessionErrorCount++
    // 只在前3次打印错误，之后静默处理避免刷屏
    if (_castSessionErrorCount <= 3) {
      console.warn('[手机投屏] 刷新会话列表失败（后端服务可能未启动）:', error?.message || error)
    }
    // 连续失败超过10次时停止定时刷新
    if (_castSessionErrorCount >= 10 && castRefreshTimer) {
      console.warn('[手机投屏] 后端服务持续不可用，已停止自动刷新')
      stopCastRefresh()
    }
  }
}

// 断开投屏会话
async function disconnectCast(sessionId: string) {
  try {
    await disconnectCastSession(sessionId)
    ElMessage.success('已断开投屏')
    refreshCastSessions()
  } catch (error) {
    console.error('[手机投屏] 断开失败:', error)
    ElMessage.error('断开投屏失败')
  }
}

// 移除投屏会话
async function removeCast(sessionId: string) {
  try {
    await removeCastSession(sessionId)
    ElMessage.success('已移除')
    refreshCastSessions()
  } catch (error) {
    console.error('[手机投屏] 移除失败:', error)
    ElMessage.error('移除失败')
  }
}

// 判断投屏会话是否已添加到预览区
function isSessionInPreview(streamId: string) {
  return sourceStore.sources.some(s => s.id === streamId && s.addedToPreview)
}

// 将投屏会话添加到预览区
function addCastToPreview(session: CastSession) {
  if (isSessionInPreview(session.stream_id)) return

  sourceStore.addSource({
    id: session.stream_id,
    name: `${session.device_name || '手机投屏'}`,
    type: 'mobileScreen',
    streamId: session.stream_id,
    stream: session.ws_flv_url || session.flv_url,
    status: 'online',
    addedToPreview: true,
    connection_type: 'qrcode',
    device_name: session.device_name,
    session_id: session.session_id
  })

  ElMessage.success(`已添加 ${session.device_name || '设备'} 到预览`)
}

// 清除所有等待中的会话
async function clearWaitingSessions() {
  try {
    const result = await clearWaitingCastSessions()
    if (result.success) {
      ElMessage.success(`已清除 ${result.deletedCount} 个等待中设备`)
      // 从 castStore 中清理
      castStore.clearDisconnected()
      refreshCastSessions()
    }
  } catch (error) {
    console.error('[手机投屏] 清除等待中设备失败:', error)
    ElMessage.error('清除失败')
  }
}

// 定时刷新投屏会话
function startCastRefresh() {
  if (castRefreshTimer) return
  castRefreshTimer = setInterval(refreshCastSessions, 3000)
}

function stopCastRefresh() {
  if (castRefreshTimer) {
    clearInterval(castRefreshTimer)
    castRefreshTimer = null
  }
}

// 生成流ID
function generateStreamId(prefix) {
  return `${prefix}_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`
}

// 加载思维导图文件
function loadMindmapFile() {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = '.json,.xmind,.png,.jpg,.jpeg,.svg'
  input.onchange = (e) => {
    const file = e.target.files?.[0]
    if (file) {
      mindmapFileName.value = file.name
      mindmapLoaded.value = true

      const reader = new FileReader()
      reader.onload = (event) => {
        const content = event.target?.result

        sourceStore.addSource({
          id: `mindmap_${Date.now()}`,
          name: file.name,
          type: 'mindmap',
          filePath: URL.createObjectURL(file),
          content: content,
          status: 'online',
          addedToPreview: true,
          fileType: file.type
        })

        ElMessage.success(`思维导图已加载: ${file.name}`)
      }

      if (file.type.startsWith('image/')) {
        reader.readAsDataURL(file)
      } else {
        reader.readAsText(file)
      }
    }
  }
  input.click()
}

// 清除思维导图
const clearMindmap = () => {
  mindmapLoaded.value = false
  mindmapFileName.value = ''
}

// 🎯 PTZ 调试诊断方法
const runPtzSystemDiagnostic = async () => {
  ptzDiagnosticLoading.value = true
  ptzDiagnosticResult.value = null
  try {
    const result = await invoke('run_ptz_diagnostic')
    ptzDiagnosticResult.value = result
  } catch (error) {
    console.error('PTZ诊断失败:', error)
    ptzDiagnosticResult.value = { success: false, error: error?.message || '诊断失败' }
  } finally {
    ptzDiagnosticLoading.value = false
  }
}

const downloadPtzLogs = async () => {
  ptzLogLoading.value = true
  try {
    await invoke('download_ptz_logs')
    ElMessage.success('日志下载成功')
  } catch (error) {
    console.error('下载PTZ日志失败:', error)
    ElMessage.error('下载失败')
  } finally {
    ptzLogLoading.value = false
  }
}

const getPtzDebugInfo = async () => {
  ptzDebugLoading.value = true
  ptzDebugInfo.value = null
  try {
    const result = await invoke('get_ptz_debug_info')
    ptzDebugInfo.value = result
  } catch (error) {
    console.error('获取PTZ调试信息失败:', error)
    ptzDebugInfo.value = { error: error?.message || '获取失败' }
  } finally {
    ptzDebugLoading.value = false
  }
}

onMounted(() => {
  refreshCastSessions()
  startCastRefresh()
})

onUnmounted(() => {
  stopCastRefresh()
})
</script>

<style scoped lang="scss">
.aid-tools-panel {
  width: 100%;
  height: 100%;
  overflow-y: auto;
  background: var(--bg-primary, #0D1B2A);
  color: var(--text-primary, #E0E1DD);

  .panel-content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 12px;

    &::-webkit-scrollbar {
      width: 6px;
    }

    &::-webkit-scrollbar-track {
      background: transparent;
    }

    &::-webkit-scrollbar-thumb {
      background: rgba(255, 255, 255, 0.2);
      border-radius: 3px;

      &:hover {
        background: rgba(255, 255, 255, 0.3);
      }
    }
  }

  .tool-icons-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    margin-bottom: 12px;
    padding: 6px;
    background: var(--bg-secondary, #1B263B);
    border-radius: 8px;
  }

  .tool-icon-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 10px 4px;
    background: var(--bg-tertiary, #2E3A4E);
    border: 1px solid transparent;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s;
    position: relative;

    &:hover {
      background: var(--accent-hover, #3E4A5E);
      border-color: var(--accent-color, #4ECDC4);
    }

    &.active {
      background: rgba(78, 205, 196, 0.15);
      border-color: var(--accent-color, #4ECDC4);
    }

    .icon {
      font-size: 20px;
      margin-bottom: 4px;
    }

    .label {
      font-size: 10px;
      color: var(--text-secondary, #8B9CAF);
      text-align: center;
    }

    .status-dot {
      position: absolute;
      top: 8px;
      right: 8px;
      width: 8px;
      height: 8px;
      background: var(--success-color, #4CAF50);
      border-radius: 50%;
      animation: blink 1s infinite;

      &.danger {
        background: var(--danger-color, #FF6B6B);
      }
    }
  }

  @keyframes blink {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }

  .tool-section {
    background: var(--bg-secondary, #1B263B);
    border-radius: 8px;
    padding: 12px;
    margin-bottom: 12px;

    .section-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      margin-bottom: 12px;

      .section-title {
        font-size: 13px;
        font-weight: 600;
        color: var(--text-primary, #E0E1DD);
        margin: 0;
      }
    }
  }

  // 思维导图样式
  .mindmap-controls {
    display: flex;
    gap: 6px;
    margin-bottom: 8px;
  }

  .mindmap-preview {
    padding: 8px;
    background: rgba(78, 205, 196, 0.1);
    border: 1px solid rgba(78, 205, 196, 0.3);
    border-radius: 6px;

    .mindmap-info {
      display: flex;
      flex-direction: column;
      gap: 4px;

      span {
        font-size: 12px;
        color: var(--text-secondary, #8B9CAF);
      }

      .hint {
        font-size: 10px;
        color: var(--accent-color, #4ECDC4);
      }
    }
  }

  .mindmap-hint {
    margin-top: 8px;
    font-size: 11px;
    color: #6B7280;

    p {
      margin: 4px 0;
    }
  }

  // 📱 手机投屏样式
  .mobile-device-list {
    margin-bottom: 12px;
  }

  .mobile-device-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px;
    background: var(--bg-tertiary, #2E3A4E);
    border-radius: 6px;
    margin-bottom: 6px;

    &.active {
      border: 1px solid var(--success-color, #4CAF50);
    }

    .device-info {
      display: flex;
      align-items: center;
      gap: 8px;

      .device-icon {
        font-size: 18px;
      }

      .device-name {
        font-size: 12px;
        color: var(--text-primary, #E0E1DD);
      }
    }

    .device-actions {
      display: flex;
      align-items: center;
      gap: 6px;
    }
  }

  .mobile-hint {
    margin-bottom: 12px;
    font-size: 11px;
    color: #6B7280;
    text-align: center;
    padding: 12px;
    background: var(--bg-tertiary, #2E3A4E);
    border-radius: 6px;
  }

  .wifi-capture {
    margin-bottom: 12px;
  }

  .wifi-input-row {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .mobile-sessions {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--border-color, #415A77);

    .sessions-header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      margin-bottom: 8px;
      font-size: 12px;
      color: var(--text-secondary, #8B9CAF);

      .sessions-actions {
        display: flex;
        gap: 4px;
        align-items: center;
      }
    }

    .session-item {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding: 6px 8px;
      background: var(--bg-tertiary, #2E3A4E);
      border-radius: 6px;
      margin-bottom: 4px;

      .session-icon {
        font-size: 14px;
        margin-right: 8px;
      }

      .session-device {
        flex: 1;
        font-size: 12px;
        color: var(--text-primary, #E0E1DD);
      }
    }
  }

  .mobile-capture-control {
    margin-bottom: 12px;
  }

  .scan-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }

  .list-header {
    font-size: 11px;
    color: var(--text-secondary, #8B9CAF);
    margin-bottom: 6px;
    padding-left: 4px;
  }

  .device-detail {
    display: flex;
    flex-direction: column;
    gap: 2px;

    .device-ip {
      font-size: 10px;
      color: var(--text-secondary, #8B9CAF);
    }
  }

  .mobile-guide {
    margin-top: 8px;
    padding: 12px;
    background: var(--bg-tertiary, #2E3A4E);
    border-radius: 8px;

    .guide-title {
      font-size: 12px;
      font-weight: bold;
      color: var(--accent-color, #4ECDC4);
      margin-bottom: 10px;
    }

    .guide-steps {
      display: flex;
      flex-direction: column;
      gap: 8px;
    }

    .guide-step {
      display: flex;
      align-items: flex-start;
      gap: 8px;

      .step-num {
        width: 20px;
        height: 20px;
        display: flex;
        align-items: center;
        justify-content: center;
        background: var(--accent-color, #4ECDC4);
        color: #0D1B2A;
        font-size: 10px;
        font-weight: bold;
        border-radius: 50%;
        flex-shrink: 0;
      }

      .step-text {
        font-size: 11px;
        color: var(--text-secondary, #8B9CAF);
        line-height: 1.4;
      }
    }
  }

  // 🎯 PTZ 调试诊断样式
  .ptz-debug-controls {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .ptz-debug-result,
  .ptz-debug-info {
    margin-top: 12px;
    padding: 12px;
    background: var(--bg-tertiary, #2E3A4E);
    border-radius: 6px;

    .result-header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      margin-bottom: 8px;
      font-size: 12px;
      font-weight: 500;
      color: var(--text-primary, #E0E1DD);
    }

    .result-content {
      max-height: 200px;
      overflow-y: auto;

      pre {
        font-size: 10px;
        color: var(--text-secondary, #8B9CAF);
        white-space: pre-wrap;
        word-break: break-all;
      }
    }
  }

  // 台标弹窗样式
  .logo-dialog-content {
    .dialog-section {
      margin-bottom: 16px;

      label {
        display: block;
        font-size: 12px;
        color: var(--text-secondary, #8B9CAF);
        margin-bottom: 6px;
      }
    }

    .logo-preview {
      display: block;
      max-width: 100px;
      max-height: 100px;
      margin-top: 8px;
      border-radius: 4px;
    }
  }
}

// 投屏模式切换
.cast-mode-tabs {
  display: flex;
  gap: 8px;
  margin-bottom: 12px;
}

// 二维码投屏区域
.qrcode-cast-section {
  text-align: center;
  padding: 12px 0;

  .qrcode-display-area {
    .qrcode-image {
      display: inline-block;
      padding: 12px;
      background: #fff;
      border-radius: 12px;
      box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
    }

    .qrcode-hint {
      margin-top: 12px;
      font-size: 13px;

      p { margin: 4px 0; }

      code {
        padding: 2px 6px;
        background: rgba(255, 255, 255, 0.1);
        border-radius: 4px;
        font-size: 11px;
        word-break: break-all;
      }
    }
  }

  .qrcode-generate {
    padding: 20px 0;
  }
}

// 投屏会话列表
.cast-sessions-section {
  margin-top: 12px;
  border-top: 1px solid rgba(255, 255, 255, 0.06);
  padding-top: 12px;

  .sessions-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
    font-size: 13px;
    font-weight: 500;
  }

  .cast-session-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);

    .session-info {
      display: flex;
      align-items: center;
      gap: 8px;

      .session-icon { font-size: 14px; }

      .session-detail {
        .session-name { font-size: 13px; display: block; }
        .session-id { font-size: 11px; color: #888; }
      }
    }

    .session-actions {
      display: flex;
      align-items: center;
      gap: 4px;
    }
  }
}
</style>
