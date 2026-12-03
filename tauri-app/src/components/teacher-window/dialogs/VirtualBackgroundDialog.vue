<template>
  <el-dialog
    v-model="visible"
    title="AI抠像 & 虚拟背景"
    fullscreen
    :close-on-click-modal="false"
    class="virtual-bg-dialog"
    :z-index="2000"
    append-to-body
  >
    <!-- 步骤1: 抠像模式 -->
    <div class="section">
      <h4 class="section-title">
        1. 抠像模式
      </h4>
      <el-radio-group
        v-model="keyingMode"
        @change="onKeyingModeChange"
      >
        <el-radio value="ai">
          <div class="radio-content">
            <span>🤖</span>
            <span>AI 人像分割</span>
            <small>无需绿幕，自动识别人物</small>
          </div>
        </el-radio>
        <el-radio value="chroma">
          <div class="radio-content">
            <span>🎨</span>
            <span>绿幕抠像</span>
            <small>需要绿色/蓝色背景</small>
          </div>
        </el-radio>
      </el-radio-group>
    </div>

    <!-- AI 模式设置 -->
    <div
      v-if="keyingMode === 'ai'"
      class="section"
    >
      <h4 class="section-title">
        AI 设置
      </h4>
      <div class="settings-grid">
        <el-form-item label="抠像引擎">
          <el-select
            v-model="segBackend"
            style="width: 200px"
            @change="onSegBackendChange"
          >
            <el-option
              label="MediaPipe (推荐)"
              value="mediapipe"
            />
            <el-option
              label="RVM (实验)"
              value="native"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="处理帧率">
          <el-select
            v-model="aiFps"
            style="width: 120px"
          >
            <el-option
              label="15 FPS"
              :value="15"
            />
            <el-option
              label="20 FPS"
              :value="20"
            />
            <el-option
              label="30 FPS"
              :value="30"
            />
          </el-select>
        </el-form-item>
      </div>

      <!-- 边缘优化参数 -->
      <div class="edge-params">
        <h5 class="edge-params-title">边缘优化</h5>
        <div class="settings-grid">
          <el-form-item label="羽化半径">
            <el-slider
              v-model="edgeFeatherRadius"
              :min="0"
              :max="12"
              :step="1"
              style="width: 180px"
            />
          </el-form-item>
          <el-form-item label="去溢色">
            <el-slider
              v-model="despillStrength"
              :min="0"
              :max="100"
              :step="5"
              style="width: 180px"
            />
          </el-form-item>
        </div>
      </div>

      <!-- 模型状态 -->
      <div
        v-if="modelStatus !== 'completed'"
        class="model-section"
      >
        <el-button
          type="primary"
          :loading="isDownloading"
          @click="handleDownloadModel"
        >
          <el-icon><Download /></el-icon>
          下载 AI 模型
        </el-button>
        <span class="model-tip">首次使用需下载模型（约100MB）</span>
        <el-progress
          v-if="modelStatus === 'downloading'"
          :percentage="downloadPercent"
          :stroke-width="12"
          style="margin-top: 8px"
        />
      </div>
      <div
        v-else
        class="model-ready"
      >
        <el-icon color="#67c23a">
          <CircleCheck />
        </el-icon>
        <span>AI 模型已就绪</span>
      </div>
    </div>

    <!-- 绿幕模式设置 -->
    <div
      v-if="keyingMode === 'chroma'"
      class="section"
    >
      <h4 class="section-title">
        绿幕设置
      </h4>
      <div class="settings-grid">
        <el-form-item label="抠像颜色">
          <el-radio-group
            v-model="chromaColor"
            @change="onChromaColorChange"
          >
            <el-radio value="green">
              <div style="display:flex;align-items:center;gap:6px">
                <div style="width:18px;height:18px;background:#00FF00;border-radius:3px;border:1px solid #ccc" />
                <span>绿色</span>
              </div>
            </el-radio>
            <el-radio value="blue">
              <div style="display:flex;align-items:center;gap:6px">
                <div style="width:18px;height:18px;background:#0000FF;border-radius:3px;border:1px solid #ccc" />
                <span>蓝色</span>
              </div>
            </el-radio>
            <el-radio value="custom">
              <div style="display:flex;align-items:center;gap:6px">
                <el-color-picker
                  v-model="customChromaColor"
                  size="small"
                />
                <span>自定义</span>
              </div>
            </el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item label="相似度">
          <el-slider
            v-model="chromaSimilarity"
            :min="10"
            :max="70"
            :step="5"
            style="width: 200px"
          />
          <span class="slider-val">{{ chromaSimilarity }}%</span>
        </el-form-item>
        <el-form-item label="边缘混合">
          <el-slider
            v-model="chromaBlend"
            :min="0"
            :max="30"
            :step="1"
            style="width: 200px"
          />
          <span class="slider-val">{{ chromaBlend }}%</span>
        </el-form-item>
      </div>
    </div>

    <el-divider />

    <!-- 步骤2: 虚拟背景 -->
    <div class="section">
      <h4 class="section-title">
        2. 虚拟背景
      </h4>
      <el-radio-group
        v-model="bgType"
        @change="onBgTypeChange"
      >
        <el-radio value="none">
          <div class="radio-content">
            <span>🚫</span>
            <span>无背景</span>
            <small>透明背景</small>
          </div>
        </el-radio>
        <el-radio value="blur">
          <div class="radio-content">
            <span>🌫️</span>
            <span>模糊</span>
            <small>原始画面模糊</small>
          </div>
        </el-radio>
        <el-radio value="color">
          <div class="radio-content">
            <span>🎨</span>
            <span>纯色</span>
            <small>自定义颜色</small>
          </div>
        </el-radio>
        <el-radio value="image">
          <div class="radio-content">
            <span>🖼️</span>
            <span>图片</span>
            <small>JPG/PNG</small>
          </div>
        </el-radio>
        <el-radio value="video">
          <div class="radio-content">
            <span>🎬</span>
            <span>视频</span>
            <small>MP4/WebM</small>
          </div>
        </el-radio>
      </el-radio-group>

      <!-- 模糊设置 -->
      <div
        v-if="bgType === 'blur'"
        class="bg-settings"
      >
        <el-form-item label="模糊强度">
          <el-slider
            v-model="blurIntensity"
            :min="5"
            :max="30"
            :step="1"
            style="width: 300px"
          />
          <span class="slider-val">{{ blurIntensity }}px</span>
        </el-form-item>
      </div>

      <!-- 纯色设置 -->
      <div
        v-if="bgType === 'color'"
        class="bg-settings"
      >
        <el-form-item label="背景颜色">
          <el-color-picker
            v-model="bgColor"
            show-alpha
          />
          <span
            class="color-preview"
            :style="{ backgroundColor: bgColor }"
          />
        </el-form-item>
        <!-- 预设颜色 -->
        <div class="color-presets">
          <div
            v-for="c in presetColors"
            :key="c"
            class="color-swatch"
            :style="{ backgroundColor: c }"
            :class="{ active: bgColor === c }"
            @click="bgColor = c"
          />
        </div>
      </div>

      <!-- 图片背景 -->
      <div
        v-if="bgType === 'image'"
        class="bg-settings"
      >
        <el-form-item label="背景图片">
          <div class="file-input">
            <el-input
              v-model="bgImagePath"
              placeholder="选择背景图片..."
              readonly
            />
            <el-button @click="selectBgImage">
              浏览
            </el-button>
          </div>
        </el-form-item>
        <div
          v-if="bgImagePreview"
          class="bg-preview"
        >
          <img
            :src="bgImagePreview"
            alt="背景预览"
          >
        </div>
      </div>

      <!-- 视频背景 -->
      <div
        v-if="bgType === 'video'"
        class="bg-settings"
      >
        <el-form-item label="背景视频">
          <div class="file-input">
            <el-input
              v-model="bgVideoPath"
              placeholder="选择背景视频..."
              readonly
            />
            <el-button @click="selectBgVideo">
              浏览
            </el-button>
          </div>
        </el-form-item>
        <el-form-item label="循环播放">
          <el-switch v-model="bgVideoLoop" />
        </el-form-item>
        <div
          v-if="bgVideoPreview"
          class="bg-preview"
        >
          <video
            :src="bgVideoPreview"
            muted
            loop
            style="max-width: 100%; max-height: 200px; border-radius: 8px"
          />
        </div>
        <el-alert
          type="info"
          :closable="false"
          style="margin-top: 8px"
        >
          <template #title>
            支持 MP4、WebM 格式视频。视频将自动适配画面尺寸。
          </template>
        </el-alert>
      </div>
    </div>

    <el-divider />

    <!-- 步骤3: 视频录制 -->
    <div class="section">
      <h4 class="section-title">
        3. 视频录制
      </h4>
      <div class="record-controls">
        <el-button
          :type="isRecording ? 'danger' : 'success'"
          :disabled="!canRecord"
          @click="toggleRecording"
        >
          <el-icon><VideoCamera /></el-icon>
          {{ isRecording ? '停止录制' : '开始录制' }}
        </el-button>

        <el-button
          v-if="isRecording"
          @click="togglePause"
        >
          <el-icon><VideoPause /></el-icon>
          {{ isPaused ? '继续录制' : '暂停' }}
        </el-button>

        <!-- 录制信息 -->
        <div
          v-if="isRecording || recordDuration > 0"
          class="record-info"
        >
          <span class="record-time">{{ formatDuration(recordDuration) }}</span>
          <span class="record-size">{{ recordSizeMB }} MB</span>
          <span class="record-format">{{ recordFormat }}</span>
        </div>
      </div>

      <div class="record-settings">
        <el-form-item label="输出格式">
          <el-select
            v-model="recordFormatType"
            style="width: 120px"
          >
            <el-option
              label="WebM"
              value="webm"
            />
            <el-option
              label="MP4"
              value="mp4"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="视频码率">
          <el-select
            v-model="recordBitrate"
            style="width: 160px"
          >
            <el-option
              label="2 Mbps (省空间)"
              :value="2000000"
            />
            <el-option
              label="5 Mbps (推荐)"
              :value="5000000"
            />
            <el-option
              label="8 Mbps (高清)"
              :value="8000000"
            />
            <el-option
              label="15 Mbps (超清)"
              :value="15000000"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="录制帧率">
          <el-select
            v-model="recordFps"
            style="width: 120px"
          >
            <el-option
              label="15 FPS"
              :value="15"
            />
            <el-option
              label="24 FPS"
              :value="24"
            />
            <el-option
              label="30 FPS"
              :value="30"
            />
          </el-select>
        </el-form-item>
      </div>
    </div>

    <template #footer>
      <div class="dialog-footer">
        <el-button @click="handleReset">
          重置
        </el-button>
        <el-button
          type="primary"
          @click="handleApply"
        >
          应用
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import { Download, CircleCheck, VideoCamera, VideoPause } from '@element-plus/icons-vue'
import { open } from '@tauri-apps/plugin-dialog'
import {
  downloadModel,
  checkModelAvailable,
  getSegmenter,
  setSegmentationBackend,
} from '@/utils/backgroundSegmentation'
import {
  createVideoComposer,
  saveVideoBlob,
  detectSupportedCodecs,
} from '@/utils/videoComposer'
import { useSourceStore } from '@/stores/sourceStore'

const sourceStore = useSourceStore()

const props = defineProps({
  modelValue: Boolean,
  /** 提供一个 Canvas 元素用于录制 */
  recordCanvas: { type: Object, default: null },
})

const emit = defineEmits([
  'update:modelValue',
  'apply',
  'recording-start',
  'recording-stop',
])

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val),
})

// ==================== 抠像设置 ====================
const keyingMode = ref('ai')
const segBackend = ref('mediapipe')
const aiFps = ref(15)
const edgeFeatherRadius = ref(6)
const despillStrength = ref(70)
const chromaColor = ref('green')
const customChromaColor = ref('#00FF00')
const chromaSimilarity = ref(40)
const chromaBlend = ref(10)

// 模型下载
const modelStatus = ref('not_downloaded')
const isDownloading = ref(false)
const downloadPercent = ref(0)

// ==================== 背景设置 ====================
const bgType = ref('none')
const blurIntensity = ref(15)
const bgColor = ref('#1a1a2e')
const bgImagePath = ref('')
const bgImagePreview = ref('')
const bgVideoPath = ref('')
const bgVideoPreview = ref('')
const bgVideoLoop = ref(true)

// 预设颜色
const presetColors = [
  '#1a1a2e', '#16213e', '#0f3460', '#533483',
  '#e94560', '#2d3436', '#636e72', '#dfe6e9',
  '#00b894', '#00cec9', '#0984e3', '#6c5ce7',
  '#fd79a8', '#fdcb6e', '#e17055', '#ffffff',
]

// ==================== 录制设置 ====================
const isRecording = ref(false)
const isPaused = ref(false)
const recordDuration = ref(0)
const recordSizeMB = ref('0.00')
const recordFormat = ref('WebM/VP9')
const recordFormatType = ref('webm')
const recordBitrate = ref(5000000)
const recordFps = ref(30)
let videoRecorder = null

const canRecord = computed(() => {
  return keyingMode.value && bgType.value !== 'none'
})

// ==================== 抠像模式 ====================
const onKeyingModeChange = () => {
  if (isRecording.value) {
    stopRecording()
  }
}

const onSegBackendChange = (val) => {
  setSegmentationBackend(val)
  if (val === 'native') {
    ElMessage.info('已切换到 RVM 实验后端，需设置 window.__ALLOW_NATIVE_SEGMENTATION__ = true')
  }
}

const onChromaColorChange = () => {
  // 颜色切换无需额外操作
}

// ==================== 背景设置 ====================
const onBgTypeChange = () => {
  // 清理预览
  if (bgType.value !== 'image') {
    bgImagePreview.value = ''
  }
  if (bgType.value !== 'video') {
    bgVideoPreview.value = ''
  }
}

const selectBgImage = async () => {
  try {
    const selected = await open({
      multiple: false,
      filters: [
        { name: '图片', extensions: ['jpg', 'jpeg', 'png', 'bmp', 'webp'] },
        { name: '所有文件', extensions: ['*'] },
      ],
    })
    if (selected) {
      const path = Array.isArray(selected) ? selected[0] : selected
      bgImagePath.value = path
      // 生成预览
      try {
        const { convertFileSrc } = await import('@tauri-apps/api/core')
        bgImagePreview.value = convertFileSrc(path)
      } catch {
        bgImagePreview.value = path
      }
    }
  } catch (e) {
    console.error('[VirtualBackground] 选择背景图片失败:', e)
  }
}

const selectBgVideo = async () => {
  try {
    const selected = await open({
      multiple: false,
      filters: [
        { name: '视频', extensions: ['mp4', 'webm', 'mov', 'avi'] },
        { name: '所有文件', extensions: ['*'] },
      ],
    })
    if (selected) {
      const path = Array.isArray(selected) ? selected[0] : selected
      bgVideoPath.value = path
      // 生成预览
      try {
        const { convertFileSrc } = await import('@tauri-apps/api/core')
        bgVideoPreview.value = convertFileSrc(path)
      } catch {
        bgVideoPreview.value = path
      }
    }
  } catch (e) {
    console.error('[VirtualBackground] 选择背景视频失败:', e)
  }
}

// ==================== 模型下载 ====================
const handleDownloadModel = async () => {
  isDownloading.value = true
  modelStatus.value = 'downloading'
  downloadPercent.value = 0

  try {
    const result = await downloadModel((progress) => {
      if (progress) {
        downloadPercent.value = progress.progress || 0
        if (progress.status === 'completed') {
          modelStatus.value = 'completed'
        }
      }
    }, segBackend.value === 'native' ? 'auto' : 'mediapipe')

    if (result.success) {
      modelStatus.value = 'completed'
      ElMessage.success('AI 模型下载完成')
    } else {
      modelStatus.value = 'error'
      ElMessage.error(`模型下载失败: ${result.message}`)
    }
  } catch (e) {
    modelStatus.value = 'error'
    ElMessage.error(`模型下载失败: ${e.message}`)
  } finally {
    isDownloading.value = false
  }
}

// ==================== 录制控制 ====================
const toggleRecording = () => {
  if (isRecording.value) {
    stopRecording()
  } else {
    startRecording()
  }
}

const togglePause = () => {
  if (!videoRecorder) {return}
  if (isPaused.value) {
    videoRecorder.resume()
    isPaused.value = false
  } else {
    videoRecorder.pause()
    isPaused.value = true
  }
}

const startRecording = () => {
  if (!props.recordCanvas) {
    ElMessage.warning('请先开启抠像预览')
    return
  }

  try {
    videoRecorder = createVideoComposer(props.recordCanvas, {
      fps: recordFps.value,
      videoBitsPerSecond: recordBitrate.value,
      format: recordFormatType.value,
      onProgress: (info) => {
        recordDuration.value = info.duration
        recordSizeMB.value = info.sizeMB
      },
      onError: (err) => {
        console.error('[VirtualBackground] 录制错误:', err)
        ElMessage.error('录制出错: ' + err.message)
        isRecording.value = false
      },
    })

    videoRecorder.start()
    isRecording.value = true
    isPaused.value = false
    recordFormat.value = videoRecorder.format.codecName

    emit('recording-start')
    ElMessage.success('开始录制')
  } catch (e) {
    console.error('[VirtualBackground] 启动录制失败:', e)
    ElMessage.error('启动录制失败: ' + e.message)
  }
}

const stopRecording = async () => {
  if (!videoRecorder) {return}

  try {
    const blob = await videoRecorder.stop()
    isRecording.value = false
    isPaused.value = false

    // 保存文件
    const ext = recordFormatType.value
    const filename = `composed_video_${Date.now()}.${ext}`
    const savedPath = await saveVideoBlob(blob, filename)

    if (savedPath) {
      ElMessage.success(`视频已保存: ${savedPath}`)
      emit('recording-stop', { path: savedPath, blob, size: blob.size })
    } else {
      ElMessage.info('已取消保存')
    }
  } catch (e) {
    console.error('[VirtualBackground] 停止录制失败:', e)
    ElMessage.error('停止录制失败: ' + e.message)
  } finally {
    videoRecorder?.dispose()
    videoRecorder = null
  }
}

// ==================== 格式化 ====================
const formatDuration = (seconds) => {
  const m = Math.floor(seconds / 60)
  const s = Math.floor(seconds % 60)
  return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`
}

// ==================== 对话框操作 ====================
const handleClose = () => {
  // 如果正在录制，先停止
  if (isRecording.value) {
    stopRecording()
  }
  visible.value = false
}

const handleReset = () => {
  keyingMode.value = 'ai'
  segBackend.value = 'mediapipe'
  aiFps.value = 15
  chromaColor.value = 'green'
  chromaSimilarity.value = 40
  chromaBlend.value = 10
  bgType.value = 'none'
  blurIntensity.value = 15
  bgColor.value = '#1a1a2e'
  bgImagePath.value = ''
  bgImagePreview.value = ''
  bgVideoPath.value = ''
  bgVideoPreview.value = ''
  bgVideoLoop.value = true
  ElMessage.success('配置已重置')
}

const handleApply = () => {
  const config = buildConfig()
  emit('apply', config)

  if (config.keying.mode === 'ai') {
    setSegmentationBackend(config.keying.backend)
    sourceStore.triggerAiKeyingToggle({
      enabled: true,
      backend: config.keying.backend,
      fps: config.keying.fps,
      edge_feather_radius: config.keying.edgeFeatherRadius,
      despill_strength: config.keying.despillStrength,
      background_type: config.background.type,
      background_image: config.background.type === 'image' ? config.background.src : '',
      background_video: config.background.type === 'video' ? config.background.src : '',
      background_loop: config.background.loop !== false,
      blur_intensity: config.background.blurIntensity,
      background_color: config.background.color,
    })
  } else if (config.keying.mode === 'chroma') {
    sourceStore.triggerChromakeyToggle({
      enabled: true,
      color: config.keying.color,
      similarity: config.keying.similarity,
      blend: config.keying.blend,
      background_type: config.background.type,
      background_image: config.background.type === 'image' ? config.background.src : '',
      background_video: config.background.type === 'video' ? config.background.src : '',
      background_loop: config.background.loop !== false,
      blur_intensity: config.background.blurIntensity,
      background_color: config.background.color,
    })
  }

  ElMessage.success('虚拟背景配置已应用')
  visible.value = false
}

/**
 * 构建完整配置
 */
const buildConfig = () => {
  const config = {
    keying: {
      mode: keyingMode.value,
    },
    background: {
      type: bgType.value,
    },
  }

  // AI 抠像参数
  if (keyingMode.value === 'ai') {
    config.keying.backend = segBackend.value
    config.keying.fps = aiFps.value
    config.keying.edgeFeatherRadius = edgeFeatherRadius.value
    config.keying.despillStrength = despillStrength.value
  }

  // 绿幕抠像参数
  if (keyingMode.value === 'chroma') {
    const colorMap = {
      green: '0x00FF00',
      blue: '0x0000FF',
      custom: hexToRgb(customChromaColor.value),
    }
    config.keying.color = colorMap[chromaColor.value] || '0x00FF00'
    config.keying.similarity = chromaSimilarity.value / 100
    config.keying.blend = chromaBlend.value / 100
  }

  // 背景参数
  switch (bgType.value) {
    case 'blur':
      config.background.blurIntensity = blurIntensity.value
      break
    case 'color':
      config.background.color = bgColor.value
      break
    case 'image':
      config.background.src = bgImagePath.value
      break
    case 'video':
      config.background.src = bgVideoPath.value
      config.background.loop = bgVideoLoop.value
      break
  }

  return config
}

const hexToRgb = (hex) => {
  if (!hex || !hex.startsWith('#')) {return '0x00FF00'}
  const r = parseInt(hex.slice(1, 3), 16).toString(16).padStart(2, '0')
  const g = parseInt(hex.slice(3, 5), 16).toString(16).padStart(2, '0')
  const b = parseInt(hex.slice(5, 7), 16).toString(16).padStart(2, '0')
  return `0x${r}${g}${b}`.toUpperCase()
}

// ==================== 生命周期 ====================
onMounted(async () => {
  // 检查模型状态
  try {
    const available = await checkModelAvailable()
    if (available) {
      modelStatus.value = 'completed'
    }
  } catch {
    // 尝试直接加载
    try {
      const segmenter = await getSegmenter()
      if (segmenter) {
        modelStatus.value = 'completed'
      }
    } catch {
      modelStatus.value = 'not_downloaded'
    }
  }

  // 检测支持的编码
  const codecs = detectSupportedCodecs()
  console.log('[VirtualBackground] 支持的编码:', codecs)
})

onUnmounted(() => {
  if (videoRecorder) {
    videoRecorder.dispose()
    videoRecorder = null
  }
})
</script>

<style scoped lang="scss">
.virtual-bg-dialog {
  :deep(.el-dialog__body) {
    height: calc(100vh - 56px);
    max-height: none;
    overflow-y: auto;
    padding: 12px 16px;
  }
}

.section {
  margin-bottom: 10px;

  .section-title {
    margin: 0 0 8px 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    display: flex;
    align-items: center;
    gap: 6px;
  }
}

.radio-content {
  display: flex;
  align-items: center;
  gap: 4px;

  small {
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 11px;
    margin-left: 4px;
  }
}

.settings-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px 24px;

  .el-form-item {
    margin-bottom: 8px;
  }
}

.model-section {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;

  .model-tip {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.model-ready {
  display: flex;
  align-items: center;
  gap: 6px;
  color: #67c23a;
  font-size: 13px;
  font-weight: 500;
}

.bg-settings {
  margin-top: 12px;
  padding: 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;

  .el-form-item {
    margin-bottom: 8px;
  }
}

.slider-val {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-left: 8px;
}

.color-presets {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  margin-top: 8px;

  .color-swatch {
    width: 44px;
    height: 44px;
    border-radius: 6px;
    cursor: pointer;
    border: 2px solid transparent;
    transition: border-color 0.2s, transform 0.15s;

    &:hover {
      transform: scale(1.15);
    }

    &.active {
      border-color: var(--oem-primary, #3B82F6);
      box-shadow: 0 0 6px rgba(59, 130, 246, 0.4);
    }
  }
}

.file-input {
  display: flex;
  gap: 8px;

  .el-input {
    flex: 1;
  }
}

.bg-preview {
  margin-top: 8px;
  text-align: center;

  img, video {
    max-width: 100%;
    max-height: 180px;
    border-radius: 8px;
    border: 1px solid var(--oem-border, #1B2432);
  }
}

.record-controls {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-bottom: 12px;

  .record-info {
    display: flex;
    gap: 16px;
    font-size: 13px;
    color: var(--oem-text, #D6DFE9);

    .record-time {
      font-weight: 600;
      font-family: monospace;
      font-size: 16px;
      color: #f56c6c;
    }

    .record-size {
      color: var(--oem-text-dim, #7D8DA1);
    }

    .record-format {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
    }
  }
}

.record-settings {
  display: flex;
  gap: 24px;
  flex-wrap: wrap;

  .el-form-item {
    margin-bottom: 0;
  }
}

.dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
