<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>直播监控</span><el-button @click="loadData"><el-icon><Refresh /></el-icon> 刷新</el-button></div></template>
      <el-row :gutter="20" style="margin-bottom: 20px;">
        <el-col :span="6"><el-statistic title="在线频道数" :value="stats.onlineChannels" /></el-col>
        <el-col :span="6"><el-statistic title="总观看人数" :value="stats.totalViewers" /></el-col>
        <el-col :span="6"><el-statistic title="今日开播" :value="stats.todayLive" /></el-col>
        <el-col :span="6"><el-statistic title="异常频道" :value="stats.errorChannels" /></el-col>
      </el-row>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="name" label="频道名称" min-width="150" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="getStatusType(row.status)">{{ row.status }}</el-tag></template></el-table-column><el-table-column prop="stream_status" label="推流状态" width="100"><template #default="{ row }"><el-tag :type="row.stream_status === 'active' ? 'success' : 'info'">{{ row.stream_status === 'active' ? '正常' : '无信号' }}</el-tag></template></el-table-column><el-table-column prop="viewer_count" label="观看人数" width="100" /><el-table-column prop="bitrate" label="码率(kbps)" width="100" /><el-table-column prop="resolution" label="分辨率" width="120" /><el-table-column prop="duration" label="已播时长" width="120" /><el-table-column prop="created_at" label="创建时间" width="180" />
      </el-table>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import api from '../../api'

const loading = ref(false), tableData = ref([])
const stats = reactive({ onlineChannels: 0, totalViewers: 0, todayLive: 0, errorChannels: 0 })

const getStatusType = (status) => { const map = { online: 'success', offline: 'info', maintenance: 'warning' }; return map[status] || 'info' }

const loadData = async () => {
  loading.value = true
  try {
    const response = await api.get('/live/monitor')
    tableData.value = response.data.list
    stats.onlineChannels = response.data.stats?.onlineChannels || 0
    stats.totalViewers = response.data.stats?.totalViewers || 0
    stats.todayLive = response.data.stats?.todayLive || 0
    stats.errorChannels = response.data.stats?.errorChannels || 0
  } catch (error) { console.error('加载数据失败:', error) }
  finally { loading.value = false }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
