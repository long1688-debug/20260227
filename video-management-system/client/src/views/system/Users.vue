<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>用户管理</span><el-button type="primary" @click="handleAdd"><el-icon><Plus /></el-icon> 新增用户</el-button></div></template>
      <el-form :inline="true" :model="searchForm" class="search-form">
        <el-form-item label="关键词"><el-input v-model="searchForm.keyword" placeholder="请输入用户名/姓名" clearable /></el-form-item>
        <el-form-item label="角色">
          <el-select v-model="searchForm.role" placeholder="请选择角色" clearable>
            <el-option label="管理员" value="admin" /><el-option label="教师" value="teacher" /><el-option label="学生" value="student" />
          </el-select>
        </el-form-item>
        <el-form-item><el-button type="primary" @click="loadData">查询</el-button><el-button @click="resetSearch">重置</el-button></el-form-item>
      </el-form>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="username" label="用户名" width="150" /><el-table-column prop="real_name" label="姓名" width="150" /><el-table-column prop="role" label="角色" width="100"><template #default="{ row }"><el-tag :type="getRoleType(row.role)">{{ row.role }}</el-tag></template></el-table-column><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="row.status === 'active' ? 'success' : 'danger'">{{ row.status === 'active' ? '启用' : '禁用' }}</el-tag></template></el-table-column><el-table-column prop="created_at" label="创建时间" width="180" /><el-table-column label="操作" width="200" fixed="right"><template #default="{ row }"><el-button size="small" @click="handleEdit(row)">编辑</el-button><el-button size="small" type="danger" @click="handleDelete(row)">删除</el-button></template></el-table-column>
      </el-table>
      <el-pagination v-model:current-page="pagination.page" v-model:page-size="pagination.pageSize" :total="pagination.total" :page-sizes="[10, 20, 50, 100]" layout="total, sizes, prev, pager, next, jumper" @size-change="loadData" @current-change="loadData" style="margin-top: 20px; justify-content: flex-end;" />
    </el-card>
    <el-dialog v-model="showDialog" :title="isEdit ? '编辑用户' : '新增用户'" width="600px">
      <el-form :model="form" label-width="100px">
        <el-form-item label="用户名"><el-input v-model="form.username" :disabled="isEdit" /></el-form-item>
        <el-form-item label="姓名"><el-input v-model="form.real_name" /></el-form-item>
        <el-form-item label="密码" v-if="!isEdit"><el-input v-model="form.password" type="password" show-password /></el-form-item>
        <el-form-item label="角色"><el-select v-model="form.role"><el-option label="管理员" value="admin" /><el-option label="教师" value="teacher" /><el-option label="学生" value="student" /></el-select></el-form-item>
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
const searchForm = reactive({ keyword: '', role: '' })
const pagination = reactive({ page: 1, pageSize: 20, total: 0 })
const form = reactive({ id: null, username: '', real_name: '', password: '', role: 'teacher', status: 'active' })

const getRoleType = (role) => { const map = { admin: 'danger', teacher: 'warning', student: 'info' }; return map[role] || 'info' }

const loadData = async () => { loading.value = true; try { const response = await api.get('/system/users', { params: { page: pagination.page, pageSize: pagination.pageSize, ...searchForm } }); tableData.value = response.data.list; pagination.total = response.data.total } catch (error) { console.error('加载数据失败:', error) } finally { loading.value = false } }
const resetSearch = () => { searchForm.keyword = ''; searchForm.role = ''; pagination.page = 1; loadData() }
const handleAdd = () => { isEdit.value = false; Object.assign(form, { id: null, username: '', real_name: '', password: '', role: 'teacher', status: 'active' }); showDialog.value = true }
const handleEdit = (row) => { isEdit.value = true; Object.assign(form, row); showDialog.value = true }
const handleSave = async () => { if (!form.username) { ElMessage.warning('请输入用户名'); return } try { if (isEdit.value) { await api.put(`/system/users/${form.id}`, form); ElMessage.success('更新成功') } else { await api.post('/system/users', form); ElMessage.success('创建成功') } showDialog.value = false; loadData() } catch (error) { console.error('保存失败:', error) } }
const handleDelete = async (row) => { try { await ElMessageBox.confirm('确定要删除该用户吗？', '提示', { type: 'warning' }); await api.delete(`/system/users/${row.id}`); ElMessage.success('删除成功'); loadData() } catch (error) { if (error !== 'cancel') console.error('删除失败:', error) } }

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; } .search-form { margin-bottom: 20px; }</style>
