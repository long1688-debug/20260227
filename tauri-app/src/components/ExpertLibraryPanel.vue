<template>
  <div class="expert-library-panel">
    <div class="panel-header">
      <h3 class="panel-title">
        📚 专家动作库
      </h3>
      <div class="panel-actions">
        <el-button
          size="small"
          @click="showImportDialog = true"
        >
          导入
        </el-button>
        <el-button
          size="small"
          @click="exportCurrentScenario"
        >
          导出
        </el-button>
        <el-button
          type="primary"
          size="small"
          @click="openCreateDialog()"
        >
          新建场景
        </el-button>
      </div>
    </div>

    <div class="panel-content">
      <!-- 场景列表 -->
      <div class="scenario-list">
        <div
          v-for="scenario in scenarios"
          :key="scenario.id"
          :class="['scenario-card', { active: isActiveScenario(scenario.id) }]"
          @click="selectScenario(scenario.id)"
        >
          <div class="scenario-header">
            <span class="scenario-name">{{ scenario.name }}</span>
            <el-tag
              :type="isActiveScenario(scenario.id) ? 'success' : 'info'"
              size="small"
            >
              {{ isActiveScenario(scenario.id) ? '使用中' : '未激活' }}
            </el-tag>
          </div>
          <div class="scenario-category">
            <el-tag size="small">
              {{ scenario.category }}
            </el-tag>
          </div>
          <div class="scenario-description">
            {{ scenario.description }}
          </div>
          <div class="scenario-stats">
            <span>{{ scenario.steps.length }} 个步骤</span>
            <span>总分: {{ calculateScenarioScore(scenario) }}%</span>
          </div>
          <div class="scenario-actions">
            <el-button
              size="small"
              @click.stop="editScenario(scenario.id)"
            >
              编辑
            </el-button>
            <el-button
              size="small"
              type="danger"
              @click.stop="deleteScenario(scenario.id)"
            >
              删除
            </el-button>
          </div>
        </div>
      </div>

      <!-- 空状态 -->
      <div
        v-if="scenarios.length === 0"
        class="empty-state"
      >
        <p>暂无专家场景</p>
        <el-button
          type="primary"
          @click="openCreateDialog()"
        >
          创建第一个场景
        </el-button>
      </div>
    </div>

    <!-- 创建/编辑场景对话框 -->
    <el-dialog
      v-model="showCreateDialog"
      :title="editingScenarioId ? '编辑场景' : '创建新场景'"
      width="600px"
    >
      <el-form
        :model="scenarioForm"
        label-width="100px"
      >
        <el-form-item label="场景名称">
          <el-input
            v-model="scenarioForm.name"
            placeholder="例如：化学滴定操作"
          />
        </el-form-item>
        <el-form-item label="场景分类">
          <el-select v-model="scenarioForm.category">
            <el-option
              label="实验操作"
              value="实验操作"
            />
            <el-option
              label="体育动作"
              value="体育动作"
            />
            <el-option
              label="舞蹈编排"
              value="舞蹈编排"
            />
            <el-option
              label="其他"
              value="其他"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="场景描述">
          <el-input
            v-model="scenarioForm.description"
            type="textarea"
            :rows="3"
            placeholder="描述该场景的标准操作流程"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showCreateDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="saveScenario"
        >
          保存
        </el-button>
      </template>
    </el-dialog>

    <!-- 导入对话框 -->
    <el-dialog
      v-model="showImportDialog"
      title="导入专家场景"
      width="600px"
    >
      <el-input
        v-model="importJson"
        type="textarea"
        :rows="10"
        placeholder="粘贴JSON格式的场景数据"
      />
      <template #footer>
        <el-button @click="showImportDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="importScenario"
        >
          导入
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { getExpertLibrary } from '@/services/expertLibrary'

const expertLibrary = getExpertLibrary()

const scenarios = ref([])
const showCreateDialog = ref(false)
const showImportDialog = ref(false)
const importJson = ref('')
const editingScenarioId = ref(null)

const scenarioForm = ref({
  name: '',
  category: '实验操作',
  description: ''
})

onMounted(() => {
  loadScenarios()
})

function loadScenarios() {
  scenarios.value = expertLibrary.getScenarios()
}

function isActiveScenario(scenarioId) {
  return expertLibrary.activeScenario === scenarioId
}

function selectScenario(scenarioId) {
  expertLibrary.setActiveScenario(scenarioId)
  ElMessage.success(`已激活场景: ${expertLibrary.getScenario(scenarioId).name}`)
  loadScenarios()
}

function calculateScenarioScore(scenario) {
  if (!scenario.steps || scenario.steps.length === 0) {
    return 0
  }
  const totalWeight = scenario.steps.reduce((sum, step) => {
    return sum + (scenario.scoring?.weights?.[step.id] || 0)
  }, 0)
  return Math.round(totalWeight * 100)
}

  function openCreateDialog() {
    editingScenarioId.value = null
    scenarioForm.value = {
    name: '',
    category: '实验操作',
    description: ''
  }
  showCreateDialog.value = true
}

function editScenario(scenarioId) {
  const scenario = expertLibrary.getScenario(scenarioId)
  if (!scenario) {
    return
  }

  editingScenarioId.value = scenarioId
  scenarioForm.value = {
    name: scenario.name,
    category: scenario.category,
    description: scenario.description
  }
  showCreateDialog.value = true
}

function saveScenario() {
  if (!scenarioForm.value.name) {
    ElMessage.warning('请输入场景名称')
    return
  }

  if (editingScenarioId.value) {
    expertLibrary.updateScenario(editingScenarioId.value, scenarioForm.value)
    ElMessage.success('场景已更新')
  } else {
    const scenario = {
      ...scenarioForm.value,
      steps: [],
      scoring: {
        weights: {},
        passThreshold: 75
      }
    }
    expertLibrary.addScenario(scenario)
    ElMessage.success('场景已创建')
  }

  showCreateDialog.value = false
  loadScenarios()
}

function deleteScenario(scenarioId) {
  ElMessageBox.confirm(
    '确定要删除该场景吗？此操作不可恢复。',
    '删除确认',
    {
      confirmButtonText: '删除',
      cancelButtonText: '取消',
      type: 'warning'
    }
  ).then(() => {
    expertLibrary.deleteScenario(scenarioId)
    ElMessage.success('场景已删除')
    loadScenarios()
  }).catch(() => {})
}

function exportCurrentScenario() {
  const scenarioId = expertLibrary.activeScenario
  if (!scenarioId) {
    ElMessage.warning('请先选择一个场景')
    return
  }

  const json = expertLibrary.exportScenario(scenarioId)
  navigator.clipboard.writeText(json).then(() => {
    ElMessage.success('场景JSON已复制到剪贴板')
  }).catch(() => {
    ElMessage.error('复制失败')
  })
}

function importScenario() {
  if (!importJson.value) {
    ElMessage.warning('请输入JSON数据')
    return
  }

  try {
    expertLibrary.importScenario(importJson.value)
    ElMessage.success('场景导入成功')
    showImportDialog.value = false
    importJson.value = ''
    loadScenarios()
  } catch (e) {
    ElMessage.error('导入失败: ' + e.message)
  }
}
</script>

<style lang="scss" scoped>
.expert-library-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  padding: 12px;
  background: var(--oem-app-bg, #05070C);
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;

  .panel-actions {
    display: flex;
    gap: 6px;

    :deep(.el-button) {
      padding: 5px 10px;
      font-size: 11px;
    }
  }
}

.panel-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--oem-text, #D6DFE9);
  margin: 0;
}

.panel-content {
  flex: 1;
  overflow-y: auto;
}

.scenario-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.scenario-card {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 12px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    border-color: #4ECDC4;
    background: #132842;
  }

  &.active {
    border-color: #4ECDC4;
    background: #132842;
  }
}

.scenario-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}

.scenario-name {
  font-size: 13px;
  font-weight: 500;
  color: #FFFFFF;
}

.scenario-category {
  margin-bottom: 6px;
}

.scenario-description {
  font-size: 11px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-bottom: 8px;
  line-height: 1.4;
}

.scenario-stats {
  display: flex;
  gap: 12px;
  font-size: 11px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-bottom: 8px;
}

.scenario-actions {
  display: flex;
  gap: 6px;

  :deep(.el-button) {
    padding: 4px 8px;
    font-size: 11px;
  }
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 40px 20px;
  color: var(--oem-text-dim, #7D8DA1);

  p {
    margin-bottom: 12px;
  }
}
</style>
