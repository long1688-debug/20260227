<template>
  <div class="virtual-output-panel">
    <!-- 顶部状态 -->
    <div class="panel-header">
      <div class="switch-group">
        <span class="switch-label">虚拟信号输出</span>
        <el-switch
          v-model="isEnabled"
          active-text="开启"
          inactive-text="关闭"
          @change="handleEnableChange"
        />
      </div>
      <div v-if="isEnabled" class="status-badge" :class="{ active: isOutputting }">
        {{ isOutputting ? '输出中' : '就绪' }}
      </div>
    </div>

    <!-- 预览区域 -->
    <div class="preview-section">
      <div class="section-label">输出预览<span v-if="horizontalFlip" class="flip-tag">镜像</span></div>
      <div class="preview-container">
        <canvas ref="previewCanvas" class="preview-canvas"></canvas>
        <div v-if="!isEnabled" class="preview-overlay">
          <span>点击上方开关启用虚拟输出</span>
        </div>
        <div v-if="isRecording" class="recording-badge">REC</div>
      </div>
    </div>

    <!-- 水平翻转 -->
    <div class="flip-section">
      <div class="flip-control">
        <el-checkbox v-model="horizontalFlip" :disabled="!isEnabled">
          水平翻转画面
        </el-checkbox>
        <span class="flip-hint">（腾讯会议等软件中显示正常）</span>
      </div>
    </div>

    <!-- 输出设置 -->
    <div class="settings-section">
      <div class="section-label">输出设置</div>

      <div class="setting-row">
        <label>信号源</label>
        <el-select v-model="selectedSourceId" size="small" :disabled="!isEnabled" placeholder="自动跟随主画面">
          <el-option label="自动跟随主画面" value="" />
          <el-option
            v-for="src in availableSources"
            :key="src.id"
            :label="src.name"
            :value="src.id"
          />
        </el-select>
      </div>

      <div class="setting-row">
        <label>输出分辨率</label>
        <el-select v-model="outputResolution" size="small" :disabled="!isEnabled">
          <el-option label="1920x1080 (FHD)" value="1920x1080" />
          <el-option label="1280x720 (HD)" value="1280x720" />
          <el-option label="854x480 (SD)" value="854x480" />
        </el-select>
      </div>

      <div class="setting-row">
        <label>帧率</label>
        <el-select v-model="outputFps" size="small" :disabled="!isEnabled">
          <el-option label="30 fps" value="30" />
          <el-option label="25 fps" value="25" />
          <el-option label="15 fps" value="15" />
        </el-select>
      </div>
    </div>

    <!-- 录制兜底 -->
    <div class="record-section">
      <div class="section-label">录制输出（兜底）</div>
      <div class="record-controls">
        <el-button
          size="small"
          :type="isRecording ? 'danger' : 'primary'"
          :disabled="!isOutputting"
          @click="toggleRecording"
        >
          {{ isRecording ? '停止录制' : '开始录制' }}
        </el-button>
        <span v-if="recordedSize > 0" class="record-info">
          {{ formatSize(recordedSize) }}
        </span>
      </div>
    </div>

    <!-- 使用说明 -->
    <div class="help-section">
      <div class="section-label">接入第三方会议软件</div>
      <div class="help-steps">
        <div class="step-item">
          <span class="step-num">1</span>
          <span class="step-text">开启上方"虚拟信号输出"开关</span>
        </div>
        <div class="step-item">
          <span class="step-num">2</span>
          <span class="step-text">在OBS中选择"窗口捕获"或"屏幕捕获"，捕获本系统画面</span>
        </div>
        <div class="step-item">
          <span class="step-num">3</span>
          <span class="step-text">在OBS中启动虚拟摄像头，然后在腾讯会议/钉钉中选择"OBS虚拟摄像头"</span>
        </div>
        <div class="step-item">
          <span class="step-num">4</span>
          <span class="step-text">勾选"水平翻转"可在会议中显示正常画面</span>
        </div>
      </div>
      <div class="help-note">
        提示：也可使用"录制输出"功能直接录制WebM视频文件。
      </div>
    </div>

    <!-- 高级选项 -->
    <div class="advanced-section">
      <el-collapse v-model="advancedOpen">
        <el-collapse-item title="高级选项" name="advanced">
          <div class="advanced-content">
            <div class="setting-row">
              <label>画面填充模式</label>
              <el-radio-group v-model="fillMode" size="small" :disabled="!isEnabled">
                <el-radio-button label="contain">适应</el-radio-button>
                <el-radio-button label="cover">填满</el-radio-button>
                <el-radio-button label="stretch">拉伸</el-radio-button>
              </el-radio-group>
            </div>
            <div class="setting-row">
              <label>背景色</label>
              <el-color-picker v-model="bgColor" size="small" :disabled="!isEnabled" />
            </div>
          </div>
        </el-collapse-item>
      </el-collapse>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { ElMessage } from 'element-plus'
import { useSourceStore } from '@/stores'

const sourceStore = useSourceStore()

// 状态
const isEnabled = ref(false)
const isOutputting = ref(false)
const isRecording = ref(false)
const horizontalFlip = ref(true)
const outputResolution = ref('1280x720')
const outputFps = ref('30')
const selectedSourceId = ref('')
const fillMode = ref('contain')
const bgColor = ref('#000000')
const advancedOpen = ref([])

// Canvas引用
const previewCanvas = ref(null)

// 输出流和录制
let outputStream = null
let renderInterval = null
let mediaRecorder = null
let recordedChunks = []
const recordedSize = ref(0)

// 可用信号源列表
const availableSources = computed(() => {
  return sourceStore.sources.filter(s =>
    ['camera', 'network', 'rtsp', 'onvif', 'screen', 'video'].includes(s.type)
  )
})

/**
 * 获取主视频元素
 * 优先从VideoGrid中获取当前主画面的video元素
 */
const getMainVideoElement = () => {
  // 方案1：如果指定了信号源，通过data-source-id查找
  if (selectedSourceId.value) {
    const grid = document.querySelector('.video-grid')
    if (grid) {
      const item = grid.querySelector(`.video-item[data-source-id="${selectedSourceId.value}"]`)
      if (item) {
        const video = item.querySelector('video')
        if (video && video.readyState >= 2) return video
      }
    }
  }

  // 方案2：获取VideoGrid中第一个有视频的格子
  const grid = document.querySelector('.video-grid')
  if (grid) {
    const items = grid.querySelectorAll('.video-item')
    for (const item of items) {
      const video = item.querySelector('video')
      if (video && video.readyState >= 2 && video.videoWidth > 0) {
        return video
      }
    }
  }

  // 方案3：获取渲染引擎画布
  const renderCanvas = document.querySelector('.render-overlay canvas')
  if (renderCanvas && renderCanvas.width > 0) return renderCanvas

  // 方案4：任何可见的video元素
  const anyVideo = document.querySelector('.video-area video, .video-grid video, video-preview video')
  if (anyVideo && anyVideo.readyState >= 2) return anyVideo

  return null
}

/**
 * 启用/禁用虚拟输出
 */
const handleEnableChange = async (val) => {
  if (val) {
    await startVirtualOutput()
  } else {
    stopVirtualOutput()
  }
}

/**
 * 启动虚拟输出
 * 使用Canvas渲染主画面（可选镜像），通过captureStream生成MediaStream
 */
const startVirtualOutput = async () => {
  try {
    await nextTick()
    const canvas = previewCanvas.value
    if (!canvas) {
      throw new Error('预览Canvas未初始化')
    }

    const [width, height] = outputResolution.value.split('x').map(Number)
    canvas.width = width
    canvas.height = height

    const fps = parseInt(outputFps.value)

    // 检查是否有可用视频源
    const videoEl = getMainVideoElement()
    if (!videoEl) {
      ElMessage.warning('未检测到视频画面，输出将在画面就绪后自动开始')
    }

    // 启动渲染循环
    renderInterval = setInterval(() => {
      renderFrame(canvas, width, height)
    }, 1000 / fps)

    // 立即渲染一帧
    renderFrame(canvas, width, height)

    // 创建MediaStream
    outputStream = canvas.captureStream(fps)

    // 暴露到全局供其他模块使用
    window.__virtualOutputStream = outputStream
    window.__virtualOutputActive = true

    // 尝试通过Tauri注册虚拟摄像头（容错）
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('register_virtual_camera', {
        width,
        height,
        fps
      })
      console.log('[VirtualOutput] 虚拟摄像头驱动注册成功')
    } catch (err) {
      // 后端可能未实现此命令，忽略错误
      console.debug('[VirtualOutput] 虚拟摄像头驱动未注册（后端可能未实现）:', err?.message || err)
    }

    isOutputting.value = true
    ElMessage.success('虚拟信号输出已启动')
  } catch (err) {
    console.error('[VirtualOutput] 启动失败:', err)
    ElMessage.error('启动虚拟输出失败: ' + err.message)
    isEnabled.value = false
    isOutputting.value = false
  }
}

/**
 * 停止虚拟输出
 */
const stopVirtualOutput = () => {
  if (renderInterval) {
    clearInterval(renderInterval)
    renderInterval = null
  }
  if (isRecording.value) {
    stopRecording()
  }
  if (outputStream) {
    outputStream.getTracks().forEach(track => track.stop())
    outputStream = null
  }
  window.__virtualOutputStream = null
  window.__virtualOutputActive = false
  isOutputting.value = false

  // 清空预览
  const canvas = previewCanvas.value
  if (canvas) {
    const ctx = canvas.getContext('2d')
    ctx && ctx.clearRect(0, 0, canvas.width, canvas.height)
  }
}

/**
 * 渲染一帧到Canvas
 */
const renderFrame = (canvas, width, height) => {
  const ctx = canvas.getContext('2d')
  if (!ctx) return

  // 背景
  ctx.fillStyle = bgColor.value || '#000000'
  ctx.fillRect(0, 0, width, height)

  const source = getMainVideoElement()
  if (!source) {
    // 无画面时显示提示
    ctx.fillStyle = '#666'
    ctx.font = '16px sans-serif'
    ctx.textAlign = 'center'
    ctx.fillText('等待视频画面...', width / 2, height / 2)
    return
  }

  // 计算绘制参数（根据填充模式）
  const srcW = source.videoWidth || source.width
  const srcH = source.videoHeight || source.height
  if (!srcW || !srcH) return

  let dx = 0, dy = 0, dw = width, dh = height

  if (fillMode.value === 'contain') {
    const scale = Math.min(width / srcW, height / srcH)
    dw = srcW * scale
    dh = srcH * scale
    dx = (width - dw) / 2
    dy = (height - dh) / 2
  } else if (fillMode.value === 'cover') {
    const scale = Math.max(width / srcW, height / srcH)
    dw = srcW * scale
    dh = srcH * scale
    dx = (width - dw) / 2
    dy = (height - dh) / 2
  }

  // 水平翻转
  if (horizontalFlip.value) {
    ctx.save()
    ctx.translate(width, 0)
    ctx.scale(-1, 1)
    ctx.drawImage(source, dx, dy, dw, dh)
    ctx.restore()
  } else {
    ctx.drawImage(source, dx, dy, dw, dh)
  }
}

/**
 * 切换录制
 */
const toggleRecording = () => {
  if (isRecording.value) {
    stopRecording()
  } else {
    startRecording()
  }
}

/**
 * 开始录制WebM
 */
const startRecording = () => {
  if (!outputStream) {
    ElMessage.warning('请先启动虚拟输出')
    return
  }

  try {
    recordedChunks = []
    recordedSize.value = 0

    // 选择支持的MIME类型
    const mimeTypes = [
      'video/webm;codecs=vp9',
      'video/webm;codecs=vp8',
      'video/webm'
    ]
    let mimeType = ''
    for (const mt of mimeTypes) {
      if (MediaRecorder.isTypeSupported(mt)) {
        mimeType = mt
        break
      }
    }

    mediaRecorder = new MediaRecorder(outputStream, {
      mimeType,
      videoBitsPerSecond: 4000000
    })

    mediaRecorder.ondataavailable = (e) => {
      if (e.data && e.data.size > 0) {
        recordedChunks.push(e.data)
        recordedSize.value += e.data.size
      }
    }

    mediaRecorder.onstop = () => {
      const blob = new Blob(recordedChunks, { type: 'video/webm' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      const ts = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19)
      a.download = `虚拟输出_${ts}.webm`
      a.click()
      URL.revokeObjectURL(url)
      ElMessage.success('录制文件已保存')
    }

    mediaRecorder.start(1000)
    isRecording.value = true
    ElMessage.success('开始录制')
  } catch (err) {
    console.error('[VirtualOutput] 录制启动失败:', err)
    ElMessage.error('录制启动失败: ' + err.message)
  }
}

/**
 * 停止录制
 */
const stopRecording = () => {
  if (mediaRecorder && mediaRecorder.state !== 'inactive') {
    mediaRecorder.stop()
  }
  mediaRecorder = null
  isRecording.value = false
}

/**
 * 格式化文件大小
 */
const formatSize = (bytes) => {
  if (bytes < 1024) return bytes + ' B'
  if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KB'
  return (bytes / 1024 / 1024).toFixed(1) + ' MB'
}

// 监听设置变化（需要重启输出）
watch([outputResolution, outputFps], () => {
  if (isOutputting.value) {
    stopVirtualOutput()
    startVirtualOutput()
  }
})

// 监听水平翻转变化（无需重启，渲染循环会自动应用）
watch(horizontalFlip, (val) => {
  window.dispatchEvent(new CustomEvent('virtual-output-flip-changed', {
    detail: { horizontalFlip: val }
  }))
})

// 监听信号源选择变化
watch(selectedSourceId, () => {
  if (isOutputting.value) {
    // 立即渲染一帧
    const canvas = previewCanvas.value
    if (canvas) {
      const [w, h] = outputResolution.value.split('x').map(Number)
      renderFrame(canvas, w, h)
    }
  }
})

onMounted(() => {
  // 恢复配置
  try {
    const saved = localStorage.getItem('virtual-output-config')
    if (saved) {
      const config = JSON.parse(saved)
      isEnabled.value = config.isEnabled || false
      horizontalFlip.value = config.horizontalFlip !== undefined ? config.horizontalFlip : true
      outputResolution.value = config.outputResolution || '1280x720'
      outputFps.value = config.outputFps || '30'
      fillMode.value = config.fillMode || 'contain'
      bgColor.value = config.bgColor || '#000000'
    }
  } catch { }

  if (isEnabled.value) {
    startVirtualOutput()
  }
})

onUnmounted(() => {
  stopVirtualOutput()
  localStorage.setItem('virtual-output-config', JSON.stringify({
    isEnabled: isEnabled.value,
    horizontalFlip: horizontalFlip.value,
    outputResolution: outputResolution.value,
    outputFps: outputFps.value,
    fillMode: fillMode.value,
    bgColor: bgColor.value
  }))
})

defineExpose({
  getOutputStream: () => outputStream,
  isActive: () => isOutputting.value,
  getPreviewCanvas: () => previewCanvas.value
})
</script>

<style lang="scss" scoped>
$bg-panel: #181A20;
$bg-row: #1E2128;
$text-primary: #E2E8F0;
$text-secondary: #94A3B8;
$text-hint: #64748B;
$accent: #3B82F6;
$accent-light: #60A5FA;
$success: #10B981;
$danger: #EF4444;
$divider: #2A2E35;

.virtual-output-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 12px;
  gap: 12px;
  overflow-y: auto;
}

.panel-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-bottom: 12px;
  border-bottom: 1px solid $divider;

  .switch-group {
    display: flex;
    align-items: center;
    gap: 12px;

    .switch-label {
      font-size: 13px;
      font-weight: 500;
      color: $text-primary;
    }
  }

  .status-badge {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 10px;
    background: rgba($text-hint, 0.15);
    color: $text-hint;

    &.active {
      background: rgba($success, 0.15);
      color: $success;
    }
  }
}

.section-label {
  font-size: 12px;
  color: $text-secondary;
  font-weight: 500;
  margin-bottom: 8px;
  display: flex;
  align-items: center;
  gap: 6px;

  .flip-tag {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 8px;
    background: rgba($accent, 0.15);
    color: $accent-light;
  }
}

.preview-section {
  .preview-container {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    background: #000;
    border-radius: 6px;
    overflow: hidden;

    .preview-canvas {
      width: 100%;
      height: 100%;
      object-fit: contain;
    }

    .preview-overlay {
      position: absolute;
      inset: 0;
      display: flex;
      align-items: center;
      justify-content: center;
      background: rgba(0, 0, 0, 0.7);
      color: $text-hint;
      font-size: 12px;
    }

    .recording-badge {
      position: absolute;
      top: 6px;
      right: 6px;
      background: $danger;
      color: #fff;
      font-size: 10px;
      font-weight: 600;
      padding: 2px 8px;
      border-radius: 10px;
      animation: blink 1s infinite;
    }
  }
}

@keyframes blink {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}

.flip-section {
  padding: 8px 12px;
  background: $bg-row;
  border-radius: 6px;

  .flip-control {
    display: flex;
    align-items: center;
    gap: 8px;

    :deep(.el-checkbox) {
      color: $text-primary;
      font-size: 12px;

      .el-checkbox__label {
        font-size: 12px;
      }
    }

    .flip-hint {
      font-size: 11px;
      color: $text-hint;
    }
  }
}

.settings-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .setting-row {
    display: flex;
    align-items: center;
    gap: 12px;

    label {
      font-size: 11px;
      color: $text-secondary;
      min-width: 70px;
      flex-shrink: 0;
    }

    .el-select, .el-radio-group {
      flex: 1;
      min-width: 0;
    }
  }
}

.record-section {
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .record-controls {
    display: flex;
    align-items: center;
    gap: 12px;

    .record-info {
      font-size: 11px;
      color: $accent-light;
    }
  }
}

.help-section {
  padding: 12px;
  background: $bg-row;
  border-radius: 6px;

  .help-steps {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .step-item {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 11px;
    color: $text-secondary;

    .step-num {
      width: 20px;
      height: 20px;
      display: flex;
      align-items: center;
      justify-content: center;
      background: rgba($accent, 0.15);
      color: $accent-light;
      border-radius: 50%;
      font-size: 10px;
      font-weight: 500;
      flex-shrink: 0;
    }
  }

  .help-note {
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid $divider;
    font-size: 10px;
    color: $text-hint;
  }
}

.advanced-section {
  :deep(.el-collapse) {
    border: none;

    .el-collapse-item__header {
      background: transparent;
      border: none;
      color: $text-secondary;
      font-size: 12px;
      font-weight: 500;
    }

    .el-collapse-item__wrap {
      background: transparent;
      border: none;
    }

    .el-collapse-item__content {
      padding: 0;
      color: $text-primary;
    }
  }

  .advanced-content {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    background: $bg-row;
    border-radius: 6px;

    .setting-row {
      display: flex;
      align-items: center;
      gap: 12px;

      label {
        font-size: 11px;
        color: $text-secondary;
        min-width: 70px;
        flex-shrink: 0;
      }

      .el-radio-group {
        flex: 1;
      }
    }
  }
}
</style>
