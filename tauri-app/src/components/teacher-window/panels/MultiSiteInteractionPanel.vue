<template>
  <div class="multi-site-panel">
    <div class="panel-header">
      <span class="panel-title">多地互动</span>
      <el-button
        size="small"
        @click="$emit('close')"
      >
        关闭
      </el-button>
    </div>

    <div class="panel-body">
      <!-- 当前教室信息 -->
      <div class="current-classroom">
        <div class="section-title">
          本机教室
        </div>
        <div class="classroom-info">
          <el-input
            v-model="localClassroomName"
            size="small"
            placeholder="教室名称"
            style="width: 140px"
          />
          <el-input
            v-model="localTeacherName"
            size="small"
            placeholder="教师名称"
            style="width: 120px"
          />
          <el-button
            size="small"
            type="primary"
            :loading="registering"
            @click="handleRegister"
          >
            {{ currentClassroom.registered ? '已注册' : '注册' }}
          </el-button>
        </div>
      </div>

      <el-divider />

      <!-- 教室发现 -->
      <div class="discovery-section">
        <div class="section-title">
          <span>远程教室</span>
          <el-button
            size="small"
            :type="isDiscovering ? 'danger' : 'primary'"
            plain
            @click="toggleDiscovery"
          >
            {{ isDiscovering ? '停止发现' : '开始发现' }}
          </el-button>
        </div>

        <div
          v-if="discoveredClassrooms.length === 0"
          class="no-classrooms"
        >
          {{ isDiscovering ? '正在搜索远程教室...' : '点击"开始发现"搜索远程教室' }}
        </div>

        <div
          v-else
          class="classroom-list"
        >
          <div
            v-for="classroom in discoveredClassrooms"
            :key="classroom.classroomId"
            class="classroom-item"
          >
            <div class="classroom-detail">
              <span class="classroom-name">{{ classroom.name }}</span>
              <span class="classroom-teacher">{{ classroom.teacherName }}</span>
              <span class="classroom-ip">{{ classroom.ip }}</span>
            </div>
            <div class="classroom-actions">
              <el-tag
                v-if="getSessionByClassroom(classroom.classroomId)"
                type="success"
                size="small"
              >
                互动中
              </el-tag>
              <el-button
                v-else
                size="small"
                type="primary"
                plain
                @click="handleStartInteraction(classroom.classroomId)"
              >
                互动
              </el-button>
            </div>
          </div>
        </div>
      </div>

      <el-divider />

      <!-- 互动组管理 -->
      <div class="group-section">
        <div class="section-title">
          <span>互动组管理</span>
          <el-button
            size="small"
            plain
            @click="handleRefreshGroups"
          >
            刷新
          </el-button>
        </div>

        <!-- 创建互动组 -->
        <div class="group-create">
          <el-input
            v-model="newGroupName"
            size="small"
            placeholder="互动组名称"
            style="width: 160px"
          />
          <el-button
            size="small"
            type="primary"
            @click="handleCreateGroup"
          >
            创建互动组
          </el-button>
        </div>

        <!-- 当前所在组 -->
        <div
          v-if="isInGroup"
          class="current-group"
        >
          <div class="current-group-header">
            <span class="group-name">{{ currentGroup.name }}</span>
            <el-tag
              type="success"
              size="small"
            >
              {{ currentGroup.participantCount }}/{{ currentGroup.maxParticipants }}
            </el-tag>
            <el-button
              size="small"
              type="danger"
              plain
              @click="handleLeaveGroup"
            >
              离开
            </el-button>
          </div>
          <div class="group-participants">
            <div
              v-for="p in currentGroupParticipants"
              :key="p.id"
              class="participant-item"
            >
              <span>{{ p.name }}</span>
              <span
                v-if="p.classroomId"
                class="participant-classroom"
              >{{ p.classroomId.slice(-4) }}</span>
            </div>
          </div>
        </div>

        <!-- 活跃互动组列表 -->
        <div
          v-if="!isInGroup"
          class="group-list"
        >
          <div
            v-if="discoveredGroups.length === 0"
            class="no-groups"
          >
            暂无活跃互动组，点击"创建互动组"或"刷新"
          </div>
          <div
            v-for="group in discoveredGroups"
            :key="group.groupId"
            class="group-item"
          >
            <div class="group-detail">
              <span class="group-name">{{ group.name }}</span>
              <span class="group-creator">{{ group.creatorName }}</span>
              <el-tag
                :type="group.participantCount >= group.maxParticipants ? 'danger' : 'info'"
                size="small"
              >
                {{ group.participantCount }}/{{ group.maxParticipants }}
              </el-tag>
            </div>
            <el-button
              size="small"
              type="primary"
              plain
              :disabled="group.participantCount >= group.maxParticipants"
              @click="handleJoinGroup(group.groupId)"
            >
              加入
            </el-button>
          </div>
        </div>
      </div>

      <el-divider />
      <div class="sessions-section">
        <div class="section-title">
          <span>互动会话 ({{ activeSessions.length }})</span>
          <el-button
            v-if="activeSessions.length > 0"
            size="small"
            type="danger"
            plain
            @click="handleEndAll"
          >
            全部断开
          </el-button>
        </div>

        <div
          v-if="activeSessions.length === 0"
          class="no-sessions"
        >
          暂无互动会话
        </div>

        <div
          v-else
          class="session-list"
        >
          <div
            v-for="session in activeSessions"
            :key="session.id"
            class="session-item"
          >
            <div class="session-info">
              <span class="session-classroom">{{ session.classroomName }}</span>
              <span class="session-teacher">{{ session.teacherName }}</span>
              <el-tag
                :type="session.status === 'connected' ? 'success' : 'warning'"
                size="small"
              >
                {{ session.status === 'connected' ? '已连接' : '连接中' }}
              </el-tag>
            </div>
            <div class="session-actions">
              <el-button
                size="small"
                type="danger"
                plain
                @click="handleEndInteraction(session.id)"
              >
                断开
              </el-button>
            </div>
          </div>
        </div>
      </div>

      <el-divider />

      <!-- 使用说明 -->
      <div class="usage-tips">
        <div class="tips-title">
          使用说明
        </div>
        <ol class="tips-list">
          <li>注册本机教室到信令服务器</li>
          <li>点击"开始发现"搜索网络上的其他教室</li>
          <li>选择远程教室点击"互动"发起连接</li>
          <li>远程教室画面自动出现在画布中</li>
          <li>可在画布布局中混合本地和远程画面</li>
          <li>创建互动组支持10组以上多地同时互动</li>
          <li>每个互动组支持10台以上推车加入</li>
          <li>加入互动组后可与其他组内教室实时互动</li>
        </ol>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue';
import { ElMessage } from 'element-plus';
import { useMultiSiteStore } from '@/stores/multiSiteStore';

const emit = defineEmits(['close']);

const multiSiteStore = useMultiSiteStore();

const localClassroomName = ref('');
const localTeacherName = ref(localStorage.getItem('teacher_name') || '教师');
const registering = ref(false);
const newGroupName = ref('');

const discoveredClassrooms = computed(() => multiSiteStore.discoveredClassrooms);
const activeSessions = computed(() => multiSiteStore.activeSessions);
const isDiscovering = computed(() => multiSiteStore.isDiscovering);
const currentClassroom = computed(() => multiSiteStore.currentClassroom);
const discoveredGroups = computed(() => multiSiteStore.discoveredGroups);
const currentGroup = computed(() => multiSiteStore.currentGroup);
const isInGroup = computed(() => multiSiteStore.isInGroup);
const currentGroupParticipants = computed(() => multiSiteStore.currentGroupParticipants);

const getSessionByClassroom = (classroomId) => {
  return activeSessions.value.find(s => s.classroomId === classroomId);
};

const handleRegister = async () => {
  registering.value = true;
  try {
    multiSiteStore.setCurrentClassroom({
      name: localClassroomName.value || `教室-${Date.now().toString(36).slice(-4).toUpperCase()}`,
      teacherName: localTeacherName.value,
    });
    const id = await multiSiteStore.registerClassroom();
    if (id) {
      ElMessage.success('教室已注册');
      localClassroomName.value = multiSiteStore.currentClassroom.name;
    } else {
      ElMessage.error('注册失败');
    }
  } catch (e) {
    ElMessage.error('注册失败: ' + e.message);
  } finally {
    registering.value = false;
  }
};

const toggleDiscovery = () => {
  if (isDiscovering.value) {
    multiSiteStore.stopDiscovery();
    ElMessage.info('已停止教室发现');
  } else {
    if (!currentClassroom.value.registered) {
      ElMessage.warning('请先注册本机教室');
      return;
    }
    multiSiteStore.startDiscovery();
    ElMessage.info('已开始教室发现');
  }
};

const handleStartInteraction = async (classroomId) => {
  const success = await multiSiteStore.startInteraction(classroomId);
  if (success) {
    ElMessage.success('互动已发起，等待对方加入...');
  } else {
    ElMessage.error('发起互动失败');
  }
};

const handleEndInteraction = (sessionId) => {
  multiSiteStore.endInteraction(sessionId);
  ElMessage.info('已断开互动');
};

const handleEndAll = () => {
  multiSiteStore.endAllInteractions();
  ElMessage.info('已断开所有互动');
};

const handleCreateGroup = async () => {
  const success = await multiSiteStore.createGroup(newGroupName.value);
  if (success) {
    ElMessage.success('互动组创建成功');
    newGroupName.value = '';
  } else {
    ElMessage.error('创建互动组失败');
  }
};

const handleRefreshGroups = async () => {
  await multiSiteStore.refreshGroups();
  ElMessage.info('互动组列表已刷新');
};

const handleJoinGroup = async (groupId) => {
  const success = await multiSiteStore.joinGroup(groupId);
  if (success) {
    ElMessage.success('已加入互动组');
  } else {
    ElMessage.error('加入互动组失败');
  }
};

const handleLeaveGroup = async () => {
  await multiSiteStore.leaveGroup();
  ElMessage.info('已离开互动组');
};
</script>

<style scoped lang="scss">
.multi-site-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--oem-panel-bg, #0A0F18);
  color: var(--oem-text, #D6DFE9);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  overflow: hidden;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-bottom: 1px solid var(--oem-border, #1B2432);

  .panel-title {
    font-size: 16px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }
}

.panel-body {
  flex: 1;
  overflow: hidden;
  padding: 16px;
}

.section-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 14px;
  font-weight: 600;
  color: var(--oem-text, #D6DFE9);
  margin-bottom: 8px;
}

.current-classroom {
  .classroom-info {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
}

.classroom-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.classroom-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  background: var(--oem-panel-bg-2, #0E1522);

  &:hover {
    background: var(--oem-hover, #16202E);
  }
}

.classroom-detail {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1;

  .classroom-name {
    font-size: 14px;
    color: var(--oem-text, #D6DFE9);
    font-weight: 500;
  }

  .classroom-teacher {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }

  .classroom-ip {
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.classroom-actions {
  flex-shrink: 0;
}

.no-classrooms,
.no-sessions,
.no-groups {
  text-align: center;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 13px;
  padding: 16px;
}

.session-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.session-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px;
  border-radius: 6px;
  background: rgba(59, 130, 246, 0.1);
  border: 1px solid rgba(59, 130, 246, 0.25);
}

.session-info {
  display: flex;
  align-items: center;
  gap: 8px;

  .session-classroom {
    font-size: 14px;
    color: var(--oem-text, #D6DFE9);
    font-weight: 500;
  }

  .session-teacher {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.session-actions {
  flex-shrink: 0;
}

.group-section {
  .group-create {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }

  .current-group {
    background: rgba(59, 130, 246, 0.12);
    border: 1px solid rgba(59, 130, 246, 0.3);
    border-radius: 6px;
    padding: 10px 12px;
    margin-bottom: 8px;

    .current-group-header {
      display: flex;
      align-items: center;
      gap: 8px;
      margin-bottom: 6px;

      .group-name {
        font-size: 14px;
        font-weight: 600;
        color: var(--oem-text, #D6DFE9);
      }
    }

    .group-participants {
      display: flex;
      flex-wrap: wrap;
      gap: 4px;

      .participant-item {
        display: flex;
        align-items: center;
        gap: 4px;
        padding: 2px 8px;
        border-radius: 4px;
        background: var(--oem-hover, #16202E);
        font-size: 12px;
        color: var(--oem-text, #D6DFE9);

        .participant-classroom {
          font-size: 10px;
          color: var(--oem-text-dim, #7D8DA1);
        }
      }
    }
  }

  .group-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .group-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    background: var(--oem-panel-bg-2, #0E1522);

    &:hover {
      background: var(--oem-hover, #16202E);
    }
  }

  .group-detail {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1;

    .group-name {
      font-size: 14px;
      color: var(--oem-text, #D6DFE9);
      font-weight: 500;
    }

    .group-creator {
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

.usage-tips {
  background: rgba(59, 130, 246, 0.08);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  padding: 12px;

  .tips-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--oem-primary, #3B82F6);
    margin-bottom: 8px;
  }

  .tips-list {
    margin: 0;
    padding-left: 20px;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 12px;
    line-height: 1.8;
  }
}

:deep(.el-divider) {
  border-color: var(--oem-border, #1B2432);
  margin: 12px 0;
}
</style>
