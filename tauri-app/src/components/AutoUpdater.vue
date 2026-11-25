<template>
  <div
    v-if="showUpdateDialog"
    class="update-dialog-overlay"
    @click.self="dismissDialog"
  >
    <div class="update-dialog">
      <!-- 标题栏 -->
      <div class="dialog-header">
        <h3>🔄 发现新版本</h3>
        <button
          class="close-btn"
          @click="dismissDialog"
        >
          ✕
        </button>
      </div>

      <!-- 版本信息 -->
      <div class="dialog-body">
        <div class="version-info">
          <span class="label">当前版本:</span>
          <span class="value">{{ currentVersion }}</span>
        </div>
        <div class="version-info">
          <span class="label">可用版本:</span>
          <span class="value highlight">{{ updateInfo?.version }}</span>
        </div>

        <!-- 更新内容 -->
        <div
          v-if="updateInfo?.notes"
          class="release-notes"
        >
          <h4>📋 更新内容</h4>
          <div
            class="notes-content"
            v-html="renderMarkdown(updateInfo.notes)"
          />
        </div>

        <!-- 下载进度 -->
        <div
          v-if="downloading"
          class="download-progress"
        >
          <div class="progress-bar">
            <div
              class="progress-fill"
              :style="{ width: downloadProgress + '%' }"
            />
          </div>
          <div class="progress-text">
            {{ downloadProgress }}% - {{ getStatusText() }}
          </div>
        </div>

        <!-- 错误信息 -->
        <div
          v-if="error"
          class="error-message"
        >
          ⚠️ {{ error }}
        </div>
      </div>

      <!-- 操作按钮 -->
      <div class="dialog-footer">
        <button
          v-if="!downloading && !installed"
          class="btn btn-primary"
          :disabled="updating"
          @click="startUpdate"
        >
          🚀 立即更新 ({{ getDownloadSize() }})
        </button>

        <button
          v-if="downloading"
          class="btn btn-secondary"
          :disabled="!canCancel"
          @click="cancelDownload"
        >
          取消下载
        </button>

        <button
          v-if="installed"
          class="btn btn-success"
          @click="restartApp"
        >
          ✅ 重启应用以完成更新
        </button>

        <button
          v-if="!downloading && !installed"
          class="btn btn-text"
          @click="dismissDialog"
        >
          稍后再说
        </button>

        <button
          v-if="showSkipButton"
          class="btn btn-text"
          @click="skipVersion"
        >
          跳过此版本
        </button>
      </div>
    </div>
  </div>

  <!-- 后台更新提示（非模态） -->
  <div
    v-if="showBackgroundNotice"
    class="background-notice"
  >
    <span>🔄 新版本 {{ updateInfo?.version }} 可用</span>
    <button @click="openUpdateDialog">
      查看详情
    </button>
    <button @click="dismissNotice">
      忽略
    </button>
  </div>
</template>

<script setup>
import { ref, onMounted, computed } from 'vue'
import { check, onUpdaterEvent } from '@tauri-apps/plugin-updater'

// 状态管理
const showUpdateDialog = ref(false)
const showBackgroundNotice = ref(false)
const currentVersion = ref('2.0.0')
const updateInfo = ref(null)
const downloading = ref(false)
const updating = ref(false)
const installed = ref(false)
const canCancel = ref(true)
const downloadProgress = ref(0)
const error = ref('')
const downloadEvent = ref(null)
/** 下载总字节数：来自 download 事件 Started.data.contentLength */
const downloadSize = ref(0)
let downloadedBytes = 0
let unlisten = null

// 计算属性
const showSkipButton = computed(() => {
  return !downloading.value && !installed.value && updateInfo.value?.version
})

// 生命周期
onMounted(async () => {
  try {
    // 获取当前版本（从 Tauri API）
    // const appVersion = await getVersion()
    // currentVersion.value = appVersion

    // 监听更新事件
    unlisten = await onUpdaterEvent(({ error, status }) => {
      downloadEvent.value = { error, status }

      switch (status) {
        case 'PENDING':
          console.log('[Updater] 更新待处理...')
          break
        case 'DONE':
          console.log('[Updater] 更新完成！')
          installed.value = true
          downloading.value = false
          break
        case 'ERROR':
          console.error('[Updater] 更新错误:', error)
          error.value = `更新失败: ${error}`
          downloading.value = false
          break
        case 'DOWNLOADING':
          // 进度在 progress 回调中处理
          break
      }
    })

    // 检查更新（静默模式，不弹窗）
    await performCheckUpdate(false)

  } catch (e) {
    console.error('[Updater] 初始化失败:', e)
  }
})

// 方法
async function performCheckUpdate(showDialog = true) {
  try {
    console.log('[Updater] 正在检查更新...')
    const update = await check()

    if (update?.available) {
      console.log(`[Updater] 发现新版本: ${update.version}`)
      updateInfo.value = update

      if (showDialog) {
        showUpdateDialog.value = true
      } else {
        // 静默模式下显示后台通知
        showBackgroundNotice.value = true

        // 5 秒后自动隐藏通知
        setTimeout(() => {
          showBackgroundNotice.value = false
        }, 10000)
      }
    } else {
      console.log('[Updater] 已是最新版本')
    }

  } catch (e) {
    console.error('[Updater] 检查更新失败:', e)
    // 静默失败，不干扰用户
  }
}

async function startUpdate() {
  try {
    downloading.value = true
    updating.value = true
    error.value = ''

    console.log('[Updater] 开始下载更新...')

    // 插件 v2 的进度事件挂在 download(onEvent) 上，install() 本身无参数。
    downloadedBytes = 0
    const update = updateInfo.value
    if (!update) {throw new Error('没有可用的更新包')}

    await update.download((progress) => {
      const { event, data } = progress
      switch (event) {
        case 'Started':
          downloadSize.value = data?.contentLength || 0
          console.log(`[Updater] 开始下载，总大小: ${formatBytes(downloadSize.value)}`)
          downloadProgress.value = 0
          break
        case 'Progress':
          // 事件里的 data 是本次分片字节数，需累加
          downloadedBytes += data?.chunkLength || 0
          if (downloadSize.value > 0) {
            downloadProgress.value = Math.min(100, Math.round((downloadedBytes / downloadSize.value) * 100))
          }
          break
        case 'Finished':
          downloadedBytes = downloadSize.value || downloadedBytes
          downloadProgress.value = 100
          break
      }
    })

    await update.install()

  } catch (e) {
    console.error('[Updater] 安装失败:', e)
    error.value = e.message || '安装过程出错'
    downloading.value = false
    updating.value = false
  }
}

function cancelDownload() {
  // 注意: Tauri updater 目前不支持取消下载
  // 这里只是关闭对话框，实际下载会继续
  showUpdateDialog.value = false
  downloading.value = false
}

function dismissDialog() {
  showUpdateDialog.value = false
}

function dismissNotice() {
  showBackgroundNotice.value = false
}

function openUpdateDialog() {
  showBackgroundNotice.value = false
  showUpdateDialog.value = true
}

function skipVersion() {
  // 将版本保存到 localStorage，下次不再提示
  if (updateInfo.value?.version) {
    localStorage.setItem('tts_skipped_version', updateInfo.value.version)
  }
  dismissDialog()
}

async function restartApp() {
  try {
    const { relaunch } = await import('@tauri-apps/api/process')
    await relaunch()
  } catch (e) {
    console.error('[Updater] 重启失败:', e)
    alert('请手动重启应用以完成更新')
  }
}

// 辅助函数
function renderMarkdown(text) {
  // 简单的 Markdown 转 HTML（生产环境应使用 marked 库）
  return text
    .replace(/^### (.*$)/gm, '<h4>$1</h4>')
    .replace(/^## (.*$)/gm, '<h3>$1</h3>')
    .replace(/^- (.*$)/gm, '<li>$1</li>')
    .replace(/\n/g, '<br>')
}

function formatBytes(bytes) {
  if (bytes === 0) {return '0 B'}
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i]
}

function getDownloadSize() {
  // Update 类没有 length 字段；真实大小来自 download 事件 Started.data.contentLength
  if (downloadSize.value > 0) {
    return formatBytes(downloadSize.value)
  }
  // 部分更新服务器在 rawJson 中给出包大小（字节或数值字符串）
  const raw = updateInfo.value?.rawJson
  const hinted = raw?.length ?? raw?.size ?? raw?.bundle_size
  const n = Number(hinted)
  if (Number.isFinite(n) && n > 0) {
    return `~${formatBytes(n)}`
  }
  return '~未知大小'
}

function getStatusText() {
  if (!downloadEvent.value) {return '准备中...'}

  const status = downloadEvent.value.status

  switch (status) {
    case 'PENDING': return '等待中...'
    case 'DOWNLOADING': return '正在下载...'
    case 'DOWNLOADED': return '下载完成'
    default: return status
  }
}
</script>

<style scoped>
.update-dialog-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.6);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 9999;
}

.update-dialog {
  background: white;
  border-radius: 12px;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.3);
  max-width: 500px;
  width: 90%;
  overflow: hidden;
}

.dialog-header {
  background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
  color: white;
  padding: 20px;
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.dialog-header h3 {
  margin: 0;
  font-size: 18px;
}

.close-btn {
  background: none;
  border: none;
  color: white;
  font-size: 24px;
  cursor: pointer;
  opacity: 0.8;
  transition: opacity 0.2s;
}

.close-btn:hover {
  opacity: 1;
}

.dialog-body {
  padding: 24px;
}

.version-info {
  margin-bottom: 16px;
  display: flex;
  justify-content: space-between;
}

.version-info .label {
  color: #666;
  font-weight: 500;
}

.version-info .value {
  font-family: monospace;
  font-weight: bold;
}

.version-info .highlight {
  color: #667eea;
  font-size: 18px;
}

.release-notes {
  margin: 20px 0;
  padding: 16px;
  background: #f8f9fa;
  border-radius: 8px;
  max-height: 200px;
  overflow-y: auto;
}

.release-notes h4 {
  margin-top: 0;
  margin-bottom: 12px;
  color: #333;
}

.notes-content {
  line-height: 1.6;
  color: #555;
  font-size: 14px;
}

.download-progress {
  margin: 20px 0;
}

.progress-bar {
  height: 8px;
  background: #e9ecef;
  border-radius: 4px;
  overflow: hidden;
  margin-bottom: 8px;
}

.progress-fill {
  height: 100%;
  background: linear-gradient(90deg, #667eea 0%, #764ba2 100%);
  transition: width 0.3s ease;
  border-radius: 4px;
}

.progress-text {
  text-align: center;
  font-size: 14px;
  color: #666;
}

.error-message {
  padding: 12px;
  background: #fff3cd;
  border: 1px solid #ffc107;
  border-radius: 6px;
  color: #856404;
  margin: 16px 0;
}

.dialog-footer {
  padding: 16px 24px;
  background: #f8f9fa;
  display: flex;
  gap: 12px;
  justify-content: flex-end;
}

.btn {
  padding: 10px 20px;
  border: none;
  border-radius: 6px;
  font-size: 14px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s;
}

.btn-primary {
  background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
  color: white;
}

.btn-primary:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(102, 126, 234, 0.4);
}

.btn-secondary {
  background: #6c757d;
  color: white;
}

.btn-success {
  background: #28a745;
  color: white;
}

.btn-text {
  background: transparent;
  color: #666;
}

.btn:hover:not(:disabled) {
  opacity: 0.9;
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

/* 后台通知样式 */
.background-notice {
  position: fixed;
  bottom: 20px;
  right: 20px;
  background: white;
  padding: 16px 20px;
  border-radius: 10px;
  box-shadow: 0 4px 20px rgba(0, 0, 0, 0.15);
  display: flex;
  align-items: center;
  gap: 16px;
  z-index: 9998;
  animation: slideInRight 0.3s ease;
}

.background-notice span {
  font-weight: 600;
  color: #333;
}

.background-notice button {
  padding: 6px 14px;
  border: none;
  border-radius: 5px;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.2s;
}

.background-notice button:first-of-type {
  background: #667eea;
  color: white;
}

.background-notice button:last-of-type {
  background: transparent;
  color: #666;
}

@keyframes slideInRight {
  from {
    transform: translateX(100%);
    opacity: 0;
  }
  to {
    transform: translateX(0);
    opacity: 1;
  }
}
</style>
