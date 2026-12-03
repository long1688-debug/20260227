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
      <div class="scene-buttons">
        <button
          class="scene-btn remove-btn"
          :disabled="scenes.length <= 1"
          title="删除当前场景"
          @click="handleRemoveScene"
        >
          <el-icon><IconMinus /></el-icon>
        </button>
        <button
          class="scene-btn add-btn"
          title="添加新场景"
          @click="openAddDialog"
        >
          <el-icon><IconPlus /></el-icon>
        </button>
      </div>
    </div>

    <!-- 添加场景弹窗 -->
    <el-dialog
      v-model="showAddDialog"
      title="添加场景布局"
      width="560px"
      align-center
      :close-on-click-modal="true"
      class="scene-add-dialog"
    >
      <div class="add-scene-form">
        <div class="form-row">
          <label>场景名称（选填）</label>
          <el-input
            v-model="newSceneName"
            placeholder="不填则自动命名（场景布局 N）"
            size="default"
          />
        </div>
        <div class="form-row">
          <label>布局类型</label>
          <div class="template-groups">
            <div
              v-for="group in templateGroups"
              :key="group.key"
              class="template-group"
            >
              <div class="group-label">{{ group.label }}</div>
              <div class="template-grid">
                <div
                  v-for="template in group.items"
                  :key="template.id"
                  class="template-item"
                  :class="{ active: selectedTemplateId === template.id }"
                  @click="selectedTemplateId = template.id"
                >
                  <div class="template-preview">
                    <el-icon
                      v-if="template.type === 'free'"
                      class="free-preview-icon"
                    >
                      <Rank />
                    </el-icon>
                    <template v-else>
                      <div
                        v-for="cell in template.cells"
                        :key="cell.id"
                        class="preview-cell"
                        :style="{
                          left: `calc(${cell.x}% + 1px)`,
                          top: `calc(${cell.y}% + 1px)`,
                          width: `calc(${cell.width}% - 2px)`,
                          height: `calc(${cell.height}% - 2px)`
                        }"
                      />
                    </template>
                  </div>
                  <span class="template-name">{{ template.name }}</span>
                </div>
              </div>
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
        <EditPen class="ctx-icon" />
        重命名
      </div>
      <div
        class="context-menu-item"
        @click="handleContextDuplicate"
      >
        <CopyDocument class="ctx-icon" />
        复制场景
      </div>
      <div class="context-menu-divider" />
      <div
        class="context-menu-item danger"
        :class="{ disabled: scenes.length <= 1 }"
        @click="handleContextDelete"
      >
        <Delete class="ctx-icon" />
        删除场景
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, nextTick, onMounted, onUnmounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Minus as IconMinus,
  Plus as IconPlus,
  EditPen,
  CopyDocument,
  Delete,
  Rank
} from '@/components/icons'
import {
  LAYOUT_REGISTRY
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
  14: '画中画-左上',
  15: '画中画-左下',
  16: '画中画-右上',
  17: '画中画-右下',
  18: '自由布局'
}

const getTemplateName = (templateId) => {
  return TEMPLATE_NAMES[templateId] || '未知布局'
}

// ===== 添加场景 =====
const showAddDialog = ref(false)
const newSceneName = ref('')
const selectedTemplateId = ref(2)

const openAddDialog = () => {
  newSceneName.value = ''
  selectedTemplateId.value = 2
  showAddDialog.value = true
}

// 按分组展示布局类型：固定网格 / 画中画 / 自由布局
const templateGroups = computed(() => {
  const toTemplate = (idx) => {
    const layout = LAYOUT_REGISTRY[idx]
    return {
      id: idx,
      name: TEMPLATE_NAMES[idx] || layout.name,
      count: layout.cells.length,
      type: layout.type,
      cells: layout.cells
    }
  }
  return [
    {
      key: 'grid',
      label: '固定布局',
      items: [1, 2, 3, 4, 5, 7, 10, 11, 12, 13].map(toTemplate)
    },
    {
      key: 'pip',
      label: '画中画布局',
      items: [14, 15, 16, 17].map(toTemplate)
    },
    {
      key: 'free',
      label: '自由布局',
      items: [18].map(toTemplate)
    }
  ]
})

// ===== 场景选择（仅emit事件，由TeacherWindow处理实际切换） =====
const handleSelectScene = (sceneId) => {
  if (currentSceneId.value === sceneId) {return}
  emit('scene-change', sceneId)
}

// ===== 添加场景（仅emit事件，由TeacherWindow处理实际创建+切换） =====
const handleAddScene = () => {
  const name = newSceneName.value.trim()
  // 名称选填：未填写时不传名称，由状态层生成默认名称（场景布局 N）
  emit('add-scene', name
    ? { templateId: selectedTemplateId.value, name }
    : { templateId: selectedTemplateId.value })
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
$bg-panel: var(--oem-panel-bg, #181A20);
$bg-row: var(--oem-panel-bg-2, #1E2128);
$bg-row-hover: #252830;
$bg-row-active: rgba(59, 130, 246, 0.12);
$border-active: #3B82F6;
$text-primary: var(--oem-text, #E2E8F0);
$text-secondary: var(--oem-text-dim, #94A3B8);
$text-hint: #64748B;
$btn-bg: #0F1115;
$btn-hover: #1A1D23;
$divider: var(--oem-border, #2A2E35);

.layout-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: $bg-panel;
  border-radius: 0;
  overflow: hidden;
  position: relative;
}

// 场景列表区域可滚动
.scene-list-section {
  flex: 1;
  min-height: 0;
  overflow: auto; // 允许滚动
  padding: 8px 12px;

  // 滚动条样式
  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: transparent;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.15);
    border-radius: 3px;
  }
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
    width: 44px;
    height: 44px;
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

.template-groups {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.template-group {
  .group-label {
    font-size: 11px;
    color: $text-secondary;
    margin-bottom: 6px;
  }
}

.template-grid {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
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
  min-width: 0;

  &:hover {
    border-color: $border-active;
  }

  &.active {
    background: $bg-row-active;
    border-color: $border-active;
  }

  .template-name {
    font-size: 11px;
    color: $text-primary;
    display: block;
    margin-top: 5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
}

.template-preview {
  position: relative;
  width: 100%;
  aspect-ratio: 16 / 9;
  background: #0D1014;
  border-radius: 4px;
  overflow: hidden;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.06);

  .preview-cell {
    position: absolute;
    background: #98A4B6;
    border-radius: 1px;
    transition: background 0.2s;
  }

  .free-preview-icon {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 18px;
    color: #3B82F6;
  }
}

.template-item:hover .preview-cell,
.template-item.active .preview-cell {
  background: #3B82F6;
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

:deep(.scene-add-dialog) {
  // 默认居中（配合 align-center），内容超高时限制高度并在弹窗内部滚动，避免底部按钮被视口裁切
  display: flex;
  flex-direction: column;
  width: min(560px, calc(100vw - 32px)) !important;
  max-height: calc(100vh - 40px);
  overflow: hidden;

  .el-dialog__header {
    flex: 0 0 auto;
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
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    background: $bg-panel;
    color: $text-primary;
    padding: 16px 20px;
  }

  .el-dialog__footer {
    flex: 0 0 auto;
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
  background: var(--oem-panel-bg-2, #1E2128);
  border: 1px solid $divider;
  border-radius: 6px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
  padding: 4px 0;
  user-select: none;

  .context-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    font-size: 14px;
    color: $text-primary;
    cursor: pointer;
    transition: background 0.15s;
    min-height: 44px;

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
