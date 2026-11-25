/**
 * 专家动作比对 Composable
 *
 * 核心理念：实时比对学生当前姿态与专家标准动作
 * 提供毫秒级偏差计算和修正提示
 */

import { ref, computed, onUnmounted, watch } from 'vue'
import { useVisionStore } from '@/stores/visionStore'
import { getExpertLibrary } from '@/services/expertLibrary'
import { DeviationCalculator } from '@/services/deviationCalculator'

export function useExpertComparison() {
  const visionStore = useVisionStore()
  const expertLibrary = getExpertLibrary()
  const calculator = new DeviationCalculator()

  // 状态
  const isComparing = ref(false)
  const currentDeviation = ref(null)
  const currentStepIndex = ref(0)
  const comparisonHistory = ref([])
  const comparisonStartTime = ref(null)
  let comparisonInterval = null

  // 计算属性
  const activeScenario = computed(() => {
    return expertLibrary.getActiveScenario()
  })

  const currentStep = computed(() => {
    if (!activeScenario.value || !activeScenario.value.steps) {
      return null
    }
    return activeScenario.value.steps[currentStepIndex.value] || null
  })

  const standardKeypoints = computed(() => {
    if (!currentStep.value) {
      return []
    }
    return currentStep.value.standardPose.keypoints || []
  })

  const currentKeypoints = computed(() => {
    return visionStore.currentKeypoints || []
  })

  const overallScore = computed(() => {
    if (!currentDeviation.value) {
      return 0
    }
    return currentDeviation.value.overallScore
  })

  const isWithinTolerance = computed(() => {
    if (!currentDeviation.value) {
      return false
    }
    return currentDeviation.value.isWithinTolerance
  })

  const correctionHints = computed(() => {
    if (!currentDeviation.value) {
      return []
    }
    return currentDeviation.value.correctionHints || []
  })

  const criticalDeviations = computed(() => {
    if (!currentDeviation.value) {
      return []
    }
    return currentDeviation.value.criticalDeviations || []
  })

  /**
   * 开始比对
   */
  const startComparison = () => {
    if (isComparing.value) {
      return
    }

    if (!activeScenario.value) {
      console.error('[useExpertComparison] 没有激活的专家场景')
      return
    }

    isComparing.value = true
    comparisonStartTime.value = Date.now()
    currentStepIndex.value = 0
    comparisonHistory.value = []

    console.log('[useExpertComparison] 开始比对场景:', activeScenario.value.name)

    // 每200ms进行一次比对
    comparisonInterval = setInterval(() => {
      performComparison()
    }, 200)
  }

  /**
   * 停止比对
   */
  const stopComparison = () => {
    if (!isComparing.value) {
      return
    }

    isComparing.value = false
    if (comparisonInterval) {
      clearInterval(comparisonInterval)
      comparisonInterval = null
    }

    console.log('[useExpertComparison] 停止比对')
  }

  /**
   * 切换比对
   */
  const toggleComparison = () => {
    if (isComparing.value) {
      stopComparison()
    } else {
      startComparison()
    }
  }

  /**
   * 执行单次比对
   */
  const performComparison = () => {
    if (!currentStep.value) {
      return
    }

    const keypoints = visionStore.currentKeypoints
    if (!keypoints || keypoints.length < 17) {
      return
    }

    // 计算偏差
    const deviation = calculator.calculateDeviation(keypoints, currentStep.value)

    // 更新当前偏差
    currentDeviation.value = deviation

    // 记录到历史
    comparisonHistory.value.push({
      timestamp: Date.now(),
      stepIndex: currentStepIndex.value,
      deviation: deviation
    })

    // 保持最近100条记录
    if (comparisonHistory.value.length > 100) {
      comparisonHistory.value = comparisonHistory.value.slice(-100)
    }

    // 自动推进到下一步（如果当前步骤得分>=80且持续时间足够）
    if (deviation.overallScore >= 80 && currentStep.value.duration) {
      const stepStartTime = comparisonHistory.value.find(
        h => h.stepIndex === currentStepIndex.value
      )?.timestamp

      if (stepStartTime) {
        const elapsed = Date.now() - stepStartTime
        if (elapsed >= currentStep.value.duration) {
          advanceToNextStep()
        }
      }
    }
  }

  /**
   * 推进到下一步
   */
  const advanceToNextStep = () => {
    if (!activeScenario.value || !activeScenario.value.steps) {
      return
    }

    if (currentStepIndex.value < activeScenario.value.steps.length - 1) {
      currentStepIndex.value++
      console.log('[useExpertComparison] 推进到步骤:', currentStepIndex.value + 1)
    } else {
      // 所有步骤完成
      console.log('[useExpertComparison] 所有步骤完成')
      stopComparison()
    }
  }

  /**
   * 返回上一步
   */
  const goToPreviousStep = () => {
    if (currentStepIndex.value > 0) {
      currentStepIndex.value--
    }
  }

  /**
   * 跳转到指定步骤
   */
  const goToStep = (stepIndex) => {
    if (
      activeScenario.value &&
      stepIndex >= 0 &&
      stepIndex < activeScenario.value.steps.length
    ) {
      currentStepIndex.value = stepIndex
    }
  }

  /**
   * 获取比对统计
   */
  const getComparisonStats = () => {
    if (comparisonHistory.value.length === 0) {
      return null
    }

    const scores = comparisonHistory.value.map(h => h.deviation.overallScore)
    const avgScore = scores.reduce((a, b) => a + b, 0) / scores.length
    const maxScore = Math.max(...scores)
    const minScore = Math.min(...scores)

    const elapsed = Date.now() - comparisonStartTime.value
    const stepsCompleted = new Set(comparisonHistory.value.map(h => h.stepIndex)).size

    return {
      avgScore: avgScore.toFixed(1),
      maxScore: maxScore.toFixed(1),
      minScore: minScore.toFixed(1),
      elapsed: elapsed,
      elapsedSeconds: (elapsed / 1000).toFixed(1),
      stepsCompleted,
      totalSteps: activeScenario.value?.steps?.length || 0,
      comparisonCount: comparisonHistory.value.length
    }
  }

  /**
   * 获取最终评分报告
   */
  const getFinalReport = () => {
    if (!activeScenario.value) {
      return null
    }

    const stats = getComparisonStats()
    const scoring = activeScenario.value.scoring

    // 计算每个步骤的平均得分
    const stepScores = {}
    for (const step of activeScenario.value.steps) {
      const stepHistory = comparisonHistory.value.filter(h => h.stepIndex === activeScenario.value.steps.indexOf(step))
      if (stepHistory.length > 0) {
        const avgScore = stepHistory.reduce((sum, h) => sum + h.deviation.overallScore, 0) / stepHistory.length
        stepScores[step.id] = avgScore
      }
    }

    // 计算加权总分
    let totalScore = 0
    let totalWeight = 0
    for (const [stepId, score] of Object.entries(stepScores)) {
      const weight = scoring?.weights?.[stepId] || 0
      totalScore += score * weight
      totalWeight += weight
    }

    const finalScore = totalWeight > 0 ? totalScore / totalWeight : 0

    return {
      scenario: activeScenario.value,
      finalScore: finalScore.toFixed(1),
      passed: finalScore >= (scoring?.passThreshold || 75),
      passThreshold: scoring?.passThreshold || 75,
      stepScores,
      stats,
      timestamp: Date.now()
    }
  }

  // 监听visionStore的关键点变化
  watch(() => visionStore.currentKeypoints, (newKeypoints) => {
    if (isComparing.value && newKeypoints && newKeypoints.length >= 17) {
      performComparison()
    }
  }, { deep: true })

  // 清理
  onUnmounted(() => {
    stopComparison()
  })

  return {
    // 状态
    isComparing,
    currentDeviation,
    currentStepIndex,
    currentStep,
    comparisonHistory,
    comparisonStartTime,

    // 计算属性
    activeScenario,
    standardKeypoints,
    currentKeypoints,
    overallScore,
    isWithinTolerance,
    correctionHints,
    criticalDeviations,

    // 方法
    startComparison,
    stopComparison,
    toggleComparison,
    advanceToNextStep,
    goToPreviousStep,
    goToStep,
    getComparisonStats,
    getFinalReport
  }
}

export default useExpertComparison
