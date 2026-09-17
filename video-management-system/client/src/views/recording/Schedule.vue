<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>录制计划管理</span><el-button type="primary" @click="handleAdd"><el-icon><Plus /></el-icon> 新增计划</el-button></div></template>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="title" label="计划名称" min-width="200" /><el-table-column prop="channel_name" label="频道" width="150" /><el-table-column prop="schedule_type" label="计划类型" width="120" /><el-table-column prop="start_time" label="开始时间" width="180" /><el-table-column prop="end_time" label="结束时间" width="180" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="row.status === 'active' ? 'success' : 'info'">{{ row.status === 'active' ? '启用' : '禁用' }}</el-tag></template></el-table-column><el-table-column label="操作" width="200" fixed="right"><template #default="{ row }"><el-button size="small" @click="handleEdit(row)">编辑</el-button><el-button size="small" type="danger" @click="handleDelete(row)">删除</el-button></template></el-table-column>
      </el-table>
    </el-card>
    <el-dialog v-model="showDialog" :title="isEdit ? '编辑计划' : '新增计划'" width="600px">
      <el-form :model="form" label-width="100px">
        <el-form-item label="计划名称"><el-input v-model="form.title" /></el-form-item>
        <el-form-item label="频道"><el-input v-model="form.channel_id" /></el-form-item>
        <el-form-item label="计划类型"><el-select v-model="form.schedule_type"><el-option label="单次" value="once" /><el-option label="每天" value="daily" /><el-option label="每周" value="weekly" /></el-select></el-form-item>
        <el-form-item label="开始时间"><el-date-picker v-model="form.start_time" type="datetime" /></el-form-item>
        <el-form-item label="结束时间"><el-date-picker v-model="form.end_time" type="datetime" /></el-form-item>
        <el-form-item label="状态"><el-select v-model="form.status"><el-option label="启用" value="active" /><el-option label="禁用" value="inactive" /></el-select></el-form-item>
      </el-form>
      <template #footer><el-button @click="showDialog = false">取消</el-button><el-button type="primary" @click="handleSave">保存</el-button></template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import api from '../../api'

const loading = ref(false), tableData = ref([]), showDialog = ref(false), isEdit = ref(false)
const form = reactive({ id: null, title: '', channel_id: '', schedule_type: 'once', start_time: '', end_time: '', status: 'active' })

const loadData = async () => { loading.value = true; try { const response = await api.get('/recording/schedule'); tableData.value = response.data } catch (error) { console.error('加载数据失败:', error) } finally { loading.value = false } }
const handleAdd = () => { isEdit.value = false; Object.assign(form, { id: null, title: '', channel_id: '', schedule_type: 'once', start_time: '', end_time: '', status: 'active' }); showDialog.value = true }
const handleEdit = (row) => { isEdit.value = true; Object.assign(form, row); showDialog.value = true }
const handleSave = async () => { if (!form.title) { ElMessage.warning('请输入计划名称'); return } try { if (isEdit.value) { await api.put(`/recording/schedule/${form.id}`, form); ElMessage.success('更新成功') } else { await api.post('/recording/schedule', form); ElMessage.success('创建成功') } showDialog.value = false; loadData() } catch (error) { console.error('保存失败:', error) } }
const handleDelete = async (row) => { try { await ElMessageBox.confirm('确定要删除该计划吗？', '提示', { type: 'warning' }); await api.delete(`/recording/schedule/${row.id}`); ElMessage.success('删除成功'); loadData() } catch (error) { if (error !== 'cancel') console.error('删除失败:', error) } }

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
