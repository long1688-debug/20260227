<template>
  <div class="deviation-display">
    <!-- 当前场景信息 -->
    <div
      v-if="activeScenario"
      class="scenario-info"
    >
      <div class="scenario-header">
        <h4>🎯 {{ activeScenario.name }}</h4>
        <el-tag
          :type="currentDeviation?.isWithinTolerance ? 'success' : 'warning'"
          size="small"
        >
          {{ currentDeviation?.isWithinTolerance ? '标准' : '偏差' }}
        </el-tag>
      </div>
      <div class="scenario-description">
        {{ activeScenario.description }}
      </div>
    </div>

    <!-- 总体得分 -->
    <div
      v-if="currentDeviation"
      class="overall-score"
    >
      <div class="score-circle">
        <svg
          width="100"
          height="100"
          viewBox="0 0 100 100"
        >
          <circle
            cx="50"
            cy="50"
            r="45"
            fill="none"
            stroke="var(--oem-border, #1B2432)"
            stroke-width="8"
          />
          <circle
            cx="50"
            cy="50"
            r="45"
            fill="none"
            :stroke="scoreColor"
            stroke-width="8"
            :stroke-dasharray="circumference"
            :stroke-dashoffset="dashOffset"
            stroke-linecap="round"
            transform="rotate(-90 50 50)"
          />
        </svg>
        <div class="score-text">
          <span class="score-value">{{ currentDeviation.overallScore.toFixed(0) }}</span>
          <span class="score-label">分</span>
        </div>
      </div>
      <div class="score-status">
        <span
          class="status-badge"
          :class="currentDeviation.isWithinTolerance ? 'pass' : 'fail'"
        >
          {{ currentDeviation.isWithinTolerance ? '✓ 动作标准' : '✗ 需要修正' }}
        </span>
      </div>
    </div>

    <!-- 当前步骤 -->
    <div
      v-if="currentStep"
      class="current-step"
    >
      <div class="step-header">
        <h5>📍 当前步骤</h5>
        <span class="step-name">{{ currentStep.name }}</span>
      </div>
      <div class="step-description">
        {{ currentStep.description }}
      </div>
    </div>

    <!-- 修正提示 -->
    <div
      v-if="currentDeviation && currentDeviation.correctionHints.length > 0"
      class="correction-hints"
    >
      <div class="hints-header">
        <h5>💡 修正提示</h5>
        <span class="hint-count">{{ currentDeviation.correctionHints.length }} 条</span>
      </div>
      <div class="hints-list">
        <div
          v-for="(hint, index) in currentDeviation.correctionHints"
          :key="index"
          :class="['hint-item', `severity-${hint.severity}`]"
        >
          <span class="hint-icon">
            {{ hint.severity === 'critical' ? '🔴' : hint.severity === 'high' ? '🟠' : hint.severity === 'medium' ? '🟡' : '🟢' }}
          </span>
          <span class="hint-message">{{ hint.message }}</span>
        </div>
      </div>
    </div>

    <!-- 关键偏差详情 -->
    <div
      v-if="currentDeviation && currentDeviation.criticalDeviations.length > 0"
      class="critical-deviations"
    >
      <div class="deviations-header">
        <h5>📊 关键偏差</h5>
        <span class="deviation-count">{{ currentDeviation.criticalDeviations.length }} 项</span>
      </div>
      <div class="deviations-list">
        <div
          v-for="(deviation, index) in currentDeviation.criticalDeviations.slice(0, 5)"
          :key="index"
          class="deviation-item"
        >
          <div class="deviation-header">
            <span class="deviation-name">{{ getKeyName(deviation.keypointName) }}</span>
            <span
              class="deviation-severity"
              :class="deviation.severity"
            >
              {{ deviation.severity }}
            </span>
          </div>
          <div class="deviation-details">
            <span>期望: {{ formatValue(deviation.expected, deviation.deviationType) }}</span>
            <span>实际: {{ formatValue(deviation.actual, deviation.deviationType) }}</span>
            <span>偏差: {{ formatDeviation(deviation) }}</span>
          </div>
          <div class="deviation-bar">
            <div
              class="deviation-progress"
              :style="{ width: getProgressWidth(deviation) + '%', backgroundColor: getSeverityColor(deviation.severity) }"
            />
          </div>
        </div>
      </div>
    </div>

    <!-- 空状态 -->
    <div
      v-if="!activeScenario"
      class="empty-state"
    >
      <p>请先选择一个专家场景</p>
    </div>
    <div
      v-else-if="!currentDeviation"
      class="empty-state"
    >
      <p>等待姿态检测数据...</p>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'
import { getExpertLibrary } from '@/services/expertLibrary'

const props = defineProps({
  currentDeviation: {
    type: Object,
    default: null
  },
  currentStepIndex: {
    type: Number,
    default: 0
  }
})

const expertLibrary = getExpertLibrary()

const activeScenario = computed(() => {
  return expertLibrary.getActiveScenario()
})

const currentStep = computed(() => {
  if (!activeScenario.value || !activeScenario.value.steps) {
    return null
  }
  return activeScenario.value.steps[props.currentStepIndex] || null
})

const circumference = computed(() => {
  return 2 * Math.PI * 45
})

const dashOffset = computed(() => {
  if (!props.currentDeviation) {
    return circumference.value
  }
  const score = props.currentDeviation.overallScore
  return circumference.value - (score / 100) * circumference.value
})

const scoreColor = computed(() => {
  if (!props.currentDeviation) {
    return '#1B2432'
  }
  const score = props.currentDeviation.overallScore
  if (score >= 85) {return '#4ECDC4'}
  if (score >= 70) {return '#F7DC6F'}
  if (score >= 50) {return '#FFA07A'}
  return '#FF6B6B'
})

function getKeyName(keypointName) {
  const nameMap = {
    'nose': '鼻子',
    'left_eye': '左眼',
    'right_eye': '右眼',
    'left_ear': '左耳',
    'right_ear': '右耳',
    'left_shoulder': '左肩',
    'right_shoulder': '右肩',
    'left_elbow': '左肘',
    'right_elbow': '右肘',
    'left_wrist': '左手腕',
    'right_wrist': '右手腕',
    'left_hip': '左髋',
    'right_hip': '右髋',
    'left_knee': '左膝',
    'right_knee': '右膝',
    'left_ankle': '左脚踝',
    'right_ankle': '右脚踝'
  }
  return nameMap[keypointName] || keypointName
}

function formatValue(value, type) {
  if (type === 'angle') {
    return value.toFixed(1) + '°'
  }
  if (type === 'distance') {
    return value.toFixed(2)
  }
  return value.toFixed(0) + 'px'
}

function formatDeviation(deviation) {
  const diff = deviation.actual - deviation.expected
  const prefix = diff > 0 ? '+' : ''
  if (deviation.deviationType === 'angle') {
    return `${prefix}${diff.toFixed(1)}°`
  }
  if (deviation.deviationType === 'distance') {
    return `${prefix}${diff.toFixed(2)}`
  }
  return `${prefix}${diff.toFixed(0)}px`
}

function getProgressWidth(deviation) {
  const ratio = deviation.deviation / deviation.tolerance
  return Math.min(100, ratio * 50)
}

function getSeverityColor(severity) {
  const colors = {
    'critical': '#FF6B6B',
    'high': '#FFA07A',
    'medium': '#F7DC6F',
    'low': '#4ECDC4'
  }
  return colors[severity] || '#1B2432'
}
</script>

<style lang="scss" scoped>
.deviation-display {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 12px;
  background: var(--oem-app-bg, #05070C);
  border-radius: 6px;
  min-height: 200px;
}

.scenario-info {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 10px;
}

.scenario-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;

  h4 {
    font-size: 13px;
    font-weight: 600;
    color: #FFFFFF;
    margin: 0;
  }
}

.scenario-description {
  font-size: 11px;
  color: var(--oem-text-dim, #7D8DA1);
  line-height: 1.4;
}

.overall-score {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-radius: 6px;
}

.score-circle {
  position: relative;
  width: 100px;
  height: 100px;
}

.score-text {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  display: flex;
  align-items: baseline;
  gap: 2px;
}

.score-value {
  font-size: 28px;
  font-weight: 700;
  color: #FFFFFF;
}

.score-label {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
}

.score-status {
  .status-badge {
    padding: 4px 12px;
    border-radius: 12px;
    font-size: 11px;
    font-weight: 500;

    &.pass {
      background: rgba(78, 205, 196, 0.2);
      color: #4ECDC4;
    }

    &.fail {
      background: rgba(255, 107, 107, 0.2);
      color: #FF6B6B;
    }
  }
}

.current-step {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 10px;
}

.step-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;

  h5 {
    font-size: 12px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    margin: 0;
  }

  .step-name {
    font-size: 12px;
    color: #4ECDC4;
    font-weight: 500;
  }
}

.step-description {
  font-size: 11px;
  color: var(--oem-text-dim, #7D8DA1);
  line-height: 1.4;
}

.correction-hints {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 10px;
}

.hints-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;

  h5 {
    font-size: 12px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    margin: 0;
  }

  .hint-count {
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.hints-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.hint-item {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 6px 8px;
  border-radius: 4px;
  background: rgba(26, 42, 58, 0.5);

  &.severity-critical {
    border-left: 3px solid #FF6B6B;
  }

  &.severity-high {
    border-left: 3px solid #FFA07A;
  }

  &.severity-medium {
    border-left: 3px solid #F7DC6F;
  }

  &.severity-low {
    border-left: 3px solid #4ECDC4;
  }
}

.hint-icon {
  font-size: 12px;
  flex-shrink: 0;
}

.hint-message {
  font-size: 11px;
  color: var(--oem-text, #D6DFE9);
  line-height: 1.4;
}

.critical-deviations {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 10px;
}

.deviations-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;

  h5 {
    font-size: 12px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    margin: 0;
  }

  .deviation-count {
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.deviations-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.deviation-item {
  padding: 8px;
  background: rgba(26, 42, 58, 0.5);
  border-radius: 4px;
}

.deviation-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 4px;
}

.deviation-name {
  font-size: 11px;
  font-weight: 500;
  color: #FFFFFF;
}

.deviation-severity {
  font-size: 10px;
  padding: 2px 6px;
  border-radius: 3px;
  text-transform: uppercase;

  &.critical {
    background: rgba(255, 107, 107, 0.2);
    color: #FF6B6B;
  }

  &.high {
    background: rgba(255, 160, 122, 0.2);
    color: #FFA07A;
  }

  &.medium {
    background: rgba(247, 220, 111, 0.2);
    color: #F7DC6F;
  }

  &.low {
    background: rgba(78, 205, 196, 0.2);
    color: #4ECDC4;
  }
}

.deviation-details {
  display: flex;
  gap: 12px;
  font-size: 10px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-bottom: 4px;
}

.deviation-bar {
  height: 4px;
  background: var(--oem-border, #1B2432);
  border-radius: 2px;
  overflow: hidden;
}

.deviation-progress {
  height: 100%;
  border-radius: 2px;
  transition: width 0.3s ease;
}

.empty-state {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 30px;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 12px;
}
</style>
