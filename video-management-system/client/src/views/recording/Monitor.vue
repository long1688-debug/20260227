<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>录制监控</span><el-button @click="loadData"><el-icon><Refresh /></el-icon> 刷新</el-button></div></template>
      <el-row :gutter="20" style="margin-bottom: 20px;">
        <el-col :span="6"><el-statistic title="录制中" :value="stats.recording" /></el-col>
        <el-col :span="6"><el-statistic title="今日完成" :value="stats.todayCompleted" /></el-col>
        <el-col :span="6"><el-statistic title="总录制时长" :value="stats.totalDuration" suffix="分钟" /></el-col>
        <el-col :span="6"><el-statistic title="异常录制" :value="stats.errors" /></el-col>
      </el-row>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="title" label="任务名称" min-width="200" /><el-table-column prop="channel_name" label="频道" width="150" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="getStatusType(row.status)">{{ row.status }}</el-tag></template></el-table-column><el-table-column prop="duration" label="已录时长" width="120" /><el-table-column prop="file_size" label="文件大小" width="120" /><el-table-column prop="disk_usage" label="磁盘使用" width="120" /><el-table-column prop="start_time" label="开始时间" width="180" />
      </el-table>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import api from '../../api'

const loading = ref(false), tableData = ref([])
const stats = reactive({ recording: 0, todayCompleted: 0, totalDuration: 0, errors: 0 })

const getStatusType = (status) => { const map = { recording: 'warning', completed: 'success', error: 'danger', stopped: 'info' }; return map[status] || 'info' }

const loadData = async () => {
  loading.value = true
  try {
    const response = await api.get('/recording/monitor')
    tableData.value = response.data.list
    stats.recording = response.data.stats?.recording || 0
    stats.todayCompleted = response.data.stats?.todayCompleted || 0
    stats.totalDuration = response.data.stats?.totalDuration || 0
    stats.errors = response.data.stats?.errors || 0
  } catch (error) { console.error('加载数据失败:', error) }
  finally { loading.value = false }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
