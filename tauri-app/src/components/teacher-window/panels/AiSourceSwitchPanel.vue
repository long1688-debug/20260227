<template>
  <div class="ai-source-panel">
    <!-- 顶部开关 -->
    <div class="panel-header">
      <div class="switch-group">
        <span class="switch-label">AI信号源自动切换</span>
        <el-switch
          v-model="isEnabled"
          active-text="开启"
          inactive-text="关闭"
          @change="handleEnableChange"
        />
      </div>
      <div v-if="isEnabled" class="status-badge" :class="{ active: isMonitoring }">
        {{ isMonitoring ? '监控中' : '未启动' }}
      </div>
    </div>

    <!-- 识别类型选择 -->
    <div v-if="isEnabled" class="detect-type-section">
      <label class="section-label">识别目标</label>
      <div class="type-options">
        <el-checkbox-group v-model="detectTypes">
          <el-checkbox label="motion">运动检测</el-checkbox>
          <el-checkbox label="person">人员识别</el-checkbox>
        </el-checkbox-group>
      </div>
    </div>

    <!-- 信号源列表 -->
    <div class="source-list-section">
      <div class="section-header">
        <span class="section-label">信号源列表</span>
        <span class="section-hint">勾选参与自动切换</span>
      </div>

      <div class="source-list">
        <div
          v-for="source in cameraSources"
          :key="source.id"
          class="source-item"
          :class="{
            active: currentActiveSourceId === source.id,
            enabled: enabledSourceIds.includes(source.id)
          }"
        >
          <div class="source-info">
            <el-checkbox
              v-model="enabledSourceIds"
              :label="source.id"
              :disabled="!isEnabled"
            >
              {{ source.name }}
            </el-checkbox>
            <span class="source-type">{{ getSourceTypeLabel(source.type) }}</span>
          </div>

          <!-- 活跃度指示器 -->
          <div v-if="isEnabled && enabledSourceIds.includes(source.id)" class="activity-indicator">
            <div class="activity-bar-bg">
              <div class="activity-bar-fill" :style="{ width: (sourceActivity[source.id] || 0) + '%' }"></div>
            </div>
            <span class="activity-text">{{ Math.round(sourceActivity[source.id] || 0) }}%</span>
          </div>

          <!-- 当前活跃标记 -->
          <div v-if="currentActiveSourceId === source.id" class="active-badge">
            当前画面
          </div>
        </div>

        <div v-if="cameraSources.length === 0" class="empty-hint">
          <el-icon><VideoCamera /></el-icon>
          <span>暂无摄像头信号源</span>
        </div>
      </div>
    </div>

    <!-- 切换参数 -->
    <div v-if="isEnabled" class="params-section">
      <div class="param-row">
        <label>切换延迟</label>
        <el-slider v-model="switchDelay" :min="500" :max="5000" :step="100" show-stops />
        <span class="param-value">{{ switchDelay }}ms</span>
      </div>
      <div class="param-row">
        <label>活跃度阈值</label>
        <el-slider v-model="activityThreshold" :min="10" :max="80" :step="5" />
        <span class="param-value">{{ activityThreshold }}%</span>
      </div>
    </div>

    <!-- 日志输出 -->
    <div v-if="isEnabled && logs.length > 0" class="log-section">
      <div class="log-header">
        <span>切换日志</span>
        <el-button link type="primary" size="small" @click="logs = []">清空</el-button>
      </div>
      <div class="log-list" ref="logRef">
        <div v-for="(log, idx) in logs.slice(-20)" :key="idx" class="log-item">
          <span class="log-time">{{ log.time }}</span>
          <span class="log-msg" :class="log.type">{{ log.message }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { VideoCamera } from '@element-plus/icons-vue'
import { useSourceStore } from '@/stores'
import { ElMessage } from 'element-plus'

const sourceStore = useSourceStore()

// 状态
const isEnabled = ref(false)
const isMonitoring = ref(false)
const detectTypes = ref(['motion', 'person'])
const enabledSourceIds = ref([])
const currentActiveSourceId = ref('')
const sourceActivity = ref({})
const switchDelay = ref(1500)
const activityThreshold = ref(30)
const logs = ref([])
const logRef = ref(null)

// 监控定时器
let monitorInterval = null
let faceDetectInterval = null
let lastSwitchTime = 0

// 运动检测用的降采样canvas和前一帧数据
const motionCanvas = document.createElement('canvas')
motionCanvas.width = 64
motionCanvas.height = 36
const motionCtx = motionCanvas.getContext('2d', { willReadFrequently: true })

// 每个信号源的前一帧ImageData
const prevFrames = {} // sourceId -> ImageData

// 每个信号源的人脸检测结果（缓存）
const faceCounts = {} // sourceId -> { count, timestamp }

// 获取摄像头信号源
const cameraSources = computed(() => {
  return sourceStore.sources.filter(s =>
    ['camera', 'localCamera', 'networkCamera', 'network', 'rtsp', 'onvif', 'video'].includes(s.type)
  )
})

// 获取信号源类型标签
const getSourceTypeLabel = (type) => {
  const labels = {
    camera: 'USB摄像头',
    localCamera: '本地摄像头',
    networkCamera: '网络摄像机',
    network: '网络流',
    rtsp: 'RTSP',
    onvif: 'ONVIF',
    video: '视频文件'
  }
  return labels[type] || type
}

// 添加日志
const addLog = (message, type = 'info') => {
  const now = new Date()
  const time = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}:${String(now.getSeconds()).padStart(2, '0')}`
  logs.value.push({ time, message, type })
  nextTick(() => {
    if (logRef.value) {
      logRef.value.scrollTop = logRef.value.scrollHeight
    }
  })
}

/**
 * 获取信号源对应的视频元素
 * 通过VideoGrid的data-source-id属性查找
 */
const getVideoElementForSource = (sourceId) => {
  // 方案1：通过VideoGrid的data-source-id查找
  const grid = document.querySelector('.video-grid')
  if (grid) {
    const item = grid.querySelector(`.video-item[data-source-id="${sourceId}"]`)
    if (item) {
      const video = item.querySelector('video')
      if (video && video.readyState >= 2 && video.videoWidth > 0) {
        return video
      }
    }
  }

  // 方案2：通过预览栏查找（SourcePreviewBar中的video元素）
  const preview = document.querySelector(`.source-preview-item[data-source-id="${sourceId}"] video`)
  if (preview && preview.readyState >= 2 && preview.videoWidth > 0) {
    return preview
  }

  // 方案3：通过video-preview组件查找
  const allVideos = document.querySelectorAll('.video-area video, .video-grid video, .preview-bar video')
  for (const video of allVideos) {
    if (video.readyState >= 2 && video.videoWidth > 0) {
      // 检查video元素的data属性或parent匹配
      const parent = video.closest('[data-source-id]')
      if (parent && parent.getAttribute('data-source-id') === sourceId) {
        return video
      }
    }
  }

  return null
}

/**
 * 计算运动检测得分
 * 通过相邻帧像素差异计算画面运动强度
 */
const computeMotionScore = (video) => {
  try {
    const w = 64, h = 36
    motionCtx.drawImage(video, 0, 0, w, h)
    const currentData = motionCtx.getImageData(0, 0, w, h)
    const sourceId = video.closest('[data-source-id]')?.getAttribute('data-source-id') || ''

    const prevData = prevFrames[sourceId]
    if (!prevData) {
      prevFrames[sourceId] = currentData
      return 0
    }

    let diffSum = 0
    const current = currentData.data
    const prev = prevData.data
    const pixelCount = current.length / 4

    for (let i = 0; i < current.length; i += 4) {
      const dr = Math.abs(current[i] - prev[i])
      const dg = Math.abs(current[i + 1] - prev[i + 1])
      const db = Math.abs(current[i + 2] - prev[i + 2])
      diffSum += (dr + dg + db) / 3
    }

    const avgDiff = diffSum / pixelCount
    // 放大到0-100范围（经验值：avgDiff > 5 表示显著运动）
    const score = Math.min(100, avgDiff * 20)

    prevFrames[sourceId] = currentData
    return score
  } catch (e) {
    return 0
  }
}

/**
 * 使用浏览器原生FaceDetector检测人脸数量
 * 如果浏览器不支持则返回0
 */
const detectPersons = async (video) => {
  if (!('FaceDetector' in window)) return 0
  try {
    const detector = new FaceDetector({ fastMode: true, maxDetectedFaces: 10 })
    const faces = await detector.detect(video)
    return faces.length
  } catch {
    return 0
  }
}

/**
 * 计算信号源的综合活跃度
 * 活跃度 = 运动得分 * 权重 + 人脸检测得分 * 权重
 */
const computeActivity = async (sourceId) => {
  const video = getVideoElementForSource(sourceId)
  if (!video) {
    return 0
  }

  let score = 0
  const useMotion = detectTypes.value.includes('motion')
  const usePerson = detectTypes.value.includes('person')

  if (useMotion) {
    const motionScore = computeMotionScore(video)
    score += motionScore * 0.6
  }

  if (usePerson) {
    // 人脸检测使用缓存（每5秒更新一次）
    const cached = faceCounts[sourceId]
    const now = Date.now()
    let faceCount = 0
    if (cached && now - cached.timestamp < 5000) {
      faceCount = cached.count
    } else {
      faceCount = await detectPersons(video)
      faceCounts[sourceId] = { count: faceCount, timestamp: now }
    }
    // 每个人脸贡献30分，最多100分
    score += Math.min(100, faceCount * 30) * 0.4
  }

  // 如果没有选择任何检测类型，使用运动检测作为默认
  if (!useMotion && !usePerson) {
    const motionScore = computeMotionScore(video)
    score = motionScore
  }

  return Math.min(100, score)
}

// 启用/禁用AI切换
const handleEnableChange = async (val) => {
  if (val) {
    if (enabledSourceIds.value.length === 0 && cameraSources.value.length > 0) {
      enabledSourceIds.value = cameraSources.value.map(s => s.id)
    }
    await startMonitoring()
  } else {
    stopMonitoring()
  }
}

// 启动监控
const startMonitoring = async () => {
  try {
    isMonitoring.value = true
    addLog('AI信号源监控已启动', 'success')
    addLog(`检测模式: ${detectTypes.value.join(', ')}`, 'info')

    // 检查FaceDetector支持
    if (detectTypes.value.includes('person') && !('FaceDetector' in window)) {
      addLog('浏览器不支持FaceDetector，人员识别将不可用', 'error')
    }

    // 启动运动检测循环（每500ms）
    monitorInterval = setInterval(async () => {
      await checkSourceActivity()
    }, 500)

  } catch (err) {
    ElMessage.error('启动AI监控失败: ' + err.message)
    isEnabled.value = false
    isMonitoring.value = false
  }
}

// 停止监控
const stopMonitoring = () => {
  if (monitorInterval) {
    clearInterval(monitorInterval)
    monitorInterval = null
  }
  // 清空前一帧数据
  Object.keys(prevFrames).forEach(k => delete prevFrames[k])
  isMonitoring.value = false
  addLog('AI信号源监控已停止', 'info')
}

// 检测信号源活跃度
const checkSourceActivity = async () => {
  const now = Date.now()

  for (const sourceId of enabledSourceIds.value) {
    try {
      const activity = await computeActivity(sourceId)
      sourceActivity.value[sourceId] = activity
    } catch (e) {
      sourceActivity.value[sourceId] = 0
    }
  }

  // 找出最活跃的信号源
  let maxActivity = 0
  let maxSourceId = ''
  for (const [sid, activity] of Object.entries(sourceActivity.value)) {
    if (enabledSourceIds.value.includes(sid) && activity > maxActivity) {
      maxActivity = activity
      maxSourceId = sid
    }
  }

  // 切换条件：
  // 1. 最活跃源不是当前画面
  // 2. 活跃度超过阈值
  // 3. 超过切换延迟时间
  // 4. 当前活跃源活跃度明显低于最活跃源（差值 > 20%）
  const currentActivity = currentActiveSourceId.value ? (sourceActivity.value[currentActiveSourceId.value] || 0) : 0
  if (maxSourceId &&
      maxSourceId !== currentActiveSourceId.value &&
      maxActivity > activityThreshold.value &&
      (maxActivity - currentActivity) > 20 &&
      now - lastSwitchTime > switchDelay.value) {
    await switchToSource(maxSourceId, maxActivity)
  }
}

// 切换到指定信号源
const switchToSource = async (sourceId, activity = 0) => {
  const source = cameraSources.value.find(s => s.id === sourceId)
  if (!source) return

  currentActiveSourceId.value = sourceId
  lastSwitchTime = Date.now()

  // 触发全局信号源切换事件
  window.dispatchEvent(new CustomEvent('ai-auto-switch-source', {
    detail: {
      sourceId,
      sourceName: source.name,
      activity: activity.toFixed(1)
    }
  }))

  addLog(`自动切换至: ${source.name} (活跃度: ${activity.toFixed(0)}%)`, 'success')
}

// 监听信号源变化
watch(cameraSources, (newSources) => {
  // 移除已不存在的源
  enabledSourceIds.value = enabledSourceIds.value.filter(id =>
    newSources.some(s => s.id === id)
  )
  // 清理缓存
  Object.keys(prevFrames).forEach(k => {
    if (!newSources.some(s => s.id === k)) delete prevFrames[k]
  })
  Object.keys(faceCounts).forEach(k => {
    if (!newSources.some(s => s.id === k)) delete faceCounts[k]
  })
}, { deep: true })

onMounted(() => {
  // 恢复配置
  try {
    const saved = localStorage.getItem('ai-source-switch-config')
    if (saved) {
      const config = JSON.parse(saved)
      isEnabled.value = config.isEnabled || false
      detectTypes.value = config.detectTypes || ['motion', 'person']
      enabledSourceIds.value = config.enabledSourceIds || []
      switchDelay.value = config.switchDelay || 1500
      activityThreshold.value = config.activityThreshold || 30
    }
  } catch { }

  if (isEnabled.value) {
    startMonitoring()
  }
})

onUnmounted(() => {
  stopMonitoring()
  localStorage.setItem('ai-source-switch-config', JSON.stringify({
    isEnabled: isEnabled.value,
    detectTypes: detectTypes.value,
    enabledSourceIds: enabledSourceIds.value,
    switchDelay: switchDelay.value,
    activityThreshold: activityThreshold.value
  }))
})

defineExpose({
  getCurrentActiveSource: () => currentActiveSourceId.value,
  forceSwitch: switchToSource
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
$divider: #2A2E35;

.ai-source-panel {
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

  .switch-group {
    display: flex;
    align-items: center;
    gap: 12px;

    .switch-label {
      font-size: 13px;
      font-weight: 500;
      color: $text-primary;
    }
  }

  .status-badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    background: rgba($text-hint, 0.15);
    color: $text-hint;

    &.active {
      background: rgba($success, 0.15);
      color: $success;
    }
  }
}

.section-label {
  font-size: 12px;
  color: $text-secondary;
  font-weight: 500;
  margin-bottom: 8px;
  display: block;
}

.detect-type-section {
  .type-options {
    display: flex;
    gap: 16px;

    :deep(.el-checkbox) {
      color: $text-primary;
      font-size: 12px;

      .el-checkbox__label {
        font-size: 12px;
      }
    }
  }
}

.source-list-section {
  flex: 1;
  min-height: 0;

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;

    .section-hint {
      font-size: 11px;
      color: $text-hint;
    }
  }
}

.source-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.source-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 10px 12px;
  background: $bg-row;
  border-radius: 6px;
  border: 1.5px solid transparent;
  transition: all 0.15s ease;

  &:hover {
    background: $bg-row-hover;
  }

  &.active {
    border-color: $accent;
    background: rgba($accent, 0.08);
  }

  .source-info {
    display: flex;
    justify-content: space-between;
    align-items: center;

    :deep(.el-checkbox) {
      color: $text-primary;
      font-size: 12px;

      .el-checkbox__label {
        font-size: 12px;
      }
    }

    .source-type {
      font-size: 10px;
      color: $text-hint;
      padding: 1px 6px;
      background: rgba($text-hint, 0.1);
      border-radius: 3px;
    }
  }

  .activity-indicator {
    display: flex;
    align-items: center;
    gap: 8px;

    .activity-bar-bg {
      flex: 1;
      height: 4px;
      background: rgba($accent, 0.15);
      border-radius: 2px;
      overflow: hidden;

      .activity-bar-fill {
        height: 100%;
        background: $accent;
        border-radius: 2px;
        transition: width 0.3s ease;
      }
    }

    .activity-text {
      font-size: 10px;
      color: $text-secondary;
      min-width: 28px;
      text-align: right;
    }
  }

  .active-badge {
    font-size: 10px;
    color: $accent-light;
    background: rgba($accent, 0.15);
    padding: 2px 8px;
    border-radius: 4px;
    align-self: flex-start;
  }
}

.empty-hint {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 32px 0;
  color: $text-hint;
  font-size: 12px;

  .el-icon {
    font-size: 32px;
    opacity: 0.5;
  }
}

.params-section {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .param-row {
    display: flex;
    align-items: center;
    gap: 12px;

    label {
      font-size: 11px;
      color: $text-secondary;
      min-width: 70px;
      flex-shrink: 0;
    }

    .el-slider {
      flex: 1;
      min-width: 0;
    }

    .param-value {
      font-size: 11px;
      color: $accent-light;
      min-width: 45px;
      text-align: right;
      flex-shrink: 0;
    }
  }
}

.log-section {
  display: flex;
  flex-direction: column;
  gap: 6px;

  .log-header {
    display: flex;
    justify-content: space-between;
    align-items: center;

    span {
      font-size: 11px;
      color: $text-secondary;
    }
  }

  .log-list {
    max-height: 120px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px;
    background: $bg-row;
    border-radius: 4px;

    &::-webkit-scrollbar {
      width: 3px;
    }

    &::-webkit-scrollbar-thumb {
      background: rgba($text-hint, 0.3);
      border-radius: 3px;
    }
  }

  .log-item {
    display: flex;
    gap: 8px;
    font-size: 10px;
    line-height: 1.4;

    .log-time {
      color: $text-hint;
      flex-shrink: 0;
    }

    .log-msg {
      color: $text-secondary;

      &.success {
        color: $success;
      }

      &.error {
        color: #EF4444;
      }
    }
  }
}
</style>
