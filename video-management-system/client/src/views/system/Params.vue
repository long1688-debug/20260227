<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>系统参数配置</span></div></template>
      <el-form :model="form" label-width="150px" style="max-width: 600px;">
        <el-form-item label="系统名称"><el-input v-model="form.systemName" /></el-form-item>
        <el-form-item label="系统版本"><el-input v-model="form.systemVersion" disabled /></el-form-item>
        <el-form-item label="存储路径"><el-input v-model="form.storagePath" /></el-form-item>
        <el-form-item label="最大上传大小(MB)"><el-input-number v-model="form.maxUploadSize" :min="1" :max="1024" /></el-form-item>
        <el-form-item label="转码并发数"><el-input-number v-model="form.transcodeConcurrency" :min="1" :max="10" /></el-form-item>
        <el-form-item label="自动清理天数"><el-input-number v-model="form.autoCleanDays" :min="1" :max="365" /></el-form-item>
        <el-form-item label="启用录制"><el-switch v-model="form.enableRecording" /></el-form-item>
        <el-form-item label="启用直播"><el-switch v-model="form.enableLive" /></el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleSave">保存配置</el-button>
        </el-form-item>
      </el-form>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import api from '../../api'

const form = reactive({ systemName: '', systemVersion: '1.0.0', storagePath: '/data/media', maxUploadSize: 500, transcodeConcurrency: 3, autoCleanDays: 30, enableRecording: true, enableLive: true })

const loadData = async () => {
  try { const response = await api.get('/system/params'); Object.assign(form, response.data) }
  catch (error) { console.error('加载参数失败:', error) }
}

const handleSave = async () => {
  try { await api.post('/system/params', form); ElMessage.success('保存成功'); loadData() }
  catch (error) { console.error('保存失败:', error) }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
