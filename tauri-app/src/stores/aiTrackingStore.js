import { defineStore } from 'pinia'
import { aiTrackingService } from '@/services/aiTrackingService'

export const useAiTrackingStore = defineStore('aiTracking', {
  state: () => ({
    isTracking: false,
    modelLoaded: false,
    modelLoading: false,
    modelPath: '',
    targetDeviceId: '',
    targetType: 'person',
    trackingStatus: null,
    trackingRegion: { x: 0, y: 0, width: 100, height: 100 },
    statusMessage: '',
    isError: false
  }),

  getters: {
    targetTypeText: (state) => {
      const types = {
        person: '人体',
        vehicle: '车辆',
        object: '物体'
      }
      return types[state.targetType] || state.targetType
    },

    isReady: (state) => {
      return state.modelLoaded && state.targetDeviceId !== ''
    }
  },

  actions: {
    async loadModel(modelPath) {
      try {
        await aiTrackingService.loadModel(modelPath)
        this.modelPath = modelPath
        this.modelLoaded = true
        this.setStatus('模型加载成功', false)
        return true
      } catch (error) {
        this.setStatus('模型加载失败: ' + error.message, true)
        this.modelLoaded = false
        return false
      }
    },

    async autoLoadModel() {
      if (this.modelLoaded) return true
      this.modelLoading = true
      try {
        await aiTrackingService.autoLoadModel()
        this.modelLoaded = true
        this.modelLoading = false
        this.setStatus('模型自动加载成功', false)
        return true
      } catch (error) {
        this.modelLoading = false
        this.setStatus('模型自动加载失败: ' + error, true)
        return false
      }
    },

    async startTracking(deviceId, targetType) {
      try {
        console.log('[aiTrackingStore] startTracking 调用:', { deviceId, targetType })
        this.targetDeviceId = deviceId
        this.targetType = targetType || this.targetType
        const result = await aiTrackingService.startDeviceAiTracking(deviceId, this.targetType)
        console.log('[aiTrackingStore] startDeviceAiTracking 返回:', result)
        this.isTracking = true
        this.setStatus(`已启用${this.targetTypeText}跟踪`, false)
        return true
      } catch (error) {
        console.error('[aiTrackingStore] startTracking 失败:', error)
        const msg = error?.message || error?.toString?.() || String(error)
        this.setStatus('启用跟踪失败: ' + msg, true)
        this.isTracking = false
        return false
      }
    },

    async stopTracking(deviceId) {
      try {
        await aiTrackingService.stopDeviceAiTracking(deviceId)
        this.isTracking = false
        this.setStatus('已停止AI跟踪', false)
        return true
      } catch (error) {
        const msg = error?.message || error?.toString?.() || String(error)
        this.setStatus('停止跟踪失败: ' + msg, true)
        return false
      }
    },

    async updateTarget(deviceId, targetType) {
      try {
        this.targetType = targetType
        if (this.isTracking) {
          await aiTrackingService.updateAiTarget(deviceId, targetType)
          this.setStatus(`已切换到${this.targetTypeText}跟踪`, false)
        }
        return true
      } catch (error) {
        this.setStatus('切换跟踪目标失败: ' + error.message, true)
        return false
      }
    },

    async setTrackingRegion(deviceId, region) {
      try {
        this.trackingRegion = region
        await aiTrackingService.setAiTrackingRegion(deviceId, region)
        this.setStatus('跟踪区域已设置', false)
        return true
      } catch (error) {
        const msg = error?.message || error?.toString?.() || String(error)
        this.setStatus('设置跟踪区域失败: ' + msg, true)
        return false
      }
    },

    async getStatus() {
      try {
        this.trackingStatus = await aiTrackingService.getTrackingStatus()
        return this.trackingStatus
      } catch (error) {
        console.error('获取跟踪状态失败:', error)
        return null
      }
    },

    setStatus(message, error = false) {
      this.statusMessage = message
      this.isError = error
      if (!error) {
        setTimeout(() => {
          this.statusMessage = ''
        }, 3000)
      }
    },

    resetState() {
      this.isTracking = false
      this.modelLoaded = false
      this.modelLoading = false
      this.modelPath = ''
      this.targetDeviceId = ''
      this.targetType = 'person'
      this.trackingStatus = null
      this.statusMessage = ''
      this.isError = false
    }
  }
})