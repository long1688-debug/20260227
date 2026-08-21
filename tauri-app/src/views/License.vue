<template>
  <div class="license-management">
    <!-- 标题栏 -->
    <div class="title-bar">
      <div class="title">实训教学实践系统 - 授权管理</div>
      <div class="window-controls">
        <button class="control-btn" @click="minimize">－</button>
        <button class="control-btn" @click="maximize">□</button>
        <button class="control-btn close" @click="closeWindow">×</button>
      </div>
    </div>

    <!-- 主体 -->
    <div class="main-content">
      <div class="content-area">
        <!-- 注册状态卡片 -->
        <div class="status-hero" :class="registrationStatus.is_activated ? 'activated' : 'not-activated'">
          <div class="hero-icon">{{ registrationStatus.is_activated ? '✅' : '⚠️' }}</div>
          <div class="hero-text">
            <div class="hero-title">{{ registrationStatus.is_activated ? '已激活' : '未激活' }}</div>
            <div class="hero-desc" v-if="registrationStatus.is_activated">
              {{ registrationStatus.user_name }} · 有效期至 {{ registrationStatus.expiry_date }}
            </div>
            <div class="hero-desc" v-else>请输入注册码激活系统</div>
          </div>
        </div>

        <!-- 机器码 -->
        <div class="card">
          <div class="card-header">
            <span class="card-title">🔑 机器码</span>
          </div>
          <div class="machine-code-row">
            <code class="machine-code">{{ machineCode || '加载中...' }}</code>
            <button class="btn-action" @click="copyMachineCode">复制</button>
          </div>
        </div>

        <!-- 激活表单（未激活时显示） -->
        <div v-if="!registrationStatus.is_activated" class="card">
          <div class="card-header">
            <span class="card-title">📝 激活注册</span>
          </div>
          <div class="form-group">
            <label class="form-label">注册码</label>
            <input
              v-model="registrationCode"
              class="form-input"
              placeholder="请输入注册码"
            />
          </div>
          <div class="form-group">
            <label class="form-label">用户名</label>
            <input
              v-model="userName"
              class="form-input"
              placeholder="请输入用户名"
            />
          </div>
          <div class="form-group">
            <label class="form-label">服务器地址（留空则离线激活）</label>
            <input
              v-model="serverUrl"
              class="form-input"
              placeholder="如 http://localhost:3000/api"
            />
          </div>
          <button class="btn-primary" @click="activateRegistration" :disabled="activating">
            {{ activating ? '激活中...' : '激活' }}
          </button>
        </div>

        <!-- 激活信息（已激活时显示） -->
        <div v-if="registrationStatus.is_activated" class="card">
          <div class="card-header">
            <span class="card-title">📋 激活信息</span>
          </div>
          <div class="info-grid">
            <div class="info-item">
              <span class="info-label">用户名</span>
              <span class="info-value">{{ registrationStatus.user_name || '-' }}</span>
            </div>
            <div class="info-item">
              <span class="info-label">许可证类型</span>
              <span class="info-value">{{ registrationStatus.license_type === 'permanent' ? '永久版' : '临时版' }}</span>
            </div>
            <div class="info-item">
              <span class="info-label">激活时间</span>
              <span class="info-value">{{ formatDate(registrationStatus.activation_date) }}</span>
            </div>
            <div class="info-item">
              <span class="info-label">到期时间</span>
              <span class="info-value">{{ registrationStatus.expiry_date ? formatDate(registrationStatus.expiry_date) : '永久' }}</span>
            </div>
            <div class="info-item">
              <span class="info-label">机器码</span>
              <span class="info-value" style="font-size: 12px; word-break: break-all;">{{ registrationStatus.machine_code || '-' }}</span>
            </div>
          </div>
          <div class="card-footer">
            <button class="btn-danger" @click="deactivateRegistration" :disabled="deactivating">
              {{ deactivating ? '停用中...' : '停用注册' }}
            </button>
          </div>
        </div>

        <!-- 注册码管理面板 -->
        <div class="card">
          <div class="card-header">
            <span class="card-title">🎫 注册码管理</span>
            <button class="btn-action" @click="loadCodeList">刷新</button>
          </div>
          <!-- 生成注册码 -->
          <div class="form-group" style="padding-top: 16px;">
            <label class="form-label">生成新注册码</label>
            <div class="generate-row">
              <select v-model="generateForm.licenseType" class="form-select">
                <option value="permanent">永久版</option>
                <option value="temporary">临时版</option>
              </select>
              <input v-model.number="generateForm.count" type="number" class="form-input" placeholder="数量" min="1" max="100" style="width: 80px;" />
              <input v-model.number="generateForm.trialMonths" type="number" class="form-input" placeholder="月数" min="1" v-if="generateForm.licenseType === 'temporary'" style="width: 80px;" />
              <input v-model.number="generateForm.maxDevices" type="number" class="form-input" placeholder="设备数" min="1" max="10" style="width: 80px;" />
              <button class="btn-action" @click="generateCodes" :disabled="generating">
                {{ generating ? '生成中...' : '生成' }}
              </button>
            </div>
          </div>
          <!-- 注册码列表 -->
          <div class="code-list" v-if="codeList.length > 0">
            <table class="code-table">
              <thead>
                <tr>
                  <th>注册码</th>
                  <th>类型</th>
                  <th>状态</th>
                  <th>设备</th>
                  <th>操作</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="item in codeList" :key="item.code">
                  <td class="code-cell">{{ item.code }}</td>
                  <td>{{ item.license_type === 'permanent' ? '永久' : `${item.trial_months || 1}月` }}</td>
                  <td>
                    <span class="status-tag" :class="`tag-${item.status}`">{{ statusText(item.status) }}</span>
                  </td>
                  <td>{{ item.used_machine_codes.length }}/{{ item.max_devices }}</td>
                  <td>
                    <button v-if="item.status !== 'revoked'" class="btn-action btn-revoke" @click="revokeCode(item.code)">吊销</button>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <div v-else class="empty-hint">暂无注册码</div>
          <!-- 导入导出 -->
          <div class="card-footer">
            <button class="btn-action" @click="exportCodes">导出</button>
            <button class="btn-action" @click="triggerImport">导入</button>
            <input ref="importFileInput" type="file" accept=".json" style="display:none" @change="importCodes" />
          </div>
        </div>

        <!-- 许可证服务器状态 -->
        <div class="card">
          <div class="card-header">
            <span class="card-title">🌐 许可证服务器</span>
            <button class="btn-action" @click="checkLicenseServer">刷新</button>
          </div>
          <div class="server-status-row">
            <span class="status-dot" :class="licenseServerStatus === 'online' ? 'dot-online' : 'dot-offline'"></span>
            <span class="status-text">{{ licenseServerStatus === 'online' ? '在线' : '离线' }}</span>
            <input v-model="serverAddress" class="server-addr-input" placeholder="服务器地址" @change="checkLicenseServer" />
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue'
import { minimizeWindow, maximizeWindow, closeApp } from '../utils/tauri-api.js'

const machineCode = ref('')
const registrationCode = ref('')
const userName = ref('')
const serverUrl = ref('')
const activating = ref(false)
const deactivating = ref(false)
const registrationStatus = ref({
  is_activated: false,
  user_name: '',
  license_type: '',
  activation_date: '',
  expiry_date: '',
  machine_code: ''
})
const licenseServerStatus = ref('offline')
const serverAddress = ref('http://localhost:8082')

// 注册码管理
const codeList = ref([])
const generating = ref(false)
const generateForm = ref({
  licenseType: 'permanent',
  count: 1,
  trialMonths: 3,
  maxDevices: 1
})
const importFileInput = ref(null)

const minimize = () => minimizeWindow()
const maximize = () => maximizeWindow()
const closeWindow = () => closeApp()

onMounted(async () => {
  await loadMachineCode()
  await loadRegistrationStatus()
  await checkLicenseServer()
  await loadCodeList()
})

async function loadMachineCode() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      machineCode.value = await invoke('get_machine_code')
    } else {
      machineCode.value = '（请在桌面应用中查看机器码）'
    }
  } catch (error) {
    console.error('Failed to load machine code:', error)
  }
}

async function loadRegistrationStatus() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const status = await invoke('get_registration_status')
      // 映射后端 RegistrationStatus → 前端格式
      registrationStatus.value = {
        is_activated: status.activated || false,
        user_name: status.info?.user_name || '',
        license_type: status.info?.license_type || '',
        activation_date: status.info?.register_date || '',
        expiry_date: status.info?.expiry_date || '',
        machine_code: status.info?.machine_code || status.machine_code || ''
      }
    }
  } catch (error) {
    console.error('Failed to load registration status:', error)
  }
}

async function checkLicenseServer() {
  try {
    const response = await fetch(`${serverAddress.value}/api/health`)
    licenseServerStatus.value = response.ok ? 'online' : 'offline'
  } catch {
    licenseServerStatus.value = 'offline'
  }
}

async function activateRegistration() {
  if (!registrationCode.value || !userName.value) return
  activating.value = true
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const result = await invoke('activate_registration', {
        request: {
          registrationCode: registrationCode.value,
          userName: userName.value,
          serverUrl: serverUrl.value || null
        }
      })
      if (result.success) {
        await loadRegistrationStatus()
      } else {
        alert(result.message || '激活失败')
      }
    }
  } catch (error) {
    console.error('Failed to activate:', error)
    alert('激活失败: ' + error)
  } finally {
    activating.value = false
  }
}

async function deactivateRegistration() {
  if (!confirm('确定要停用注册吗?')) return
  deactivating.value = true
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('deactivate_registration')
      await loadRegistrationStatus()
    }
  } catch (error) {
    console.error('Failed to deactivate:', error)
  } finally {
    deactivating.value = false
  }
}

function copyMachineCode() {
  navigator.clipboard.writeText(machineCode.value)
}

function formatDate(dateStr) {
  if (!dateStr) return '-'
  try {
    return new Date(dateStr).toLocaleString('zh-CN')
  } catch {
    return dateStr
  }
}

// ==================== 注册码管理 ====================

async function loadCodeList() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      codeList.value = await invoke('list_registration_codes')
    }
  } catch (error) {
    console.error('Failed to load code list:', error)
  }
}

async function generateCodes() {
  generating.value = true
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const newCodes = await invoke('generate_registration_codes', {
        request: {
          count: generateForm.value.count,
          licenseType: generateForm.value.licenseType,
          trialMonths: generateForm.value.licenseType === 'temporary' ? generateForm.value.trialMonths : null,
          maxDevices: generateForm.value.maxDevices
        }
      })
      await loadCodeList()
      alert(`成功生成 ${newCodes.length} 个注册码`)
    }
  } catch (error) {
    console.error('Failed to generate codes:', error)
    alert('生成失败: ' + error)
  } finally {
    generating.value = false
  }
}

async function revokeCode(code) {
  if (!confirm(`确定要吊销注册码 ${code} 吗？`)) return
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('revoke_registration_code', { code })
      await loadCodeList()
    }
  } catch (error) {
    console.error('Failed to revoke code:', error)
    alert('吊销失败: ' + error)
  }
}

async function exportCodes() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const codes = await invoke('export_registration_codes')
      const blob = new Blob([JSON.stringify(codes, null, 2)], { type: 'application/json' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = `registration-codes-${Date.now()}.json`
      a.click()
      URL.revokeObjectURL(url)
    }
  } catch (error) {
    console.error('Failed to export codes:', error)
  }
}

function triggerImport() {
  importFileInput.value?.click()
}

async function importCodes(event) {
  const file = event.target.files[0]
  if (!file) return
  try {
    const text = await file.text()
    const codes = JSON.parse(text)
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      const added = await invoke('import_registration_codes', { codes })
      await loadCodeList()
      alert(`成功导入 ${added} 个注册码`)
    }
  } catch (error) {
    console.error('Failed to import codes:', error)
    alert('导入失败: ' + error)
  } finally {
    event.target.value = ''
  }
}

function statusText(status) {
  return { active: '可用', used: '已用完', revoked: '已吊销' }[status] || status
}
</script>

<style lang="scss" scoped>
$bg-deep: #0D1B2A;
$bg-mid: #1B263B;
$bg-elevated: #141f2e;
$bg-hover: #2d3a4f;
$accent: #4CC9F0;
$text-primary: #E0E1DD;
$text-regular: #C9D1D9;
$text-secondary: #8B949E;
$text-muted: #6E7681;
$border-default: #1A2A3A;
$border-light: #21262D;
$success: #4ade80;
$warning: #facc15;
$danger: #ef4444;
$radius-card: 8px;
$radius-btn: 6px;

.license-management {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: $bg-deep;
  color: $text-regular;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;
  overflow: hidden;
}

.title-bar {
  height: 50px;
  background: #0A1525;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 15px;
  -webkit-app-region: drag;
  flex-shrink: 0;

  .title {
    font-size: 16px;
    font-weight: bold;
    color: #FFFFFF;
  }

  .window-controls {
    display: flex;
    -webkit-app-region: no-drag;
  }

  .control-btn {
    width: 46px;
    height: 50px;
    border: none;
    background: transparent;
    color: #FFFFFF;
    font-size: 18px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: #1A2A3A;
      color: #00BFFF;
    }

    &.close:hover {
      background: #FF4500;
      color: #FFFFFF;
    }
  }
}

.main-content {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
  display: flex;
  justify-content: center;
}

.content-area {
  max-width: 680px;
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.status-hero {
  border-radius: $radius-card;
  padding: 28px 32px;
  display: flex;
  align-items: center;
  gap: 20px;

  &.activated {
    background: linear-gradient(135deg, rgba(74,222,128,0.12) 0%, rgba(74,222,128,0.04) 100%);
    border: 1px solid rgba(74,222,128,0.3);
  }

  &.not-activated {
    background: linear-gradient(135deg, rgba(250,204,21,0.12) 0%, rgba(250,204,21,0.04) 100%);
    border: 1px solid rgba(250,204,21,0.3);
  }

  .hero-icon {
    font-size: 40px;
    flex-shrink: 0;
  }

  .hero-text {
    .hero-title {
      font-size: 24px;
      font-weight: bold;
      color: $text-primary;
    }

    .hero-desc {
      font-size: 14px;
      color: $text-secondary;
      margin-top: 4px;
    }
  }
}

.card {
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  overflow: hidden;

  &:hover {
    border-color: rgba(76,201,240,0.2);
  }

  .card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 16px 20px;
    border-bottom: 1px solid $border-default;

    .card-title {
      font-size: 15px;
      font-weight: 600;
      color: $text-primary;
    }
  }

  .card-footer {
    padding: 16px 20px;
    border-top: 1px solid $border-default;
    display: flex;
    justify-content: flex-end;
  }
}

.machine-code-row {
  padding: 16px 20px;
  display: flex;
  align-items: center;
  gap: 12px;

  .machine-code {
    flex: 1;
    background: $bg-deep;
    color: $accent;
    padding: 10px 14px;
    border-radius: $radius-btn;
    font-family: 'Courier New', monospace;
    font-size: 14px;
    word-break: break-all;
  }
}

.form-group {
  padding: 12px 20px 0;

  &:first-of-type {
    padding-top: 16px;
  }

  .form-label {
    display: block;
    font-size: 13px;
    color: $text-secondary;
    margin-bottom: 6px;
  }

  .form-input {
    width: 100%;
    background: $bg-deep;
    color: $text-primary;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 10px 14px;
    font-size: 14px;
    outline: none;
    transition: border-color 0.2s;
    box-sizing: border-box;

    &::placeholder {
      color: $text-muted;
    }

    &:focus {
      border-color: $accent;
    }
  }
}

.btn-primary {
  display: block;
  width: calc(100% - 40px);
  margin: 20px;
  padding: 12px;
  background: $accent;
  color: $bg-deep;
  border: none;
  border-radius: $radius-btn;
  font-size: 15px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s;

  &:hover:not(:disabled) {
    background: lighten(#4CC9F0, 8%);
  }

  &:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
}

.btn-action {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 6px 14px;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.2s;
  white-space: nowrap;

  &:hover {
    background: $bg-hover;
    border-color: $accent;
    color: $accent;
  }
}

.btn-danger {
  background: transparent;
  color: $danger;
  border: 1px solid rgba(239,68,68,0.3);
  border-radius: $radius-btn;
  padding: 8px 20px;
  font-size: 14px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover:not(:disabled) {
    background: rgba(239,68,68,0.1);
    border-color: $danger;
  }

  &:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
}

.info-grid {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;

  .info-item {
    display: flex;
    justify-content: space-between;
    align-items: center;

    .info-label {
      color: $text-secondary;
      font-size: 14px;
    }

    .info-value {
      color: $text-primary;
      font-size: 14px;
      font-weight: 500;
    }
  }
}

.server-status-row {
  padding: 16px 20px;
  display: flex;
  align-items: center;
  gap: 10px;

  .status-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;

    &.dot-online { background: $success; }
    &.dot-offline { background: $text-muted; }
  }

  .status-text {
    font-size: 14px;
    font-weight: 500;
    color: $text-primary;
  }

  .server-addr {
    font-size: 13px;
    color: $text-secondary;
    font-family: 'Courier New', monospace;
  }

  .server-addr-input {
    flex: 1;
    background: $bg-deep;
    color: $text-primary;
    border: 1px solid $border-light;
    border-radius: $radius-btn;
    padding: 6px 12px;
    font-size: 13px;
    font-family: 'Courier New', monospace;
    outline: none;

    &:focus { border-color: $accent; }
  }
}

.generate-row {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}

.form-select {
  background: $bg-deep;
  color: $text-primary;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 10px 14px;
  font-size: 14px;
  outline: none;
  cursor: pointer;

  &:focus { border-color: $accent; }
}

.code-list {
  padding: 12px 20px;
  overflow-x: auto;
}

.code-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;

  th {
    text-align: left;
    padding: 8px 10px;
    color: $text-secondary;
    font-weight: 600;
    border-bottom: 1px solid $border-default;
  }

  td {
    padding: 8px 10px;
    color: $text-regular;
    border-bottom: 1px solid $border-light;
  }

  .code-cell {
    font-family: 'Courier New', monospace;
    color: $accent;
    white-space: nowrap;
  }
}

.status-tag {
  display: inline-block;
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 12px;
  font-weight: 500;

  &.tag-active { background: rgba(74,222,128,0.15); color: $success; }
  &.tag-used { background: rgba(250,204,21,0.15); color: $warning; }
  &.tag-revoked { background: rgba(239,68,68,0.15); color: $danger; }
}

.btn-revoke {
  color: $danger !important;
  border-color: rgba(239,68,68,0.3) !important;

  &:hover {
    background: rgba(239,68,68,0.1) !important;
  }
}

.empty-hint {
  padding: 24px 20px;
  text-align: center;
  color: $text-muted;
  font-size: 14px;
}

::-webkit-scrollbar { width: 6px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { background: $bg-hover; border-radius: 3px; }
::-webkit-scrollbar-thumb:hover { background: $text-muted; }
</style>
