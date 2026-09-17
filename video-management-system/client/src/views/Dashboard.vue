<template>
  <div class="dashboard">
    <el-row :gutter="20">
      <el-col :span="6">
        <el-card shadow="hover">
          <div class="stat-card">
            <div class="stat-icon" style="background: #409EFF;">
              <el-icon :size="32"><VideoCamera /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-value">{{ stats.mediaCount }}</div>
              <div class="stat-label">媒体资源</div>
            </div>
          </div>
        </el-card>
      </el-col>

      <el-col :span="6">
        <el-card shadow="hover">
          <div class="stat-card">
            <div class="stat-icon" style="background: #67C23A;">
              <el-icon :size="32"><Document /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-value">{{ stats.coursewareCount }}</div>
              <div class="stat-label">课件数量</div>
            </div>
          </div>
        </el-card>
      </el-col>

      <el-col :span="6">
        <el-card shadow="hover">
          <div class="stat-card">
            <div class="stat-icon" style="background: #E6A23C;">
              <el-icon :size="32"><Connection /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-value">{{ stats.liveCount }}</div>
              <div class="stat-label">直播频道</div>
            </div>
          </div>
        </el-card>
      </el-col>

      <el-col :span="6">
        <el-card shadow="hover">
          <div class="stat-card">
            <div class="stat-icon" style="background: #F56C6C;">
              <el-icon :size="32"><VideoPlay /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-value">{{ stats.recordingCount }}</div>
              <div class="stat-label">录制任务</div>
            </div>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <el-row :gutter="20" style="margin-top: 20px;">
      <el-col :span="12">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>最近上传的媒体资源</span>
              <el-button type="primary" text @click="$router.push('/media/resources')">查看更多</el-button>
            </div>
          </template>
          <el-table :data="recentMedia" style="width: 100%" v-loading="loading">
            <el-table-column prop="title" label="标题" />
            <el-table-column prop="file_type" label="类型" width="80" />
            <el-table-column prop="status" label="状态" width="100">
              <template #default="{ row }">
                <el-tag :type="getStatusType(row.status)">{{ row.status }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="created_at" label="上传时间" width="180" />
          </el-table>
        </el-card>
      </el-col>

      <el-col :span="12">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>最近的录制任务</span>
              <el-button type="primary" text @click="$router.push('/recording/tasks')">查看更多</el-button>
            </div>
          </template>
          <el-table :data="recentRecordings" style="width: 100%" v-loading="loading">
            <el-table-column prop="title" label="任务名称" />
            <el-table-column prop="status" label="状态" width="120">
              <template #default="{ row }">
                <el-tag :type="getRecordingStatusType(row.status)">{{ row.status }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="start_time" label="开始时间" width="180" />
            <el-table-column prop="end_time" label="结束时间" width="180" />
          </el-table>
        </el-card>
      </el-col>
    </el-row>

    <el-row :gutter="20" style="margin-top: 20px;">
      <el-col :span="24">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>系统信息</span>
            </div>
          </template>
          <el-descriptions :column="3" border>
            <el-descriptions-item label="系统名称">全媒体视频管理系统</el-descriptions-item>
            <el-descriptions-item label="系统版本">v1.0.0</el-descriptions-item>
            <el-descriptions-item label="运行状态">
              <el-tag type="success">正常运行</el-tag>
            </el-descriptions-item>
            <el-descriptions-item label="数据库">SQLite</el-descriptions-item>
            <el-descriptions-item label="后端端口">3000</el-descriptions-item>
            <el-descriptions-item label="前端端口">5174</el-descriptions-item>
          </el-descriptions>
        </el-card>
      </el-col>
    </el-row>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import api from '../api'

const loading = ref(false)
const stats = ref({
  mediaCount: 0,
  coursewareCount: 0,
  liveCount: 0,
  recordingCount: 0
})
const recentMedia = ref([])
const recentRecordings = ref([])

const getStatusType = (status) => {
  const map = {
    'approved': 'success',
    'pending': 'warning',
    'rejected': 'danger'
  }
  return map[status] || 'info'
}

const getRecordingStatusType = (status) => {
  const map = {
    'recording': 'success',
    'scheduled': 'warning',
    'completed': 'info',
    'failed': 'danger'
  }
  return map[status] || 'info'
}

const loadDashboardData = async () => {
  loading.value = true
  try {
    const [mediaRes, coursewareRes, liveRes, recordingRes] = await Promise.all([
      api.get('/media/resources?pageSize=5'),
      api.get('/courseware?pageSize=5'),
      api.get('/live/channels?pageSize=5'),
      api.get('/recording/tasks?pageSize=5')
    ])

    stats.value = {
      mediaCount: mediaRes.data.total,
      coursewareCount: coursewareRes.data.total,
      liveCount: liveRes.data.total,
      recordingCount: recordingRes.data.total
    }

    recentMedia.value = mediaRes.data.list
    recentRecordings.value = recordingRes.data.list
  } catch (error) {
    console.error('加载仪表盘数据失败:', error)
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  loadDashboardData()
})
</script>

<style scoped>
.dashboard {
  padding: 20px;
}

.stat-card {
  display: flex;
  align-items: center;
  gap: 16px;
}

.stat-icon {
  width: 64px;
  height: 64px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: #fff;
}

.stat-info {
  flex: 1;
}

.stat-value {
  font-size: 28px;
  font-weight: 600;
  color: #303133;
}

.stat-label {
  font-size: 14px;
  color: #909399;
  margin-top: 4px;
}

.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
</style>
