<template>
  <div class="video-matrix-panel">
    <!-- 顶部状态 -->
    <div class="panel-header">
      <span class="panel-title">视频矩阵</span>
      <div class="header-actions">
        <span v-if="activeStreamCount > 0" class="stream-count">
          {{ activeStreamCount }} 路推流中
        </span>
        <el-button link type="primary" size="small" @click="showAddReceiver = true">
          + 添加接收端
        </el-button>
      </div>
    </div>

    <!-- 接收端列表 -->
    <div class="receivers-section">
      <div class="section-header">
        <span class="section-label">接收端列表</span>
        <span class="section-hint">每个接收端绑定一个信号源</span>
      </div>

      <div class="receiver-list">
        <div
          v-for="receiver in receivers"
          :key="receiver.id"
          class="receiver-item"
          :class="{ active: receiver.isStreaming }"
        >
          <!-- 接收端信息 -->
          <div class="receiver-main">
            <div class="receiver-info">
              <div class="receiver-name-row">
                <span class="receiver-name">{{ receiver.name }}</span>
                <el-tag size="small" :type="receiver.isStreaming ? 'success' : 'info'">
                  {{ receiver.isStreaming ? '推流中' : '空闲' }}
                </el-tag>
              </div>
              <div class="receiver-url" :title="receiver.url">{{ receiver.url }}</div>
              <div v-if="receiver.isStreaming" class="receiver-stats">
                <span>{{ receiver.stats?.fps || 0 }} fps</span>
                <span>{{ formatBitrate(receiver.stats?.bitrate || 0) }}</span>
                <span>{{ receiver.stats?.frameCount || 0 }} 帧</span>
              </div>
            </div>

            <!-- 信号源选择 -->
            <div class="source-binding">
              <el-select
                v-model="receiver.sourceId"
                placeholder="选择信号源"
                size="small"
                :disabled="receiver.isStreaming"
                class="source-select"
                clearable
              >
                <el-option
                  v-for="src in streamableSources"
                  :key="src.id"
                  :label="src.name"
                  :value="src.id"
                />
              </el-select>
            </div>
          </div>

          <!-- 操作按钮 -->
          <div class="receiver-actions">
            <el-button
              :type="receiver.isStreaming ? 'danger' : 'primary'"
              size="small"
              :disabled="!receiver.sourceId"
              @click="toggleStream(receiver)"
            >
              {{ receiver.isStreaming ? '停止' : '推流' }}
            </el-button>
            <el-button
              link
              type="danger"
              size="small"
              :disabled="receiver.isStreaming"
              @click="removeReceiver(receiver.id)"
            >
              删除
            </el-button>
          </div>
        </div>

        <div v-if="receivers.length === 0" class="empty-hint">
          <span>暂无接收端，请点击上方添加</span>
        </div>
      </div>
    </div>

    <!-- 批量操作 -->
    <div class="batch-section">
      <el-button size="small" type="primary" @click="startAllStreams" :disabled="receivers.length === 0">
        全部推流
      </el-button>
      <el-button size="small" type="danger" @click="stopAllStreams" :disabled="activeStreamCount === 0">
        全部停止
      </el-button>
      <el-button size="small" @click="copyAllStreamUrls" :disabled="receivers.length === 0">
        复制拉流地址
      </el-button>
    </div>

    <!-- 推流统计 -->
    <div v-if="activeStreamCount > 0" class="stats-section">
      <div class="section-label">推流总览</div>
      <div class="stats-grid">
        <div class="stat-item">
          <span class="stat-label">活跃推流</span>
          <span class="stat-value">{{ activeStreamCount }}</span>
        </div>
        <div class="stat-item">
          <span class="stat-label">总码率</span>
          <span class="stat-value">{{ formatBitrate(totalBitrate) }}</span>
        </div>
        <div class="stat-item">
          <span class="stat-label">总帧数</span>
          <span class="stat-value">{{ totalFrames }}</span>
        </div>
      </div>
    </div>

    <!-- 使用说明 -->
    <div class="help-section">
      <div class="section-label">使用说明</div>
      <div class="help-text">
        1. 添加接收端，填写名称和推流地址（如 ws://192.168.1.100:8080）<br>
        2. 为每个接收端选择要推送的信号源<br>
        3. 点击"推流"按钮开始推送画面到接收端<br>
        4. 学生端通过 http://教师IP:8080/matrix/stream/{streamId} 拉流
      </div>
    </div>

    <!-- 添加接收端弹窗 -->
    <el-dialog
      v-model="showAddReceiver"
      title="添加接收端"
      width="400px"
      class="matrix-dialog"
    >
      <div class="receiver-form">
        <div class="form-row">
          <label>名称</label>
          <el-input v-model="newReceiver.name" placeholder="如：学生端A" />
        </div>
        <div class="form-row">
          <label>推流地址</label>
          <el-input
            v-model="newReceiver.url"
            placeholder="ws://192.168.1.100:8080（留空则使用本地服务）"
          />
        </div>
        <div class="form-row">
          <label>类型</label>
          <el-select v-model="newReceiver.type" placeholder="选择类型">
            <el-option label="WebSocket (低延迟)" value="websocket" />
            <el-option label="MJPEG HTTP (兼容性好)" value="mjpeg" />
            <el-option label="学生端 (自动拉流)" value="student" />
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
        <el-button @click="showAddReceiver = false">取消</el-button>
        <el-button type="primary" @click="addReceiver">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { useSourceStore } from '@/stores'
import { ElMessage, ElMessageBox } from 'element-plus'

const sourceStore = useSourceStore()

// 状态
const receivers = ref([])
const showAddReceiver = ref(false)

const newReceiver = ref({
  name: '',
  url: '',
  type: 'websocket',
  quality: 'medium'
})

// 可推流的信号源（视频类型）
const streamableSources = computed(() => {
  return sourceStore.sources.filter(s =>
    ['camera', 'localCamera', 'networkCamera', 'network', 'rtsp', 'onvif', 'screen', 'video'].includes(s.type)
  )
})

// 活跃推流数量
const activeStreamCount = computed(() => {
  return receivers.value.filter(r => r.isStreaming).length
})

// 总码率
const totalBitrate = computed(() => {
  return receivers.value.reduce((sum, r) => sum + (r.stats?.bitrate || 0), 0)
})

// 总帧数
const totalFrames = computed(() => {
  return receivers.value.reduce((sum, r) => sum + (r.stats?.frameCount || 0), 0)
})

// 质量配置映射
const QUALITY_CONFIG = {
  high: { width: 1280, height: 720, fps: 30, jpegQuality: 0.8 },
  medium: { width: 640, height: 480, fps: 20, jpegQuality: 0.7 },
  low: { width: 480, height: 360, fps: 15, jpegQuality: 0.6 }
}

// ============================================
// 矩阵推流管理器
// ============================================
const streamManagers = new Map() // receiverId -> StreamManager

/**
 * 获取信号源对应的视频元素
 */
const getVideoElementForSource = (sourceId) => {
  const grid = document.querySelector('.video-grid')
  if (grid) {
    // 通过data-source-id查找
    const item = grid.querySelector(`.video-item[data-source-id="${sourceId}"]`)
    if (item) {
      const video = item.querySelector('video')
      if (video && video.readyState >= 2 && video.videoWidth > 0) {
        return video
      }
    }
  }

  // 从预览栏查找
  const previewVideo = document.querySelector(`.source-preview-item[data-source-id="${sourceId}"] video`)
  if (previewVideo && previewVideo.readyState >= 2 && previewVideo.videoWidth > 0) {
    return previewVideo
  }

  return null
}

/**
 * 创建推流管理器
 * 为每个接收端创建独立的canvas捕获+WebSocket推流
 */
class StreamManager {
  constructor(receiver) {
    this.receiver = receiver
    this.canvas = document.createElement('canvas')
    this.ctx = this.canvas.getContext('2d', { willReadFrequency: true })
    this.ws = null
    this.frameTimer = null
    this.stats = { fps: 0, bitrate: 0, frameCount: 0 }
    this.lastFrameTime = 0
    this.frameTimes = [] // 用于计算FPS
    this.totalBytes = 0
    this.lastStatsUpdate = 0
    this.isRunning = false
  }

  async start() {
    const config = QUALITY_CONFIG[this.receiver.quality || 'medium']
    this.canvas.width = config.width
    this.canvas.height = config.height

    // 获取视频元素
    const video = getVideoElementForSource(this.receiver.sourceId)
    if (!video) {
      throw new Error('无法获取信号源视频画面，请确保信号源已添加到画面区域')
    }

    this.videoEl = video
    this.config = config
    this.isRunning = true

    // 建立WebSocket连接
    const streamId = `matrix_${this.receiver.id}`
    const wsUrl = this.buildWsUrl(streamId)

    try {
      this.ws = new WebSocket(wsUrl)
      this.ws.binaryType = 'arraybuffer'

      this.ws.onopen = () => {
        console.log(`[MatrixStream] WebSocket已连接: ${wsUrl}`)
        // 发送初始化消息
        this.ws.send(JSON.stringify({
          type: 'init',
          streamId,
          width: config.width,
          height: config.height,
          fps: config.fps,
          sourceId: this.receiver.sourceId,
          receiverName: this.receiver.name
        }))
        // 开始推流
        this.startFrameLoop()
      }

      this.ws.onerror = (err) => {
        console.warn(`[MatrixStream] WebSocket错误:`, err)
        // 降级为HTTP推流模式
        this.startHttpPush(streamId)
      }

      this.ws.onclose = () => {
        console.log(`[MatrixStream] WebSocket已关闭`)
        this.stop()
      }
    } catch (err) {
      console.warn('[MatrixStream] WebSocket连接失败，降级为HTTP模式:', err)
      this.startHttpPush(streamId)
    }
  }

  /**
   * 构建WebSocket URL
   */
  buildWsUrl(streamId) {
    if (this.receiver.url && this.receiver.url.startsWith('ws://')) {
      return `${this.receiver.url}/matrix/${streamId}`
    }
    // 默认使用本地服务
    return `ws://127.0.0.1:8080/matrix/${streamId}`
  }

  /**
   * HTTP推流模式（降级方案）
   * 通过HTTP POST定期推送JPEG帧
   */
  startHttpPush(streamId) {
    console.log(`[MatrixStream] 使用HTTP推流模式: ${streamId}`)
    this.httpUrl = `http://127.0.0.1:8080/api/matrix/push/${streamId}`
    this.streamId = streamId
    this.startFrameLoop()
  }

  /**
   * 启动帧捕获循环
   */
  startFrameLoop() {
    if (this.frameTimer) clearInterval(this.frameTimer)

    const interval = 1000 / this.config.fps
    this.frameTimer = setInterval(() => {
      this.captureAndPush()
    }, interval)
  }

  /**
   * 捕获帧并推送
   */
  async captureAndPush() {
    if (!this.isRunning) return

    // 检查视频元素是否仍然可用
    const video = getVideoElementForSource(this.receiver.sourceId)
    if (!video || video.readyState < 2 || video.videoWidth === 0) {
      // 视频不可用，绘制黑屏
      this.ctx.fillStyle = '#000'
      this.ctx.fillRect(0, 0, this.canvas.width, this.canvas.height)
      this.ctx.fillStyle = '#666'
      this.ctx.font = '14px sans-serif'
      this.ctx.textAlign = 'center'
      this.ctx.fillText('信号中断', this.canvas.width / 2, this.canvas.height / 2)
    } else {
      // 绘制视频帧到canvas
      try {
        this.ctx.drawImage(video, 0, 0, this.canvas.width, this.canvas.height)
      } catch (e) {
        return
      }
    }

    // 转换为JPEG blob
    try {
      const blob = await new Promise(resolve => {
        this.canvas.toBlob(resolve, 'image/jpeg', this.config.jpegQuality)
      })

      if (!blob) return

      // 更新统计
      const now = Date.now()
      this.frameTimes.push(now)
      // 保留最近1秒的帧时间戳
      this.frameTimes = this.frameTimes.filter(t => now - t < 1000)
      this.totalBytes += blob.size
      this.stats.frameCount++

      // 每秒更新一次统计
      if (now - this.lastStatsUpdate > 1000) {
        this.stats.fps = this.frameTimes.length
        this.stats.bitrate = Math.round(this.totalBytes * 8 / 1000) // kbps
        this.totalBytes = 0
        this.lastStatsUpdate = now
      }

      // 推送帧
      if (this.ws && this.ws.readyState === WebSocket.OPEN) {
        // WebSocket模式：发送二进制帧
        this.ws.send(blob)
      } else if (this.httpUrl) {
        // HTTP模式：POST帧
        this.pushHttpFrame(blob)
      }
    } catch (e) {
      // 忽略帧捕获错误
    }
  }

  /**
   * HTTP推帧
   */
  async pushHttpFrame(blob) {
    try {
      const formData = new FormData()
      formData.append('frame', blob)
      formData.append('streamId', this.streamId)
      formData.append('timestamp', Date.now().toString())

      await fetch(this.httpUrl, {
        method: 'POST',
        body: formData
      })
    } catch (e) {
      // HTTP推流失败，静默处理
    }
  }

  /**
   * 停止推流
   */
  stop() {
    this.isRunning = false
    if (this.frameTimer) {
      clearInterval(this.frameTimer)
      this.frameTimer = null
    }
    if (this.ws) {
      try {
        if (this.ws.readyState === WebSocket.OPEN) {
          this.ws.send(JSON.stringify({ type: 'stop' }))
        }
        this.ws.close()
      } catch {}
      this.ws = null
    }
    this.stats = { fps: 0, bitrate: 0, frameCount: 0 }
  }

  /**
   * 获取拉流地址
   */
  getStreamUrl() {
    const streamId = `matrix_${this.receiver.id}`
    if (this.receiver.url && this.receiver.url.startsWith('http')) {
      return `${this.receiver.url}/matrix/stream/${streamId}`
    }
    return `http://127.0.0.1:8080/api/matrix/stream/${streamId}`
  }
}

// 格式化码率
const formatBitrate = (kbps) => {
  if (kbps < 1000) return kbps + ' kbps'
  return (kbps / 1000).toFixed(1) + ' Mbps'
}

// 切换单个推流
const toggleStream = async (receiver) => {
  if (receiver.isStreaming) {
    // 停止
    const manager = streamManagers.get(receiver.id)
    if (manager) {
      manager.stop()
      streamManagers.delete(receiver.id)
    }
    receiver.isStreaming = false
    receiver.stats = null
    ElMessage.info(`已停止推流: ${receiver.name}`)
  } else {
    // 启动
    if (!receiver.sourceId) {
      ElMessage.warning('请先选择信号源')
      return
    }

    try {
      const manager = new StreamManager(receiver)
      await manager.start()
      streamManagers.set(receiver.id, manager)
      receiver.isStreaming = true
      receiver.stats = manager.stats

      // 启动统计更新定时器
      startStatsUpdate()

      ElMessage.success(`已开始推流: ${receiver.name}`)
    } catch (err) {
      console.error('[VideoMatrix] 启动推流失败:', err)
      ElMessage.error(`推流失败: ${err.message}`)
    }
  }
}

// 统计更新定时器
let statsTimer = null
const startStatsUpdate = () => {
  if (statsTimer) return
  statsTimer = setInterval(() => {
    receivers.value.forEach(r => {
      const manager = streamManagers.get(r.id)
      if (manager && r.isStreaming) {
        r.stats = { ...manager.stats }
      }
    })

    // 如果没有活跃推流，停止统计更新
    if (activeStreamCount.value === 0) {
      clearInterval(statsTimer)
      statsTimer = null
    }
  }, 1000)
}

// 全部开始推流
const startAllStreams = async () => {
  let successCount = 0
  let failCount = 0

  for (const receiver of receivers.value) {
    if (!receiver.isStreaming && receiver.sourceId) {
      try {
        const manager = new StreamManager(receiver)
        await manager.start()
        streamManagers.set(receiver.id, manager)
        receiver.isStreaming = true
        receiver.stats = manager.stats
        successCount++
      } catch (err) {
        console.error(`[VideoMatrix] 推流失败 ${receiver.name}:`, err)
        failCount++
      }
    }
  }

  startStatsUpdate()

  if (successCount > 0) {
    ElMessage.success(`已启动 ${successCount} 路推流${failCount > 0 ? `，${failCount} 路失败` : ''}`)
  } else if (failCount > 0) {
    ElMessage.error(`${failCount} 路推流启动失败`)
  } else {
    ElMessage.warning('没有可启动的推流（请检查信号源绑定）')
  }
}

// 全部停止推流
const stopAllStreams = () => {
  let count = 0
  streamManagers.forEach((manager, id) => {
    manager.stop()
    const receiver = receivers.value.find(r => r.id === id)
    if (receiver) {
      receiver.isStreaming = false
      receiver.stats = null
      count++
    }
  })
  streamManagers.clear()
  if (statsTimer) {
    clearInterval(statsTimer)
    statsTimer = null
  }
  if (count > 0) {
    ElMessage.info(`已停止 ${count} 路推流`)
  }
}

// 复制所有拉流地址
const copyAllStreamUrls = async () => {
  const urls = []
  for (const receiver of receivers.value) {
    const manager = streamManagers.get(receiver.id)
    if (manager) {
      urls.push(`${receiver.name}: ${manager.getStreamUrl()}`)
    } else {
      // 未推流的也生成地址
      const streamId = `matrix_${receiver.id}`
      const baseUrl = receiver.url && receiver.url.startsWith('http')
        ? receiver.url
        : 'http://127.0.0.1:8080'
      urls.push(`${receiver.name}: ${baseUrl}/api/matrix/stream/${streamId}`)
    }
  }

  try {
    await navigator.clipboard.writeText(urls.join('\n'))
    ElMessage.success('拉流地址已复制到剪贴板')
  } catch {
    ElMessage.warning('复制失败，请手动复制')
    console.log(urls.join('\n'))
  }
}

// 添加接收端
const addReceiver = () => {
  if (!newReceiver.value.name) {
    ElMessage.warning('请填写接收端名称')
    return
  }

  receivers.value.push({
    id: `receiver-${Date.now()}`,
    name: newReceiver.value.name,
    url: newReceiver.value.url,
    type: newReceiver.value.type,
    quality: newReceiver.value.quality,
    sourceId: '',
    isStreaming: false,
    stats: null
  })

  showAddReceiver.value = false
  newReceiver.value = { name: '', url: '', type: 'websocket', quality: 'medium' }
  ElMessage.success('接收端添加成功')
}

// 删除接收端
const removeReceiver = async (id) => {
  const receiver = receivers.value.find(r => r.id === id)
  if (receiver?.isStreaming) {
    ElMessage.warning('请先停止推流再删除')
    return
  }

  try {
    await ElMessageBox.confirm('确定删除该接收端吗？', '删除确认', {
      confirmButtonText: '删除',
      cancelButtonText: '取消',
      type: 'warning'
    })

    receivers.value = receivers.value.filter(r => r.id !== id)
    ElMessage.success('已删除')
  } catch {
    // 取消
  }
}

// 恢复和保存配置
onMounted(() => {
  try {
    const saved = localStorage.getItem('video-matrix-config')
    if (saved) {
      const config = JSON.parse(saved)
      receivers.value = (config.receivers || []).map(r => ({
        ...r,
        isStreaming: false, // 恢复时不自动推流
        stats: null
      }))
    }
  } catch { }
})

onUnmounted(() => {
  // 停止所有推流
  streamManagers.forEach(m => m.stop())
  streamManagers.clear()
  if (statsTimer) {
    clearInterval(statsTimer)
    statsTimer = null
  }

  // 保存配置
  localStorage.setItem('video-matrix-config', JSON.stringify({
    receivers: receivers.value.map(r => ({
      id: r.id,
      name: r.name,
      url: r.url,
      type: r.type,
      quality: r.quality,
      sourceId: r.sourceId
    }))
  }))
})
</script>

<style lang="scss" scoped>
$bg-panel: #181A20;
$bg-row: #1E2128;
$bg-row-hover: #252830;
$text-primary: #E2E8F0;
$text-secondary: #94A3B8;
$text-hint: #64748B;
$accent: #3B82F6;
$accent-light: #60A5FA;
$success: #10B981;
$danger: #EF4444;
$divider: #2A2E35;

.video-matrix-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 12px;
  gap: 12px;
  overflow-y: auto;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-bottom: 12px;
  border-bottom: 1px solid $divider;

  .panel-title {
    font-size: 14px;
    font-weight: 500;
    color: $text-primary;
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 12px;

    .stream-count {
      font-size: 11px;
      color: $success;
      padding: 2px 8px;
      background: rgba($success, 0.1);
      border-radius: 10px;
    }
  }
}

.section-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;

  .section-label {
    font-size: 12px;
    color: $text-secondary;
    font-weight: 500;
  }

  .section-hint {
    font-size: 11px;
    color: $text-hint;
  }
}

.receivers-section {
  flex: 1;
  min-height: 0;

  .receiver-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .receiver-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 12px;
    background: $bg-row;
    border-radius: 6px;
    border: 1.5px solid transparent;
    transition: all 0.15s ease;
    gap: 12px;

    &:hover {
      background: $bg-row-hover;
    }

    &.active {
      border-color: $success;
    }

    .receiver-main {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
      gap: 8px;
    }

    .receiver-info {
      .receiver-name-row {
        display: flex;
        align-items: center;
        gap: 8px;

        .receiver-name {
          font-size: 12px;
          color: $text-primary;
          font-weight: 500;
        }
      }

      .receiver-url {
        font-size: 10px;
        color: $text-hint;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        max-width: 200px;
        margin-top: 2px;
      }

      .receiver-stats {
        display: flex;
        gap: 12px;
        margin-top: 4px;

        span {
          font-size: 10px;
          color: $accent-light;
        }
      }
    }

    .source-binding {
      .source-select {
        width: 100%;
      }
    }

    .receiver-actions {
      display: flex;
      align-items: center;
      gap: 4px;
      flex-shrink: 0;
    }
  }

  .empty-hint {
    text-align: center;
    padding: 24px 0;
    font-size: 12px;
    color: $text-hint;
  }
}

.batch-section {
  display: flex;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid $divider;
}

.stats-section {
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .stats-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-top: 8px;

    .stat-item {
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 4px;

      .stat-label {
        font-size: 10px;
        color: $text-hint;
      }

      .stat-value {
        font-size: 14px;
        color: $accent-light;
        font-weight: 600;
      }
    }
  }
}

.help-section {
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .help-text {
    font-size: 11px;
    color: $text-secondary;
    line-height: 1.6;
  }
}

.receiver-form {
  display: flex;
  flex-direction: column;
  gap: 16px;

  .form-row {
    display: flex;
    flex-direction: column;
    gap: 6px;

    label {
      font-size: 12px;
      color: $text-secondary;
    }
  }
}

:deep(.matrix-dialog) {
  .el-dialog__header {
    background: $bg-panel;
    border-bottom: 1px solid $divider;

    .el-dialog__title {
      color: $text-primary;
    }
  }

  .el-dialog__body {
    background: $bg-panel;
  }

  .el-dialog__footer {
    background: $bg-panel;
    border-top: 1px solid $divider;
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
