<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>系统信息</span></div></template>
      <el-descriptions :column="2" border>
        <el-descriptions-item label="系统名称">{{ info.systemName }}</el-descriptions-item>
        <el-descriptions-item label="系统版本">{{ info.systemVersion }}</el-descriptions-item>
        <el-descriptions-item label="服务器地址">{{ info.serverUrl }}</el-descriptions-item>
        <el-descriptions-item label="数据库类型">{{ info.databaseType }}</el-descriptions-item>
        <el-descriptions-item label="Node.js版本">{{ info.nodeVersion }}</el-descriptions-item>
        <el-descriptions-item label="运行时间">{{ info.uptime }}</el-descriptions-item>
        <el-descriptions-item label="CPU使用率">{{ info.cpuUsage }}</el-descriptions-item>
        <el-descriptions-item label="内存使用">{{ info.memoryUsage }}</el-descriptions-item>
        <el-descriptions-item label="磁盘使用">{{ info.diskUsage }}</el-descriptions-item>
        <el-descriptions-item label="媒体文件数">{{ info.mediaCount }}</el-descriptions-item>
        <el-descriptions-item label="总存储空间">{{ info.totalStorage }}</el-descriptions-item>
        <el-descriptions-item label="已用存储空间">{{ info.usedStorage }}</el-descriptions-item>
      </el-descriptions>
      <div style="margin-top: 20px;">
        <el-button @click="loadData"><el-icon><Refresh /></el-icon> 刷新</el-button>
      </div>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import api from '../../api'

const info = reactive({ systemName: '视频管理系统', systemVersion: '1.0.0', serverUrl: 'http://localhost:3000', databaseType: 'JSON文件数据库', nodeVersion: '', uptime: '', cpuUsage: '', memoryUsage: '', diskUsage: '', mediaCount: 0, totalStorage: '', usedStorage: '' })

const loadData = async () => {
  try { const response = await api.get('/system/product-info'); Object.assign(info, response.data) }
  catch (error) { console.error('加载系统信息失败:', error) }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
