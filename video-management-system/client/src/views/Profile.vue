<template>
  <div class="page-container">
    <el-card>
      <template #header><div class="card-header"><span>个人信息</span></div></template>
      <el-form :model="form" label-width="100px" style="max-width: 500px;">
        <el-form-item label="用户名"><el-input v-model="form.username" disabled /></el-form-item>
        <el-form-item label="姓名"><el-input v-model="form.name" /></el-form-item>
        <el-form-item label="邮箱"><el-input v-model="form.email" /></el-form-item>
        <el-form-item label="手机号"><el-input v-model="form.phone" /></el-form-item>
        <el-form-item label="角色"><el-tag :type="getRoleType(form.role)">{{ getRoleLabel(form.role) }}</el-tag></el-form-item>
        <el-form-item><el-button type="primary" @click="handleSave">保存</el-button></el-form-item>
      </el-form>
    </el-card>
    <el-card style="margin-top: 20px;">
      <template #header><div class="card-header"><span>修改密码</span></div></template>
      <el-form :model="passwordForm" label-width="100px" style="max-width: 500px;">
        <el-form-item label="旧密码"><el-input v-model="passwordForm.oldPassword" type="password" /></el-form-item>
        <el-form-item label="新密码"><el-input v-model="passwordForm.newPassword" type="password" /></el-form-item>
        <el-form-item label="确认密码"><el-input v-model="passwordForm.confirmPassword" type="password" /></el-form-item>
        <el-form-item><el-button type="primary" @click="handleChangePassword">修改密码</el-button></el-form-item>
      </el-form>
    </el-card>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import { useUserStore } from '../stores/user'
import api from '../api'

const userStore = useUserStore()
const form = reactive({ username: '', name: '', email: '', phone: '', role: '' })
const passwordForm = reactive({ oldPassword: '', newPassword: '', confirmPassword: '' })

const getRoleType = (role) => { const map = { admin: 'danger', teacher: 'warning', student: 'info' }; return map[role] || 'info' }
const getRoleLabel = (role) => { const map = { admin: '管理员', teacher: '教师', student: '学生' }; return map[role] || role }

const loadData = () => {
  const user = userStore.user || {}
  Object.assign(form, { username: user.username || '', name: user.name || '', email: user.email || '', phone: user.phone || '', role: user.role || '' })
}

const handleSave = async () => {
  try { await api.put(`/system/users/${userStore.user.id}`, form); ElMessage.success('保存成功') }
  catch (error) { console.error('保存失败:', error) }
}

const handleChangePassword = async () => {
  if (passwordForm.newPassword !== passwordForm.confirmPassword) { ElMessage.warning('两次密码不一致'); return }
  try { await api.post('/auth/change-password', { oldPassword: passwordForm.oldPassword, newPassword: passwordForm.newPassword }); ElMessage.success('密码修改成功'); passwordForm.oldPassword = ''; passwordForm.newPassword = ''; passwordForm.confirmPassword = '' }
  catch (error) { console.error('修改密码失败:', error) }
}

onMounted(() => { loadData() })
</script>

<style scoped>.card-header { display: flex; justify-content: space-between; align-items: center; }</style>
