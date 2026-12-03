<template>
  <div class="sop-execution-panel">
    <!-- SOP信息头部 -->
    <div class="sop-header">
      <div class="sop-info">
        <h3>{{ currentSOP?.name || '未选择SOP' }}</h3>
        <p>{{ currentSOP?.description }}</p>
      </div>
      <div class="sop-controls">
        <!-- 检测模式切换 -->
        <el-radio-group
          v-model="detectionMode"
          size="small"
          style="margin-right: 10px;"
        >
          <el-radio-button value="mock">
            模拟模式
          </el-radio-button>
          <el-radio-button value="real">
            真实摄像头
          </el-radio-button>
        </el-radio-group>

        <el-button
          v-if="!isRunning"
          type="success"
          size="large"
          @click="startSOP"
        >
          ▶️ 开始执行
        </el-button>
        <el-button
          v-else-if="isRunning"
          type="warning"
          size="large"
          @click="pauseSOP"
        >
          ⏸️ 暂停
        </el-button>
        <el-button
          v-else-if="isPaused"
          type="success"
          size="large"
          @click="resumeSOP"
        >
          ▶️ 恢复
        </el-button>
        <el-button
          v-if="isRunning || isPaused"
          type="danger"
          size="large"
          @click="stopSOP"
        >
          ⏹️ 停止
        </el-button>
      </div>
    </div>

    <!-- 摄像头预览 -->
    <div
      v-if="detectionMode === 'real'"
      class="camera-preview"
    >
      <div class="preview-header">
        <span class="preview-icon">📹</span>
        <span class="preview-title">摄像头预览</span>
        <span
          :class="['preview-status', cameraActive ? 'active' : 'inactive']"
        >
          {{ cameraActive ? '● 已开启' : '○ 未开启' }}
        </span>
      </div>
      <div class="preview-container">
        <video
          ref="cameraVideo"
          autoplay
          muted
          playsinline
          class="camera-video"
        />
        <canvas
          ref="detectionCanvas"
          class="detection-overlay"
        />
      </div>
    </div>

    <!-- 实时状态 -->
    <div class="realtime-status">
      <el-row :gutter="20">
        <el-col :span="6">
          <div class="status-card">
            <div class="status-icon">
              ⏱️
            </div>
            <div class="status-value">
              {{ formatDuration(elapsedTime) }}
            </div>
            <div class="status-label">
              已用时间
            </div>
          </div>
        </el-col>
        <el-col :span="6">
          <div class="status-card">
            <div class="status-icon">
              📊
            </div>
            <div class="status-value">
              {{ currentScore.toFixed(1) }}%
            </div>
            <div class="status-label">
              当前得分
            </div>
          </div>
        </el-col>
        <el-col :span="6">
          <div class="status-card">
            <div class="status-icon">
              ✅
            </div>
            <div class="status-value">
              {{ completedSteps }}/{{ totalSteps }}
            </div>
            <div class="status-label">
              完成步骤
            </div>
          </div>
        </el-col>
        <el-col :span="6">
          <div class="status-card">
            <div class="status-icon">
              ⚠️
            </div>
            <div class="status-value">
              {{ violations.length }}
            </div>
            <div class="status-label">
              违规次数
            </div>
          </div>
        </el-col>
      </el-row>
    </div>

    <!-- 当前步骤 -->
    <div
      v-if="currentStep"
      class="current-step"
    >
      <div class="step-indicator">
        <span class="step-badge">当前步骤</span>
        <h4>{{ currentStep.name }}</h4>
      </div>
      <p class="step-description">
        {{ currentStep.description }}
      </p>

      <div
        v-if="currentStep.expertNotes"
        class="expert-tips"
      >
        <strong>💡 专家提示:</strong>
        <span>{{ currentStep.expertNotes }}</span>
      </div>

      <!-- 需要检测的事件 -->
      <div class="required-events">
        <h5>需要检测的事件:</h5>
        <div class="event-list">
          <div
            v-for="event in currentStep.events"
            :key="event.id"
            :class="['event-item', { detected: isEventDetected(event.id) }]"
          >
            <span class="event-icon">
              {{ isEventDetected(event.id) ? '✅' : '⏳' }}
            </span>
            <span class="event-signal">{{ event.signal }}</span>
            <span class="event-confidence">
              置信度: {{ (event.confidence * 100).toFixed(0) }}%
            </span>
            <el-button
              v-if="isRunning"
              size="small"
              type="primary"
              @click="manuallyTriggerEvent(event)"
            >
              手动触发
            </el-button>
          </div>
        </div>
      </div>

      <!-- 步骤约束 -->
      <div class="step-constraints">
        <h5>约束条件:</h5>
        <div class="constraint-list">
          <div
            v-if="currentStep.constraints?.timeout"
            class="constraint-item"
          >
            <span class="constraint-icon">⏱️</span>
            <span>超时时间: {{ currentStep.constraints.timeout }}ms</span>
            <span
              v-if="stepStartTime"
              class="constraint-value"
            >
              剩余: {{ Math.max(0, currentStep.constraints.timeout - (Date.now() - stepStartTime)) }}ms
            </span>
          </div>
          <div
            v-if="currentStep.constraints?.dependencies?.length"
            class="constraint-item"
          >
            <span class="constraint-icon">🔗</span>
            <span>依赖步骤: {{ currentStep.constraints.dependencies.join(', ') }}</span>
          </div>
        </div>
      </div>
    </div>

    <!-- 步骤进度 -->
    <div class="steps-progress">
      <h4>步骤进度</h4>
      <el-timeline>
        <el-timeline-item
          v-for="(step, index) in currentSOP?.steps || []"
          :key="step.id"
          :timestamp="`步骤 ${index + 1}: ${step.name}`"
          :type="getStepStatusType(step.id)"
          :icon="getStepStatusIcon(step.id)"
        >
          <div class="timeline-content">
            <span :class="['step-status', getStepStatusType(step.id)]">
              {{ getStepStatusLabel(step.id) }}
            </span>
            <span
              v-if="getStepScore(step.id) !== null"
              class="step-score"
            >
              得分: {{ getStepScore(step.id) }}/{{ step.scoring?.weight || 10 }}
            </span>
          </div>
        </el-timeline-item>
      </el-timeline>
    </div>

    <!-- 违规记录 -->
    <div
      v-if="violations.length > 0"
      class="violations-section"
    >
      <h4>⚠️ 违规记录</h4>
      <div class="violation-list">
        <div
          v-for="(violation, index) in violations"
          :key="index"
          class="violation-item"
        >
          <span class="violation-icon">⚠️</span>
          <span class="violation-text">{{ violation.reason }}</span>
          <span class="violation-time">
            {{ formatTimestamp(violation.timestamp) }}
          </span>
        </div>
      </div>
    </div>

    <!-- 评分结果 -->
    <div
      v-if="showResults"
      class="results-section"
    >
      <h4>📊 评分结果</h4>
      <el-card>
        <div class="result-summary">
          <div class="result-score">
            <span
              class="score-value"
              :class="getScoreClass(finalScore)"
            >
              {{ finalScore.toFixed(1) }}
            </span>
            <span class="score-total">/ 100</span>
          </div>
          <div class="result-grade">
            {{ getGrade(finalScore) }}
          </div>
        </div>

        <el-divider />

        <div class="result-feedback">
          <h5>评语:</h5>
          <pre>{{ feedback }}</pre>
        </div>

        <div
          v-if="needsReview"
          class="review-notice"
        >
          <el-alert
            title="需要人工复核"
            type="warning"
            :closable="false"
            show-icon
          >
            <p>部分检测结果置信度较低，已标记待人工复核</p>
          </el-alert>
        </div>

        <div class="result-actions">
          <el-button
            type="primary"
            @click="exportResults"
          >
            💾 导出结果
          </el-button>
          <el-button @click="resetSOP">
            🔄 重新开始
          </el-button>
        </div>
      </el-card>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { SOPStateMachine } from '@/services/sopStateMachine'
import { MultiDimScoringEngine, ScoringConfig } from '@/services/multiDimScoringEngine'
import { MockDetectionService } from '@/services/mockDetectionService'
import { RealDetectionService } from '@/services/realDetectionService'

const props = defineProps({
  sop: {
    type: Object,
    required: true
  },
  detectionService: {
    type: Object,
    default: null
  }
})

const emit = defineEmits(['complete', 'violation'])

const currentSOP = ref(props.sop)
const stateMachine = ref(null)
const scoringEngine = ref(null)
const mockDetection = ref(null)
const realDetection = ref(null)

// 检测模式
const detectionMode = ref('mock') // 'mock' 或 'real'
const cameraVideo = ref(null)
const detectionCanvas = ref(null)
const cameraActive = ref(false)
const cameraStream = ref(null)

const isRunning = ref(false)
const isPaused = ref(false)
const elapsedTime = ref(0)
const currentScore = ref(0)
const completedSteps = ref(0)
const totalSteps = computed(() => currentSOP.value?.steps.length || 0)
const violations = ref([])
const showResults = ref(false)
const finalScore = ref(0)
const feedback = ref('')
const needsReview = ref(false)
const stepStartTime = ref(null)
let lastScoreReport = null

let timerInterval = null

const currentStep = computed(() => {
  if (!stateMachine.value) {return null}
  return stateMachine.value.getCurrentStep()
})

// 监听当前步骤变化，更新检测服务
watch(currentStep, (newStep) => {
  if (mockDetection.value && newStep) {
    mockDetection.value.setCurrentStepEvents(newStep.events)
    console.log('[SOPExecutionPanel] 更新模拟检测事件:', newStep.events?.map(e => e.signal))
  }

  // 更新真实检测服务的当前步骤
  if (realDetection.value && newStep) {
    const stepIndex = currentSOP.value.steps.findIndex(s => s.id === newStep.id)
    realDetection.value.setCurrentStepIndex(stepIndex)
    console.log('[SOPExecutionPanel] 更新真实检测步骤索引:', stepIndex)
  }
}, { immediate: true })

// 初始化摄像头
const initializeCamera = async () => {
  try {
    console.log('[SOPExecutionPanel] 请求摄像头权限...')
    const stream = await navigator.mediaDevices.getUserMedia({
      video: {
        width: { ideal: 640 },
        height: { ideal: 480 },
        facingMode: 'user'
      },
      audio: false
    })

    cameraStream.value = stream

    if (cameraVideo.value) {
      cameraVideo.value.srcObject = stream
      cameraActive.value = true
      console.log('[SOPExecutionPanel] 摄像头已开启')
    }

    return true
  } catch (error) {
    console.error('[SOPExecutionPanel] 摄像头开启失败:', error)
    ElMessage.error('无法访问摄像头，请检查权限设置')
    return false
  }
}

// 关闭摄像头
const closeCamera = () => {
  if (cameraStream.value) {
    cameraStream.value.getTracks().forEach(track => track.stop())
    cameraStream.value = null
    cameraActive.value = false
    console.log('[SOPExecutionPanel] 摄像头已关闭')
  }
}

onMounted(async () => {
  initializeSOP()

  // 如果默认是真实模式，初始化摄像头
  if (detectionMode.value === 'real') {
    await initializeCamera()
  }
})

onUnmounted(() => {
  stopTimer()
  closeCamera()

  // 清理真实检测服务
  if (realDetection.value) {
    realDetection.value.destroy()
    realDetection.value = null
  }
})

const initializeSOP = () => {
  stateMachine.value = new SOPStateMachine(currentSOP.value)
  scoringEngine.value = new MultiDimScoringEngine(new ScoringConfig())
  mockDetection.value = new MockDetectionService()

  // 注册事件监听
  stateMachine.value.on('step_completed', handleStepCompleted)
  stateMachine.value.on('step_failed', handleStepFailed)
  stateMachine.value.on('event_detected', handleEventDetected)

  // 注册模拟检测服务监听
  mockDetection.value.onEventDetected((event) => {
    if (stateMachine.value) {
      stateMachine.value.handleDetectedEvent(event)
    }
  })
}

const startSOP = async () => {
  if (!stateMachine.value) {
    initializeSOP()
  }

  stateMachine.value.start()
  isRunning.value = true
  isPaused.value = false
  showResults.value = false

  // 根据检测模式启动不同的服务
  if (detectionMode.value === 'real') {
    // 真实摄像头模式
    if (!cameraActive.value) {
      const success = await initializeCamera()
      if (!success) {
        ElMessage.warning('摄像头启动失败，切换到模拟模式')
        detectionMode.value = 'mock'
      }
    }

    if (cameraActive.value && cameraVideo.value) {
      // 初始化真实检测服务
      realDetection.value = new RealDetectionService(cameraVideo.value, currentSOP.value)
      await realDetection.value.initialize()

      // 注册事件监听
      realDetection.value.onEventDetected((event) => {
        if (stateMachine.value) {
          stateMachine.value.handleDetectedEvent(event)
        }
      })

      // 启动检测
      await realDetection.value.start()
      ElMessage.success('SOP执行已开始，使用真实摄像头检测')
    } else {
      // 回退到模拟模式
      detectionMode.value = 'mock'
      if (mockDetection.value) {
        mockDetection.value.startAutoDetection()
      }
      ElMessage.warning('摄像头不可用，使用模拟模式')
    }
  } else {
    // 模拟模式
    if (mockDetection.value) {
      mockDetection.value.startAutoDetection()
    }
    ElMessage.success('SOP执行已开始，系统将自动模拟检测事件')
  }

  startTimer()
}

const pauseSOP = () => {
  stateMachine.value.pause()
  isPaused.value = true
  stopTimer()
  ElMessage.info('SOP执行已暂停')
}

const resumeSOP = () => {
  stateMachine.value.resume()
  isPaused.value = false
  startTimer()
  ElMessage.success('SOP执行已恢复')
}

const stopSOP = () => {
  stateMachine.value.stop()
  isRunning.value = false
  isPaused.value = false

  // 停止检测服务
  if (detectionMode.value === 'real' && realDetection.value) {
    realDetection.value.stop()
  } else if (mockDetection.value) {
    mockDetection.value.stopAutoDetection()
  }

  stopTimer()

  // 计算最终得分
  calculateFinalScore()
  showResults.value = true

  emit('complete', {
    score: finalScore.value,
    violations: violations.value,
    duration: elapsedTime.value,
    report: lastScoreReport
  })

  ElMessage.info('SOP执行已停止')
}

const resetSOP = () => {
  stateMachine.value.reset()
  isRunning.value = false
  isPaused.value = false
  elapsedTime.value = 0
  currentScore.value = 0
  completedSteps.value = 0
  violations.value = []
  showResults.value = false
  finalScore.value = 0
  feedback.value = ''
  needsReview.value = false
  stepStartTime.value = null

  // 停止并重置检测服务
  if (detectionMode.value === 'real' && realDetection.value) {
    realDetection.value.stop()
    realDetection.value.destroy()
    realDetection.value = null
  } else if (mockDetection.value) {
    mockDetection.value.stopAutoDetection()
    mockDetection.value.clearEvents()
  }

  stopTimer()
  ElMessage.success('SOP已重置')
}

const startTimer = () => {
  stopTimer()
  timerInterval = setInterval(() => {
    elapsedTime.value++

    // 更新当前得分
    if (stateMachine.value) {
      currentScore.value = stateMachine.value.calculateTotalScore()
      completedSteps.value = stateMachine.value.stepStates
        ? [...stateMachine.value.stepStates.values()].filter(s => s.status === 'completed').length
        : 0
      violations.value = stateMachine.value.getViolations()
    }
  }, 1000)
}

const stopTimer = () => {
  if (timerInterval) {
    clearInterval(timerInterval)
    timerInterval = null
  }
}

const handleStepCompleted = (data) => {
  console.log('[SOPExecutionPanel] 步骤完成:', data.step, '得分:', data.score)
  stepStartTime.value = null
}

const handleStepFailed = (data) => {
  console.warn('[SOPExecutionPanel] 步骤失败:', data.step, '原因:', data.reason)
  violations.value = stateMachine.value.getViolations()
  emit('violation', data)
}

const handleEventDetected = (data) => {
  console.log('[SOPExecutionPanel] 事件检测:', data.step, '->', data.event.type)
}

const calculateFinalScore = () => {
  if (!stateMachine.value || !scoringEngine.value) {return}

  const executionState = {
    stepStates: Object.fromEntries(
      [...stateMachine.value.stepStates.entries()].map(([stepId, state]) => [
        stepId,
        {
          status: state.status,
          startTime: state.startTime,
          endTime: state.endTime,
          events: state.detectedEvents || [],
          violations: state.violations || [],
          score: state.score || 0,
          result: state.result || null
        }
      ])
    ),
    violations: stateMachine.value.getViolations()
  }

  const report = scoringEngine.value.calculateScore(executionState, currentSOP.value)
  finalScore.value = report.totalScore
  feedback.value = report.feedback
  needsReview.value = report.vetoTriggered || (report.violations && report.violations.length > 0 && report.violations.some(v => v.type === 'SAFETY_VIOLATION'))
  lastScoreReport = report
}

const calculateStepConfidence = (stepState) => {
  if (!stepState.detectedEvents || stepState.detectedEvents.length === 0) {
    return 1.0
  }

  const avgConfidence = stepState.detectedEvents.reduce((sum, e) => sum + (e.confidence || 1.0), 0)
    / stepState.detectedEvents.length

  return avgConfidence
}

const isEventDetected = (eventId) => {
  if (!stateMachine.value || !currentStep.value) {return false}

  const stepState = stateMachine.value.stepStates.get(currentStep.value.id)
  if (!stepState) {return false}

  return stepState.detectedEvents.some(e => e.matchedEvent === eventId)
}

const getStepStatusType = (stepId) => {
  if (!stateMachine.value) {return ''}

  const stepState = stateMachine.value.stepStates.get(stepId)
  if (!stepState) {return ''}

  const statusMap = {
    pending: '',
    active: 'primary',
    completed: 'success',
    failed: 'danger',
    skipped: 'info'
  }

  return statusMap[stepState.status] || ''
}

const getStepStatusIcon = (stepId) => {
  const statusType = getStepStatusType(stepId)
  const iconMap = {
    '': '○',
    primary: '●',
    success: '✓',
    danger: '✗',
    info: '○'
  }
  return iconMap[statusType] || '○'
}

const getStepStatusLabel = (stepId) => {
  const statusType = getStepStatusType(stepId)
  const labelMap = {
    '': '待执行',
    primary: '执行中',
    success: '已完成',
    danger: '失败',
    info: '已跳过'
  }
  return labelMap[statusType] || '未知'
}

const getStepScore = (stepId) => {
  if (!stateMachine.value) {return null}

  const stepState = stateMachine.value.stepStates.get(stepId)
  if (!stepState || stepState.status !== 'completed') {return null}

  return stepState.score
}

const getScoreClass = (score) => {
  if (score >= 90) {return 'score-excellent'}
  if (score >= 80) {return 'score-good'}
  if (score >= 60) {return 'score-pass'}
  return 'score-fail'
}

const getGrade = (score) => {
  if (score >= 90) {return '优秀'}
  if (score >= 80) {return '良好'}
  if (score >= 70) {return '中等'}
  if (score >= 60) {return '及格'}
  return '不及格'
}

const formatDuration = (seconds) => {
  const mins = Math.floor(seconds / 60)
  const secs = seconds % 60
  return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`
}

const formatTimestamp = (timestamp) => {
  if (!timestamp) {return ''}
  const date = new Date(timestamp)
  return date.toLocaleTimeString()
}

const exportResults = () => {
  if (!lastScoreReport) {return}

  const json = JSON.stringify(lastScoreReport, null, 2)
  const blob = new Blob([json], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `sop_results_${Date.now()}.json`
  a.click()
  URL.revokeObjectURL(url)

  ElMessage.success('评分结果已导出')
}

const manuallyTriggerEvent = (eventDef) => {
  if (mockDetection.value) {
    mockDetection.value.triggerEvent(eventDef)
    ElMessage.success(`已手动触发事件: ${eventDef.signal}`)
  }
}
</script>

<style scoped>
.sop-execution-panel {
  padding: 20px;
  background: white;
  border-radius: 8px;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
}

.sop-header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  margin-bottom: 20px;
  padding-bottom: 20px;
  border-bottom: 2px solid #f0f0f0;
}

.sop-info h3 {
  margin: 0 0 10px 0;
  font-size: 24px;
  color: #303133;
}

.sop-info p {
  margin: 0;
  color: #606266;
}

.sop-controls {
  display: flex;
  gap: 10px;
  align-items: center;
}

.camera-preview {
  margin-bottom: 20px;
  padding: 15px;
  background: #f5f7fa;
  border-radius: 8px;
  border: 1px solid #e4e7ed;
}

.preview-header {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
}

.preview-icon {
  font-size: 20px;
}

.preview-title {
  font-weight: 600;
  color: #303133;
}

.preview-status {
  margin-left: auto;
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 10px;
}

.preview-status.active {
  color: #67c23a;
  background: #f0f9ff;
}

.preview-status.inactive {
  color: #909399;
  background: #f4f4f5;
}

.preview-container {
  position: relative;
  width: 100%;
  max-width: 640px;
  margin: 0 auto;
  background: #000;
  border-radius: 6px;
  overflow: hidden;
}

.camera-video {
  width: 100%;
  height: auto;
  display: block;
}

.detection-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.realtime-status {
  margin-bottom: 30px;
}

.status-card {
  text-align: center;
  padding: 20px;
  background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
  border-radius: 8px;
  color: white;
}

.status-icon {
  font-size: 32px;
  margin-bottom: 10px;
}

.status-value {
  font-size: 28px;
  font-weight: bold;
  margin-bottom: 5px;
}

.status-label {
  font-size: 14px;
  opacity: 0.9;
}

.current-step {
  margin-bottom: 30px;
  padding: 20px;
  background: #f5f7fa;
  border-radius: 8px;
  border-left: 4px solid #409eff;
}

.step-indicator {
  display: flex;
  align-items: center;
  gap: 15px;
  margin-bottom: 15px;
}

.step-badge {
  padding: 5px 15px;
  background: #409eff;
  color: white;
  border-radius: 20px;
  font-size: 12px;
  font-weight: bold;
}

.step-indicator h4 {
  margin: 0;
  font-size: 20px;
  color: #303133;
}

.step-description {
  color: #606266;
  margin-bottom: 15px;
  line-height: 1.6;
}

.expert-tips {
  padding: 15px;
  background: #fff7e6;
  border-left: 3px solid #e6a23c;
  border-radius: 4px;
  margin-bottom: 15px;
}

.expert-tips strong {
  color: #e6a23c;
}

.required-events,
.step-constraints {
  margin-top: 15px;
}

.required-events h5,
.step-constraints h5 {
  margin: 0 0 10px 0;
  color: #606266;
  font-size: 14px;
}

.event-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.event-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px;
  background: white;
  border-radius: 6px;
  border: 1px solid #dcdfe6;
  flex-wrap: wrap;
}

.event-item.detected {
  background: #f0f9ff;
  border-color: #67c23a;
}

.event-icon {
  font-size: 18px;
}

.event-signal {
  flex: 1;
  color: #303133;
  min-width: 150px;
}

.event-confidence {
  font-size: 12px;
  color: #909399;
}

.constraint-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.constraint-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px;
  background: white;
  border-radius: 4px;
  font-size: 13px;
}

.constraint-icon {
  font-size: 16px;
}

.constraint-value {
  color: #f56c6c;
  font-weight: bold;
}

.steps-progress {
  margin-bottom: 30px;
}

.steps-progress h4 {
  margin: 0 0 15px 0;
  color: #303133;
}

.timeline-content {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.step-status {
  font-size: 13px;
  padding: 3px 10px;
  border-radius: 12px;
}

.step-status.primary {
  background: #ecf5ff;
  color: #409eff;
}

.step-status.success {
  background: #f0f9ff;
  color: #67c23a;
}

.step-status.danger {
  background: #fef0f0;
  color: #f56c6c;
}

.step-score {
  font-size: 12px;
  color: #909399;
}

.violations-section {
  margin-bottom: 30px;
  padding: 15px;
  background: #fef0f0;
  border-radius: 8px;
  border-left: 4px solid #f56c6c;
}

.violations-section h4 {
  margin: 0 0 15px 0;
  color: #f56c6c;
}

.violation-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.violation-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px;
  background: white;
  border-radius: 4px;
}

.violation-icon {
  font-size: 18px;
}

.violation-text {
  flex: 1;
  color: #303133;
}

.violation-time {
  font-size: 12px;
  color: #909399;
}

.results-section {
  margin-top: 30px;
}

.results-section h4 {
  margin: 0 0 15px 0;
  color: #303133;
}

.result-summary {
  text-align: center;
  padding: 20px;
}

.result-score {
  margin-bottom: 10px;
}

.score-value {
  font-size: 48px;
  font-weight: bold;
}

.score-value.score-excellent {
  color: #67c23a;
}

.score-value.score-good {
  color: #409eff;
}

.score-value.score-pass {
  color: #e6a23c;
}

.score-value.score-fail {
  color: #f56c6c;
}

.score-total {
  font-size: 24px;
  color: #909399;
}

.result-grade {
  font-size: 24px;
  font-weight: bold;
  color: #303133;
}

.result-feedback {
  margin: 20px 0;
}

.result-feedback h5 {
  margin: 0 0 10px 0;
  color: #606266;
}

.result-feedback pre {
  background: #f5f7fa;
  padding: 15px;
  border-radius: 6px;
  white-space: pre-wrap;
  line-height: 1.6;
  color: #303133;
}

.review-notice {
  margin: 20px 0;
}

.result-actions {
  display: flex;
  gap: 10px;
  justify-content: center;
  margin-top: 20px;
}

.sop-execution-panel {
  --el-color-primary: var(--oem-primary, #3B82F6);
  --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1);
  --el-color-primary-light-5: #9aabc0;
  --el-color-primary-light-7: #bdc8d6;
  --el-color-primary-light-9: #e8edf2;
  --el-color-primary-dark-2: #31465f;
  width: 100%;
  min-width: 0;
  padding: 16px;
  color: var(--oem-text, #D6DFE9);
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  box-shadow: none;
}

.sop-header {
  border-color: var(--oem-border, #1B2432);
}

.sop-info h3,
.step-indicator h4,
.steps-progress h4,
.results-section h4,
.result-grade {
  color: var(--oem-text, #D6DFE9);
}

.sop-info p,
.step-description,
.required-events h5,
.step-constraints h5,
.step-score,
.violation-time,
.result-feedback h5,
.score-total {
  color: #9baec2;
}

.status-card {
  background: #132a43;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
}

.current-step {
  background: var(--oem-app-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  border-left: 3px solid var(--oem-primary, #3B82F6);
  border-radius: 6px;
}

.step-badge {
  background: var(--oem-hover, #16202E);
  border-radius: 4px;
}

.expert-tips {
  background: #2b281f;
  border-left-color: #d7a64b;
}

.event-item,
.constraint-item,
.violation-item {
  color: var(--oem-text, #D6DFE9);
  background: #132a43;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
}

.event-item.detected,
.step-status.success {
  background: rgba(46, 125, 91, 0.2);
  border-color: #2e7d5b;
  color: #8bd2ae;
}

.step-status.primary {
  background: rgba(59, 130, 246, 0.14);
  color: var(--oem-primary, #3B82F6);
}

.step-status.danger,
.violations-section {
  background: rgba(166, 66, 75, 0.16);
  border-color: #7f3037;
}

.violations-section {
  border-left: 3px solid #a6424b;
}

.result-feedback pre {
  color: var(--oem-text, #D6DFE9);
  background: var(--oem-app-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
}

@media (max-width: 720px) {
  .sop-execution-panel {
    padding: 10px;
  }

  .sop-header {
    align-items: stretch;
    flex-direction: column;
    gap: 12px;
  }

  .realtime-status :deep(.el-col) {
    max-width: 50%;
    flex: 0 0 50%;
  }
}
</style>
