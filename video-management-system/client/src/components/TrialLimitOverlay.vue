<template>
  <!-- 剩余时间提示条（试用且未到期、未激活时显示） -->
  <Transition name="trial-fade">
    <div v-if="!expired && !activated && remaining > 0" class="trial-banner">
      <el-icon style="margin-right: 6px"><Timer /></el-icon>
      <span>试用剩余时间：{{ formattedRemaining }}</span>
    </div>
  </Transition>

  <!-- 到期全屏遮罩：阻断所有页面操作，并提供授权码激活入口 -->
  <div v-if="expired && !activated" class="trial-overlay">
    <div class="trial-overlay-card">
      <el-icon class="trial-overlay-icon"><Lock /></el-icon>
      <h2 class="trial-overlay-title">30 分钟使用时间已到</h2>
      <p class="trial-overlay-desc">本系统试用时长已用尽，请输入授权码激活后继续使用；没有授权码请联系管理员申请。</p>

      <div
        v-if="machineId"
        class="machine-line"
      >
        本机机器码：<code>{{ machineId }}</code>
      </div>

      <el-input
        v-model="activateForm.code"
        type="textarea"
        :rows="3"
        placeholder="请输入授权码（TTS- 开头）"
        :disabled="activating"
        class="activate-input"
      />
      <el-input
        v-model="activateForm.school"
        placeholder="学校名称（选填，激活后控制台自动同步）"
        :disabled="activating"
        class="activate-input"
        clearable
      />
      <el-button
        type="primary"
        size="large"
        class="activate-button"
        :loading="activating"
        @click="doActivate"
      >
        {{ activating ? '激活中...' : '激活' }}
      </el-button>
      <p
        v-if="activateError"
        class="activate-error"
      >
        {{ activateError }}
      </p>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onBeforeUnmount } from 'vue'
import { ElMessage } from 'element-plus'

// 30 分钟常量（与后端 VMS_TRIAL_MINUTES 保持一致；后端到期拦截为准，此处仅做展示与前端阻断）
const TRIAL_MS = 30 * 60 * 1000
const STORAGE_KEY = 'vms_trial_deadline'

const remaining = ref(0)
const expired = ref(false)
const activated = ref(false)
const machineId = ref('')
const activating = ref(false)
const activateError = ref('')
const activateForm = ref({ code: '', school: '' })
let timer = null

// 从后端获取权威状态（激活优先；未激活时取权威剩余时间，后端到期后业务接口 403）
async function loadFromServer() {
  try {
    const res = await fetch('/api/license/status')
    const body = await res.json()
    if (body?.success && body.data) {
      machineId.value = body.data.machine_id || ''
      if (body.data.activated) {
        // 已激活：不再计时、不再显示提示条/遮罩
        activated.value = true
        expired.value = false
        stopTimer()
        return
      }
      if (body.data.expired) {
        expired.value = true
        return
      }
      const r = typeof body.data.remainingMs === 'number' ? body.data.remainingMs : TRIAL_MS
      storeDeadline(Date.now() + r)
      remaining.value = r
      return
    }
  } catch (e) {
    // 后端不可达时退回本地倒计时
  }
  // 本地兜底：沿用上次截止时间，没有则从现在开始计 30 分钟
  const saved = localStorage.getItem(STORAGE_KEY)
  const savedMs = saved ? parseInt(saved, 10) : 0
  if (savedMs && savedMs > Date.now()) {
    remaining.value = savedMs - Date.now()
  } else {
    const deadline = Date.now() + TRIAL_MS
    storeDeadline(deadline)
    remaining.value = TRIAL_MS
  }
}

function storeDeadline(ms) {
  try { localStorage.setItem(STORAGE_KEY, String(ms)) } catch (e) { /* ignore */ }
}

function clearDeadline() {
  try { localStorage.removeItem(STORAGE_KEY) } catch (e) { /* ignore */ }
}

function tick() {
  if (activated.value) return
  // 校准：以持久化的截止时间为准
  const saved = localStorage.getItem(STORAGE_KEY)
  const savedMs = saved ? parseInt(saved, 10) : 0
  if (savedMs && savedMs > Date.now()) {
    remaining.value = savedMs - Date.now()
  } else if (savedMs && savedMs <= Date.now()) {
    remaining.value = 0
    expired.value = true
    stopTimer()
  } else {
    // localStorage 被清空（无 deadline）：按当前剩余继续递减，避免立即误锁
    remaining.value = Math.max(0, remaining.value - 1000)
    if (remaining.value <= 0) {
      expired.value = true
      stopTimer()
    }
  }
}

// 提交授权码激活：VMS 服务端代为调用许可证服务器（验签/产品匹配/绑定本机）
async function doActivate() {
  const code = (activateForm.value.code || '').trim()
  if (!code) {
    activateError.value = '请填写授权码'
    return
  }
  activating.value = true
  activateError.value = ''
  try {
    const res = await fetch('/api/license/activate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        code,
        user_name: (activateForm.value.school || '').trim()
      })
    })
    const body = await res.json().catch(() => null)
    if (body?.success) {
      activated.value = true
      expired.value = false
      clearDeadline()
      stopTimer()
      await loadFromServer()
      ElMessage.success('激活成功，系统已解锁')
    } else {
      activateError.value = body?.message || '激活失败，请检查授权码与网络后重试'
    }
  } catch (e) {
    activateError.value = '无法连接服务器，请检查网络后重试'
  } finally {
    activating.value = false
  }
}

const formattedRemaining = computed(() => {
  const total = Math.max(0, Math.floor(remaining.value / 1000))
  const m = String(Math.floor(total / 60)).padStart(2, '0')
  const s = String(total % 60).padStart(2, '0')
  return `${m}:${s}`
})

function stopTimer() {
  if (timer) { clearInterval(timer); timer = null }
}

onMounted(async () => {
  await loadFromServer()
  if (!expired.value && !activated.value) {
    timer = setInterval(tick, 1000)
  }
})

onBeforeUnmount(stopTimer)
</script>

<style scoped>
.trial-banner {
  position: fixed;
  bottom: 8px;
  right: 16px;
  z-index: 3000;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  background: transparent;
  color: #1f2937;
  font-size: 13px;
  font-weight: 500;
  pointer-events: none;
  text-shadow: 0 1px 3px rgba(0,0,0,.45);
}

.trial-overlay {
  position: fixed;
  inset: 0;
  z-index: 9999;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(15, 23, 42, .88);
  backdrop-filter: blur(4px);
}

.trial-overlay-card {
  width: 460px;
  max-width: 92vw;
  padding: 40px 36px;
  text-align: center;
  background: #fff;
  border-radius: 12px;
  box-shadow: 0 20px 60px rgba(0, 0, 0, .4);
}

.trial-overlay-icon {
  font-size: 48px;
  color: #f56c6c;
}

.trial-overlay-title {
  margin: 14px 0 8px;
  font-size: 22px;
  color: #1f2d3d;
}

.trial-overlay-desc {
  margin: 0;
  font-size: 14px;
  color: #909399;
  line-height: 1.7;
}

.machine-line {
  margin: 14px 0;
  padding: 8px 10px;
  font-size: 13px;
  color: #606266;
  background: #f5f7fa;
  border-radius: 6px;
}

.machine-line code {
  font-family: 'Consolas', 'Courier New', monospace;
  color: #303133;
  font-weight: 600;
}

.activate-input {
  margin-bottom: 12px;
  text-align: left;
}

.activate-button {
  width: 100%;
}

.activate-error {
  margin: 12px 0 0;
  font-size: 13px;
  color: #f56c6c;
  line-height: 1.6;
}

.trial-fade-enter-active,
.trial-fade-leave-active {
  transition: opacity .3s ease;
}

.trial-fade-enter-from,
.trial-fade-leave-to {
  opacity: 0;
}
</style>
