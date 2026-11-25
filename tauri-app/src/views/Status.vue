<template>
  <div class="status-view">
    <!-- 标题栏 -->
    <div class="title-bar">
      <div class="title">
        <span class="title-icon">📊</span>
        <span>实训教学系统 - 系统状态分析</span>
      </div>
      <div class="window-controls">
        <button
          class="control-btn"
          title="返回"
          @click="goBack"
        >
          <span>←</span>
        </button>
        <button
          class="control-btn"
          title="最小化"
          @click="minimize"
        >
          <span>－</span>
        </button>
        <button
          class="control-btn"
          title="最大化"
          @click="maximize"
        >
          <span>□</span>
        </button>
        <button
          class="control-btn close"
          title="关闭"
          @click="close"
        >
          <span>×</span>
        </button>
      </div>
    </div>

    <!-- 主内容区 -->
    <div class="main-content">
      <!-- 顶部概览卡片 -->
      <div class="overview-cards">
        <div class="overview-card">
          <div class="card-icon green">
            🟢
          </div>
          <div class="card-content">
            <div class="card-value">
              {{ onlineServices }}
            </div>
            <div class="card-label">
              在线服务
            </div>
          </div>
        </div>
        <div class="overview-card">
          <div class="card-icon blue">
            🔵
          </div>
          <div class="card-content">
            <div class="card-value">
              {{ totalServices }}
            </div>
            <div class="card-label">
              服务总数
            </div>
          </div>
        </div>
        <div class="overview-card">
          <div class="card-icon purple">
            🟣
          </div>
          <div class="card-content">
            <div class="card-value">
              {{ activeConnections }}
            </div>
            <div class="card-label">
              活跃连接
            </div>
          </div>
        </div>
        <div class="overview-card">
          <div class="card-icon orange">
            🟠
          </div>
          <div class="card-content">
            <div class="card-value">
              {{ systemUptime }}
            </div>
            <div class="card-label">
              系统运行时间
            </div>
          </div>
        </div>
      </div>

      <!-- 状态网格 -->
      <div class="status-grid">
        <!-- 资源使用情况 -->
        <div class="status-panel">
          <div class="panel-header">
            <h3>💻 资源使用情况</h3>
            <span class="update-time">更新时间: {{ lastUpdateTime }}</span>
          </div>
          <div class="resource-list">
            <div class="resource-item">
              <div class="resource-header">
                <span class="resource-name">CPU 使用率</span>
                <span class="resource-value">{{ cpuUsage }}%</span>
              </div>
              <div class="progress-bar">
                <div
                  class="progress-fill"
                  :style="{ width: cpuUsage + '%', backgroundColor: getCpuColor(cpuUsage) }"
                />
              </div>
            </div>
            <div class="resource-item">
              <div class="resource-header">
                <span class="resource-name">内存使用</span>
                <span class="resource-value">{{ memoryUsed }} / {{ memoryTotal }}</span>
              </div>
              <div class="progress-bar">
                <div
                  class="progress-fill"
                  :style="{ width: memoryPercent + '%', backgroundColor: getMemoryColor(memoryPercent) }"
                />
              </div>
            </div>
            <div class="resource-item">
              <div class="resource-header">
                <span class="resource-name">磁盘空间</span>
                <span class="resource-value">{{ diskUsed }} / {{ diskTotal }}</span>
              </div>
              <div class="progress-bar">
                <div
                  class="progress-fill"
                  :style="{ width: diskPercent + '%', backgroundColor: getDiskColor(diskPercent) }"
                />
              </div>
            </div>
            <div class="resource-item">
              <div class="resource-header">
                <span class="resource-name">网络带宽</span>
                <span class="resource-value">{{ networkUsage }} Mbps</span>
              </div>
              <div class="progress-bar">
                <div
                  class="progress-fill"
                  :style="{ width: networkPercent + '%', backgroundColor: getNetworkColor(networkPercent) }"
                />
              </div>
            </div>
          </div>
        </div>

        <!-- 服务状态列表 -->
        <div class="status-panel">
          <div class="panel-header">
            <h3>🔧 服务状态</h3>
            <button
              class="refresh-btn"
              @click="refreshServices"
            >
              🔄 刷新
            </button>
          </div>
          <div class="service-list">
            <div
              v-for="service in services"
              :key="service.name"
              :class="['service-item', service.status]"
            >
              <div class="service-status-dot" />
              <div class="service-info">
                <div class="service-name">
                  {{ service.name }}
                </div>
                <div class="service-desc">
                  {{ service.description }}
                </div>
              </div>
              <div class="service-meta">
                <span class="service-port">{{ service.port }}</span>
                <span :class="['service-status-text', service.status]">
                  {{ service.status === 'online' ? '运行中' : service.status === 'warning' ? '警告' : '离线' }}
                </span>
              </div>
            </div>
          </div>
        </div>

        <!-- 连接统计 -->
        <div class="status-panel">
          <div class="panel-header">
            <h3>🔗 连接统计</h3>
          </div>
          <div class="connection-stats">
            <div class="connection-item">
              <div class="connection-icon">
                👨‍🎓
              </div>
              <div class="connection-info">
                <div class="connection-value">
                  {{ studentConnections }}
                </div>
                <div class="connection-label">
                  学生连接
                </div>
              </div>
            </div>
            <div class="connection-item">
              <div class="connection-icon">
                👨‍🏫
              </div>
              <div class="connection-info">
                <div class="connection-value">
                  {{ teacherConnections }}
                </div>
                <div class="connection-label">
                  教师连接
                </div>
              </div>
            </div>
            <div class="connection-item">
              <div class="connection-icon">
                📡
              </div>
              <div class="connection-info">
                <div class="connection-value">
                  {{ apiConnections }}
                </div>
                <div class="connection-label">
                  API 连接
                </div>
              </div>
            </div>
            <div class="connection-item">
              <div class="connection-icon">
                💬
              </div>
              <div class="connection-info">
                <div class="connection-value">
                  {{ messageQueue }}
                </div>
                <div class="connection-label">
                  消息队列
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- 性能指标 -->
        <div class="status-panel">
          <div class="panel-header">
            <h3>📈 性能指标</h3>
          </div>
          <div class="performance-list">
            <div class="performance-item">
              <span class="performance-name">平均响应时间</span>
              <span class="performance-value good">{{ avgResponseTime }}ms</span>
            </div>
            <div class="performance-item">
              <span class="performance-name">请求成功率</span>
              <span class="performance-value good">{{ requestSuccessRate }}%</span>
            </div>
            <div class="performance-item">
              <span class="performance-name">并发处理数</span>
              <span class="performance-value">{{ concurrentRequests }}</span>
            </div>
            <div class="performance-item">
              <span class="performance-name">数据吞吐量</span>
              <span class="performance-value">{{ dataThroughput }} MB/s</span>
            </div>
            <div class="performance-item">
              <span class="performance-name">缓存命中率</span>
              <span class="performance-value good">{{ cacheHitRate }}%</span>
            </div>
            <div class="performance-item">
              <span class="performance-name">数据库连接池</span>
              <span class="performance-value">{{ dbConnections }}/{{ dbMaxConnections }}</span>
            </div>
          </div>
        </div>

        <!-- 最近活动日志 -->
        <div class="status-panel activity-panel">
          <div class="panel-header">
            <h3>📝 最近活动</h3>
          </div>
          <div class="activity-list">
            <div
              v-for="activity in recentActivities"
              :key="activity.id"
              class="activity-item"
            >
              <span class="activity-time">{{ activity.time }}</span>
              <span class="activity-icon">{{ activity.icon }}</span>
              <span class="activity-message">{{ activity.message }}</span>
            </div>
          </div>
        </div>

        <!-- 系统健康度 -->
        <div class="status-panel health-panel">
          <div class="panel-header">
            <h3>❤️ 系统健康度</h3>
          </div>
          <div class="health-ring">
            <div class="ring-chart">
              <svg viewBox="0 0 100 100">
                <circle
                  cx="50"
                  cy="50"
                  r="40"
                  fill="none"
                  stroke="#1a1a2e"
                  stroke-width="8"
                />
                <circle
                  cx="50"
                  cy="50"
                  r="40"
                  fill="none"
                  :stroke="healthColor"
                  stroke-width="8"
                  stroke-linecap="round"
                  :stroke-dasharray="circumference"
                  :stroke-dashoffset="strokeDashoffset"
                  transform="rotate(-90 50 50)"
                />
              </svg>
              <div class="ring-center">
                <div class="ring-value">
                  {{ healthScore }}
                </div>
                <div class="ring-label">
                  健康度
                </div>
              </div>
            </div>
          </div>
          <div class="health-details">
            <div :class="['health-detail', 'cpu']">
              <span class="detail-label">CPU</span>
              <span :class="['detail-value', getHealthStatus(cpuUsage)]">{{ cpuUsage }}%</span>
            </div>
            <div :class="['health-detail', 'memory']">
              <span class="detail-label">内存</span>
              <span :class="['detail-value', getHealthStatus(memoryPercent)]">{{ memoryPercent }}%</span>
            </div>
            <div :class="['health-detail', 'disk']">
              <span class="detail-label">磁盘</span>
              <span :class="['detail-value', getHealthStatus(diskPercent)]">{{ diskPercent }}%</span>
            </div>
            <div :class="['health-detail', 'network']">
              <span class="detail-label">网络</span>
              <span :class="['detail-value', getHealthStatus(networkPercent)]">{{ networkPercent }}%</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { useRouter } from 'vue-router';
import { minimizeWindow, maximizeWindow, closeApp } from '../utils/tauri-api.js';

const router = useRouter();

// 导航和窗口控制
const goBack = () => {
  router.push('/');
};

const minimize = () => {
  minimizeWindow();
};

const maximize = () => {
  maximizeWindow();
};

const close = () => {
  closeApp();
};

// 数据加载状态
const isLoading = ref(true);
const dataSource = ref(''); // 'api' | 'tauri' | 'unavailable'

// 概览数据
const onlineServices = ref(0);
const totalServices = ref(0);
const activeConnections = ref(0);
const systemUptime = ref('--');

// 资源使用数据
const cpuUsage = ref(0);
const memoryUsed = ref('--');
const memoryTotal = ref('--');
const memoryPercent = ref(0);
const diskUsed = ref('--');
const diskTotal = ref('--');
const diskPercent = ref(0);
const networkUsage = ref(0);
const networkPercent = ref(0);

// 服务定义（端口配置：默认值与 config/network.ini 一致，onMounted 时用真实配置刷新）
const serviceDefinitions = [
  { name: 'API 服务', description: 'Node.js HTTP API', port: 'HTTP 8080', url: '/api/health', status: 'offline', kind: 'server' },
  { name: '流媒体服务', description: 'ZLMediaKit 流媒体', port: 'HTTP 801', url: '/api/getServerConfig', status: 'offline', kind: 'zlmediakit' },
  { name: 'RTMP 服务', description: 'RTMP 推流服务', port: 'RTMP 1935', url: '', status: 'offline', tcp: true, kind: 'zlmediakit', tcpPort: 1935 },
  { name: 'WebRTC 信令', description: 'WebRTC 信令服务', port: 'HTTP 8082', url: '/ws', status: 'offline', kind: 'websocket' },
  { name: '投屏服务', description: '移动端投屏页面', port: 'HTTP 8443', url: '/mobile-cast.html', status: 'offline', kind: 'server-https' },
];

const services = ref(serviceDefinitions.map(s => ({ ...s })));

// onMounted 时从统一配置（config/network.ini）刷新服务地址
async function refreshServiceUrlsFromConfig() {
  try {
    const { getServiceUrl } = await import('@/utils/networkConfig.js')
    const serverUrl = await getServiceUrl('server')
    const zlmUrl = await getServiceUrl('zlmediakit')
    const wsUrl = await getServiceUrl('websocket')
    const httpsUrl = await getServiceUrl('server-https')
    for (const svc of services.value) {
      if (svc.kind === 'server' && serverUrl) {
        svc.url = `${serverUrl}/api/health`; svc.port = 'HTTP ' + serverUrl.split(':').pop()
      } else if (svc.kind === 'zlmediakit') {
        if (svc.tcpPort) {
          svc.port = 'RTMP ' + svc.tcpPort
        } else if (zlmUrl) {
          svc.url = `${zlmUrl}/api/getServerConfig`; svc.port = 'HTTP ' + zlmUrl.split(':').pop()
        }
      } else if (svc.kind === 'websocket' && wsUrl) {
        svc.url = wsUrl + '/ws'; svc.port = 'WS ' + wsUrl.split(':').pop()
      } else if (svc.kind === 'server-https' && httpsUrl) {
        svc.url = httpsUrl + '/mobile-cast.html'; svc.port = 'HTTPS ' + httpsUrl.split(':').pop()
      }
    }
  } catch (e) {
    console.warn('[Status] 刷新服务地址失败，使用默认值:', e?.message)
  }
}

// 连接统计
const studentConnections = ref(0);
const teacherConnections = ref(0);
const apiConnections = ref(0);
const messageQueue = ref(0);

// 性能指标
const avgResponseTime = ref(0);
const requestSuccessRate = ref(0);
const concurrentRequests = ref(0);
const dataThroughput = ref(0);
const cacheHitRate = ref(0);
const dbConnections = ref(0);
const dbMaxConnections = ref(0);

// 最近活动
const recentActivities = ref([]);

// 系统健康度
const healthScore = ref(0);
const lastUpdateTime = ref('--');

// 系统启动时间
const startTime = Date.now();

// 图表计算
const circumference = 2 * Math.PI * 40;
const strokeDashoffset = computed(() => {
  return circumference - (healthScore.value / 100) * circumference;
});

const healthColor = computed(() => {
  if (healthScore.value >= 80) {return '#4ADE80';}
  if (healthScore.value >= 60) {return '#FACC15';}
  return '#F87171';
});

// 颜色函数
const getCpuColor = (usage) => {
  if (usage >= 90) {return '#F87171';}
  if (usage >= 70) {return '#FBBF24';}
  return '#4ADE80';
};

const getMemoryColor = (usage) => {
  if (usage >= 90) {return '#F87171';}
  if (usage >= 70) {return '#FBBF24';}
  return '#60A5FA';
};

const getDiskColor = (usage) => {
  if (usage >= 90) {return '#F87171';}
  if (usage >= 70) {return '#FBBF24';}
  return '#A78BFA';
};

const getNetworkColor = (usage) => {
  if (usage >= 90) {return '#F87171';}
  if (usage >= 70) {return '#FBBF24';}
  return '#34D399';
};

const getHealthStatus = (value) => {
  if (value >= 90) {return 'danger';}
  if (value >= 70) {return 'warning';}
  return 'good';
};

/**
 * 检查单个服务是否在线
 */
const checkServiceStatus = async (service) => {
  try {
    if (service.tcp) {
      // TCP 端口（如 RTMP 1935）无法通过 HTTP 检查，使用 fetch 带超时
      const controller = new AbortController();
      const timeout = setTimeout(() => controller.abort(), 2000);
      await fetch(service.url, { signal: controller.signal, mode: 'no-cors' });
      clearTimeout(timeout);
      return 'online';
    }
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 3000);
    const resp = await fetch(service.url, { signal: controller.signal });
    clearTimeout(timeout);
    return resp.ok ? 'online' : 'warning';
  } catch {
    return 'offline';
  }
};

/**
 * 从后端 API 获取系统状态
 */
const fetchSystemStatus = async () => {
  isLoading.value = true;

  // 并行检查所有服务状态
  const serviceChecks = services.value.map(async (service) => {
    const status = await checkServiceStatus(service);
    return { ...service, status };
  });
  services.value = await Promise.all(serviceChecks);
  onlineServices.value = services.value.filter(s => s.status === 'online').length;
  totalServices.value = services.value.length;

// 尝试从后端 API 获取系统资源数据（地址从统一配置读取）
  try {
    const { getServiceUrl } = await import('@/utils/networkConfig.js')
    const serverBase = (await getServiceUrl('server')) || 'http://127.0.0.1:8080'
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 5000);
    const resp = await fetch(`${serverBase}/api/system/status`, { signal: controller.signal });
    clearTimeout(timeout);

    if (resp.ok) {
      const data = await resp.json();
      dataSource.value = 'api';

      // 更新资源数据
      if (data.cpu !== undefined) {cpuUsage.value = Math.round(data.cpu);}
      if (data.memory) {
        memoryUsed.value = data.memory.used || '--';
        memoryTotal.value = data.memory.total || '--';
        memoryPercent.value = data.memory.percent || 0;
      }
      if (data.disk) {
        diskUsed.value = data.disk.used || '--';
        diskTotal.value = data.disk.total || '--';
        diskPercent.value = data.disk.percent || 0;
      }
      if (data.network) {
        networkUsage.value = data.network.usage || 0;
        networkPercent.value = data.network.percent || 0;
      }

      // 更新连接统计
      if (data.connections) {
        studentConnections.value = data.connections.students || 0;
        teacherConnections.value = data.connections.teachers || 0;
        apiConnections.value = data.connections.api || 0;
        messageQueue.value = data.connections.queue || 0;
        activeConnections.value = studentConnections.value + teacherConnections.value + apiConnections.value;
      }

      // 更新性能指标
      if (data.performance) {
        avgResponseTime.value = data.performance.avgResponseTime || 0;
        requestSuccessRate.value = data.performance.successRate || 0;
        concurrentRequests.value = data.performance.concurrent || 0;
        dataThroughput.value = data.performance.throughput || 0;
        cacheHitRate.value = data.performance.cacheHitRate || 0;
        dbConnections.value = data.performance.dbConnections || 0;
        dbMaxConnections.value = data.performance.dbMaxConnections || 0;
      }

      // 更新活动日志
      if (data.activities && Array.isArray(data.activities)) {
        recentActivities.value = data.activities.slice(0, 5);
      }

      // 计算健康度
      healthScore.value = calculateHealthScore();
    } else {
      throw new Error('API 返回非 200 状态');
    }
  } catch (apiError) {
    // 后端 API 不可用，尝试 Tauri 系统信息
    dataSource.value = 'unavailable';
    console.warn('[Status] 后端系统状态 API 不可用:', apiError.message);

    // 尝试通过 Tauri 获取系统信息
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const sysInfo = await invoke('get_system_info');
      if (sysInfo) {
        dataSource.value = 'tauri';
        cpuUsage.value = Math.round(sysInfo.cpu_usage || 0);
        memoryUsed.value = sysInfo.memory_used ? (sysInfo.memory_used / 1024 / 1024 / 1024).toFixed(1) + ' GB' : '--';
        memoryTotal.value = sysInfo.memory_total ? (sysInfo.memory_total / 1024 / 1024 / 1024).toFixed(1) + ' GB' : '--';
        memoryPercent.value = sysInfo.memory_total ? Math.round((sysInfo.memory_used / sysInfo.memory_total) * 100) : 0;
        diskUsed.value = sysInfo.disk_used ? (sysInfo.disk_used / 1024 / 1024 / 1024).toFixed(0) + ' GB' : '--';
        diskTotal.value = sysInfo.disk_total ? (sysInfo.disk_total / 1024 / 1024 / 1024).toFixed(0) + ' GB' : '--';
        diskPercent.value = sysInfo.disk_total ? Math.round((sysInfo.disk_used / sysInfo.disk_total) * 100) : 0;
        healthScore.value = calculateHealthScore();
      }
    } catch (tauriError) {
      // Tauri API 也不可用，保持默认值（0/--）
      console.warn('[Status] Tauri 系统 API 也不可用');
    }

// 连接统计从其他 API 获取（地址从统一配置读取）
    try {
      const { getServiceUrl } = await import('@/utils/networkConfig.js')
      const connBase = (await getServiceUrl('server')) || 'http://127.0.0.1:8080'
      const connResp = await fetch(`${connBase}/api/connections`, { signal: AbortSignal.timeout(2000) });
      if (connResp.ok) {
        const connData = await connResp.json();
        studentConnections.value = connData.students || 0;
        teacherConnections.value = connData.teachers || 0;
        apiConnections.value = connData.api || 0;
        activeConnections.value = studentConnections.value + teacherConnections.value + apiConnections.value;
      }
    } catch {
      // 连接统计也不可用，保持 0
    }
  }

  // 计算运行时间
  const uptimeMs = Date.now() - startTime;
  const days = Math.floor(uptimeMs / 86400000);
  const hours = Math.floor((uptimeMs % 86400000) / 3600000);
  systemUptime.value = `${days}天 ${hours}小时`;

  updateTime();
  isLoading.value = false;
};

/**
 * 计算系统健康度
 */
const calculateHealthScore = () => {
  let score = 100;
  // CPU 影响
  if (cpuUsage.value > 80) {score -= 20;}
  else if (cpuUsage.value > 60) {score -= 10;}
  // 内存影响
  if (memoryPercent.value > 80) {score -= 20;}
  else if (memoryPercent.value > 60) {score -= 10;}
  // 磁盘影响
  if (diskPercent.value > 80) {score -= 15;}
  else if (diskPercent.value > 60) {score -= 5;}
  // 服务在线率影响
  const onlineRatio = totalServices.value > 0 ? onlineServices.value / totalServices.value : 0;
  score = Math.round(score * onlineRatio);
  return Math.max(0, Math.min(100, score));
};

// 刷新服务状态
const refreshServices = async () => {
  await fetchSystemStatus();
};

const updateTime = () => {
  const now = new Date();
  lastUpdateTime.value = now.toLocaleString('zh-CN');
};

let updateInterval = null;

onMounted(async () => {
  refreshServiceUrlsFromConfig();
  fetchSystemStatus();
  // 每 10 秒更新一次（不再使用随机模拟）
  updateInterval = setInterval(fetchSystemStatus, 10000);
});

onUnmounted(() => {
  if (updateInterval) {
    clearInterval(updateInterval);
  }
});
</script>

<style lang="scss" scoped>
.status-view {
  width: 100vw;
  height: 100vh;
  background: linear-gradient(135deg, var(--oem-app-bg, #05070C) 0%, var(--oem-panel-bg, #0A0F18) 100%);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
}

.title-bar {
  height: 40px;
  min-height: 40px;
  background: var(--oem-panel-bg, #0A0F18);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px;
  -webkit-app-region: drag;
  flex-shrink: 0;

  .title {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--oem-text, #D6DFE9);
    font-size: 14px;
    font-weight: 500;

    .title-icon {
      font-size: 16px;
    }
  }

  .window-controls {
    display: flex;
    gap: 8px;
    -webkit-app-region: no-drag;
    flex-shrink: 0;

    .control-btn {
      width: 32px;
      height: 32px;
      min-width: 32px;
      min-height: 32px;
      border: none;
      background: var(--oem-hover, #16202E);
      color: var(--oem-text, #D6DFE9);
      border-radius: 4px;
      cursor: pointer;
      transition: all 0.2s;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 14px;

      &:hover {
        background: var(--oem-text-dim, #7D8DA1);
      }

      &.close:hover {
        background: #E63946;
      }
    }
  }
}

.main-content {
  flex: 1;
  overflow-y: auto;
  padding: 24px;
}

.overview-cards {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 20px;
  margin-bottom: 24px;

  .overview-card {
    background: rgba(255, 255, 255, 0.05);
    backdrop-filter: blur(10px);
    border-radius: 12px;
    padding: 20px;
    display: flex;
    align-items: center;
    gap: 16px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    transition: all 0.3s;

    &:hover {
      transform: translateY(-2px);
      box-shadow: 0 8px 20px rgba(0, 0, 0, 0.2);
    }

    .card-icon {
      font-size: 32px;

      &.green { color: #4ADE80; }
      &.blue { color: #60A5FA; }
      &.purple { color: #A78BFA; }
      &.orange { color: #FB923C; }
    }

    .card-content {
      .card-value {
        font-size: 28px;
        font-weight: bold;
        color: #FFFFFF;
        margin-bottom: 4px;
      }

      .card-label {
        font-size: 14px;
        color: #A8A8A8;
      }
    }
  }
}

.status-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 20px;
}

.status-panel {
  background: rgba(255, 255, 255, 0.05);
  backdrop-filter: blur(10px);
  border-radius: 12px;
  padding: 20px;
  border: 1px solid rgba(255, 255, 255, 0.1);

  .panel-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 20px;

    h3 {
      color: #FFFFFF;
      font-size: 16px;
      margin: 0;
    }

    .update-time {
      font-size: 12px;
      color: #6B7280;
    }

    .refresh-btn {
      background: var(--oem-hover, #16202E);
      border: none;
      color: var(--oem-text, #D6DFE9);
      padding: 6px 12px;
      border-radius: 4px;
      font-size: 12px;
      cursor: pointer;
      transition: all 0.2s;

      &:hover {
        background: var(--oem-text-dim, #7D8DA1);
      }
    }
  }
}

.resource-list {
  .resource-item {
    margin-bottom: 16px;

    &:last-child {
      margin-bottom: 0;
    }

    .resource-header {
      display: flex;
      justify-content: space-between;
      margin-bottom: 8px;

      .resource-name {
        color: var(--oem-text, #D6DFE9);
        font-size: 14px;
      }

      .resource-value {
        color: #FFFFFF;
        font-weight: 500;
        font-size: 14px;
      }
    }

    .progress-bar {
      height: 8px;
      background: rgba(255, 255, 255, 0.1);
      border-radius: 4px;
      overflow: hidden;

      .progress-fill {
        height: 100%;
        border-radius: 4px;
        transition: width 0.5s ease;
      }
    }
  }
}

.service-list {
  .service-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 8px;
    margin-bottom: 8px;
    transition: all 0.2s;

    &:last-child {
      margin-bottom: 0;
    }

    &.online {
      background: rgba(74, 222, 128, 0.1);
      .service-status-dot { background: #4ADE80; }
    }

    &.warning {
      background: rgba(251, 191, 36, 0.1);
      .service-status-dot { background: #FBBF24; }
    }

    &.offline {
      background: rgba(248, 113, 113, 0.1);
      .service-status-dot { background: #F87171; }
    }

    .service-status-dot {
      width: 10px;
      height: 10px;
      border-radius: 50%;
      flex-shrink: 0;
    }

    .service-info {
      flex: 1;
      min-width: 0;

      .service-name {
        color: #FFFFFF;
        font-size: 14px;
        font-weight: 500;
        margin-bottom: 2px;
      }

      .service-desc {
        color: #6B7280;
        font-size: 12px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }
    }

    .service-meta {
      display: flex;
      flex-direction: column;
      align-items: flex-end;
      gap: 4px;

      .service-port {
        font-size: 12px;
        color: #6B7280;
        font-family: monospace;
      }

      .service-status-text {
        font-size: 12px;
        font-weight: 500;
        padding: 2px 8px;
        border-radius: 10px;

        &.online {
          color: #4ADE80;
          background: rgba(74, 222, 128, 0.2);
        }

        &.warning {
          color: #FBBF24;
          background: rgba(251, 191, 36, 0.2);
        }

        &.offline {
          color: #F87171;
          background: rgba(248, 113, 113, 0.2);
        }
      }
    }
  }
}

.connection-stats {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12px;

  .connection-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px;
    background: rgba(255, 255, 255, 0.03);
    border-radius: 8px;

    .connection-icon {
      font-size: 28px;
    }

    .connection-info {
      .connection-value {
        font-size: 24px;
        font-weight: bold;
        color: #FFFFFF;
        margin-bottom: 2px;
      }

      .connection-label {
        font-size: 12px;
        color: #6B7280;
      }
    }
  }
}

.performance-list {
  .performance-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);

    &:last-child {
      border-bottom: none;
    }

    .performance-name {
      color: #A8A8A8;
      font-size: 14px;
    }

    .performance-value {
      color: #FFFFFF;
      font-weight: 500;
      font-size: 14px;

      &.good {
        color: #4ADE80;
      }
    }
  }
}

.activity-panel {
  grid-column: span 1;

  .activity-list {
    max-height: 200px;
    overflow-y: auto;

    .activity-item {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 10px 0;
      border-bottom: 1px solid rgba(255, 255, 255, 0.05);

      &:last-child {
        border-bottom: none;
      }

      .activity-time {
        color: #6B7280;
        font-size: 12px;
        width: 60px;
        flex-shrink: 0;
      }

      .activity-icon {
        font-size: 16px;
        width: 24px;
        text-align: center;
      }

      .activity-message {
        color: var(--oem-text, #D6DFE9);
        font-size: 13px;
        flex: 1;
      }
    }
  }
}

.health-panel {
  grid-column: span 2;

  .health-ring {
    display: flex;
    justify-content: center;
    margin-bottom: 20px;

    .ring-chart {
      position: relative;
      width: 160px;
      height: 160px;

      svg {
        width: 100%;
        height: 100%;
      }

      .ring-center {
        position: absolute;
        top: 50%;
        left: 50%;
        transform: translate(-50%, -50%);
        text-align: center;

        .ring-value {
          font-size: 32px;
          font-weight: bold;
          color: #FFFFFF;
          display: block;
        }

        .ring-label {
          font-size: 12px;
          color: #6B7280;
        }
      }
    }
  }

  .health-details {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;

    .health-detail {
      text-align: center;
      padding: 12px;
      background: rgba(255, 255, 255, 0.03);
      border-radius: 8px;

      .detail-label {
        display: block;
        color: #6B7280;
        font-size: 12px;
        margin-bottom: 4px;
      }

      .detail-value {
        font-size: 18px;
        font-weight: bold;

        &.good { color: #4ADE80; }
        &.warning { color: #FBBF24; }
        &.danger { color: #F87171; }
      }
    }
  }
}

/* 响应式设计 */
@media (max-width: 1400px) {
  .status-grid {
    grid-template-columns: repeat(2, 1fr);
  }

  .health-panel {
    grid-column: span 2;
  }
}

@media (max-width: 768px) {
  .overview-cards {
    grid-template-columns: repeat(2, 1fr);
  }

  .status-grid {
    grid-template-columns: 1fr;
  }

  .health-panel {
    grid-column: span 1;
  }

  .health-details {
    grid-template-columns: repeat(2, 1fr);
  }
}
</style>
