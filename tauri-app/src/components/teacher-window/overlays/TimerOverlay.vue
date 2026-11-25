<template>
  <div
    v-if="store.timer.enabled"
    class="timer-overlay"
  >
    <div class="timer-panel">
      <div class="timer-header">
        <span class="timer-icon">⏱️</span>
        <span class="timer-title">计时器</span>
        <button
          class="timer-close"
          @click="store.toggleTimer(false)"
        >
          ✕
        </button>
      </div>
      <div class="timer-display">
        <span class="timer-value">{{ store.formattedTimer }}</span>
      </div>
      <div class="timer-controls">
        <button 
          class="control-btn start" 
          :disabled="store.timer.running"
          @click="store.startTimer()"
        >
          ▶️ 开始
        </button>
        <button 
          class="control-btn pause" 
          :disabled="!store.timer.running"
          @click="store.pauseTimer()"
        >
          ⏸️ 暂停
        </button>
        <button
          class="control-btn reset"
          @click="store.resetTimer()"
        >
          🔄 重置
        </button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { onMounted, onUnmounted } from 'vue'
import { useAidToolsStore } from '@/stores/aidToolsStore'

const store = useAidToolsStore()

let timerInterval = null

onMounted(() => {
  timerInterval = setInterval(() => {
    store.incrementTimer()
  }, 1000)
})

onUnmounted(() => {
  if (timerInterval) {
    clearInterval(timerInterval)
  }
})
</script>

<style scoped>
.timer-overlay {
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
  padding-top: 50px;
}

.timer-panel {
  background: rgba(27, 38, 59, 0.95);
  border: 1px solid var(--oem-hover, #16202E);
  border-radius: 12px;
  padding: 20px 24px;
  pointer-events: auto;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
  min-width: 280px;
}

.timer-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 16px;
}

.timer-icon {
  font-size: 18px;
}

.timer-title {
  flex: 1;
  font-size: 14px;
  font-weight: 500;
  color: var(--oem-text, #D6DFE9);
}

.timer-close {
  background: transparent;
  border: none;
  color: #8B9CAF;
  cursor: pointer;
  font-size: 16px;
  padding: 2px 6px;
  border-radius: 4px;
  transition: background 0.2s;
}

.timer-close:hover {
  background: rgba(255, 255, 255, 0.1);
}

.timer-display {
  text-align: center;
  margin-bottom: 16px;
}

.timer-value {
  font-size: 48px;
  font-weight: bold;
  color: #4ECDC4;
  font-family: 'Courier New', monospace;
  text-shadow: 0 0 10px rgba(78, 205, 196, 0.5);
}

.timer-controls {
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
  background: #4CAF50;
  color: white;
}

.control-btn.start:hover:not(:disabled) {
  background: #45a049;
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
