<template>
  <el-dialog
    v-model="visible"
    title="虚拟抠像设置"
    width="700px"
    top="3vh"
    :close-on-click-modal="false"
    class="chromakey-dialog-wrapper"
    :z-index="2000"
    append-to-body
    @close="handleClose"
  >
    <!-- 抠像模式选择 -->
    <el-form-item label="抠像模式">
      <el-radio-group
        v-model="keyingMode"
        @change="onModeChange"
      >
        <el-radio value="ai">
          <div style="display: flex; align-items: center; gap: 8px">
            <span>🤖</span>
            <span>AI 人像分割</span>
          </div>
        </el-radio>
        <el-radio value="chroma">
          <div style="display: flex; align-items: center; gap: 8px">
            <span>🎨</span>
            <span>绿幕抠像</span>
          </div>
        </el-radio>
      </el-radio-group>
    </el-form-item>

    <!-- AI 人像分割设置 -->
    <div
      v-if="keyingMode === 'ai'"
      class="ai-settings"
    >
      <el-form-item label="启用 AI 抠像">
        <el-switch
          v-model="config.ai.enabled"
          @change="onAiEnabledChange"
        />
      </el-form-item>

      <el-form-item label="AI 模型">
        <el-select
          v-model="config.ai.model"
          :disabled="config.ai.enabled"
        >
          <el-option
            label="IS-Net (高精度)"
            value="isnet"
          />
          <el-option
            label="MobileNet (快速)"
            value="mobilenet"
          />
        </el-select>
      </el-form-item>

      <el-form-item label="处理帧率">
        <el-select v-model="config.ai.fps">
          <el-option
            label="15 FPS (推荐)"
            :value="15"
          />
          <el-option
            label="20 FPS"
            :value="20"
          />
          <el-option
            label="30 FPS (性能要求高)"
            :value="30"
          />
        </el-select>
      </el-form-item>

      <!-- 模型下载 -->
      <el-form-item label="模型下载">
        <div class="model-download-section">
          <div
            v-if="modelStatus === 'not_downloaded'"
            class="download-actions"
          >
            <el-button
              type="primary"
              :loading="isDownloading"
              @click="handleDownloadModel"
            >
              <el-icon><Download /></el-icon>
              下载 SegFormer 模型
            </el-button>
            <span class="download-tip">约 100MB，首次使用需下载</span>
          </div>

          <div
            v-else-if="modelStatus === 'downloading'"
            class="download-progress"
          >
            <el-progress
              :percentage="downloadPercent"
              :status="downloadStatus"
              :stroke-width="16"
              :show-text="true"
            />
            <div class="progress-text">
              {{ downloadText }}
            </div>
          </div>

          <div
            v-else-if="modelStatus === 'completed'"
            class="download-completed"
          >
            <el-icon class="success-icon">
              <CircleCheck />
            </el-icon>
            <span>模型已下载完成</span>
          </div>

          <div
            v-else-if="modelStatus === 'error'"
            class="download-error"
          >
            <el-icon class="error-icon">
              <CircleClose />
            </el-icon>
            <span>下载失败: {{ downloadError }}</span>
            <el-button
              size="small"
              @click="handleDownloadModel"
            >
              重试
            </el-button>
          </div>
        </div>
      </el-form-item>

      <el-alert
        type="info"
        :closable="false"
        style="margin-top: 15px"
      >
        <template #title>
          <strong>AI 人像分割：</strong>
          <ul style="margin: 8px 0 0 20px; font-size: 13px;">
            <li>无需绿幕背景，自动识别并分割人物</li>
            <li>首次使用需下载 AI 模型（约 100MB）</li>
            <li>建议在高性能设备上使用以获得更好效果</li>
          </ul>
        </template>
      </el-alert>
    </div>

    <!-- 绿幕抠像设置 -->
    <div
      v-if="keyingMode === 'chroma'"
      class="chroma-settings"
    >
      <el-form-item label="启用绿幕">
        <el-switch v-model="config.chromakey.enabled" />
      </el-form-item>

      <el-form-item label="抠像颜色">
        <el-radio-group
          v-model="selectedColor"
          @change="onColorChange"
        >
          <el-radio value="green">
            <div style="display: flex; align-items: center; gap: 8px">
              <div style="width: 24px; height: 24px; background: #00FF00; border-radius: 4px; border: 2px solid #FFFFFF;" />
              <span>绿色</span>
            </div>
          </el-radio>
          <el-radio value="blue">
            <div style="display: flex; align-items: center; gap: 8px">
              <div style="width: 24px; height: 24px; background: #0000FF; border-radius: 4px; border: 2px solid #FFFFFF;" />
              <span>蓝色</span>
            </div>
          </el-radio>
          <el-radio value="custom">
            <div style="display: flex; align-items: center; gap: 8px">
              <el-color-picker
                v-model="customColor"
                size="small"
              />
              <span>自定义</span>
            </div>
          </el-radio>
        </el-radio-group>
      </el-form-item>

      <el-form-item label="相似度">
        <el-slider
          v-model="config.chromakey.similarity"
          :min="0.1"
          :max="0.7"
          :step="0.05"
          :format-tooltip="formatTooltip"
        />
        <div class="slider-value">
          {{ (config.chromakey.similarity * 100).toFixed(0) }}%
        </div>
        <div class="form-tip">
          控制颜色匹配的严格程度。值越大，匹配范围越广
        </div>
      </el-form-item>

      <el-form-item label="边缘混合">
        <el-slider
          v-model="config.chromakey.blend"
          :min="0.0"
          :max="0.3"
          :step="0.01"
          :format-tooltip="formatTooltip"
        />
        <div class="slider-value">
          {{ (config.chromakey.blend * 100).toFixed(0) }}%
        </div>
        <div class="form-tip">
          控制边缘的平滑程度。值越大，边缘越柔和
        </div>
      </el-form-item>

      <el-form-item label="背景类型">
        <el-radio-group
          v-model="backgroundType"
          @change="onBackgroundTypeChange"
        >
          <el-radio value="none">
            无背景
          </el-radio>
          <el-radio value="image">
            图片
          </el-radio>
          <el-radio value="video">
            视频
          </el-radio>
          <el-radio value="blur">
            模糊
          </el-radio>
          <el-radio value="color">
            纯色
          </el-radio>
        </el-radio-group>
      </el-form-item>

      <el-form-item
        v-if="backgroundType === 'image'"
        label="背景图片"
      >
        <div class="background-input">
          <el-input
            v-model="config.chromakey.background_image"
            placeholder="C:\\backgrounds\\classroom.jpg"
            readonly
          />
          <el-button @click="selectBackground('image')">
            浏览
          </el-button>
        </div>
        <div class="form-tip">
          选择一张背景图片替换绿幕。支持 JPG/PNG 格式
        </div>
      </el-form-item>

      <el-form-item
        v-if="backgroundType === 'video'"
        label="背景视频"
      >
        <div class="background-input">
          <el-input
            v-model="config.chromakey.background_video"
            placeholder="C:\\backgrounds\\ocean.mp4"
            readonly
          />
          <el-button @click="selectBackground('video')">
            浏览
          </el-button>
        </div>
        <div class="form-tip">
          选择一个视频文件作为动态背景。支持 MP4/WebM 格式，将自动循环播放
        </div>
      </el-form-item>

      <el-form-item
        v-if="backgroundType === 'blur'"
        label="模糊强度"
      >
        <el-slider
          v-model="config.chromakey.blur_intensity"
          :min="5"
          :max="30"
          :step="1"
        />
        <div class="slider-value">
          {{ config.chromakey.blur_intensity }}px
        </div>
        <div class="form-tip">
          对原始画面进行模糊处理作为背景
        </div>
      </el-form-item>

      <el-form-item
        v-if="backgroundType === 'color'"
        label="背景颜色"
      >
        <el-color-picker v-model="config.chromakey.background_color" />
        <div class="form-tip">
          选择纯色作为背景
        </div>
      </el-form-item>

      <el-alert
        type="info"
        :closable="false"
        style="margin-top: 15px"
      >
        <template #title>
          <strong>绿幕抠像调优建议：</strong>
          <ul style="margin: 8px 0 0 20px; font-size: 13px;">
            <li>确保绿幕均匀受光，避免阴影</li>
            <li>人物与绿幕保持1-2米距离</li>
            <li>避免穿着与绿幕相近颜色的衣物</li>
            <li>先试录一段，根据效果微调参数</li>
          </ul>
        </template>
      </el-alert>
    </div>

    <!-- 预览 -->
    <el-divider />
    <div class="preview-section">
      <h4>参数预览</h4>
      <div class="preview-grid">
        <div class="preview-card">
          <div class="preview-label">
            模式
          </div>
          <div class="preview-value">
            {{ keyingMode === 'ai' ? 'AI 人像分割' : '绿幕抠像' }}
          </div>
        </div>
        <div
          v-if="keyingMode === 'ai'"
          class="preview-card"
        >
          <div class="preview-label">
            帧率
          </div>
          <div class="preview-value">
            {{ config.ai.fps }} FPS
          </div>
        </div>
        <div
          v-if="keyingMode === 'chroma'"
          class="preview-card"
        >
          <div class="preview-label">
            颜色
          </div>
          <div
            class="preview-value"
            :style="{ backgroundColor: previewColor }"
          >
            {{ colorLabel }}
          </div>
        </div>
        <div
          v-if="keyingMode === 'chroma'"
          class="preview-card"
        >
          <div class="preview-label">
            相似度
          </div>
          <div class="preview-value">
            {{ similarityLabel }}
          </div>
        </div>
      </div>
    </div>

    <template #footer>
      <el-button @click="handleReset">
        重置
      </el-button>
      <el-button
        type="primary"
        @click="handleSave"
      >
        保存配置
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup>
import { ref, reactive, computed, onMounted, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { Download, CircleCheck, CircleClose } from '@element-plus/icons-vue'
import { open } from '@tauri-apps/plugin-dialog'
import { downloadModel, checkModelAvailable, getSegmenter } from '@/utils/backgroundSegmentation'

const props = defineProps({
  modelValue: Boolean
})

const emit = defineEmits(['update:modelValue', 'save', 'ai-toggle', 'chromakey-toggle'])

const visible = computed({
  get: () => props.modelValue,
  set: (val) => emit('update:modelValue', val)
})

const keyingMode = ref('ai')
const selectedColor = ref('green')
const customColor = ref('#00FF00')
const backgroundType = ref('none')

const modelStatus = ref('not_downloaded')
const isDownloading = ref(false)
const downloadPercent = ref(0)
const downloadText = ref('')
const downloadStatus = ref(null)
const downloadError = ref('')

const config = reactive({
  ai: {
    enabled: false,
    model: 'isnet',
    fps: 15
  },
  chromakey: {
    enabled: false,
    color: '0x00FF00',
    similarity: 0.4,
    blend: 0.1,
    background_image: '',
    background_video: '',
    background_type: 'none',
    blur_intensity: 15,
    background_color: '#000000'
  }
})

const colorMap = {
  green: { hex: '0x00FF00', label: '绿色', css: '#00FF00' },
  blue: { hex: '0x0000FF', label: '蓝色', css: '#0000FF' }
}

const previewColor = computed(() => {
  if (selectedColor.value === 'custom') {
    return customColor.value
  }
  return colorMap[selectedColor.value]?.css || '#00FF00'
})

const colorLabel = computed(() => {
  if (selectedColor.value === 'custom') {
    return '自定义'
  }
  return colorMap[selectedColor.value]?.label || '绿色'
})

const similarityLabel = computed(() => {
  return `${(config.chromakey.similarity * 100).toFixed(0)}%`
})

const formatTooltip = (val) => {
  return `${(val * 100).toFixed(0)}%`
}

const onModeChange = () => {
  console.log('[虚拟抠像] 切换模式:', keyingMode.value)
}

const onAiEnabledChange = (enabled) => {
  console.log('[虚拟抠像] AI 抠像开关:', enabled)
  // 实时通知父组件 AI 抠像状态变化
  emit('ai-toggle', { enabled, model: config.ai.model, fps: config.ai.fps })
}

const onColorChange = () => {
  if (selectedColor.value === 'custom') {
    config.chromakey.color = hexToRrggbb(customColor.value)
  } else {
    config.chromakey.color = colorMap[selectedColor.value]?.hex || '0x00FF00'
  }
}

const hexToRrggbb = (hex) => {
  if (!hex || !hex.startsWith('#')) {return '0x00FF00'}
  const r = parseInt(hex.slice(1, 3), 16).toString(16).padStart(2, '0')
  const g = parseInt(hex.slice(3, 5), 16).toString(16).padStart(2, '0')
  const b = parseInt(hex.slice(5, 7), 16).toString(16).padStart(2, '0')
  return `0x${r}${g}${b}`.toUpperCase()
}

const selectBackground = async (type = 'image') => {
  try {
    const filters = type === 'video'
      ? [
          { name: '视频', extensions: ['mp4', 'webm', 'mov', 'avi'] },
          { name: '所有文件', extensions: ['*'] }
        ]
      : [
          { name: '图片', extensions: ['jpg', 'jpeg', 'png', 'bmp'] },
          { name: '所有文件', extensions: ['*'] }
        ]

    const selected = await open({
      multiple: false,
      filters
    })

    if (selected) {
      const path = Array.isArray(selected) ? selected[0] : selected
      if (type === 'video') {
        config.chromakey.background_video = path
      } else {
        config.chromakey.background_image = path
      }
    }
  } catch (error) {
    console.error('[虚拟抠像] 选择背景文件失败:', error)
    ElMessage.error('选择背景文件失败')
  }
}

const onBackgroundTypeChange = (type) => {
  config.chromakey.background_type = type
}

const handleDownloadModel = async () => {
  isDownloading.value = true
  modelStatus.value = 'downloading'
  downloadPercent.value = 0
  downloadText.value = '正在检查本地模型...'
  downloadStatus.value = 'warning'
  downloadError.value = ''

  try {
    // 先尝试直接加载本地模型（使用当前选择的模型类型）
    try {
      const segmenter = await getSegmenter(config.ai.model)
      if (segmenter) {
        modelStatus.value = 'completed'
        downloadPercent.value = 100
        downloadText.value = '模型已就绪'
        downloadStatus.value = 'success'
        ElMessage.success('模型已加载完成')
        isDownloading.value = false
        return
      }
    } catch (localLoadError) {
      console.warn('[虚拟抠像] 直接加载模型失败，尝试下载:', localLoadError.message)
    }

    // 直接加载失败，尝试下载
    downloadText.value = '正在连接服务器...'
    const result = await downloadModel((progress) => {
      if (progress) {
        const percent = progress.progress || 0
        downloadPercent.value = percent

        if (progress.status === 'completed') {
          downloadText.value = '模型下载完成！'
          downloadStatus.value = 'success'
        } else if (progress.status === 'error') {
          downloadText.value = '下载失败'
          downloadStatus.value = 'error'
        } else if (progress.status === 'loading') {
          downloadText.value = '正在加载模型...'
        } else {
          downloadText.value = `正在下载 ${progress.current_file || '模型文件'}... ${percent}%`
        }
      }
    }, config.ai.model)

    if (result.success) {
      modelStatus.value = 'completed'
      downloadPercent.value = 100
      downloadText.value = '模型下载完成！'
      downloadStatus.value = 'success'
      ElMessage.success(`${config.ai.model === 'isnet' ? 'IS-Net' : 'MobileNet'} 模型下载完成`)
    } else {
      modelStatus.value = 'error'
      downloadError.value = result.message
      ElMessage.error(`模型下载失败: ${result.message}`)
    }
  } catch (error) {
    modelStatus.value = 'error'
    downloadError.value = error.message
    ElMessage.error(`模型下载失败: ${error.message}`)
  } finally {
    isDownloading.value = false
  }
}

const formatBytes = (bytes) => {
  if (bytes === 0) {return '0 B'}
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i]
}

onMounted(async () => {
  // 检查模型是否已下载
  try {
    const available = await checkModelAvailable()
    console.log('[虚拟抠像] checkModelAvailable 结果:', available)
    if (available) {
      modelStatus.value = 'completed'
      downloadPercent.value = 100
      downloadText.value = '模型已就绪'
      downloadStatus.value = 'success'
      console.log('[虚拟抠像] 模型状态: 已下载')
      return
    }
  } catch (e) {
    console.warn('[虚拟抠像] checkModelAvailable 调用失败:', e)
  }

  // checkModelAvailable 返回 false 或调用失败，尝试直接加载模型
  try {
    console.log('[虚拟抠像] 尝试直接加载模型...')
    const segmenter = await getSegmenter()
    if (segmenter) {
      modelStatus.value = 'completed'
      downloadPercent.value = 100
      downloadText.value = '模型已就绪'
      downloadStatus.value = 'success'
      console.log('[虚拟抠像] 直接加载模型成功')
    } else {
      console.warn('[虚拟抠像] getSegmenter 返回 null/undefined')
      modelStatus.value = 'not_downloaded'
    }
  } catch (e) {
    console.warn('[虚拟抠像] 直接加载模型也失败:', e)
    modelStatus.value = 'not_downloaded'
  }
})

const handleClose = () => {
  visible.value = false
}

const handleReset = () => {
  config.ai = {
    enabled: false,
    model: 'isnet',
    fps: 15
  }
  config.chromakey = {
    enabled: false,
    color: '0x00FF00',
    similarity: 0.4,
    blend: 0.1,
    background_image: '',
    background_video: '',
    background_type: 'none',
    blur_intensity: 15,
    background_color: '#000000'
  }
  selectedColor.value = 'green'
  customColor.value = '#00FF00'
  backgroundType.value = 'none'
  keyingMode.value = 'ai'
  ElMessage.success('配置已重置')
}

const handleSave = () => {
  // 根据当前模式发送配置，避免 ai.enabled 和 chromakey.enabled 互相覆盖
  if (keyingMode.value === 'ai') {
    emit('save', {
      mode: 'ai',
      enabled: config.ai.enabled,
      model: config.ai.model,
      fps: config.ai.fps,
    })
    // 保存时也触发 AI 抠像切换，确保分割管线启动/停止
    emit('ai-toggle', {
      enabled: config.ai.enabled,
      model: config.ai.model,
      fps: config.ai.fps,
    })
  } else {
      emit('save', {
        mode: 'chroma',
        enabled: config.chromakey.enabled,
        color: config.chromakey.color,
        similarity: config.chromakey.similarity,
        blend: config.chromakey.blend,
        background_image: config.chromakey.background_image,
        background_video: config.chromakey.background_video,
        background_type: config.chromakey.background_type || backgroundType.value,
        blur_intensity: config.chromakey.blur_intensity,
        background_color: config.chromakey.background_color,
      })
      // 触发绿幕抠像切换
      emit('chromakey-toggle', {
        enabled: config.chromakey.enabled,
        color: config.chromakey.color,
        similarity: config.chromakey.similarity,
        blend: config.chromakey.blend,
        background_image: config.chromakey.background_image,
        background_video: config.chromakey.background_video,
        background_type: config.chromakey.background_type || backgroundType.value,
        blur_intensity: config.chromakey.blur_intensity,
        background_color: config.chromakey.background_color,
      })
      // 切换到绿幕模式时，确保关闭 AI 抠像
      emit('ai-toggle', { enabled: false })
    }

  ElMessage.success('虚拟抠像配置已保存')
  visible.value = false
}
</script>

<style scoped lang="scss">
.chromakey-dialog-wrapper {
  .el-dialog__body {
    padding: 20px;
    max-height: 60vh;
    overflow-y: auto;
  }

  .el-form-item {
    margin-bottom: 18px;
  }

  .slider-value {
    text-align: right;
    font-size: 12px;
    color: #909399;
    margin-top: 4px;
  }

  .form-tip {
    font-size: 12px;
    color: #909399;
    margin-top: 4px;
    line-height: 1.5;
  }

  .background-input {
    display: flex;
    gap: 8px;

    .el-input {
      flex: 1;
    }
  }

  .preview-section {
    h4 {
      margin: 0 0 12px 0;
      font-size: 14px;
      font-weight: 600;
      color: #303133;
    }
  }

  .preview-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: 12px;
  }

  .preview-card {
    background: #f5f7fa;
    border-radius: 8px;
    padding: 12px;
    text-align: center;
  }

  .preview-label {
    font-size: 12px;
    color: #909399;
    margin-bottom: 4px;
  }

  .preview-value {
    font-size: 14px;
    font-weight: 500;
    color: #303133;
    padding: 4px;
    border-radius: 4px;
    color: #fff;
  }

  .ai-settings, .chroma-settings {
    animation: fadeIn 0.2s ease;
  }

  .model-download-section {
    padding: 12px;
    background: #fafafa;
    border-radius: 8px;
  }

  .download-actions {
    display: flex;
    flex-direction: column;
    gap: 8px;

    .download-tip {
      font-size: 12px;
      color: #909399;
      text-align: center;
    }
  }

  .download-progress {
    .progress-text {
      font-size: 12px;
      color: #606266;
      text-align: center;
      margin-top: 8px;
    }
  }

  .download-completed {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 16px;

    .success-icon {
      color: #67c23a;
      font-size: 24px;
    }

    span {
      font-size: 14px;
      color: #67c23a;
      font-weight: 500;
    }
  }

  .download-error {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 16px;
    flex-wrap: wrap;

    .error-icon {
      color: #f56c6c;
      font-size: 20px;
    }

    span {
      font-size: 13px;
      color: #f56c6c;
    }
  }

  @keyframes fadeIn {
    from {
      opacity: 0;
      transform: translateY(-10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
}
</style>
