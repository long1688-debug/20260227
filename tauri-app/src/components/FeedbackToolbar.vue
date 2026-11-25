<template>
  <div
    v-if="visible"
    class="feedback-toolbar"
  >
    <div class="toolbar-header">
      <span class="toolbar-title">标注反馈</span>
      <span class="sample-count">{{ stats.total }} 样本</span>
    </div>

    <div class="toolbar-actions">
      <button
        class="fb-btn confirm"
        :disabled="!hasDetections"
        title="确认当前检测结果正确"
        @click="onConfirm"
      >
        ✓ 确认
      </button>

      <button
        class="fb-btn false-positive"
        :disabled="!hasDetections"
        title="标记选中框为误报"
        @click="onFalsePositive"
      >
        ✗ 误报
      </button>

      <button
        class="fb-btn missed"
        title="框选漏检目标"
        @click="onStartMissedSelect"
      >
        ⊕ 漏检
      </button>

      <button
        class="fb-btn relabel"
        :disabled="selectedIndex < 0"
        title="修正选中框类别"
        @click="onStartRelabel"
      >
        🏷️ 改类
      </button>
    </div>

    <div
      v-if="selectMode"
      class="toolbar-info"
    >
      <span>{{ selectPrompt }}</span>
      <button
        class="fb-btn cancel"
        @click="onCancelSelect"
      >
        取消
      </button>
    </div>

    <div
      v-if="relabeling"
      class="relabel-panel"
    >
      <select
        v-model="newLabel"
        class="relabel-select"
      >
        <option
          v-for="cat in categories"
          :key="cat"
          :value="cat"
        >
          {{ cat }}
        </option>
      </select>
      <button
        class="fb-btn confirm"
        @click="onConfirmRelabel"
      >
        确定
      </button>
      <button
        class="fb-btn cancel"
        @click="relabeling = false"
      >
        取消
      </button>
    </div>

    <div class="toolbar-stats">
      <span class="stat-item">✓ {{ stats.confirm }}</span>
      <span class="stat-item">✗ {{ stats.falsePositive }}</span>
      <span class="stat-item">⊕ {{ stats.missed }}</span>
      <span class="stat-item">📝 {{ stats.modify + stats.relabel }}</span>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch } from 'vue'
import { useFeedbackStore } from '@/stores/feedbackStore'

const props = defineProps({
  visible: { type: Boolean, default: false },
  detections: { type: Array, default: () => [] },
  imageData: { type: Object, default: null },
  mode: { type: String, default: 'detection' },
  modelVersion: { type: String, default: 'unknown' },
  selectedIndex: { type: Number, default: -1 },
})

const emit = defineEmits(['start-select', 'confirm-relabel'])

const feedbackStore = useFeedbackStore()

const selectMode = computed(() => feedbackStore.selectMode)
const stats = computed(() => feedbackStore.stats)
const hasDetections = computed(() => props.detections && props.detections.length > 0)

const relabeling = ref(false)
const newLabel = ref('')

const COMMON_CATEGORIES = [
  'person', 'car', 'truck', 'bus', 'bicycle', 'motorcycle',
  'chair', 'cup', 'bottle', 'book', 'laptop', 'cell phone',
  'knife', 'scissors', 'bowl', 'fork', 'spoon',
]
const categories = COMMON_CATEGORIES

const selectPrompt = computed(() => {
  if (selectMode.value === 'missed') {return '在画面中框选漏检目标'}
  if (selectMode.value === 'relabel') {return '选择新的类别标签'}
  return ''
})

function onConfirm() {
  if (!props.imageData || !hasDetections.value) {return}
  feedbackStore.confirmDetection(props.imageData, props.detections, props.mode, props.modelVersion)
}

function onFalsePositive() {
  if (!props.imageData || !hasDetections.value) {return}
  const idx = props.selectedIndex >= 0 ? props.selectedIndex : 0
  feedbackStore.markFalsePositive(props.imageData, props.detections, idx, props.mode, props.modelVersion)
}

function onStartMissedSelect() {
  feedbackStore.setSelectMode('missed')
  emit('start-select', 'missed')
}

function onStartRelabel() {
  if (props.selectedIndex < 0) {return}
  relabeling.value = true
  newLabel.value = props.detections[props.selectedIndex]?.class || 'person'
}

function onConfirmRelabel() {
  if (props.selectedIndex < 0 || !newLabel.value) {return}
  feedbackStore.relabelDetection(
    props.imageData,
    props.detections,
    props.selectedIndex,
    newLabel.value,
    props.mode,
    props.modelVersion
  )
  relabeling.value = false
}

function onCancelSelect() {
  feedbackStore.clearSelectMode()
}

watch(() => props.visible, (v) => {
  if (v) {feedbackStore.loadFromLocalStorage()}
})
</script>

<style scoped>
.feedback-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  background: rgba(15, 23, 42, 0.92);
  border: 1px solid rgba(99, 102, 241, 0.3);
  border-radius: 6px;
  font-size: 12px;
  color: #e2e8f0;
}

.toolbar-header {
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 600;
}

.toolbar-title { color: #818cf8; }
.sample-count { color: #94a3b8; font-weight: 400; }

.toolbar-actions {
  display: flex;
  gap: 4px;
}

.fb-btn {
  padding: 3px 8px;
  border: 1px solid transparent;
  border-radius: 4px;
  font-size: 11px;
  cursor: pointer;
  background: rgba(51, 65, 85, 0.8);
  color: #e2e8f0;
  transition: all 0.15s;
}

.fb-btn:hover:not(:disabled) {
  background: rgba(99, 102, 241, 0.3);
}

.fb-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.fb-btn.confirm { border-color: rgba(34, 197, 94, 0.4); }
.fb-btn.confirm:hover:not(:disabled) { background: rgba(34, 197, 94, 0.2); }
.fb-btn.false-positive { border-color: rgba(239, 68, 68, 0.4); }
.fb-btn.false-positive:hover:not(:disabled) { background: rgba(239, 68, 68, 0.2); }
.fb-btn.missed { border-color: rgba(59, 130, 246, 0.4); }
.fb-btn.missed:hover:not(:disabled) { background: rgba(59, 130, 246, 0.2); }
.fb-btn.relabel { border-color: rgba(168, 85, 247, 0.4); }
.fb-btn.relabel:hover:not(:disabled) { background: rgba(168, 85, 247, 0.2); }
.fb-btn.cancel { border-color: rgba(100, 116, 139, 0.4); }

.toolbar-info {
  display: flex;
  align-items: center;
  gap: 6px;
  color: #fbbf24;
  font-size: 11px;
}

.relabel-panel {
  display: flex;
  align-items: center;
  gap: 4px;
}

.relabel-select {
  padding: 2px 4px;
  font-size: 11px;
  background: rgba(30, 41, 59, 0.9);
  color: #e2e8f0;
  border: 1px solid rgba(99, 102, 241, 0.3);
  border-radius: 3px;
}

.toolbar-stats {
  display: flex;
  gap: 8px;
  margin-left: auto;
  font-size: 10px;
  color: #94a3b8;
}

.stat-item { white-space: nowrap; }
</style>
