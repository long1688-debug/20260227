<template>
  <div class="mobile-control-panel">
    <div class="panel-header">
      <h3 class="panel-title">
        📱 移动操控
      </h3>
      <el-button
        :type="status?.running ? 'danger' : 'primary'"
        size="small"
        :loading="starting"
        @click="toggleService"
      >
        {{ status?.running ? '停止服务' : '启动服务' }}
      </el-button>
    </div>

    <div class="panel-content">
      <!-- 未启动：功能说明 -->
      <div
        v-if="!status?.running"
        class="intro-card"
      >
        <div class="intro-icon">
          📲
        </div>
        <p class="intro-title">
          安卓端远程操控教师端
        </p>
        <ul class="intro-list">
          <li>启动服务后生成二维码</li>
          <li>安卓端扫码即可连接教师端</li>
          <li>在手机上查看并操作教师端桌面（鼠标 / 键盘）</li>
          <li>安卓摄像头与安卓桌面可回传到教师端展示</li>
        </ul>
        <el-button
          type="primary"
          size="small"
          :loading="starting"
          @click="toggleService"
        >
          启动移动操控服务
        </el-button>
      </div>

      <template v-else>
        <!-- 二维码区 -->
        <div class="section qr-section">
          <div
            v-if="ipCandidates.length > 1"
            class="ip-select-row"
          >
            <span class="row-label">本机 IP</span>
            <select
              v-model="selectedIp"
              class="ip-select"
            >
              <option
                v-for="c in ipCandidates"
                :key="c.ip"
                :value="c.ip"
              >
                {{ c.is_wireless ? '📶' : '🔗' }} {{ c.name }} ({{ c.ip }})
              </option>
            </select>
          </div>

          <div class="qr-wrapper">
            <img
              v-if="qrImage"
              :src="qrImage"
              alt="移动操控二维码"
            >
            <div
              v-else
              class="qr-placeholder"
            >
              二维码生成中...
            </div>
          </div>

          <div class="qr-meta">
            <span class="meta-line">请使用「移动操控」安卓 App 扫码连接</span>
            <span class="meta-line dim">
              地址 {{ selectedIp || '-' }}:{{ status.port }}
            </span>
            <span class="meta-line dim">
              令牌 {{ status.token }}
            </span>
          </div>
        </div>

        <!-- 已连接设备 -->
        <div class="section">
          <div class="section-title">
            <span>已连接设备（{{ status.controllers.length }}）</span>
            <button
              class="link-btn"
              @click="refreshToken"
            >
              刷新令牌
            </button>
          </div>

          <div
            v-if="status.controllers.length === 0"
            class="waiting-tip"
          >
            ⏳ 等待安卓端扫码连接...
          </div>

          <div
            v-for="c in status.controllers"
            :key="c.id"
            class="device-card"
          >
            <div class="device-head">
              <span class="device-name">🤖 {{ c.name }}</span>
              <span class="device-badges">
                <em :class="{ on: c.camera }">📷 摄像头</em>
                <em :class="{ on: c.screen }">🖥 桌面</em>
              </span>
            </div>

            <div
              v-if="deviceFrames[c.id]"
              class="device-previews"
            >
              <div class="preview-cell">
                <img
                  v-if="deviceFrames[c.id].camera"
                  :src="deviceFrames[c.id].camera"
                  alt="安卓摄像头"
                  @click="openPreview(c, 'camera')"
                >
                <span
                  v-else
                  class="preview-empty"
                >摄像头未投屏</span>
              </div>
              <div class="preview-cell">
                <img
                  v-if="deviceFrames[c.id].screen"
                  :src="deviceFrames[c.id].screen"
                  alt="安卓桌面"
                  @click="openPreview(c, 'screen')"
                >
                <span
                  v-else
                  class="preview-empty"
                >桌面未投屏</span>
              </div>
            </div>
          </div>
        </div>

        <!-- 服务状态 -->
        <div class="section stats-section">
          <div class="stat">
            <span class="stat-label">教师端桌面</span>
            <span class="stat-value">{{ status.desktopWidth }}×{{ status.desktopHeight }}</span>
          </div>
          <div class="stat">
            <span class="stat-label">下行帧数</span>
            <span class="stat-value">{{ status.framesSent }}</span>
          </div>
          <div class="stat">
            <span class="stat-label">安卓回传帧</span>
            <span class="stat-value">{{ status.mediaFrames }}</span>
          </div>
        </div>

        <!-- 画质设置 -->
        <div class="section">
          <div class="section-title">
            <span>教师端画面质量</span>
          </div>
          <select
            v-model="qualityMode"
            class="ip-select"
            @change="applyQuality"
          >
            <option value="fast">
              流畅（5 fps / 1280p）
            </option>
            <option value="balanced">
              均衡（6 fps / 1600p）
            </option>
            <option value="clear">
              清晰（8 fps / 1920p）
            </option>
          </select>
        </div>

        <div class="section actions-section">
          <el-button
            size="small"
            @click="restartService"
          >
            重启服务（断开全部）
          </el-button>
          <el-button
            size="small"
            type="danger"
            @click="toggleService"
          >
            停止服务
          </el-button>
        </div>
      </template>
    </div>

    <!-- 大图预览 -->
    <el-dialog
      v-model="previewVisible"
      :title="previewTitle"
      width="72vw"
      top="6vh"
      destroy-on-close
    >
      <div class="large-preview">
        <img
          v-if="previewUrl"
          :src="previewUrl"
          alt="安卓回传画面"
        >
      </div>
    </el-dialog>
  </div>
</template>

<script setup>
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { generateQrCodeDataUrl } from '@/utils/qrcodeGenerator'
import { getLanIpCandidates } from '@/services/mobileScreenService'
import {
  buildQrPayload,
  getMobileControlStatus,
  subscribeMobileFrames,
  refreshMobileControlToken,
  setMobileControlConfig,
  setMobileControlWatching,
  startMobileControl,
  stopMobileControl
} from '@/services/mobileControlService'

const status = ref(null)
const starting = ref(false)
const qrImage = ref('')
const ipCandidates = ref([])
const selectedIp = ref('')
const deviceFrames = ref({})
const qualityMode = ref('clear')

const previewVisible = ref(false)
const previewUrl = ref('')
const previewTitle = ref('')

let pollTimer = null
let unlistenFrame = null

// ── 二维码 ──
const regenerateQr = async () => {
  if (!status.value?.running || !status.value.token) {
    qrImage.value = ''
    return
  }
  try {
    const ip = selectedIp.value || ipCandidates.value[0]?.ip || ''
    if (!ip) {
      qrImage.value = ''
      return
    }
    qrImage.value = await generateQrCodeDataUrl(buildQrPayload(ip, status.value), 240)
  } catch (e) {
    console.error('[移动操控] 二维码生成失败:', e)
    qrImage.value = ''
  }
}

const loadStatus = async (silent = true) => {
  try {
    const next = await getMobileControlStatus()
    const wasRunning = status.value?.running
    status.value = next
    if (!next.running) {
      qrImage.value = ''
      deviceFrames.value = {}
      stopPolling()
    } else {
      if (!wasRunning) {startPolling()}
      await regenerateQr()
    }
  } catch (e) {
    if (!silent) {ElMessage.error('获取移动操控状态失败: ' + (e?.message || e))}
  }
}

// ── 服务控制 ──
const toggleService = async () => {
  starting.value = true
  try {
    if (status.value?.running) {
      status.value = await stopMobileControl()
      ElMessage.success('移动操控服务已停止')
    } else {
      status.value = await startMobileControl()
      ElMessage.success('移动操控服务已启动，请用安卓端扫码连接')
      startPolling()
      await loadIpCandidates()
    }
    await regenerateQr()
  } catch (e) {
    console.error('[移动操控] 启停失败:', e)
    ElMessage.error('操作失败: ' + (e?.message || e))
  } finally {
    starting.value = false
  }
}

const restartService = async () => {
  starting.value = true
  try {
    await stopMobileControl()
    status.value = await startMobileControl()
    deviceFrames.value = {}
    startPolling()
    await loadIpCandidates()
    await regenerateQr()
    ElMessage.success('服务已重启，之前连接的设备已全部断开')
  } catch (e) {
    ElMessage.error('重启失败: ' + (e?.message || e))
  } finally {
    starting.value = false
  }
}

const refreshToken = async () => {
  try {
    status.value = await refreshMobileControlToken()
    await regenerateQr()
    ElMessage.success('令牌已刷新，请让安卓端重新扫码')
  } catch (e) {
    ElMessage.error('刷新令牌失败: ' + (e?.message || e))
  }
}

const applyQuality = async () => {
  const map = {
    fast: { fps: 5, quality: 60, maxWidth: 1280 },
    balanced: { fps: 6, quality: 72, maxWidth: 1600 },
    clear: { fps: 8, quality: 80, maxWidth: 1920 }
  }
  try {
    await setMobileControlConfig(map[qualityMode.value] || map.balanced)
  } catch (e) {
    console.warn('[移动操控] 设置画质失败:', e)
  }
}

// ── IP 候选 ──
const loadIpCandidates = async () => {
  try {
    const list = await getLanIpCandidates()
    ipCandidates.value = list || []
    if (!selectedIp.value || !ipCandidates.value.some((c) => c.ip === selectedIp.value)) {
      selectedIp.value =
        ipCandidates.value.find((c) => c.is_wireless)?.ip || ipCandidates.value[0]?.ip || ''
    }
  } catch (e) {
    console.warn('[移动操控] 获取本机 IP 失败:', e)
  }
}

watch(selectedIp, () => regenerateQr())

// ── 轮询 ──
const startPolling = () => {
  if (pollTimer) {return}
  pollTimer = setInterval(() => loadStatus(true), 2000)
}

const stopPolling = () => {
  if (pollTimer) {
    clearInterval(pollTimer)
    pollTimer = null
  }
}

// ── 安卓回传帧 ──
// 缩略图 2fps 就够；逐帧更新会让面板缩略图和大图同时解码，教师端会明显卡顿
let lastThumbAt = 0
const THUMB_MIN_INTERVAL = 500
const handleFrame = (frame) => {
  if (frame.kind === 'audio') {return} // 音频由全屏展示组件播放，面板只管画面
  const now = Date.now()
  if (now - lastThumbAt < THUMB_MIN_INTERVAL) {return}
  lastThumbAt = now
  const id = frame.deviceId
  const prev = deviceFrames.value[id] || {}
  // Blob URL 代替 base64 dataURL：帧是 WS 二进制通道直发的原始字节
  const url = URL.createObjectURL(new Blob([frame.data], { type: 'image/jpeg' }))
  if (prev[frame.kind]) {URL.revokeObjectURL(prev[frame.kind])}
  deviceFrames.value = {
    ...deviceFrames.value,
    [id]: {
      ...prev,
      name: frame.deviceName || prev.name,
      [frame.kind]: url,
      ts: frame.ts
    }
  }
}

// ── 大图预览 ──
const openPreview = (controller, kind) => {
  const cell = deviceFrames.value[controller.id]
  const url = cell?.[kind]
  if (!url) {return}
  previewUrl.value = url
  previewTitle.value = `${controller.name} - ${kind === 'camera' ? '摄像头画面' : '桌面画面'}`
  previewVisible.value = true
}

onMounted(async () => {
  try {
    // 双通道订阅：优先本地 WS 二进制帧通道，WS 不可用自动回退 Tauri IPC 事件
    unlistenFrame = subscribeMobileFrames(handleFrame)
    await setMobileControlWatching(true)
  } catch (e) {
    console.warn('[移动操控] 订阅回传帧失败:', e)
  }
  await loadIpCandidates()
  await loadStatus(false)
  await applyQuality()
  if (status.value?.running) {startPolling()}
})

// 注意：这里**不做**自动启动。
// 服务由 Rust 侧 setup() 启动——本组件是
// `<MobileControlPanel v-if="activeTab === 'mobileControl'" />` 按需挂载的，
// 不切到「移动操控」标签页就永远不会挂载，在这里写自动启动等于没写。
// （联调实测踩过：进程在跑但端口一个都没监听，手机报 Host unreachable。）

onUnmounted(async () => {
  stopPolling()
  if (unlistenFrame) {
    try { unlistenFrame() } catch { /* 忽略 */ }
    unlistenFrame = null
  }
  // 注意：这里不关闭 watching，避免切走标签页后安卓回传画面被丢弃
})
</script>

<style lang="scss" scoped>
.mobile-control-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  color: var(--oem-text, #D6DFE9);

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-shrink: 0;
    padding-bottom: 8px;
    margin-bottom: 8px;
    border-bottom: 1px solid var(--oem-border, #1B2432);

    .panel-title {
      margin: 0;
      font-size: 14px;
      font-weight: 600;
      color: var(--oem-text, #D6DFE9);
    }
  }

  .panel-content {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    padding-right: 2px;
  }

  .intro-card {
    background: var(--oem-app-bg, #05070C);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 8px;
    padding: 18px 14px;
    text-align: center;

    .intro-icon {
      font-size: 34px;
      margin-bottom: 6px;
    }

    .intro-title {
      margin: 0 0 10px;
      font-size: 14px;
      font-weight: 600;
      color: var(--oem-primary, #3B82F6);
    }

    .intro-list {
      text-align: left;
      margin: 0 0 14px;
      padding-left: 18px;
      font-size: 12px;
      line-height: 1.8;
      color: #94A3B8;
    }
  }

  .section {
    background: var(--oem-app-bg, #05070C);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 8px;
    padding: 10px;
    margin-bottom: 10px;

    .section-title {
      display: flex;
      align-items: center;
      justify-content: space-between;
      font-size: 12px;
      font-weight: 600;
      color: var(--oem-text-dim, #7D8DA1);
      margin-bottom: 8px;
    }
  }

  .link-btn {
    background: none;
    border: none;
    color: var(--oem-primary, #3B82F6);
    font-size: 12px;
    cursor: pointer;
    padding: 0;

    &:hover {
      text-decoration: underline;
    }
  }

  .ip-select-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;

    .row-label {
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
      white-space: nowrap;
    }
  }

  .ip-select {
    flex: 1;
    width: 100%;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-hover, #16202E);
    border-radius: 4px;
    color: var(--oem-text, #D6DFE9);
    font-size: 12px;
    padding: 5px 6px;
    outline: none;
  }

  .qr-section {
    text-align: center;
  }

  .qr-wrapper {
    width: 200px;
    height: 200px;
    margin: 0 auto;
    background: #fff;
    border-radius: 8px;
    padding: 6px;
    display: flex;
    align-items: center;
    justify-content: center;

    img {
      width: 100%;
      height: 100%;
      object-fit: contain;
    }
  }

  .qr-placeholder {
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 13px;
  }

  .qr-meta {
    margin-top: 8px;
    display: flex;
    flex-direction: column;
    gap: 3px;

    .meta-line {
      font-size: 12px;
      color: var(--oem-text, #D6DFE9);
    }

    .meta-line.dim {
      color: var(--oem-text-dim, #7D8DA1);
      font-family: 'Courier New', monospace;
      font-size: 11px;
    }
  }

  .waiting-tip {
    text-align: center;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
    padding: 10px 0;
  }

  .device-card {
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    padding: 8px;
    margin-bottom: 8px;

    .device-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      margin-bottom: 6px;

      .device-name {
        font-size: 12px;
        font-weight: 600;
        color: var(--oem-text, #D6DFE9);
      }

      .device-badges {
        display: flex;
        gap: 6px;

        em {
          font-style: normal;
          font-size: 10px;
          color: #4B5563;
          background: rgba(255, 255, 255, 0.05);
          border-radius: 4px;
          padding: 2px 5px;

          &.on {
            color: var(--oem-app-bg, #05070C);
            background: var(--oem-primary, #3B82F6);
          }
        }
      }
    }

    .device-previews {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 6px;

      .preview-cell {
        background: var(--oem-app-bg, #05070C);
        border-radius: 4px;
        min-height: 72px;
        display: flex;
        align-items: center;
        justify-content: center;
        overflow: hidden;

        img {
          width: 100%;
          height: 100%;
          max-height: 130px;
          object-fit: contain;
          cursor: zoom-in;
          display: block;
        }

        .preview-empty {
          font-size: 10px;
          color: #4B5563;
        }
      }
    }
  }

  .stats-section {
    display: flex;
    justify-content: space-between;
    gap: 6px;

    .stat {
      flex: 1;
      text-align: center;
      background: var(--oem-panel-bg, #0A0F18);
      border-radius: 6px;
      padding: 6px 2px;

      .stat-label {
        display: block;
        font-size: 10px;
        color: var(--oem-text-dim, #7D8DA1);
        margin-bottom: 2px;
      }

      .stat-value {
        font-size: 12px;
        font-weight: 600;
        color: var(--oem-primary, #3B82F6);
        font-family: 'Courier New', monospace;
      }
    }
  }

  .actions-section {
    display: flex;
    justify-content: space-between;
    gap: 6px;
  }

  .large-preview {
    background: #000;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 320px;

    img {
      max-width: 100%;
      max-height: 72vh;
      object-fit: contain;
    }
  }
}
</style>
