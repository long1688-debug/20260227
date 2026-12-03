/**
 * Multi-Dimensional Scoring Engine - 多维评分引擎
 *
 * 功能：
 * 1. 四维度评分模型：教师主观打分、过程评价系统自动打分、实训数据与结果自动打分、扣分项
 * 2. 权重配置与校验（总和=100%）
 * 3. 加权汇总计算
 * 4. 评分报告生成（含视频片段引用、AI标注引用）
 * 5. 兼容旧版SOPScoringEngine的stepScores格式
 */

// ============================================================
// 评分数据结构定义
// ============================================================

class ScoringConfig {
  constructor(weights = { teacherWeight: 20, processWeight: 40, dataWeight: 40 }, deductionItems = []) {
    this.dimensions = ['teacher', 'process', 'data', 'deduction']
    this.weights = weights
    this.deductionItems = deductionItems
  }

  validate() {
    const { teacherWeight, processWeight, dataWeight } = this.weights
    const total = (teacherWeight || 0) + (processWeight || 0) + (dataWeight || 0)
    if (total !== 100) {
      return { valid: false, error: `权重总和必须为100，当前为${total}` }
    }
    if (teacherWeight < 0 || processWeight < 0 || dataWeight < 0) {
      return { valid: false, error: '权重不能为负数' }
    }
    return { valid: true, error: null }
  }
}

class DimensionScore {
  constructor(dimension, rawScore, weight, details = {}) {
    this.dimension = dimension
    this.rawScore = rawScore
    this.weight = weight
    this.weightedScore = rawScore * weight / 100
    this.details = details
  }
}

class ScoreReport {
  constructor() {
    this.dimensions = []
    this.totalScore = 0
    this.violations = []
    this.vetoTriggered = false
    this.feedback = ''
    this.videoSegmentRefs = []
    this.stepScores = []
    this.timestamp = Date.now()
  }
}

// ============================================================
// 维度计算器
// ============================================================

class TeacherScoreCalculator {
  constructor() {
    this.teacherScores = new Map()
  }

  submitTeacherScore(stepId, score, comment = '') {
    if (score < 0 || score > 100) {
      throw new Error(`教师评分必须在0-100之间，当前为${score}`)
    }
    this.teacherScores.set(stepId, { score, comment, timestamp: Date.now() })
  }

  calculate(executionState) {
    if (this.teacherScores.size === 0) {
      return new DimensionScore('teacher', 0, 0, { reason: '无教师评分数据' })
    }

    let totalScore = 0
    let count = 0
    const details = { scores: [] }

    this.teacherScores.forEach((data, stepId) => {
      totalScore += data.score
      count++
      details.scores.push({ stepId, ...data })
    })

    const avgScore = count > 0 ? totalScore / count : 0
    return new DimensionScore('teacher', avgScore, 0, details)
  }

  getSubmittedScores() {
    return Array.from(this.teacherScores.entries()).map(([stepId, data]) => ({ stepId, ...data }))
  }
}

class ProcessScoreCalculator {
  calculate(executionState, sopDefinition) {
    if (!executionState || !sopDefinition) {
      return new DimensionScore('process', 0, 0, { reason: '无执行状态数据' })
    }

    let totalWeight = 0
    let earnedScore = 0
    const details = { stepScores: [] }

    sopDefinition.steps.forEach(step => {
      const scoring = step.scoring || { weight: 10 }
      const stepState = executionState.stepStates?.[step.id]

      if (stepState) {
        totalWeight += scoring.weight

        if (stepState.status === 'completed') {
          let stepScore = scoring.weight

          if (stepState.violations?.length > 0) {
            stepScore -= (scoring.deduction || 0) * stepState.violations.length
          }

          if (scoring.tolerance > 0 && step.constraints?.timeout) {
            const timeTaken = stepState.endTime - stepState.startTime
            if (timeTaken > step.constraints.timeout) {
              stepScore -= scoring.tolerance
            }
          }

          stepScore = Math.max(0, stepScore)
          earnedScore += stepScore
          details.stepScores.push({ stepId: step.id, status: 'completed', score: stepScore, maxScore: scoring.weight })
        } else if (stepState.status === 'skipped') {
          details.stepScores.push({ stepId: step.id, status: 'skipped', score: 0, maxScore: scoring.weight })
        } else if (stepState.status === 'failed') {
          if (scoring.veto) {
            details.stepScores.push({ stepId: step.id, status: 'failed', score: 0, maxScore: scoring.weight, veto: true })
          } else {
            details.stepScores.push({ stepId: step.id, status: 'failed', score: 0, maxScore: scoring.weight })
          }
        } else {
          details.stepScores.push({ stepId: step.id, status: stepState.status, score: 0, maxScore: scoring.weight })
        }
      }
    })

    const rawScore = totalWeight > 0 ? (earnedScore / totalWeight) * 100 : 0
    return new DimensionScore('process', rawScore, 0, details)
  }
}

class DataResultScoreCalculator {
  calculate(executionState, sopDefinition) {
    if (!executionState || !sopDefinition) {
      return new DimensionScore('data', 0, 0, { reason: '无数据结果' })
    }

    let totalScore = 0
    let count = 0
    const details = { dataScores: [] }

    sopDefinition.steps.forEach(step => {
      const stepState = executionState.stepStates?.[step.id]
      if (!stepState || stepState.status !== 'completed') {return}

      const dataScoringRules = step.parameters?.dataScoringRules
      if (!dataScoringRules) {return}

      const stepResult = stepState.result || {}
      let stepDataScore = 0
      let ruleCount = 0

      dataScoringRules.forEach(rule => {
        const value = stepResult[rule.field]
        if (value !== undefined && value !== null) {
          let ruleScore = 0
          if (rule.type === 'range') {
            if (value >= rule.min && value <= rule.max) {
              ruleScore = rule.score
            }
          } else if (rule.type === 'exact') {
            if (value === rule.target) {
              ruleScore = rule.score
            }
          } else if (rule.type === 'threshold') {
            if (value >= rule.threshold) {
              ruleScore = rule.score
            }
          }
          stepDataScore += ruleScore
          ruleCount++
          details.dataScores.push({ stepId: step.id, field: rule.field, value, ruleScore })
        }
      })

      if (ruleCount > 0) {
        totalScore += stepDataScore / ruleCount
        count++
      }
    })

    const rawScore = count > 0 ? totalScore / count : 0
    return new DimensionScore('data', rawScore, 0, details)
  }
}

class DeductionCalculator {
  constructor(deductionItems = []) {
    this.deductionItems = deductionItems
    this.triggeredDeductions = []
  }

  triggerDeduction(itemId, reason = '') {
    const item = this.deductionItems.find(d => d.id === itemId)
    if (!item) {return}

    this.triggeredDeductions.push({
      itemId: item.id,
      category: item.category,
      description: reason || item.description,
      deductionValue: item.deductionValue,
      relatedStepId: item.relatedStepId,
      timestamp: Date.now()
    })
  }

  calculate() {
    const totalDeduction = this.triggeredDeductions.reduce((sum, d) => sum + d.deductionValue, 0)
    const details = {
      triggeredDeductions: this.triggeredDeductions,
      totalDeduction
    }
    return { totalDeduction, details }
  }

  getTriggeredDeductions() {
    return [...this.triggeredDeductions]
  }

  hasSafetyViolation() {
    return this.triggeredDeductions.some(d => d.category === 'SAFETY_VIOLATION')
  }
}

// ============================================================
// 多维评分引擎主入口
// ============================================================

export class MultiDimScoringEngine {
  constructor(scoringConfig = null) {
    this.scoringConfig = scoringConfig || new ScoringConfig()
    this.teacherCalculator = new TeacherScoreCalculator()
    this.processCalculator = new ProcessScoreCalculator()
    this.dataCalculator = new DataResultScoreCalculator()
    this.deductionCalculator = new DeductionCalculator(this.scoringConfig.deductionItems)
  }

  setScoringConfig(config) {
    const validation = config.validate()
    if (!validation.valid) {
      throw new Error(`评分配置校验失败: ${validation.error}`)
    }
    this.scoringConfig = config
    this.deductionCalculator = new DeductionCalculator(config.deductionItems)
  }

  submitTeacherScore(stepId, score, comment = '') {
    this.teacherCalculator.submitTeacherScore(stepId, score, comment)
  }

  triggerDeduction(itemId, reason = '') {
    this.deductionCalculator.triggerDeduction(itemId, reason)
  }

  calculateScore(executionState, sopDefinition) {
    const report = new ScoreReport()

    const { teacherWeight, processWeight, dataWeight } = this.scoringConfig.weights

    const teacherDim = this.teacherCalculator.calculate(executionState)
    teacherDim.weight = teacherWeight
    teacherDim.weightedScore = teacherDim.rawScore * teacherWeight / 100
    report.dimensions.push(teacherDim)

    const processDim = this.processCalculator.calculate(executionState, sopDefinition)
    processDim.weight = processWeight
    processDim.weightedScore = processDim.rawScore * processWeight / 100
    report.dimensions.push(processDim)

    const dataDim = this.dataCalculator.calculate(executionState, sopDefinition)
    dataDim.weight = dataWeight
    dataDim.weightedScore = dataDim.rawScore * dataWeight / 100
    report.dimensions.push(dataDim)

    const deductionResult = this.deductionCalculator.calculate()
    const deductionDim = new DimensionScore('deduction', deductionResult.totalDeduction, 0, deductionResult.details)
    report.dimensions.push(deductionDim)

    report.vetoTriggered = this._checkVeto(executionState, sopDefinition)

    if (report.vetoTriggered) {
      report.totalScore = 0
      report.feedback = '存在安全违规行为，成绩一票否决'
    } else {
      const weightedTotal = teacherDim.weightedScore + processDim.weightedScore + dataDim.weightedScore
      report.totalScore = Math.max(0, weightedTotal - deductionResult.totalDeduction)
      report.totalScore = Math.min(100, report.totalScore)
      report.feedback = this._generateFeedback(report)
    }

    report.violations = this._collectViolations(executionState, deductionResult)
    report.stepScores = this._generateStepScores(executionState, sopDefinition)

    return report
  }

  _checkVeto(executionState, sopDefinition) {
    if (this.deductionCalculator.hasSafetyViolation()) {
      return true
    }

    if (!executionState || !sopDefinition) {return false}

    for (const step of sopDefinition.steps) {
      const stepState = executionState.stepStates?.[step.id]
      if (stepState && step.scoring?.veto && stepState.status === 'failed') {
        return true
      }
    }

    return false
  }

  _generateFeedback(report) {
    const parts = []

    report.dimensions.forEach(dim => {
      if (dim.dimension === 'deduction') {
        if (dim.rawScore > 0) {
          parts.push(`扣分项共扣${dim.rawScore}分`)
        }
      } else {
        if (dim.rawScore < 60) {
          parts.push(`${this._dimName(dim.dimension)}得分偏低(${dim.rawScore.toFixed(1)})`)
        } else if (dim.rawScore >= 90) {
          parts.push(`${this._dimName(dim.dimension)}表现优秀(${dim.rawScore.toFixed(1)})`)
        }
      }
    })

    if (parts.length === 0) {
      return `综合得分: ${report.totalScore.toFixed(1)}分`
    }

    return `${parts.join('；')}。综合得分: ${report.totalScore.toFixed(1)}分`
  }

  _dimName(dim) {
    const names = { teacher: '教师评分', process: '过程评价', data: '数据结果', deduction: '扣分项' }
    return names[dim] || dim
  }

  _collectViolations(executionState, deductionResult) {
    const violations = []

    deductionResult.details.triggeredDeductions.forEach(d => {
      violations.push({
        type: d.category,
        description: d.description,
        deductionValue: d.deductionValue,
        stepId: d.relatedStepId,
        timestamp: d.timestamp
      })
    })

    if (executionState?.violations) {
      executionState.violations.forEach(v => {
        violations.push({
          type: 'EXECUTION_VIOLATION',
          description: v.reason,
          stepId: v.step,
          timestamp: v.timestamp
        })
      })
    }

    return violations
  }

  _generateStepScores(executionState, sopDefinition) {
    const stepScores = []

    if (!executionState || !sopDefinition) {return stepScores}

    sopDefinition.steps.forEach(step => {
      const stepState = executionState.stepStates?.[step.id]
      if (stepState) {
        stepScores.push({
          stepId: step.id,
          stepName: step.name,
          status: stepState.status,
          score: stepState.score || 0,
          maxScore: step.scoring?.weight || 10,
          violations: stepState.violations || []
        })
      }
    })

    return stepScores
  }

  validateWeights(teacherWeight, processWeight, dataWeight) {
    const total = teacherWeight + processWeight + dataWeight
    if (total !== 100) {
      return { valid: false, error: `权重总和必须为100，当前为${total}` }
    }
    if (teacherWeight < 0 || processWeight < 0 || dataWeight < 0) {
      return { valid: false, error: '权重不能为负数' }
    }
    return { valid: true, error: null }
  }
}

export { ScoringConfig, DimensionScore, ScoreReport, TeacherScoreCalculator, ProcessScoreCalculator, DataResultScoreCalculator, DeductionCalculator }

export default {
  MultiDimScoringEngine,
  ScoringConfig,
  DimensionScore,
  ScoreReport,
  TeacherScoreCalculator,
  ProcessScoreCalculator,
  DataResultScoreCalculator,
  DeductionCalculator
}
