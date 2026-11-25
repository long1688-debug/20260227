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
      <div
        v-if="isEnabled"
        class="status-badge"
        :class="{ active: isOutputting }"
      >
        {{ isOutputting ? '输出中' : '就绪' }}
      </div>
    </div>

    <!-- 预览区域 -->
    <div class="preview-section">
      <div class="section-label">
        输出预览<span
          v-if="horizontalFlip"
          class="flip-tag"
        >镜像</span>
      </div>
      <div class="preview-container">
        <canvas
          ref="previewCanvas"
          class="preview-canvas"
        />
        <div
          v-if="!isEnabled"
          class="preview-overlay"
        >
          <span>点击上方开关启用虚拟输出</span>
        </div>
        <div
          v-if="isRecording"
          class="recording-badge"
        >
          REC
        </div>
      </div>
    </div>

    <!-- 水平翻转 -->
    <div class="flip-section">
      <div class="flip-control">
        <el-checkbox
          v-model="horizontalFlip"
          :disabled="!isEnabled"
        >
          水平翻转画面
        </el-checkbox>
        <span class="flip-hint">（腾讯会议等软件中显示正常）</span>
      </div>
    </div>

    <!-- 输出设置 -->
    <div class="settings-section">
      <div class="section-label">
        输出设置
      </div>

      <div class="setting-row">
        <label>虚拟信号名称</label>
        <el-input
          v-model="virtualSignalName"
          size="small"
          :disabled="!isEnabled"
          placeholder="实训教学系统"
          maxlength="30"
          show-word-limit
        />
      </div>

      <div class="setting-row">
        <label>信号源</label>
        <el-select
          v-model="selectedSourceId"
          size="small"
          :disabled="!isEnabled"
          placeholder="自动跟随主画面"
        >
          <el-option
            label="自动跟随主画面"
            value=""
          />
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
        <el-select
          v-model="outputResolution"
          size="small"
          :disabled="!isEnabled"
        >
          <el-option
            label="3840x2160 (4K UHD)"
            value="3840x2160"
          />
          <el-option
            label="2560x1440 (2K QHD)"
            value="2560x1440"
          />
          <el-option
            label="1920x1080 (FHD)"
            value="1920x1080"
          />
          <el-option
            label="1280x720 (HD)"
            value="1280x720"
          />
          <el-option
            label="854x480 (SD)"
            value="854x480"
          />
        </el-select>
      </div>

      <div class="setting-row">
        <label>帧率</label>
        <el-select
          v-model="outputFps"
          size="small"
          :disabled="!isEnabled"
        >
          <el-option
            label="60 fps"
            value="60"
          />
          <el-option
            label="30 fps"
            value="30"
          />
          <el-option
            label="25 fps"
            value="25"
          />
          <el-option
            label="15 fps"
            value="15"
          />
        </el-select>
      </div>

      <div class="setting-row">
        <label>录制码率</label>
        <el-input-number
          v-model="recordBitrate"
          :min="1000"
          :max="30000"
          :step="500"
          size="small"
          :disabled="!isEnabled"
          controls-position="right"
          style="width: 160px"
        />
        <span class="bitrate-unit">kbps</span>
      </div>

      <div class="setting-row">
        <label>包含音频</label>
        <el-switch
          v-model="includeAudio"
          size="small"
          :disabled="!isEnabled"
          active-text="是"
          inactive-text="否"
        />
      </div>
    </div>

    <!-- 录制兜底 -->
    <div class="record-section">
      <div class="section-label">
        录制输出（兜底）
      </div>
      <div class="record-controls">
        <el-button
          size="small"
          :type="isRecording ? 'danger' : 'primary'"
          :disabled="!isOutputting"
          @click="toggleRecording"
        >
          {{ isRecording ? '停止录制' : '开始录制' }}
        </el-button>
        <span
          v-if="recordedSize > 0"
          class="record-info"
        >
          {{ formatSize(recordedSize) }}
        </span>
      </div>
    </div>

    <!-- 使用说明 -->
    <div class="help-section">
      <div class="section-label">
        接入第三方会议软件
      </div>
      <div class="help-steps">
        <div class="step-item">
          <span class="step-num">1</span>
          <span class="step-text">开启上方"虚拟信号输出"开关，设置虚拟信号名称（如"实训教学系统"）</span>
        </div>
        <div class="step-item">
          <span class="step-num">2</span>
          <span class="step-text">首次使用需注册虚拟摄像头驱动（以管理员运行 <code>regsvr32 VCAM_x64.dll</code>）</span>
        </div>
        <div class="step-item">
          <span class="step-num">3</span>
          <span class="step-text">在腾讯会议/钉钉中，选择摄像头为"实训教学系统 (Virtual Camera)"</span>
        </div>
        <div class="step-item">
          <span class="step-num">4</span>
          <span class="step-text">勾选"水平翻转画面"可在会议中显示正常画面（镜像矫正）</span>
        </div>
      </div>
      <div class="help-note">
        提示：虚拟输出画面与RTMP推流画面一致（含音频），分辨率固定为 1280x720@30fps。
      </div>
      <div
        class="help-note"
        style="margin-top: 8px; padding: 8px; background: rgba(59, 130, 246, 0.1); border-radius: 4px;"
      >
        <b>虚拟摄像头驱动：</b>使用共享内存 IPC 方案，需注册 VCAM_x64.dll 为 DirectShow 设备。<br>
        • 下载：<a
          href="https://github.com/schellingb/UnityCapture"
          target="_blank"
        >UnityCapture</a> 或使用项目内置 DLL<br>
        • 注册：以管理员运行 <code>regsvr32 VCAM_x64.dll</code>
      </div>
    </div>

    <!-- 高级选项 -->
    <div class="advanced-section">
      <el-collapse v-model="advancedOpen">
        <el-collapse-item
          title="高级选项"
          name="advanced"
        >
          <div class="advanced-content">
            <div class="setting-row">
              <label>画面填充模式</label>
              <el-radio-group
                v-model="fillMode"
                size="small"
                :disabled="!isEnabled"
              >
                <el-radio-button value="contain">
                  适应
                </el-radio-button>
                <el-radio-button value="cover">
                  填满
                </el-radio-button>
                <el-radio-button value="stretch">
                  拉伸
                </el-radio-button>
              </el-radio-group>
            </div>
            <div class="setting-row">
              <label>背景色</label>
              <el-color-picker
                v-model="bgColor"
                size="small"
                :disabled="!isEnabled"
              />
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
const virtualSignalName = ref('实训教学系统')
const outputResolution = ref('1920x1080')
const outputFps = ref('30')
const recordBitrate = ref(6000)
const includeAudio = ref(true)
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
        if (video && video.readyState >= 2) {return video}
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
  if (renderCanvas && renderCanvas.width > 0) {return renderCanvas}

  // 方案4：任何可见的video元素
  const anyVideo = document.querySelector('.video-area video, .video-grid video, video-preview video')
  if (anyVideo && anyVideo.readyState >= 2) {return anyVideo}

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
 * 支持音频采集，输出与RTMP推流一致的画面和音频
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
      // 启动阶段不弹提示，避免遮挡画面；仅记录日志
      console.warn('[VirtualOutput] 未检测到视频画面，输出将在画面就绪后自动开始')
    }

    // 启动渲染循环
    renderInterval = setInterval(() => {
      renderFrame(canvas, width, height)
    }, 1000 / fps)

    // 立即渲染一帧
    renderFrame(canvas, width, height)

    // 创建视频MediaStream
    const videoStream = canvas.captureStream(fps)
    const tracks = [...videoStream.getVideoTracks()]

    // 如果启用音频，尝试采集系统音频或麦克风音频
    if (includeAudio.value) {
      try {
        // 尝试获取系统音频（需要用户授权）
        const audioStream = await navigator.mediaDevices.getDisplayMedia({
          video: false,
          audio: true,
          // 系统音频选项（Chrome 105+）
          systemAudio: 'include'
        }).catch(() => null)

        if (audioStream) {
          const audioTracks = audioStream.getAudioTracks()
          tracks.push(...audioTracks)
          console.log('[VirtualOutput] 已采集系统音频轨道:', audioTracks.length)
        } else {
          // 降级方案：尝试麦克风
          const micStream = await navigator.mediaDevices.getUserMedia({ audio: true }).catch(() => null)
          if (micStream) {
            const audioTracks = micStream.getAudioTracks()
            tracks.push(...audioTracks)
            console.log('[VirtualOutput] 已采集麦克风音频轨道:', audioTracks.length)
          }
        }
      } catch (err) {
        console.warn('[VirtualOutput] 音频采集失败，将输出纯视频:', err.message)
      }
    }

    // 组合视频和音频轨道
    outputStream = new MediaStream(tracks)

    // 暴露到全局供其他模块使用
    window.__virtualOutputStream = outputStream
    window.__virtualOutputActive = true
    window.__virtualSignalName = virtualSignalName.value

    // 通过Tauri后端注册虚拟摄像头（共享内存 IPC 方案）
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      const result = await invoke('start_virtual_camera', {
        config: {
          signal_name: virtualSignalName.value,
          resolution: '1280x720', // 共享内存方案固定 720p
          fps: parseInt(outputFps.value),
          include_audio: includeAudio.value,
          flip_horizontal: horizontalFlip.value
        }
      })
      console.log('[VirtualOutput] 共享内存虚拟摄像头已启动:', result)
      console.log(`[VirtualOutput] 虚拟摄像头已注册 [${virtualSignalName.value}]`)
    } catch (err) {
      // 后端虚拟摄像头启动失败
      console.warn('[VirtualOutput] 虚拟摄像头注册失败:', err?.message || err)
      ElMessage.warning('虚拟摄像头启动失败: ' + (err?.message || '未知错误'))
    }

    isOutputting.value = true
    console.log(`[VirtualOutput] 虚拟信号输出已启动 [${virtualSignalName.value}] ${width}x${height}@${fps}fps${includeAudio.value ? ' + 音频' : ''}`)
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
const stopVirtualOutput = async () => {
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

  // 通知后端停止虚拟摄像头
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('stop_virtual_camera', {
      signalName: virtualSignalName.value
    })
    console.log('[VirtualOutput] 虚拟摄像头已停止')
  } catch (err) {
    console.debug('[VirtualOutput] 停止虚拟摄像头失败:', err?.message || err)
  }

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
const renderFrame = async (canvas, width, height) => {
  const ctx = canvas.getContext('2d')
  if (!ctx) {return}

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
  if (!srcW || !srcH) {return}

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

  // 推送帧到共享内存虚拟摄像头
  if (window.__virtualOutputActive) {
    try {
      // 获取 Canvas 像素数据
      const imageData = ctx.getImageData(0, 0, width, height)
      const frameData = new Uint8Array(imageData.data.buffer)

      // 通过 Tauri 后端推送到共享内存
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('push_virtual_camera_frame', {
        signalName: window.__virtualSignalName || '实训教学系统',
        frameData: Array.from(frameData),
        width,
        height,
        stride: width * 4,
        flipHorizontal: horizontalFlip.value
      })
    } catch (err) {
      // 推送失败，静默处理
      console.debug('[VirtualOutput] 推送帧到虚拟摄像头失败:', err?.message || err)
    }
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

    // 使用用户自定义码率
    const videoBitrate = recordBitrate.value * 1000

    mediaRecorder = new MediaRecorder(outputStream, {
      mimeType,
      videoBitsPerSecond: videoBitrate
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
  if (bytes < 1024) {return bytes + ' B'}
  if (bytes < 1024 * 1024) {return (bytes / 1024).toFixed(1) + ' KB'}
  return (bytes / 1024 / 1024).toFixed(1) + ' MB'
}

// 监听设置变化（需要重启输出）
watch([outputResolution, outputFps, includeAudio], () => {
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
      virtualSignalName.value = config.virtualSignalName || '实训教学系统'
      outputResolution.value = config.outputResolution || '1920x1080'
      outputFps.value = config.outputFps || '30'
      includeAudio.value = config.includeAudio !== undefined ? config.includeAudio : true
      recordBitrate.value = config.recordBitrate || 6000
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
    virtualSignalName: virtualSignalName.value,
    outputResolution: outputResolution.value,
    outputFps: outputFps.value,
    recordBitrate: recordBitrate.value,
    includeAudio: includeAudio.value,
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
$bg-panel: var(--oem-panel-bg, #0A0F18);
$bg-row: var(--oem-panel-bg-2, #0E1522);
$text-primary: var(--oem-text, #D6DFE9);
$text-secondary: var(--oem-text-dim, #7D8DA1);
$text-hint: var(--oem-text-dim, #7D8DA1);
$accent: var(--oem-primary, #3B82F6);
$accent-light: #60A5FA;
$success: #10B981;
$danger: #EF4444;
$divider: var(--oem-border, #1B2432);

.virtual-output-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: $bg-panel;
  padding: 12px;
  gap: 12px;
  overflow: hidden;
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

    .bitrate-unit {
      font-size: 11px;
      color: $text-hint;
      flex-shrink: 0;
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
