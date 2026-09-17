<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>录制任务管理</span><el-button type="primary" @click="handleAdd"><el-icon><Plus /></el-icon> 新增任务</el-button></div></template>
      <el-form :inline="true" :model="searchForm" class="search-form">
        <el-form-item label="关键词"><el-input v-model="searchForm.keyword" placeholder="请输入关键词" clearable /></el-form-item>
        <el-form-item label="状态">
          <el-select v-model="searchForm.status" placeholder="请选择状态" clearable>
            <el-option label="待录制" value="pending" /><el-option label="录制中" value="recording" /><el-option label="已完成" value="completed" /><el-option label="已取消" value="cancelled" />
          </el-select>
        </el-form-item>
        <el-form-item><el-button type="primary" @click="loadData">查询</el-button><el-button @click="resetSearch">重置</el-button></el-form-item>
      </el-form>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="title" label="任务名称" min-width="200" /><el-table-column prop="channel_name" label="频道" width="150" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="getStatusType(row.status)">{{ row.status }}</el-tag></template></el-table-column><el-table-column prop="start_time" label="开始时间" width="180" /><el-table-column prop="end_time" label="结束时间" width="180" /><el-table-column prop="file_size" label="文件大小" width="120" /><el-table-column label="操作" width="200" fixed="right"><template #default="{ row }"><el-button size="small" @click="handleEdit(row)">编辑</el-button><el-button size="small" type="success" @click="handleStart(row)" v-if="row.status === 'pending'">开始</el-button><el-button size="small" type="danger" @click="handleDelete(row)">删除</el-button></template></el-table-column>
      </el-table>
      <el-pagination v-model:current-page="pagination.page" v-model:page-size="pagination.pageSize" :total="pagination.total" :page-sizes="[10, 20, 50, 100]" layout="total, sizes, prev, pager, next, jumper" @size-change="loadData" @current-change="loadData" style="margin-top: 20px; justify-content: flex-end;" />
    </el-card>
    <el-dialog v-model="showDialog" :title="isEdit ? '编辑任务' : '新增任务'" width="600px">
      <el-form :model="form" label-width="100px">
        <el-form-item label="任务名称"><el-input v-model="form.title" /></el-form-item>
        <el-form-item label="频道"><el-input v-model="form.channel_id" /></el-form-item>
        <el-form-item label="开始时间"><el-date-picker v-model="form.start_time" type="datetime" /></el-form-item>
        <el-form-item label="结束时间"><el-date-picker v-model="form.end_time" type="datetime" /></el-form-item>
        <el-form-item label="描述"><el-input v-model="form.description" type="textarea" :rows="3" /></el-form-item>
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
const searchForm = reactive({ keyword: '', status: '' })
const pagination = reactive({ page: 1, pageSize: 20, total: 0 })
const form = reactive({ id: null, title: '', channel_id: '', start_time: '', end_time: '', description: '' })

const getStatusType = (status) => { const map = { pending: 'info', recording: 'warning', completed: 'success', cancelled: 'danger' }; return map[status] || 'info' }

const loadData = async () => {
  loading.value = true
  try { const response = await api.get('/recording/tasks', { params: { page: pagination.page, pageSize: pagination.pageSize, ...searchForm } }); tableData.value = response.data.list; pagination.total = response.data.total }
  catch (error) { console.error('加载数据失败:', error) }
  finally { loading.value = false }
}

const resetSearch = () => { searchForm.keyword = ''; searchForm.status = ''; pagination.page = 1; loadData() }
const handleAdd = () => { isEdit.value = false; Object.assign(form, { id: null, title: '', channel_id: '', start_time: '', end_time: '', description: '' }); showDialog.value = true }
const handleEdit = (row) => { isEdit.value = true; Object.assign(form, row); showDialog.value = true }

const handleSave = async () => {
  if (!form.title) { ElMessage.warning('请输入任务名称'); return }
  try {
    if (isEdit.value) { await api.put(`/recording/tasks/${form.id}`, form); ElMessage.success('更新成功') }
    else { await api.post('/recording/tasks', form); ElMessage.success('创建成功') }
    showDialog.value = false; loadData()
  } catch (error) { console.error('保存失败:', error) }
}

const handleStart = async (row) => {
  try { await api.post(`/recording/tasks/${row.id}/start`); ElMessage.success('开始录制'); loadData() }
  catch (error) { console.error('开始录制失败:', error) }
}

const handleDelete = async (row) => {
  try { await ElMessageBox.confirm('确定要删除该任务吗？', '提示', { type: 'warning' }); await api.delete(`/recording/tasks/${row.id}`); ElMessage.success('删除成功'); loadData() }
  catch (error) { if (error !== 'cancel') console.error('删除失败:', error) }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; } .search-form { margin-bottom: 20px; }</style>
