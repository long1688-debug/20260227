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
              <span class="info-label">激活时间</span>
              <span class="info-value">{{ registrationStatus.activation_date || '-' }}</span>
            </div>
            <div class="info-item">
              <span class="info-label">到期时间</span>
              <span class="info-value">{{ registrationStatus.expiry_date || '-' }}</span>
            </div>
          </div>
          <div class="card-footer">
            <button class="btn-danger" @click="deactivateRegistration" :disabled="deactivating">
              {{ deactivating ? '停用中...' : '停用注册' }}
            </button>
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
            <span class="server-addr">http://localhost:8082</span>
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
const activating = ref(false)
const deactivating = ref(false)
const registrationStatus = ref({
  is_activated: false,
  user_name: '',
  activation_date: '',
  expiry_date: ''
})
const licenseServerStatus = ref('offline')

const minimize = () => minimizeWindow()
const maximize = () => maximizeWindow()
const closeWindow = () => closeApp()

onMounted(async () => {
  await loadMachineCode()
  await loadRegistrationStatus()
  await checkLicenseServer()
})

async function loadMachineCode() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      machineCode.value = await invoke('get_machine_code')
    } else {
      machineCode.value = 'BROWSER-MOCKUP-' + Math.random().toString(36).substr(2, 9).toUpperCase()
    }
  } catch (error) {
    console.error('Failed to load machine code:', error)
  }
}

async function loadRegistrationStatus() {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core')
      registrationStatus.value = await invoke('get_registration_status')
    }
  } catch (error) {
    console.error('Failed to load registration status:', error)
  }
}

async function checkLicenseServer() {
  try {
    const response = await fetch('http://localhost:8082/api/health')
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
        registrationCode: registrationCode.value,
        userName: userName.value,
        machineCode: machineCode.value
      })
      if (result.success) {
        await loadRegistrationStatus()
      }
    }
  } catch (error) {
    console.error('Failed to activate:', error)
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
      const result = await invoke('deactivate_registration')
      if (result.success) {
        await loadRegistrationStatus()
      }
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
}

::-webkit-scrollbar { width: 6px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { background: $bg-hover; border-radius: 3px; }
::-webkit-scrollbar-thumb:hover { background: $text-muted; }
</style>
