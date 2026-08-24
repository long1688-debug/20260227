<template>
  <div class="receivers-panel" @contextmenu.prevent>
    <!-- 顶部统计栏 -->
    <div class="panel-header">
      <div class="header-stats">
        <span class="stat-item">
          <span class="stat-label">接收端</span>
          <span class="stat-value">{{ allReceivers.length }}</span>
        </span>
        <span class="stat-item">
          <span class="stat-label">推流中</span>
          <span class="stat-value streaming">{{ streamingCount }}</span>
        </span>
      </div>
      <el-button
        link
        type="primary"
        size="small"
        @click="showAddDialog = true"
      >
        + 添加通用接收端
      </el-button>
    </div>

    <!-- 接收端列表 -->
    <div class="receiver-list-section">
      <!-- 学生接收端（按学生分组） -->
      <div
        v-for="group in studentGroups"
        :key="group.studentId"
        class="receiver-group"
      >
        <div class="group-header" @click="toggleGroup(group.studentId)">
          <div class="group-info">
            <span class="group-icon">👤</span>
            <span class="group-name">{{ group.studentName }}</span>
            <el-tag size="small" :type="getNetworkQualityType(group.networkQuality)">
              {{ group.networkQuality || 'unknown' }}
            </el-tag>
          </div>
          <el-icon class="group-toggle-icon" :class="{ expanded: !collapsedGroups[group.studentId] }">
            <ArrowDown />
          </el-icon>
        </div>

        <div v-show="!collapsedGroups[group.studentId]" class="group-items">
          <div
            v-for="receiver in group.receivers"
            :key="receiver.id"
            class="receiver-item"
            :class="{ active: receiver.isStreaming, offline: receiver.status === 'offline' }"
          >
            <div class="receiver-info">
              <div class="receiver-name-row">
                <span class="receiver-type-icon">{{ getTypeIcon(receiver.subType) }}</span>
                <span class="receiver-name">{{ receiver.name }}</span>
                <el-tag
                  size="small"
                  :type="receiver.isStreaming ? 'success' : 'info'"
                >
                  {{ receiver.isStreaming ? '推流中' : '空闲' }}
                </el-tag>
              </div>
              <div v-if="receiver.stats" class="receiver-stats">
                <span>{{ receiver.stats.fps }} fps</span>
                <span>{{ formatBitrate(receiver.stats.bitrate) }}</span>
                <span>{{ receiver.stats.frameCount }} 帧</span>
              </div>
            </div>

            <!-- 信号源绑定 -->
            <div class="receiver-binding">
              <el-select
                v-model="receiverSourceMap[receiver.id]"
                placeholder="选择信号源"
                size="small"
                :disabled="receiver.isStreaming"
                class="source-select"
                @change="(val) => onSourceChange(receiver.id, val)"
              >
                <el-option
                  v-for="src in streamableSources"
                  :key="src.id"
                  :label="src.name"
                  :value="src.id"
                />
              </el-select>
            </div>

            <!-- 操作按钮 -->
            <div class="receiver-actions">
              <el-button
                :type="receiver.isStreaming ? 'danger' : 'primary'"
                size="small"
                :disabled="!receiverSourceMap[receiver.id]"
                @click="toggleStream(receiver)"
              >
                {{ receiver.isStreaming ? '停止' : '推流' }}
              </el-button>
            </div>
          </div>
        </div>
      </div>

      <!-- 通用接收端 -->
      <div v-if="genericReceivers.length > 0" class="receiver-group">
        <div class="group-header generic-header">
          <div class="group-info">
            <span class="group-icon">🔌</span>
            <span class="group-name">通用接收端</span>
            <span class="group-count">{{ genericReceivers.length }}</span>
          </div>
        </div>
        <div class="group-items">
          <div
            v-for="receiver in genericReceivers"
            :key="receiver.id"
            class="receiver-item"
            :class="{ active: receiver.isStreaming }"
          >
            <div class="receiver-info">
              <div class="receiver-name-row">
                <span class="receiver-type-icon">{{ getTypeIcon(receiver.type) }}</span>
                <span class="receiver-name">{{ receiver.name }}</span>
                <el-tag
                  size="small"
                  :type="receiver.isStreaming ? 'success' : 'info'"
                >
                  {{ receiver.isStreaming ? '推流中' : '空闲' }}
                </el-tag>
              </div>
              <div class="receiver-url">{{ receiver.url }}</div>
              <div v-if="receiver.stats" class="receiver-stats">
                <span>{{ receiver.stats.fps }} fps</span>
                <span>{{ formatBitrate(receiver.stats.bitrate) }}</span>
                <span>{{ receiver.stats.frameCount }} 帧</span>
              </div>
            </div>

            <div class="receiver-binding">
              <el-select
                v-model="receiverSourceMap[receiver.id]"
                placeholder="选择信号源"
                size="small"
                :disabled="receiver.isStreaming"
                class="source-select"
                @change="(val) => onSourceChange(receiver.id, val)"
              >
                <el-option
                  v-for="src in streamableSources"
                  :key="src.id"
                  :label="src.name"
                  :value="src.id"
                />
              </el-select>
            </div>

            <div class="receiver-actions">
              <el-button
                :type="receiver.isStreaming ? 'danger' : 'primary'"
                size="small"
                :disabled="!receiverSourceMap[receiver.id]"
                @click="toggleStream(receiver)"
              >
                {{ receiver.isStreaming ? '停止' : '推流' }}
              </el-button>
              <el-button
                link
                type="danger"
                size="small"
                :disabled="receiver.isStreaming"
                @click="removeGenericReceiver(receiver.id)"
              >
                删除
              </el-button>
            </div>
          </div>
        </div>
      </div>

      <!-- 空状态 -->
      <div v-if="allReceivers.length === 0" class="empty-state">
        <div class="empty-icon">📡</div>
        <p>暂无接收端</p>
        <p class="empty-hint">
          学生登录后将自动出现学生接收端<br>
          或手动添加通用接收端
        </p>
      </div>
    </div>

    <!-- 底部批量操作 -->
    <div v-if="allReceivers.length > 0" class="batch-actions">
      <el-button
        size="small"
        type="primary"
        :disabled="allReceivers.length === 0"
        @click="startAllStreams"
      >
        全部推流
      </el-button>
      <el-button
        size="small"
        type="danger"
        :disabled="streamingCount === 0"
        @click="stopAllStreams"
      >
        全部停止
      </el-button>
      <el-button
        size="small"
        @click="copyAllUrls"
        :disabled="allReceivers.length === 0"
      >
        复制拉流地址
      </el-button>
    </div>

    <!-- 添加通用接收端弹窗 -->
    <el-dialog
      v-model="showAddDialog"
      title="添加通用接收端"
      width="400px"
      class="receiver-dialog"
    >
      <div class="receiver-form">
        <div class="form-row">
          <label>名称</label>
          <el-input v-model="newReceiver.name" placeholder="如：会议室大屏" />
        </div>
        <div class="form-row">
          <label>推流地址</label>
          <el-input
            v-model="newReceiver.url"
            placeholder="ws://192.168.1.100:8080（留空则使用本地服务）"
          />
        </div>
        <div class="form-row">
          <label>传输方式</label>
          <el-select v-model="newReceiver.type">
            <el-option label="WebSocket (低延迟)" value="websocket" />
            <el-option label="MJPEG HTTP (兼容性好)" value="mjpeg" />
          </el-select>
        </div>
        <div class="form-row">
          <label>画质</label>
          <el-select v-model="newReceiver.quality">
            <el-option label="高清 (1280x720, 30fps)" value="high" />
            <el-option label="标清 (640x480, 20fps)" value="medium" />
            <el-option label="流畅 (480x360, 15fps)" value="low" />
          </el-select>
        </div>
      </div>
      <template #footer>
        <el-button @click="showAddDialog = false">取消</el-button>
        <el-button type="primary" @click="addGenericReceiver">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { ArrowDown } from '@element-plus/icons-vue'
import { useReceiverStore } from '@/stores/receiverStore'
import { useSourceStore } from '@/stores'
import { ElMessage } from 'element-plus'

const receiverStore = useReceiverStore()
const sourceStore = useSourceStore()

// ==================== 数据 ====================

const allReceivers = computed(() => receiverStore.allReceivers)
const genericReceivers = computed(() => receiverStore.allReceivers.filter(r => r.isGeneric))
const streamingCount = computed(() => receiverStore.streamingCount)

// 按学生分组的接收端
const studentGroups = computed(() => {
  const groups = {}
  for (const r of allReceivers.value) {
    if (!r.studentId) continue
    if (!groups[r.studentId]) {
      groups[r.studentId] = {
        studentId: r.studentId,
        studentName: r.studentName,
        networkQuality: r.networkQuality,
        receivers: []
      }
    }
    groups[r.studentId].receivers.push(r)
  }
  return Object.values(groups)
})

// 可推流的信号源
const streamableSources = computed(() => {
  return sourceStore.sources.filter(s =>
    ['camera', 'localCamera', 'networkCamera', 'network', 'rtsp', 'onvif', 'screen', 'video'].includes(s.type)
  )
})

// 接收端ID -> 信号源ID 的映射（本地状态）
const receiverSourceMap = ref({})

// 分组折叠状态
const collapsedGroups = ref({})

const toggleGroup = (studentId) => {
  collapsedGroups.value[studentId] = !collapsedGroups.value[studentId]
}

// ==================== 辅助函数 ====================

const getNetworkQualityType = (quality) => {
  const map = { excellent: 'success', good: 'success', poor: 'warning', offline: 'danger' }
  return map[quality] || 'info'
}

const getTypeIcon = (type) => {
  const map = { camera: '📷', remoteDesktop: '🖥️', websocket: '🌐', mjpeg: '📡', student: '👤' }
  return map[type] || '📡'
}

const formatBitrate = (kbps) => {
  if (!kbps) return '0 kbps'
  if (kbps < 1000) return kbps + ' kbps'
  return (kbps / 1000).toFixed(1) + ' Mbps'
}

// ==================== 推流管理（与 VideoMatrixPanel 共享逻辑） ====================

// 推流管理器 Map
const streamManagers = new Map()

const QUALITY_CONFIG = {
  high: { width: 1280, height: 720, fps: 30, jpegQuality: 0.8 },
  medium: { width: 640, height: 480, fps: 20, jpegQuality: 0.7 },
  low: { width: 480, height: 360, fps: 15, jpegQuality: 0.6 }
}

const getVideoElementForSource = (sourceId) => {
  const grid = document.querySelector('.video-grid')
  if (grid) {
    const item = grid.querySelector(`.video-item[data-source-id="${sourceId}"]`)
    if (item) {
      const video = item.querySelector('video')
      if (video && video.readyState >= 2 && video.videoWidth > 0) return video
    }
  }
  const previewVideo = document.querySelector(`.source-preview-item[data-source-id="${sourceId}"] video`)
  if (previewVideo && previewVideo.readyState >= 2 && previewVideo.videoWidth > 0) return previewVideo
  return null
}

class StreamManager {
  constructor(receiver) {
    this.receiver = receiver
    this.canvas = document.createElement('canvas')
    this.ctx = this.canvas.getContext('2d', { willReadFrequency: true })
    this.ws = null
    this.frameTimer = null
    this.stats = { fps: 0, bitrate: 0, frameCount: 0 }
    this.lastStatsUpdate = 0
    this.totalBytes = 0
    this.frameTimes = []
    this.isRunning = false
  }

  async start() {
    const config = QUALITY_CONFIG[this.receiver.quality || 'medium']
    this.canvas.width = config.width
    this.canvas.height = config.height
    const sourceId = receiverSourceMap.value[this.receiver.id]
    const video = getVideoElementForSource(sourceId)
    if (!video) {
      throw new Error('无法获取信号源视频画面')
    }
    this.videoEl = video
    this.config = config
    this.isRunning = true
    const streamId = `matrix_${this.receiver.id}`
    const wsUrl = this.receiver.url && this.receiver.url.startsWith('ws://')
      ? `${this.receiver.url}/matrix/${streamId}`
      : `ws://127.0.0.1:8080/matrix/${streamId}`
    try {
      this.ws = new WebSocket(wsUrl)
      this.ws.binaryType = 'arraybuffer'
      this.ws.onopen = () => {
        this.ws.send(JSON.stringify({
          type: 'init', streamId, width: config.width, height: config.height, fps: config.fps,
          sourceId, receiverName: this.receiver.name
        }))
        this.startFrameLoop()
      }
      this.ws.onerror = () => this.startHttpPush(streamId)
      this.ws.onclose = () => this.stop()
    } catch {
      this.startHttpPush(streamId)
    }
  }

  startHttpPush(streamId) {
    this.httpUrl = `http://127.0.0.1:8080/api/matrix/push/${streamId}`
    this.streamId = streamId
    this.startFrameLoop()
  }

  startFrameLoop() {
    if (this.frameTimer) clearInterval(this.frameTimer)
    const interval = 1000 / this.config.fps
    this.frameTimer = setInterval(() => this.captureAndPush(), interval)
  }

  async captureAndPush() {
    if (!this.isRunning) return
    const sourceId = receiverSourceMap.value[this.receiver.id]
    const video = getVideoElementForSource(sourceId)
    if (!video || video.readyState < 2 || video.videoWidth === 0) {
      this.ctx.fillStyle = '#000'
      this.ctx.fillRect(0, 0, this.canvas.width, this.canvas.height)
      this.ctx.fillStyle = '#666'
      this.ctx.font = '14px sans-serif'
      this.ctx.textAlign = 'center'
      this.ctx.fillText('信号中断', this.canvas.width / 2, this.canvas.height / 2)
    } else {
      try { this.ctx.drawImage(video, 0, 0, this.canvas.width, this.canvas.height) } catch { return }
    }
    try {
      const blob = await new Promise(resolve => {
        this.canvas.toBlob(resolve, 'image/jpeg', this.config.jpegQuality)
      })
      if (!blob) return
      const now = Date.now()
      this.frameTimes.push(now)
      this.frameTimes = this.frameTimes.filter(t => now - t < 1000)
      this.totalBytes += blob.size
      this.stats.frameCount++
      if (now - this.lastStatsUpdate > 1000) {
        this.stats.fps = this.frameTimes.length
        this.stats.bitrate = Math.round(this.totalBytes * 8 / 1000)
        this.totalBytes = 0
        this.lastStatsUpdate = now
      }
      if (this.ws && this.ws.readyState === WebSocket.OPEN) {
        this.ws.send(blob)
      } else if (this.httpUrl) {
        this.pushHttpFrame(blob)
      }
    } catch {}
  }

  async pushHttpFrame(blob) {
    try {
      const formData = new FormData()
      formData.append('frame', blob)
      formData.append('streamId', this.streamId)
      formData.append('timestamp', Date.now().toString())
      await fetch(this.httpUrl, { method: 'POST', body: formData })
    } catch {}
  }

  stop() {
    this.isRunning = false
    if (this.frameTimer) { clearInterval(this.frameTimer); this.frameTimer = null }
    if (this.ws) {
      try { if (this.ws.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify({ type: 'stop' })); this.ws.close() } catch {}
      this.ws = null
    }
    this.stats = { fps: 0, bitrate: 0, frameCount: 0 }
  }

  getStreamUrl() {
    const streamId = `matrix_${this.receiver.id}`
    const baseUrl = this.receiver.url && this.receiver.url.startsWith('http')
      ? this.receiver.url
      : 'http://127.0.0.1:8080'
    return `${baseUrl}/api/matrix/stream/${streamId}`
  }
}

// ==================== 操作 ====================

const toggleStream = async (receiver) => {
  if (receiver.isStreaming) {
    const manager = streamManagers.get(receiver.id)
    if (manager) { manager.stop(); streamManagers.delete(receiver.id) }
    receiverStore.setReceiverStreaming(receiver.id, false)
    ElMessage.info(`已停止推流: ${receiver.name}`)
  } else {
    const sourceId = receiverSourceMap.value[receiver.id]
    if (!sourceId) {
      ElMessage.warning('请先选择信号源')
      return
    }
    try {
      const manager = new StreamManager(receiver)
      await manager.start()
      streamManagers.set(receiver.id, manager)
      receiverStore.setReceiverStreaming(receiver.id, true)
      startStatsUpdate()
      ElMessage.success(`已开始推流: ${receiver.name}`)
    } catch (err) {
      ElMessage.error(`推流失败: ${err.message}`)
    }
  }
}

let statsTimer = null
const startStatsUpdate = () => {
  if (statsTimer) return
  statsTimer = setInterval(() => {
    streamManagers.forEach((manager, id) => {
      const receiver = allReceivers.value.find(r => r.id === id)
      if (receiver && receiver.isStreaming) {
        receiverStore.setReceiverStats(id, { ...manager.stats })
      }
    })
    if (streamingCount.value === 0) {
      clearInterval(statsTimer)
      statsTimer = null
    }
  }, 1000)
}

const startAllStreams = async () => {
  let success = 0, fail = 0
  for (const receiver of allReceivers.value) {
    if (!receiver.isStreaming && receiverSourceMap.value[receiver.id]) {
      try {
        const manager = new StreamManager(receiver)
        await manager.start()
        streamManagers.set(receiver.id, manager)
        receiverStore.setReceiverStreaming(receiver.id, true)
        success++
      } catch { fail++ }
    }
  }
  startStatsUpdate()
  ElMessage.success(`已启动 ${success} 路推流${fail > 0 ? `，${fail} 路失败` : ''}`)
}

const stopAllStreams = () => {
  let count = 0
  streamManagers.forEach((manager, id) => {
    manager.stop()
    receiverStore.setReceiverStreaming(id, false)
    count++
  })
  streamManagers.clear()
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null }
  ElMessage.info(`已停止 ${count} 路推流`)
}

const copyAllUrls = async () => {
  const urls = allReceivers.value.map(r => {
    const manager = streamManagers.get(r.id)
    return `${r.name}: ${manager ? manager.getStreamUrl() : `http://127.0.0.1:8080/api/matrix/stream/matrix_${r.id}`}`
  })
  try {
    await navigator.clipboard.writeText(urls.join('\n'))
    ElMessage.success('拉流地址已复制')
  } catch { ElMessage.warning('复制失败') }
}

const onSourceChange = (receiverId, sourceId) => {
  receiverStore.setReceiverSource(receiverId, sourceId)
}

// ==================== 添加通用接收端 ====================

const showAddDialog = ref(false)
const newReceiver = ref({ name: '', url: '', type: 'websocket', quality: 'medium' })

const addGenericReceiver = () => {
  const name = newReceiver.value.name.trim()
  if (!name) { ElMessage.warning('请输入名称'); return }
  receiverStore.addGenericReceiver({
    name,
    url: newReceiver.value.url,
    type: newReceiver.value.type,
    quality: newReceiver.value.quality
  })
  showAddDialog.value = false
  newReceiver.value = { name: '', url: '', type: 'websocket', quality: 'medium' }
  ElMessage.success('已添加通用接收端')
}

const removeGenericReceiver = (id) => {
  receiverStore.removeGenericReceiver(id)
  ElMessage.success('已删除')
}

// ==================== 生命周期 ====================

onMounted(() => {
  // 恢复本地 signal-source 绑定
  try {
    const saved = localStorage.getItem('receiver-source-map')
    if (saved) receiverSourceMap.value = JSON.parse(saved)
  } catch {}
})

onUnmounted(() => {
  streamManagers.forEach(m => m.stop())
  streamManagers.clear()
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null }
  localStorage.setItem('receiver-source-map', JSON.stringify(receiverSourceMap.value))
})
</script>

<style lang="scss" scoped>
$bg-panel: #181A20;
$bg-row: #1E2128;
$bg-row-hover: #252830;
$bg-active: rgba(59, 130, 246, 0.08);
$border-active: #3B82F6;
$text-primary: #E2E8F0;
$text-secondary: #94A3B8;
$text-hint: #64748B;
$divider: #2A2E35;
$success: #10B981;
$danger: #EF4444;

.receivers-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  overflow: hidden;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 12px;
  border-bottom: 1px solid $divider;
  flex-shrink: 0;

  .header-stats {
    display: flex;
    gap: 16px;

    .stat-item {
      display: flex;
      flex-direction: column;
      gap: 2px;

      .stat-label {
        font-size: 10px;
        color: $text-hint;
      }

      .stat-value {
        font-size: 14px;
        color: $text-primary;
        font-weight: 600;

        &.streaming {
          color: $success;
        }
      }
    }
  }
}

.receiver-list-section {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
}

.receiver-group {
  margin-bottom: 8px;

  .group-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 10px;
    background: $bg-row;
    border-radius: 6px 6px 0 0;
    cursor: pointer;
    user-select: none;
    transition: background 0.15s;

    &:hover {
      background: $bg-row-hover;
    }

    &.generic-header {
      border-radius: 6px;
    }

    .group-info {
      display: flex;
      align-items: center;
      gap: 6px;

      .group-icon {
        font-size: 14px;
      }

      .group-name {
        font-size: 12px;
        color: $text-primary;
        font-weight: 500;
      }

      .group-count {
        font-size: 10px;
        color: $text-hint;
        background: rgba(148, 163, 184, 0.1);
        padding: 1px 6px;
        border-radius: 8px;
      }
    }

    .group-toggle-icon {
      color: $text-hint;
      font-size: 12px;
      transition: transform 0.2s;

      &.expanded {
        transform: rotate(180deg);
      }
    }
  }

  .group-items {
    padding: 4px;
    background: rgba(30, 33, 40, 0.5);
    border-radius: 0 0 6px 6px;
  }
}

.receiver-item {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 8px 10px;
  background: $bg-row;
  border: 1.5px solid transparent;
  border-radius: 4px;
  margin-bottom: 4px;
  transition: all 0.15s;

  &:hover {
    background: $bg-row-hover;
  }

  &.active {
    border-color: $success;
    background: rgba(16, 185, 129, 0.05);
  }

  &.offline {
    opacity: 0.5;
  }

  .receiver-info {
    .receiver-name-row {
      display: flex;
      align-items: center;
      gap: 6px;
      margin-bottom: 2px;

      .receiver-type-icon {
        font-size: 12px;
      }

      .receiver-name {
        font-size: 12px;
        color: $text-primary;
        flex: 1;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }
    }

    .receiver-stats {
      display: flex;
      gap: 10px;
      margin-top: 4px;

      span {
        font-size: 10px;
        color: $border-active;
      }
    }

    .receiver-url {
      font-size: 10px;
      color: $text-hint;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }

  .receiver-binding {
    .source-select {
      width: 100%;
    }
  }

  .receiver-actions {
    display: flex;
    gap: 6px;
    justify-content: flex-end;
  }
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 40px 20px;
  text-align: center;

  .empty-icon {
    font-size: 36px;
    margin-bottom: 12px;
    opacity: 0.5;
  }

  p {
    font-size: 13px;
    color: $text-secondary;
    margin: 0;

    &.empty-hint {
      font-size: 11px;
      color: $text-hint;
      margin-top: 8px;
      line-height: 1.5;
    }
  }
}

.batch-actions {
  display: flex;
  gap: 8px;
  padding: 10px 12px;
  border-top: 1px solid $divider;
  flex-shrink: 0;
}

.receiver-form {
  display: flex;
  flex-direction: column;
  gap: 14px;

  .form-row {
    display: flex;
    flex-direction: column;
    gap: 5px;

    label {
      font-size: 12px;
      color: $text-secondary;
    }
  }
}

:deep(.receiver-dialog) {
  .el-dialog__header {
    background: $bg-panel;
    border-bottom: 1px solid $divider;

    .el-dialog__title {
      color: $text-primary;
      font-size: 14px;
    }
  }

  .el-dialog__body {
    background: $bg-panel;
    padding: 16px 20px;
  }

  .el-dialog__footer {
    background: $bg-panel;
    border-top: 1px solid $divider;
    padding: 10px 20px;
  }

  .el-input__wrapper, .el-select .el-input__wrapper {
    background: $bg-row;
    box-shadow: 0 0 0 1px $divider inset;

    .el-input__inner {
      color: $text-primary;
    }
  }
}
</style>
