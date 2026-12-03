<template>
  <el-dialog
    v-model="dialogVisible"
    fullscreen
    class="distribute-dialog"
    append-to-body
    destroy-on-close
    :close-on-click-modal="false"
  >
    <template #header>
      <div class="distribute-header">
        <span class="distribute-title">分发管理</span>
        <span class="distribute-summary">
          {{ runningCount }} 路分发中 / {{ sources.length }} 个画面
        </span>
      </div>
    </template>

    <div class="distribute-body">
      <!-- 统计卡片 -->
      <div class="stat-strip">
        <div class="stat-card stat-total">
          <div class="stat-value">
            {{ stats.total_sessions ?? 0 }}
          </div>
          <div class="stat-label">
            总会话数
          </div>
        </div>
        <div class="stat-card stat-active">
          <div class="stat-value">
            {{ stats.active_sessions ?? 0 }}
          </div>
          <div class="stat-label">
            活跃会话
          </div>
        </div>
        <div class="stat-card stat-video">
          <div class="stat-value">
            {{ stats.total_video_packets ?? 0 }}
          </div>
          <div class="stat-label">
            视频包数
          </div>
        </div>
        <div class="stat-card stat-audio">
          <div class="stat-value">
            {{ stats.total_audio_packets ?? 0 }}
          </div>
          <div class="stat-label">
            音频包数
          </div>
        </div>
      </div>

      <div class="distribute-main">
      <!-- 左侧：画面来源 -->
      <div class="source-panel">
        <div class="panel-label">
          画面来源
        </div>
        <div class="source-list">
          <div
            v-for="item in sources"
            :key="item.id"
            class="source-entry"
            :class="{ active: item.id === selectedSourceId }"
            @click="selectSource(item.id)"
          >
            <span class="source-entry-name">{{ item.name }}</span>
            <span
              class="source-entry-state"
              :class="stateClass(item.id)"
            >
              {{ stateLabel(item.id) }}
            </span>
          </div>
          <div
            v-if="sources.length === 0"
            class="source-empty"
          >
            暂无画面来源
          </div>
        </div>
      </div>

      <!-- 右侧：接收端选择 -->
      <div class="target-panel">
        <div class="target-summary">
          <div class="summary-title">
            当前选择：{{ currentSourceName }}
          </div>
          <div class="summary-meta">
            <span>状态：{{ currentStateLabel }}</span>
            <span>当前目标：{{ selectedTargets.length }} 台</span>
          </div>
          <div class="summary-output">
            输出：{{ currentSourceId === MAIN_SOURCE_ID ? '复用主窗口 VideoFactory 链路' : '独立窗口分发链路' }}
          </div>
        </div>

        <div class="target-toolbar">
          <el-button
            size="small"
            type="primary"
            @click="selectAllOnline"
          >
            全部在线
          </el-button>
          <el-button
            size="small"
            @click="createGroup"
          >
            新建小组
          </el-button>
          <el-button
            v-for="group in groups"
            :key="group.name"
            size="small"
            @click="applyGroup(group)"
          >
            {{ group.name }}
          </el-button>
          <el-button
            size="small"
            :loading="loading"
            @click="loadAll"
          >
            <el-icon><Refresh /></el-icon>
          </el-button>
        </div>

        <div class="receiver-search">
          <el-input
            v-model="searchKeyword"
            placeholder="搜索接收端..."
            clearable
            size="small"
          >
            <template #prefix>
              <el-icon><Search /></el-icon>
            </template>
          </el-input>
          <el-button
            size="small"
            @click="selectedTargets = []"
          >
            清空选择
          </el-button>
        </div>

        <div class="receiver-list">
          <label
            v-for="receiver in filteredReceivers"
            :key="receiver.id"
            class="receiver-row"
          >
            <el-checkbox
              :model-value="selectedTargets.includes(receiver.id)"
              @change="checked => toggleReceiver(receiver.id, checked)"
            />
            <span class="receiver-name">{{ receiver.name }}</span>
            <span
              class="receiver-state"
              :class="{ online: receiver.online || receiver.connected }"
            >
              {{ receiverStateText(receiver) }}
            </span>
          </label>
          <div
            v-if="filteredReceivers.length === 0"
            class="receiver-empty"
          >
            暂无可用接收端
          </div>
        </div>

        <div class="target-footer">
          <el-button
            class="stop-btn"
            :disabled="!isCurrentRunning"
            :loading="stopping"
            @click="stopCurrent"
          >
            停止当前画面分发
          </el-button>
          <div class="footer-right">
            <el-button
              :disabled="!isCurrentRunning"
              :loading="applying"
              @click="applyTargets"
            >
              应用目标变更
            </el-button>
            <el-button
              type="primary"
              :loading="starting"
              @click="startDistribution"
            >
              开始分发
            </el-button>
          </div>
        </div>
      </div>
      </div>

      <!-- 分发关系一览 -->
      <div class="matrix-section">
        <div class="panel-label">
          分发关系一览
        </div>
        <el-table
          :data="runningRoutes"
          size="small"
          class="matrix-table"
          empty-text="暂无运行中的分发"
          max-height="150"
        >
          <el-table-column
            prop="source_name"
            label="画面来源"
            min-width="120"
          />
          <el-table-column
            label="分发状态"
            width="70"
          >
            <template #default="{ row }">
              <span :class="['matrix-state', row.state === 'Running' ? 'running' : 'idle']">
                {{ stateText(row.state) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column
            label="接收端"
            min-width="160"
          >
            <template #default="{ row }">
              <span class="matrix-targets">
                {{ receiverNames(row.targets) }}
              </span>
            </template>
          </el-table-column>
          <el-table-column
            label="视频包"
            width="70"
          >
            <template #default="{ row }">
              {{ row.video_packets ?? 0 }}
            </template>
          </el-table-column>
          <el-table-column
            label="音频包"
            width="70"
          >
            <template #default="{ row }">
              {{ row.audio_packets ?? 0 }}
            </template>
          </el-table-column>
        </el-table>
      </div>
    </div>
  </el-dialog>
</template>

<script setup>
import { ref, computed, watch } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Refresh, Search } from '@element-plus/icons-vue';
import { useReceiverStore } from '@/stores/receiverStore';

const MAIN_SOURCE_ID = 'distribution-main';

const props = defineProps({
  modelValue: {
    type: Boolean,
    default: false
  },
  source: {
    type: Object,
    default: null
  }
});

const emit = defineEmits(['update:modelValue']);

const receiverStore = useReceiverStore();

const dialogVisible = ref(false);
const sources = ref([]);
const routes = ref({});
const stats = ref({});
const selectedSourceId = ref('');
const selectedTargets = ref([]);
const searchKeyword = ref('');
const groups = ref([]);
const loading = ref(false);
const starting = ref(false);
const applying = ref(false);
const stopping = ref(false);

watch(
  () => props.modelValue,
  async (val) => {
    dialogVisible.value = val;
    if (val) {
      await prepare();
    }
  },
  { immediate: true }
);

watch(dialogVisible, (val) => {
  if (val !== props.modelValue) {
    emit('update:modelValue', val);
  }
});

const filteredReceivers = computed(() => {
  const keyword = searchKeyword.value.trim().toLowerCase();
  const list = receiverStore.allReceivers || [];
  if (!keyword) {return list;}
  return list.filter(r => (r.name || '').toLowerCase().includes(keyword));
});

const currentSourceId = computed(() => selectedSourceId.value || MAIN_SOURCE_ID);

const currentSourceName = computed(() => {
  const found = sources.value.find(s => s.id === currentSourceId.value);
  return found?.name || '主窗口画面';
});

const currentRoute = computed(() => routes.value[currentSourceId.value] || null);

const currentState = computed(() => currentRoute.value?.state || 'Idle');

const currentStateLabel = computed(() => stateText(currentState.value));

const isCurrentRunning = computed(() => ['Running', 'Starting'].includes(currentState.value));

const runningCount = computed(() =>
  Object.values(routes.value).filter(r => r.state === 'Running').length
);

const runningRoutes = computed(() =>
  Object.values(routes.value)
    .filter(r => r && r.state && r.state !== 'Idle')
    .map(r => ({
      ...r,
      source_name: sources.value.find(s => s.id === r.source_id)?.name || r.source_id
    }))
);

function receiverNames(targets) {
  if (!targets || targets.length === 0) {return '—';}
  return targets
    .map(id => (receiverStore.allReceivers || []).find(r => r.id === id)?.name || id)
    .join('、');
}

function stateText(state) {
  switch (state) {
    case 'Running': return '分发中';
    case 'Starting': return '启动中';
    case 'Stopping': return '停止中';
    case 'Error': return '错误';
    default: return '未分发';
  }
}

function stateLabel(sourceId) {
  return stateText(routes.value[sourceId]?.state || 'Idle');
}

function stateClass(sourceId) {
  const state = routes.value[sourceId]?.state || 'Idle';
  return {
    running: state === 'Running',
    pending: state === 'Starting' || state === 'Stopping',
    error: state === 'Error'
  };
}

function receiverStateText(receiver) {
  const online = receiver.online || receiver.connected;
  return `${online ? '在线' : '离线'} / ${receiver.isStreaming ? '分发中' : '空闲'}`;
}

async function prepare() {
  await ensureRegistered();
  await loadAll();
  const preferred = props.source?.id;
  if (preferred && sources.value.some(s => s.id === preferred)) {
    selectSource(preferred);
  } else if (!selectedSourceId.value) {
    selectSource(MAIN_SOURCE_ID);
  }
}

async function ensureRegistered() {
  const source = props.source;
  if (!source?.id || source.id === MAIN_SOURCE_ID) {return;}
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const existing = await invoke('get_distribution_sources');
    if (existing.some(s => s.id === source.id)) {return;}
    await invoke('register_distribution_source', {
      source: {
        id: source.id,
        name: source.name || source.id,
        render_type: 'window',
        source_type: 'SourceWindow'
      }
    });
  } catch (error) {
    console.error('[DistributeDialog] 注册媒体源失败:', error);
  }
}

async function loadAll() {
  loading.value = true;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const list = await invoke('get_distribution_sources');
    sources.value = list || [];

    const routeList = await Promise.all(
      sources.value.map(s => invoke('get_distribution_route', { sourceId: s.id }))
    );
    const map = {};
    routeList.forEach((route, index) => {
      const key = route?.source_id || sources.value[index]?.id;
      if (key) {map[key] = route;}
    });
    routes.value = map;

    if (selectedSourceId.value) {
      selectedTargets.value = map[selectedSourceId.value]?.targets || [];
    }

    try {
      stats.value = await invoke('get_distribution_stats');
    } catch (error) {
      console.warn('[DistributeDialog] 获取分发统计失败:', error);
    }
  } catch (error) {
    console.error('[DistributeDialog] 加载分发数据失败:', error);
    ElMessage.error('加载分发数据失败: ' + error);
  } finally {
    loading.value = false;
  }
}

function selectSource(sourceId) {
  selectedSourceId.value = sourceId;
  selectedTargets.value = routes.value[sourceId]?.targets || [];
}

function toggleReceiver(receiverId, checked) {
  if (checked) {
    if (!selectedTargets.value.includes(receiverId)) {
      selectedTargets.value = [...selectedTargets.value, receiverId];
    }
  } else {
    selectedTargets.value = selectedTargets.value.filter(id => id !== receiverId);
  }
}

function selectAllOnline() {
  const onlineIds = filteredReceivers.value
    .filter(r => r.online || r.connected)
    .map(r => r.id);
  selectedTargets.value = onlineIds;
}

async function createGroup() {
  if (selectedTargets.value.length === 0) {
    ElMessage.warning('请先选择接收端再创建小组');
    return;
  }
  try {
    const { value } = await ElMessageBox.prompt('请输入小组名称', '新建小组', {
      confirmButtonText: '确定',
      cancelButtonText: '取消',
      inputPattern: /^.{1,20}$/,
      inputErrorMessage: '名称长度需在 1-20 个字符之间'
    });
    const name = (value || '').trim();
    if (!name) {return;}
    groups.value = [
      ...groups.value.filter(g => g.name !== name),
      { name, targets: [...selectedTargets.value] }
    ];
    ElMessage.success(`已创建小组：${name}`);
  } catch (error) {
    if (error !== 'cancel' && error !== 'close') {
      console.error('[DistributeDialog] 新建小组失败:', error);
    }
  }
}

function applyGroup(group) {
  selectedTargets.value = [...group.targets];
}

async function resolveConflicts(targets) {
  const { invoke } = await import('@tauri-apps/api/core');
  const conflicts = await invoke('check_distribution_conflicts', {
    sourceId: currentSourceId.value,
    targets
  });
  if (!conflicts || conflicts.length === 0) {return true;}

  const names = conflicts.map(c => c.receiver_id).join('、');
  try {
    await ElMessageBox.confirm(
      `接收端 ${names} 正在被其他画面分发，是否强制接管？`,
      '分发冲突',
      {
        confirmButtonText: '强制接管',
        cancelButtonText: '取消',
        type: 'warning'
      }
    );
  } catch {
    return false;
  }

  const owners = new Set(conflicts.map(c => c.current_source_id).filter(id => id && id !== currentSourceId.value));
  for (const owner of owners) {
    await invoke('stop_distribution', { sourceId: owner });
  }
  return true;
}

async function startDistribution() {
  if (selectedTargets.value.length === 0) {
    ElMessage.warning('请选择至少一个接收端');
    return;
  }
  starting.value = true;
  try {
    const proceed = await resolveConflicts(selectedTargets.value);
    if (!proceed) {return;}

    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('start_distribution', {
      sourceId: currentSourceId.value,
      targets: selectedTargets.value
    });
    ElMessage.success('分发已启动');
    await loadAll();
  } catch (error) {
    console.error('[DistributeDialog] 启动分发失败:', error);
    ElMessage.error('启动分发失败: ' + error);
  } finally {
    starting.value = false;
  }
}

async function applyTargets() {
  if (selectedTargets.value.length === 0) {
    ElMessage.warning('请选择至少一个接收端');
    return;
  }
  applying.value = true;
  try {
    const proceed = await resolveConflicts(selectedTargets.value);
    if (!proceed) {return;}

    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('update_distribution_targets', {
      sourceId: currentSourceId.value,
      targets: selectedTargets.value
    });
    ElMessage.success('分发目标已更新');
    await loadAll();
  } catch (error) {
    console.error('[DistributeDialog] 更新分发目标失败:', error);
    ElMessage.error('更新分发目标失败: ' + error);
  } finally {
    applying.value = false;
  }
}

async function stopCurrent() {
  stopping.value = true;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('stop_distribution', { sourceId: currentSourceId.value });
    ElMessage.success('已停止当前画面分发');
    await loadAll();
  } catch (error) {
    console.error('[DistributeDialog] 停止分发失败:', error);
    ElMessage.error('停止分发失败: ' + error);
  } finally {
    stopping.value = false;
  }
}
</script>

<style scoped lang="scss">
.distribute-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-right: 32px;

  .distribute-title {
    font-size: 16px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }

  .distribute-summary {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.distribute-dialog {
  :deep(.el-dialog__body) {
    height: calc(100vh - 56px);
    max-height: none;
    overflow-y: auto;
    padding: 12px 16px;
  }
}

.distribute-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
  min-height: 520px;
}

.stat-strip {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}

.stat-card {
  padding: 12px 14px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-left-width: 3px;
  border-radius: 8px;

  .stat-value {
    font-size: 20px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    line-height: 1.2;
  }

  .stat-label {
    margin-top: 4px;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }

  &.stat-total { border-left-color: var(--oem-primary, #3B82F6); }
  &.stat-active { border-left-color: #10B981; }
  &.stat-video { border-left-color: #F59E0B; }
  &.stat-audio { border-left-color: #8B5CF6; }
}

.distribute-main {
  display: flex;
  gap: 16px;
  flex: 1;
  min-height: 0;
}

.matrix-section {
  margin-top: 4px;
}

.matrix-table {
  background: transparent;

  :deep(.el-table__header-wrapper th) {
    background: var(--oem-panel-bg-2, #0E1522);
    color: var(--oem-text-dim, #7D8DA1);
    font-weight: 500;
  }

  :deep(.el-table__row td) {
    background: transparent;
    color: var(--oem-text, #D6DFE9);
  }

  :deep(.el-table__body-wrapper) {
    background: transparent;
  }

  .matrix-state {
    &.running { color: #10B981; }
    &.idle { color: var(--oem-text-dim, #7D8DA1); }
  }

  .matrix-targets {
    color: var(--oem-text, #D6DFE9);
  }
}

.panel-label {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-bottom: 8px;
}

.source-panel {
  width: 260px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
}

.source-list {
  flex: 1;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-right: 4px;
}

.source-entry {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;

  &:hover {
    border-color: rgba(59, 130, 246, 0.5);
  }

  &.active {
    border-color: var(--oem-primary, #3B82F6);
    background: rgba(59, 130, 246, 0.12);
  }

  .source-entry-name {
    font-size: 13px;
    color: var(--oem-text, #D6DFE9);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .source-entry-state {
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
    flex-shrink: 0;

    &.running { color: #10B981; }
    &.pending { color: #F59E0B; }
    &.error { color: #EF4444; }
  }
}

.source-empty,
.receiver-empty {
  padding: 24px 0;
  text-align: center;
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
}

.target-panel {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.target-summary {
  padding: 12px 14px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  margin-bottom: 12px;

  .summary-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }

  .summary-meta {
    display: flex;
    gap: 24px;
    margin-top: 6px;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }

  .summary-output {
    margin-top: 4px;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.target-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
  flex-wrap: wrap;
}

.receiver-search {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}

.receiver-list {
  flex: 1;
  overflow: hidden;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  background: var(--oem-panel-bg-2, #0E1522);
  padding: 6px 0;
  min-height: 220px;
}

.receiver-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 14px;
  cursor: pointer;
  transition: background 0.15s;

  &:hover {
    background: rgba(59, 130, 246, 0.08);
  }

  .receiver-name {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    color: var(--oem-text, #D6DFE9);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .receiver-state {
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
    flex-shrink: 0;

    &.online { color: #10B981; }
  }
}

.target-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-top: 12px;

  .stop-btn {
    color: #EF4444;
    border-color: rgba(239, 68, 68, 0.5);
    background: transparent;

    &:hover:not(:disabled) {
      color: #EF4444;
      border-color: #EF4444;
      background: rgba(239, 68, 68, 0.1);
    }
  }

  .footer-right {
    display: flex;
    gap: 8px;
  }
}
</style>
