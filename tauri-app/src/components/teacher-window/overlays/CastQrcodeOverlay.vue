<template>
  <div
    v-if="castStore.enabled"
    class="cast-overlay"
  >
    <div class="cast-panel">
      <div class="cast-header">
        <span class="cast-icon">📱</span>
        <span class="cast-title">手机投屏</span>
        <button
          class="cast-close"
          @click="closeAll"
        >
          ✕
        </button>
      </div>

      <div class="cast-content">
        <!-- IP 选择（多网卡时显示） -->
        <div
          v-if="ipCandidates.length > 1"
          class="ip-select-section"
        >
          <label class="ip-label">本机 IP</label>
          <select
            v-model="selectedIp"
            class="ip-select"
          >
            <option
              v-for="c in ipCandidates"
              :key="c.ip"
              :value="c.ip"
            >
              {{ c.is_wireless ? '📶' : '🔗' }} {{ c.name }} ({{ c.ip }})
            </option>
          </select>
        </div>
        <!-- 二维码展示区 -->
        <div class="qrcode-section">
          <div
            v-if="activeQrCode"
            class="qrcode-item active"
          >
            <div class="qrcode-wrapper">
              <img
                v-if="activeQrCode.imageUrl"
                :src="activeQrCode.imageUrl"
                alt="投屏二维码"
              >
              <div
                v-else
                class="qrcode-placeholder"
              >
                二维码生成中...
              </div>
            </div>
            <div class="qrcode-info">
              <span class="qrcode-label">等待连接...</span>
              <span class="qrcode-id">ID: {{ activeQrCode.streamId }}</span>
            </div>
          </div>
          <div
            v-else
            class="no-qrcode"
          >
            <p>点击工具栏"📱 投屏"按钮生成二维码</p>
          </div>
        </div>

        <!-- 历史二维码列表（可切换显示） -->
        <div
          v-if="castStore.qrCodes.length > 1"
          class="qrcode-list"
        >
          <div class="list-header">
            <span>多个二维码</span>
            <button
              class="clear-btn"
              @click="clearAll"
            >
              清除全部
            </button>
          </div>
          <div
            v-for="(qr, index) in castStore.qrCodes"
            :key="qr.sessionId"
            class="qrcode-mini"
            :class="{ active: activeQrCode?.sessionId === qr.sessionId }"
            @click="setActive(qr.sessionId)"
          >
            <img
              v-if="qr.imageUrl"
              :src="qr.imageUrl"
              alt=""
            >
            <span>二维码 {{ index + 1 }}</span>
          </div>
        </div>
      </div>

      <div class="cast-footer">
        <button
          class="generate-btn"
          @click="generateNewQrCode"
        >
          <span>➕</span> 生成新二维码
        </button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted } from 'vue'
import { useCastStore } from '@/stores/castStore'
import { generateCastQrcode, getLanIpCandidates } from '@/services/mobileScreenService'
import { ElMessage } from 'element-plus'
import { generateQrCodeDataUrl } from '@/utils/qrcodeGenerator'

const castStore = useCastStore()

// 本机局域网 IP 候选（WLAN 优先），供用户选择
const ipCandidates = ref([])
const selectedIp = ref('')
onMounted(async () => {
  const list = await getLanIpCandidates()
  ipCandidates.value = list
  if (list.length > 0) {
    selectedIp.value = list[0].ip
  }
})

// 当前显示的二维码
const activeQrCode = computed(() => {
  if (castStore.qrCodes.length === 0) {return null}
  const active = castStore.qrCodes.find(qr => qr.sessionId === castStore.activeSessionId)
  return active || castStore.qrCodes[castStore.qrCodes.length - 1]
})

// 生成新二维码
async function generateNewQrCode() {
  try {
    const data = await generateCastQrcode(undefined, selectedIp.value || undefined)

    // 使用本地库生成二维码图片，替代外部API
    const imageUrl = await generateQrCodeDataUrl(data.cast_page_url, 300)

    const qrCode = {
      sessionId: data.session_id,
      streamId: data.stream_id,
      imageUrl: imageUrl,
      castPageUrl: data.cast_page_url,
      createdAt: Date.now()
    }

    castStore.addQrCode(qrCode)
    castStore.setActiveSession(qrCode.sessionId)

    console.log('[手机投屏] 新二维码已生成:', qrCode)
    ElMessage.success('新二维码已生成，请用手机扫描')
  } catch (error) {
    console.error('[手机投屏] 生成二维码失败:', error)
    ElMessage.error('生成二维码失败')
  }
}

// 设置当前显示的二维码
function setActive(sessionId) {
  castStore.setActiveSession(sessionId)
}

// 关闭投屏覆盖层
function closeAll() {
  castStore.hideCast()
}

// 清除所有二维码
function clearAll() {
  castStore.clearAllQrCodes()
}
</script>

<style scoped>
.cast-overlay {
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
  padding-top: 80px;
}

.cast-panel {
  pointer-events: auto;
  background: rgba(27, 38, 59, 0.95);
  border: 1px solid var(--oem-hover, #16202E);
  border-radius: 12px;
  padding: 16px;
  min-width: 280px;
  max-width: 360px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.4);
  backdrop-filter: blur(10px);
}

.cast-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 16px;
  padding-bottom: 8px;
  border-bottom: 1px solid rgba(65, 90, 119, 0.5);
}

.cast-icon {
  font-size: 20px;
}

.cast-title {
  flex: 1;
  font-size: 16px;
  font-weight: 600;
  color: var(--oem-text, #D6DFE9);
  margin-left: 8px;
}

.cast-close {
  background: none;
  border: none;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 18px;
  cursor: pointer;
  padding: 4px 8px;
  border-radius: 4px;
  transition: all 0.2s;
}

.cast-close:hover {
  color: var(--oem-text, #D6DFE9);
  background: rgba(255, 255, 255, 0.1);
}

.cast-content {
  margin-bottom: 12px;
}

.ip-select-section {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 12px;
  padding: 8px;
  background: rgba(65, 90, 119, 0.2);
  border-radius: 6px;
}

.ip-label {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  white-space: nowrap;
}

.ip-select {
  flex: 1;
  background: rgba(27, 38, 59, 0.8);
  border: 1px solid var(--oem-hover, #16202E);
  border-radius: 4px;
  color: var(--oem-text, #D6DFE9);
  font-size: 12px;
  padding: 4px 6px;
  outline: none;
}

.qrcode-section {
  display: flex;
  flex-direction: column;
  align-items: center;
}

.qrcode-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
}

.qrcode-wrapper {
  width: 200px;
  height: 200px;
  background: white;
  border-radius: 8px;
  padding: 8px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.qrcode-wrapper img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.qrcode-placeholder {
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 14px;
}

.qrcode-info {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}

.qrcode-label {
  font-size: 14px;
  color: var(--oem-text, #D6DFE9);
}

.qrcode-id {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
}

.no-qrcode {
  text-align: center;
  padding: 40px 20px;
  color: var(--oem-text-dim, #7D8DA1);
}

.no-qrcode p {
  font-size: 14px;
}

.qrcode-list {
  margin-top: 16px;
  padding-top: 12px;
  border-top: 1px solid rgba(65, 90, 119, 0.3);
}

.list-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}

.list-header span {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
}

.clear-btn {
  background: none;
  border: none;
  color: #ff6b6b;
  font-size: 12px;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 4px;
}

.clear-btn:hover {
  background: rgba(255, 107, 107, 0.2);
}

.qrcode-mini {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-radius: 6px;
  cursor: pointer;
  transition: background 0.2s;
}

.qrcode-mini:hover {
  background: rgba(255, 255, 255, 0.05);
}

.qrcode-mini.active {
  background: rgba(65, 90, 119, 0.3);
}

.qrcode-mini img {
  width: 40px;
  height: 40px;
  border-radius: 4px;
  background: white;
  padding: 2px;
}

.qrcode-mini span {
  font-size: 13px;
  color: var(--oem-text, #D6DFE9);
}

.cast-footer {
  display: flex;
  justify-content: center;
  padding-top: 8px;
  border-top: 1px solid rgba(65, 90, 119, 0.3);
}

.generate-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 16px;
  background: rgba(65, 90, 119, 0.5);
  border: 1px solid var(--oem-hover, #16202E);
  border-radius: 6px;
  color: var(--oem-text, #D6DFE9);
  font-size: 14px;
  cursor: pointer;
  transition: all 0.2s;
}

.generate-btn:hover {
  background: rgba(65, 90, 119, 0.7);
}
</style>
