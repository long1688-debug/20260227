<template>
  <div class="score-report-panel">
    <el-card shadow="never">
      <template #header>
        <div class="panel-header">
          <span class="panel-title">评分报告</span>
          <div class="header-actions">
            <el-radio-group v-model="viewMode" size="small">
              <el-radio-button value="personal">个人</el-radio-button>
              <el-radio-button value="group">小组</el-radio-button>
            </el-radio-group>
            <el-button size="small" @click="exportReport">导出</el-button>
          </div>
        </div>
      </template>

      <!-- 个人视图 -->
      <div v-if="viewMode === 'personal'" class="personal-view">
        <!-- 四维度评分展示 -->
        <div class="dimension-scores">
          <div
            v-for="dim in scoreReport.dimensions"
            :key="dim.dimension"
            class="dimension-card"
            :class="getDimensionClass(dim.dimension)"
          >
            <div class="dim-header">
              <span class="dim-name">{{ getDimensionName(dim.dimension) }}</span>
              <span class="dim-weight">权重: {{ dim.weight }}%</span>
            </div>
            <div class="dim-scores">
              <div class="dim-raw">原始分: {{ dim.rawScore.toFixed(1) }}</div>
              <div class="dim-weighted">加权分: {{ dim.weightedScore.toFixed(1) }}</div>
            </div>
            <el-progress
              :percentage="dim.rawScore"
              :color="getDimensionColor(dim.dimension)"
              :stroke-width="8"
              :show-text="false"
            />
          </div>
        </div>

        <!-- 总分 -->
        <div class="total-score">
          <span class="total-label">综合得分</span>
          <span class="total-value" :class="{ 'veto': scoreReport.vetoTriggered }">
            {{ scoreReport.vetoTriggered ? '0 (一票否决)' : scoreReport.totalScore.toFixed(1) }}
          </span>
        </div>

        <!-- 扣分项明细 -->
        <el-divider content-position="left">扣分项明细</el-divider>
        <div class="deduction-list">
          <div
            v-for="violation in scoreReport.violations"
            :key="violation.timestamp"
            class="deduction-item"
            :class="getViolationClass(violation.type)"
          >
            <el-tag :type="getViolationTagType(violation.type)" size="small">
              {{ getViolationTypeLabel(violation.type) }}
            </el-tag>
            <span class="deduction-desc">{{ violation.description }}</span>
            <span class="deduction-step" v-if="violation.stepId">步骤: {{ violation.stepId }}</span>
            <span class="deduction-value" v-if="violation.deductionValue">-{{ violation.deductionValue }}分</span>
          </div>
          <div v-if="scoreReport.violations.length === 0" class="no-deductions">
            无扣分项
          </div>
        </div>

        <!-- 评分依据查看 -->
        <el-divider content-position="left">评分依据</el-divider>
        <div class="evidence-section">
          <el-collapse>
            <el-collapse-item
              v-for="stepScore in scoreReport.stepScores"
              :key="stepScore.stepId"
              :title="`${stepScore.stepName} (${stepScore.status}) - ${stepScore.score}/${stepScore.maxScore}`"
            >
              <div class="evidence-detail">
                <div class="evidence-status">
                  状态: {{ stepScore.status }}
                </div>
                <div class="evidence-score">
                  得分: {{ stepScore.score }} / {{ stepScore.maxScore }}
                </div>
                <div v-if="stepScore.violations?.length > 0" class="evidence-violations">
                  <div v-for="v in stepScore.violations" :key="v.timestamp" class="evidence-violation">
                    {{ v.reason }}
                  </div>
                </div>
              </div>
            </el-collapse-item>
          </el-collapse>
        </div>
      </div>

      <!-- 小组视图 -->
      <div v-if="viewMode === 'group'" class="group-view">
        <div class="group-total">
          <span class="group-total-label">小组总分</span>
          <span class="group-total-value">{{ groupReport?.groupTotalScore?.toFixed(1) || '--' }}</span>
          <span class="group-rank" v-if="groupReport?.groupRank">排名: 第{{ groupReport.groupRank }}名</span>
        </div>

        <el-table :data="groupReport?.memberScores || []" size="small">
          <el-table-column prop="studentName" label="姓名" min-width="100" />
          <el-table-column prop="personalScore" label="个人得分" width="100" align="center">
            <template #default="{ row }">
              {{ row.personalScore?.toFixed(1) }}
            </template>
          </el-table-column>
          <el-table-column prop="contributionWeight" label="贡献权重" width="100" align="center">
            <template #default="{ row }">
              {{ (row.contributionWeight * 100)?.toFixed(1) }}%
            </template>
          </el-table-column>
          <el-table-column prop="contributionScore" label="贡献得分" width="100" align="center">
            <template #default="{ row }">
              {{ row.contributionScore?.toFixed(1) }}
            </template>
          </el-table-column>
        </el-table>

        <el-divider content-position="left">小组扣分汇总</el-divider>
        <div class="group-deductions">
          <div
            v-for="deduction in groupReport?.deductionSummary || []"
            :key="deduction.studentId + deduction.description"
            class="group-deduction-item"
          >
            <el-tag :type="getViolationTagType(deduction.type)" size="small">
              {{ getViolationTypeLabel(deduction.type) }}
            </el-tag>
            <span class="deduction-student">{{ deduction.studentName }}</span>
            <span class="deduction-desc">{{ deduction.description }}</span>
          </div>
        </div>
      </div>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, computed } from 'vue'

const viewMode = ref('personal')
const scoreReport = reactive({
  dimensions: [],
  totalScore: 0,
  violations: [],
  vetoTriggered: false,
  stepScores: [],
  videoSegmentRefs: []
})
const groupReport = ref(null)

const DIMENSION_NAMES = {
  teacher: '教师主观打分',
  process: '过程评价',
  data: '数据结果',
  deduction: '扣分项'
}

const DIMENSION_COLORS = {
  teacher: '#409eff',
  process: '#67c23a',
  data: '#e6a23c',
  deduction: '#f56c6c'
}

const VIOLATION_LABELS = {
  SAFETY_VIOLATION: '安全违规',
  OPERATION_IMPROPER: '操作不当',
  SEQUENCE_ERROR: '顺序错乱',
  EXECUTION_VIOLATION: '执行违规'
}

function getDimensionName(dim) {
  return DIMENSION_NAMES[dim] || dim
}

function getDimensionColor(dim) {
  return DIMENSION_COLORS[dim] || '#909399'
}

function getDimensionClass(dim) {
  return `dim-${dim}`
}

function getViolationTypeLabel(type) {
  return VIOLATION_LABELS[type] || type
}

function getViolationTagType(type) {
  const types = {
    SAFETY_VIOLATION: 'danger',
    OPERATION_IMPROPER: 'warning',
    SEQUENCE_ERROR: 'info',
    EXECUTION_VIOLATION: 'info'
  }
  return types[type] || 'info'
}

function getViolationClass(type) {
  return `violation-${type?.toLowerCase()?.replace('_', '-') || 'default'}`
}

function setScoreReport(report) {
  Object.assign(scoreReport, report)
}

function setGroupReport(report) {
  groupReport.value = report
}

function exportReport() {
  if (viewMode.value === 'personal') {
    const data = JSON.stringify(scoreReport, null, 2)
    downloadFile(data, 'score_report.json')
  } else if (groupReport.value) {
    const data = JSON.stringify(groupReport.value, null, 2)
    downloadFile(data, 'group_score_report.json')
  }
}

function downloadFile(content, filename) {
  const blob = new Blob([content], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.click()
  URL.revokeObjectURL(url)
}

defineExpose({
  setScoreReport,
  setGroupReport
})
</script>

<style scoped>
.score-report-panel {
  padding: 16px;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.panel-title {
  font-size: 16px;
  font-weight: bold;
}

.header-actions {
  display: flex;
  gap: 12px;
  align-items: center;
}

.dimension-scores {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12px;
  margin-bottom: 16px;
}

.dimension-card {
  padding: 12px;
  border-radius: 8px;
  border: 1px solid var(--el-border-color);
}

.dim-header {
  display: flex;
  justify-content: space-between;
  margin-bottom: 8px;
}

.dim-name {
  font-weight: bold;
  font-size: 14px;
}

.dim-weight {
  font-size: 12px;
  color: #909399;
}

.dim-scores {
  display: flex;
  justify-content: space-between;
  font-size: 13px;
  margin-bottom: 8px;
}

.dim-raw {
  color: #606266;
}

.dim-weighted {
  color: #409eff;
  font-weight: bold;
}

.total-score {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 16px;
  background: #f0f9ff;
  border-radius: 8px;
  margin-bottom: 16px;
}

.total-label {
  font-size: 16px;
  font-weight: bold;
}

.total-value {
  font-size: 24px;
  font-weight: bold;
  color: #409eff;
}

.total-value.veto {
  color: #f56c6c;
}

.deduction-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.deduction-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  border-radius: 4px;
  background: #fef0f0;
}

.deduction-desc {
  flex: 1;
  font-size: 13px;
}

.deduction-step {
  font-size: 12px;
  color: #909399;
}

.deduction-value {
  font-weight: bold;
  color: #f56c6c;
}

.no-deductions {
  text-align: center;
  color: #909399;
  padding: 12px;
}

.evidence-section {
  margin-top: 8px;
}

.evidence-detail {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 13px;
}

.evidence-violations {
  margin-top: 4px;
}

.evidence-violation {
  color: #f56c6c;
  font-size: 12px;
}

.group-view {
  margin-top: 12px;
}

.group-total {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  padding: 16px;
  background: #f0f9ff;
  border-radius: 8px;
  margin-bottom: 16px;
}

.group-total-label {
  font-size: 16px;
  font-weight: bold;
}

.group-total-value {
  font-size: 24px;
  font-weight: bold;
  color: #409eff;
}

.group-rank {
  font-size: 14px;
  color: #67c23a;
}

.group-deductions {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.group-deduction-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  border-radius: 4px;
  background: #fef0f0;
}

.deduction-student {
  font-weight: bold;
  font-size: 13px;
}
</style>
