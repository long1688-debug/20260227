import { defineStore } from 'pinia'

export const useAidToolsStore = defineStore('aidTools', {
  state: () => ({
    timer: {
      enabled: false,
      running: false,
      seconds: 0
    },
    countdown: {
      enabled: false,
      running: false,
      minutes: 5,
      seconds: 0,
      timeLeft: 300
    },
    spotlight: {
      enabled: false,
      size: 150,
      opacity: 0.6,
      color: '#FFFFFF',
      followMouse: true,
      x: 50,
      y: 50,
      borderColor: '#FFD700',
      borderWidth: 2
    },
    logo: {
      enabled: false,
      text: '智慧课堂',
      position: 'top-left',
      color: '#FFFFFF',
      type: 'text',
      iconUrl: ''
    }
  }),

  getters: {
    formattedTimer: (state) => {
      const h = Math.floor(state.timer.seconds / 3600)
      const m = Math.floor((state.timer.seconds % 3600) / 60)
      const s = state.timer.seconds % 60
      return `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`
    },
    formattedCountdown: (state) => {
      const h = Math.floor(state.countdown.timeLeft / 3600)
      const m = Math.floor((state.countdown.timeLeft % 3600) / 60)
      const s = state.countdown.timeLeft % 60
      return `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`
    }
  },

  actions: {
    toggleTimer(enabled) {
      this.timer.enabled = enabled
      if (!enabled) {
        this.timer.running = false
        this.timer.seconds = 0
      }
    },
    startTimer() {
      this.timer.running = true
    },
    pauseTimer() {
      this.timer.running = false
    },
    resetTimer() {
      this.timer.running = false
      this.timer.seconds = 0
    },
    incrementTimer() {
      if (this.timer.running) {
        this.timer.seconds++
      }
    },

    toggleCountdown(enabled) {
      this.countdown.enabled = enabled
      if (!enabled) {
        this.countdown.running = false
        this.countdown.timeLeft = this.countdown.minutes * 60 + this.countdown.seconds
      }
    },
    startCountdown() {
      if (this.countdown.timeLeft > 0) {
        this.countdown.running = true
      }
    },
    pauseCountdown() {
      this.countdown.running = false
    },
    resetCountdown() {
      this.countdown.running = false
      this.countdown.timeLeft = this.countdown.minutes * 60 + this.countdown.seconds
    },
    decrementCountdown() {
      if (this.countdown.running && this.countdown.timeLeft > 0) {
        this.countdown.timeLeft--
        if (this.countdown.timeLeft === 0) {
          this.countdown.running = false
        }
      }
    },
    updateCountdownTime(hours, minutes, seconds) {
      const h = hours || 0
      const m = minutes || 0
      const s = seconds || 0
      this.countdown.minutes = h * 60 + m
      this.countdown.seconds = s
      this.countdown.timeLeft = h * 3600 + m * 60 + s
    },

    toggleSpotlight(enabled) {
      this.spotlight.enabled = enabled
    },
    updateSpotlight(config) {
      Object.assign(this.spotlight, config)
    },

    toggleLogo(enabled) {
      this.logo.enabled = enabled
    },
    updateLogo(config) {
      Object.assign(this.logo, config)
    }
  }
})
