<template>
  <div class="ai-source-panel">
    <!-- 顶部开关 -->
    <div class="panel-header">
      <div class="switch-group">
        <span class="switch-label">智能切换</span>
        <el-switch
          v-model="isEnabled"
          active-text="开启"
          inactive-text="关闭"
          @change="handleEnableChange"
        />
      </div>
      <div
        v-if="isEnabled"
        class="status-badge"
        :class="{ active: isMonitoring }"
      >
        {{ isMonitoring ? '监控中' : '未启动' }}
      </div>
    </div>

    <!-- 识别类型选择 -->
    <div
      v-if="isEnabled"
      class="detect-type-section"
    >
      <div class="type-row">
        <span class="row-label">识别目标</span>
        <el-radio-group
          v-model="detectType"
          size="small"
          class="type-radios"
        >
          <el-radio-button value="person">
            人员识别
          </el-radio-button>
          <el-radio-button value="hand">
            手部识别
          </el-radio-button>
        </el-radio-group>
      </div>
    </div>

    <!-- 信号源列表 -->
    <div class="source-list-section">
      <div class="section-header">
        <span class="section-label">信号源列表</span>
        <span class="section-hint">勾选参与切换</span>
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
            <label class="custom-checkbox">
              <input
                type="checkbox"
                :checked="enabledSourceIds.includes(source.id)"
                :disabled="!isEnabled"
                @change="handleSourceCheck(source.id, $event.target.checked)"
              >
              <span class="checkbox-label">{{ source.name }}</span>
            </label>
            <span class="source-type">{{ getSourceTypeLabel(source.type) }}</span>
          </div>

          <!-- 活跃度指示器 -->
          <div
            v-if="isEnabled && enabledSourceIds.includes(source.id)"
            class="activity-indicator"
          >
            <div class="activity-bar-bg">
              <div
                class="activity-bar-fill"
                :style="{ width: (sourceActivity[source.id] || 0) + '%' }"
              />
            </div>
            <span class="activity-text">{{ Math.round(sourceActivity[source.id] || 0) }}%</span>
          </div>

          <!-- 当前活跃标记 -->
          <div
            v-if="currentActiveSourceId === source.id"
            class="active-badge"
          >
            当前画面
          </div>
        </div>

        <div
          v-if="cameraSources.length === 0"
          class="empty-hint"
        >
          <el-icon><VideoCamera /></el-icon>
          <span>暂无摄像头信号源</span>
        </div>
      </div>
    </div>

    <!-- 日志输出 -->
    <div
      v-if="isEnabled && logs.length > 0"
      class="log-section"
    >
      <div class="log-header">
        <span>切换日志</span>
        <el-button
          link
          type="primary"
          size="small"
          @click="logs = []"
        >
          清空
        </el-button>
      </div>
      <div
        ref="logRef"
        class="log-list"
      >
        <div
          v-for="(log, idx) in logs.slice(-20)"
          :key="idx"
          class="log-item"
        >
          <span class="log-time">{{ log.time }}</span>
          <span
            class="log-msg"
            :class="log.type"
          >{{ log.message }}</span>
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

// Props
const props = defineProps({
  // 保留空 props 以便未来扩展，当前不依赖外部传入数据
  // 摄像头信号源直接从 sourceStore.previewSources 获取
})

// 状态
const isEnabled = ref(false)
const isMonitoring = ref(false)
const detectType = ref('person') // 识别目标：person 或 hand
const enabledSourceIds = ref([])
const currentActiveSourceId = ref('')
const sourcePersonScore = ref({})
const sourceHandScore = ref({})
const sourceActivity = ref({})
const logs = ref([])
const logRef = ref(null)

// 监控定时器
let monitorInterval = null
const faceDetectInterval = null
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

// 每个信号源的手部检测结果（缓存）
const handCounts = {} // sourceId -> { count, timestamp }

// 获取已添加到预览区域的信号源
const cameraSources = computed(() => {
  // 直接使用 previewSources，不限制类型，所有在预览区的信号源都参与切换
  return sourceStore.previewSources || []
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
    video: '视频文件',
    screenShare: '屏幕共享',
    desktop: '桌面捕获',
    airplay: 'AirPlay',
    wincap: '窗口捕获'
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
 * 通过多种方案查找视频元素，增加调试信息
 */
const getVideoElementForSource = (sourceId) => {
  console.log('[AiSourceSwitchPanel] 查找视频元素:', sourceId)

  // 获取原始信号源对象，用于查找 originalStreamId
  const originalSource = sourceStore.sources.find(s => s.id === sourceId)
  const originalStreamId = originalSource?.originalStreamId || originalSource?.streamId || sourceId
  console.log('[AiSourceSwitchPanel] 原始信号源:', {
    sourceId,
    originalStreamId,
    hasOriginalSource: !!originalSource,
    sourceType: originalSource?.type
  })

  // 方案1：通过VideoGrid的.video-item[data-source-id]查找内部的video元素
  const grid = document.querySelector('.video-grid')
  console.log('[AiSourceSwitchPanel] .video-grid存在:', !!grid)

  if (grid) {
    // 尝试直接匹配
    let item = grid.querySelector(`.video-item[data-source-id="${sourceId}"]`)
    console.log('[AiSourceSwitchPanel] .video-item直接匹配:', !!item)

    // 如果直接匹配失败，尝试通过 originalStreamId 匹配
    if (!item && originalSource) {
      // 遍历所有 .video-item，检查其 data-source-id 是否是当前信号源的克隆源
      const allItems = grid.querySelectorAll('.video-item[data-source-id]')
      for (const el of allItems) {
        const clonedId = el.getAttribute('data-source-id')
        // 克隆源 ID 格式：${source.id}_canvas_${timestamp} 或 media_${timestamp}
        // 检查 clonedId 是否包含原始 sourceId 或 originalStreamId
        if (clonedId.includes(sourceId) || clonedId.includes(originalStreamId)) {
          item = el
          console.log('[AiSourceSwitchPanel] 通过克隆源ID匹配找到:', clonedId)
          break
        }
      }
    }

    if (item) {
      // 使用宽松选择器查找video元素
      const video = item.querySelector('video')
      console.log('[AiSourceSwitchPanel] video元素找到:', !!video)

      if (video) {
        console.log('[AiSourceSwitchPanel] video详情:', {
          readyState: video.readyState,
          videoWidth: video.videoWidth,
          videoHeight: video.videoHeight,
          paused: video.paused,
          currentTime: video.currentTime,
          src: video.src?.substring(0, 50),
          className: video.className
        })

        // 放宽条件：只要readyState >= 2且videoWidth > 0
        if (video.readyState >= 2 && video.videoWidth > 0) {
          console.log('[AiSourceSwitchPanel] ✅ 找到可用视频元素:', sourceId)
          return video
        }
          console.warn('[AiSourceSwitchPanel] video元素存在但状态不满足:', sourceId)

      } else {
        console.warn('[AiSourceSwitchPanel] .video-item内没有video元素')
        // 列出item内所有元素标签
        const allTags = Array.from(item.querySelectorAll('*')).map(el => el.tagName.toLowerCase())
        console.log('[AiSourceSwitchPanel] .video-item内所有标签:', [...new Set(allTags)])
      }
    } else {
      console.warn('[AiSourceSwitchPanel] 没有找到匹配的.video-item')
      // 列出所有.video-item的data-source-id用于调试
      const allItems = grid.querySelectorAll('.video-item[data-source-id]')
      const ids = Array.from(allItems).map(el => ({
        id: el.getAttribute('data-source-id'),
        index: el.getAttribute('data-index')
      }))
      console.log('[AiSourceSwitchPanel] 当前所有video-item:', ids)
    }
  }

  // 方案2：通过预览栏查找（使用.preview-item）
  const previewItem = document.querySelector(`.preview-item[data-source-id="${sourceId}"]`)
  console.log('[AiSourceSwitchPanel] .preview-item直接匹配:', !!previewItem)

  if (!previewItem && originalSource) {
    // 尝试通过 originalStreamId 匹配预览栏
    const allPreviewItems = document.querySelectorAll('.preview-item[data-source-id]')
    for (const el of allPreviewItems) {
      const previewId = el.getAttribute('data-source-id')
      if (previewId.includes(sourceId) || previewId.includes(originalStreamId)) {
        console.log('[AiSourceSwitchPanel] 通过预览栏克隆源ID匹配找到:', previewId)
        const video = el.querySelector('video')
        if (video && video.readyState >= 2 && video.videoWidth > 0) {
          console.log('[AiSourceSwitchPanel] ✅ 通过预览栏找到视频:', sourceId)
          return video
        }
      }
    }
  }

  if (previewItem) {
    const video = previewItem.querySelector('video')
    if (video && video.readyState >= 2 && video.videoWidth > 0) {
      console.log('[AiSourceSwitchPanel] ✅ 通过预览栏找到视频:', sourceId)
      return video
    }
  }

  // 方案3：遍历所有video元素
  const allVideos = document.querySelectorAll('video')
  console.log('[AiSourceSwitchPanel] 页面中video总数:', allVideos.length)

  for (const video of allVideos) {
    if (video.readyState >= 2 && video.videoWidth > 0) {
      const parent = video.closest('.video-item[data-source-id], .preview-item[data-source-id]')
      if (parent) {
        const parentId = parent.getAttribute('data-source-id')
        // 直接匹配或通过 originalStreamId 匹配
        if (parentId === sourceId ||
            parentId.includes(sourceId) ||
            parentId.includes(originalStreamId)) {
          console.log('[AiSourceSwitchPanel] ✅ 通过遍历找到视频:', sourceId, 'parentId:', parentId)
          return video
        }
      }
    }
  }

  console.warn('[AiSourceSwitchPanel] ❌ 未找到视频元素:', sourceId)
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
 * 检测人员数量
 * 优先使用浏览器原生FaceDetector，不支持时使用YOLO检测器
 */
let yoloDetector = null
const detectPersons = async (video) => {
  console.log('[AiSourceSwitchPanel] detectPersons 开始检测', {
    videoWidth: video.videoWidth,
    videoHeight: video.videoHeight,
    readyState: video.readyState,
    hasFaceDetector: 'FaceDetector' in window
  })

  try {
    // 尝试使用浏览器原生 FaceDetector
    if ('FaceDetector' in window) {
      console.log('[AiSourceSwitchPanel] 使用 FaceDetector 检测人员')
      const detector = new FaceDetector({ fastMode: true, maxDetectedFaces: 10 })
      const faces = await detector.detect(video)
      console.log('[AiSourceSwitchPanel] FaceDetector 检测结果:', faces.length, '个面部')
      if (faces.length > 0) {return faces.length}
    } else {
      console.log('[AiSourceSwitchPanel] 浏览器不支持 FaceDetector，使用 YOLO 检测器')
    }

    // FaceDetector 不可用或未检测到，使用 YOLO 检测器
    if (!yoloDetector) {
      console.log('[AiSourceSwitchPanel] 加载 YOLO 模型...')
      try {
        // 复用 visionStore 的检测器（离线本地模型 / 降级完整逻辑）
        const { useVisionStore } = await import('@/stores/visionStore')
        const visionStore = useVisionStore()

        if (visionStore.yoloModel) {
          yoloDetector = visionStore.yoloModel
          console.log('[AiSourceSwitchPanel] 复用 visionStore 已加载的 YOLO 检测器')
        } else {
          await visionStore.preloadYoloModel()
          yoloDetector = visionStore.yoloModel
          if (yoloDetector) {
            console.log('[AiSourceSwitchPanel] YOLO 模型加载成功 (via visionStore)')
          } else {
            console.warn('[AiSourceSwitchPanel] YOLO 模型不可用，visionStore 降级模式')
            return 0
          }
        }
      } catch (e) {
        console.warn('[AiSourceSwitchPanel] YOLO 模型加载失败:', e)
        return 0
      }
    }

    // 将 video 帧绘制到 canvas 供 YOLO 检测
    const canvas = document.createElement('canvas')
    canvas.width = video.videoWidth || 320
    canvas.height = video.videoHeight || 240
    const ctx = canvas.getContext('2d')
    ctx.drawImage(video, 0, 0, canvas.width, canvas.height)
    console.log('[AiSourceSwitchPanel] 视频帧已绘制到 canvas', { canvasWidth: canvas.width, canvasHeight: canvas.height })

    console.log('[AiSourceSwitchPanel] 开始 YOLO 检测...')
    const results = await yoloDetector(canvas, { threshold: 0.3 })
    console.log('[AiSourceSwitchPanel] YOLO 检测结果:', results)

    // YOLO 检测到的 person 类别
    const personCount = results.filter(r => r.label === 'person').length
    console.log('[AiSourceSwitchPanel] 检测到人员数量:', personCount)
    return personCount
  } catch (e) {
    console.error('[AiSourceSwitchPanel] detectPersons 异常:', e)
    return 0
  }
}

/**
 * 使用浏览器原生HandDetector检测手部数量
 * 如果浏览器不支持则返回0
 */
const detectHands = async (video) => {
  if (!('HandDetector' in window)) {return 0}
  try {
    const detector = new HandDetector({ fastMode: true, maxDetectedHands: 4 })
    const hands = await detector.detect(video)
    return hands.length
  } catch {
    return 0
  }
}

/**
 * 计算信号源的综合活跃度
 * 根据当前选择的识别目标，检测对应目标数量
 */
const computeActivity = async (sourceId) => {
  const video = getVideoElementForSource(sourceId)
  if (!video) {
    return 0
  }

  let score = 0

  if (detectType.value === 'person') {
    // 人员识别模式：检测人员数量
    const cached = faceCounts[sourceId]
    const now = Date.now()
    let personCount = 0
    if (cached && now - cached.timestamp < 3000) {
      personCount = cached.count
    } else {
      personCount = await detectPersons(video)
      faceCounts[sourceId] = { count: personCount, timestamp: now }
    }
    sourcePersonScore.value[sourceId] = personCount
    // 只要检测到人员，就返回高活跃度
    score = personCount > 0 ? 100 : 0
  } else if (detectType.value === 'hand') {
    // 手部识别模式：检测手部数量
    const cached = handCounts[sourceId]
    const now = Date.now()
    let handCount = 0
    if (cached && now - cached.timestamp < 3000) {
      handCount = cached.count
    } else {
      handCount = await detectHands(video)
      handCounts[sourceId] = { count: handCount, timestamp: now }
    }
    sourceHandScore.value[sourceId] = handCount
    // 只要检测到手部，就返回高活跃度
    score = handCount > 0 ? 100 : 0
  }

  return Math.min(100, score)
}

// 处理信号源勾选
const handleSourceCheck = (sourceId, checked) => {
  if (checked) {
    if (!enabledSourceIds.value.includes(sourceId)) {
      enabledSourceIds.value.push(sourceId)
    }
  } else {
    enabledSourceIds.value = enabledSourceIds.value.filter(id => id !== sourceId)
  }
}

// 启用/禁用AI切换
const handleEnableChange = async (val) => {
  if (val) {
    // 先清理无效 ID（防止 localStorage 残留的旧会话 ID）
    const currentIds = new Set(cameraSources.value.map(s => s.id))
    enabledSourceIds.value = enabledSourceIds.value.filter(id => currentIds.has(id))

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
    addLog('智能切换监控已启动', 'success')
    addLog(`识别目标: ${detectType.value === 'person' ? '人员识别' : '手部识别'}`, 'info')

    // 启动检测循环（每500ms）
    monitorInterval = setInterval(async () => {
      await checkSourceActivity()
    }, 500)

  } catch (err) {
    ElMessage.error('启动智能切换失败: ' + err.message)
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
  Object.keys(faceCounts).forEach(k => delete faceCounts[k])
  Object.keys(handCounts).forEach(k => delete handCounts[k])
  isMonitoring.value = false
  addLog('智能切换监控已停止', 'info')
}

// 检测信号源活跃度
const checkSourceActivity = async () => {
  const now = Date.now()

  console.log('[AiSourceSwitchPanel] checkSourceActivity 开始', {
    enabledSourceIds: enabledSourceIds.value,
    detectType: detectType.value,
    currentActiveSourceId: currentActiveSourceId.value
  })

  // 检测所有已启用的信号源
  for (const sourceId of enabledSourceIds.value) {
    try {
      const activity = await computeActivity(sourceId)
      sourceActivity.value[sourceId] = activity
      console.log('[AiSourceSwitchPanel] 信号源活跃度:', sourceId, 'activity:', activity,
        'personScore:', sourcePersonScore.value[sourceId],
        'handScore:', sourceHandScore.value[sourceId])
    } catch (e) {
      console.error('[AiSourceSwitchPanel] 检测信号源失败:', sourceId, e)
      sourceActivity.value[sourceId] = 0
    }
  }

  // 查找检测到目标的信号源（活跃度为100表示检测到目标）
  let targetSourceId = ''
  let targetScore = 0

  for (const [sid, activity] of Object.entries(sourceActivity.value)) {
    if (enabledSourceIds.value.includes(sid) && activity >= 100) {
      targetSourceId = sid
      targetScore = activity
      console.log('[AiSourceSwitchPanel] 找到目标信号源:', sid, 'activity:', activity)
      break
    }
  }

  // 切换条件：
  // 1. 找到检测到目标的信号源
  // 2. 不是当前画面的信号源
  // 3. 超过切换间隔时间（防止频繁切换）
  const canSwitch = targetSourceId &&
      targetSourceId !== currentActiveSourceId.value &&
      now - lastSwitchTime > 2000

  console.log('[AiSourceSwitchPanel] 切换条件检查:', {
    targetSourceId,
    currentActiveSourceId: currentActiveSourceId.value,
    timeSinceLastSwitch: now - lastSwitchTime,
    canSwitch
  })

  if (canSwitch) {
    console.log('[AiSourceSwitchPanel] 执行切换:', targetSourceId)
    await switchToSource(targetSourceId, targetScore)
  }
}

// 切换到指定信号源
const switchToSource = async (sourceId, score = 0) => {
  const source = cameraSources.value.find(s => s.id === sourceId)
  if (!source) {return}

  currentActiveSourceId.value = sourceId
  lastSwitchTime = Date.now()

  const targetLabel = detectType.value === 'person' ? '人员' : '手部'
  const targetCount = detectType.value === 'person'
    ? (sourcePersonScore.value[sourceId] || 0)
    : (sourceHandScore.value[sourceId] || 0)

  // 触发全局信号源切换事件
  window.dispatchEvent(new CustomEvent('ai-auto-switch-source', {
    detail: {
      sourceId,
      sourceName: source.name,
      activity: score.toFixed(1),
      detectType: detectType.value,
      personCount: sourcePersonScore.value[sourceId] || 0,
      handCount: sourceHandScore.value[sourceId] || 0
    }
  }))

  addLog(`自动切换至: ${source.name} (检测到${targetLabel}: ${targetCount})`, 'success')
}

// 监听信号源变化
watch(cameraSources, (newSources) => {
  // 移除已不存在的源
  enabledSourceIds.value = enabledSourceIds.value.filter(id =>
    newSources.some(s => s.id === id)
  )
  // 清理缓存
  Object.keys(prevFrames).forEach(k => {
    if (!newSources.some(s => s.id === k)) {delete prevFrames[k]}
  })
  Object.keys(faceCounts).forEach(k => {
    if (!newSources.some(s => s.id === k)) {delete faceCounts[k]}
  })
  Object.keys(handCounts).forEach(k => {
    if (!newSources.some(s => s.id === k)) {delete handCounts[k]}
  })
}, { deep: true })

onMounted(() => {
  // 恢复配置
  try {
    const saved = localStorage.getItem('ai-source-switch-config')
    if (saved) {
      const config = JSON.parse(saved)
      isEnabled.value = config.isEnabled || false
      detectType.value = config.detectType || 'person'
      enabledSourceIds.value = config.enabledSourceIds || []
    }
  } catch { }

  // 立即清理不在当前 cameraSources 中的无效 ID（防止 localStorage 中残留旧会话的 ID）
  const currentIds = new Set(cameraSources.value.map(s => s.id))
  const beforeLen = enabledSourceIds.value.length
  enabledSourceIds.value = enabledSourceIds.value.filter(id => currentIds.has(id))
  if (beforeLen !== enabledSourceIds.value.length) {
    console.log('[AiSourceSwitchPanel] onMounted 清理了无效的 enabledSourceIds:',
      `清理前 ${beforeLen} 个, 清理后 ${enabledSourceIds.value.length} 个`)
  }

  if (isEnabled.value) {
    startMonitoring()
  }
})

onUnmounted(() => {
  stopMonitoring()
  localStorage.setItem('ai-source-switch-config', JSON.stringify({
    isEnabled: isEnabled.value,
    detectType: detectType.value,
    enabledSourceIds: enabledSourceIds.value
  }))
})

defineExpose({
  getCurrentActiveSource: () => currentActiveSourceId.value,
  forceSwitch: switchToSource
})
</script>

<style lang="scss" scoped>
$bg-panel: var(--oem-panel-bg, #0A0F18);
$bg-row: var(--oem-panel-bg-2, #0E1522);
$bg-row-hover: var(--oem-hover, #16202E);
$text-primary: var(--oem-text, #D6DFE9);
$text-secondary: var(--oem-text-dim, #7D8DA1);
$text-hint: var(--oem-text-dim, #7D8DA1);
$accent: var(--oem-primary, #3B82F6);
$accent-light: #60A5FA;
$success: #10B981;
$divider: var(--oem-border, #1B2432);

.ai-source-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 10px;
  gap: 10px;
  overflow: hidden;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-bottom: 10px;
  border-bottom: 1px solid $divider;

  .switch-group {
    display: flex;
    align-items: center;
    gap: 10px;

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
  display: flex;
  flex-direction: column;
  gap: 6px;

  .type-row {
    display: flex;
    align-items: center;
    gap: 8px;

    .row-label {
      font-size: 12px;
      color: $text-secondary;
      font-weight: 500;
      white-space: nowrap;
      min-width: 56px;
      flex-shrink: 0;
    }

    .type-checks {
      display: flex;
      flex-wrap: wrap;
      gap: 2px 12px;
      flex: 1;
      min-width: 0;

      :deep(.el-checkbox) {
        color: $text-primary;
        font-size: 12px;
        margin-right: 0;

        .el-checkbox__label {
          font-size: 12px;
        }
      }
    }

    .mode-radios {
      display: flex;
      flex-wrap: wrap;
      gap: 2px;
      flex: 1;
      min-width: 0;

      :deep(.el-radio-button__inner) {
        font-size: 11px;
        padding: 3px 8px;
        border-radius: 4px;
      }
    }
  }
}

.source-list-section {
  flex: 1;
  min-height: 80px;
  display: flex;
  flex-direction: column;
  overflow: hidden;

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
    flex-shrink: 0;

    .section-hint {
      font-size: 11px;
      color: $text-hint;
    }
  }

  .source-list {
    flex: 1;
    overflow: hidden;
    min-height: 0;
    padding-right: 2px;
    display: flex;
    flex-direction: column;
    gap: 6px;

    &::-webkit-scrollbar {
      width: 3px;
    }

    &::-webkit-scrollbar-thumb {
      background: rgba($text-hint, 0.3);
      border-radius: 3px;
    }
  }
}

.source-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 10px;
  background: $bg-row;
  border-radius: 6px;
  border: 1.5px solid transparent;
  transition: all 0.15s ease;
  flex-shrink: 0;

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
  gap: 10px;
  padding: 10px;
  background: $bg-row;
  border-radius: 6px;
  flex-shrink: 0;

  .param-row {
    display: flex;
    align-items: center;
    gap: 8px;

    label {
      font-size: 11px;
      color: $text-secondary;
      min-width: 60px;
      flex-shrink: 0;
    }

    .el-slider {
      flex: 1;
      min-width: 0;

      :deep(.el-slider__runway) {
        margin: 8px 0;
      }
    }

    .param-value {
      font-size: 11px;
      color: $accent-light;
      min-width: 40px;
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
    overflow: hidden;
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
