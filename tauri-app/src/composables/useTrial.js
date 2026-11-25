import { ref, computed, onUnmounted, getCurrentInstance } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'

export const TRIAL_MINUTES = 30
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

// 🎯 到期统一通知
// 开始试用后 LicenseGuard 会被卸载（TeacherWindow 里 v-if="!licenseVerified"），
// 挂在组件上的 watch(expired) 收不到到期事件，到期就"什么也没发生"。
// 因此由本模块（模块级作用域，不随组件销毁）在到期时回调常驻的组件（TeacherWindow）。
let expiredHandler = null
let expiredNotified = false

export function setTrialExpiredHandler(handler) {
  expiredHandler = typeof handler === 'function' ? handler : null
}

function _notifyExpired() {
  if (expiredNotified) {return}
  expiredNotified = true
  try {
    if (expiredHandler) {expiredHandler()}
  } catch (err) {
    console.error('[useTrial] 试用到期处理失败:', err)
  }
}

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
    _notifyExpired()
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
    } 
      _clearStorage()
    
  }
  return false
}

function initFromBackend(trialInfo) {
  if (!trialInfo) {return false}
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
  expiredNotified = false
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
  expiredNotified = false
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
  if (ms <= 0) {return '00:00'}
  const totalSec = Math.floor(ms / 1000)
  const min = Math.floor(totalSec / 60)
  const sec = totalSec % 60
  return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
})

const remainingMinutes = computed(() => {
  return Math.ceil(remainingMs.value / (60 * 1000))
})

const isWarning = computed(() => {
  if (!trialActive.value) {return false}
  return remainingMs.value > 0 && remainingMs.value / (60 * 1000) <= WARNING_MINUTES
})

export function useTrial() {
  if (getCurrentInstance()) {
    onUnmounted(() => {
      _clearTimer()
    })
  }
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
    restoreFromStorage,
    setTrialExpiredHandler
  }
}
