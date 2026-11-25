import { defineStore } from 'pinia'
import { invoke } from '@tauri-apps/api/core'

const STORAGE_KEY = 'adaptive_vision_params'

const DEFAULT_PARAMS = {
  version: 0,
  updatedAt: new Date().toISOString(),

  attentionBaseline: {
    eyeOpennessMean: 0.6,
    eyeOpennessStd: 0.15,
    headYawMean: 0,
    headYawStd: 15,
    sampleCount: 0,
    calibrated: false,
  },

  yoloThreshold: {
    value: 0.5,
    confidenceDist: new Array(10).fill(0),
    adaptiveEnabled: false,
  },

  poseRuleThresholds: {},

  fireDetectionParams: {
    rMin: 150,
    rOverG: 1.5,
    rOverB: 2.0,
    rHigh: 200,
    smokeBrightnessMin: 150,
    smokeBrightnessMax: 240,
    smokeSaturationMax: 50,
    calibrated: false,
  },

  trackerConfThreshold: {
    value: 0.25,
    adaptiveEnabled: false,
  },
}

function loadInitialParams() {
  const params = JSON.parse(JSON.stringify(DEFAULT_PARAMS))
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (raw) {
      return { ...params, ...JSON.parse(raw) }
    }
  } catch (_) { }
  return params
}

export const useAdaptiveParamsStore = defineStore('adaptiveParams', {
  state: () => ({
    params: loadInitialParams(),
    loaded: false,
  }),

  getters: {
    isCalibrated: (state) => state.params.attentionBaseline.calibrated,
    attentionBaseline: (state) => state.params.attentionBaseline,
    yoloThresholdValue: (state) =>
      state.params.yoloThreshold.adaptiveEnabled
        ? state.params.yoloThreshold.value
        : 0.5,
    trackerConfValue: (state) =>
      state.params.trackerConfThreshold.adaptiveEnabled
        ? state.params.trackerConfThreshold.value
        : 0.25,
    fireParams: (state) => state.params.fireDetectionParams,
    poseRuleThreshold: (state) => (ruleId) =>
      state.params.poseRuleThresholds[ruleId]?.threshold ?? null,
  },

  actions: {
    loadFromLocalStorage() {
      try {
        const raw = localStorage.getItem(STORAGE_KEY)
        if (raw) {
          const saved = JSON.parse(raw)
          this.params = { ...DEFAULT_PARAMS, ...saved }
          this.loaded = true
        }
      } catch (e) {
        console.warn('[AdaptiveParams] localStorage 加载失败:', e)
      }
    },

    saveToLocalStorage() {
      try {
        this.params.version += 1
        this.params.updatedAt = new Date().toISOString()
        localStorage.setItem(STORAGE_KEY, JSON.stringify(this.params))
      } catch (e) {
        console.warn('[AdaptiveParams] localStorage 保存失败:', e)
      }
    },

    async loadFromRust() {
      try {
        const saved = await invoke('load_adaptive_params')
        if (saved) {
          this.params = { ...DEFAULT_PARAMS, ...saved }
          this.loaded = true
        }
      } catch (e) {
        // Rust 命令可能不存在（如学生端），静默降级
      }
    },

    async saveToRust() {
      try {
        await invoke('save_adaptive_params', { params: this.params })
      } catch (e) {
        // 静默降级到 localStorage
      }
    },

    async save() {
      this.saveToLocalStorage()
      await this.saveToRust()
    },

    async load() {
      this.loadFromLocalStorage()
      await this.loadFromRust()
    },

    updateAttentionBaseline(baseline) {
      this.params.attentionBaseline = { ...this.params.attentionBaseline, ...baseline }
    },

    updateYoloThreshold(thresholdData) {
      this.params.yoloThreshold = { ...this.params.yoloThreshold, ...thresholdData }
    },

    updateTrackerConf(value) {
      this.params.trackerConfThreshold.value = value
    },

    learnRuleThreshold(ruleId, stats) {
      this.params.poseRuleThresholds[ruleId] = stats
    },

    updateFireParams(params) {
      this.params.fireDetectionParams = { ...this.params.fireDetectionParams, ...params }
    },

    reset() {
      this.params = JSON.parse(JSON.stringify(DEFAULT_PARAMS))
      this.saveToLocalStorage()
    },
  },
})
