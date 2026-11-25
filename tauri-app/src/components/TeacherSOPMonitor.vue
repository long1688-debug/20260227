<template>
  <div class="teacher-sop-monitor">
    <!-- 头部 -->
    <div class="monitor-header">
      <div class="monitor-title">
        <h3>👨‍🏫 SOP 执行监控</h3>
        <span
          v-if="sop"
          class="sop-name"
        >{{ sop.name }}</span>
        <span
          v-else
          class="sop-name sop-empty"
        >未选择 SOP</span>
      </div>

      <!-- 统计信息 -->
      <div class="stats-bar">
        <div class="stat-item">
          <span class="stat-value">{{ stats.totalStudents }}</span>
          <span class="stat-label">学生总数</span>
        </div>
        <div class="stat-item">
          <span class="stat-value stat-running">{{ stats.runningStudents }}</span>
          <span class="stat-label">运行中</span>
        </div>
        <div class="stat-item">
          <span class="stat-value stat-paused">{{ stats.pausedStudents }}</span>
          <span class="stat-label">已暂停</span>
        </div>
        <div class="stat-item">
          <span class="stat-value stat-score">{{ stats.averageScore.toFixed(1) }}%</span>
          <span class="stat-label">平均得分</span>
        </div>
      </div>
    </div>

    <!-- 工具栏 -->
    <div class="monitor-toolbar">
      <el-button
        type="primary"
        size="small"
        :disabled="!sop || !cameraStream"
        @click="addTestStudent"
      >
        ➕ 添加测试学生
      </el-button>
      <el-button
        v-if="cameraStream"
        size="small"
        @click="closeCamera"
      >
        📷 关闭摄像头
      </el-button>
      <el-button
        v-else
        size="small"
        type="success"
        plain
        :disabled="!sop"
        @click="openCamera"
      >
        📷 开启摄像头
      </el-button>

      <div class="toolbar-actions">
        <el-button
          type="success"
          size="small"
          :disabled="students.length === 0"
          @click="startAll"
        >
          ▶️ 全部开始
        </el-button>
        <el-button
          type="danger"
          size="small"
          :disabled="students.length === 0"
          @click="stopAll"
        >
          ⏹️ 全部停止
        </el-button>
      </div>
    </div>

    <!-- 空状态 -->
    <el-empty
      v-if="students.length === 0"
      description="暂无学生，请先开启摄像头并添加测试学生"
      :image-size="80"
    />

    <!-- 学生网格 -->
    <div
      v-else
      class="students-grid"
    >
      <div
        v-for="student in students"
        :key="student.id"
        class="student-card"
        :class="{ 'card-running': student.isRunning, 'card-paused': student.isPaused }"
      >
        <!-- 视频预览 -->
        <div class="video-wrap">
          <video
            :ref="(el) => setVideoRef(student.id, el)"
            autoplay
            muted
            playsinline
            class="student-video"
          />
          <span
            :class="['video-badge', student.isRunning ? 'badge-online' : 'badge-offline']"
          >
            {{ student.isRunning ? '● 检测中' : '○ 待机' }}
          </span>
        </div>

        <!-- 状态信息 -->
        <div class="status-info">
          <div class="student-name-row">
            <h4>{{ student.name }}</h4>
            <el-tag
              size="small"
              :type="statusTagType(student)"
            >
              {{ statusLabel(student) }}
            </el-tag>
          </div>

          <div class="info-row">
            <span class="info-label">当前步骤</span>
            <span class="info-value">{{ student.currentStep?.name || '—' }}</span>
          </div>

          <el-progress
            :percentage="progressPercent(student)"
            :stroke-width="8"
            :status="progressStatus(student)"
          />

          <div class="info-grid">
            <div class="info-cell">
              <span class="info-label">得分</span>
              <span class="info-value">{{ student.score.toFixed(1) }}%</span>
            </div>
            <div class="info-cell">
              <span class="info-label">违规</span>
              <span class="info-value">{{ student.violationsCount }}</span>
            </div>
            <div class="info-cell">
              <span class="info-label">报告</span>
              <span class="info-value">{{ student.reports }}</span>
            </div>
          </div>

          <!-- 最近事件 -->
          <div
            v-if="student.lastEvent"
            class="last-event"
          >
            <span class="event-icon">{{ eventIcon(student.lastEvent.event) }}</span>
            <span class="event-text">{{ eventText(student.lastEvent) }}</span>
          </div>
        </div>

        <!-- 控制按钮 -->
        <div class="controls">
          <el-button
            v-if="!student.isRunning && !student.isPaused"
            size="small"
            type="primary"
            @click="startStudent(student.id)"
          >
            开始
          </el-button>
          <el-button
            v-else-if="!student.isPaused"
            size="small"
            type="warning"
            @click="pauseStudent(student.id)"
          >
            暂停
          </el-button>
          <el-button
            v-else
            size="small"
            type="success"
            @click="resumeStudent(student.id)"
          >
            恢复
          </el-button>
          <el-button
            v-if="student.isRunning || student.isPaused"
            size="small"
            type="danger"
            @click="stopStudent(student.id)"
          >
            停止
          </el-button>
          <el-button
            size="small"
            @click="removeStudent(student.id)"
          >
            移除
          </el-button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { MultiStudentSOPManager } from '@/services/multiStudentSOPManager'

const props = defineProps({
  sop: {
    type: Object,
    default: null
  }
})

const manager = ref(null)
const students = ref([])
const cameraStream = ref(null)
const videoRefs = reactive({})
const stats = reactive({
  totalStudents: 0,
  runningStudents: 0,
  pausedStudents: 0,
  averageScore: 0
})
let refreshTimer = null

// SOP 切换时重建管理器（仅当没有学生正在执行时）
watch(
  () => props.sop,
  (newSop) => {
    if (!newSop) {return}
    if (manager.value) {
      if (manager.value.getStats().totalStudents > 0) {
        ElMessage.warning('当前有学生实例，请先移除后再切换 SOP')
        return
      }
      manager.value.destroy()
      manager.value = null
    }
    students.value = []
    ensureManager()
  }
)

// 初始化管理器
const ensureManager = () => {
  if (!manager.value) {
    manager.value = new MultiStudentSOPManager(props.sop || {
      id: 'temp-sop',
      name: '未命名SOP',
      description: '',
      steps: []
    })

    // 订阅事件，立即刷新
    manager.value.on('event_detected', () => refreshStudents())
    manager.value.on('step_completed', () => refreshStudents())
    manager.value.on('step_failed', () => refreshStudents())
    manager.value.on('student_started', () => refreshStudents())
    manager.value.on('student_paused', () => refreshStudents())
    manager.value.on('student_resumed', () => refreshStudents())
    manager.value.on('student_stopped', () => refreshStudents())
    manager.value.on('student_added', () => refreshStudents())
    manager.value.on('student_removed', () => refreshStudents())
  }
  return manager.value
}

// 打开摄像头（一次流，多个学生共享）
const openCamera = async () => {
  try {
    cameraStream.value = await navigator.mediaDevices.getUserMedia({
      video: { width: 640, height: 480 },
      audio: false
    })
    ElMessage.success('摄像头已开启，可添加测试学生')
  } catch (error) {
    console.error('[TeacherSOPMonitor] 打开摄像头失败:', error)
    ElMessage.error('摄像头开启失败: ' + (error.message || '未知错误'))
  }
}

const closeCamera = () => {
  if (cameraStream.value) {
    cameraStream.value.getTracks().forEach(track => track.stop())
    cameraStream.value = null
  }
  for (const ref of Object.values(videoRefs)) {
    if (ref) {ref.srcObject = null}
  }
  ElMessage.info('摄像头已关闭')
}

// 添加测试学生
const addTestStudent = () => {
  if (!props.sop) {
    ElMessage.warning('请先在 SOP 管理中选择要执行的 SOP')
    return
  }
  if (!cameraStream.value) {
    ElMessage.warning('请先开启摄像头')
    return
  }

  const mgr = ensureManager()
  const id = `student_${Date.now()}`
  const student = mgr.addStudent(id, null, { name: `学生${students.value.length + 1}` })
  // video 元素由 :ref 回调按需创建并绑定流
  students.value = mgr.getAllStudentsStatus()
  // 创建 video 元素后绑定流（nextTick 等待 ref 回调执行）
  setTimeout(() => {
    const videoEl = videoRefs[id]
    if (videoEl && cameraStream.value) {
      videoEl.srcObject = cameraStream.value
    }
  }, 50)
}

const setVideoRef = (id, el) => {
  if (el) {
    videoRefs[id] = el
    if (cameraStream.value) {
      el.srcObject = cameraStream.value
    }
  }
}

// 控制操作
const startStudent = async (id) => {
  try {
    await ensureManager().startStudentSOP(id)
    ElMessage.success('学生 SOP 已开始')
  } catch (error) {
    ElMessage.error('开始失败: ' + (error.message || '未知错误'))
  }
}

const pauseStudent = (id) => {
  try {
    ensureManager().pauseStudentSOP(id)
    ElMessage.info('学生 SOP 已暂停')
  } catch (error) {
    ElMessage.error('暂停失败: ' + (error.message || '未知错误'))
  }
}

const resumeStudent = async (id) => {
  try {
    await ensureManager().resumeStudentSOP(id)
    ElMessage.success('学生 SOP 已恢复')
  } catch (error) {
    ElMessage.error('恢复失败: ' + (error.message || '未知错误'))
  }
}

const stopStudent = async (id) => {
  try {
    await ensureManager().stopStudentSOP(id)
    ElMessage.info('学生 SOP 已停止')
  } catch (error) {
    ElMessage.error('停止失败: ' + (error.message || '未知错误'))
  }
}

const removeStudent = async (id) => {
  try {
    await ensureManager().removeStudent(id)
    ElMessage.info('学生已移除')
  } catch (error) {
    ElMessage.error('移除失败: ' + (error.message || '未知错误'))
  }
}

const startAll = async () => {
  if (!manager.value) {return}
  await manager.value.startAllStudents()
  ElMessage.success('全部学生已开始')
}

const stopAll = async () => {
  if (!manager.value) {return}
  await manager.value.stopAllStudents()
  ElMessage.info('全部学生已停止')
}

// 刷新学生状态
const refreshStudents = () => {
  if (!manager.value) {return}
  students.value = manager.value.getAllStudentsStatus()
  const s = manager.value.getStats()
  stats.totalStudents = s.totalStudents
  stats.runningStudents = s.runningStudents
  stats.pausedStudents = s.pausedStudents
  stats.averageScore = s.averageScore
}

// 展示辅助
const statusLabel = (student) => {
  if (student.isPaused) {return '已暂停'}
  if (student.isRunning) {
    return student.state === 'completed' ? '已完成' : '执行中'
  }
  return '待机'
}

const statusTagType = (student) => {
  if (student.isPaused) {return 'warning'}
  if (student.isRunning) {return student.state === 'completed' ? 'success' : 'primary'}
  return 'info'
}

const progressPercent = (student) => {
  const total = student.stepStates.length
  if (total === 0) {return 0}
  const completed = student.stepStates.filter(s => s.status === 'completed').length
  return Math.round((completed / total) * 100)
}

const progressStatus = (student) => {
  if (progressPercent(student) === 100) {return 'success'}
  if (student.violationsCount > 0) {return 'exception'}
  return ''
}

const eventIcon = (event) => {
  const map = {
    event_detected: '✅',
    step_completed: '🏁',
    step_failed: '⚠️',
    stopped: '⏹️',
  }
  return map[event] || '📌'
}

const eventText = (data) => {
  const stepName = data.step?.name || data.step || ''
  switch (data.event) {
    case 'event_detected':
      return `检测事件 ${stepName ? '(' + stepName + ')' : ''}`
    case 'step_completed':
      return `步骤完成: ${stepName}`
    case 'step_failed':
      return `步骤失败: ${stepName} (${data.reason || ''})`
    case 'stopped':
      return 'SOP 已停止'
    default:
      return data.event
  }
}

// 每秒轮询一次，保证 UI 与状态机同步（状态机内部定时器驱动超时/步骤推进）
refreshTimer = setInterval(refreshStudents, 1000)

onUnmounted(() => {
  if (refreshTimer) {
    clearInterval(refreshTimer)
    refreshTimer = null
  }
  if (manager.value) {
    manager.value.destroy()
    manager.value = null
  }
  closeCamera()
})
</script>

<style scoped>
.teacher-sop-monitor {
  padding: 16px;
  background: #fff;
  border-radius: 8px;
}

.monitor-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  margin-bottom: 16px;
}

.monitor-title {
  display: flex;
  align-items: center;
  gap: 10px;
}

.monitor-title h3 {
  margin: 0;
  font-size: 18px;
}

.sop-name {
  font-size: 13px;
  color: #409eff;
  background: #ecf5ff;
  border-radius: 4px;
  padding: 2px 8px;
}

.sop-empty {
  color: #909399;
  background: #f4f4f5;
}

.stats-bar {
  display: flex;
  gap: 20px;
}

.stat-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 72px;
}

.stat-value {
  font-size: 22px;
  font-weight: 600;
  color: #303133;
}

.stat-running { color: #67c23a; }
.stat-paused { color: #e6a23c; }
.stat-score { color: #409eff; }

.stat-label {
  font-size: 12px;
  color: #909399;
}

.monitor-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin-bottom: 16px;
  padding-bottom: 12px;
  border-bottom: 1px solid #f0f0f0;
}

.toolbar-actions {
  margin-left: auto;
  display: flex;
  gap: 8px;
}

.students-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 16px;
}

.student-card {
  border: 1px solid #e4e7ed;
  border-radius: 8px;
  overflow: hidden;
  background: #fafafa;
  transition: box-shadow 0.2s;
}

.card-running {
  border-color: #67c23a;
  box-shadow: 0 2px 12px rgba(103, 194, 58, 0.15);
}

.card-paused {
  border-color: #e6a23c;
}

.video-wrap {
  position: relative;
  background: #000;
  height: 180px;
}

.student-video {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.video-badge {
  position: absolute;
  top: 8px;
  right: 8px;
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 10px;
  color: #fff;
}

.badge-online {
  background: rgba(103, 194, 58, 0.85);
}

.badge-offline {
  background: rgba(144, 147, 153, 0.75);
}

.status-info {
  padding: 12px;
}

.student-name-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 8px;
}

.student-name-row h4 {
  margin: 0;
  font-size: 15px;
}

.info-row {
  display: flex;
  justify-content: space-between;
  font-size: 13px;
  margin-bottom: 6px;
}

.info-label {
  color: #909399;
}

.info-value {
  color: #303133;
  font-weight: 500;
}

.info-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
  margin-top: 8px;
}

.info-cell {
  display: flex;
  flex-direction: column;
  background: #fff;
  border-radius: 6px;
  padding: 6px 8px;
  text-align: center;
}

.last-event {
  margin-top: 8px;
  font-size: 12px;
  color: #606266;
  background: #f0f9eb;
  border-radius: 4px;
  padding: 4px 8px;
  display: flex;
  align-items: center;
  gap: 4px;
}

.controls {
  display: flex;
  gap: 6px;
  padding: 0 12px 12px;
  flex-wrap: wrap;
}
</style>