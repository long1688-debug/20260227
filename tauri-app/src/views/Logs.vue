<template>
  <div class="logs-view">
    <div class="logs-header">
      <h1>系统日志</h1>
      <div class="header-actions">
        <el-select
          v-model="levelFilter"
          placeholder="日志级别"
          clearable
          size="small"
          style="width: 120px"
        >
          <el-option
            label="全部"
            value=""
          />
          <el-option
            label="INFO"
            value="info"
          />
          <el-option
            label="WARN"
            value="warn"
          />
          <el-option
            label="ERROR"
            value="error"
          />
          <el-option
            label="DEBUG"
            value="debug"
          />
        </el-select>
        <el-input
          v-model="keyword"
          placeholder="搜索关键词"
          clearable
          size="small"
          style="width: 200px"
          :prefix-icon="Search"
        />
        <el-button
          size="small"
          @click="toggleAutoScroll"
        >
          <el-icon><Refresh /></el-icon> 自动滚动: {{ autoScroll ? '开' : '关' }}
        </el-button>
        <el-button
          size="small"
          @click="clearLogs"
        >
          <el-icon><Delete /></el-icon> 清空
        </el-button>
        <el-button
          size="small"
          @click="exportLogs"
        >
          <el-icon><Download /></el-icon> 导出
        </el-button>
      </div>
    </div>

    <div class="logs-stats">
      <el-tag size="small">
        总计: {{ logs.length }}
      </el-tag>
      <el-tag
        size="small"
        type="warning"
      >
        WARN: {{ countByLevel('warn') }}
      </el-tag>
      <el-tag
        size="small"
        type="danger"
      >
        ERROR: {{ countByLevel('error') }}
      </el-tag>
      <el-tag
        size="small"
        type="info"
      >
        INFO: {{ countByLevel('info') }}
      </el-tag>
    </div>

    <div
      ref="logContainerRef"
      class="log-container"
    >
      <div
        v-for="(log, index) in filteredLogs"
        :key="index"
        class="log-line"
        :class="`log-${log.level}`"
      >
        <span class="log-time">{{ log.time }}</span>
        <span
          class="log-level-tag"
          :class="`level-${log.level}`"
        >{{ log.level.toUpperCase() }}</span>
        <span class="log-source">[{{ log.source }}]</span>
        <span class="log-message">{{ log.message }}</span>
      </div>
      <div
        v-if="filteredLogs.length === 0"
        class="log-empty"
      >
        <el-empty
          description="暂无日志记录"
          :image-size="80"
        />
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, nextTick, watch } from 'vue'
import { Search, Refresh, Delete, Download } from '@element-plus/icons-vue'
import { ElMessage } from 'element-plus'

const logs = ref([])
const levelFilter = ref('')
const keyword = ref('')
const autoScroll = ref(true)
const logContainerRef = ref(null)
const pollTimer = null

const filteredLogs = computed(() => {
  return logs.value.filter(log => {
    if (levelFilter.value && log.level !== levelFilter.value) {return false}
    if (keyword.value && !log.message.toLowerCase().includes(keyword.value.toLowerCase())) {return false}
    return true
  })
})

const countByLevel = (level) => logs.value.filter(l => l.level === level).length

const formatTime = (ts) => {
  const d = new Date(ts)
  return d.toLocaleTimeString('zh-CN', { hour12: false }) + '.' + String(d.getMilliseconds()).padStart(3, '0')
}

const captureConsoleLog = (level, args) => {
  const message = args.map(a => typeof a === 'object' ? JSON.stringify(a) : String(a)).join(' ')
  const source = extractSource(message)
  logs.value.push({
    time: formatTime(Date.now()),
    level,
    source,
    message
  })
  if (logs.value.length > 2000) {logs.value.splice(0, logs.value.length - 2000)}
  if (autoScroll.value) {nextTick(scrollToBottom)}
}

const extractSource = (msg) => {
  const match = msg.match(/\[([^\]]+)\]/)
  return match ? match[1] : 'system'
}

const scrollToBottom = () => {
  if (logContainerRef.value) {logContainerRef.value.scrollTop = logContainerRef.value.scrollHeight}
}

const toggleAutoScroll = () => { autoScroll.value = !autoScroll.value }

const clearLogs = () => {
  logs.value = []
  ElMessage.success('日志已清空')
}

const exportLogs = () => {
  const content = filteredLogs.value.map(l => `${l.time} [${l.level.toUpperCase()}] [${l.source}] ${l.message}`).join('\n')
  const blob = new Blob([content], { type: 'text/plain;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `system_logs_${Date.now()}.log`
  a.click()
  URL.revokeObjectURL(url)
  ElMessage.success(`已导出 ${filteredLogs.value.length} 条日志`)
}

const origConsole = {}
const hookConsole = () => {
  origConsole.log = console.log
  origConsole.warn = console.warn
  origConsole.error = console.error
  origConsole.info = console.info
  console.log = (...args) => { origConsole.log(...args); captureConsoleLog('info', args) }
  console.warn = (...args) => { origConsole.warn(...args); captureConsoleLog('warn', args) }
  console.error = (...args) => { origConsole.error(...args); captureConsoleLog('error', args) }
  console.info = (...args) => { origConsole.info(...args); captureConsoleLog('info', args) }
}

const restoreConsole = () => {
  if (origConsole.log) {console.log = origConsole.log}
  if (origConsole.warn) {console.warn = origConsole.warn}
  if (origConsole.error) {console.error = origConsole.error}
  if (origConsole.info) {console.info = origConsole.info}
}

const loadInitialLogs = () => {
  const seedLogs = [
    { level: 'info', source: 'system', message: '系统日志页面已加载' },
    { level: 'info', source: 'system', message: '开始捕获控制台输出' },
  ]
  seedLogs.forEach(l => logs.value.push({ time: formatTime(Date.now()), ...l }))
}

onMounted(() => {
  loadInitialLogs()
  hookConsole()
  window.addEventListener('error', (e) => {
    captureConsoleLog('error', [e.message + ' @ ' + (e.filename || '') + ':' + (e.lineno || 0)])
  })
  window.addEventListener('unhandledrejection', (e) => {
    captureConsoleLog('error', ['Unhandled Promise Rejection: ' + (e.reason?.message || e.reason || 'unknown')])
  })
})

onUnmounted(() => {
  restoreConsole()
  if (pollTimer) {clearInterval(pollTimer)}
})

watch(filteredLogs, () => { if (autoScroll.value) {nextTick(scrollToBottom)} })
</script>

<style lang="scss" scoped>
.logs-view {
  width: 100vw; height: 100vh; padding: 16px; color: var(--oem-text, #D6DFE9); background: var(--oem-app-bg, #05070C);
  overflow: hidden; position: fixed; top: 0; left: 0; right: 0; bottom: 0;
  display: flex; flex-direction: column; gap: 12px;
}
.logs-header {
  display: flex; align-items: center; justify-content: space-between; flex-shrink: 0;
  h1 { margin: 0; font-size: 20px; }
  .header-actions { display: flex; gap: 8px; align-items: center; }
}
.logs-stats { display: flex; gap: 8px; flex-shrink: 0; }
.log-container {
  flex: 1; overflow-y: auto; background: #111827; border-radius: 8px; padding: 12px;
  font-family: 'Consolas', 'Monaco', monospace; font-size: 13px; line-height: 1.6;
}
.log-line {
  display: flex; gap: 8px; padding: 2px 0; border-bottom: 1px solid rgba(255,255,255,0.03);
  .log-time { color: #6B7280; flex-shrink: 0; width: 100px; }
  .log-level-tag { flex-shrink: 0; width: 50px; font-weight: bold; text-align: center; border-radius: 3px; }
  .log-source { color: #8B5CF6; flex-shrink: 0; max-width: 150px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .log-message { color: #D1D5DB; word-break: break-all; }
}
.level-info { background: #1B4F72; color: #5DADE2; }
.level-warn { background: #7D6608; color: #F7DC6F; }
.level-error { background: #641E16; color: #EC7063; }
.level-debug { background: #1E8449; color: #52BE80; }
.log-error .log-message { color: #EF4444; }
.log-warn .log-message { color: #FBBF24; }
.log-empty { display: flex; align-items: center; justify-content: center; height: 100%; }
</style>
