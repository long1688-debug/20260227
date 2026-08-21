import { ref, computed, onUnmounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'

const TRIAL_MINUTES = 30
const WARNING_MINUTES = 5
const STORAGE_KEYS = {
  START: 'trial_start',
  END: 'trial_end',
  MODE: 'trial_mode'
}

const trialActive = ref(false)
const trialStartTime = ref(0)
const trialEndTime = ref(0)
const remainingMs = ref(0)
const expired = ref(false)
const warned = ref(false)

let countdownTimer = null

function _clearTimer() {
  if (countdownTimer) {
    clearInterval(countdownTimer)
    countdownTimer = null
  }
}

function _tick() {
  const now = Date.now()
  const diff = trialEndTime.value - now
  remainingMs.value = Math.max(0, diff)

  if (diff <= 0) {
    expired.value = true
    trialActive.value = false
    _clearTimer()
    _clearStorage()
    return
  }

  const remainingMin = diff / (60 * 1000)
  if (remainingMin <= WARNING_MINUTES && !warned.value) {
    warned.value = true
    ElMessageBox.alert(
      `试用时间仅剩 ${Math.ceil(remainingMin)} 分钟，即将到期，请尽快激活许可证。`,
      '试用即将到期',
      { type: 'warning', confirmButtonText: '我知道了' }
    ).catch(() => { })
  }
}

function _startCountdown() {
  _clearTimer()
  _tick()
  countdownTimer = setInterval(_tick, 1000)
}

function _clearStorage() {
  localStorage.removeItem(STORAGE_KEYS.START)
  localStorage.removeItem(STORAGE_KEYS.END)
  localStorage.removeItem(STORAGE_KEYS.MODE)
}

function _saveStorage() {
  localStorage.setItem(STORAGE_KEYS.START, trialStartTime.value.toString())
  localStorage.setItem(STORAGE_KEYS.END, trialEndTime.value.toString())
  localStorage.setItem(STORAGE_KEYS.MODE, 'true')
}

function _loadFromStorage() {
  const end = localStorage.getItem(STORAGE_KEYS.END)
  const start = localStorage.getItem(STORAGE_KEYS.START)
  const mode = localStorage.getItem(STORAGE_KEYS.MODE)
  if (mode === 'true' && end && start) {
    const endTime = parseInt(end, 10)
    const startTime = parseInt(start, 10)
    if (endTime > Date.now()) {
      trialStartTime.value = startTime
      trialEndTime.value = endTime
      trialActive.value = true
      expired.value = false
      warned.value = (endTime - Date.now()) / (60 * 1000) <= WARNING_MINUTES
      _startCountdown()
      return true
    } else {
      _clearStorage()
    }
  }
  return false
}

function initFromBackend(trialInfo) {
  if (!trialInfo) return false
  const now = Date.now()
  const end = trialInfo.end_time || (now + trialInfo.remaining)
  if (end <= now) {
    expired.value = true
    trialActive.value = false
    _clearStorage()
    return false
  }
  trialStartTime.value = trialInfo.start_time || now
  trialEndTime.value = end
  trialActive.value = true
  expired.value = false
  warned.value = (end - now) / (60 * 1000) <= WARNING_MINUTES
  _saveStorage()
  _startCountdown()
  return true
}

function startTrial() {
  const now = Date.now()
  trialStartTime.value = now
  trialEndTime.value = now + TRIAL_MINUTES * 60 * 1000
  trialActive.value = true
  expired.value = false
  warned.value = false
  _saveStorage()
  _startCountdown()
  ElMessage.success(`已开始 ${TRIAL_MINUTES} 分钟试用`)
}

function stopTrial() {
  trialActive.value = false
  expired.value = false
  warned.value = false
  remainingMs.value = 0
  _clearTimer()
  _clearStorage()
}

function restoreFromStorage() {
  return _loadFromStorage()
}

const remainingFormatted = computed(() => {
  const ms = remainingMs.value
  if (ms <= 0) return '00:00'
  const totalSec = Math.floor(ms / 1000)
  const min = Math.floor(totalSec / 60)
  const sec = totalSec % 60
  return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
})

const remainingMinutes = computed(() => {
  return Math.ceil(remainingMs.value / (60 * 1000))
})

const isWarning = computed(() => {
  if (!trialActive.value) return false
  return remainingMs.value > 0 && remainingMs.value / (60 * 1000) <= WARNING_MINUTES
})

onUnmounted(() => {
  _clearTimer()
})

export function useTrial() {
  return {
    TRIAL_MINUTES,
    trialActive,
    trialStartTime,
    trialEndTime,
    remainingMs,
    remainingFormatted,
    remainingMinutes,
    expired,
    isWarning,
    startTrial,
    stopTrial,
    initFromBackend,
    restoreFromStorage
  }
}
