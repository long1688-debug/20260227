import { defineStore } from 'pinia'

export const useCastStore = defineStore('cast', {
  state: () => ({
    enabled: false,
    qrCodes: [],
    activeSessionId: null
  }),

  getters: {
    activeQrCode: (state) => {
      if (state.qrCodes.length === 0) {return null}
      return state.qrCodes.find(qr => qr.sessionId === state.activeSessionId) 
        || state.qrCodes[state.qrCodes.length - 1]
    },
    connectedCount: (state) => {
      return state.qrCodes.filter(qr => qr.connected).length
    }
  },

  actions: {
    showCast() {
      this.enabled = true
    },
    hideCast() {
      this.enabled = false
    },
    toggleCast() {
      this.enabled = !this.enabled
    },
    addQrCode(qrCode) {
      this.qrCodes.push(qrCode)
      this.activeSessionId = qrCode.sessionId
    },
    removeQrCode(sessionId) {
      const index = this.qrCodes.findIndex(qr => qr.sessionId === sessionId)
      if (index > -1) {
        this.qrCodes.splice(index, 1)
        if (this.activeSessionId === sessionId) {
          this.activeSessionId = this.qrCodes.length > 0 
            ? this.qrCodes[this.qrCodes.length - 1].sessionId 
            : null
        }
      }
    },
    setActiveSession(sessionId) {
      this.activeSessionId = sessionId
    },
    markConnected(sessionId, deviceName) {
      const qr = this.qrCodes.find(qr => qr.sessionId === sessionId)
      if (qr) {
        qr.connected = true
        qr.deviceName = deviceName
      }
    },
    markDisconnected(sessionId) {
      const qr = this.qrCodes.find(qr => qr.sessionId === sessionId)
      if (qr) {
        qr.connected = false
      }
    },
    clearAllQrCodes() {
      this.qrCodes = []
      this.activeSessionId = null
    },
    clearDisconnected() {
      this.qrCodes = this.qrCodes.filter(qr => qr.connected)
      if (this.qrCodes.length === 0) {
        this.activeSessionId = null
      } else if (!this.qrCodes.find(qr => qr.sessionId === this.activeSessionId)) {
        this.activeSessionId = this.qrCodes[this.qrCodes.length - 1].sessionId
      }
    }
  }
})
