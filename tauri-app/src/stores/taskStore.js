import { defineStore } from 'pinia'
import apiService from '@/services/apiService'

export const useTaskStore = defineStore('task', {
  state: () => ({
    tasks: []
  }),

  actions: {
    async fetchTasks() {
      try {
        const data = await apiService.get('/api/tasks')
        if (Array.isArray(data)) {
          this.tasks = data
        }
      } catch (error) {
        console.debug('[TaskStore] 服务器不可用，列表保持为空')
        this.tasks = []
      }
    },

    addTask(task) {
      const newTask = {
        id: Date.now(),
        ...task,
        status: 'draft',
        deadline: new Date().toISOString().slice(0, 16).replace('T', ' ')
      }
      this.tasks.push(newTask)
    },

    updateTask(id, updates) {
      const index = this.tasks.findIndex(t => t.id === id)
      if (index !== -1) {
        this.tasks[index] = { ...this.tasks[index], ...updates }
      }
    },

    deleteTask(id) {
      this.tasks = this.tasks.filter(t => t.id !== id)
    },

    publishTask(id) {
      const task = this.tasks.find(t => t.id === id)
      if (task) {
        task.status = 'published'
      }
    },

    closeTask(id) {
      const task = this.tasks.find(t => t.id === id)
      if (task) {
        task.status = 'closed'
      }
    }
  }
})
