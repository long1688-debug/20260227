/**
 * 上传网络监控组合式函数
 *
 * 三重检测策略：
 *   1. navigator.onLine 事件（即时但粗粒度，只检测网卡是否活跃）
 *   2. HTTP 心跳探测（5s 间隔，确认服务器可达）
 *   3. 手动 forceCheck() 兜底
 *
 * 用法：
 *   const { isOnline, onReconnect, onDisconnect, forceCheck } = useUploadNetworkMonitor({ healthUrl });
 *   onReconnect(() => { console.log('网络恢复，恢复上传'); });
 */

import { ref } from 'vue';
import { getServiceUrl } from '../utils/networkConfig';

export function useUploadNetworkMonitor(options = {}) {
  const {
    healthPath = '/api/exam/session',
    intervalMs = 5000,
    autoStart = true,
  } = options;

  const isOnline = ref(navigator.onLine);
  const lastCheckAt = ref(0);
  const consecutiveFailures = ref(0);

  let httpTimer = null;
  let healthUrl = null;
  const reconnectCallbacks = [];
  const disconnectCallbacks = [];

  async function resolveHealthUrl() {
    if (!healthUrl) {
      try {
        const base = await getServiceUrl('server');
        healthUrl = `${base}${healthPath}`;
      } catch {
        healthUrl = `http://127.0.0.1:8080${healthPath}`;
      }
    }
    return healthUrl;
  }

  async function checkHealth() {
    try {
      const url = await resolveHealthUrl();
      const controller = new AbortController();
      const timeout = setTimeout(() => controller.abort(), 3000);
      const resp = await fetch(url, { method: 'GET', signal: controller.signal });
      clearTimeout(timeout);
      return resp.ok;
    } catch {
      return false;
    }
  }

  async function updateStatus() {
    lastCheckAt.value = Date.now();
    const httpOk = await checkHealth();
    const wasOnline = isOnline.value;
    isOnline.value = httpOk && navigator.onLine;

    if (isOnline.value) {
      consecutiveFailures.value = 0;
      if (!wasOnline) {
        reconnectCallbacks.forEach((cb) => {
          try { cb(); } catch (e) { console.warn('[UploadNetMonitor] reconnect callback error:', e); }
        });
      }
    } else {
      consecutiveFailures.value++;
      if (wasOnline) {
        disconnectCallbacks.forEach((cb) => {
          try { cb(); } catch (e) { console.warn('[UploadNetMonitor] disconnect callback error:', e); }
        });
      }
    }
  }

  function start() {
    if (httpTimer) { return; }
    window.addEventListener('online', updateStatus);
    window.addEventListener('offline', updateStatus);
    httpTimer = setInterval(updateStatus, intervalMs);
    updateStatus();
  }

  function stop() {
    if (httpTimer) {
      clearInterval(httpTimer);
      httpTimer = null;
    }
    window.removeEventListener('online', updateStatus);
    window.removeEventListener('offline', updateStatus);
  }

  function onReconnect(cb) {
    reconnectCallbacks.push(cb);
    return () => {
      const idx = reconnectCallbacks.indexOf(cb);
      if (idx >= 0) { reconnectCallbacks.splice(idx, 1); }
    };
  }

  function onDisconnect(cb) {
    disconnectCallbacks.push(cb);
    return () => {
      const idx = disconnectCallbacks.indexOf(cb);
      if (idx >= 0) { disconnectCallbacks.splice(idx, 1); }
    };
  }

  async function forceCheck() {
    await updateStatus();
    return isOnline.value;
  }

  if (autoStart) {
    start();
  }

  return {
    isOnline,
    lastCheckAt,
    consecutiveFailures,
    start,
    stop,
    onReconnect,
    onDisconnect,
    forceCheck,
  };
}
