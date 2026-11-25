import { defineStore } from 'pinia'
import apiService from '@/services/apiService'

const STORAGE_KEY = 'vision_feedback_samples'
const MAX_LOCAL_SAMPLES = 500

function generateId() {
  return `fb_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`
}

export const useFeedbackStore = defineStore('visionFeedback', {
  state: () => ({
    samples: [],
    pendingUpload: [],
    isAnnotating: false,
    selectMode: null,
    selectedBox: null,
    stats: {
      total: 0,
      confirm: 0,
      falsePositive: 0,
      modify: 0,
      missed: 0,
      relabel: 0,
    },
  }),

  getters: {
    hasPending: (state) => state.pendingUpload.length > 0,
    sampleCount: (state) => state.samples.length,
    isSelecting: (state) => state.selectMode !== null,
  },

  actions: {
    loadFromLocalStorage() {
      try {
        const raw = localStorage.getItem(STORAGE_KEY)
        if (raw) {
          const data = JSON.parse(raw)
          this.samples = data.samples || []
          this.stats = data.stats || this.stats
        }
      } catch (e) {
        console.warn('[FeedbackStore] 加载失败:', e)
      }
    },

    saveToLocalStorage() {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify({
          samples: this.samples.slice(-MAX_LOCAL_SAMPLES),
          stats: this.stats,
        }))
      } catch (e) {
        console.warn('[FeedbackStore] 保存失败:', e)
      }
    },

    addSample(sample) {
      const fullSample = {
        id: generateId(),
        timestamp: new Date().toISOString(),
        ...sample,
      }

      this.samples.push(fullSample)
      if (this.samples.length > MAX_LOCAL_SAMPLES) {
        this.samples.shift()
      }

      this.stats.total++
      if (this.stats[fullSample.annotationType] !== undefined) {
        this.stats[fullSample.annotationType]++
      }

      this.pendingUpload.push(fullSample)
      this.saveToLocalStorage()
      this.uploadPending()

      return fullSample
    },

    confirmDetection(imageData, detections, mode, modelVersion) {
      return this.addSample({
        imageBase64: imageData.base64,
        imageWidth: imageData.width,
        imageHeight: imageData.height,
        originalDetections: detections,
        correctedDetections: detections,
        annotationType: 'confirm',
        mode,
        modelVersion,
      })
    },

    markFalsePositive(imageData, detections, falseIndex, mode, modelVersion) {
      const corrected = detections.filter((_, i) => i !== falseIndex)
      return this.addSample({
        imageBase64: imageData.base64,
        imageWidth: imageData.width,
        imageHeight: imageData.height,
        originalDetections: detections,
        correctedDetections: corrected,
        annotationType: 'false_positive',
        feedbackLabel: `误报: ${detections[falseIndex]?.class || 'unknown'}`,
        mode,
        modelVersion,
      })
    },

    modifyDetection(imageData, originalDetections, correctedDetections, mode, modelVersion) {
      return this.addSample({
        imageBase64: imageData.base64,
        imageWidth: imageData.width,
        imageHeight: imageData.height,
        originalDetections,
        correctedDetections,
        annotationType: 'modify',
        mode,
        modelVersion,
      })
    },

    addMissedDetection(imageData, originalDetections, newDetection, mode, modelVersion) {
      return this.addSample({
        imageBase64: imageData.base64,
        imageWidth: imageData.width,
        imageHeight: imageData.height,
        originalDetections,
        correctedDetections: [...originalDetections, newDetection],
        annotationType: 'missed',
        mode,
        modelVersion,
      })
    },

    relabelDetection(imageData, detections, index, newLabel, mode, modelVersion) {
      const corrected = detections.map((d, i) =>
        i === index ? { ...d, class: newLabel, label: newLabel } : d
      )
      return this.addSample({
        imageBase64: imageData.base64,
        imageWidth: imageData.width,
        imageHeight: imageData.height,
        originalDetections: detections,
        correctedDetections: corrected,
        annotationType: 'relabel',
        feedbackLabel: `${detections[index]?.class || 'unknown'} → ${newLabel}`,
        mode,
        modelVersion,
      })
    },

    async uploadPending() {
      if (this.pendingUpload.length === 0) {return}

      const batch = this.pendingUpload.splice(0, 10)
      try {
        for (const sample of batch) {
          await apiService.post('/api/feedback', sample)
        }
      } catch (e) {
        console.warn('[FeedbackStore] 上传失败，样本将重试:', e.message)
        this.pendingUpload.unshift(...batch)
      }
    },

    clearAll() {
      this.samples = []
      this.pendingUpload = []
      this.stats = { total: 0, confirm: 0, falsePositive: 0, modify: 0, missed: 0, relabel: 0 }
      this.saveToLocalStorage()
    },

    setSelectMode(mode) {
      this.selectMode = mode
      this.selectedBox = null
    },

    clearSelectMode() {
      this.selectMode = null
      this.selectedBox = null
    },
  },
})
