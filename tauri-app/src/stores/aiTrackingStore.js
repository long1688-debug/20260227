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
    isError: false,
    isLocked: false,
    // / 锁定目标连续丢失帧数（后端同步）
    lockedLostCount: 0,
    // / 状态轮询定时器
    _statusPollTimer: null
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
    },

    // / 是否显示"已锁定目标"（要求后端确实在跟踪且锁定了目标）
    showLocked: (state) => {
      return state.isTracking && state.isLocked
    },

    // / 目标丢失警告文本
    lockLostWarning: (state) => {
      if (!state.isLocked || state.lockedLostCount === 0) { return '' }
      if (state.lockedLostCount >= 10) { return '⚠️ 目标已丢失，建议重新锁定' }
      if (state.lockedLostCount >= 5) { return '⚠️ 目标可能已离开画面' }
      return ''
    }
  },

  actions: {
    // / 🎯 启动状态轮询：每 2 秒同步一次后端跟踪状态
    startStatusPolling() {
      this.stopStatusPolling()
      this._statusPollTimer = setInterval(async () => {
        if (!this.isTracking) { return }
        try {
          const status = await this.getStatus()
          if (status) {
            // 同步后端锁定状态和丢失计数
            this.isLocked = status.is_locked || false
            this.lockedLostCount = status.locked_lost_count || 0
            // 🎯 自动解锁：连续丢失超过 250 帧（约 30 秒@120ms间隔），给原目标足够恢复时间
            if (this.isLocked && this.lockedLostCount > 250) {
              console.warn('[aiTrackingStore] 目标连续丢失超过30秒，自动解除锁定')
              await this.unlockTarget()
              this.setStatus('目标已丢失超30秒，锁定已自动解除', true)
            } else if (this.isLocked && this.lockedLostCount > 15) {
              this.setStatus('目标丢失中，保持锁定等待恢复', true)
            }
          }
        } catch (e) {
          // 轮询失败不报错
        }
      }, 2000)
    },

    stopStatusPolling() {
      if (this._statusPollTimer) {
        clearInterval(this._statusPollTimer)
        this._statusPollTimer = null
      }
    },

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
      if (this.modelLoaded) { return true }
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
        this.startStatusPolling() // 🎯 启动状态轮询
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
        this.stopStatusPolling() // 🎯 停止轮询
        await aiTrackingService.stopDeviceAiTracking(deviceId)
        this.isTracking = false
        this.isLocked = false
        this.lockedLostCount = 0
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

    async lockTarget() {
      try {
        await aiTrackingService.lockTarget()
        this.isLocked = true
        this.lockedLostCount = 0
        this.setStatus('已锁定当前目标，摄像头将只跟随该目标', false)
        return true
      } catch (error) {
        const msg = error?.message || error?.toString?.() || String(error)
        this.setStatus('锁定目标失败: ' + msg, true)
        return false
      }
    },

    async unlockTarget() {
      try {
        await aiTrackingService.unlockTarget()
        this.isLocked = false
        this.lockedLostCount = 0
        this.setStatus('锁定已解除', false)
        return true
      } catch (error) {
        const msg = error?.message || error?.toString?.() || String(error)
        this.setStatus('解除锁定失败: ' + msg, true)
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
      this.stopStatusPolling()
      this.isTracking = false
      this.modelLoaded = false
      this.modelLoading = false
      this.modelPath = ''
      this.targetDeviceId = ''
      this.targetType = 'person'
      this.trackingStatus = null
      this.statusMessage = ''
      this.isError = false
      this.isLocked = false
      this.lockedLostCount = 0
    }
  }
})
