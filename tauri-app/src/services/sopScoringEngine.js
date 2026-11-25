/**
 * SOP Scoring Engine - SOP评分引擎
 *
 * 功能：
 * 1. 根据SOP定义计算综合得分
 * 2. 处理权重、扣分、一票否决、容差
 * 3. 生成详细的评分报告
 * 4. 支持低置信度人工复核标记
 * 5. 支持评分结果导出和回流优化
 */

export class SOPScoringEngine {
  constructor(sopDefinition) {
    this.sop = sopDefinition
    this.results = []
    this.reviewQueue = [] // 低置信度待复核队列
  }

  // 计算SOP执行得分
  calculateScore(executionData) {
    const {
      stepResults,
      violations,
      duration,
      startTime,
      endTime
    } = executionData

    const report = {
      sopId: this.sop.id,
      sopName: this.sop.name,
      timestamp: new Date().toISOString(),
      duration,
      startTime,
      endTime,
      stepScores: [],
      totalScore: 0,
      maxScore: 0,
      weightedScore: 0,
      violations: [],
      vetoTriggered: false,
      confidence: 1.0,
      needsReview: false,
      reviewReasons: [],
      feedback: ''
    }

    let totalWeightedScore = 0
    let totalWeight = 0

    // 计算每个步骤的得分
    this.sop.steps.forEach((step, index) => {
      const stepResult = stepResults[index] || {
        status: 'not_started',
        events: [],
        score: 0
      }

      const stepScore = this._calculateStepScore(step, stepResult)

      report.stepScores.push({
        stepId: step.id,
        stepName: step.name,
        status: stepResult.status,
        rawScore: stepScore.rawScore,
        weightedScore: stepScore.weightedScore,
        weight: step.scoring?.weight || 10,
        events: stepResult.events || [],
        violations: stepResult.violations || [],
        confidence: stepResult.confidence || 1.0,
        expertNotes: step.expertNotes || ''
      })

      totalWeightedScore += stepScore.weightedScore
      totalWeight += step.scoring?.weight || 10

      // 检查一票否决
      if (step.scoring?.veto && stepResult.status === 'failed') {
        report.vetoTriggered = true
      }

      // 检查是否需要人工复核
      if (stepResult.confidence && stepResult.confidence < 0.7) {
        report.needsReview = true
        report.reviewReasons.push({
          stepId: step.id,
          stepName: step.name,
          confidence: stepResult.confidence,
          reason: '低置信度检测结果'
        })
      }
    })

    // 计算总分
    report.maxScore = totalWeight
    report.weightedScore = totalWeightedScore
    report.totalScore = totalWeight > 0 ? (totalWeightedScore / totalWeight) * 100 : 0

    // 处理违规
    report.violations = violations || []

    // 如果触发一票否决，总分为0
    if (report.vetoTriggered) {
      report.totalScore = 0
    }

    // 生成反馈
    report.feedback = this._generateFeedback(report)

    // 如果需要复核，加入复核队列
    if (report.needsReview) {
      this.reviewQueue.push({
        reportId: `review_${Date.now()}`,
        report,
        status: 'pending',
        createdAt: new Date().toISOString()
      })
    }

    this.results.push(report)
    return report
  }

  // 计算单个步骤得分
  _calculateStepScore(step, stepResult) {
    const scoring = step.scoring || {
      weight: 10,
      deduction: 0,
      veto: false,
      tolerance: 0
    }

    let rawScore = 0

    switch (stepResult.status) {
      case 'completed':
        rawScore = scoring.weight
        break
      case 'failed':
        rawScore = 0
        break
      case 'partial':
        // 部分完成，按比例得分
        const completionRatio = stepResult.completionRatio || 0.5
        rawScore = scoring.weight * completionRatio
        break
      default:
        rawScore = 0
    }

    // 应用扣分
    if (stepResult.violations && stepResult.violations.length > 0) {
      rawScore -= scoring.deduction * stepResult.violations.length
      rawScore = Math.max(0, rawScore)
    }

    // 应用容差
    if (scoring.tolerance > 0 && stepResult.deviation) {
      const deviation = Math.abs(stepResult.deviation)
      if (deviation <= scoring.tolerance) {
        // 在容差范围内，不扣分
      } else {
        // 超出容差，按比例扣分
        const excessRatio = (deviation - scoring.tolerance) / scoring.tolerance
        rawScore *= (1 - excessRatio)
        rawScore = Math.max(0, rawScore)
      }
    }

    return {
      rawScore,
      weightedScore: rawScore,
      confidence: stepResult.confidence || 1.0
    }
  }

  // 生成反馈
  _generateFeedback(report) {
    const feedback = []

    if (report.vetoTriggered) {
      feedback.push('⚠️ 触发一票否决项，本次考试不合格')
    }

    if (report.totalScore >= 90) {
      feedback.push('✅ 优秀！操作规范，表现优异')
    } else if (report.totalScore >= 80) {
      feedback.push('👍 良好！操作基本规范，有少量改进空间')
    } else if (report.totalScore >= 60) {
      feedback.push('📝 及格！但需要加强练习，注意操作细节')
    } else {
      feedback.push('❌ 不及格！需要重新学习SOP并加强练习')
    }

    if (report.violations.length > 0) {
      feedback.push(`⚠️ 共发生 ${report.violations.length} 次违规，请特别注意`)
    }

    if (report.needsReview) {
      feedback.push('🔍 部分检测结果置信度较低，已标记待人工复核')
    }

    // 添加步骤级别的反馈
    report.stepScores.forEach(step => {
      if (step.status === 'failed') {
        feedback.push(`❌ 步骤"${step.stepName}"未完成`)
        if (step.expertNotes) {
          feedback.push(`💡 专家提示: ${step.expertNotes}`)
        }
      } else if (step.status === 'partial') {
        feedback.push(`⚠️ 步骤"${step.stepName}"部分完成`)
      }
    })

    return feedback.join('\n')
  }

  // 处理人工复核
  processReview(reviewId, reviewerDecision) {
    const reviewItem = this.reviewQueue.find(r => r.reportId === reviewId)
    if (!reviewItem) {
      throw new Error(`复核项不存在: ${reviewId}`)
    }

    reviewItem.status = reviewerDecision.status // approved | rejected | modified
    reviewItem.reviewedBy = reviewerDecision.reviewerId
    reviewItem.reviewedAt = new Date().toISOString()
    reviewItem.reviewNotes = reviewerDecision.notes

    // 如果复核后修改了分数，更新报告
    if (reviewerDecision.modifiedScore !== undefined) {
      reviewItem.report.totalScore = reviewerDecision.modifiedScore
      reviewItem.report.feedback += `\n📝 人工复核后修改分数为: ${reviewerDecision.modifiedScore}`
    }

    return reviewItem
  }

  // 获取待复核列表
  getPendingReviews() {
    return this.reviewQueue.filter(r => r.status === 'pending')
  }

  // 导出评分结果
  exportResults(format = 'json') {
    if (format === 'json') {
      return JSON.stringify(this.results, null, 2)
    }

    if (format === 'csv') {
      const headers = ['SOP名称', '时间', '总分', '最大分', '加权分', '违规次数', '是否否决', '需复核']
      const rows = this.results.map(r => [
        r.sopName,
        r.timestamp,
        r.totalScore.toFixed(2),
        r.maxScore,
        r.weightedScore.toFixed(2),
        r.violations.length,
        r.vetoTriggered ? '是' : '否',
        r.needsReview ? '是' : '否'
      ])

      return [headers, ...rows].map(row => row.join(',')).join('\n')
    }

    throw new Error(`不支持的导出格式: ${format}`)
  }

  // 回流优化 - 根据历史数据优化SOP定义
  optimizeSOPBasedOnHistory() {
    if (this.results.length < 10) {
      return {
        optimized: false,
        reason: '数据量不足，至少需要10条历史记录'
      }
    }

    const optimization = {
      optimized: true,
      suggestions: [],
      confidenceAdjustments: []
    }

    // 分析每个步骤的通过率
    this.sop.steps.forEach((step, index) => {
      const stepResults = this.results.map(r => r.stepScores[index])
      const passRate = stepResults.filter(s => s.status === 'completed').length / stepResults.length

      // 如果通过率过低，建议调整
      if (passRate < 0.5) {
        optimization.suggestions.push({
          stepId: step.id,
          stepName: step.name,
          type: 'low_pass_rate',
          passRate: (passRate * 100).toFixed(2) + '%',
          suggestion: '该步骤通过率较低，建议检查事件定义是否过于严格，或考虑增加容差'
        })
      }

      // 分析置信度
      const avgConfidence = stepResults.reduce((sum, s) => sum + (s.confidence || 1.0), 0) / stepResults.length
      if (avgConfidence < 0.7) {
        optimization.confidenceAdjustments.push({
          stepId: step.id,
          stepName: step.name,
          avgConfidence: avgConfidence.toFixed(3),
          suggestion: '该步骤检测置信度较低，建议优化检测模型或调整事件参数'
        })
      }
    })

    return optimization
  }

  // 获取统计信息
  getStatistics() {
    if (this.results.length === 0) {
      return {
        totalExams: 0,
        averageScore: 0,
        passRate: 0,
        vetoRate: 0,
        reviewRate: 0
      }
    }

    const totalExams = this.results.length
    const passedExams = this.results.filter(r => r.totalScore >= 60).length
    const vetoExams = this.results.filter(r => r.vetoTriggered).length
    const reviewExams = this.results.filter(r => r.needsReview).length
    const avgScore = this.results.reduce((sum, r) => sum + r.totalScore, 0) / totalExams

    return {
      totalExams,
      averageScore: avgScore.toFixed(2),
      passRate: ((passedExams / totalExams) * 100).toFixed(2) + '%',
      vetoRate: ((vetoExams / totalExams) * 100).toFixed(2) + '%',
      reviewRate: ((reviewExams / totalExams) * 100).toFixed(2) + '%',
      scoreDistribution: this._calculateScoreDistribution()
    }
  }

  // 计算分数分布
  _calculateScoreDistribution() {
    const ranges = {
      '90-100': 0,
      '80-89': 0,
      '70-79': 0,
      '60-69': 0,
      '0-59': 0
    }

    this.results.forEach(r => {
      const score = r.totalScore
      if (score >= 90) {ranges['90-100']++}
      else if (score >= 80) {ranges['80-89']++}
      else if (score >= 70) {ranges['70-79']++}
      else if (score >= 60) {ranges['60-69']++}
      else {ranges['0-59']++}
    })

    return ranges
  }
}

export default SOPScoringEngine
