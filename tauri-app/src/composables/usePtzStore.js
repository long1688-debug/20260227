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

// 设备注册事件回调列表
const deviceChangeCallbacks = []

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
      if (idx >= 0) deviceChangeCallbacks.splice(idx, 1)
    }
  }

  /**
   * 设置设备列表（由 PtzControlPanel 同步）
   */
  function setDevices(list) {
    registeredDevices.value = list || []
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
    
    // 方法
    setActiveDevice,
    getActiveDevice,
    onDeviceChange,
    setDevices,
    setError,
    clearError
  }
}
