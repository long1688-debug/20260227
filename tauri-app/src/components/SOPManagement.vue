<template>
  <div class="sop-management">
    <!-- 顶部工具栏 -->
    <div class="toolbar">
      <h2>📋 SOP标准操作程序管理</h2>
      <div class="toolbar-actions">
        <el-button
          type="primary"
          @click="showCreateDialog = true"
        >
          ➕ 新建SOP
        </el-button>
        <el-button
          @click="showImportDialog = true"
        >
          📥 导入SOP
        </el-button>
        <el-button
          @click="loadExampleSOP"
        >
          📚 加载示例
        </el-button>
        <el-button
          @click="showStatistics = true"
        >
          📊 统计分析
        </el-button>
      </div>
    </div>

    <!-- SOP列表 -->
    <div class="sop-list">
      <div
        v-for="sop in sopList"
        :key="sop.id"
        class="sop-card"
      >
        <div class="sop-header">
          <h3>{{ sop.name }}</h3>
          <el-tag :type="getDifficultyType(sop.metadata?.difficulty)">
            {{ getDifficultyLabel(sop.metadata?.difficulty) }}
          </el-tag>
        </div>

        <div class="sop-meta">
          <span>📝 {{ sop.steps.length }} 个步骤</span>
          <span>👤 {{ sop.metadata?.author || '未知' }}</span>
          <span>📂 {{ sop.metadata?.category || '未分类' }}</span>
          <span>🏷️ {{ (sop.metadata?.tags || []).join(', ') }}</span>
        </div>

        <div class="sop-description">
          {{ sop.description }}
        </div>

        <div class="sop-actions">
          <el-button
            size="small"
            @click="viewSOPDetail(sop)"
          >
            👁️ 查看
          </el-button>
          <el-button
            size="small"
            type="primary"
            @click="editSOP(sop)"
          >
            ✏️ 编辑
          </el-button>
          <el-button
            size="small"
            type="success"
            @click="useSOP(sop)"
          >
            ▶️ 使用
          </el-button>
          <el-button
            size="small"
            @click="exportSOP(sop)"
          >
            💾 导出
          </el-button>
          <el-button
            size="small"
            type="danger"
            @click="deleteSOP(sop)"
          >
            🗑️ 删除
          </el-button>
        </div>
      </div>

      <div
        v-if="sopList.length === 0"
        class="empty-state"
      >
        <p>暂无SOP，请创建或导入</p>
      </div>
    </div>

    <!-- 创建/编辑SOP对话框 -->
    <el-dialog
      v-model="showCreateDialog"
      :title="editingSOP ? '编辑SOP' : '新建SOP'"
      width="900px"
      top="5vh"
    >
      <el-form
        :model="sopForm"
        label-width="120px"
      >
        <el-form-item label="SOP名称">
          <el-input
            v-model="sopForm.name"
            placeholder="请输入SOP名称"
          />
        </el-form-item>

        <el-form-item label="描述">
          <el-input
            v-model="sopForm.description"
            type="textarea"
            :rows="3"
            placeholder="请输入SOP描述"
          />
        </el-form-item>

        <el-row :gutter="20">
          <el-col :span="8">
            <el-form-item label="作者">
              <el-input v-model="sopForm.author" />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item label="分类">
              <el-input v-model="sopForm.category" />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item label="难度">
              <el-select v-model="sopForm.difficulty">
                <el-option
                  label="简单"
                  value="easy"
                />
                <el-option
                  label="中等"
                  value="medium"
                />
                <el-option
                  label="困难"
                  value="hard"
                />
              </el-select>
            </el-form-item>
          </el-col>
        </el-row>

        <el-form-item label="标签">
          <el-input
            v-model="sopForm.tags"
            placeholder="多个标签用逗号分隔"
          />
        </el-form-item>

        <el-divider>步骤定义</el-divider>

        <!-- 步骤列表 -->
        <div class="steps-editor">
          <div
            v-for="(step, index) in sopForm.steps"
            :key="index"
            class="step-editor"
          >
            <div class="step-header">
              <h4>步骤 {{ index + 1 }}</h4>
              <el-button
                size="small"
                type="danger"
                @click="removeStep(index)"
              >
                删除步骤
              </el-button>
            </div>

            <el-form-item label="步骤名称">
              <el-input
                v-model="step.name"
                placeholder="请输入步骤名称"
              />
            </el-form-item>

            <el-form-item label="步骤描述">
              <el-input
                v-model="step.description"
                type="textarea"
                :rows="2"
                placeholder="请输入步骤描述"
              />
            </el-form-item>

            <el-form-item label="专家提示">
              <el-input
                v-model="step.expertNotes"
                type="textarea"
                :rows="2"
                placeholder="请输入专家经验提示"
              />
            </el-form-item>

            <!-- 事件定义 -->
            <div class="events-editor">
              <h5>可观测事件</h5>
              <div
                v-for="(event, eventIndex) in step.events"
                :key="eventIndex"
                class="event-row"
              >
                <el-select
                  v-model="event.type"
                  placeholder="事件类型"
                  style="width: 150px"
                >
                  <el-option
                    label="物体检测"
                    value="object_detection"
                  />
                  <el-option
                    label="姿态检测"
                    value="pose_detection"
                  />
                  <el-option
                    label="手势识别"
                    value="gesture"
                  />
                  <el-option
                    label="工具使用"
                    value="tool_usage"
                  />
                  <el-option
                    label="语音识别"
                    value="voice"
                  />
                  <el-option
                    label="计时器"
                    value="timer"
                  />
                </el-select>

                <el-input
                  v-model="event.signal"
                  placeholder="信号描述"
                  style="width: 200px; margin-left: 10px"
                />

                <el-input-number
                  v-model="event.confidence"
                  :min="0"
                  :max="1"
                  :step="0.05"
                  placeholder="置信度"
                  style="width: 120px; margin-left: 10px"
                />

                <el-button
                  size="small"
                  type="danger"
                  @click="removeEvent(step, eventIndex)"
                >
                  删除
                </el-button>
              </div>

              <el-button
                size="small"
                @click="addEvent(step)"
              >
                ➕ 添加事件
              </el-button>
            </div>

            <!-- 约束定义 -->
            <div class="constraints-editor">
              <h5>约束条件</h5>
              <el-form-item label="超时时间(ms)">
                <el-input-number
                  v-model="step.constraints.timeout"
                  :min="0"
                  :step="1000"
                />
              </el-form-item>

              <el-form-item label="依赖步骤">
                <el-select
                  v-model="step.constraints.dependencies"
                  multiple
                  placeholder="选择依赖的步骤"
                >
                  <el-option
                    v-for="(s, idx) in sopForm.steps.slice(0, index)"
                    :key="idx"
                    :label="s.name"
                    :value="s.id"
                  />
                </el-select>
              </el-form-item>

              <el-form-item label="禁止行为">
                <el-input
                  v-model="step.constraints.forbiddenText"
                  placeholder="多个禁止行为用逗号分隔"
                />
              </el-form-item>
            </div>

            <!-- 评分规则 -->
            <div class="scoring-editor">
              <h5>评分规则</h5>
              <el-row :gutter="20">
                <el-col :span="6">
                  <el-form-item label="权重">
                    <el-input-number
                      v-model="step.scoring.weight"
                      :min="0"
                      :max="100"
                    />
                  </el-form-item>
                </el-col>
                <el-col :span="6">
                  <el-form-item label="扣分">
                    <el-input-number
                      v-model="step.scoring.deduction"
                      :min="0"
                      :max="100"
                    />
                  </el-form-item>
                </el-col>
                <el-col :span="6">
                  <el-form-item label="容差">
                    <el-input-number
                      v-model="step.scoring.tolerance"
                      :min="0"
                      :max="100"
                    />
                  </el-form-item>
                </el-col>
                <el-col :span="6">
                  <el-form-item label="一票否决">
                    <el-switch v-model="step.scoring.veto" />
                  </el-form-item>
                </el-col>
              </el-row>
            </div>
          </div>

          <el-button
            type="primary"
            @click="addStep"
          >
            ➕ 添加步骤
          </el-button>
        </div>
      </el-form>

      <template #footer>
        <el-button @click="showCreateDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="saveSOP"
        >
          保存
        </el-button>
      </template>
    </el-dialog>

    <!-- SOP详情对话框 -->
    <el-dialog
      v-model="showDetailDialog"
      title="SOP详情"
      width="800px"
    >
      <div
        v-if="selectedSOP"
        class="sop-detail"
      >
        <h2>{{ selectedSOP.name }}</h2>
        <p>{{ selectedSOP.description }}</p>

        <el-descriptions
          :column="3"
          border
        >
          <el-descriptions-item label="作者">
            {{ selectedSOP.metadata?.author || '未知' }}
          </el-descriptions-item>
          <el-descriptions-item label="分类">
            {{ selectedSOP.metadata?.category || '未分类' }}
          </el-descriptions-item>
          <el-descriptions-item label="难度">
            {{ getDifficultyLabel(selectedSOP.metadata?.difficulty) }}
          </el-descriptions-item>
        </el-descriptions>

        <el-divider>步骤详情</el-divider>

        <el-timeline>
          <el-timeline-item
            v-for="(step, index) in selectedSOP.steps"
            :key="step.id"
            :timestamp="`步骤 ${index + 1}`"
            placement="top"
          >
            <el-card>
              <h4>{{ step.name }}</h4>
              <p>{{ step.description }}</p>

              <div
                v-if="step.expertNotes"
                class="expert-notes"
              >
                <strong>💡 专家提示:</strong> {{ step.expertNotes }}
              </div>

              <div class="step-events">
                <h5>可观测事件:</h5>
                <el-tag
                  v-for="event in step.events"
                  :key="event.id"
                  size="small"
                  style="margin: 5px"
                >
                  {{ event.signal }} ({{ (event.confidence * 100).toFixed(0) }}%)
                </el-tag>
              </div>

              <div class="step-constraints">
                <h5>约束条件:</h5>
                <span v-if="step.constraints?.timeout">
                  ⏱️ 超时: {{ step.constraints.timeout }}ms
                </span>
                <span v-if="step.constraints?.dependencies">
                  🔗 依赖: {{ step.constraints.dependencies.join(', ') }}
                </span>
              </div>

              <div class="step-scoring">
                <h5>评分规则:</h5>
                <span>权重: {{ step.scoring?.weight }}%</span>
                <span v-if="step.scoring?.deduction">
                  扣分: {{ step.scoring.deduction }}
                </span>
                <span
                  v-if="step.scoring?.veto"
                  class="veto-tag"
                >
                  ⚠️ 一票否决
                </span>
              </div>
            </el-card>
          </el-timeline-item>
        </el-timeline>
      </div>
    </el-dialog>

    <!-- 导入SOP对话框 -->
    <el-dialog
      v-model="showImportDialog"
      title="导入SOP"
      width="600px"
    >
      <div class="import-section">
        <el-upload
          drag
          accept=".json"
          :auto-upload="false"
          :show-file-list="false"
          :on-change="handleFileUpload"
        >
          <div class="upload-dropzone">
            <span class="upload-icon">📁</span>
            <p>拖拽 SOP JSON 文件到此处，或点击选择文件</p>
          </div>
        </el-upload>

        <el-divider content-position="center">或粘贴 JSON</el-divider>

        <p>粘贴SOP JSON定义:</p>
        <el-input
          v-model="importJSON"
          type="textarea"
          :rows="10"
          placeholder="粘贴SOP JSON定义..."
        />
      </div>

      <template #footer>
        <el-button @click="showImportDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="importSOP"
        >
          导入
        </el-button>
      </template>
    </el-dialog>

    <!-- 统计分析对话框 -->
    <el-dialog
      v-model="showStatistics"
      title="SOP统计分析"
      width="800px"
    >
      <div class="statistics-content">
        <el-row :gutter="20">
          <el-col :span="8">
            <el-card>
              <div class="stat-card">
                <div class="stat-value">
                  {{ sopList.length }}
                </div>
                <div class="stat-label">
                  SOP总数
                </div>
              </div>
            </el-card>
          </el-col>
          <el-col :span="8">
            <el-card>
              <div class="stat-card">
                <div class="stat-value">
                  {{ totalSteps }}
                </div>
                <div class="stat-label">
                  步骤总数
                </div>
              </div>
            </el-card>
          </el-col>
          <el-col :span="8">
            <el-card>
              <div class="stat-card">
                <div class="stat-value">
                  {{ categories.size }}
                </div>
                <div class="stat-label">
                  分类数量
                </div>
              </div>
            </el-card>
          </el-col>
        </el-row>
      </div>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { SOPDSLBuilder, SOPExampleFactory } from '@/services/sopDSL'

const emit = defineEmits(['use-sop'])

const sopList = ref([])
const showCreateDialog = ref(false)
const showDetailDialog = ref(false)
const showImportDialog = ref(false)
const showStatistics = ref(false)
const editingSOP = ref(null)
const selectedSOP = ref(null)
const importJSON = ref('')

const sopForm = reactive({
  name: '',
  description: '',
  author: '',
  category: '',
  difficulty: 'medium',
  tags: '',
  steps: []
})

const totalSteps = computed(() => {
  return sopList.value.reduce((sum, sop) => sum + sop.steps.length, 0)
})

const categories = computed(() => {
  const cats = new Set()
  sopList.value.forEach(sop => {
    if (sop.metadata?.category) {
      cats.add(sop.metadata.category)
    }
  })
  return cats
})

onMounted(() => {
  loadSOPList()
})

const loadSOPList = () => {
  const saved = localStorage.getItem('sop_list')
  if (saved) {
    try {
      sopList.value = JSON.parse(saved)
    } catch (e) {
      console.error('加载SOP列表失败:', e)
      sopList.value = []
    }
  }
}

const saveSOPList = () => {
  localStorage.setItem('sop_list', JSON.stringify(sopList.value))
}

const addStep = () => {
  sopForm.steps.push({
    id: `step_${Date.now()}`,
    name: '',
    description: '',
    expertNotes: '',
    events: [],
    constraints: {
      timeout: 0,
      dependencies: [],
      forbiddenText: ''
    },
    scoring: {
      weight: 10,
      deduction: 0,
      veto: false,
      tolerance: 0
    }
  })
}

const removeStep = (index) => {
  sopForm.steps.splice(index, 1)
}

const addEvent = (step) => {
  step.events.push({
    id: `event_${Date.now()}`,
    type: 'object_detection',
    signal: '',
    confidence: 0.8,
    parameters: {}
  })
}

const removeEvent = (step, index) => {
  step.events.splice(index, 1)
}

const saveSOP = () => {
  if (!sopForm.name) {
    ElMessage.warning('请输入SOP名称')
    return
  }

  if (sopForm.steps.length === 0) {
    ElMessage.warning('请至少添加一个步骤')
    return
  }

  const sop = {
    id: editingSOP.value?.id || `sop_${Date.now()}`,
    name: sopForm.name,
    description: sopForm.description,
    version: editingSOP.value?.version || '1.0.0',
    createdAt: editingSOP.value?.createdAt || new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    metadata: {
      author: sopForm.author,
      category: sopForm.category,
      difficulty: sopForm.difficulty,
      tags: sopForm.tags.split(',').map(t => t.trim()).filter(t => t)
    },
    steps: sopForm.steps.map((step, index) => ({
      ...step,
      order: index + 1,
      constraints: {
        ...step.constraints,
        forbidden: step.constraints.forbiddenText
          ? step.constraints.forbiddenText.split(',').map(f => f.trim()).filter(f => f)
          : []
      }
    }))
  }

  if (editingSOP.value) {
    const index = sopList.value.findIndex(s => s.id === editingSOP.value.id)
    if (index >= 0) {
      sopList.value[index] = sop
    }
    ElMessage.success('SOP更新成功')
  } else {
    sopList.value.push(sop)
    ElMessage.success('SOP创建成功')
  }

  saveSOPList()
  showCreateDialog.value = false
  resetForm()
}

const editSOP = (sop) => {
  editingSOP.value = sop
  sopForm.name = sop.name
  sopForm.description = sop.description
  sopForm.author = sop.metadata?.author || ''
  sopForm.category = sop.metadata?.category || ''
  sopForm.difficulty = sop.metadata?.difficulty || 'medium'
  sopForm.tags = (sop.metadata?.tags || []).join(', ')
  sopForm.steps = JSON.parse(JSON.stringify(sop.steps)).map(step => ({
    ...step,
    constraints: {
      ...step.constraints,
      forbiddenText: (step.constraints?.forbidden || []).join(', ')
    }
  }))
  showCreateDialog.value = true
}

const viewSOPDetail = (sop) => {
  selectedSOP.value = sop
  showDetailDialog.value = true
}

const useSOP = (sop) => {
  emit('use-sop', sop)
  ElMessage.success(`已选择SOP: ${sop.name}`)
}

const deleteSOP = async (sop) => {
  try {
    await ElMessageBox.confirm(
      `确定要删除SOP "${sop.name}" 吗？`,
      '确认删除',
      { type: 'warning' }
    )

    const index = sopList.value.findIndex(s => s.id === sop.id)
    if (index >= 0) {
      sopList.value.splice(index, 1)
      saveSOPList()
      ElMessage.success('SOP已删除')
    }
  } catch {
    // 用户取消
  }
}

const exportSOP = (sop) => {
  const json = JSON.stringify(sop, null, 2)
  const blob = new Blob([json], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `${sop.name}.json`
  a.click()
  URL.revokeObjectURL(url)
  ElMessage.success('SOP已导出')
}

const importSOP = () => {
  try {
    const sop = JSON.parse(importJSON.value)
    if (!sop.name || !sop.steps) {
      throw new Error('无效的SOP格式')
    }

    sop.id = `sop_${Date.now()}`
    sop.createdAt = new Date().toISOString()
    sop.updatedAt = new Date().toISOString()

    sopList.value.push(sop)
    saveSOPList()

    showImportDialog.value = false
    importJSON.value = ''
    ElMessage.success('SOP导入成功')
  } catch (e) {
    ElMessage.error('SOP导入失败: ' + e.message)
  }
}

const handleFileUpload = (file) => {
  const reader = new FileReader()
  reader.onload = (e) => {
    try {
      const sop = JSON.parse(e.target.result)
      if (!sop.name || !sop.steps) {
        throw new Error('无效的SOP格式：缺少 name 或 steps 字段')
      }
      sop.id = `sop_${Date.now()}`
      sop.createdAt = new Date().toISOString()
      sop.updatedAt = new Date().toISOString()
      sopList.value.push(sop)
      saveSOPList()
      showImportDialog.value = false
      ElMessage.success(`SOP "${sop.name}" 从文件导入成功`)
    } catch (err) {
      ElMessage.error('文件解析失败: ' + err.message)
    }
  }
  reader.onerror = () => {
    ElMessage.error('文件读取失败')
  }
  reader.readAsText(file.raw)
}

const loadExampleSOP = () => {
  const examples = [
    SOPExampleFactory.createChemistryExperimentSOP(),
    SOPExampleFactory.createElectricalExperimentSOP()
  ]

  examples.forEach(example => {
    if (!sopList.value.find(s => s.id === example.id)) {
      sopList.value.push(example)
    }
  })

  saveSOPList()
  ElMessage.success('已加载示例SOP')
}

const resetForm = () => {
  editingSOP.value = null
  sopForm.name = ''
  sopForm.description = ''
  sopForm.author = ''
  sopForm.category = ''
  sopForm.difficulty = 'medium'
  sopForm.tags = ''
  sopForm.steps = []
}

const getDifficultyType = (difficulty) => {
  const map = { easy: 'success', medium: 'warning', hard: 'danger' }
  return map[difficulty] || 'info'
}

const getDifficultyLabel = (difficulty) => {
  const map = { easy: '简单', medium: '中等', hard: '困难' }
  return map[difficulty] || '未知'
}
</script>

<style scoped>
    .sop-management {
      --sop-surface: var(--oem-panel-bg-2, #0E1522);
      --sop-border: var(--oem-border, #1B2432);
      --sop-text: var(--oem-text, #D6DFE9);
      --sop-muted: #9baec2;
      --el-color-primary: var(--oem-primary, #3B82F6);
      --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1);
      --el-color-primary-light-5: #9aabc0;
      --el-color-primary-light-7: #bdc8d6;
      --el-color-primary-light-9: #e8edf2;
      --el-color-primary-dark-2: #31465f;
      box-sizing: border-box;
      width: 100%;
      min-height: 100%;
      padding: 12px;
      color: var(--sop-text);
    }

    .toolbar {
      display: flex;
      justify-content: space-between;
      align-items: center;
      flex-wrap: wrap;
      gap: 12px;
      margin-bottom: 16px;
      padding: 12px 14px;
      background: var(--sop-surface);
      border: 1px solid var(--sop-border);
      border-radius: 6px;
      color: var(--sop-text);
    }

    .toolbar h2 {
      margin: 0;
      font-size: 16px;
      font-weight: 600;
    }

    .toolbar-actions {
      display: flex;
      flex-wrap: wrap;
      gap: 8px;
    }

    .sop-list {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(min(100%, 360px), 1fr));
      align-content: start;
      gap: 12px;
    }

    .sop-card {
      min-width: 0;
      padding: 16px;
      background: var(--sop-surface);
      border: 1px solid var(--sop-border);
      border-radius: 6px;
      transition: border-color 0.2s, background-color 0.2s;
    }

    .sop-card:hover {
      background: #132a43;
      border-color: var(--oem-text-dim, #7D8DA1);
    }

    .sop-header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 12px;
      margin-bottom: 10px;
    }

    .sop-header h3 {
      margin: 0;
      font-size: 15px;
      color: var(--sop-text);
    }

    .sop-meta {
      display: flex;
      flex-wrap: wrap;
      gap: 12px;
      margin-bottom: 10px;
      font-size: 12px;
      color: var(--sop-muted);
    }

    .sop-description {
      margin-bottom: 15px;
      color: var(--sop-muted);
      line-height: 1.6;
    }

    .sop-actions {
      display: flex;
      flex-wrap: wrap;
      gap: 8px;
    }

    .empty-state {
      grid-column: 1 / -1;
      padding: 48px 20px;
      color: var(--sop-muted);
      font-size: 14px;
      text-align: center;
    }

    .steps-editor {
      max-height: 600px;
      overflow-y: auto;
      padding-right: 4px;
    }

    .step-editor {
      margin-bottom: 12px;
      padding: 16px;
      background: var(--oem-app-bg, #05070C);
      border: 1px solid var(--sop-border);
      border-radius: 6px;
    }

    .step-header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      margin-bottom: 15px;
    }

    .step-header h4,
    .sop-detail h2 {
      margin-top: 0;
      color: var(--sop-text);
    }

    .events-editor,
    .constraints-editor,
    .scoring-editor {
      margin-top: 15px;
      padding: 15px;
      background: var(--sop-surface);
      border: 1px solid var(--sop-border);
      border-radius: 6px;
    }

    .events-editor h5,
    .constraints-editor h5,
    .scoring-editor h5,
    .step-events h5,
    .step-constraints h5,
    .step-scoring h5 {
      margin: 0 0 10px;
      color: var(--sop-muted);
      font-size: 13px;
    }

    .event-row {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 10px;
      margin-bottom: 10px;
    }

    .expert-notes {
      margin: 10px 0;
      padding: 10px;
      background: #2b281f;
      border-left: 3px solid #d7a64b;
      border-radius: 4px;
    }

    .step-events,
    .step-constraints,
    .step-scoring {
      margin-top: 10px;
    }

    .veto-tag {
      margin-left: 10px;
      color: #f56c6c;
      font-weight: bold;
    }

    .stat-card {
      padding: 20px;
      text-align: center;
    }

    .stat-value {
      margin-bottom: 10px;
      color: var(--oem-primary, #3B82F6);
      font-size: 36px;
      font-weight: bold;
    }

    .stat-label,
    .import-section p {
      color: var(--sop-muted);
    }

    .stat-label {
      font-size: 14px;
    }

    .import-section p {
      margin-bottom: 10px;
    }

    @media (max-width: 720px) {
      .sop-management {
        padding: 8px;
      }

      .toolbar {
        align-items: stretch;
        flex-direction: column;
      }

      .toolbar-actions {
        display: grid;
        grid-template-columns: repeat(2, minmax(0, 1fr));
      }

      .sop-list {
        grid-template-columns: 1fr;
      }
    }
    </style>
