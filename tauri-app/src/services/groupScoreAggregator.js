/**
 * Group Score Aggregator - 小组评分聚合
 *
 * 功能：
 * 1. 从多个学生的ScoreReport中提取personalScore，汇总为groupTotalScore
 * 2. 多种分摊策略：均分、按权重、按贡献度
 * 3. 小组排名
 * 4. 小组成绩报告生成（JSON/CSV导出）
 */

export const STRATEGY = {
  AVERAGE: 'average',
  WEIGHTED: 'weighted',
  CONTRIBUTION: 'contribution'
}

class MemberScoreContribution {
  constructor(studentId, studentName, personalScore, contributionWeight, contributionScore) {
    this.studentId = studentId
    this.studentName = studentName
    this.personalScore = personalScore
    this.contributionWeight = contributionWeight
    this.contributionScore = contributionScore
  }
}

class GroupScoreReport {
  constructor(groupId, sopId) {
    this.groupId = groupId
    this.sopId = sopId
    this.memberScores = []
    this.groupTotalScore = 0
    this.groupRank = 0
    this.strategy = STRATEGY.WEIGHTED
    this.deductionSummary = []
    this.timestamp = Date.now()
  }
}

export class GroupScoreAggregator {
  constructor(strategy = STRATEGY.WEIGHTED) {
    this.strategy = strategy
    this.groups = new Map()
    this.groupReports = new Map()
  }

  setStrategy(strategy) {
    this.strategy = strategy
  }

  /**
   * 添加学生评分到小组
   */
  addStudentScore(groupId, studentId, studentName, scoreReport) {
    if (!this.groups.has(groupId)) {
      this.groups.set(groupId, new Map())
    }
    this.groups.get(groupId).set(studentId, {
      studentName,
      scoreReport,
      personalScore: scoreReport.totalScore || 0,
      manualContributionWeight: null
    })
  }

  /**
   * 设置教师手动贡献度权重
   */
  setManualContributionWeight(groupId, studentId, weight) {
    const group = this.groups.get(groupId)
    if (group && group.has(studentId)) {
      group.get(studentId).manualContributionWeight = weight
    }
  }

  /**
   * 计算小组评分
   */
  calculateGroupScore(groupId, sopId) {
    const group = this.groups.get(groupId)
    if (!group || group.size === 0) {
      return null
    }

    const report = new GroupScoreReport(groupId, sopId)
    report.strategy = this.strategy

    const members = Array.from(group.entries()).map(([studentId, data]) => ({
      studentId,
      studentName: data.studentName,
      personalScore: data.personalScore,
      manualContributionWeight: data.manualContributionWeight,
      scoreReport: data.scoreReport
    }))

    if (this.strategy === STRATEGY.AVERAGE) {
      const total = members.reduce((sum, m) => sum + m.personalScore, 0)
      report.groupTotalScore = total / members.length

      members.forEach(m => {
        report.memberScores.push(new MemberScoreContribution(
          m.studentId, m.studentName, m.personalScore,
          1 / members.length, m.personalScore / members.length
        ))
      })
    } else if (this.strategy === STRATEGY.WEIGHTED) {
      const totalScore = members.reduce((sum, m) => sum + m.personalScore, 0)
      report.groupTotalScore = totalScore / members.length

      members.forEach(m => {
        const weight = totalScore > 0 ? m.personalScore / totalScore : 0
        const contribution = m.personalScore * weight * members.length
        report.memberScores.push(new MemberScoreContribution(
          m.studentId, m.studentName, m.personalScore, weight, contribution / members.length
        ))
      })
    } else if (this.strategy === STRATEGY.CONTRIBUTION) {
      const totalWeight = members.reduce((sum, m) => sum + (m.manualContributionWeight || 0), 0)
      let totalContribution = 0

      members.forEach(m => {
        const weight = totalWeight > 0 ? (m.manualContributionWeight || 0) / totalWeight : 0
        const contribution = m.personalScore * weight
        totalContribution += contribution
        report.memberScores.push(new MemberScoreContribution(
          m.studentId, m.studentName, m.personalScore, weight, contribution
        ))
      })

      report.groupTotalScore = totalContribution
    }

    report.deductionSummary = this._collectGroupDeductions(members)

    this.groupReports.set(groupId, report)
    return report
  }

  _collectGroupDeductions(members) {
    const deductions = []
    members.forEach(m => {
      if (m.scoreReport?.violations) {
        m.scoreReport.violations.forEach(v => {
          deductions.push({
            studentId: m.studentId,
            studentName: m.studentName,
            type: v.type,
            description: v.description,
            deductionValue: v.deductionValue || 0,
            stepId: v.stepId
          })
        })
      }
    })
    return deductions
  }

  /**
   * 计算多个小组的排名
   */
  calculateGroupRanking(sopId) {
    const allReports = Array.from(this.groupReports.values())
      .filter(r => r.sopId === sopId)

    allReports.sort((a, b) => b.groupTotalScore - a.groupTotalScore)

    allReports.forEach((report, index) => {
      report.groupRank = index + 1
    })

    return allReports
  }

  /**
   * 导出小组成绩报告为JSON
   */
  exportToJSON(groupId) {
    const report = this.groupReports.get(groupId)
    if (!report) {return null}
    return JSON.stringify(report, null, 2)
  }

  /**
   * 导出小组成绩报告为CSV
   */
  exportToCSV(groupId) {
    const report = this.groupReports.get(groupId)
    if (!report) {return null}

    const headers = ['学生ID', '学生姓名', '个人得分', '贡献权重', '贡献得分']
    const rows = [headers.join(',')]

    report.memberScores.forEach(m => {
      rows.push([
        m.studentId,
        m.studentName,
        m.personalScore.toFixed(2),
        (m.contributionWeight * 100).toFixed(2) + '%',
        m.contributionScore.toFixed(2)
      ].join(','))
    })

    rows.push('')
    rows.push(`小组总分,${report.groupTotalScore.toFixed(2)}`)
    rows.push(`小组排名,${report.groupRank}`)
    rows.push(`分摊策略,${report.strategy}`)

    return rows.join('\n')
  }

  /**
   * 获取所有小组报告
   */
  getAllGroupReports() {
    return Array.from(this.groupReports.values())
  }

  /**
   * 清除数据
   */
  clear() {
    this.groups.clear()
    this.groupReports.clear()
  }
}

export default {
  GroupScoreAggregator,
  GroupScoreReport,
  MemberScoreContribution,
  STRATEGY
}
