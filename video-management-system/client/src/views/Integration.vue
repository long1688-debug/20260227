<template>
  <div class="page-container">
    <el-tabs v-model="activeTab">
      <!-- 对接配置 -->
      <el-tab-pane label="对接配置" name="config">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>系统对接配置</span>
              <div>
                <el-button type="success" @click="handleTest">测试连接</el-button>
                <el-button type="primary" @click="handleSave">保存配置</el-button>
              </div>
            </div>
          </template>
          <el-form :model="form" label-width="150px" style="max-width: 700px;">
            <el-divider content-position="left">基础配置</el-divider>
            <el-form-item label="教师端地址">
              <el-input v-model="form.apiUrl" placeholder="例如: http://localhost:8080" />
            </el-form-item>
            <el-form-item label="API密钥">
              <el-input v-model="form.apiKey" type="password" show-password placeholder="请输入API密钥" />
            </el-form-item>

            <el-divider content-position="left">同步选项</el-divider>
            <el-form-item label="自动同步用户">
              <el-switch v-model="form.syncUsers" />
            </el-form-item>
            <el-form-item label="自动同步资源">
              <el-switch v-model="form.syncMedia" />
            </el-form-item>
            <el-form-item label="自动同步课表">
              <el-switch v-model="form.syncSchedules" />
            </el-form-item>
            <el-form-item label="自动同步设备">
              <el-switch v-model="form.syncDevices" />
            </el-form-item>
            <el-form-item label="同步间隔(分钟)">
              <el-input-number v-model="form.syncInterval" :min="5" :max="1440" />
            </el-form-item>

            <el-divider content-position="left">自动化配置</el-divider>
            <el-form-item label="自动上传视频">
              <el-switch v-model="form.autoUpload" />
            </el-form-item>
            <el-form-item label="自动创建直播">
              <el-switch v-model="form.autoLive" />
            </el-form-item>
            <el-form-item label="自动录制">
              <el-switch v-model="form.autoRecord" />
            </el-form-item>

            <el-form-item>
              <el-button type="primary" @click="handleSave">保存配置</el-button>
              <el-button type="warning" @click="handleSyncNow">立即全量同步</el-button>
            </el-form-item>
          </el-form>
        </el-card>
      </el-tab-pane>

      <!-- 对接状态 -->
      <el-tab-pane label="对接状态" name="status">
        <el-row :gutter="20">
          <el-col :span="8">
            <el-card shadow="hover">
              <template #header><span>连接状态</span></template>
              <el-statistic :value="status.connected ? 1 : 0">
                <template #formatter>
                  <el-tag :type="status.connected ? 'success' : 'danger'" size="large">
                    {{ status.connected ? '已连接' : '未连接' }}
                  </el-tag>
                </template>
              </el-statistic>
              <p style="margin-top: 10px; color: #909399;">教师端地址: {{ status.apiUrl || '未配置' }}</p>
            </el-card>
          </el-col>
          <el-col :span="8">
            <el-card shadow="hover">
              <template #header><span>最后同步时间</span></template>
              <p style="font-size: 18px; font-weight: bold;">{{ status.lastSyncTime ? formatTime(status.lastSyncTime) : '从未同步' }}</p>
            </el-card>
          </el-col>
          <el-col :span="8">
            <el-card shadow="hover">
              <template #header><span>同步统计</span></template>
              <el-descriptions :column="1" border>
                <el-descriptions-item label="视频资源">{{ status.stats?.totalVideos || 0 }}</el-descriptions-item>
                <el-descriptions-item label="直播频道">{{ status.stats?.totalLiveChannels || 0 }}</el-descriptions-item>
                <el-descriptions-item label="录制任务">{{ status.stats?.totalRecordings || 0 }}</el-descriptions-item>
              </el-descriptions>
            </el-card>
          </el-col>
        </el-row>

        <el-card style="margin-top: 20px;">
          <template #header><span>详细统计</span></template>
          <el-row :gutter="20">
            <el-col :span="6">
              <el-statistic title="同步用户数" :value="status.stats?.syncedUsers || 0" />
            </el-col>
            <el-col :span="6">
              <el-statistic title="同步设备数" :value="status.stats?.syncedDevices || 0" />
            </el-col>
            <el-col :span="6">
              <el-statistic title="课件数量" :value="status.stats?.totalCourseware || 0" />
            </el-col>
            <el-col :span="6">
              <el-statistic title="总资源数" :value="(status.stats?.totalVideos || 0) + (status.stats?.totalCourseware || 0)" />
            </el-col>
          </el-row>
        </el-card>
      </el-tab-pane>

      <!-- 视频上传 -->
      <el-tab-pane label="视频上传" name="upload">
        <el-card>
          <template #header><span>教师端视频上传接口</span></template>
          <el-alert title="视频上传接口说明" type="info" :closable="false" style="margin-bottom: 20px;">
            <p><strong>单文件上传:</strong> POST /api/integration/upload/video</p>
            <p><strong>分片上传:</strong> POST /api/integration/upload/init → /upload/chunk → /upload/merge</p>
            <p><strong>参数:</strong> title, description, teacher_id, teacher_name, course_id, subject_id</p>
          </el-alert>

          <el-form :model="uploadForm" label-width="120px" style="max-width: 600px;">
            <el-form-item label="视频文件">
              <el-upload
                ref="uploadRef"
                :action="uploadUrl"
                :data="uploadData"
                :on-success="handleUploadSuccess"
                :on-error="handleUploadError"
                :before-upload="beforeUpload"
                :auto-upload="false"
              >
                <el-button type="primary">选择视频文件</el-button>
                <template #tip>
                  <div class="el-upload__tip">支持 mp4, avi, mov 格式，最大 2GB</div>
                </template>
              </el-upload>
            </el-form-item>
            <el-form-item label="视频标题">
              <el-input v-model="uploadForm.title" placeholder="请输入视频标题" />
            </el-form-item>
            <el-form-item label="教师姓名">
              <el-input v-model="uploadForm.teacher_name" placeholder="请输入教师姓名" />
            </el-form-item>
            <el-form-item label="课程ID">
              <el-input v-model="uploadForm.course_id" placeholder="请输入课程ID" />
            </el-form-item>
            <el-form-item>
              <el-button type="primary" @click="submitUpload">开始上传</el-button>
            </el-form-item>
          </el-form>
        </el-card>
      </el-tab-pane>

      <!-- 直播管理 -->
      <el-tab-pane label="直播管理" name="live">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>直播频道管理</span>
              <el-button type="primary" @click="showCreateLive = true">创建直播频道</el-button>
            </div>
          </template>

          <el-table :data="liveChannels" style="width: 100%">
            <el-table-column prop="name" label="频道名称" min-width="150" />
            <el-table-column prop="teacher_name" label="教师" width="120" />
            <el-table-column prop="status" label="状态" width="100">
              <template #default="{ row }">
                <el-tag :type="row.status === 'online' ? 'success' : 'info'">
                  {{ row.status === 'online' ? '直播中' : '未开播' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="viewer_count" label="观看人数" width="100" />
            <el-table-column label="操作" width="200">
              <template #default="{ row }">
                <el-button v-if="row.status === 'offline'" type="success" size="small" @click="startLive(row)">开始直播</el-button>
                <el-button v-if="row.status === 'online'" type="danger" size="small" @click="endLive(row)">结束直播</el-button>
                <el-button type="primary" size="small" @click="showStreamInfo(row)">推流地址</el-button>
              </template>
            </el-table-column>
          </el-table>
        </el-card>

        <!-- 创建直播频道对话框 -->
        <el-dialog v-model="showCreateLive" title="创建直播频道" width="500px">
          <el-form :model="liveForm" label-width="100px">
            <el-form-item label="频道名称">
              <el-input v-model="liveForm.name" placeholder="请输入频道名称" />
            </el-form-item>
            <el-form-item label="教师姓名">
              <el-input v-model="liveForm.teacher_name" placeholder="请输入教师姓名" />
            </el-form-item>
            <el-form-item label="课程ID">
              <el-input v-model="liveForm.course_id" placeholder="请输入课程ID" />
            </el-form-item>
            <el-form-item label="描述">
              <el-input v-model="liveForm.description" type="textarea" :rows="3" />
            </el-form-item>
          </el-form>
          <template #footer>
            <el-button @click="showCreateLive = false">取消</el-button>
            <el-button type="primary" @click="createLiveChannel">创建</el-button>
          </template>
        </el-dialog>

        <!-- 推流地址对话框 -->
        <el-dialog v-model="showStreamDialog" title="推流地址" width="600px">
          <el-descriptions :column="1" border>
            <el-descriptions-item label="频道名称">{{ currentChannel?.name }}</el-descriptions-item>
            <el-descriptions-item label="Stream Key">{{ currentChannel?.stream_key }}</el-descriptions-item>
            <el-descriptions-item label="RTMP地址">{{ currentChannel?.rtmp_url }}</el-descriptions-item>
            <el-descriptions-item label="HLS地址">{{ currentChannel?.hls_url }}</el-descriptions-item>
            <el-descriptions-item label="FLV地址">{{ currentChannel?.flv_url }}</el-descriptions-item>
          </el-descriptions>
          <el-alert title="使用说明" type="info" :closable="false" style="margin-top: 15px;">
            <p>在 OBS 或其他推流软件中配置:</p>
            <p>1. 服务器: RTMP地址</p>
            <p>2. 串流密钥: Stream Key</p>
          </el-alert>
        </el-dialog>
      </el-tab-pane>

      <!-- 录制管理 -->
      <el-tab-pane label="录制管理" name="recording">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>录制任务管理</span>
              <el-button type="primary" @click="showCreateRecording = true">创建录制任务</el-button>
            </div>
          </template>

          <el-table :data="recordingTasks" style="width: 100%">
            <el-table-column prop="title" label="任务名称" min-width="150" />
            <el-table-column prop="teacher_name" label="教师" width="120" />
            <el-table-column prop="status" label="状态" width="100">
              <template #default="{ row }">
                <el-tag :type="getStatusType(row.status)">
                  {{ getStatusText(row.status) }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="start_time" label="开始时间" width="180">
              <template #default="{ row }">{{ formatTime(row.start_time) }}</template>
            </el-table-column>
            <el-table-column label="操作" width="200">
              <template #default="{ row }">
                <el-button v-if="row.status === 'pending'" type="success" size="small" @click="startRecording(row)">开始录制</el-button>
                <el-button v-if="row.status === 'recording'" type="danger" size="small" @click="endRecording(row)">结束录制</el-button>
                <el-button type="primary" size="small" @click="importRecording(row)">导入文件</el-button>
              </template>
            </el-table-column>
          </el-table>
        </el-card>

        <!-- 创建录制任务对话框 -->
        <el-dialog v-model="showCreateRecording" title="创建录制任务" width="500px">
          <el-form :model="recordingForm" label-width="100px">
            <el-form-item label="任务名称">
              <el-input v-model="recordingForm.title" placeholder="请输入任务名称" />
            </el-form-item>
            <el-form-item label="教师姓名">
              <el-input v-model="recordingForm.teacher_name" placeholder="请输入教师姓名" />
            </el-form-item>
            <el-form-item label="开始时间">
              <el-date-picker v-model="recordingForm.start_time" type="datetime" placeholder="选择开始时间" style="width: 100%;" />
            </el-form-item>
            <el-form-item label="结束时间">
              <el-date-picker v-model="recordingForm.end_time" type="datetime" placeholder="选择结束时间" style="width: 100%;" />
            </el-form-item>
            <el-form-item label="描述">
              <el-input v-model="recordingForm.description" type="textarea" :rows="3" />
            </el-form-item>
          </el-form>
          <template #footer>
            <el-button @click="showCreateRecording = false">取消</el-button>
            <el-button type="primary" @click="createRecordingTask">创建</el-button>
          </template>
        </el-dialog>
      </el-tab-pane>

      <!-- 用户同步 -->
      <el-tab-pane label="用户同步" name="users">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>用户数据同步</span>
              <el-button type="primary" @click="showSyncUsers = true">导入用户</el-button>
            </div>
          </template>

          <el-alert title="用户同步说明" type="info" :closable="false" style="margin-bottom: 20px;">
            <p>从教师端导入用户数据，支持批量导入。重复用户（相同用户名或邮箱）将被跳过。</p>
          </el-alert>

          <el-input v-model="userSyncJson" type="textarea" :rows="10" placeholder='请输入用户JSON数据，格式: [{"username": "teacher1", "name": "张老师", "email": "teacher@example.com", "role": "teacher"}]' />
          <div style="margin-top: 15px;">
            <el-button type="primary" @click="syncUsers">同步用户</el-button>
            <el-button @click="loadUserTemplate">加载模板</el-button>
          </div>
        </el-card>
      </el-tab-pane>

      <!-- 课表同步 -->
      <el-tab-pane label="课表同步" name="schedule">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>课表数据同步</span>
              <el-button type="primary" @click="showSyncSchedule = true">导入课表</el-button>
            </div>
          </template>

          <el-alert title="课表同步说明" type="info" :closable="false" style="margin-bottom: 20px;">
            <p>从教师端导入课表数据，导入后可自动创建录制任务。</p>
          </el-alert>

          <el-input v-model="scheduleSyncJson" type="textarea" :rows="10" placeholder='请输入课表JSON数据，格式: [{"title": "高等数学", "teacher_name": "张老师", "start_time": "2026-09-17T08:00:00", "end_time": "2026-09-17T09:40:00", "auto_record": true}]' />
          <div style="margin-top: 15px;">
            <el-button type="primary" @click="syncSchedule">同步课表</el-button>
            <el-button @click="loadScheduleTemplate">加载模板</el-button>
          </div>
        </el-card>
      </el-tab-pane>

      <!-- 设备同步 -->
      <el-tab-pane label="设备同步" name="devices">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>设备数据同步</span>
              <el-button type="primary" @click="showSyncDevices = true">导入设备</el-button>
            </div>
          </template>

          <el-alert title="设备同步说明" type="info" :closable="false" style="margin-bottom: 20px;">
            <p>从教师端导入设备信息，包括摄像头、麦克风、编码器等。重复设备（相同device_id）将被跳过。</p>
          </el-alert>

          <el-input v-model="deviceSyncJson" type="textarea" :rows="10" placeholder='请输入设备JSON数据，格式: [{"name": "教室摄像头", "device_id": "cam001", "type": "camera", "ip": "192.168.1.100", "status": "online"}]' />
          <div style="margin-top: 15px;">
            <el-button type="primary" @click="syncDevices">同步设备</el-button>
            <el-button @click="loadDeviceTemplate">加载模板</el-button>
          </div>
        </el-card>
      </el-tab-pane>

      <!-- 同步日志 -->
      <el-tab-pane label="同步日志" name="logs">
        <el-card>
          <template #header>
            <div class="card-header">
              <span>同步日志</span>
              <el-button @click="loadLogs">刷新</el-button>
            </div>
          </template>

          <el-table :data="logs" style="width: 100%">
            <el-table-column prop="time" label="时间" width="180">
              <template #default="{ row }">{{ formatTime(row.time) }}</template>
            </el-table-column>
            <el-table-column prop="type" label="类型" width="150">
              <template #default="{ row }">
                <el-tag>{{ getTypeText(row.type) }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="status" label="状态" width="100">
              <template #default="{ row }">
                <el-tag :type="row.status === 'success' ? 'success' : 'danger'">
                  {{ row.status === 'success' ? '成功' : '失败' }}
                </el-tag>
              </template>
            </el-table-column>
            <el-table-column prop="message" label="消息" min-width="300" />
          </el-table>
        </el-card>
      </el-tab-pane>
    </el-tabs>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, computed } from 'vue'
import { ElMessage } from 'element-plus'
import api from '../api'

const activeTab = ref('config')

// 对接配置
const form = reactive({
  apiUrl: 'http://localhost:8080',
  apiKey: '',
  syncUsers: true,
  syncMedia: true,
  syncSchedules: true,
  syncDevices: false,
  syncInterval: 30,
  autoUpload: true,
  autoLive: true,
  autoRecord: true
})

// 对接状态
const status = ref({})

// 同步日志
const logs = ref([])

// 直播相关
const liveChannels = ref([])
const showCreateLive = ref(false)
const showStreamDialog = ref(false)
const currentChannel = ref(null)
const liveForm = reactive({ name: '', teacher_name: '', course_id: '', description: '' })

// 录制相关
const recordingTasks = ref([])
const showCreateRecording = ref(false)
const recordingForm = reactive({ title: '', teacher_name: '', start_time: '', end_time: '', description: '' })

// 上传相关
const uploadRef = ref(null)
const uploadForm = reactive({ title: '', teacher_name: '', course_id: '' })
const uploadUrl = computed(() => `${import.meta.env.VITE_API_BASE_URL || '/api'}/integration/upload/video`)
const uploadData = computed(() => ({
  title: uploadForm.title,
  teacher_name: uploadForm.teacher_name,
  course_id: uploadForm.course_id
}))

// 同步数据
const userSyncJson = ref('')
const scheduleSyncJson = ref('')
const deviceSyncJson = ref('')

// 加载数据
const loadData = async () => {
  try {
    const response = await api.get('/integration/config')
    Object.assign(form, response.data)
  } catch (error) { console.error('加载配置失败:', error) }

  try {
    const response = await api.get('/integration/status')
    status.value = response.data
  } catch (error) { console.error('加载状态失败:', error) }

  try {
    const response = await api.get('/integration/logs')
    logs.value = response.data
  } catch (error) { console.error('加载日志失败:', error) }

  try {
    const response = await api.get('/live/channels')
    liveChannels.value = response.data
  } catch (error) { console.error('加载直播频道失败:', error) }

  try {
    const response = await api.get('/recording/tasks')
    recordingTasks.value = response.data
  } catch (error) { console.error('加载录制任务失败:', error) }
}

// 保存配置
const handleSave = async () => {
  try {
    await api.post('/integration/config', form)
    ElMessage.success('保存成功')
    loadData()
  } catch (error) {
    ElMessage.error('保存失败: ' + (error.response?.data?.message || ''))
  }
}

// 测试连接
const handleTest = async () => {
  try {
    await api.post('/integration/test')
    ElMessage.success('连接测试成功')
    loadData()
  } catch (error) {
    ElMessage.error('连接测试失败: ' + (error.response?.data?.message || ''))
  }
}

// 全量同步
const handleSyncNow = async () => {
  try {
    await api.post('/integration/sync/all')
    ElMessage.success('全量同步已启动')
    loadData()
  } catch (error) {
    ElMessage.error('同步失败: ' + (error.response?.data?.message || ''))
  }
}

// 加载日志
const loadLogs = async () => {
  try {
    const response = await api.get('/integration/logs')
    logs.value = response.data
  } catch (error) { console.error('加载日志失败:', error) }
}

// 直播相关
const createLiveChannel = async () => {
  if (!liveForm.name) { ElMessage.warning('请输入频道名称'); return }
  try {
    await api.post('/integration/live/create', liveForm)
    ElMessage.success('直播频道创建成功')
    showCreateLive.value = false
    loadData()
  } catch (error) {
    ElMessage.error('创建失败: ' + (error.response?.data?.message || ''))
  }
}

const startLive = async (row) => {
  try {
    await api.post(`/integration/live/${row.id}/start`)
    ElMessage.success('直播已开始')
    loadData()
  } catch (error) {
    ElMessage.error('开始直播失败: ' + (error.response?.data?.message || ''))
  }
}

const endLive = async (row) => {
  try {
    await api.post(`/integration/live/${row.id}/end`)
    ElMessage.success('直播已结束')
    loadData()
  } catch (error) {
    ElMessage.error('结束直播失败: ' + (error.response?.data?.message || ''))
  }
}

const showStreamInfo = (row) => {
  currentChannel.value = row
  showStreamDialog.value = true
}

// 录制相关
const createRecordingTask = async () => {
  if (!recordingForm.title) { ElMessage.warning('请输入任务名称'); return }
  try {
    await api.post('/integration/recording/create', recordingForm)
    ElMessage.success('录制任务创建成功')
    showCreateRecording.value = false
    loadData()
  } catch (error) {
    ElMessage.error('创建失败: ' + (error.response?.data?.message || ''))
  }
}

const startRecording = async (row) => {
  try {
    await api.post(`/integration/recording/${row.id}/start`)
    ElMessage.success('录制已开始')
    loadData()
  } catch (error) {
    ElMessage.error('开始录制失败: ' + (error.response?.data?.message || ''))
  }
}

const endRecording = async (row) => {
  try {
    await api.post(`/integration/recording/${row.id}/end`)
    ElMessage.success('录制已结束')
    loadData()
  } catch (error) {
    ElMessage.error('结束录制失败: ' + (error.response?.data?.message || ''))
  }
}

const importRecording = (row) => {
  ElMessage.info('请在上传标签页上传录制文件')
}

// 上传相关
const beforeUpload = (file) => {
  const isVideo = file.type.startsWith('video/')
  if (!isVideo) {
    ElMessage.error('只能上传视频文件!')
    return false
  }
  const isLt2G = file.size / 1024 / 1024 < 2048
  if (!isLt2G) {
    ElMessage.error('视频大小不能超过 2GB!')
    return false
  }
  return true
}

const submitUpload = () => {
  if (!uploadForm.title) {
    ElMessage.warning('请输入视频标题')
    return
  }
  uploadRef.value?.submit()
}

const handleUploadSuccess = (response) => {
  ElMessage.success('视频上传成功')
  loadData()
}

const handleUploadError = (error) => {
  ElMessage.error('视频上传失败')
}

// 用户同步
const syncUsers = async () => {
  if (!userSyncJson.value) { ElMessage.warning('请输入用户数据'); return }
  try {
    const users = JSON.parse(userSyncJson.value)
    await api.post('/integration/sync/users', { users })
    ElMessage.success('用户同步成功')
    userSyncJson.value = ''
    loadData()
  } catch (error) {
    ElMessage.error('用户同步失败: ' + (error.response?.data?.message || error.message))
  }
}

const loadUserTemplate = () => {
  userSyncJson.value = JSON.stringify([
    { username: 'teacher1', name: '张老师', email: 'teacher1@example.com', role: 'teacher', password: '123456' },
    { username: 'teacher2', name: '李老师', email: 'teacher2@example.com', role: 'teacher', password: '123456' }
  ], null, 2)
}

// 课表同步
const syncSchedule = async () => {
  if (!scheduleSyncJson.value) { ElMessage.warning('请输入课表数据'); return }
  try {
    const schedules = JSON.parse(scheduleSyncJson.value)
    await api.post('/integration/sync/schedule', { schedules })
    ElMessage.success('课表同步成功')
    scheduleSyncJson.value = ''
    loadData()
  } catch (error) {
    ElMessage.error('课表同步失败: ' + (error.response?.data?.message || error.message))
  }
}

const loadScheduleTemplate = () => {
  scheduleSyncJson.value = JSON.stringify([
    { title: '高等数学', teacher_name: '张老师', start_time: '2026-09-17T08:00:00', end_time: '2026-09-17T09:40:00', auto_record: true },
    { title: '线性代数', teacher_name: '李老师', start_time: '2026-09-17T10:00:00', end_time: '2026-09-17T11:40:00', auto_record: true }
  ], null, 2)
}

// 设备同步
const syncDevices = async () => {
  if (!deviceSyncJson.value) { ElMessage.warning('请输入设备数据'); return }
  try {
    const devices = JSON.parse(deviceSyncJson.value)
    await api.post('/integration/sync/devices', { devices })
    ElMessage.success('设备同步成功')
    deviceSyncJson.value = ''
    loadData()
  } catch (error) {
    ElMessage.error('设备同步失败: ' + (error.response?.data?.message || error.message))
  }
}

const loadDeviceTemplate = () => {
  deviceSyncJson.value = JSON.stringify([
    { name: '教室摄像头', device_id: 'cam001', type: 'camera', ip: '192.168.1.100', status: 'online' },
    { name: '教室麦克风', device_id: 'mic001', type: 'microphone', ip: '192.168.1.101', status: 'online' }
  ], null, 2)
}

// 工具函数
const formatTime = (time) => {
  if (!time) return '-'
  return new Date(time).toLocaleString('zh-CN')
}

const getStatusType = (status) => {
  const map = { pending: 'info', recording: 'success', completed: 'primary', failed: 'danger' }
  return map[status] || 'info'
}

const getStatusText = (status) => {
  const map = { pending: '待录制', recording: '录制中', completed: '已完成', failed: '失败' }
  return map[status] || status
}

const getTypeText = (type) => {
  const map = {
    video_upload: '视频上传',
    live_create: '创建直播',
    live_start: '开始直播',
    live_end: '结束直播',
    recording_create: '创建录制',
    recording_start: '开始录制',
    recording_end: '结束录制',
    recording_import: '导入录制',
    user_sync: '用户同步',
    courseware_upload: '课件上传',
    schedule_sync: '课表同步',
    device_sync: '设备同步',
    full_sync: '全量同步'
  }
  return map[type] || type
}

onMounted(() => { loadData() })
</script>

<style scoped>
.card-header { display: flex; justify-content: space-between; align-items: center; }
.el-upload__tip { margin-top: 10px; color: #909399; font-size: 12px; }
</style>
