import { defineStore } from 'pinia'
import api from '../api'

export const useUserStore = defineStore('user', {
  state: () => ({
    token: localStorage.getItem('token') || null,
    userInfo: null
  }),

  getters: {
    isLoggedIn: (state) => !!state.token
  },

  actions: {
    async login(username, password) {
      try {
        const response = await api.post('/auth/login', { username, password })
        console.log('登录响应:', response)
        // 拦截器已返回 response.data，即 { code: 200, data: { token, user } }
        this.token = response.data.token
        this.userInfo = response.data.user
        localStorage.setItem('token', response.data.token)
        console.log('token已保存:', response.data.token)
        return response
      } catch (error) {
        console.error('登录store错误:', error)
        throw error
      }
    },

    async getUserInfo() {
      try {
        const response = await api.get('/auth/me')
        this.userInfo = response.data
        return response
      } catch (error) {
        throw error
      }
    },

    async changePassword(oldPassword, newPassword) {
      try {
        const response = await api.post('/auth/change-password', { oldPassword, newPassword })
        return response
      } catch (error) {
        throw error
      }
    },

    logout() {
      this.token = null
      this.userInfo = null
      localStorage.removeItem('token')
    }
  }
})
