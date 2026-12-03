<template>
  <div class="weight-config-panel">
    <el-card shadow="never">
      <template #header>
        <div class="panel-header">
          <span class="panel-title">评分权重配置</span>
          <el-button
            size="small"
            @click="resetToDefault"
          >
            恢复默认
          </el-button>
        </div>
      </template>

      <!-- 权重滑块配置 -->
      <div class="weight-sliders">
        <div class="weight-item">
          <div class="weight-label">
            <span>教师主观打分</span>
            <span class="weight-value">{{ weights.teacherWeight }}%</span>
          </div>
          <el-slider
            v-model="weights.teacherWeight"
            :min="0"
            :max="100"
            :step="5"
            :show-tooltip="false"
            @change="validateTotal"
          />
        </div>

        <div class="weight-item">
          <div class="weight-label">
            <span>过程评价系统自动打分</span>
            <span class="weight-value">{{ weights.processWeight }}%</span>
          </div>
          <el-slider
            v-model="weights.processWeight"
            :min="0"
            :max="100"
            :step="5"
            :show-tooltip="false"
            @change="validateTotal"
          />
        </div>

        <div class="weight-item">
          <div class="weight-label">
            <span>实训数据与结果自动打分</span>
            <span class="weight-value">{{ weights.dataWeight }}%</span>
          </div>
          <el-slider
            v-model="weights.dataWeight"
            :min="0"
            :max="100"
            :step="5"
            :show-tooltip="false"
            @change="validateTotal"
          />
        </div>
      </div>

      <!-- 总和校验提示 -->
      <div
        class="total-validation"
        :class="{ 'is-error': !isTotalValid }"
      >
        <span>权重总和：{{ totalWeight }}%</span>
        <span v-if="!isTotalValid" class="error-text">总和必须为100%</span>
        <span v-else class="success-text">✓ 配置有效</span>
      </div>

      <!-- 扣分项管理 -->
      <el-divider content-position="left">扣分项管理</el-divider>

      <div class="deduction-management">
        <el-button
          type="primary"
          size="small"
          @click="addDeductionItem"
        >
          添加扣分项
        </el-button>

        <el-table
          :data="deductionItems"
          size="small"
          style="margin-top: 12px;"
        >
          <el-table-column
            prop="category"
            label="类别"
            width="120"
          >
            <template #default="{ row }">
              <el-tag
                :type="getCategoryTagType(row.category)"
                size="small"
              >
                {{ getCategoryLabel(row.category) }}
              </el-tag>
            </template>
          </el-table-column>

          <el-table-column
            prop="description"
            label="描述"
            min-width="180"
          />

          <el-table-column
            prop="deductionValue"
            label="扣分值"
            width="80"
            align="center"
          />

          <el-table-column
            prop="relatedStepId"
            label="关联步骤"
            width="100"
          />

          <el-table-column
            label="操作"
            width="80"
            align="center"
          >
            <template #default="{ row, $index }">
              <el-button
                size="small"
                text
                type="danger"
                @click="removeDeductionItem($index)"
              >
                删除
              </el-button>
            </template>
          </el-table-column>
        </el-table>
      </div>

      <!-- 保存按钮 -->
      <div class="save-actions">
        <el-button
          type="primary"
          :disabled="!isTotalValid"
          @click="saveConfig"
        >
          保存配置
        </el-button>
        <el-button @click="cancelConfig">
          取消
        </el-button>
      </div>
    </el-card>

    <!-- 添加扣分项对话框 -->
    <el-dialog
      v-model="deductionDialogVisible"
      title="添加扣分项"
      width="400px"
      append-to-body
      align-center
    >
      <el-form
        :model="newDeductionItem"
        label-width="80px"
        size="small"
      >
        <el-form-item label="类别">
          <el-select v-model="newDeductionItem.category">
            <el-option
              label="安全违规"
              value="SAFETY_VIOLATION"
            />
            <el-option
              label="操作不当"
              value="OPERATION_IMPROPER"
            />
            <el-option
              label="顺序错乱"
              value="SEQUENCE_ERROR"
            />
          </el-select>
        </el-form-item>

        <el-form-item label="描述">
          <el-input
            v-model="newDeductionItem.description"
            type="textarea"
            :rows="2"
          />
        </el-form-item>

        <el-form-item label="扣分值">
          <el-input-number
            v-model="newDeductionItem.deductionValue"
            :min="1"
            :max="100"
          />
        </el-form-item>

        <el-form-item label="关联步骤">
          <el-input
            v-model="newDeductionItem.relatedStepId"
            placeholder="可选"
          />
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="deductionDialogVisible = false">取消</el-button>
        <el-button
          type="primary"
          @click="confirmAddDeduction"
        >
          确认添加
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, computed } from 'vue'
import { ScoringConfig } from '../services/multiDimScoringEngine.js'
import { ScoringConfigDefinition } from '../services/sopDSL.js'

const DEFAULT_WEIGHTS = { teacherWeight: 20, processWeight: 40, dataWeight: 40 }

const weights = reactive({ ...DEFAULT_WEIGHTS })
const deductionItems = ref([])
const deductionDialogVisible = ref(false)
const newDeductionItem = reactive({
  category: 'SAFETY_VIOLATION',
  description: '',
  deductionValue: 10,
  relatedStepId: ''
})

const totalWeight = computed(() =>
  weights.teacherWeight + weights.processWeight + weights.dataWeight
)

const isTotalValid = computed(() => totalWeight.value === 100)

function validateTotal() {
  if (totalWeight.value !== 100) {
    const diff = 100 - totalWeight.value
    if (diff > 0) {
      weights.dataWeight += diff
    } else {
      weights.dataWeight += diff
    }
  }
}

function resetToDefault() {
  Object.assign(weights, DEFAULT_WEIGHTS)
  deductionItems.value = []
}

function addDeductionItem() {
  Object.assign(newDeductionItem, {
    category: 'SAFETY_VIOLATION',
    description: '',
    deductionValue: 10,
    relatedStepId: ''
  })
  deductionDialogVisible.value = true
}

function confirmAddDeduction() {
  if (!newDeductionItem.description) {
    return
  }
  deductionItems.value.push({
    id: `deduct_${Date.now()}`,
    category: newDeductionItem.category,
    description: newDeductionItem.description,
    deductionValue: newDeductionItem.deductionValue,
    relatedStepId: newDeductionItem.relatedStepId || null
  })
  deductionDialogVisible.value = false
}

function removeDeductionItem(index) {
  deductionItems.value.splice(index, 1)
}

function getCategoryLabel(category) {
  const labels = {
    SAFETY_VIOLATION: '安全违规',
    OPERATION_IMPROPER: '操作不当',
    SEQUENCE_ERROR: '顺序错乱'
  }
  return labels[category] || category
}

function getCategoryTagType(category) {
  const types = {
    SAFETY_VIOLATION: 'danger',
    OPERATION_IMPROPER: 'warning',
    SEQUENCE_ERROR: 'info'
  }
  return types[category] || 'info'
}

function saveConfig() {
  if (!isTotalValid.value) {
    return
  }
  const config = ScoringConfigDefinition.createCustomConfig(
    weights.teacherWeight,
    weights.processWeight,
    weights.dataWeight,
    deductionItems.value
  )
  emit('save', config)
}

function cancelConfig() {
  emit('cancel')
}

const emit = defineEmits(['save', 'cancel'])
</script>

<style scoped>
.weight-config-panel {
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

.weight-sliders {
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.weight-item {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.weight-label {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 14px;
}

.weight-value {
  font-weight: bold;
  color: #409eff;
}

.total-validation {
  margin-top: 16px;
  padding: 8px 12px;
  border-radius: 4px;
  background: #f0f9ff;
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 14px;
}

.total-validation.is-error {
  background: #fef0f0;
}

.error-text {
  color: #f56c6c;
  font-weight: bold;
}

.success-text {
  color: #67c23a;
  font-weight: bold;
}

.deduction-management {
  margin-top: 12px;
}

.save-actions {
  margin-top: 20px;
  display: flex;
  justify-content: flex-end;
  gap: 12px;
}
</style>
