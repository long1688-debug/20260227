<template>
  <div class="distribution-manager">
    <!-- 分发管理标题 -->
    <div class="distribution-header">
      <h3>📡 多源分发与会话追踪</h3>
      <el-button
        type="primary"
        size="small"
        @click="refreshDistribution"
        :loading="refreshing"
      >
        <el-icon><Refresh /></el-icon> 刷新
      </el-button>
    </div>

    <!-- 分发统计信息 -->
    <div class="distribution-stats">
      <div class="stat-card stat-total">
        <div class="stat-label">总会话数</div>
        <div class="stat-value">{{ stats.total_sessions }}</div>
      </div>
      <div class="stat-card stat-active">
        <div class="stat-label">活跃会话</div>
        <div class="stat-value">{{ stats.active_sessions }}</div>
      </div>
      <div class="stat-card stat-video">
        <div class="stat-label">视频包数</div>
        <div class="stat-value">{{ formatNumber(stats.total_video_packets) }}</div>
      </div>
      <div class="stat-card stat-audio">
        <div class="stat-label">音频包数</div>
        <div class="stat-value">{{ formatNumber(stats.total_audio_packets) }}</div>
      </div>
    </div>

    <!-- 媒体源列表 -->
    <div class="sources-section">
      <div class="section-header">
        <h4>媒体源列表</h4>
        <el-button
          type="success"
          size="small"
          @click="registerSource"
        >
          <el-icon><Plus /></el-icon> 注册源
        </el-button>
      </div>

      <el-table
        :data="sources"
        border
        size="small"
        max-height="300"
      >
        <el-table-column
          label="序号"
          width="60"
        >
          <template #default="{ $index }">
            {{ $index + 1 }}
          </template>
        </el-table-column>
        <el-table-column
          label="源ID"
          prop="id"
          width="150"
        />
        <el-table-column
          label="名称"
          prop="name"
          width="150"
        />
        <el-table-column
          label="渲染类型"
          prop="render_type"
          width="120"
        />
        <el-table-column
          label="类型"
          width="100"
        >
          <template #default="{ row }">
            <el-tag :type="getSourceTypeTag(row.source_type)">
              {{ getSourceTypeLabel(row.source_type) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          label="状态"
          width="100"
        >
          <template #default="{ row }">
            <el-tag :type="getSourceStateTag(row.id)">
              {{ getSourceStateLabel(row.id) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          label="操作"
          width="200"
        >
          <template #default="{ row }">
            <el-button
              size="small"
              type="primary"
              @click="openDistributionDialog(row)"
              :disabled="row.id === DISTRIBUTION_MAIN_SOURCE_ID"
            >
              <el-icon><Share /></el-icon> 分发
            </el-button>
            <el-button
              size="small"
              type="danger"
              @click="unregisterSource(row.id)"
              :disabled="row.id === DISTRIBUTION_MAIN_SOURCE_ID"
            >
              <el-icon><Delete /></el-icon>
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <!-- 分发路由列表 -->
    <div class="routes-section">
      <div class="section-header">
        <h4>分发路由</h4>
        <el-button
          type="danger"
          size="small"
          @click="stopAll"
        >
          <el-icon><VideoPause /></el-icon> 停止全部
        </el-button>
      </div>

      <el-table
        :data="routes"
        border
        size="small"
        max-height="300"
      >
        <el-table-column
          label="源ID"
          prop="source_id"
          width="150"
        />
        <el-table-column
          label="会话ID"
          prop="session"
          width="120"
        />
        <el-table-column
          label="状态"
          width="100"
        >
          <template #default="{ row }">
            <el-tag :type="getRouteStateTag(row.state)">
              {{ getRouteStateLabel(row.state) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          label="目标数"
          width="80"
        >
          <template #default="{ row }">
            {{ row.targets.length }}
          </template>
        </el-table-column>
        <el-table-column
          label="视频包数"
          width="100"
        >
          <template #default="{ row }">
            {{ formatNumber(row.video_packets) }}
          </template>
        </el-table-column>
        <el-table-column
          label="音频包数"
          width="100"
        >
          <template #default="{ row }">
            {{ formatNumber(row.audio_packets) }}
          </template>
        </el-table-column>
        <el-table-column
          label="开始时间"
          width="150"
        >
          <template #default="{ row }">
            {{ formatTime(row.start_clock) }}
          </template>
        </el-table-column>
        <el-table-column
          label="操作"
          width="150"
        >
          <template #default="{ row }">
            <el-button
              size="small"
              type="warning"
              @click="updateTargetsDialog(row)"
            >
              <el-icon><Edit /></el-icon> 更新目标
            </el-button>
            <el-button
              size="small"
              type="danger"
              @click="stopDistribution(row.source_id)"
            >
              <el-icon><VideoPause /></el-icon>
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </div>

    <!-- 冲突检测 -->
    <div class="conflicts-section" v-if="conflicts.length > 0">
      <div class="section-header">
        <h4>⚠️ 分发冲突</h4>
      </div>
      <el-alert
        title="检测到分发冲突，以下接收端正在被其他源占用"
        type="warning"
        :closable="false"
        show-icon
      >
        <div class="conflict-list">
          <div
            v-for="conflict in conflicts"
            :key="conflict.receiver_id"
            class="conflict-item"
          >
            <span>接收端: {{ conflict.receiver_id }}</span>
            <span>当前源: {{ conflict.current_source_name }} ({{ conflict.current_source_id }})</span>
          </div>
        </div>
      </el-alert>
    </div>

    <!-- 分发对话框 -->
    <el-dialog
      v-model="showDistributionDialog"
      title="分发媒体源"
      width="600px"
      class="distribution-dialog"
      append-to-body
    >
      <el-form
        :model="distributionForm"
        label-width="120px"
      >
        <el-form-item
          label="媒体源"
        >
          <el-input
            v-model="distributionForm.source_name"
            disabled
          />
        </el-form-item>
        <el-form-item
          label="目标接收端"
        >
          <el-select
            v-model="distributionForm.targets"
            multiple
            collapse-tags
            collapse-tags-tooltip
            placeholder="请选择接收端"
            style="width: 100%"
          >
            <el-option
              v-for="receiver in availableReceivers"
              :key="receiver.id"
              :label="receiver.name"
              :value="receiver.id"
            >
              <span class="receiver-option-name">{{ receiver.name }}</span>
              <span
                class="receiver-option-state"
                :class="{ online: receiver.connected }"
              >
                {{ receiver.connected ? '在线' : '离线' }}
              </span>
            </el-option>
          </el-select>
          <div class="form-tip">
            已选择 {{ distributionForm.targets.length }} 个接收端
          </div>
        </el-form-item>
        <el-form-item
          label="覆盖冲突"
        >
          <el-switch
            v-model="distributionForm.override_conflicts"
          />
          <span class="form-tip">
            开启后将强制释放被其他源占用的接收端
          </span>
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="showDistributionDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="confirmDistribution"
          :loading="distributing"
        >
          启动分发
        </el-button>
      </template>
    </el-dialog>

    <!-- 更新目标对话框 -->
    <el-dialog
      v-model="showUpdateDialog"
      title="更新分发目标"
      width="500px"
      class="distribution-dialog"
      append-to-body
    >
      <el-form
        :model="updateForm"
        label-width="120px"
      >
        <el-form-item
          label="源ID"
        >
          <el-input
            v-model="updateForm.source_id"
            disabled
          />
        </el-form-item>
        <el-form-item
          label="目标接收端"
        >
          <el-select
            v-model="updateForm.targets"
            multiple
            collapse-tags
            collapse-tags-tooltip
            placeholder="请选择接收端"
            style="width: 100%"
          >
            <el-option
              v-for="receiver in availableReceivers"
              :key="receiver.id"
              :label="receiver.name"
              :value="receiver.id"
            >
              <span class="receiver-option-name">{{ receiver.name }}</span>
              <span
                class="receiver-option-state"
                :class="{ online: receiver.connected }"
              >
                {{ receiver.connected ? '在线' : '离线' }}
              </span>
            </el-option>
          </el-select>
        </el-form-item>
      </el-form>

      <template #footer>
        <el-button @click="showUpdateDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="confirmUpdateTargets"
          :loading="updating"
        >
          更新
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
// 显式引入图标：全局图标为 mount 后异步动态注册，弹窗内首次渲染可能尚未注册
// 注意：@element-plus/icons-vue 无 Stop 图标，用 VideoPause 代替
import { Refresh, Plus, Share, Delete, Edit, VideoPause } from '@element-plus/icons-vue';
import { useReceiverStore } from '@/stores/receiverStore';

const receiverStore = useReceiverStore();

// 分发主源ID
const DISTRIBUTION_MAIN_SOURCE_ID = 'distribution-main';

// 响应式数据
const sources = ref([]);
const routes = ref([]);
const stats = ref({
  total_sessions: 0,
  active_sessions: 0,
  total_video_packets: 0,
  total_audio_packets: 0,
  running_sources: 0
});
const conflicts = ref([]);
const refreshing = ref(false);

// 分发对话框
const showDistributionDialog = ref(false);
const distributionForm = ref({
  source_id: '',
  source_name: '',
  targets: [],
  override_conflicts: false
});
const distributing = ref(false);

// 更新目标对话框
const showUpdateDialog = ref(false);
const updateForm = ref({
  source_id: '',
  targets: []
});
const updating = ref(false);

// 可用的接收端列表（复用接收端 store 中的真实接收端）
const availableReceivers = computed(() => receiverStore.allReceivers);

// 加载分发数据
async function loadDistributionData() {
  refreshing.value = true;

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    // 获取媒体源列表
    const sourcesResult = await invoke('get_distribution_sources');
    sources.value = sourcesResult;

    // 获取路由信息
    const routesResult = await Promise.all(
      sources.value.map(source =>
        invoke('get_distribution_route', { sourceId: source.id })
      )
    );
    routes.value = routesResult.filter(route => route.state !== 'Idle');

    // 获取统计信息
    const statsResult = await invoke('get_distribution_stats');
    stats.value = statsResult;

    // 获取运行中的源数量
    const runningCount = await invoke('get_running_source_count');
    stats.value.running_sources = runningCount;

  } catch (error) {
    console.error('加载分发数据失败:', error);
    ElMessage.error('加载分发数据失败: ' + error);
  } finally {
    refreshing.value = false;
  }
}

// 刷新分发数据
async function refreshDistribution() {
  await loadDistributionData();
  ElMessage.success('刷新成功');
}

// 获取源类型标签
function getSourceTypeTag(sourceType) {
  switch (sourceType) {
    case 'Main':
      return 'success';
    case 'SourceWindow':
      return 'primary';
    default:
      return 'info';
  }
}

// 获取源类型标签文本
function getSourceTypeLabel(sourceType) {
  switch (sourceType) {
    case 'Main':
      return '主窗口';
    case 'SourceWindow':
      return '源窗口';
    default:
      return '未知';
  }
}

// 获取源状态标签
function getSourceStateTag(sourceId) {
  const route = routes.value.find(r => r.source_id === sourceId);
  if (route) {
    return getRouteStateTag(route.state);
  }
  return 'info';
}

// 获取源状态标签文本
function getSourceStateLabel(sourceId) {
  const route = routes.value.find(r => r.source_id === sourceId);
  if (route) {
    return getRouteStateLabel(route.state);
  }
  return '未分发';
}

// 获取路由状态标签
function getRouteStateTag(state) {
  switch (state) {
    case 'Idle':
      return 'info';
    case 'Starting':
      return 'warning';
    case 'Running':
      return 'success';
    case 'Stopping':
      return 'warning';
    case 'Error':
      return 'danger';
    default:
      return 'info';
  }
}

// 获取路由状态标签文本
function getRouteStateLabel(state) {
  switch (state) {
    case 'Idle':
      return '空闲';
    case 'Starting':
      return '启动中';
    case 'Running':
      return '运行中';
    case 'Stopping':
      return '停止中';
    case 'Error':
      return '错误';
    default:
      return '未知';
  }
}

// 格式化数字
function formatNumber(num) {
  if (num >= 1000000) {
    return (num / 1000000).toFixed(1) + 'M';
  } else if (num >= 1000) {
    return (num / 1000).toFixed(1) + 'K';
  }
  return num.toString();
}

// 格式化时间
function formatTime(timestamp) {
  if (!timestamp) return '-';
  const date = new Date(timestamp);
  return date.toLocaleString('zh-CN');
}

// 注册媒体源
async function registerSource() {
  try {
    const { invoke } = await import('@tauri-apps/api/core');

    const newSource = {
      id: 'source-' + Date.now(),
      name: '新源窗口',
      render_type: 'window',
      source_type: 'SourceWindow'
    };

    await invoke('register_distribution_source', { source: newSource });
    ElMessage.success('媒体源注册成功');
    await loadDistributionData();
  } catch (error) {
    console.error('注册媒体源失败:', error);
    ElMessage.error('注册媒体源失败: ' + error);
  }
}

// 注销媒体源
async function unregisterSource(sourceId) {
  try {
    const { invoke } = await import('@tauri-apps/api/core');

    await ElMessageBox.confirm(
      '确定要注销此媒体源吗？',
      '确认注销',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    );

    await invoke('unregister_distribution_source', { id: sourceId });
    ElMessage.success('媒体源注销成功');
    await loadDistributionData();
  } catch (error) {
    if (error !== 'cancel' && error !== 'close') {
      console.error('注销媒体源失败:', error);
      ElMessage.error('注销媒体源失败: ' + error);
    }
  }
}

// 打开分发对话框
async function openDistributionDialog(row) {
  distributionForm.value = {
    source_id: row.id,
    source_name: row.name,
    targets: [],
    override_conflicts: false
  };

  // 检测冲突
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const conflictsResult = await invoke('check_distribution_conflicts', {
      sourceId: row.id,
      targets: availableReceivers.value.map(r => r.id)
    });
    conflicts.value = conflictsResult;
  } catch (error) {
    console.error('检测冲突失败:', error);
    conflicts.value = [];
  }

  showDistributionDialog.value = true;
}

// 确认分发
async function confirmDistribution() {
  if (distributionForm.value.targets.length === 0) {
    ElMessage.warning('请选择至少一个接收端');
    return;
  }

  distributing.value = true;

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    await invoke('start_distribution', {
      sourceId: distributionForm.value.source_id,
      targets: distributionForm.value.targets
    });

    ElMessage.success('分发启动成功');
    showDistributionDialog.value = false;
    await loadDistributionData();
  } catch (error) {
    console.error('启动分发失败:', error);
    ElMessage.error('启动分发失败: ' + error);
  } finally {
    distributing.value = false;
  }
}

// 停止分发
async function stopDistribution(sourceId) {
  try {
    const { invoke } = await import('@tauri-apps/api/core');

    await invoke('stop_distribution', { sourceId });
    ElMessage.success('分发已停止');
    await loadDistributionData();
  } catch (error) {
    console.error('停止分发失败:', error);
    ElMessage.error('停止分发失败: ' + error);
  }
}

// 停止全部分发
async function stopAll() {
  try {
    const { invoke } = await import('@tauri-apps/api/core');

    await invoke('stop_all_distributions');
    ElMessage.success('所有分发已停止');
    await loadDistributionData();
  } catch (error) {
    console.error('停止全部分发失败:', error);
    ElMessage.error('停止全部分发失败: ' + error);
  }
}

// 打开更新目标对话框
function updateTargetsDialog(row) {
  updateForm.value = {
    source_id: row.source_id,
    targets: row.targets
  };
  showUpdateDialog.value = true;
}

// 确认更新目标
async function confirmUpdateTargets() {
  if (updateForm.value.targets.length === 0) {
    ElMessage.warning('请选择至少一个接收端');
    return;
  }

  updating.value = true;

  try {
    const { invoke } = await import('@tauri-apps/api/core');

    await invoke('update_distribution_targets', {
      sourceId: updateForm.value.source_id,
      targets: updateForm.value.targets
    });

    ElMessage.success('分发目标已更新');
    showUpdateDialog.value = false;
    await loadDistributionData();
  } catch (error) {
    console.error('更新分发目标失败:', error);
    ElMessage.error('更新分发目标失败: ' + error);
  } finally {
    updating.value = false;
  }
}

// 组件挂载时加载数据
onMounted(async () => {
  await loadDistributionData();
});
</script>

<style scoped lang="scss">
.distribution-manager {
  padding: 16px;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
  border-radius: 8px;
  border: 1px solid var(--oem-border, #1B2432);
}

.distribution-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--oem-border, #1B2432);

  h3 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }
}

.distribution-stats {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 12px;
  margin-bottom: 16px;
}

.stat-card {
  position: relative;
  padding: 14px 16px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-left-width: 3px;
  border-radius: 8px;
  overflow: hidden;
  transition: border-color 0.2s, transform 0.2s;

  &:hover {
    transform: translateY(-2px);
  }

  &.stat-total {
    border-left-color: var(--oem-primary, #3B82F6);

    .stat-value {
      color: var(--oem-primary, #3B82F6);
    }
  }

  &.stat-active {
    border-left-color: #10B981;

    .stat-value {
      color: #10B981;
    }
  }

  &.stat-video {
    border-left-color: #F59E0B;

    .stat-value {
      color: #F59E0B;
    }
  }

  &.stat-audio {
    border-left-color: #8B5CF6;

    .stat-value {
      color: #8B5CF6;
    }
  }
}

.stat-label {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-bottom: 6px;
}

.stat-value {
  font-size: 22px;
  font-weight: 700;
  line-height: 1.2;
  font-variant-numeric: tabular-nums;
}

.sources-section,
.routes-section {
  margin-bottom: 16px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  padding: 14px;
}

.section-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 12px;

  h4 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }
}

.conflicts-section {
  margin-top: 16px;
}

.conflict-list {
  margin-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.conflict-item {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 8px 12px;
  background: rgba(245, 158, 11, 0.1);
  border: 1px solid rgba(245, 158, 11, 0.35);
  border-radius: 6px;
  font-size: 12px;
  color: #F59E0B;
}

.form-tip {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-top: 4px;
}

.receiver-option-name {
  float: left;
  color: var(--oem-text, #D6DFE9);
}

.receiver-option-state {
  float: right;
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);

  &.online {
    color: #10B981;
  }
}

:deep(.el-table) {
  background: transparent;
  color: var(--oem-text, #D6DFE9);

  .el-table__cell {
    padding: 6px 0;
  }
}

:deep(.distribution-dialog .el-form-item__label) {
  color: var(--oem-text, #D6DFE9);
}
</style>
