<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>转码监控</span><el-button @click="loadData"><el-icon><Refresh /></el-icon> 刷新</el-button></div></template>
      <el-row :gutter="20" style="margin-bottom: 20px;">
        <el-col :span="6"><el-statistic title="转码中" :value="stats.transcoding" /></el-col>
        <el-col :span="6"><el-statistic title="已完成" :value="stats.completed" /></el-col>
        <el-col :span="6"><el-statistic title="失败" :value="stats.failed" /></el-col>
        <el-col :span="6"><el-statistic title="等待中" :value="stats.pending" /></el-col>
      </el-row>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="media_name" label="资源名称" min-width="150" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="getStatusType(row.status)">{{ row.status }}</el-tag></template></el-table-column><el-table-column prop="progress" label="进度" width="150"><template #default="{ row }"><el-progress :percentage="row.progress" :status="row.status === 'failed' ? 'exception' : undefined" /></template></el-table-column><el-table-column prop="format" label="输出格式" width="100" /><el-table-column prop="started_at" label="开始时间" width="180" /><el-table-column prop="estimated_time" label="预计剩余" width="120" />
      </el-table>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import api from '../../api'

const loading = ref(false), tableData = ref([])
const stats = reactive({ transcoding: 0, completed: 0, failed: 0, pending: 0 })

const getStatusType = (status) => { const map = { transcoding: 'warning', completed: 'success', failed: 'danger', pending: 'info' }; return map[status] || 'info' }

const loadData = async () => {
  loading.value = true
  try {
    const response = await api.get('/media/transcode-monitor')
    tableData.value = response.data.list
    stats.transcoding = response.data.stats?.transcoding || 0
    stats.completed = response.data.stats?.completed || 0
    stats.failed = response.data.stats?.failed || 0
    stats.pending = response.data.stats?.pending || 0
  } catch (error) { console.error('加载数据失败:', error) }
  finally { loading.value = false }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
