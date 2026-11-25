<template>
  <div class="server-management">
    <!-- 标题栏 -->
    <div class="title-bar">
      <div class="title">
        实训教学实践系统 - 服务端
      </div>
      <div class="window-controls">
        <button
          class="control-btn"
          @click="minimize"
        >
          －
        </button>
        <button
          class="control-btn"
          @click="maximize"
        >
          □
        </button>
        <button
          class="control-btn close"
          @click="closeApp"
        >
          ×
        </button>
      </div>
    </div>

    <!-- 主体内容 -->
    <div class="main-content">
      <!-- 侧边导航 -->
      <div class="sidebar">
        <div
          v-for="tab in tabs"
          :key="tab.key"
          class="nav-item"
          :class="{ active: activeTab === tab.key }"
          @click="activeTab = tab.key"
        >
          <span class="nav-icon">{{ tab.icon }}</span>
          <span class="nav-label">{{ tab.label }}</span>
        </div>
      </div>

      <!-- 内容区域 -->
      <div class="content-area">
        <!-- 概览 -->
        <div
          v-if="activeTab === 'overview'"
          class="panel"
        >
          <div class="panel-header">
            <h2>系统概览</h2>
            <button
              class="btn-refresh"
              @click="fetchOverview"
            >
              刷新
            </button>
          </div>
          <div class="stat-cards">
            <div class="stat-card">
              <div
                class="stat-icon"
                style="background: rgba(59, 130, 246, 0.15); color: var(--oem-primary, #3B82F6);"
              >
                👥
              </div>
              <div class="stat-info">
                <div class="stat-value">
                  {{ overview.onlineUsers }}
                </div>
                <div class="stat-label">
                  在线用户
                </div>
              </div>
            </div>
            <div class="stat-card">
              <div
                class="stat-icon"
                style="background: rgba(74,222,128,0.15); color: #4ade80;"
              >
                🔗
              </div>
              <div class="stat-info">
                <div class="stat-value">
                  {{ overview.wsConnections }}
                </div>
                <div class="stat-label">
                  WebSocket 连接
                </div>
              </div>
            </div>
            <div class="stat-card">
              <div
                class="stat-icon"
                style="background: rgba(250,204,21,0.15); color: #facc15;"
              >
                📚
              </div>
              <div class="stat-info">
                <div class="stat-value">
                  {{ overview.activeClasses }}
                </div>
                <div class="stat-label">
                  活跃班级
                </div>
              </div>
            </div>
            <div class="stat-card">
              <div
                class="stat-icon"
                style="background: rgba(239,68,68,0.15); color: #ef4444;"
              >
                ⏱
              </div>
              <div class="stat-info">
                <div class="stat-value">
                  {{ overview.uptime }}
                </div>
                <div class="stat-label">
                  运行时间
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- 服务状态 -->
        <div
          v-if="activeTab === 'services'"
          class="panel"
        >
          <div class="panel-header">
            <h2>服务状态</h2>
            <button
              class="btn-refresh"
              @click="fetchServices"
            >
              刷新
            </button>
          </div>
          <div class="services-grid">
            <div
              v-for="svc in services"
              :key="svc.name"
              class="service-card"
              :class="{ online: svc.status === 'running', offline: svc.status !== 'running' }"
            >
              <div class="service-top">
                <div class="service-name-row">
                  <span class="svc-icon">{{ svc.icon }}</span>
                  <span class="svc-name">{{ svc.name }}</span>
                </div>
                <span
                  class="status-badge"
                  :class="svc.status === 'running' ? 'badge-online' : 'badge-offline'"
                >
                  {{ svc.status === 'running' ? '运行中' : '已停止' }}
                </span>
              </div>
              <div class="service-meta">
                <div class="meta-row">
                  <span class="meta-label">端口</span>
                  <span class="meta-value">{{ svc.port }}</span>
                </div>
                <div class="meta-row">
                  <span class="meta-label">类型</span>
                  <span class="meta-value">{{ svc.type }}</span>
                </div>
                <div
                  v-if="svc.uptime"
                  class="meta-row"
                >
                  <span class="meta-label">运行时间</span>
                  <span class="meta-value">{{ svc.uptime }}</span>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- 性能监控 -->
        <div
          v-if="activeTab === 'performance'"
          class="panel"
        >
          <div class="panel-header">
            <h2>性能监控</h2>
            <button
              class="btn-refresh"
              @click="fetchMetrics"
            >
              刷新
            </button>
          </div>
          <div class="metrics-grid">
            <div class="metric-card">
              <div class="metric-head">
                <span class="metric-label">CPU 使用率</span>
                <span class="metric-val">{{ metrics.cpu }}%</span>
              </div>
              <div class="progress-track">
                <div
                  class="progress-fill"
                  :style="{ width: metrics.cpu + '%', background: getPerfColor(metrics.cpu) }"
                />
              </div>
            </div>
            <div class="metric-card">
              <div class="metric-head">
                <span class="metric-label">内存使用</span>
                <span class="metric-val">{{ metrics.memoryPercent }}%</span>
              </div>
              <div class="progress-track">
                <div
                  class="progress-fill"
                  :style="{ width: metrics.memoryPercent + '%', background: getPerfColor(metrics.memoryPercent) }"
                />
              </div>
              <div class="metric-detail">
                {{ metrics.memoryUsed }} / {{ metrics.memoryTotal }}
              </div>
            </div>
            <div class="metric-card">
              <div class="metric-head">
                <span class="metric-label">网络流量</span>
                <span class="metric-val">{{ metrics.networkRx }} RX</span>
              </div>
              <div class="metric-detail">
                发送: {{ metrics.networkTx }} | 接收: {{ metrics.networkRx }}
              </div>
            </div>
            <div class="metric-card">
              <div class="metric-head">
                <span class="metric-label">HTTP 请求数</span>
                <span class="metric-val">{{ metrics.httpRequests }}</span>
              </div>
              <div class="metric-detail">
                WebSocket 消息: {{ metrics.wsMessages }}
              </div>
            </div>
          </div>
        </div>

        <!-- 系统日志 -->
        <div
          v-if="activeTab === 'logs'"
          class="panel"
        >
          <div class="panel-header">
            <h2>系统日志</h2>
            <div class="log-actions">
              <select
                v-model="logFilter"
                class="log-filter-select"
              >
                <option value="all">
                  全部
                </option>
                <option value="info">
                  信息
                </option>
                <option value="warn">
                  警告
                </option>
                <option value="error">
                  错误
                </option>
              </select>
              <button
                class="btn-action"
                @click="fetchLogs"
              >
                刷新
              </button>
              <button
                class="btn-action btn-success"
                @click="exportLogs"
              >
                导出
              </button>
              <button
                class="btn-action btn-danger"
                @click="clearLogs"
              >
                清空
              </button>
            </div>
          </div>
          <div class="log-list">
            <div
              v-if="filteredLogs.length === 0"
              class="log-empty"
            >
              暂无日志
            </div>
            <div
              v-for="(log, i) in filteredLogs"
              :key="i"
              class="log-entry"
              :class="log.level"
            >
              <span class="log-time">{{ log.timestamp }}</span>
              <span class="log-level">{{ log.level.toUpperCase() }}</span>
              <span class="log-msg">{{ log.message }}</span>
            </div>
          </div>
        </div>

        <!-- 用户管理 -->
        <div
          v-if="activeTab === 'users'"
          class="panel"
        >
          <div class="panel-header">
            <h2>用户管理</h2>
            <button
              class="btn-refresh"
              @click="fetchUsers"
            >
              刷新
            </button>
          </div>
          <div class="data-table-wrap">
            <table class="data-table">
              <thead>
                <tr>
                  <th>用户名</th>
                  <th>角色</th>
                  <th>状态</th>
                  <th>登录时间</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="u in users"
                  :key="u.username"
                >
                  <td>{{ u.username }}</td>
                  <td><span class="role-tag">{{ u.role }}</span></td>
                  <td>
                    <span
                      class="status-dot"
                      :class="u.online ? 'dot-online' : 'dot-offline'"
                    />
                    {{ u.online ? '在线' : '离线' }}
                  </td>
                  <td>{{ u.lastLogin || '-' }}</td>
                </tr>
                <tr v-if="users.length === 0">
                  <td
                    colspan="4"
                    class="empty-cell"
                  >
                    暂无用户数据
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { minimizeWindow, maximizeWindow, closeApp } from '../utils/tauri-api.js'

// ── API 基础配置 ──
const API_BASE = `http://${window.location.hostname || '127.0.0.1'}:8080`
let pollTimer = null

// ── 导航 ──
const activeTab = ref('overview')
const tabs = [
  { key: 'overview', icon: '📊', label: '系统概览' },
  { key: 'services', icon: '📡', label: '服务状态' },
  { key: 'performance', icon: '📈', label: '性能监控' },
  { key: 'logs', icon: '📋', label: '系统日志' },
  { key: 'users', icon: '👥', label: '用户管理' },
]

// ── 概览数据 ──
const overview = ref({
  onlineUsers: 0,
  wsConnections: 0,
  activeClasses: 0,
  uptime: '-',
})

// ── 服务状态 ──
const services = ref([])

// ── 性能指标 ──
const metrics = ref({
  cpu: 0,
  memoryPercent: 0,
  memoryUsed: '-',
  memoryTotal: '-',
  networkRx: '-',
  networkTx: '-',
  httpRequests: 0,
  wsMessages: 0,
})

// ── 日志 ──
const logFilter = ref('all')
const logs = ref([])
const filteredLogs = computed(() => {
  if (logFilter.value === 'all') {return logs.value}
  return logs.value.filter(l => l.level === logFilter.value)
})

// ── 用户列表 ──
const users = ref([])

// ── 工具函数 ──
const getPerfColor = (val) => {
  if (val < 50) {return '#4ade80'}
  if (val < 80) {return '#facc15'}
  return '#ef4444'
}

// ── 使用服务注册表替代死路由 ──
const { invoke } = await import('@tauri-apps/api/core')

async function fetchServices() {
  try {
    const servicesData = await invoke('get_service_status')
    if (Array.isArray(servicesData) && servicesData.length > 0) {
      services.value = servicesData.map(s => ({
        name: s.name || 'Unknown',
        icon: s.name === 'node_server' ? '🌐' : s.name === 'zlmediakit' ? '📡' : s.name === 'webrtc_signaling' ? '🔗' : '⚙️',
        status: s.status === 'Running' ? 'running' : 'stopped',
        port: s.port || '-',
        type: s.protocol || '-',
        uptime: '',
      }))
    }
  } catch (e) {
    console.warn('[ServerManagement] 获取服务状态失败:', e)
    services.value = []
  }
}

async function fetchOverview() {
  // 通过服务注册表获取状态
  try {
    const servicesData = await invoke('get_service_status')
    const nodeServer = servicesData.find(s => s.name === 'node_server')
    const isRunning = nodeServer?.status === 'Running'

    overview.value = {
      onlineUsers: 0, // 需要从 WebSocket 连接数获取，暂时留空
      wsConnections: 0,
      activeClasses: 0,
      uptime: isRunning ? '运行中' : '未启动',
    }
  } catch (e) {
    console.warn('[ServerManagement] 获取概览数据失败:', e)
  }
}

async function fetchMetrics() {
  // 性能指标暂时通过浏览器 API 获取（Node.js monitor 路由不存在）
  if (performance && performance.memory) {
    metrics.value = {
      cpu: 0, // 浏览器无法直接获取 CPU
      memoryPercent: Math.round((performance.memory.usedJSHeapSize / performance.memory.totalJSHeapSize) * 100),
      memoryUsed: `${Math.round(performance.memory.usedJSHeapSize / 1024 / 1024)}MB`,
      memoryTotal: `${Math.round(performance.memory.totalJSHeapSize / 1024 / 1024)}MB`,
      networkRx: '-',
      networkTx: '-',
      httpRequests: 0,
      wsMessages: 0,
    }
  } else {
    metrics.value = {
      cpu: 0,
      memoryPercent: 0,
      memoryUsed: '-',
      memoryTotal: '-',
      networkRx: '-',
      networkTx: '-',
      httpRequests: 0,
      wsMessages: 0,
    }
  }
}

async function fetchLogs() {
  // 日志数据暂时为空（/api/monitor/logs 路由不存在）
  logs.value = []
}

async function clearLogs() {
  logs.value = []
}

async function exportLogs() {
  // 导出本地日志
  try {
    const logData = JSON.stringify(logs.value, null, 2)
    const blob = new Blob([logData], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `server-logs-${new Date().toISOString().slice(0,10)}.json`
    a.click()
    URL.revokeObjectURL(url)
  } catch { /* ignore */ }
}

async function fetchUsers() {
  // /api/users 路由存在但需要认证，暂时返回空列表
  users.value = []
}

// ── 轮询刷新 ──
function startPolling() {
  pollTimer = setInterval(() => {
    fetchOverview()
    fetchMetrics()
  }, 10000) // 10s 刷新一次
}

// ── 生命周期 ──
onMounted(async () => {
  await Promise.all([fetchOverview(), fetchServices(), fetchMetrics(), fetchLogs(), fetchUsers()])
  startPolling()
})

onUnmounted(() => {
  if (pollTimer) {clearInterval(pollTimer)}
})

// ── 窗口控制 ──
const minimize = () => minimizeWindow()
const maximize = () => maximizeWindow()
const close = () => closeApp()
</script>

<style lang="scss" scoped>
/* ── 设计令牌（与教师端一致） ── */
$bg-deep: var(--oem-app-bg, #05070C);
$bg-mid: var(--oem-panel-bg, #0A0F18);
$bg-elevated: var(--oem-panel-bg-2, #0E1522);
$bg-hover: var(--oem-border, #1B2432);
$accent: var(--oem-primary, #3B82F6);
$text-primary: var(--oem-text, #D6DFE9);
$text-regular: #C9D1D9;
$text-secondary: #8B949E;
$text-muted: #6E7681;
$border-default: var(--oem-border, #1B2432);
$border-light: #21262D;
$success: #4ade80;
$warning: #facc15;
$danger: #ef4444;
$radius-card: 8px;
$radius-btn: 6px;

/* ── 整体布局 ── */
.server-management {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: $bg-deep;
  color: $text-regular;
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;
  overflow: hidden;
}

/* ── 标题栏 ── */
.title-bar {
  height: 50px;
  background: var(--oem-app-bg, #05070C);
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
      background: var(--oem-border, #1B2432);
      color: var(--oem-primary, #3B82F6);
    }

    &.close:hover {
      background: #FF4500;
      color: #FFFFFF;
    }
  }
}

/* ── 主体 ── */
.main-content {
  flex: 1;
  display: flex;
  overflow: hidden;
}

/* ── 侧边导航 ── */
.sidebar {
  width: 200px;
  background: $bg-mid;
  border-right: 1px solid $border-default;
  display: flex;
  flex-direction: column;
  padding: 12px 8px;
  flex-shrink: 0;

  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-radius: $radius-btn;
    cursor: pointer;
    transition: all 0.2s;
    color: $text-secondary;
    margin-bottom: 2px;

    .nav-icon {
      font-size: 18px;
    }

    .nav-label {
      font-size: 14px;
      font-weight: 500;
    }

    &:hover {
      background: $bg-hover;
      color: $text-primary;

      .nav-icon {
        filter: none;
      }
    }

    &.active {
      background: $accent;
      color: $bg-deep;

      .nav-icon, .nav-label {
        color: $bg-deep;
      }
    }
  }
}

/* ── 内容区域 ── */
.content-area {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
}

/* ── 面板 ── */
.panel {
  .panel-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 20px;

    h2 {
      color: $text-primary;
      font-size: 20px;
      font-weight: 600;
      margin: 0;
    }
  }
}

/* ── 按钮 ── */
.btn-refresh, .btn-action {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 6px 16px;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.2s;

  &:hover {
    background: $bg-hover;
    border-color: $accent;
    color: $accent;
  }
}

.btn-success:hover {
  border-color: $success;
  color: $success;
}

.btn-danger:hover {
  border-color: $danger;
  color: $danger;
}

/* ── 统计卡片 ── */
.stat-cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 16px;
}

.stat-card {
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  padding: 20px;
  display: flex;
  align-items: center;
  gap: 16px;
  transition: all 0.2s;

  &:hover {
    border-color: $accent;
    transform: translateY(-2px);
    box-shadow: 0 4px 12px rgba(0,0,0,0.3);
  }

  .stat-icon {
    width: 48px;
    height: 48px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 24px;
    flex-shrink: 0;
  }

  .stat-info {
    .stat-value {
      font-size: 28px;
      font-weight: bold;
      color: $text-primary;
      line-height: 1.2;
    }

    .stat-label {
      font-size: 13px;
      color: $text-secondary;
      margin-top: 2px;
    }
  }
}

/* ── 服务卡片网格 ── */
.services-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
  gap: 16px;
}

.service-card {
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  padding: 20px;
  transition: all 0.2s;

  &.online {
    border-color: rgba(74, 222, 128, 0.3);
  }

  &.offline {
    border-color: rgba(239, 68, 68, 0.3);
  }

  &:hover {
    transform: translateY(-2px);
    box-shadow: 0 4px 12px rgba(0,0,0,0.3);
  }

  .service-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 14px;

    .service-name-row {
      display: flex;
      align-items: center;
      gap: 8px;

      .svc-icon {
        font-size: 20px;
      }

      .svc-name {
        color: $text-primary;
        font-size: 15px;
        font-weight: 500;
      }
    }
  }

  .status-badge {
    padding: 3px 10px;
    border-radius: 20px;
    font-size: 12px;
    font-weight: 500;

    &.badge-online {
      background: rgba(74, 222, 128, 0.15);
      color: $success;
    }

    &.badge-offline {
      background: rgba(239, 68, 68, 0.15);
      color: $danger;
    }
  }

  .service-meta {
    display: flex;
    flex-direction: column;
    gap: 6px;

    .meta-row {
      display: flex;
      justify-content: space-between;

      .meta-label {
        color: $text-secondary;
        font-size: 13px;
      }

      .meta-value {
        color: $text-primary;
        font-size: 13px;
        font-weight: 500;
      }
    }
  }
}

/* ── 性能指标 ── */
.metrics-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
  gap: 16px;
}

.metric-card {
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  padding: 20px;

  .metric-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;

    .metric-label {
      color: $text-secondary;
      font-size: 14px;
    }

    .metric-val {
      color: $text-primary;
      font-size: 20px;
      font-weight: bold;
    }
  }

  .metric-detail {
    color: $text-secondary;
    font-size: 12px;
    margin-top: 8px;
  }
}

.progress-track {
  height: 8px;
  background: $bg-hover;
  border-radius: 4px;
  overflow: hidden;

  .progress-fill {
    height: 100%;
    border-radius: 4px;
    transition: width 0.5s ease;
  }
}

/* ── 日志 ── */
.log-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.log-filter-select {
  background: $bg-elevated;
  color: $text-regular;
  border: 1px solid $border-light;
  border-radius: $radius-btn;
  padding: 5px 10px;
  font-size: 13px;
  outline: none;

  &:focus {
    border-color: $accent;
  }

  option {
    background: $bg-mid;
    color: $text-regular;
  }
}

.log-list {
  background: $bg-mid;
  border: 1px solid $border-default;
  border-radius: $radius-card;
  max-height: 500px;
  overflow-y: auto;
  padding: 12px;

  .log-empty {
    text-align: center;
    color: $text-muted;
    padding: 40px;
  }

  .log-entry {
    display: flex;
    gap: 14px;
    padding: 7px 10px;
    border-radius: 4px;
    margin-bottom: 3px;
    font-family: 'Courier New', monospace;
    font-size: 13px;
    align-items: baseline;

    .log-time {
      color: $text-muted;
      min-width: 160px;
      font-size: 12px;
      flex-shrink: 0;
    }

    .log-level {
      min-width: 56px;
      font-weight: 600;
      font-size: 11px;
      text-align: center;
      flex-shrink: 0;
    }

    .log-msg {
      flex: 1;
      color: $text-primary;
      word-break: break-all;
    }

    &.info {
      background: rgba(59, 130, 246, 0.06);
      .log-level { color: $accent; }
    }

    &.warn {
      background: rgba(250, 204, 21, 0.06);
      .log-level { color: $warning; }
    }

    &.error {
      background: rgba(239, 68, 68, 0.06);
      .log-level { color: $danger; }
    }
  }
}

/* ── 数据表格 ── */
.data-table-wrap {
  overflow-x: auto;
}

.data-table {
  width: 100%;
  border-collapse: collapse;

  th, td {
    padding: 10px 14px;
    text-align: left;
    border-bottom: 1px solid $border-default;
    font-size: 14px;
  }

  th {
    background: $bg-elevated;
    color: $text-secondary;
    font-weight: 500;
    font-size: 13px;
  }

  td {
    color: $text-regular;
  }

  .empty-cell {
    text-align: center;
    color: $text-muted;
    padding: 40px;
  }

  tr:hover td {
    background: rgba(59, 130, 246, 0.04);
  }
}

.role-tag {
  display: inline-block;
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 12px;
  background: rgba(59, 130, 246, 0.12);
  color: $accent;
}

.status-dot {
  display: inline-block;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  margin-right: 6px;

  &.dot-online { background: $success; }
  &.dot-offline { background: $text-muted; }
}

/* ── 滚动条 ── */
::-webkit-scrollbar {
  width: 6px;
}

::-webkit-scrollbar-track {
  background: transparent;
}

::-webkit-scrollbar-thumb {
  background: $bg-hover;
  border-radius: 3px;

  &:hover {
    background: $text-muted;
  }
}
</style>
