<template>
  <div
    v-if="store.countdown.enabled"
    class="countdown-overlay"
  >
    <div class="countdown-panel">
      <div class="countdown-header">
        <span class="countdown-icon">⏳</span>
        <span class="countdown-title">倒计时</span>
        <button
          class="countdown-close"
          @click="store.toggleCountdown(false)"
        >
          ✕
        </button>
      </div>
      <div
        v-if="!store.countdown.running"
        class="countdown-input"
      >
        <input 
          v-model.number="inputHours" 
          type="number" 
          min="0" 
          max="99"
          class="input-hours"
          placeholder="时"
          @change="updateTime"
        >
        <span class="input-separator">:</span>
        <input 
          v-model.number="inputMinutes" 
          type="number" 
          min="0" 
          max="59"
          class="input-minutes"
          placeholder="分"
          @change="updateTime"
        >
        <span class="input-separator">:</span>
        <input 
          v-model.number="inputSeconds" 
          type="number" 
          min="0" 
          max="59"
          class="input-seconds"
          placeholder="秒"
          @change="updateTime"
        >
      </div>
      <div class="countdown-display">
        <span
          class="countdown-value"
          :class="{ 'warning': store.countdown.timeLeft <= 10 && store.countdown.timeLeft > 0, 'danger': store.countdown.timeLeft === 0 }"
        >
          {{ store.formattedCountdown }}
        </span>
      </div>
      <div class="countdown-controls">
        <button 
          class="control-btn start" 
          :disabled="store.countdown.running || store.countdown.timeLeft <= 0"
          @click="store.startCountdown()"
        >
          ▶️ 开始
        </button>
        <button 
          class="control-btn pause" 
          :disabled="!store.countdown.running"
          @click="store.pauseCountdown()"
        >
          ⏸️ 暂停
        </button>
        <button
          class="control-btn reset"
          @click="resetCountdown()"
        >
          🔄 重置
        </button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, watch, onMounted, onUnmounted } from 'vue'
import { useAidToolsStore } from '@/stores/aidToolsStore'

const store = useAidToolsStore()

const inputHours = ref(Math.floor(store.countdown.timeLeft / 3600))
const inputMinutes = ref(Math.floor((store.countdown.timeLeft % 3600) / 60))
const inputSeconds = ref(store.countdown.timeLeft % 60)

let countdownInterval = null

const updateTime = () => {
  const hours = inputHours.value || 0
  const minutes = inputMinutes.value || 0
  const seconds = inputSeconds.value || 0
  store.updateCountdownTime(hours, minutes, seconds)
}

const resetCountdown = () => {
  store.resetCountdown()
  inputHours.value = Math.floor(store.countdown.timeLeft / 3600)
  inputMinutes.value = Math.floor((store.countdown.timeLeft % 3600) / 60)
  inputSeconds.value = store.countdown.timeLeft % 60
}

watch(() => store.countdown.timeLeft, (val) => {
  inputHours.value = Math.floor(val / 3600)
  inputMinutes.value = Math.floor((val % 3600) / 60)
  inputSeconds.value = val % 60
})

onMounted(() => {
  countdownInterval = setInterval(() => {
    store.decrementCountdown()
  }, 1000)
})

onUnmounted(() => {
  if (countdownInterval) {
    clearInterval(countdownInterval)
  }
})
</script>

<style scoped>
.countdown-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 99990;
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 100px;
}

.countdown-panel {
  background: rgba(27, 38, 59, 0.95);
  border: 1px solid var(--oem-hover, #16202E);
  border-radius: 12px;
  padding: 20px 24px;
  pointer-events: auto;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
  min-width: 280px;
}

.countdown-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 16px;
}

.countdown-icon {
  font-size: 18px;
}

.countdown-title {
  flex: 1;
  font-size: 14px;
  font-weight: 500;
  color: var(--oem-text, #D6DFE9);
}

.countdown-close {
  background: transparent;
  border: none;
  color: #8B9CAF;
  cursor: pointer;
  font-size: 16px;
  padding: 2px 6px;
  border-radius: 4px;
  transition: background 0.2s;
}

.countdown-close:hover {
  background: rgba(255, 255, 255, 0.1);
}

.countdown-input {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin-bottom: 16px;
}

.input-hours,
.input-minutes,
.input-seconds {
  width: 50px;
  padding: 8px 8px;
  background: #2E3A4E;
  border: 1px solid var(--oem-hover, #16202E);
  border-radius: 6px;
  color: var(--oem-text, #D6DFE9);
  font-size: 16px;
  text-align: center;
  font-family: 'Courier New', monospace;
}

.input-hours:focus,
.input-minutes:focus,
.input-seconds:focus {
  outline: none;
  border-color: #4ECDC4;
}

.input-separator {
  font-size: 24px;
  color: #4ECDC4;
  font-weight: bold;
}

.countdown-display {
  text-align: center;
  margin-bottom: 16px;
}

.countdown-value {
  font-size: 48px;
  font-weight: bold;
  color: #FF6B6B;
  font-family: 'Courier New', monospace;
  text-shadow: 0 0 10px rgba(255, 107, 107, 0.5);
}

.countdown-value.warning {
  color: #FFD93D;
  text-shadow: 0 0 15px rgba(255, 217, 61, 0.7);
  animation: pulse 1s infinite;
}

.countdown-value.danger {
  color: #FF6B6B;
  text-shadow: 0 0 20px rgba(255, 107, 107, 0.8);
  animation: blink 0.5s infinite;
}

@keyframes pulse {
  0%, 100% { transform: scale(1); }
  50% { transform: scale(1.05); }
}

@keyframes blink {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}

.countdown-controls {
  display: flex;
  gap: 8px;
  justify-content: center;
}

.control-btn {
  padding: 8px 16px;
  border: none;
  border-radius: 6px;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s;
  display: flex;
  align-items: center;
  gap: 4px;
}

.control-btn.start {
  background: #FF6B6B;
  color: white;
}

.control-btn.start:hover:not(:disabled) {
  background: #ee5a5a;
}

.control-btn.pause {
  background: #FF9800;
  color: white;
}

.control-btn.pause:hover:not(:disabled) {
  background: #f57c00;
}

.control-btn.reset {
  background: #2E3A4E;
  color: var(--oem-text, #D6DFE9);
  border: 1px solid var(--oem-hover, #16202E);
}

.control-btn.reset:hover {
  background: #3E4A5E;
}

.control-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
</style>
