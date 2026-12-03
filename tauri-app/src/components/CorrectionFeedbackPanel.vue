<template>
  <div class="correction-feedback-panel">
    <!-- 安全告警弹窗（SAFETY级别） -->
    <transition name="safety-alert">
      <div
        v-if="safetyAlertVisible"
        class="safety-alert-overlay"
        @click.stop
      >
        <div class="safety-alert-dialog">
          <div class="safety-alert-header">
            <span class="safety-icon">⚠️</span>
            <span class="safety-title">安全告警</span>
          </div>
          <div class="safety-alert-body">
            <p class="safety-message">{{ currentSafetyAlert.message }}</p>
            <p class="safety-correction">纠错指引：{{ currentSafetyAlert.correction }}</p>
            <p class="safety-step">关联步骤：{{ currentSafetyAlert.stepId }}</p>
          </div>
          <div class="safety-alert-footer">
            <el-button
              type="danger"
              size="large"
              @click="acknowledgeSafetyAlert"
            >
              确认并纠正
            </el-button>
          </div>
        </div>
      </div>
    </transition>

    <!-- 严重错误警告横幅（CRITICAL级别） -->
    <transition name="critical-banner">
      <div
        v-if="criticalBannerVisible"
        class="critical-banner"
      >
        <div class="critical-banner-content">
          <span class="critical-icon">❗</span>
          <div class="critical-info">
            <span class="critical-type">{{ currentCriticalError.typeLabel }}</span>
            <span class="critical-message">{{ currentCriticalError.message }}</span>
            <span class="critical-correction">指引：{{ currentCriticalError.correction }}</span>
          </div>
          <el-button
            size="small"
            @click="dismissCriticalBanner"
          >
            关闭
          </el-button>
        </div>
      </div>
    </transition>

    <!-- 一般提示卡片列表（MINOR级别） -->
    <div class="minor-cards-container">
      <transition-group name="minor-card">
        <div
          v-for="card in minorCards"
          :key="card.id"
          class="minor-card"
        >
          <div class="minor-card-content">
            <span class="minor-icon">💡</span>
            <div class="minor-info">
              <span class="minor-message">{{ card.message }}</span>
              <span class="minor-suggestion">{{ card.correction }}</span>
            </div>
            <el-button
              size="small"
              text
              @click="dismissMinorCard(card.id)"
            >
              ×
            </el-button>
          </div>
        </div>
      </transition-group>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, onUnmounted } from 'vue'
import { PushClient, CorrectionFeedback, SafetyAlert, ERROR_SEVERITY, FEEDBACK_TYPE } from '../services/pushClient.js'

const safetyAlertVisible = ref(false)
const criticalBannerVisible = ref(false)
const minorCards = ref([])
const currentSafetyAlert = reactive({})
const currentCriticalError = reactive({})
const errorHistory = ref([])
const pushClient = ref(null)

const ERROR_TYPE_LABELS = {
  [FEEDBACK_TYPE.SAFETY_ALERT]: '安全违规',
  [FEEDBACK_TYPE.CRITICAL_ERROR]: '操作错误',
  [FEEDBACK_TYPE.MINOR_WARNING]: '操作提示',
  [FEEDBACK_TYPE.CORRECTION_HINT]: '纠错提示'
}

const CORRECTION_LIBRARY = {
  '试管持握角度过大': '请调整至45°倾斜持握试管',
  '未穿戴防护装备': '请立即穿戴实验服、护目镜和手套',
  '直接倾倒未量取': '请使用量筒准确量取试剂后再倾倒',
  '混合顺序错误': '请按正确顺序混合：酸入水，不可反向',
  '带电连接电路': '请先断电再连接电路',
  '未检查直接通电': '请先用万用表检查电路再通电',
  '操作姿势不规范': '请参照标准操作姿势调整',
  '仪器设备使用不当': '请参照仪器使用说明正确操作'
}

function initializePushClient() {
  pushClient.value = new PushClient({ mode: 'auto' })
  pushClient.value.connect().then(() => {
    pushClient.value.onMessage('safety-alert', handleSafetyAlert)
    pushClient.value.onMessage('critical-error', handleCriticalError)
    pushClient.value.onMessage('minor-warning', handleMinorWarning)
    pushClient.value.onMessage('correction-hint', handleCorrectionHint)
  })
}

function handleSafetyAlert(feedback) {
  Object.assign(currentSafetyAlert, {
    message: feedback.message,
    correction: feedback.correction || CORRECTION_LIBRARY[feedback.message] || '请参照安全操作规范',
    stepId: feedback.stepId,
    timestamp: feedback.timestamp
  })
  safetyAlertVisible.value = true
  errorHistory.value.push({ ...feedback, displayedAt: Date.now() })
  speakAlert(feedback.message)
}

function handleCriticalError(feedback) {
  Object.assign(currentCriticalError, {
    typeLabel: ERROR_TYPE_LABELS[feedback.type] || '操作错误',
    message: feedback.message,
    correction: feedback.correction || CORRECTION_LIBRARY[feedback.message] || '请参照标准操作流程',
    stepId: feedback.stepId,
    timestamp: feedback.timestamp
  })
  criticalBannerVisible.value = true
  errorHistory.value.push({ ...feedback, displayedAt: Date.now() })
}

function handleMinorWarning(feedback) {
  addMinorCard(feedback)
}

function handleCorrectionHint(feedback) {
  addMinorCard(feedback)
}

function addMinorCard(feedback) {
  const card = {
    id: feedback.id || `card_${Date.now()}`,
    message: feedback.message,
    correction: feedback.correction || CORRECTION_LIBRARY[feedback.message] || '',
    stepId: feedback.stepId,
    timestamp: feedback.timestamp || Date.now()
  }
  minorCards.value.push(card)
  errorHistory.value.push({ ...feedback, displayedAt: Date.now() })

  if (minorCards.value.length > 5) {
    minorCards.value.shift()
  }

  setTimeout(() => {
    dismissMinorCard(card.id)
  }, 10000)
}

function dismissMinorCard(cardId) {
  const idx = minorCards.value.findIndex(c => c.id === cardId)
  if (idx !== -1) {
    minorCards.value.splice(idx, 1)
  }
}

function acknowledgeSafetyAlert() {
  safetyAlertVisible.value = false
}

function dismissCriticalBanner() {
  criticalBannerVisible.value = false
}

function speakAlert(message) {
  if ('speechSynthesis' in window) {
    const utterance = new SpeechSynthesisUtterance(message)
    utterance.lang = 'zh-CN'
    utterance.rate = 1.2
    speechSynthesis.speak(utterance)
  }
}

function getAdaptiveFeedback(errorType, severity, stepContext, historyFreq) {
  if (severity === ERROR_SEVERITY.SAFETY) {
    return { display: 'popup', priority: 'highest' }
  }

  if (severity === ERROR_SEVERITY.CRITICAL) {
    if (historyFreq >= 2) {
      return { display: 'popup', priority: 'high' }
    }
    return { display: 'banner', priority: 'medium' }
  }

  if (historyFreq >= 3) {
    return { display: 'banner', priority: 'medium' }
  }

  return { display: 'card', priority: 'low' }
}

onMounted(() => {
  initializePushClient()
})

onUnmounted(() => {
  if (pushClient.value) {
    pushClient.value.disconnect()
  }
})

defineExpose({
  handleSafetyAlert,
  handleCriticalError,
  handleMinorWarning,
  getAdaptiveFeedback,
  errorHistory
})
</script>

<style scoped>
.correction-feedback-panel {
  position: fixed;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 9999;
}

/* 安全告警弹窗 */
.safety-alert-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background: rgba(220, 38, 38, 0.3);
  display: flex;
  align-items: center;
  justify-content: center;
  pointer-events: auto;
}

.safety-alert-dialog {
  background: #fff;
  border: 3px solid #dc2626;
  border-radius: 12px;
  padding: 24px 32px;
  max-width: 500px;
  box-shadow: 0 8px 32px rgba(220, 38, 38, 0.4);
}

.safety-alert-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 16px;
}

.safety-icon {
  font-size: 32px;
}

.safety-title {
  font-size: 24px;
  font-weight: bold;
  color: #dc2626;
}

.safety-alert-body {
  margin-bottom: 20px;
}

.safety-message {
  font-size: 18px;
  color: #1f2937;
  margin-bottom: 8px;
}

.safety-correction {
  font-size: 16px;
  color: #dc2626;
  margin-bottom: 4px;
}

.safety-step {
  font-size: 14px;
  color: #6b7280;
}

.safety-alert-footer {
  text-align: center;
}

/* 严重错误横幅 */
.critical-banner {
  position: fixed;
  top: 0;
  left: 0;
  width: 100%;
  background: #f59e0b;
  padding: 12px 20px;
  pointer-events: auto;
  box-shadow: 0 2px 8px rgba(245, 158, 11, 0.3);
}

.critical-banner-content {
  display: flex;
  align-items: center;
  gap: 12px;
  max-width: 1200px;
  margin: 0 auto;
}

.critical-icon {
  font-size: 20px;
}

.critical-info {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.critical-type {
  font-weight: bold;
  color: #78350f;
}

.critical-message {
  font-size: 14px;
  color: #1f2937;
}

.critical-correction {
  font-size: 13px;
  color: #78350f;
}

/* 一般提示卡片 */
.minor-cards-container {
  position: fixed;
  top: 60px;
  right: 20px;
  width: 320px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  pointer-events: auto;
}

.minor-card {
  background: #fef3c7;
  border: 1px solid #f59e0b;
  border-radius: 8px;
  padding: 10px 14px;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.1);
}

.minor-card-content {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}

.minor-icon {
  font-size: 16px;
}

.minor-info {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.minor-message {
  font-size: 14px;
  color: #1f2937;
}

.minor-suggestion {
  font-size: 12px;
  color: #78350f;
}

/* 过渡动画 */
.safety-alert-enter-active,
.safety-alert-leave-active {
  transition: opacity 0.3s ease;
}

.safety-alert-enter-from,
.safety-alert-leave-to {
  opacity: 0;
}

.critical-banner-enter-active,
.critical-banner-leave-active {
  transition: transform 0.3s ease, opacity 0.3s ease;
}

.critical-banner-enter-from,
.critical-banner-leave-to {
  transform: translateY(-100%);
  opacity: 0;
}

.minor-card-enter-active,
.minor-card-leave-active {
  transition: all 0.3s ease;
}

.minor-card-enter-from {
  transform: translateX(100%);
  opacity: 0;
}

.minor-card-leave-to {
  transform: translateX(100%);
  opacity: 0;
}
</style>
