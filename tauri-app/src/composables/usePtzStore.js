import { ref } from 'vue'

/**
 * 全局 PTZ 设备状态管理
 * 让 PtzControlPanel（右侧面板）、VideoPreview（画面预览）和 PtzVideoControl（画面覆盖层）
 * 共享同一个当前选中设备 ID
 */

// 单例状态
const activeDeviceId = ref('')
const registeredDevices = ref([])
const isRegistered = ref(false)
const lastError = ref('')

// 🎯 设备ID映射：前端sourceId -> 后端onvifId
// 用于关联手动添加的ONVIF设备和PTZ控制
const ptzDevices = ref({})

// 设备注册事件回调列表
const deviceChangeCallbacks = []

// 设备列表更新事件回调列表（用于通知 PtzControlPanel 刷新设备列表）
const deviceListUpdateCallbacks = []

function normalizeSourceId(sourceId) {
  if (!sourceId) {return ''}
  return String(sourceId).replace(/_canvas_[^_]+$/, '')
}

/**
 * 获取全局 PTZ 状态 store
 */
export function usePtzStore() {
  /**
   * 设置当前活动设备 ID（由 PtzControlPanel 调用）
   */
  function setActiveDevice(deviceId) {
    if (activeDeviceId.value !== deviceId) {
      const oldId = activeDeviceId.value
      activeDeviceId.value = deviceId || ''
      isRegistered.value = !!deviceId
      console.log(`[PtzStore] 活动设备切换: ${oldId} -> ${activeDeviceId.value}`)

      // 通知所有监听者
      deviceChangeCallbacks.forEach(cb => {
        try { cb(activeDeviceId.value, oldId) } catch (e) { /* ignore */ }
      })
    }
  }

  /**
   * 获取当前活动设备 ID
   */
  function getActiveDevice() {
    return activeDeviceId.value
  }

  /**
   * 监听设备切换事件
   * @param {Function} callback - (newDeviceId, oldDeviceId) => void
   * @returns {Function} 取消监听的函数
   */
  function onDeviceChange(callback) {
    deviceChangeCallbacks.push(callback)
    return () => {
      const idx = deviceChangeCallbacks.indexOf(callback)
      if (idx >= 0) {deviceChangeCallbacks.splice(idx, 1)}
    }
  }

  /**
   * 设置设备列表（由 PtzControlPanel 同步）
   */
  function setDevices(list) {
    registeredDevices.value = list || []
  }

  /**
   * 通知设备列表已更新（由外部注册设备后调用）
   * PtzControlPanel 收到通知后会刷新设备列表
   */
  function notifyDeviceListUpdated() {
    console.log('[PtzStore] 通知设备列表已更新')
    deviceListUpdateCallbacks.forEach(cb => {
      try { cb() } catch (e) { /* ignore */ }
    })
  }

  /**
   * 监听设备列表更新事件
   * @param {Function} callback - () => void
   * @returns {Function} 取消监听的函数
   */
  function onDeviceListUpdate(callback) {
    deviceListUpdateCallbacks.push(callback)
    return () => {
      const idx = deviceListUpdateCallbacks.indexOf(callback)
      if (idx >= 0) {deviceListUpdateCallbacks.splice(idx, 1)}
    }
  }

  /**
   * 🎯 注册 PTZ 设备映射关系
   * @param {string} sourceId - 前端source ID
   * @param {string} onvifId - 后端返回的ONVIF设备ID
   */
  function registerPtzDevice(sourceId, onvifId) {
    const normalizedSourceId = normalizeSourceId(sourceId)
    console.log(`[PtzStore] 注册 PTZ 设备映射: ${normalizedSourceId} -> ${onvifId}`)
    ptzDevices.value[normalizedSourceId] = onvifId
  }

  /**
   * 🎯 获取指定source对应的ONVIF设备ID
   * @param {string} sourceId - 前端source ID
   * @returns {string|null} ONVIF设备ID
   */
  function getOnvifId(sourceId) {
    const normalizedSourceId = normalizeSourceId(sourceId)
    return ptzDevices.value[normalizedSourceId] || null
  }

  /**
   * 🎯 注销 PTZ 设备映射关系
   * @param {string} sourceId - 前端source ID
   */
  function unregisterPtzDevice(sourceId) {
    const normalizedSourceId = normalizeSourceId(sourceId)
    console.log(`[PtzStore] 注销 PTZ 设备映射: ${normalizedSourceId}`)
    delete ptzDevices.value[normalizedSourceId]
  }

  /**
   * 🎯 清空所有设备映射
   */
  function clearAllPtzDevices() {
    console.log('[PtzStore] 清空所有 PTZ 设备映射')
    ptzDevices.value = {}
  }

  /**
   * 设置错误信息
   */
  function setError(err) {
    lastError.value = err ? String(err) : ''
  }

  /**
   * 清除错误
   */
  function clearError() {
    lastError.value = ''
  }

  return {
    // 响应式状态
    activeDeviceId,
    registeredDevices,
    isRegistered,
    lastError,
    ptzDevices,

    // 方法
    setActiveDevice,
    getActiveDevice,
    onDeviceChange,
    setDevices,
    notifyDeviceListUpdated,
    onDeviceListUpdate,
    registerPtzDevice,
    getOnvifId,
    unregisterPtzDevice,
    clearAllPtzDevices,
    setError,
    clearError
  }
}
