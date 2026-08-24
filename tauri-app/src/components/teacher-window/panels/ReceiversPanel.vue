<template>
  <div class="receivers-panel" @contextmenu.prevent>
    <!-- 顶部统计 -->
    <div class="panel-header">
      <div class="header-stats">
        <div class="stat-item">
          <span class="stat-value">{{ allReceivers.length }}</span>
          <span class="stat-label">接收端</span>
        </div>
        <div class="stat-item">
          <span class="stat-value streaming">{{ streamingCount }}</span>
          <span class="stat-label">推流中</span>
        </div>
        <div class="stat-item">
          <span class="stat-value student">{{ studentCount }}</span>
          <span class="stat-label">学生</span>
        </div>
      </div>
      <el-button link type="primary" size="small" @click="showAddDialog = true">
        + 添加
      </el-button>
    </div>

    <!-- 筛选标签 -->
    <div class="filter-tabs">
      <button
        v-for="tab in filterTabs"
        :key="tab.key"
        class="filter-tab"
        :class="{ active: currentFilter === tab.key }"
        @click="currentFilter = tab.key"
      >
        {{ tab.label }}
        <span v-if="tab.count !== undefined" class="tab-count">{{ tab.count }}</span>
      </button>
    </div>

    <!-- 接收端列表（扁平） -->
    <div class="receiver-list">
      <div
        v-for="receiver in filteredReceivers"
        :key="receiver.id"
        class="receiver-item"
        :class="{
          active: receiver.isStreaming,
          offline: receiver.status === 'offline',
          student: receiver.isStudent
        }"
      >
        <!-- 左侧标识区 -->
        <div class="receiver-badge">
          <span class="badge-icon">{{ receiver.isStudent ? '👤' : '📡' }}</span>
          <div v-if="receiver.isStudent" class="student-caps">
            <span v-if="receiver.capabilities?.camera" title="摄像头" class="cap">📷</span>
            <span v-if="receiver.capabilities?.remoteDesktop" title="远程桌面" class="cap">🖥️</span>
            <span v-if="receiver.handRaised" title="举手" class="cap raised">✋</span>
          </div>
        </div>

        <!-- 信息区 -->
        <div class="receiver-main">
          <div class="receiver-name-row">
            <span class="name">{{ receiver.name }}</span>
            <el-tag size="small" :type="receiver.isStreaming ? 'success' : 'info'">
              {{ receiver.isStreaming ? '推流中' : '空闲' }}
            </el-tag>
          </div>

          <!-- 学生特有信息 -->
          <div v-if="receiver.isStudent" class="student-info">
            <el-tag size="small" :type="getNetworkType(receiver.networkQuality)">
              {{ receiver.networkQuality || '未知' }}
            </el-tag>
            <span v-if="receiver.joinTime" class="join-time">
              {{ formatJoinTime(receiver.joinTime) }}
            </span>
          </div>

          <!-- 通用接收端信息 -->
          <div v-else class="generic-info">
            <span class="type">{{ receiver.type }}</span>
            <span v-if="receiver.url" class="url">{{ receiver.url }}</span>
          </div>

          <!-- 推流统计 -->
          <div v-if="receiver.stats" class="stats-row">
            <span>{{ receiver.stats.fps }} fps</span>
            <span>{{ formatBitrate(receiver.stats.bitrate) }}</span>
            <span>{{ receiver.stats.frameCount }} 帧</span>
          </div>
        </div>

        <!-- 操作区 -->
        <div class="receiver-ops">
          <!-- 信号源选择 -->
          <el-select
            v-model="sourceBindings[receiver.id]"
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

          <div class="action-btns">
            <el-button
              :type="receiver.isStreaming ? 'danger' : 'primary'"
              size="small"
              :disabled="!sourceBindings[receiver.id]"
              @click="toggleStream(receiver)"
            >
              {{ receiver.isStreaming ? '停止' : '推流' }}
            </el-button>

            <!-- 学生特有高级操作 -->
            <template v-if="receiver.isStudent">
              <el-button
                v-if="receiver.capabilities?.remoteDesktop"
                link
                size="small"
                :disabled="!receiver.online"
                @click="openRemoteDesktop(receiver)"
                title="远程桌面"
              >
                <el-icon><Monitor /></el-icon>
              </el-button>
              <el-button
                v-if="receiver.capabilities?.camera"
                link
                size="small"
                :disabled="!receiver.online"
                @click="viewCamera(receiver)"
                title="查看摄像头"
              >
                <el-icon><VideoCamera /></el-icon>
              </el-button>
            </template>

            <!-- 通用接收端删除 -->
            <el-button
              v-if="!receiver.isStudent"
              link
              type="danger"
              size="small"
              :disabled="receiver.isStreaming"
              @click="removeGeneric(receiver.id)"
              title="删除"
            >
              <el-icon><Delete /></el-icon>
            </el-button>
          </div>
        </div>
      </div>

      <!-- 空状态 -->
      <div v-if="filteredReceivers.length === 0" class="empty-state">
        <div class="empty-icon">📡</div>
        <p>{{ emptyText }}</p>
      </div>
    </div>

    <!-- 底部批量操作 -->
    <div v-if="allReceivers.length > 0" class="batch-bar">
      <el-button size="small" type="primary" @click="startAll">
        全部推流
      </el-button>
      <el-button size="small" type="danger" @click="stopAll">
        全部停止
      </el-button>
      <el-button size="small" @click="copyUrls">
        复制地址
      </el-button>
    </div>

    <!-- 添加弹窗 -->
    <el-dialog v-model="showAddDialog" title="添加接收端" width="380px" class="receiver-dialog">
      <div class="form-body">
        <div class="form-row">
          <label>名称</label>
          <el-input v-model="newReceiver.name" placeholder="如：会议室大屏" />
        </div>
        <div class="form-row">
          <label>推流地址</label>
          <el-input v-model="newReceiver.url" placeholder="ws://192.168.1.100:8080" />
        </div>
        <div class="form-row">
          <label>传输方式</label>
          <el-select v-model="newReceiver.type">
            <el-option label="WebSocket" value="websocket" />
            <el-option label="MJPEG HTTP" value="mjpeg" />
          </el-select>
        </div>
        <div class="form-row">
          <label>画质</label>
          <el-select v-model="newReceiver.quality">
            <el-option label="高清 (1280x720)" value="high" />
            <el-option label="标清 (640x480)" value="medium" />
            <el-option label="流畅 (480x360)" value="low" />
          </el-select>
        </div>
      </div>
      <template #footer>
        <el-button @click="showAddDialog = false">取消</el-button>
        <el-button type="primary" @click="addReceiver">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { Monitor, VideoCamera, Delete } from '@element-plus/icons-vue'
import { useReceiverStore } from '@/stores/receiverStore'
import { useSourceStore } from '@/stores'
import { ElMessage } from 'element-plus'

const receiverStore = useReceiverStore()
const sourceStore = useSourceStore()

// ==================== 数据 ====================

const allReceivers = computed(() => receiverStore.allReceivers)
const streamingCount = computed(() => receiverStore.streamingCount)
const studentCount = computed(() => receiverStore.studentCount)
const genericCount = computed(() => receiverStore.genericCount)

// 筛选
const currentFilter = ref('all')
const filterTabs = computed(() => [
  { key: 'all', label: '全部', count: allReceivers.value.length },
  { key: 'student', label: '学生', count: studentCount.value },
  { key: 'generic', label: '通用', count: genericCount.value },
  { key: 'streaming', label: '推流中', count: streamingCount.value }
])

const filteredReceivers = computed(() => {
  switch (currentFilter.value) {
    case 'student': return allReceivers.value.filter(r => r.isStudent)
    case 'generic': return allReceivers.value.filter(r => r.isGeneric)
    case 'streaming': return allReceivers.value.filter(r => r.isStreaming)
    default: return allReceivers.value
  }
})

const emptyText = computed(() => {
  const map = { all: '暂无接收端', student: '暂无学生', generic: '暂无通用接收端', streaming: '暂无推流' }
  return map[currentFilter.value] || '暂无'
})

// 信号源绑定
const sourceBindings = ref({})
const streamableSources = computed(() =>
  sourceStore.sources.filter(s => ['camera','localCamera','networkCamera','network','rtsp','onvif','screen','video'].includes(s.type))
)

// ==================== 推流（复用 VideoMatrix 逻辑） ====================

const streamManagers = new Map()
const QUALITY = { high: {w:1280,h:720,fps:30,q:0.8}, medium: {w:640,h:480,fps:20,q:0.7}, low: {w:480,h:360,fps:15,q:0.6} }

const getVideoEl = (sourceId) => {
  const grid = document.querySelector('.video-grid')
  if (grid) {
    const item = grid.querySelector(`.video-item[data-source-id="${sourceId}"]`)
    const video = item?.querySelector('video')
    if (video?.readyState >= 2 && video.videoWidth > 0) return video
  }
  const pv = document.querySelector(`.source-preview-item[data-source-id="${sourceId}"] video`)
  if (pv?.readyState >= 2 && pv.videoWidth > 0) return pv
  return null
}

class StreamMgr {
  constructor(receiver) {
    this.rcv = receiver
    this.cvs = document.createElement('canvas')
    this.ctx = this.cvs.getContext('2d')
    this.ws = null
    this.timer = null
    this.stats = { fps:0, bitrate:0, frameCount:0 }
    this.lastUpd = 0
    this.bytes = 0
    this.frames = []
    this.run = false
  }
  async start() {
    const cfg = QUALITY[this.rcv.quality || 'medium']
    this.cvs.width = cfg.w; this.cvs.height = cfg.h
    const sid = sourceBindings.value[this.rcv.id]
    const video = getVideoEl(sid)
    if (!video) throw new Error('无法获取信号源')
    this.video = video; this.cfg = cfg; this.run = true
    const streamId = `matrix_${this.rcv.id}`
    const url = this.rcv.url?.startsWith('ws://') ? `${this.rcv.url}/matrix/${streamId}` : `ws://127.0.0.1:8080/matrix/${streamId}`
    try {
      this.ws = new WebSocket(url)
      this.ws.binaryType = 'arraybuffer'
      this.ws.onopen = () => {
        this.ws.send(JSON.stringify({ type:'init', streamId, width:cfg.w, height:cfg.h, fps:cfg.fps, sourceId:sid, receiverName:this.rcv.name }))
        this.loop()
      }
      this.ws.onerror = () => this.httpPush(streamId)
      this.ws.onclose = () => this.stop()
    } catch { this.httpPush(streamId) }
  }
  httpPush(streamId) {
    this.http = `http://127.0.0.1:8080/api/matrix/push/${streamId}`
    this.sid = streamId
    this.loop()
  }
  loop() {
    if (this.timer) clearInterval(this.timer)
    this.timer = setInterval(() => this.capture(), 1000 / this.cfg.fps)
  }
  async capture() {
    if (!this.run) return
    const sid = sourceBindings.value[this.rcv.id]
    const video = getVideoEl(sid)
    if (!video || video.readyState < 2) {
      this.ctx.fillStyle = '#000'
      this.ctx.fillRect(0, 0, this.cvs.width, this.cvs.height)
      this.ctx.fillStyle = '#666'
      this.ctx.textAlign = 'center'
      this.ctx.fillText('信号中断', this.cvs.width/2, this.cvs.height/2)
    } else {
      try { this.ctx.drawImage(video, 0, 0, this.cvs.width, this.cvs.height) } catch { return }
    }
    try {
      const blob = await new Promise(r => this.cvs.toBlob(r, 'image/jpeg', this.cfg.q))
      if (!blob) return
      const now = Date.now()
      this.frames.push(now)
      this.frames = this.frames.filter(t => now - t < 1000)
      this.bytes += blob.size
      this.stats.frameCount++
      if (now - this.lastUpd > 1000) {
        this.stats.fps = this.frames.length
        this.stats.bitrate = Math.round(this.bytes * 8 / 1000)
        this.bytes = 0; this.lastUpd = now
      }
      if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(blob)
      else if (this.http) {
        const fd = new FormData()
        fd.append('frame', blob); fd.append('streamId', this.sid); fd.append('timestamp', now.toString())
        fetch(this.http, { method:'POST', body: fd }).catch(()=>{})
      }
    } catch {}
  }
  stop() {
    this.run = false
    if (this.timer) { clearInterval(this.timer); this.timer = null }
    if (this.ws) { try { this.ws.close() } catch {} this.ws = null }
    this.stats = { fps:0, bitrate:0, frameCount:0 }
  }
  getUrl() {
    const streamId = `matrix_${this.rcv.id}`
    const base = this.rcv.url?.startsWith('http') ? this.rcv.url : 'http://127.0.0.1:8080'
    return `${base}/api/matrix/stream/${streamId}`
  }
}

const toggleStream = async (receiver) => {
  if (receiver.isStreaming) {
    const m = streamManagers.get(receiver.id)
    if (m) { m.stop(); streamManagers.delete(receiver.id) }
    receiverStore.setReceiverStreaming(receiver.id, false)
    ElMessage.info(`已停止: ${receiver.name}`)
  } else {
    if (!sourceBindings.value[receiver.id]) { ElMessage.warning('请先选择信号源'); return }
    try {
      const m = new StreamMgr(receiver)
      await m.start()
      streamManagers.set(receiver.id, m)
      receiverStore.setReceiverStreaming(receiver.id, true)
      startStats()
      ElMessage.success(`已开始: ${receiver.name}`)
    } catch (e) { ElMessage.error(`失败: ${e.message}`) }
  }
}

let statsTimer = null
const startStats = () => {
  if (statsTimer) return
  statsTimer = setInterval(() => {
    streamManagers.forEach((m, id) => {
      const r = allReceivers.value.find(x => x.id === id)
      if (r?.isStreaming) receiverStore.setReceiverStats(id, { ...m.stats })
    })
    if (streamingCount.value === 0) { clearInterval(statsTimer); statsTimer = null }
  }, 1000)
}

const startAll = async () => {
  let ok = 0, fail = 0
  for (const r of allReceivers.value) {
    if (!r.isStreaming && sourceBindings.value[r.id]) {
      try {
        const m = new StreamMgr(r)
        await m.start()
        streamManagers.set(r.id, m)
        receiverStore.setReceiverStreaming(r.id, true)
        ok++
      } catch { fail++ }
    }
  }
  startStats()
  ElMessage.success(`启动 ${ok} 路${fail > 0 ? `，${fail} 路失败` : ''}`)
}

const stopAll = () => {
  let n = 0
  streamManagers.forEach((m, id) => { m.stop(); receiverStore.setReceiverStreaming(id, false); n++ })
  streamManagers.clear()
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null }
  ElMessage.info(`停止 ${n} 路`)
}

const copyUrls = async () => {
  const lines = allReceivers.value.map(r => {
    const m = streamManagers.get(r.id)
    return `${r.name}: ${m ? m.getUrl() : `http://127.0.0.1:8080/api/matrix/stream/matrix_${r.id}`}`
  })
  try { await navigator.clipboard.writeText(lines.join('\n')); ElMessage.success('已复制') }
  catch { ElMessage.warning('复制失败') }
}

const onSourceChange = (id, val) => receiverStore.setReceiverSource(id, val)

// ==================== 学生高级操作 ====================

const openRemoteDesktop = (receiver) => {
  window.dispatchEvent(new CustomEvent('open-remote-desktop', { detail: { studentId: receiver.studentId } }))
}
const viewCamera = (receiver) => {
  window.dispatchEvent(new CustomEvent('view-student-camera', { detail: { studentId: receiver.studentId } }))
}

// ==================== 辅助 ====================

const getNetworkType = (q) => ({ excellent:'success', good:'success', poor:'warning', offline:'danger' }[q] || 'info')
const formatBitrate = (kbps) => kbps < 1000 ? `${kbps} kbps` : `${(kbps/1000).toFixed(1)} Mbps`
const formatJoinTime = (t) => {
  if (!t) return ''
  const d = new Date(t)
  return `${d.getHours().toString().padStart(2,'0')}:${d.getMinutes().toString().padStart(2,'0')}`
}

// ==================== 添加接收端 ====================

const showAddDialog = ref(false)
const newReceiver = ref({ name:'', url:'', type:'websocket', quality:'medium' })
const addReceiver = () => {
  const name = newReceiver.value.name.trim()
  if (!name) { ElMessage.warning('请输入名称'); return }
  receiverStore.addGenericReceiver({ ...newReceiver.value, name })
  showAddDialog.value = false
  newReceiver.value = { name:'', url:'', type:'websocket', quality:'medium' }
  ElMessage.success('已添加')
}
const removeGeneric = (id) => {
  receiverStore.removeGenericReceiver(id)
  ElMessage.success('已删除')
}

// ==================== 生命周期 ====================

onMounted(() => {
  try {
    const saved = localStorage.getItem('receiver-source-map')
    if (saved) sourceBindings.value = JSON.parse(saved)
  } catch {}
})

onUnmounted(() => {
  streamManagers.forEach(m => m.stop())
  streamManagers.clear()
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null }
  localStorage.setItem('receiver-source-map', JSON.stringify(sourceBindings.value))
})
</script>

<style lang="scss" scoped>
$bg: #181A20;
$bg-row: #1E2128;
$bg-hover: #252830;
$border: #2A2E35;
$text: #E2E8F0;
$text2: #94A3B8;
$text3: #64748B;
$accent: #3B82F6;
$green: #10B981;
$red: #EF4444;

.receivers-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg;
  overflow: hidden;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 12px;
  border-bottom: 1px solid $border;
  flex-shrink: 0;

  .header-stats {
    display: flex;
    gap: 16px;

    .stat-item {
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 2px;

      .stat-value {
        font-size: 15px;
        font-weight: 600;
        color: $text;

        &.streaming { color: $green; }
        &.student { color: $accent; }
      }
      .stat-label {
        font-size: 10px;
        color: $text3;
      }
    }
  }
}

.filter-tabs {
  display: flex;
  gap: 4px;
  padding: 8px 12px;
  border-bottom: 1px solid $border;
  flex-shrink: 0;
  overflow-x: auto;

  .filter-tab {
    padding: 4px 10px;
    border-radius: 12px;
    border: none;
    background: transparent;
    color: $text2;
    font-size: 11px;
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
    display: flex;
    align-items: center;
    gap: 4px;

    .tab-count {
      font-size: 9px;
      background: rgba(148,163,184,0.12);
      padding: 1px 5px;
      border-radius: 8px;
    }

    &:hover { background: rgba(148,163,184,0.08); }
    &.active { background: rgba(59,130,246,0.15); color: $accent; }
  }
}

.receiver-list {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
}

.receiver-item {
  display: flex;
  gap: 10px;
  padding: 10px;
  background: $bg-row;
  border-radius: 6px;
  margin-bottom: 6px;
  border: 1.5px solid transparent;
  transition: all 0.15s;

  &:hover { background: $bg-hover; }
  &.active { border-color: $green; background: rgba($green,0.04); }
  &.offline { opacity: 0.4; }
  &.student { border-left: 3px solid $accent; }

  .receiver-badge {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;

    .badge-icon { font-size: 18px; }
    .student-caps {
      display: flex;
      gap: 2px;
      .cap { font-size: 10px; }
      .raised { animation: pulse 1s infinite; }
    }
  }

  .receiver-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;

    .receiver-name-row {
      display: flex;
      align-items: center;
      gap: 8px;

      .name {
        font-size: 13px;
        color: $text;
        font-weight: 500;
        flex: 1;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }
    }

    .student-info, .generic-info {
      display: flex;
      align-items: center;
      gap: 8px;
      font-size: 10px;
      color: $text3;

      .join-time { color: $text2; }
      .type { text-transform: uppercase; }
      .url { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 150px; }
    }

    .stats-row {
      display: flex;
      gap: 10px;
      font-size: 10px;
      color: $accent;
    }
  }

  .receiver-ops {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex-shrink: 0;

    .source-select { width: 140px; }
    .action-btns {
      display: flex;
      gap: 4px;
      justify-content: flex-end;
    }
  }
}

.empty-state {
  text-align: center;
  padding: 40px;
  .empty-icon { font-size: 32px; margin-bottom: 8px; opacity: 0.5; }
  p { font-size: 12px; color: $text2; }
}

.batch-bar {
  display: flex;
  gap: 8px;
  padding: 10px 12px;
  border-top: 1px solid $border;
  flex-shrink: 0;
}

.form-body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  .form-row {
    display: flex;
    flex-direction: column;
    gap: 5px;
    label { font-size: 12px; color: $text2; }
  }
}

:deep(.receiver-dialog) {
  .el-dialog__header { background: $bg; border-bottom: 1px solid $border; .el-dialog__title { color: $text; font-size: 14px; } }
  .el-dialog__body { background: $bg; }
  .el-dialog__footer { background: $bg; border-top: 1px solid $border; }
  .el-input__wrapper, .el-select .el-input__wrapper { background: $bg-row; box-shadow: 0 0 0 1px $border inset; .el-input__inner { color: $text; } }
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}
</style>
