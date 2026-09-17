<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>设备管理</span><el-button type="primary" @click="handleAdd"><el-icon><Plus /></el-icon> 新增设备</el-button></div></template>
      <el-form :inline="true" :model="searchForm" class="search-form">
        <el-form-item label="关键词"><el-input v-model="searchForm.keyword" placeholder="请输入关键词" clearable /></el-form-item>
        <el-form-item label="状态">
          <el-select v-model="searchForm.status" placeholder="请选择状态" clearable>
            <el-option label="在线" value="online" /><el-option label="离线" value="offline" /><el-option label="故障" value="error" />
          </el-select>
        </el-form-item>
        <el-form-item><el-button type="primary" @click="loadData">查询</el-button><el-button @click="resetSearch">重置</el-button></el-form-item>
      </el-form>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="name" label="设备名称" min-width="200" /><el-table-column prop="type" label="设备类型" width="120" /><el-table-column prop="room_name" label="所在教室" width="150" /><el-table-column prop="ip_address" label="IP地址" width="150" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="getStatusType(row.status)">{{ row.status }}</el-tag></template></el-table-column><el-table-column prop="created_at" label="创建时间" width="180" /><el-table-column label="操作" width="200" fixed="right"><template #default="{ row }"><el-button size="small" @click="handleEdit(row)">编辑</el-button><el-button size="small" type="danger" @click="handleDelete(row)">删除</el-button></template></el-table-column>
      </el-table>
      <el-pagination v-model:current-page="pagination.page" v-model:page-size="pagination.pageSize" :total="pagination.total" :page-sizes="[10, 20, 50, 100]" layout="total, sizes, prev, pager, next, jumper" @size-change="loadData" @current-change="loadData" style="margin-top: 20px; justify-content: flex-end;" />
    </el-card>
    <el-dialog v-model="showDialog" :title="isEdit ? '编辑设备' : '新增设备'" width="600px">
      <el-form :model="form" label-width="100px">
        <el-form-item label="设备名称"><el-input v-model="form.name" /></el-form-item>
        <el-form-item label="设备类型"><el-select v-model="form.type"><el-option label="摄像机" value="camera" /><el-option label="编码器" value="encoder" /><el-option label="麦克风" value="microphone" /><el-option label="显示器" value="display" /></el-select></el-form-item>
        <el-form-item label="所在教室"><el-input v-model="form.room_id" /></el-form-item>
        <el-form-item label="IP地址"><el-input v-model="form.ip_address" /></el-form-item>
        <el-form-item label="描述"><el-input v-model="form.description" type="textarea" :rows="3" /></el-form-item>
        <el-form-item label="状态"><el-select v-model="form.status"><el-option label="在线" value="online" /><el-option label="离线" value="offline" /><el-option label="故障" value="error" /></el-select></el-form-item>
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
const form = reactive({ id: null, name: '', type: 'camera', room_id: '', ip_address: '', description: '', status: 'offline' })

const getStatusType = (status) => { const map = { online: 'success', offline: 'info', error: 'danger' }; return map[status] || 'info' }

const loadData = async () => { loading.value = true; try { const response = await api.get('/education/devices', { params: { page: pagination.page, pageSize: pagination.pageSize, ...searchForm } }); tableData.value = response.data.list; pagination.total = response.data.total } catch (error) { console.error('加载数据失败:', error) } finally { loading.value = false } }
const resetSearch = () => { searchForm.keyword = ''; searchForm.status = ''; pagination.page = 1; loadData() }
const handleAdd = () => { isEdit.value = false; Object.assign(form, { id: null, name: '', type: 'camera', room_id: '', ip_address: '', description: '', status: 'offline' }); showDialog.value = true }
const handleEdit = (row) => { isEdit.value = true; Object.assign(form, row); showDialog.value = true }
const handleSave = async () => { if (!form.name) { ElMessage.warning('请输入设备名称'); return } try { if (isEdit.value) { await api.put(`/education/devices/${form.id}`, form); ElMessage.success('更新成功') } else { await api.post('/education/devices', form); ElMessage.success('创建成功') } showDialog.value = false; loadData() } catch (error) { console.error('保存失败:', error) } }
const handleDelete = async (row) => { try { await ElMessageBox.confirm('确定要删除该设备吗？', '提示', { type: 'warning' }); await api.delete(`/education/devices/${row.id}`); ElMessage.success('删除成功'); loadData() } catch (error) { if (error !== 'cancel') console.error('删除失败:', error) } }

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; } .search-form { margin-bottom: 20px; }</style>
