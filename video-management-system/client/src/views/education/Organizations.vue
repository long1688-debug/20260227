<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>组织机构管理</span><el-button type="primary" @click="handleAdd"><el-icon><Plus /></el-icon> 新增机构</el-button></div></template>
      <el-table :data="tableData" v-loading="loading" style="width: 100%">
        <el-table-column prop="id" label="ID" width="80" /><el-table-column prop="name" label="机构名称" min-width="200" /><el-table-column prop="code" label="机构编码" width="150" /><el-table-column prop="parent_name" label="上级机构" width="150" /><el-table-column prop="status" label="状态" width="100"><template #default="{ row }"><el-tag :type="row.status === 'active' ? 'success' : 'danger'">{{ row.status === 'active' ? '启用' : '禁用' }}</el-tag></template></el-table-column><el-table-column prop="created_at" label="创建时间" width="180" /><el-table-column label="操作" width="200" fixed="right"><template #default="{ row }"><el-button size="small" @click="handleEdit(row)">编辑</el-button><el-button size="small" type="danger" @click="handleDelete(row)">删除</el-button></template></el-table-column>
      </el-table>
    </el-card>
    <el-dialog v-model="showDialog" :title="isEdit ? '编辑机构' : '新增机构'" width="600px">
      <el-form :model="form" label-width="100px">
        <el-form-item label="机构名称"><el-input v-model="form.name" /></el-form-item>
        <el-form-item label="机构编码"><el-input v-model="form.code" /></el-form-item>
        <el-form-item label="上级机构"><el-input v-model="form.parent_id" /></el-form-item>
        <el-form-item label="描述"><el-input v-model="form.description" type="textarea" :rows="3" /></el-form-item>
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
const form = reactive({ id: null, name: '', code: '', parent_id: '', description: '', status: 'active' })

const loadData = async () => { loading.value = true; try { const response = await api.get('/education/organizations'); tableData.value = response.data } catch (error) { console.error('加载数据失败:', error) } finally { loading.value = false } }
const handleAdd = () => { isEdit.value = false; Object.assign(form, { id: null, name: '', code: '', parent_id: '', description: '', status: 'active' }); showDialog.value = true }
const handleEdit = (row) => { isEdit.value = true; Object.assign(form, row); showDialog.value = true }
const handleSave = async () => { if (!form.name) { ElMessage.warning('请输入机构名称'); return } try { if (isEdit.value) { await api.put(`/education/organizations/${form.id}`, form); ElMessage.success('更新成功') } else { await api.post('/education/organizations', form); ElMessage.success('创建成功') } showDialog.value = false; loadData() } catch (error) { console.error('保存失败:', error) } }
const handleDelete = async (row) => { try { await ElMessageBox.confirm('确定要删除该机构吗？', '提示', { type: 'warning' }); await api.delete(`/education/organizations/${row.id}`); ElMessage.success('删除成功'); loadData() } catch (error) { if (error !== 'cancel') console.error('删除失败:', error) } }

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
