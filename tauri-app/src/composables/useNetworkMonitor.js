import { ref, onMounted, onUnmounted, reactive } from 'vue';
import { ElMessage } from 'element-plus';

// 动态确定服务器地址
// Vite 会在构建时将 import.meta.env 替换为静态值
const SERVER_BASE_URL = import.meta.env.VITE_APP_API_BASE_URL ||
                        (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1' ?
                          `http://${window.location.hostname}:8080` :
                          `${window.location.protocol}//${window.location.hostname}:${window.location.port || 8080}`);

// ZLMediaKit 媒体服务器地址（用于实际网络质量检测）
const MEDIA_SERVER_URL = `http://${window.location.hostname || '127.0.0.1'}:801`;

/**
 * 网络质量监控 Composable
 * 监控画布的网络质量(带宽、延迟、丢包率等)
 */
export function useNetworkMonitor() {
  // 网络质量数据 { canvasIndex: { bandwidth, latency, packetLoss, quality } }
  const networkQuality = ref({});
  const showNetworkDetailDialog = ref(false);
  const currentNetworkDetail = ref(null);
  
  let networkQualityInterval = null;

  /**
   * 获取网络质量等级
   */
  const getNetworkQuality = (canvasIndex) => {
    const quality = networkQuality.value[canvasIndex];
    if (!quality) {return 'good';}
    
    if (quality.latency < 100 && quality.packetLoss < 1) {
      return 'good';
    } else if (quality.latency < 300 && quality.packetLoss < 5) {
      return 'fair';
    } 
      return 'poor';
    
  };

  /**
   * 显示网络详情
   */
  const showNetworkDetail = (canvasIndex) => {
    const quality = networkQuality.value[canvasIndex];
    if (!quality) {
      ElMessage.warning('暂无网络质量数据');
      return;
    }
    
    currentNetworkDetail.value = {
      canvas: canvasIndex,
      ...quality
    };
    showNetworkDetailDialog.value = true;
  };

  /**
   * 获取网络质量标签类型
   */
  const getNetworkQualityTag = (quality) => {
    const tags = {
      good: 'success',
      fair: 'warning',
      poor: 'danger'
    };
    return tags[quality] || 'info';
  };

  /**
   * 获取网络质量标签文字
   */
  const getNetworkQualityLabel = (quality) => {
    const labels = {
      good: '优秀',
      fair: '一般',
      poor: '较差'
    };
    return labels[quality] || '未知';
  };

  /**
   * 更新网络质量 - 真实检测（优先检测 ZLMediaKit 媒体服务器）
   */
  const updateNetworkQuality = async () => {
    try {
      // 方法1: 通过 ping ZLMediaKit 媒体服务器测量延迟
      const startTime = performance.now();

      try {
        // 使用 ZLMediaKit 的 HTTP API 检测延迟
        const response = await fetch(`${MEDIA_SERVER_URL}/index/api/getServerConfig`, {
          method: 'GET',
          headers: {
            'Accept': 'application/json',
          },
          cache: 'no-cache',
          signal: AbortSignal.timeout(3000)
        });

        const endTime = performance.now();
        const latency = endTime - startTime; // 毫秒

        // 方法2: 通过请求媒体服务器 API 测试下载速度
        const downloadStart = performance.now();
        const testResponse = await fetch(`${MEDIA_SERVER_URL}/index/api/getServerConfig`, {
          method: 'GET',
          headers: {
            'Accept': 'application/json',
          },
          cache: 'no-cache',
          signal: AbortSignal.timeout(3000)
        });

        if (testResponse.ok) {
          const blob = await testResponse.blob();
          const downloadEnd = performance.now();
          const downloadTime = (downloadEnd - downloadStart) / 1000; // 秒
          // 估算带宽：响应大小 / 下载时间，最小 1ms 避免除零
          const bandwidth = downloadTime > 0.001 ? (blob.size * 8) / (downloadTime * 1000000) : 100; // Mbps

          // 方法3: 估算丢包率（基于请求成功率和延迟）
          let packetLoss = 0;
          if (latency > 500) {
            packetLoss = Math.min(10, (latency - 500) / 100);
          }

          // 计算网络质量等级
          let quality = 'good';
          if (latency > 300 || packetLoss > 5 || bandwidth < 5) {
            quality = 'poor';
          } else if (latency > 100 || packetLoss > 1 || bandwidth < 20) {
            quality = 'fair';
          }

          // 更新所有画布的网络质量（所有画布使用相同的实际测量值，不添加随机偏移）
          for (let i = 1; i <= 9; i++) {
            networkQuality.value[i] = {
              bandwidth: parseFloat(bandwidth.toFixed(2)),
              latency: parseFloat(latency.toFixed(2)),
              packetLoss: parseFloat(packetLoss.toFixed(2)),
              quality
            };
          }
          return; // 成功获取真实数据，直接返回
        }
      } catch (mediaError) {
        // ZLMediaKit 不可用，尝试其他方法
        console.debug('[网络监控] 媒体服务器不可达，尝试备用检测');
      }

      // 方法2: 尝试原有的后端 API
      try {
        const response = await fetch(`${SERVER_BASE_URL}/api/health`, {
          method: 'GET',
          headers: { 'Accept': 'application/json' },
          cache: 'no-cache',
          signal: AbortSignal.timeout(3000)
        });

        const endTime = performance.now();
        const latency = endTime - startTime;

        const downloadStart = performance.now();
        const testResponse = await fetch(`${SERVER_BASE_URL}/api/test-speed`, {
          method: 'GET',
          headers: { 'Accept': 'application/json' },
          cache: 'no-cache',
          signal: AbortSignal.timeout(3000)
        });

        if (testResponse.ok) {
          const blob = await testResponse.blob();
          const downloadEnd = performance.now();
          const downloadTime = (downloadEnd - downloadStart) / 1000;
          const bandwidth = downloadTime > 0.001 ? (blob.size * 8) / (downloadTime * 1000000) : 100;
          const packetLoss = latency > 500 ? Math.min(10, (latency - 500) / 100) : 0;

          let quality = 'good';
          if (latency > 300 || packetLoss > 5 || bandwidth < 5) {
            quality = 'poor';
          } else if (latency > 100 || packetLoss > 1 || bandwidth < 20) {
            quality = 'fair';
          }

          for (let i = 1; i <= 9; i++) {
            networkQuality.value[i] = {
              bandwidth: parseFloat(bandwidth.toFixed(2)),
              latency: parseFloat(latency.toFixed(2)),
              packetLoss: parseFloat(packetLoss.toFixed(2)),
              quality
            };
          }
          return;
        }
      } catch (apiError) {
        // API 也不可用
      }

      // 方法3: 使用 navigator.connection API (如果可用)
      if (navigator.connection) {
        const connection = navigator.connection;
        const effectiveType = connection.effectiveType;

        const typeMap = {
          'slow-2g': { bandwidth: 0.5, latency: 2000, packetLoss: 10, quality: 'poor' },
          '2g': { bandwidth: 2, latency: 500, packetLoss: 5, quality: 'poor' },
          '3g': { bandwidth: 10, latency: 200, packetLoss: 2, quality: 'fair' },
          '4g': { bandwidth: 50, latency: 50, packetLoss: 0.5, quality: 'good' }
        };

        const data = typeMap[effectiveType] || typeMap['4g'];

        for (let i = 1; i <= 9; i++) {
          networkQuality.value[i] = {
            ...data
          };
        }
      } else {
        // 最终降级: 标记为未知状态，不使用随机数
        console.warn('[网络监控] 无法获取真实网络数据，标记为未知状态');
        const unknownData = {
          bandwidth: 0,
          latency: 0,
          packetLoss: 0,
          quality: 'unknown'
        };

        for (let i = 1; i <= 9; i++) {
          networkQuality.value[i] = { ...unknownData };
        }
      }
    } catch (error) {
      console.error('[网络监控] 更新网络质量失败:', error);
    }
  };

  /**
   * 启动网络质量监控
   */
  const startNetworkMonitoring = () => {
    try {
      // 立即执行一次
      updateNetworkQuality();
      
      // 每 5 秒更新一次
      networkQualityInterval = setInterval(updateNetworkQuality, 5000);
    } catch (error) {
      console.error('[网络监控] 启动监控失败:', error);
    }
  };

  /**
   * 停止网络质量监控
   */
  const stopNetworkMonitoring = () => {
    if (networkQualityInterval) {
      clearInterval(networkQualityInterval);
      networkQualityInterval = null;
    }
  };

  /**
   * 清理资源
   */
  const cleanup = () => {
    stopNetworkMonitoring();
    networkQuality.value = {};
    currentNetworkDetail.value = null;
  };

  return {
    // 状态
    networkQuality,
    showNetworkDetailDialog,
    currentNetworkDetail,
    
    // 方法
    getNetworkQuality,
    showNetworkDetail,
    getNetworkQualityTag,
    getNetworkQualityLabel,
    updateNetworkQuality,
    startNetworkMonitoring,
    stopNetworkMonitoring,
    cleanup
  };
}
