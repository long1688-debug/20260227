import { defineStore } from 'pinia'

export const useTrainingStore = defineStore('training', {
  state: () => ({
    trainings: []
  }),

  actions: {
    async fetchTrainings() {
      try {
        // 从 localStorage 加载训练数据，无数据时返回空数组
        const data = localStorage.getItem('trainings')
        this.trainings = data ? JSON.parse(data) : []
      } catch (error) {
        console.debug('[TrainingStore] 本地加载失败，列表保持为空')
        this.trainings = []
      }
    },

    addTraining(training) {
      const newTraining = {
        id: Date.now(),
        ...training,
        status: 'pending',
        studentCount: 0,
        progress: 0
      }
      this.trainings.push(newTraining)
    },

    updateTraining(id, updates) {
      const index = this.trainings.findIndex(t => t.id === id)
      if (index !== -1) {
        this.trainings[index] = { ...this.trainings[index], ...updates }
      }
    },

    deleteTraining(id) {
      this.trainings = this.trainings.filter(t => t.id !== id)
    },

    startTraining(id) {
      const training = this.trainings.find(t => t.id === id)
      if (training) {
        training.status = 'ongoing'
      }
    },

    completeTraining(id) {
      const training = this.trainings.find(t => t.id === id)
      if (training) {
        training.status = 'completed'
        training.progress = 100
      }
    },

    updateProgress(id, progress) {
      const training = this.trainings.find(t => t.id === id)
      if (training) {
        training.progress = progress
      }
    }
  }
})
