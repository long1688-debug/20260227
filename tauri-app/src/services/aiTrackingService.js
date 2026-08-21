import { invoke } from '@tauri-apps/api/core'

export const aiTrackingService = {
  async loadModel(modelPath) {
    return await invoke('ai_load_model', { modelPath })
  },

  async autoLoadModel() {
    return await invoke('ai_auto_load_model')
  },

  async startTracking(deviceId, targetType) {
    return await invoke('ai_start_tracking', { deviceId, targetType })
  },

  async stopTracking() {
    return await invoke('ai_stop_tracking')
  },

  async getTrackingStatus() {
    return await invoke('ai_get_tracking_status')
  },

  async startDeviceAiTracking(deviceId, targetType) {
    return await invoke('ptz_start_ai_tracking', { deviceId, targetType })
  },

  async stopDeviceAiTracking(deviceId) {
    return await invoke('ptz_stop_ai_tracking', { deviceId })
  },

  async setAiTrackingRegion(deviceId, region) {
    return await invoke('ptz_set_ai_tracking_region', { deviceId, region })
  },

  async updateAiTarget(deviceId, targetType) {
    return await invoke('ptz_update_ai_target', { deviceId, targetType })
  },

  async lockTarget() {
    return await invoke('ai_lock_target')
  },

  async unlockTarget() {
    return await invoke('ai_unlock_target')
  }
}

export default aiTrackingService
