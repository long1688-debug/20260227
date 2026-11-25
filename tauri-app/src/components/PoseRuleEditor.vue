<template>
  <div class="pose-rule-editor">
    <div class="rule-editor-header">
      <h3>姿态规则配置</h3>
      <p class="hint">
        新增场景只需：取名字 → 选关节 → 拖滑块，无需改代码或重训模型
      </p>
    </div>

    <div class="rule-list">
      <div
        v-for="(rule, ri) in localRules"
        :key="rule.id"
        class="rule-card"
        :class="{ matched: results[ri]?.matched, disabled: !rule.enabled }"
      >
        <div class="rule-card-header">
          <input
            v-model="rule.name"
            class="rule-name-input"
            placeholder="场景名称"
            @change="emitChange"
          >
          <label class="toggle">
            <input
              v-model="rule.enabled"
              type="checkbox"
              @change="emitChange"
            >
            <span>{{ rule.enabled ? '启用' : '禁用' }}</span>
          </label>
          <button
            class="btn-delete"
            @click="removeRule(ri)"
          >
            删除
          </button>
        </div>

        <input
          v-model="rule.description"
          class="rule-desc-input"
          placeholder="描述（可选）"
          @change="emitChange"
        >

        <div class="logic-toggle">
          <span>逻辑：</span>
          <label><input
            v-model="rule.logic"
            type="radio"
            value="all"
            @change="emitChange"
          > 全部满足 (AND)</label>
          <label><input
            v-model="rule.logic"
            type="radio"
            value="any"
            @change="emitChange"
          > 任一满足 (OR)</label>
        </div>

        <div
          v-for="(subRule, si) in rule.rules"
          :key="si"
          class="sub-rule"
        >
          <div class="sub-rule-header">
            <span class="sub-rule-index">#{{ si + 1 }}</span>
            <select
              v-model="subRule.type"
              @change="emitChange"
            >
              <option value="angle">
                角度判定（三点夹角）
              </option>
              <option value="distance">
                距离判定（两点距离）
              </option>
              <option value="visibility">
                可见度判定（置信度）
              </option>
            </select>
            <button
              class="btn-mini"
              @click="removeSubRule(ri, si)"
            >
              删除
            </button>
          </div>

          <!-- 关键点选择器 -->
          <div class="keypoint-selectors">
            <span class="label">关键点：</span>
            <div
              v-for="(kpIdx, ki) in subRule.points"
              :key="ki"
              class="keypoint-selector"
            >
              <select
                v-model="subRule.points[ki]"
                @change="emitChange"
              >
                <option
                  v-for="kp in cocoKeypoints"
                  :key="kp.index"
                  :value="kp.index"
                >
                  {{ kp.label }}
                </option>
              </select>
              <button
                v-if="subRule.points.length > getMinPoints(subRule.type)"
                class="btn-mini"
                @click="removePoint(ri, si, ki)"
              >
                ×
              </button>
            </div>
            <button
              v-if="subRule.points.length < getMaxPoints(subRule.type)"
              class="btn-add-point"
              @click="addPoint(ri, si)"
            >
              + 添加点
            </button>
          </div>

          <!-- 操作符和阈值 -->
          <div class="threshold-row">
            <select
              v-model="subRule.operator"
              @change="emitChange"
            >
              <option
                v-for="(label, op) in operators"
                :key="op"
                :value="op"
              >
                {{ label }}
              </option>
            </select>

            <div class="slider-group">
              <input
                v-model.number="subRule.threshold"
                type="range"
                :min="getThresholdMin(subRule.type)"
                :max="getThresholdMax(subRule.type)"
                :step="getThresholdStep(subRule.type)"
                @input="emitChange"
              >
              <span class="threshold-value">{{ subRule.threshold }}</span>
              <span class="threshold-unit">{{ getThresholdUnit(subRule.type) }}</span>
            </div>
          </div>

          <!-- 归一化参考（仅 distance 类型） -->
          <div
            v-if="subRule.type === 'distance'"
            class="normalize-row"
          >
            <span class="label">归一化：</span>
            <select
              v-model="subRule.normalizeBy"
              @change="emitChange"
            >
              <option value="none">
                不归一化
              </option>
              <option value="shoulder">
                按肩宽归一化
              </option>
              <option value="torso">
                按躯干长度归一化
              </option>
            </select>
          </div>

          <!-- 标签 -->
          <input
            v-model="subRule.label"
            class="label-input"
            placeholder="判定标签（如：举手）"
            @change="emitChange"
          >

          <!-- 实时评估结果 -->
          <div
            v-if="results[ri]?.details?.[si]"
            class="sub-rule-result"
          >
            <span :class="{ pass: results[ri].details[si].matched, fail: !results[ri].details[si].matched }">
              {{ results[ri].details[si].matched ? '✓' : '✗' }}
            </span>
            <span class="reason">{{ results[ri].details[si].reason }}</span>
            <span class="value">值: {{ results[ri].details[si].value.toFixed(2) }}</span>
          </div>
        </div>

        <button
          class="btn-add-sub"
          @click="addSubRule(ri)"
        >
          + 添加子规则
        </button>

        <!-- 整体结果 -->
        <div
          v-if="results[ri]"
          class="rule-result"
          :class="{ matched: results[ri].matched }"
        >
          <span class="result-icon">{{ results[ri].matched ? '✓ 匹配' : '✗ 未匹配' }}</span>
          <span class="result-score">得分: {{ results[ri].score.toFixed(0) }}%</span>
        </div>
      </div>
    </div>

    <div class="rule-editor-footer">
      <button
        class="btn-add"
        @click="addRule"
      >
        + 新建规则
      </button>
      <button
        class="btn-preset"
        @click="resetToPresets"
      >
        重置为预设模板
      </button>
      <button
        class="btn-export"
        @click="exportRules"
      >
        导出 JSON
      </button>
      <button
        class="btn-import"
        @click="triggerImport"
      >
        导入 JSON
      </button>
      <input
        ref="importFile"
        type="file"
        accept=".json"
        style="display:none"
        @change="handleImport"
      >
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted } from 'vue'
import {
  COCO_KEYPOINTS,
  OPERATORS,
  getPresetRules,
  createNewRule,
  evaluateAllRules,
  exportRules as exportRulesJson,
  importRules as importRulesJson,
} from '@/services/pose-rules'

const props = defineProps({
  keypoints: { type: Array, default: () => [] },
})

const emit = defineEmits(['update:rules'])

const localRules = ref([])
const importFile = ref(null)

const cocoKeypoints = COCO_KEYPOINTS
const operators = OPERATORS

const results = computed(() => {
  if (!props.keypoints || props.keypoints.length < 17) {return []}
  return evaluateAllRules(localRules.value, props.keypoints)
})

onMounted(() => {
  const stored = localStorage.getItem('pose_rule_configs')
  if (stored) {
    localRules.value = JSON.parse(stored)
  } else {
    localRules.value = getPresetRules()
    saveLocal()
  }
  emit('update:rules', localRules.value)
})

function saveLocal() {
  localStorage.setItem('pose_rule_configs', JSON.stringify(localRules.value))
}

function emitChange() {
  saveLocal()
  emit('update:rules', localRules.value)
}

function addRule() {
  const name = `规则 ${localRules.value.length + 1}`
  const newRule = createNewRule(name)
  localRules.value.push(newRule)
  saveLocal()
  emit('update:rules', localRules.value)
}

function removeRule(index) {
  localRules.value.splice(index, 1)
  saveLocal()
  emit('update:rules', localRules.value)
}

function addSubRule(ri) {
  localRules.value[ri].rules.push({
    type: 'angle',
    points: [0, 1, 2],
    operator: '>',
    threshold: 90,
    normalizeBy: 'none',
    label: '',
  })
  saveLocal()
  emit('update:rules', localRules.value)
}

function removeSubRule(ri, si) {
  localRules.value[ri].rules.splice(si, 1)
  saveLocal()
  emit('update:rules', localRules.value)
}

function addPoint(ri, si) {
  localRules.value[ri].rules[si].points.push(0)
  saveLocal()
}

function removePoint(ri, si, ki) {
  localRules.value[ri].rules[si].points.splice(ki, 1)
  saveLocal()
}

function getMinPoints(type) {
  if (type === 'angle') {return 3}
  if (type === 'distance') {return 2}
  return 1
}

function getMaxPoints(type) {
  if (type === 'angle') {return 3}
  if (type === 'distance') {return 2}
  return 1
}

function getThresholdMin(type) {
  if (type === 'angle') {return 0}
  if (type === 'distance') {return 0}
  return 0
}

function getThresholdMax(type) {
  if (type === 'angle') {return 180}
  if (type === 'distance') {return 5}
  return 1
}

function getThresholdStep(type) {
  if (type === 'angle') {return 1}
  if (type === 'distance') {return 0.05}
  return 0.05
}

function getThresholdUnit(type) {
  if (type === 'angle') {return '度'}
  if (type === 'distance') {return ''}
  return ''
}

function resetToPresets() {
  if (confirm('确定要重置为预设模板？当前配置将被覆盖。')) {
    localRules.value = getPresetRules()
    saveLocal()
    emit('update:rules', localRules.value)
  }
}

function exportRules() {
  const json = exportRulesJson(localRules.value)
  const blob = new Blob([json], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `pose-rules-${Date.now()}.json`
  a.click()
  URL.revokeObjectURL(url)
}

function triggerImport() {
  importFile.value?.click()
}

function handleImport(e) {
  const file = e.target.files[0]
  if (!file) {return}
  const reader = new FileReader()
  reader.onload = (ev) => {
    try {
      localRules.value = importRulesJson(ev.target.result)
      saveLocal()
      emit('update:rules', localRules.value)
      alert('导入成功')
    } catch (err) {
      alert('导入失败: ' + err.message)
    }
  }
  reader.readAsText(file)
}
</script>

<style scoped>
.pose-rule-editor {
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
  font-size: 13px;
  color: var(--oem-text, #D6DFE9);
}

.rule-editor-header h3 {
  margin: 0 0 6px 0;
  font-size: 16px;
  color: #FFFFFF;
}

.rule-editor-header .hint {
  margin: 0 0 14px 0;
  color: #94A3B8;
  font-size: 12px;
}

.rule-card {
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 12px;
  padding: 16px;
  margin-bottom: 14px;
  background: rgba(255, 255, 255, 0.03);
  transition: border-color 0.2s, background 0.2s, transform 0.2s;
}

.rule-card:hover {
  transform: translateY(-1px);
}

.rule-card.matched {
  border-color: rgba(34, 197, 94, 0.5);
  background: rgba(34, 197, 94, 0.08);
}

.rule-card.disabled {
  opacity: 0.7;
}

.rule-card-header {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;
}

.rule-name-input,
.rule-desc-input,
.label-input,
.sub-rule-header select,
.keypoint-selector select,
.threshold-row select,
.normalize-row select {
  width: 100%;
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 8px;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
}

.rule-name-input,
.rule-desc-input,
.label-input {
  padding: 10px 12px;
}

.rule-name-input {
  flex: 1;
  font-weight: 600;
  font-size: 14px;
}

.rule-name-input::placeholder,
.rule-desc-input::placeholder,
.label-input::placeholder {
  color: #64748b;
}

.rule-desc-input {
  margin-bottom: 10px;
  font-size: 13px;
}

.logic-toggle {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  margin-bottom: 12px;
  font-size: 13px;
  color: #CBD5E1;
}

.logic-toggle label {
  display: flex;
  align-items: center;
  gap: 6px;
}

.sub-rule {
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 12px;
  padding: 14px;
  margin-bottom: 10px;
  background: rgba(255, 255, 255, 0.04);
}

.sub-rule-header {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
}

.sub-rule-index {
  font-weight: 700;
  color: #A5B4FC;
  min-width: 28px;
}

.sub-rule-header select {
  flex: 1;
  padding: 10px;
  border-radius: 8px;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
}

.keypoint-selectors {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}

.keypoint-selectors .label,
.normalize-row .label {
  color: #94a3b8;
  font-size: 12px;
  min-width: 56px;
}

.keypoint-selector {
  display: flex;
  align-items: center;
  gap: 6px;
}

.keypoint-selector select {
  min-width: 120px;
  padding: 10px;
  border-radius: 8px;
  font-size: 12px;
}

.threshold-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
}

.threshold-row select {
  width: 160px;
  padding: 10px;
  border-radius: 8px;
  font-size: 13px;
}

.slider-group {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 10px;
}

.slider-group input[type="range"] {
  flex: 1;
  accent-color: #06B6D4;
}

.threshold-value {
  font-weight: 700;
  min-width: 40px;
  text-align: right;
  color: var(--oem-text, #D6DFE9);
}

.threshold-unit {
  color: #94A3B8;
  font-size: 12px;
}

.normalize-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}

.normalize-row select {
  width: 180px;
  padding: 10px;
  font-size: 13px;
}

.label-input {
  margin-top: 4px;
}

.sub-rule-result {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
  font-size: 12px;
  color: #CBD5E1;
  background: rgba(255, 255, 255, 0.04);
  padding: 10px;
  border-radius: 8px;
  border: 1px solid rgba(255, 255, 255, 0.08);
}

.sub-rule-result .pass {
  color: #22C55E;
  font-weight: 700;
}

.sub-rule-result .fail {
  color: #F97316;
  font-weight: 700;
}

.rule-result {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  margin-top: 12px;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid rgba(255, 255, 255, 0.08);
  font-size: 13px;
}

.rule-result.matched {
  background: rgba(34, 197, 94, 0.12);
  color: #D9F99D;
  font-weight: 700;
}

.result-icon {
  font-weight: 700;
}

.result-score {
  color: #94a3b8;
}

.toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  white-space: nowrap;
  color: #CBD5E1;
}

.toggle input {
  accent-color: #06B6D4;
}

button {
  cursor: pointer;
  border: 1px solid rgba(255, 255, 255, 0.12);
  border-radius: 8px;
  padding: 8px 14px;
  background: rgba(255, 255, 255, 0.04);
  color: var(--oem-text, #D6DFE9);
  font-size: 12px;
  transition: all 0.15s ease;
}

button:hover {
  background: rgba(255, 255, 255, 0.08);
}

.btn-delete {
  color: #F87171;
  border-color: rgba(248, 113, 113, 0.25);
}

.btn-delete:hover {
  background: rgba(248, 113, 113, 0.15);
}

.btn-mini {
  padding: 4px 8px;
  font-size: 12px;
}

.btn-add-point {
  padding: 6px 12px;
  font-size: 12px;
  color: #38BDF8;
  border-color: rgba(56, 189, 248, 0.25);
  background: rgba(56, 189, 248, 0.08);
}

.btn-add-sub {
  width: 100%;
  padding: 10px 12px;
  color: #CBD5E1;
  border-style: dashed;
  border-color: rgba(255, 255, 255, 0.18);
  background: rgba(255, 255, 255, 0.03);
  margin-top: 8px;
}

.rule-editor-footer {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
  margin-top: 16px;
}

.btn-add {
  color: #22C55E;
  border-color: rgba(34, 197, 94, 0.25);
  font-weight: 700;
}

.btn-preset {
  color: #F59E0B;
  border-color: rgba(245, 158, 11, 0.25);
}

.btn-export {
  color: #38BDF8;
  border-color: rgba(56, 189, 248, 0.25);
}

.btn-import {
  color: #A855F7;
  border-color: rgba(168, 85, 247, 0.25);
}
</style>
