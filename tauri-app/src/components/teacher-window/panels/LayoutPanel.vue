<template>
  <div
    class="layout-panel"
    @contextmenu.prevent="handleContextMenu"
  >
    <!-- 场景列表 -->
    <div class="scene-list-section">
      <div class="scene-list-header">
        <span class="header-label">名称</span>
        <span class="header-label">类型</span>
      </div>

      <div class="scene-list">
        <div
          v-for="scene in scenes"
          :key="scene.id"
          class="scene-row"
          :class="{ active: currentSceneId === scene.id }"
          @click="handleSelectScene(scene.id)"
          @dblclick="startRename(scene)"
          @contextmenu.prevent.stop="showContextMenu($event, scene)"
        >
          <!-- 正常显示模式 -->
          <template v-if="renamingId !== scene.id">
            <span class="scene-name">{{ scene.name }}</span>
          </template>
          <!-- 重命名编辑模式 -->
          <template v-else>
            <input
              ref="renameInputRef"
              v-model="renameValue"
              class="rename-input"
              @blur="confirmRename"
              @keydown.enter="confirmRename"
              @keydown.escape="cancelRename"
              @click.stop
            >
          </template>
          <span class="scene-type">{{ getTemplateName(scene.templateId) }}</span>
        </div>
      </div>
    </div>

    <!-- 底部操作栏 -->
    <div class="scene-actions">
      <span class="scene-hint">添加/删除场景布局</span>
      <div class="scene-buttons">
        <button
          class="scene-btn remove-btn"
          :disabled="scenes.length <= 1"
          title="删除当前场景"
          @click="handleRemoveScene"
        >
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
          >
            <line
              x1="5"
              y1="12"
              x2="19"
              y2="12"
            />
          </svg>
        </button>
        <button
          class="scene-btn add-btn"
          title="添加新场景"
          @click="showAddDialog = true"
        >
          <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
          >
            <line
              x1="12"
              y1="5"
              x2="12"
              y2="19"
            />
            <line
              x1="5"
              y1="12"
              x2="19"
              y2="12"
            />
          </svg>
        </button>
      </div>
    </div>

    <!-- 添加场景弹窗 -->
    <el-dialog
      v-model="showAddDialog"
      title="添加场景布局"
      width="360px"
      :close-on-click-modal="true"
      class="scene-add-dialog"
    >
      <div class="add-scene-form">
        <div class="form-row">
          <label>场景名称</label>
          <el-input
            v-model="newSceneName"
            placeholder="输入场景名称（如：教室A双画面）"
            size="default"
          />
        </div>
        <div class="form-row">
          <label>布局类型</label>
          <div class="template-grid">
            <div
              v-for="template in templateList"
              :key="template.id"
              class="template-item"
              :class="{ active: selectedTemplateId === template.id }"
              @click="selectedTemplateId = template.id"
            >
              <div
                class="template-preview"
                :data-count="template.count"
              >
                <template v-if="template.type === 'grid'">
                  <div
                    v-for="i in Math.min(template.count, 9)"
                    :key="i"
                    class="template-cell"
                  />
                </template>
                <template v-else-if="template.type === 'special'">
                  <div class="special-preview-main" />
                  <div class="special-preview-sub" />
                </template>
                <template v-else-if="template.type === 'free'">
                  <div class="free-preview-shape s1" />
                  <div class="free-preview-shape s2" />
                  <div class="free-preview-shape s3" />
                </template>
              </div>
              <span class="template-name">{{ template.name }}</span>
            </div>
          </div>
        </div>
      </div>
      <template #footer>
        <div class="dialog-footer">
          <el-button @click="showAddDialog = false">
            取消
          </el-button>
          <el-button
            type="primary"
            @click="handleAddScene"
          >
            确定
          </el-button>
        </div>
      </template>
    </el-dialog>

    <!-- 右键菜单 -->
    <div
      v-if="contextMenu.visible"
      class="context-menu"
      :style="{ left: contextMenu.x + 'px', top: contextMenu.y + 'px' }"
      @click.stop
    >
      <div
        class="context-menu-item"
        @click="handleContextRename"
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          class="ctx-icon"
        >
          <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
          <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
        </svg>
        重命名
      </div>
      <div
        class="context-menu-item"
        @click="handleContextDuplicate"
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          class="ctx-icon"
        >
          <rect
            x="9"
            y="9"
            width="13"
            height="13"
            rx="2"
            ry="2"
          />
          <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
        </svg>
        复制场景
      </div>
      <div class="context-menu-divider" />
      <div
        class="context-menu-item danger"
        :class="{ disabled: scenes.length <= 1 }"
        @click="handleContextDelete"
      >
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          class="ctx-icon"
        >
          <polyline points="3 6 5 6 21 6" />
          <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
        </svg>
        删除场景
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, nextTick, onMounted, onUnmounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  LAYOUT_INDICES,
  LAYOUT_REGISTRY,
  getLayoutIndexList
} from '@/composables/useLayoutConfig'
import { useLayoutStates } from '@/composables/useLayoutStates'

const {
  scenes,
  currentSceneId,
  addScene,
  removeScene,
  renameScene,
  duplicateScene
} = useLayoutStates()

const emit = defineEmits([
  'scene-change',
  'add-scene',
  'remove-scene',
  'rename-scene',
  'duplicate-scene'
])

const TEMPLATE_NAMES = {
  1: '单画面',
  2: '双画面',
  3: '三画面',
  4: '四画面',
  5: '六画面',
  7: '九画面',
  10: '16画面',
  11: '25画面',
  12: '36画面',
  13: '49画面',
  14: '特殊布局',
  15: '特殊布局',
  16: '特殊布局',
  17: '特殊布局',
  18: '自由布局'
}

const getTemplateName = (templateId) => {
  return TEMPLATE_NAMES[templateId] || '未知布局'
}

// ===== 添加场景 =====
const showAddDialog = ref(false)
const newSceneName = ref('')
const selectedTemplateId = ref(2)

const templateList = computed(() => {
  return getLayoutIndexList().map(idx => {
    const layout = LAYOUT_REGISTRY[idx]
    return {
      id: idx,
      name: TEMPLATE_NAMES[idx] || layout.name,
      count: layout.cells.length,
      type: layout.type
    }
  })
})

// ===== 场景选择（仅emit事件，由TeacherWindow处理实际切换） =====
const handleSelectScene = (sceneId) => {
  if (currentSceneId.value === sceneId) {return}
  emit('scene-change', sceneId)
}

// ===== 添加场景（仅emit事件，由TeacherWindow处理实际创建+切换） =====
const handleAddScene = () => {
  const name = newSceneName.value.trim()
  if (!name) {
    ElMessage.warning('请输入场景名称')
    return
  }
  emit('add-scene', { templateId: selectedTemplateId.value, name })
  showAddDialog.value = false
  newSceneName.value = ''
  selectedTemplateId.value = 2
}

// ===== 删除场景（仅emit事件，由TeacherWindow处理实际删除） =====
const handleRemoveScene = async () => {
  if (scenes.length <= 1) {
    ElMessage.warning('至少保留一个场景')
    return
  }
  const currentScene = scenes.find(s => s.id === currentSceneId.value)
  try {
    await ElMessageBox.confirm(
      `确定要删除场景"${currentScene?.name}"吗？该场景的信号源配置将丢失。`,
      '删除场景',
      {
        confirmButtonText: '删除',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )
    emit('remove-scene', currentSceneId.value)
  } catch {
    // 用户取消
  }
}

// ===== 重命名场景 =====
const renamingId = ref(null)
const renameValue = ref('')
const renameInputRef = ref(null)

const startRename = (scene) => {
  renamingId.value = scene.id
  renameValue.value = scene.name
  nextTick(() => {
    renameInputRef.value?.focus()
    renameInputRef.value?.select()
  })
}

const confirmRename = () => {
  if (!renamingId.value) {return}
  const newName = renameValue.value.trim()
  if (!newName) {
    ElMessage.warning('场景名称不能为空')
    return
  }
  const scene = scenes.find(s => s.id === renamingId.value)
  if (scene && scene.name !== newName) {
    renameScene(renamingId.value, newName)
    emit('rename-scene', { sceneId: renamingId.value, name: newName })
    ElMessage.success('已重命名')
  }
  renamingId.value = null
  renameValue.value = ''
}

const cancelRename = () => {
  renamingId.value = null
  renameValue.value = ''
}

// ===== 右键菜单 =====
const contextMenu = ref({
  visible: false,
  x: 0,
  y: 0,
  sceneId: null
})

const showContextMenu = (event, scene) => {
  contextMenu.value = {
    visible: true,
    x: event.clientX,
    y: event.clientY,
    sceneId: scene.id
  }
}

const handleContextMenu = () => {
  // 点击空白处关闭菜单
  contextMenu.value.visible = false
}

const handleContextRename = () => {
  const scene = scenes.find(s => s.id === contextMenu.value.sceneId)
  if (scene) {
    // 先切换到该场景
    if (currentSceneId.value !== scene.id) {
      emit('scene-change', scene.id)
    }
    startRename(scene)
  }
  contextMenu.value.visible = false
}

const handleContextDuplicate = () => {
  const sceneId = contextMenu.value.sceneId
  const scene = scenes.find(s => s.id === sceneId)
  if (scene) {
    emit('duplicate-scene', sceneId)
  }
  contextMenu.value.visible = false
}

const handleContextDelete = () => {
  if (scenes.length <= 1) {
    ElMessage.warning('至少保留一个场景')
    contextMenu.value.visible = false
    return
  }
  const sceneId = contextMenu.value.sceneId
  const scene = scenes.find(s => s.id === sceneId)
  ElMessageBox.confirm(
    `确定要删除场景"${scene?.name}"吗？该场景的信号源配置将丢失。`,
    '删除场景',
    {
      confirmButtonText: '删除',
      cancelButtonText: '取消',
      type: 'warning'
    }
  ).then(() => {
    emit('remove-scene', sceneId)
    contextMenu.value.visible = false
  }).catch(() => {
    contextMenu.value.visible = false
  })
}

// 关闭右键菜单
const closeContextMenu = () => {
  contextMenu.value.visible = false
}

onMounted(() => {
  window.addEventListener('click', closeContextMenu)
})

onUnmounted(() => {
  window.removeEventListener('click', closeContextMenu)
})
</script>

<style lang="scss" scoped>
// ===== 变量 =====
$bg-panel: #181A20;
$bg-row: #1E2128;
$bg-row-hover: #252830;
$bg-row-active: rgba(59, 130, 246, 0.12);
$border-active: #3B82F6;
$text-primary: #E2E8F0;
$text-secondary: #94A3B8;
$text-hint: #64748B;
$btn-bg: #0F1115;
$btn-hover: #1A1D23;
$divider: #2A2E35;

.layout-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: $bg-panel;
  border-radius: 0;
  overflow: hidden;
  position: relative;
}

// ===== 场景列表区域 =====
.scene-list-section {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 8px 12px;
}

// 表头
.scene-list-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 6px 12px 8px;
  margin-bottom: 4px;
  border-bottom: 1px solid $divider;

  .header-label {
    font-size: 12px;
    color: $text-secondary;
    font-weight: 400;
    letter-spacing: 0.5px;

    &:first-child {
      flex: 1;
      text-align: left;
    }

    &:last-child {
      width: 70px;
      text-align: right;
    }
  }
}

// 表格行
.scene-list {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.scene-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 9px 12px;
  background: $bg-row;
  border: 1.5px solid transparent;
  border-radius: 4px;
  cursor: pointer;
  transition: all 0.15s ease;

  &:hover {
    background: $bg-row-hover;
  }

  &.active {
    background: $bg-row-active;
    border-color: $border-active;
    box-shadow: 0 0 0 1px rgba(59, 130, 246, 0.3);

    .scene-name {
      color: $text-primary;
      font-weight: 500;
    }

    .scene-type {
      background: rgba(59, 130, 246, 0.2);
      color: #60A5FA;
    }
  }

  .scene-name {
    font-size: 13px;
    color: $text-primary;
    font-weight: 400;
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rename-input {
    flex: 1;
    background: $bg-panel;
    border: 1px solid $border-active;
    border-radius: 3px;
    color: $text-primary;
    font-size: 13px;
    padding: 2px 6px;
    outline: none;
    margin: -2px 0 -2px -6px;
    width: calc(100% - 80px);
  }

  .scene-type {
    font-size: 11px;
    color: $text-secondary;
    padding: 2px 8px;
    background: rgba(148, 163, 184, 0.08);
    border-radius: 3px;
    white-space: nowrap;
    flex-shrink: 0;
  }
}

// ===== 底部操作栏 =====
.scene-actions {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 14px;
  border-top: 1px solid $divider;
  background: $bg-panel;
  flex-shrink: 0;

  .scene-hint {
    font-size: 11px;
    color: $text-hint;
    font-weight: 400;
  }

  .scene-buttons {
    display: flex;
    gap: 10px;
  }

  .scene-btn {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: none;
    background: $btn-bg;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.2s ease;
    padding: 0;

    svg {
      width: 14px;
      height: 14px;
      color: $text-secondary;
    }

    &:hover:not(:disabled) {
      background: $btn-hover;
      transform: scale(1.08);

      svg {
        color: $text-primary;
      }
    }

    &:disabled {
      opacity: 0.25;
      cursor: not-allowed;
      transform: none;

      svg {
        color: $text-hint;
      }
    }
  }
}

// ===== 添加场景弹窗 =====
.add-scene-form {
  padding: 8px 0;

  .form-row {
    margin-bottom: 16px;

    label {
      display: block;
      font-size: 12px;
      color: $text-secondary;
      margin-bottom: 8px;
    }
  }
}

.template-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
}

.template-item {
  background: $bg-row;
  border: 2px solid transparent;
  border-radius: 6px;
  padding: 6px;
  cursor: pointer;
  transition: all 0.2s;
  text-align: center;

  &:hover {
    border-color: $border-active;
  }

  &.active {
    background: $bg-row-active;
    border-color: $border-active;
  }

  .template-name {
    font-size: 9px;
    color: $text-primary;
    display: block;
    margin-top: 4px;
  }
}

.template-preview {
  display: grid;
  gap: 1px;
  height: 28px;
  background: $bg-panel;
  border-radius: 3px;
  overflow: hidden;
  position: relative;

  &[data-count="1"] { grid-template-columns: 1fr; }
  &[data-count="2"] { grid-template-columns: 1fr 1fr; }
  &[data-count="3"] { grid-template-columns: repeat(3, 1fr); }
  &[data-count="4"] { grid-template-columns: 1fr 1fr; grid-template-rows: 1fr 1fr; }
  &[data-count="6"] { grid-template-columns: 1fr 1fr 1fr; grid-template-rows: 1fr 1fr; }
  &[data-count="9"] { grid-template-columns: repeat(3, 1fr); grid-template-rows: repeat(3, 1fr); }
  &[data-count="16"] { grid-template-columns: repeat(4, 1fr); grid-template-rows: repeat(4, 1fr); }
  &[data-count="25"] { grid-template-columns: repeat(5, 1fr); grid-template-rows: repeat(5, 1fr); }

  .template-cell {
    background: #2A2E35;
    border-radius: 0.5px;
  }
}

.special-preview-main {
  position: absolute;
  top: 0; right: 0; bottom: 0; left: 25%;
  background: #3B82F6;
  opacity: 0.6;
}

.special-preview-sub {
  position: absolute;
  top: 2px; left: 2px;
  width: 22%; height: 22%;
  background: #EF4444;
  opacity: 0.8;
  border-radius: 1px;
}

.free-preview-shape {
  position: absolute;
  background: #3B82F6;
  opacity: 0.5;
  border-radius: 1px;

  &.s1 { width: 30%; height: 40%; top: 10%; left: 10%; }
  &.s2 { width: 25%; height: 30%; top: 15%; right: 15%; }
  &.s3 { width: 40%; height: 25%; bottom: 10%; left: 25%; }
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

:deep(.scene-add-dialog) {
  .el-dialog__header {
    background: $bg-panel;
    border-bottom: 1px solid $divider;
    padding: 14px 20px;

    .el-dialog__title {
      color: $text-primary;
      font-size: 14px;
      font-weight: 500;
    }
  }

  .el-dialog__body {
    background: $bg-panel;
    color: $text-primary;
    padding: 16px 20px;
  }

  .el-dialog__footer {
    background: $bg-panel;
    border-top: 1px solid $divider;
    padding: 12px 20px;
  }

  .el-input__wrapper {
    background: $bg-row;
    box-shadow: 0 0 0 1px $divider inset;

    .el-input__inner {
      color: $text-primary;
    }

    &.is-focus {
      box-shadow: 0 0 0 1px $border-active inset;
    }
  }
}

// ===== 右键菜单 =====
.context-menu {
  position: fixed;
  z-index: 9999;
  min-width: 140px;
  background: #1E2128;
  border: 1px solid $divider;
  border-radius: 6px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  padding: 4px 0;
  user-select: none;

  .context-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    font-size: 12px;
    color: $text-primary;
    cursor: pointer;
    transition: background 0.15s;

    .ctx-icon {
      width: 14px;
      height: 14px;
      flex-shrink: 0;
      color: $text-secondary;
    }

    &:hover {
      background: rgba(59, 130, 246, 0.15);

      .ctx-icon {
        color: #60A5FA;
      }
    }

    &.danger {
      color: #EF4444;

      .ctx-icon {
        color: #EF4444;
      }

      &:hover {
        background: rgba(239, 68, 68, 0.12);
      }

      &.disabled {
        color: $text-hint;
        cursor: not-allowed;

        .ctx-icon {
          color: $text-hint;
        }

        &:hover {
          background: transparent;
        }
      }
    }
  }

  .context-menu-divider {
    height: 1px;
    background: $divider;
    margin: 4px 0;
  }
}
</style>
