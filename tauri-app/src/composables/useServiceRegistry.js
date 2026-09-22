/**
 * 服务注册表 - 统一服务编排前端接口
 * 前端只调一个 get_service_status command，不再直接操作各个子服务
 */

import { ref, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'

// 全局服务状态缓存
const serviceStatusCache = ref([])
let healthCheckInterval = null

/**
 * 初始化服务注册表
 */
export async function initServiceRegistry() {
  try {
    const result = await invoke('init_service_registry')
    console.log('[ServiceRegistry] 初始化成功:', result)
    return result
  } catch (error) {
    console.error('[ServiceRegistry] 初始化失败:', error)
    throw error
  }
}

/**
 * 获取所有服务状态
 */
export async function getAllServiceStatus() {
  try {
    const services = await invoke('get_service_status')
    serviceStatusCache.value = services
    return services
  } catch (error) {
    console.error('[ServiceRegistry] 获取服务状态失败:', error)
    return serviceStatusCache.value
  }
}

/**
 * 获取单个服务状态
 */
export async function getServiceStatus(serviceName) {
  try {
    const service = await invoke('get_single_service_status', { name: serviceName })
    return service
  } catch (error) {
    console.error(`[ServiceRegistry] 获取服务 ${serviceName} 状态失败:`, error)
    return null
  }
}

/**
 * 启动健康检查
 */
export async function startHealthCheck() {
  try {
    const result = await invoke('start_health_check')
    console.log('[ServiceRegistry] 健康检查已启动:', result)

    // 前端也定时刷新 UI
    if (healthCheckInterval) {
      clearInterval(healthCheckInterval)
    }
    healthCheckInterval = setInterval(async () => {
      await getAllServiceStatus()
    }, 5000)

    return result
  } catch (error) {
    console.error('[ServiceRegistry] 启动健康检查失败:', error)
    throw error
  }
}

/**
 * 停止健康检查
 */
export async function stopHealthCheck() {
  try {
    const result = await invoke('stop_health_check')
    console.log('[ServiceRegistry] 健康检查已停止:', result)

    if (healthCheckInterval) {
      clearInterval(healthCheckInterval)
      healthCheckInterval = null
    }

    return result
  } catch (error) {
    console.error('[ServiceRegistry] 停止健康检查失败:', error)
    throw error
  }
}

/**
 * 启动所有核心服务
 */
export async function startAllServices() {
  try {
    const results = await invoke('start_all_services')
    console.log('[ServiceRegistry] 启动所有服务结果:', results)

    // 刷新状态
    await getAllServiceStatus()

    return results
  } catch (error) {
    console.error('[ServiceRegistry] 启动所有服务失败:', error)
    throw error
  }
}

/**
 * 停止所有核心服务
 */
export async function stopAllServices() {
  try {
    const results = await invoke('stop_all_services')
    console.log('[ServiceRegistry] 停止所有服务结果:', results)

    // 刷新状态
    await getAllServiceStatus()

    return results
  } catch (error) {
    console.error('[ServiceRegistry] 停止所有服务失败:', error)
    throw error
  }
}

/**
 * Vue Composable - 在服务组件中使用
 */
export function useServiceRegistry() {
  onMounted(async () => {
    await initServiceRegistry()
    await getAllServiceStatus()
    await startHealthCheck()
  })

  onUnmounted(async () => {
    await stopHealthCheck()
  })

  return {
    services: serviceStatusCache,
    initServiceRegistry,
    getAllServiceStatus,
    getServiceStatus,
    startAllServices,
    stopAllServices,
  }
}
