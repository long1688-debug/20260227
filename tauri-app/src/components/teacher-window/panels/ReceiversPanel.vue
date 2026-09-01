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
          <span class="stat-value online">{{ onlineCount }}</span>
          <span class="stat-label">在线</span>
        </div>
        <div class="stat-item">
          <span class="stat-value streaming">{{ streamingCount }}</span>
          <span class="stat-label">推流中</span>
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

    <!-- 接收端列表 -->
    <div class="receiver-list">
      <div
        v-for="receiver in filteredReceivers"
        :key="receiver.id"
        class="receiver-item"
        :class="{
          active: receiver.isStreaming,
          offline: !receiver.connected && !receiver.isStudent,
          connecting: receiver.connecting,
          student: receiver.isStudent
        }"
      >
        <!-- 左侧标识 -->
        <div class="receiver-badge">
          <span class="badge-icon">{{ receiver.isStudent ? '👤' : '📡' }}</span>
          <div class="capability-icons">
            <span v-if="receiver.capabilities?.camera || receiver.cameraEnabled" title="摄像头" class="cap" :class="{ active: receiver.cameraEnabled }">📷</span>
            <span v-if="receiver.capabilities?.remoteDesktop || receiver.remoteDesktopEnabled" title="远程桌面" class="cap" :class="{ active: receiver.remoteDesktopEnabled }">🖥️</span>
            <span v-if="receiver.capabilities?.audio || receiver.audioEnabled" title="音频" class="cap" :class="{ active: receiver.audioEnabled }">🔊</span>
            <span v-if="receiver.handRaised" title="举手" class="cap raised">✋</span>
          </div>
        </div>

        <!-- 信息区 -->
        <div class="receiver-main">
          <div class="receiver-name-row">
            <span class="name">{{ receiver.name }}</span>
            <div class="status-tags">
              <el-tag v-if="receiver.isStreaming" size="small" type="success">推流中</el-tag>
              <el-tag v-else-if="receiver.isStudent && receiver.online" size="small" type="info">在线</el-tag>
              <el-tag v-else-if="!receiver.isStudent" :type="connectionTagType(receiver)" size="small">
                {{ connectionLabel(receiver) }}
              </el-tag>
            </div>
          </div>

          <!-- 连接信息 -->
          <div class="connection-info">
            <template v-if="receiver.isStudent">
              <el-tag size="small" :type="getNetworkType(receiver.networkQuality)">
                {{ receiver.networkQuality || '未知' }}
              </el-tag>
              <span v-if="receiver.joinTime" class="join-time">
                {{ formatJoinTime(receiver.joinTime) }} 加入
              </span>
            </template>
            <template v-else>
              <span class="teacher-ip">
                <template v-if="receiver.teacherIP">
                  📶 {{ receiver.teacherIP }}:8082
                </template>
                <template v-else>
                  ⚠️ 未配置教师IP
                </template>
              </span>
            </template>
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
            <!-- 推流按钮 -->
            <el-button
              :type="receiver.isStreaming ? 'danger' : 'primary'"
              size="small"
              :disabled="!sourceBindings[receiver.id]"
              @click="toggleStream(receiver)"
            >
              {{ receiver.isStreaming ? '停止' : '推流' }}
            </el-button>

            <!-- 连接按钮（仅通用接收端） -->
            <template v-if="!receiver.isStudent">
              <el-button
                v-if="!receiver.connected && !receiver.connecting"
                link
                size="small"
                type="success"
                :disabled="!receiver.teacherIP"
                @click="connectReceiver(receiver.id)"
                title="连接到教师端"
              >
                <el-icon><Connection /></el-icon>
              </el-button>
              <el-button
                v-else-if="receiver.connected"
                link
                size="small"
                type="danger"
                @click="disconnectReceiver(receiver.id)"
                title="断开连接"
              >
                <el-icon><CircleClose /></el-icon>
              </el-button>
              <el-button
                v-else-if="receiver.connecting"
                link
                size="small"
                loading
                title="连接中..."
              >
                <el-icon><Loading /></el-icon>
              </el-button>
            </template>

            <!-- 高级功能按钮 -->
            <el-button
              v-if="(receiver.capabilities?.remoteDesktop || receiver.remoteDesktopEnabled) && receiver.connected"
              link
              size="small"
              :type="receiver.remoteDesktopEnabled ? 'success' : ''"
              @click="toggleCapability(receiver, 'remoteDesktop')"
              title="远程桌面"
            >
              <el-icon><Monitor /></el-icon>
            </el-button>
            <el-button
              v-if="(receiver.capabilities?.camera || receiver.cameraEnabled) && receiver.connected"
              link
              size="small"
              :type="receiver.cameraEnabled ? 'success' : ''"
              @click="toggleCapability(receiver, 'camera')"
              title="摄像头"
            >
              <el-icon><VideoCamera /></el-icon>
            </el-button>
            <el-button
              v-if="(receiver.capabilities?.audio || receiver.audioEnabled) && receiver.connected"
              link
              size="small"
              :type="receiver.audioEnabled ? 'success' : ''"
              @click="toggleCapability(receiver, 'audio')"
              title="音频"
            >
              <el-icon><Microphone /></el-icon>
            </el-button>
            <el-button
              v-if="receiver.connected"
              link
              size="small"
              :type="receiver.handRaised ? 'warning' : ''"
              @click="toggleHandRaise(receiver)"
              title="举手"
            >
              ✋
            </el-button>

            <!-- 电源管理按钮 -->
            <el-dropdown trigger="click" @command="(cmd) => handlePowerAction(receiver, cmd)">
              <el-button
                link
                size="small"
                title="电源管理"
              >
                ⚡
              </el-button>
              <template #dropdown>
                <el-dropdown-menu>
                  <el-dropdown-item command="powerOn" :disabled="receiver.connected">
                    <span>🔌 远程开机</span>
                  </el-dropdown-item>
                  <el-dropdown-item command="shutdown" :disabled="!receiver.connected">
                    <span>⏻ 远程关机</span>
                  </el-dropdown-item>
                  <el-dropdown-item command="restart" :disabled="!receiver.connected">
                    <span>🔄 远程重启</span>
                  </el-dropdown-item>
                  <el-dropdown-item command="sleep" :disabled="!receiver.connected">
                    <span>💤 远程休眠</span>
                  </el-dropdown-item>
                </el-dropdown-menu>
              </template>
            </el-dropdown>

            <!-- 通用接收端配置/删除 -->
            <template v-if="!receiver.isStudent">
              <el-button
                link
                size="small"
                @click="editReceiver(receiver)"
                title="编辑"
              >
                <el-icon><Edit /></el-icon>
              </el-button>
              <el-button
                link
                type="danger"
                size="small"
                :disabled="receiver.isStreaming || receiver.connected"
                @click="removeGeneric(receiver.id)"
                title="删除"
              >
                <el-icon><Delete /></el-icon>
              </el-button>
            </template>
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
      <el-button size="small" type="primary" @click="connectAll">
        全部连接
      </el-button>
      <el-button size="small" type="warning" @click="disconnectAll">
        全部断开
      </el-button>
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

    <!-- 添加/编辑接收端弹窗 -->
    <el-dialog
      v-model="showAddDialog"
      :title="editingId ? '编辑接收端' : '添加接收端'"
      width="420px"
      class="receiver-dialog"
    >
      <div class="form-body">
        <div class="form-row">
          <label>名称 *</label>
          <el-input v-model="form.name" placeholder="如：会议室大屏" />
        </div>
        <div class="form-row">
          <label>教师端IP地址 *</label>
          <el-input v-model="form.teacherIP" placeholder="192.168.1.100">
            <template #append>:8082</template>
          </el-input>
          <span class="form-hint">接收端通过此IP连接到教师端</span>
        </div>
        <div class="form-row">
          <label>接收端ID</label>
          <el-input v-model="form.receiverId" placeholder="自动生成" />
          <span class="form-hint">留空则自动生成</span>
        </div>
        <div class="form-row">
          <label>MAC地址（用于远程开机）</label>
          <el-input v-model="form.macAddress" placeholder="00:11:22:33:44:55" />
          <span class="form-hint">用于 Wake-on-LAN 远程开机功能</span>
        </div>
        <div class="form-row">
          <label>通信能力</label>
          <div class="capability-checks">
            <el-checkbox v-model="form.capabilities.camera">摄像头</el-checkbox>
            <el-checkbox v-model="form.capabilities.remoteDesktop">远程桌面</el-checkbox>
            <el-checkbox v-model="form.capabilities.audio">音频</el-checkbox>
            <el-checkbox v-model="form.capabilities.handRaise">举手</el-checkbox>
          </div>
        </div>
        <div class="form-row">
          <label>传输方式</label>
          <el-select v-model="form.type">
            <el-option label="WebSocket (低延迟)" value="websocket" />
            <el-option label="MJPEG HTTP (兼容性好)" value="mjpeg" />
          </el-select>
        </div>
        <div class="form-row">
          <label>画质</label>
          <el-select v-model="form.quality">
            <el-option label="高清 (1280x720, 30fps)" value="high" />
            <el-option label="标清 (640x480, 20fps)" value="medium" />
            <el-option label="流畅 (480x360, 15fps)" value="low" />
          </el-select>
        </div>
      </div>
      <template #footer>
        <el-button @click="closeDialog">取消</el-button>
        <el-button type="primary" @click="saveReceiver">
          {{ editingId ? '保存' : '添加' }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { Monitor, VideoCamera, Microphone, Connection, CircleClose, Edit, Delete, Loading, Warning } from '@element-plus/icons-vue'
import { useReceiverStore } from '@/stores/receiverStore'
import { useSourceStore } from '@/stores'
import { ElMessage, ElMessageBox } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'

const receiverStore = useReceiverStore()
const sourceStore = useSourceStore()

// ==================== 数据 ====================

const allReceivers = computed(() => receiverStore.allReceivers)
const onlineCount = computed(() => receiverStore.onlineCount)
const streamingCount = computed(() => receiverStore.streamingCount)
const studentCount = computed(() => receiverStore.studentCount)
const genericCount = computed(() => receiverStore.genericCount)
const connectedGenericCount = computed(() => receiverStore.connectedGenericCount)

// 筛选
const currentFilter = ref('all')
const filterTabs = computed(() => [
  { key: 'all', label: '全部', count: allReceivers.value.length },
  { key: 'online', label: '在线', count: onlineCount.value },
  { key: 'student', label: '学生', count: studentCount.value },
  { key: 'generic', label: '通用', count: genericCount.value },
  { key: 'streaming', label: '推流中', count: streamingCount.value }
])

const filteredReceivers = computed(() => {
  switch (currentFilter.value) {
    case 'online': return allReceivers.value.filter(r => r.status === 'online' || r.connected)
    case 'student': return allReceivers.value.filter(r => r.isStudent)
    case 'generic': return allReceivers.value.filter(r => r.isGeneric)
    case 'streaming': return allReceivers.value.filter(r => r.isStreaming)
    default: return allReceivers.value
  }
})

const emptyText = computed(() => {
  const map = { all: '暂无接收端', online: '暂无在线接收端', student: '暂无学生', generic: '暂无通用接收端', streaming: '暂无推流' }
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
    // 推流目标：通用接收端连接的教师端IP:8080，学生端默认本地教师端
    const pushHost = this.rcv.teacherIP || '127.0.0.1'
    const url = `ws://${pushHost}:8080/matrix/${streamId}`
    try {
      this.ws = new WebSocket(url)
      this.ws.binaryType = 'arraybuffer'
      this.ws.onopen = () => {
        this.ws.send(JSON.stringify({ type:'init', streamId, width:cfg.w, height:cfg.h, fps:cfg.fps, sourceId:sid, receiverName:this.rcv.name }))
        this.loop()
      }
      this.ws.onerror = () => this.httpPush(streamId, pushHost)
      this.ws.onclose = () => this.stop()
    } catch { this.httpPush(streamId, pushHost) }
  }
  httpPush(streamId, host) {
    this.http = `http://${host}:8080/api/matrix/push/${streamId}`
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
    const host = this.rcv.teacherIP || '127.0.0.1'
    return `http://${host}:8080/api/matrix/stream/${streamId}`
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
    const host = r.teacherIP || '127.0.0.1'
    return `${r.name}: ${m ? m.getUrl() : `http://${host}:8080/api/matrix/stream/matrix_${r.id}`}`
  })
  try { await navigator.clipboard.writeText(lines.join('\n')); ElMessage.success('已复制') }
  catch { ElMessage.warning('复制失败') }
}

const onSourceChange = (id, val) => receiverStore.setReceiverSource(id, val)

// ==================== 连接管理 ====================

const connectReceiver = (id) => {
  const ok = receiverStore.connectReceiver(id)
  if (ok) {
    ElMessage.success('连接中...')
  } else {
    ElMessage.error('连接失败：请检查教师IP配置')
  }
}

const disconnectReceiver = (id) => {
  receiverStore.disconnectReceiver(id)
  ElMessage.info('已断开连接')
}

const connectAll = () => {
  const count = receiverStore.connectAll()
  if (count > 0) ElMessage.success(`开始连接 ${count} 个接收端`)
  else ElMessage.warning('没有可连接的接收端（请确保已配置教师IP）')
}

const disconnectAll = () => {
  const count = receiverStore.disconnectAll()
  ElMessage.info(`已断开 ${count} 个连接`)
}

// ==================== 能力控制 ====================

const toggleCapability = (receiver, capability) => {
  const current = capability === 'remoteDesktop' ? receiver.remoteDesktopEnabled :
                  capability === 'camera' ? receiver.cameraEnabled :
                  capability === 'audio' ? receiver.audioEnabled : false
  receiverStore.setCapability(receiver.id, capability, !current)
  ElMessage.success(`${capability === 'remoteDesktop' ? '远程桌面' : capability === 'camera' ? '摄像头' : '音频'} 已${!current ? '开启' : '关闭'}`)
}

const toggleHandRaise = (receiver) => {
  receiverStore.setHandRaised(receiver.id, !receiver.handRaised)
  ElMessage.info(receiver.handRaised ? '已举手' : '已取消举手')
}

// ==================== 添加/编辑接收端 ====================

const showAddDialog = ref(false)
const editingId = ref(null)
const form = ref({
  name: '',
  teacherIP: '',
  receiverId: '',
  macAddress: '',
  type: 'websocket',
  quality: 'medium',
  capabilities: { camera: true, remoteDesktop: true, audio: true, handRaise: true }
})

// ==================== 电源管理 ====================

const powerExecuting = ref(false)

const handlePowerAction = async (receiver, action) => {
  const actionMap = {
    powerOn: '远程开机',
    shutdown: '远程关机',
    restart: '远程重启',
    sleep: '远程休眠'
  }

  const actionName = actionMap[action] || '电源操作'

  // 远程开机需要MAC地址
  if (action === 'powerOn' && !receiver.macAddress) {
    ElMessage.warning('请先在编辑接收端中配置MAC地址')
    return
  }

  try {
    await ElMessageBox.confirm(
      `确定要对 ${receiver.name} 执行${actionName}操作吗？`,
      `${actionName}确认`,
      {
        type: 'warning',
        confirmButtonText: '确认执行',
        cancelButtonText: '取消'
      }
    )

    await executePowerAction(receiver, action)
  } catch {
    // 用户取消
  }
}

const executePowerAction = async (receiver, action) => {
  if (powerExecuting.value) return
  powerExecuting.value = true

  try {
    if (action === 'powerOn') {
      // Wake-on-LAN 开机
      const result = await invoke('wol_send_magic_packet', {
        macAddress: receiver.macAddress,
        broadcastIp: receiver.teacherIP ? receiver.teacherIP.replace(/\.\d+$/, '.255') : '255.255.255.255',
        port: 9
      })
      ElMessage.success(result.message || '已发送开机魔法包')
    } else {
      // 关机/重启/休眠 - 通过WebSocket发送命令到学生端/接收端
      const commandMap = {
        shutdown: 'remote_power_off',
        restart: 'remote_restart',
        sleep: 'remote_sleep'
      }

      const command = commandMap[action]
      const targetId = receiver.receiverId || receiver.id

      const result = await invoke(command, {
        targetId
      })

      ElMessage.success(result.message || '命令已发送')
    }
  } catch (error) {
    ElMessage.error(`操作失败: ${error}`)
  } finally {
    powerExecuting.value = false
  }
}

const closeDialog = () => {
  showAddDialog.value = false
  editingId.value = null
  form.value = { name: '', teacherIP: '', receiverId: '', macAddress: '', type: 'websocket', quality: 'medium', capabilities: { camera: true, remoteDesktop: true, audio: true, handRaise: true } }
}

const saveReceiver = () => {
  const name = form.value.name.trim()
  const ip = form.value.teacherIP.trim()
  if (!name) { ElMessage.warning('请输入名称'); return }
  if (!ip) { ElMessage.warning('请输入教师端IP地址'); return }

  if (editingId.value) {
    receiverStore.updateGenericReceiver(editingId.value, {
      name,
      teacherIP: ip,
      receiverId: form.value.receiverId || form.value.name,
      macAddress: form.value.macAddress || '',
      type: form.value.type,
      quality: form.value.quality,
      capabilities: { ...form.value.capabilities }
    })
    ElMessage.success('已保存')
  } else {
    receiverStore.addGenericReceiver({
      name,
      teacherIP: ip,
      receiverId: form.value.receiverId || name,
      macAddress: form.value.macAddress || '',
      type: form.value.type,
      quality: form.value.quality,
      capabilities: { ...form.value.capabilities }
    })
    ElMessage.success('已添加')
  }
  closeDialog()
}

const editReceiver = (receiver) => {
  editingId.value = receiver.id
  form.value = {
    name: receiver.name,
    teacherIP: receiver.teacherIP || '',
    receiverId: receiver.receiverId || '',
    macAddress: receiver.macAddress || '',
    type: receiver.type || 'websocket',
    quality: receiver.quality || 'medium',
    capabilities: {
      camera: receiver.capabilities?.camera ?? true,
      remoteDesktop: receiver.capabilities?.remoteDesktop ?? true,
      audio: receiver.capabilities?.audio ?? true,
      handRaise: receiver.capabilities?.handRaise ?? true
    }
  }
  showAddDialog.value = true
}

const removeGeneric = (id) => {
  receiverStore.removeGenericReceiver(id)
  ElMessage.success('已删除')
}

// ==================== 辅助 ====================

const connectionTagType = (r) => {
  if (r.connected) return 'success'
  if (r.connecting) return 'warning'
  if (r.connectionError) return 'danger'
  return 'info'
}

const connectionLabel = (r) => {
  if (r.connected) return '已连接'
  if (r.connecting) return '连接中'
  if (r.connectionError) return '错误'
  return '未连接'
}

const getNetworkType = (q) => ({ excellent:'success', good:'success', poor:'warning', offline:'danger' }[q] || 'info')
const formatBitrate = (kbps) => kbps < 1000 ? `${kbps} kbps` : `${(kbps/1000).toFixed(1)} Mbps`
const formatJoinTime = (t) => {
  if (!t) return ''
  const d = new Date(t)
  return `${d.getHours().toString().padStart(2,'0')}:${d.getMinutes().toString().padStart(2,'0')}`
}

// ==================== 生命周期 ====================

onMounted(() => {
  try {
    const saved = localStorage.getItem('receiver-source-map')
    if (saved) sourceBindings.value = JSON.parse(saved)
  } catch {}
  receiverStore.startHeartbeat()
})

onUnmounted(() => {
  streamManagers.forEach(m => m.stop())
  streamManagers.clear()
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null }
  localStorage.setItem('receiver-source-map', JSON.stringify(sourceBindings.value))
  receiverStore.stopHeartbeat()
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
$yellow: #F59E0B;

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

        &.online { color: $accent; }
        &.streaming { color: $green; }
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
  &.offline { opacity: 0.5; }
  &.connecting { border-color: $yellow; }
  &.student { border-left: 3px solid $accent; }

  .receiver-badge {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;

    .badge-icon { font-size: 18px; }
    .capability-icons {
      display: flex;
      gap: 2px;
      flex-wrap: wrap;
      justify-content: center;
      max-width: 60px;

      .cap {
        font-size: 10px;
        opacity: 0.3;
        transition: opacity 0.2s;

        &.active { opacity: 1; }
        &.raised {
          opacity: 1;
          animation: pulse 1s infinite;
        }
      }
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

      .status-tags {
        display: flex;
        gap: 4px;
        flex-shrink: 0;
      }
    }

    .connection-info {
      display: flex;
      align-items: center;
      gap: 8px;
      font-size: 10px;
      color: $text3;

      .teacher-ip {
        font-family: monospace;
      }
      .join-time {
        color: $text2;
      }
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
      flex-wrap: wrap;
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
  flex-wrap: wrap;
}

.form-body {
  display: flex;
  flex-direction: column;
  gap: 14px;

  .form-row {
    display: flex;
    flex-direction: column;
    gap: 5px;

    label {
      font-size: 12px;
      color: $text2;
      font-weight: 500;
    }

    .form-hint {
      font-size: 10px;
      color: $text3;
      margin-top: 2px;
    }
  }

  .capability-checks {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
}

:deep(.receiver-dialog) {
  .el-dialog__header {
    background: $bg;
    border-bottom: 1px solid $border;
    .el-dialog__title { color: $text; font-size: 14px; }
  }
  .el-dialog__body { background: $bg; padding: 16px 20px; }
  .el-dialog__footer { background: $bg; border-top: 1px solid $border; padding: 10px 20px; }
  .el-input__wrapper, .el-select .el-input__wrapper {
    background: $bg-row;
    box-shadow: 0 0 0 1px $border inset;
    .el-input__inner { color: $text; }
  }
  .el-checkbox__label { color: $text2; }
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}
</style>
