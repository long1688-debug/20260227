<template>
  <div class="source-preview-bar">
    <div class="preview-container">
      <!-- 预览网格 -->
      <div class="preview-grid">
        <div
          v-for="source in previewSources"
          :key="source.id"
          class="preview-item"
          :data-source-id="source.id"
          :class="{
            'dragging': isDragging && draggingSourceId === source.id,
            'selected': selectedSourceId === source.id
          }"
          draggable="true"
          @mousedown="onMouseDown($event, source)"
          @touchstart="onTouchStart($event, source)"
          @click="selectSource(source)"
          @dblclick="onDoubleClick(source)"
          @dragstart="onDragStart($event, source)"
          @dragend="onDragEnd($event, source)"
        >
          <!-- 视频预览 -->
          <div class="preview-video">
            <!-- 屏幕共享预览 -->
            <template v-if="source.type === 'screen' && source.stream">
              <video
                :ref="el => setVideoRef(source.id, el)"
                :key="`${source.id}-screen`"
                autoplay
                muted
                playsinline
                class="video-element"
                @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                @play="emitVideoEvent('play', $event, source)"
                @pause="emitVideoEvent('pause', $event, source)"
                @seeked="emitVideoEvent('seeked', $event, source)"
              />
            </template>

            <!-- 媒体文件预览 -->
            <template v-else-if="source.type === 'localVideo' && (source.url || source.filePath)">
              <video
                :ref="el => setVideoRef(source.id, el)"
                :key="`${source.id}-localVideo`"
                :src="source.url || source.filePath"
                :data-source-id="source.id"
                autoplay
                :muted="source.audioEnabled !== true"
                playsinline
                preload="metadata"
                class="video-element"
                @loadedmetadata="emitVideoEvent('loadedmetadata', $event, source)"
                @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                @play="emitVideoEvent('play', $event, source)"
                @pause="emitVideoEvent('pause', $event, source)"
                @seeked="emitVideoEvent('seeked', $event, source)"
              />
              <!-- 本地视频进度条 -->
              <div class="video-progress-bar">
                <input
                  type="range"
                  class="progress-slider"
                  :value="videoProgress[source.id] || 0"
                  :max="videoDuration[source.id] || 100"
                  @input="onProgressInput($event, source)"
                  @change="onProgressChange($event, source)"
                />
                <span class="progress-time">{{ formatTime(videoProgress[source.id] || 0) }} / {{ formatTime(videoDuration[source.id] || 0) }}</span>
              </div>
            </template>

            <!-- 网络摄像头预览 -->
            <template v-else-if="source.type === 'networkCamera'">
              <div class="camera-preview-wrapper">
                <!-- 🎯 缩略图显示（加载前，播放后隐藏） -->
                <img
                  v-if="thumbnails[source.id] && !isPlaying[source.id]"
                  :src="thumbnails[source.id]"
                  class="thumbnail-image"
                  alt="缩略图"
                >

                <video
                  :ref="el => setVideoRef(source.id, el)"
                  :key="`${source.id}-networkCamera`"
                  autoplay
                  muted
                  playsinline
                  class="video-element"
                  @loadedmetadata="emitVideoEvent('loadedmetadata', $event, source)"
                  @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                  @play="emitVideoEvent('play', $event, source)"
                  @pause="emitVideoEvent('pause', $event, source)"
                  @seeked="emitVideoEvent('seeked', $event, source)"
                />
              </div>
            </template>

            <!-- 摄像头预览（支持 localCamera 和 localDevice 类型） -->
            <template v-else-if="(['localCamera', 'localDevice', 'camera', 'usb'].includes(source.type))">
              <div class="camera-preview-wrapper">
                <video
                  :ref="el => setVideoRef(source.id, el)"
                  :key="`${source.id}-camera`"
                  autoplay
                  muted
                  playsinline
                  class="video-element"
                  @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                  @play="emitVideoEvent('play', $event, source)"
                  @pause="emitVideoEvent('pause', $event, source)"
                  @seeked="emitVideoEvent('seeked', $event, source)"
                />
                <!-- 摄像头占用提示 -->
                <div
                  v-if="!cameraStreams[source.id]"
                  class="camera-occupied-hint"
                >
                  <span class="hint-icon">📹</span>
                  <span class="hint-text">已在画布中使用</span>
                </div>
              </div>
            </template>

            <!-- 手机投屏预览 -->
            <template v-else-if="source.type === 'mobileScreen'">
              <div class="camera-preview-wrapper">
                <video
                  :ref="el => setVideoRef(source.id, el)"
                  :key="`${source.id}-mobileScreen`"
                  autoplay
                  muted
                  playsinline
                  class="video-element"
                  @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                  @play="emitVideoEvent('play', $event, source)"
                  @pause="emitVideoEvent('pause', $event, source)"
                  @seeked="emitVideoEvent('seeked', $event, source)"
                />
              </div>
            </template>

            <!-- AirPlay镜像预览 -->
            <template v-else-if="source.type === 'airplay'">
              <div class="camera-preview-wrapper">
                <video
                  :ref="el => setVideoRef(source.id, el)"
                  :key="`${source.id}-airplay`"
                  autoplay
                  muted
                  playsinline
                  class="video-element"
                  @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                  @play="emitVideoEvent('play', $event, source)"
                  @pause="emitVideoEvent('pause', $event, source)"
                  @seeked="emitVideoEvent('seeked', $event, source)"
                />
              </div>
            </template>

            <!-- 手机WiFi投屏预览 -->
            <template v-else-if="source.type === 'mobileCast'">
              <div class="camera-preview-wrapper">
                <video
                  :ref="el => setVideoRef(source.id, el)"
                  :key="`${source.id}-mobileCast`"
                  autoplay
                  muted
                  playsinline
                  class="video-element"
                  @error="onMobileCastVideoError($event, source)"
                  @timeupdate="emitVideoEvent('timeupdate', $event, source)"
                  @play="emitVideoEvent('play', $event, source)"
                  @pause="emitVideoEvent('pause', $event, source)"
                  @seeked="emitVideoEvent('seeked', $event, source)"
                />
              </div>
            </template>

            <!-- 思维导图预览 -->
            <template v-else-if="source.type === 'mindmap'">
              <div
                class="mindmap-preview-wrapper"
                style="width: 100%; height: 100%; background: #f7f8fa; overflow: hidden;"
              >
                <MindmapContent
                  :source="source"
                  @request-edit="onDoubleClick(source)"
                />
              </div>
            </template>

            <!-- 文档预览 -->
            <template v-else-if="['pdf', 'ppt', 'word', 'excel', 'txt', 'image'].includes(source.type)">
              <div class="document-preview-wrapper">
                <!-- PPT 使用专用组件 -->
                <PptContent
                  v-if="source.type === 'ppt'"
                  :source="source"
                  class="doc-content-inner"
                />
                <!-- Word 使用专用组件 -->
                <WordContent
                  v-else-if="source.type === 'word'"
                  :source="source"
                  class="doc-content-inner"
                />
                <!-- Excel 使用专用组件 -->
                <ExcelContent
                  v-else-if="source.type === 'excel'"
                  :source="source"
                  class="doc-content-inner"
                />
                <!-- PDF 使用 iframe 直接加载 -->
                <iframe
                  v-else-if="source.type === 'pdf' && source.url"
                  :src="source.url"
                  class="pdf-preview-frame"
                  frameborder="0"
                />
                <!-- 图片直接显示 -->
                <img
                  v-else-if="source.type === 'image' && source.url"
                  :src="source.url"
                  class="image-preview"
                  alt="图片预览"
                >
                <!-- 文本文件显示 -->
                <div
                  v-else-if="source.type === 'txt'"
                  class="txt-preview"
                >
                  <pre>{{ source.content || '文本内容加载中...' }}</pre>
                </div>
                <!-- 无 URL 后备显示 -->
                <div
                  v-else
                  class="doc-icon-fallback"
                >
                  <el-icon><Document /></el-icon>
                  <span>{{ source.name }}</span>
                </div>
              </div>
            </template>

            <!-- 其他类型 -->
            <template v-else>
              <div class="generic-preview">
                <el-icon><VideoCamera /></el-icon>
                <span>{{ source.name }}</span>
              </div>
            </template>

            <!--  源信息叠加层（仅显示名称和类型标签） -->
            <div class="preview-overlay">
              <div class="source-info">
                <span class="source-name">{{ source.name }}</span>
                <el-tag
                  :type="getSourceTypeTag(source.type)"
                  size="small"
                >
                  {{ getSourceTypeLabel(source.type) }}
                </el-tag>
              </div>
            </div>
          </div>
          <!-- 🎯 操作按钮区域（放在视频下方） -->
          <div class="preview-actions">
            <el-button
              type="primary"
              size="small"
              circle
              title="重命名"
              @click.stop="handleRenameSource(source)"
            >
              <el-icon><Edit /></el-icon>
            </el-button>
            <el-button
              type="danger"
              size="small"
              circle
              title="从预览移除"
              @click.stop="removeFromPreview(source)"
            >
              <el-icon><Close /></el-icon>
            </el-button>
          </div>
        </div>

        <!-- 空状态 -->
        <div
          v-if="previewSources.length === 0"
          class="empty-preview"
        >
          <el-empty
            description="暂无预览信号源"
            :image-size="0"
          >
            <template #image>
              <span />
            </template>
            <p class="hint">
              点击信号源管理中的信号源添加到预览
            </p>
          </el-empty>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted, nextTick } from 'vue'
import { ElMessage } from 'element-plus'
import { Close, Monitor, Document, VideoCamera, Edit } from '@element-plus/icons-vue'
import { useSourceStore } from '@/stores/sourceStore'
import PptContent from '@/components/teacher-window/canvas/contents/PptContent.vue'
import WordContent from '@/components/teacher-window/canvas/contents/WordContent.vue'
import ExcelContent from '@/components/teacher-window/canvas/contents/ExcelContent.vue'
import MindmapContent from '@/components/teacher-window/canvas/contents/MindmapContent.vue'
import { useRtspPlayer } from '@/composables/useRtspPlayer'
import { createMseCastPlayer } from '@/utils/mseCastPlayer'
import { useVideoSync } from '@/composables/useVideoSync'
import {
  acquireSharedCameraStream,
  releaseSharedCameraStream
} from '@/utils/sharedCameraStream'
// 🎯 导入 Tauri 文件 API，用于前端直接写入录制文件
import { writeBinaryFile } from '@/utils/tauri-api'
import { getVideoDir, finalizeVideo } from '@/utils/video-management-api'

const sourceStore = useSourceStore()

// 🎯 初始化 RTSP 播放器 Composable
const rtspPlayer = useRtspPlayer()

// 🎯 视频同步 - 预览区域本地视频作为 Master
const { registerMasterVideo, clearMasterVideo, seekAll } = useVideoSync()

// ==================== 预览区域统一录制 ====================
const isPreviewRecording = ref(false)
const previewRecordTime = ref('00:00:00')
let previewRecordTimer = null
let previewRecordSeconds = 0
let previewRecorders = [] // 存储所有活跃的 MediaRecorder 实例
let pendingBlobs = [] // 停止录制后待保存的 Blob 数据

// 可录制的信号源类型
const recordableSourceTypes = ['camera', 'usb', 'localCamera', 'localDevice', 'remoteCamera', 'mrCamera', 'mobileCamera', 'remoteDesktop', 'remote_desktop', 'screen', 'mobileScreen']

/**
 * 切换预览区域统一录制
 */
async function togglePreviewRecording() {
  if (isPreviewRecording.value) {
    await stopPreviewRecording()
  } else {
    await startPreviewRecording()
  }
}

/**
 * 开始预览区域统一录制
 */
async function startPreviewRecording() {
  try {
    const sources = previewSources.value
    const recordableSources = sources.filter(s => recordableSourceTypes.includes(s.type))

    if (recordableSources.length === 0) {
      ElMessage.warning('预览区域没有可录制的信号源')
      return
    }

    previewRecorders = []
    pendingBlobs = []
    let startedCount = 0

    for (const source of recordableSources) {
      try {
        const videoEl = videoRefMap.value[source.id]
        if (!videoEl) {continue}

        // 获取视频流
        const stream = videoEl.captureStream ? videoEl.captureStream() : (videoEl.srcObject || source.stream)
        if (!stream) {
          console.warn(`[预览录制] 信号源 "${source.name}" 无可用流，跳过`)
          continue
        }

        const recorder = new MediaRecorder(stream, { mimeType: 'video/webm;codecs=vp9' })
        const chunks = []
        // 🎯 显式捕获当前循环迭代的 source 信息，避免闭包引用问题
        const capturedSourceName = source.name
        const capturedSourceType = source.type

        recorder.ondataavailable = (e) => {
          if (e.data.size > 0) {chunks.push(e.data)}
        }

        recorder.onstop = () => {
          const blob = new Blob(chunks, { type: 'video/webm' })
          // 将 Blob 暂存，稍后在 stopPreviewRecording 中统一保存
          pendingBlobs.push({
            sourceName: capturedSourceName,
            sourceType: capturedSourceType,
            blob,
            durationSec: previewRecordSeconds
          })
        }

        recorder.start(1000)
        previewRecorders.push({ sourceId: source.id, recorder, sourceName: capturedSourceName })
        startedCount++
      } catch (e) {
        console.warn(`[预览录制] 信号源 "${source.name}" 录制启动失败:`, e)
      }
    }

    if (startedCount === 0) {
      ElMessage.error('预览录制启动失败：没有可用的视频流')
      return
    }

    isPreviewRecording.value = true
    previewRecordSeconds = 0
    previewRecordTime.value = '00:00:00'
    startPreviewRecordTimer()

    // 通知父组件预览录制状态变更
    emit('preview-recording-change', { recording: true })

    ElMessage.success(`已开始录制 ${startedCount} 个预览信号源`)
  } catch (error) {
    console.error('[预览录制] 启动失败:', error)
    ElMessage.error('预览录制启动失败')
  }
}

/**
 * 停止预览区域统一录制 - 通过 Tauri 后端保存到录制目录
 */
async function stopPreviewRecording() {
  try {
    const finalDuration = previewRecordSeconds

    // 为每个 recorder 创建一个 Promise，在 onstop 中 resolve
    // 注意：不能覆盖 onstop，而是在现有 onstop 之后追加 resolve
    const stopPromises = previewRecorders.map((item) => {
      return new Promise((resolve) => {
        try {
          if (item.recorder && item.recorder.state !== 'inactive') {
            // 包装原有 onstop，确保数据收集完成后 resolve
            const originalOnStop = item.recorder.onstop
            item.recorder.onstop = (e) => {
              // 先执行原来的 onstop（收集 blob 到 pendingBlobs）
              if (originalOnStop) {
                originalOnStop.call(item.recorder, e)
              }
              // 然后 resolve
              resolve()
            }
            // requestData 确保最后一个数据块被收集
            item.recorder.requestData()
            item.recorder.stop()
          } else {
            resolve()
          }
        } catch (e) {
          console.warn(`[预览录制] 停止 "${item.sourceName}" 录制失败:`, e)
          resolve()
        }
      })
    })

    // 等待所有 recorder 的 onstop 触发（数据收集完成）
    await Promise.all(stopPromises)
    // 再等一小段时间确保所有 onstop 回调执行完毕
    await new Promise(r => setTimeout(r, 200))

    previewRecorders = []
    isPreviewRecording.value = false
    stopPreviewRecordTimer()
    // 通知父组件预览录制状态变更
    emit('preview-recording-change', { recording: false })

    // 通过 Tauri 后端将 Blob 数据保存到录制目录
    const savedCount = await savePendingBlobsToBackend(finalDuration)

    if (savedCount > 0) {
      ElMessage.success(`预览录制已停止，${savedCount} 个文件已保存到录制目录`)
    } else {
      ElMessage.warning('预览录制已停止，但文件保存失败')
    }
  } catch (error) {
    console.error('[预览录制] 停止失败:', error)
    ElMessage.error('停止预览录制失败')
  }
}

/**
 * 将待保存的 Blob 通过前端直接写入 + 后端注册元数据
 * 🎯 修复：不再通过 base64 IPC 传 Blob（Tauri IPC 有大小限制），
 * 改用 writeBinaryFile 直接写入录制目录，然后调用 finalizeVideo 注册元数据
 */
async function savePendingBlobsToBackend(durationSec) {
  let savedCount = 0

  for (const item of pendingBlobs) {
    try {
      // 生成安全文件名（不含非法字符）
      const safeName = String(item.sourceName || 'preview').replace(/[\\/:*?"<>|]/g, '_').slice(0, 30)
      const filename = `preview_${safeName}_${Date.now()}.webm`

      // 获取录制目录
      const dir = await getVideoDir()
      const fullPath = `${dir}/${filename}`

      console.log(`[预览录制] 准备保存文件: ${fullPath}, Blob大小: ${item.blob.size} bytes`)

      // 将 Blob 转为 Uint8Array 并通过 writeBinaryFile 直接写入磁盘
      const arrayBuffer = await item.blob.arrayBuffer()
      const uint8Array = Array.from(new Uint8Array(arrayBuffer))
      await writeBinaryFile(fullPath, uint8Array)

      // 注册视频元数据到后端索引
      await finalizeVideo(filename, 'mediarecorder', item.durationSec || durationSec)

      savedCount++
      console.log(`[预览录制] ✅ 文件已保存: ${fullPath}`)
    } catch (e) {
      console.error(`[预览录制] ❌ 保存 "${item.sourceName}" 失败:`, e)
      ElMessage.error(`保存 "${item.sourceName}" 录像失败: ${e.message || e}`)
    }
  }

  pendingBlobs = []
  return savedCount
}

function startPreviewRecordTimer() {
  previewRecordTimer = setInterval(() => {
    previewRecordSeconds++
    const h = Math.floor(previewRecordSeconds / 3600)
    const m = Math.floor((previewRecordSeconds % 3600) / 60)
    const s = previewRecordSeconds % 60
    previewRecordTime.value = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }, 1000)
}

function stopPreviewRecordTimer() {
  if (previewRecordTimer) {
    clearInterval(previewRecordTimer)
    previewRecordTimer = null
  }
  previewRecordTime.value = '00:00:00'
  previewRecordSeconds = 0
}
// ==================== 预览区域统一录制 END ====================

// 🎯 缩略图缓存 { sourceId: base64Image }
const thumbnails = ref({})

// 🎯 播放状态 { sourceId: boolean } - 用于控制缩略图显示
const isPlaying = ref({})

// 🎯 本地视频进度和时长 { sourceId: number }
const videoProgress = ref({})
const videoDuration = ref({})

// 🎯 定义 emit 事件
const emit = defineEmits([
  'drag-start',
  'drag-end',
  'mouse-down',
  'touch-start',
  'rename-source',
  'remove-source',
  'timeupdate',
  'loadedmetadata',
  'play',
  'pause',
  'seeked',
  'preview-recording-change',  // 预览录制状态变化通知父组件
  'edit-mindmap'
])

/**
 * 清理 URL 中的反引号和多余空格
 */
function cleanUrl(url) {
  if (!url) {return url;}
  return url.trim().replace(/^`\s*/, '').replace(/\s*`$/, '');
}

// 状态定义
const selectedSourceId = ref(null)
const isDragging = ref(false)
const draggingSourceId = ref(null)
const videoRefMap = ref({})
const cameraStreams = ref({})

// 获取预览信号源列表
const previewSources = computed(() => {
  // 🎯 修复：使用 sourceStore 的 previewSources getter，保持一致性
  return sourceStore.previewSources
})

// 选择信号源
const selectSource = (source) => {
  selectedSourceId.value = source.id
}

// 🎯 存储拖拽图像引用，用于在 dragend 时清理
let dragImageElement = null

// 🎯 HTML5 拖拽开始
const onDragStart = (event, source) => {
  console.log('[SourcePreviewBar] HTML5 拖拽开始:', source.name, source.type, source.id)

  isDragging.value = true
  draggingSourceId.value = source.id

  // 🎯 获取视频状态（播放位置、播放状态等）
  const videoEl = videoRefMap.value[source.id]
  const videoState = {
    currentTime: videoEl?.currentTime || 0,
    paused: videoEl?.paused !== false,
    volume: videoEl?.volume || 1,
    muted: videoEl?.muted || false,
    playbackRate: videoEl?.playbackRate || 1
  }

  // 克隆源数据并添加视频状态
  let sourceWithState = {
    ...source,
    videoState,
    streamId: source.id
  }

  // 如果是网络摄像头，获取完整的配置信息
  if (source.type === 'netcam' || source.type === 'networkCamera') {
    const sourceConfig = sourceStore.getSourceConfig(source.id);
    if (sourceConfig) {
      sourceWithState = { ...sourceWithState, ...sourceConfig };
    }
    // 同时从 sources 数组中合并最新数据
    const sourceInstance = sourceStore.sources.find(s => s.id === source.id);
    if (sourceInstance) {
      sourceWithState = { ...sourceWithState, ...sourceInstance };
    }
  }

  // 🎯 修复：注册 MediaStream 到全局注册表，防止 JSON 序列化时丢失
  if ((['localCamera', 'localDevice', 'camera', 'usb', 'mobileScreen'].includes(source.type) ||
       ['screen', 'remoteDesktop', 'screenShare'].includes(source.type)) &&
      source.stream) {
    import('@/utils/streamRegistry').then(mod => {
      mod.default.register(source.id, source.stream);
      console.log(`[SourcePreviewBar] 注册流到 streamRegistry: ${source.id}`);
    });
  }

  // 设置拖拽数据 - 关键：必须设置 JSON 格式的数据
  event.dataTransfer.effectAllowed = 'copy'
  event.dataTransfer.setData('sourceId', source.id)
  event.dataTransfer.setData('sourceType', source.type)
  event.dataTransfer.setData('sourceName', source.name)
  event.dataTransfer.setData('application/json', JSON.stringify(sourceWithState))

  // 设置拖拽图像（可选）
  if (event.currentTarget) {
    dragImageElement = event.currentTarget.cloneNode(true)
    dragImageElement.style.opacity = '0.8'
    dragImageElement.style.width = '180px'
    document.body.appendChild(dragImageElement)
    event.dataTransfer.setDragImage(dragImageElement, 90, 60)
  }

  // 🎯 发出事件给父组件，包含视频状态
  emit('drag-start', sourceWithState)
}

// 🎯 HTML5 拖拽结束
const onDragEnd = () => {
  console.log('[SourcePreviewBar] HTML5 拖拽结束')
  isDragging.value = false
  draggingSourceId.value = null

  // 🎯 关键修复：确保清理拖拽图像（防止拖拽取消时残留）
  if (dragImageElement && dragImageElement.parentNode) {
    try {
      document.body.removeChild(dragImageElement)
      console.log('[SourcePreviewBar] 清理拖拽图像元素')
    } catch (e) {
      console.warn('[SourcePreviewBar] 清理拖拽图像失败:', e)
    } finally {
      dragImageElement = null
    }
  }

  // 🎯 发出事件给父组件
  emit('drag-end')
}

// 🎯 鼠标按下（用于自定义拖拽 - 兼容 Tauri）
const onMouseDown = (event, source) => {
  // 只处理左键
  if (event.button !== 0) {return}

  console.log('[SourcePreviewBar] 鼠标按下，开始拖拽:', source.name, source.type)

  // 🎯 关键修复：临时禁用 HTML5 原生拖拽，避免同时触发两条拖拽路径
  // 否则自定义鼠标拖拽 + HTML5 dragstart/drop 都会触发 cloneSourceForCanvas，
  // 导致信号源重复添加到全局列表
  const target = event.currentTarget || event.target;
  if (target && target.draggable) {
    target.draggable = false;
    // 在下一个微任务恢复 draggable，确保 HTML5 dragstart 不会触发
    setTimeout(() => {
      if (target) {target.draggable = true;}
    }, 0);
  }

  // 🎯 关键修复：捕获视频状态（播放位置、播放状态等），与 onDragStart 保持一致
  // 确保鼠标拖拽路径也能传递 videoState，实现本地视频拖拽同步
  const videoEl = videoRefMap.value[source.id]
  if (videoEl) {
    source.videoState = {
      currentTime: videoEl.currentTime || 0,
      paused: videoEl.paused !== false,
      volume: videoEl.volume || 1,
      muted: videoEl.muted || false,
      playbackRate: videoEl.playbackRate || 1
    }
  }

  // 🎯 发出 mouse-down 事件，isFromPreview 设为 true 表示从预览区域拖拽
  emit('mouse-down', event, source, true)
}

// 🎯 双击思维导图源项 - 打开编辑弹窗
const onDoubleClick = (source) => {
  if (source.type === 'mindmap') {
    emit('edit-mindmap', source)
  }
}

// 🎯 触摸开始（用于移动端/触摸屏拖拽）
const onTouchStart = (event, source) => {
  // 阻止默认行为（防止页面滚动）
  event.preventDefault();

  console.log('[SourcePreviewBar] 触摸开始:', source.name)

  // 🎯 关键修复：捕获视频状态，与 onDragStart 保持一致
  const videoEl = videoRefMap.value[source.id]
  if (videoEl) {
    source.videoState = {
      currentTime: videoEl.currentTime || 0,
      paused: videoEl.paused !== false,
      volume: videoEl.volume || 1,
      muted: videoEl.muted || false,
      playbackRate: videoEl.playbackRate || 1
    }
  }

  // 🎯 发出触摸事件给父组件
  emit('touch-start', event, source)
}

// 从预览移除信号源
const removeFromPreview = (source) => {
  // 🎯 发出 remove-source 事件给父组件处理
  emit('remove-source', source)

  ElMessage.success(`已从预览移除 "${source.name}"`)
}

// 🎯 重命名信号源 - 发出 rename-source 事件给父组件（打开重命名对话框）
const handleRenameSource = (source) => {
  emit('rename-source', source)
}

// 获取信号源类型标签
const getSourceTypeLabel = (type) => {
  const labels = {
    localCamera: '摄像头',
    localVideo: '本地视频',
    remoteDesktop: '屏幕共享',
    ppt: 'PPT课件',
    word: 'Word文档',
    pdf: 'PDF文档',
    networkCamera: '网络摄像头',
    captureCard: '采集卡',
    mobileScreen: '手机投屏'
  }
  return labels[type] || type
}

// 获取信号源类型标签颜色
const getSourceTypeTag = (type) => {
  const tags = {
    localCamera: 'primary',
    localVideo: 'success',
    remoteDesktop: 'warning',
    ppt: 'info',
    word: 'info',
    pdf: 'info',
    networkCamera: 'primary',
    captureCard: 'primary',
    mobileScreen: 'danger'
  }
  return tags[type] || 'info'  // 默认返回 'info' 而不是空字符串
}

// 视频元数据加载完成
const onVideoLoadedMetadata = (source) => {
  console.log(`视频 "${source.name}" 元数据加载完成`)
}

// 🎯 统一处理视频事件并发出给父组件
const emitVideoEvent = (eventName, event, source) => {
  // 🎯 关键修复：本地视频seeked事件 - 直接触发全局同步
  // 预览区域作为主控，快进/跳转时必须立即同步到画布
  if (eventName === 'seeked' && source.type === 'localVideo') {
    const video = event.target;
    if (video && video.currentTime !== undefined) {
      try {
        seekAll(video.currentTime, source.id);
        console.log(`[SourcePreviewBar] seeked 全局同步: sourceId=${source.id}, time=${video.currentTime.toFixed(2)}s`);
      } catch (e) {
        console.warn('[SourcePreviewBar] seekAll 调用失败:', e);
      }
    }
  }
  // 🎯 本地视频进度和时长跟踪
  if (source.type === 'localVideo') {
    const video = event.target;
    if (video) {
      if (eventName === 'timeupdate' && video.currentTime !== undefined) {
        videoProgress.value[source.id] = video.currentTime;
      }
      if (eventName === 'loadedmetadata' && video.duration !== undefined && !isNaN(video.duration)) {
        videoDuration.value[source.id] = video.duration;
      }
    }
  }
  // 发出事件给父组件
  emit(eventName, { event, source })
}

// 🎯 格式化时间显示 (秒 -> mm:ss)
const formatTime = (seconds) => {
  if (!seconds || isNaN(seconds)) {return '00:00';}
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

// 🎯 进度条拖动中（实时更新视频位置，但不触发全局同步）
const onProgressInput = (event, source) => {
  const video = videoRefMap.value[source.id];
  if (video && video.duration) {
    const newTime = parseFloat(event.target.value);
    video.currentTime = newTime;
    videoProgress.value[source.id] = newTime;
  }
}

// 🎯 进度条拖动结束（触发全局同步到画布）
const onProgressChange = (event, source) => {
  const video = videoRefMap.value[source.id];
  if (video && video.duration) {
    const newTime = parseFloat(event.target.value);
    video.currentTime = newTime;
    videoProgress.value[source.id] = newTime;
    // 触发全局同步
    try {
      seekAll(newTime, source.id);
      console.log(`[SourcePreviewBar] 进度条拖动结束全局同步: sourceId=${source.id}, time=${newTime.toFixed(2)}s`);
    } catch (e) {
      console.warn('[SourcePreviewBar] seekAll 调用失败:', e);
    }
  }
}

// 自动检测可用摄像头设备
const getAvailableCameras = async () => {
  try {
    const devices = await navigator.mediaDevices.enumerateDevices()
    return devices.filter(d => d.kind === 'videoinput')
  } catch (error) {
    console.error('获取摄像头设备列表失败:', error)
    return []
  }
}

// 初始化摄像头视频流
const initCameraStream = async (source, videoEl) => {
  try {
    if (!videoEl) {return}

    // 🎯 修复：防止重复初始化导致闪烁
    if (videoEl.srcObject) {
      console.log(`[SourcePreviewBar] 摄像头 "${source.name}" 已初始化，跳过重复初始化`)
      return
    }

    let constraints = {
      video: {
        width: { ideal: 1920, min: 640 },
        height: { ideal: 1080, min: 480 },
        frameRate: { ideal: 30 }
      }
    }
    let detectedDeviceId = source.deviceId

    // 如果有 deviceId，使用指定设备
    if (source.deviceId) {
      constraints = {
        video: {
          deviceId: source.deviceId,
          width: { ideal: 1920, min: 640 },
          height: { ideal: 1080, min: 480 },
          frameRate: { ideal: 30 }
        }
      }
    } else {
      // 没有 deviceId，自动检测并使用第一个可用摄像头
      const cameras = await getAvailableCameras()
      if (cameras.length > 0) {
        // 🎯 修复：不直接修改 source 对象，使用局部变量
        detectedDeviceId = cameras[0].deviceId
        constraints = {
          video: {
            deviceId: cameras[0].deviceId,
            width: { ideal: 1920, min: 640 },
            height: { ideal: 1080, min: 480 },
            frameRate: { ideal: 30 }
          }
        }

        // 🎯 通过 store 更新 deviceId，保持单向数据流
        sourceStore.updateSource(source.id, { deviceId: cameras[0].deviceId })
      }
    }

    const stream = await acquireSharedCameraStream(
      detectedDeviceId || 'default-camera',
      constraints.video
    )

    videoEl.srcObject = stream
    cameraStreams.value[source.id] = stream

    // 🎯 修复：只有当流确实变化时才更新 store，避免无限循环
    if (!source.stream || source.stream.id !== stream.id) {
      sourceStore.updateSource(source.id, { stream })
    }

    console.log(`[SourcePreviewBar] 摄像头 "${source.name}" 流初始化成功`)
  } catch (error) {
    console.error('初始化摄像头流失败:', error)
    // 🎯 显示错误图标提示用户
    rtspPlayer.showFailedOverlay(source.id, '摄像头初始化失败')
    // 仅在用户拒绝权限时不显示消息，其他错误显示提示
    if (error.name !== 'NotAllowedError') {
      ElMessage.error(`摄像头初始化失败: ${error.message}`)
    }
  }
}

// 初始化网络摄像头RTSP流（委托给 useRtspPlayer Composable）
const initNetworkCameraStream = async (source, videoEl) => {
  if (!videoEl || !source) {return}

  await rtspPlayer.initNetworkCameraStream(source, videoEl, {
    onPlaying: (src) => {
      isPlaying.value[src.id] = true
    },
    onError: (src) => {
      isPlaying.value[src.id] = false
    }
  })
}

// 手机投屏 FLV 流播放器缓存
const mobileScreenFlvPlayers = {}
const mobileCastMsePlayers = new Map() // key: `${sourceId}_${videoEl._mseId}` → player
let mseIdCounter = 0

// 初始化手机投屏 FLV 流（二维码投屏方式）
const initMobileScreenFlvStream = async (source, videoEl) => {
  if (!videoEl || !source) {return}

  const sourceId = source.id

  if (mobileScreenFlvPlayers[sourceId]) {
    console.log('[SourcePreviewBar] 手机投屏已初始化，跳过')
    return
  }

  const flvUrl = source.stream || source.ws_flv_url || source.flv_url
  if (!flvUrl) {
    console.warn('[SourcePreviewBar] 手机投屏无有效流地址')
    return
  }

  console.log('[SourcePreviewBar] 初始化手机投屏 FLV 流:', source.name, 'URL:', flvUrl)

  try {
    const flvjs = await import('flv.js')

    if (!flvjs.isSupported()) {
      console.warn('[SourcePreviewBar] 浏览器不支持 FLV.js，回退到原生播放')
      videoEl.src = flvUrl
      videoEl.load()
      return
    }

    const flvPlayer = flvjs.createPlayer({
      type: 'flv',
      url: flvUrl,
      isLive: true,
      hasAudio: true,
      hasVideo: true,
      enableStashBuffer: true,
      stashInitialSize: 128
    })

    flvPlayer.attachMediaElement(videoEl)

    flvPlayer.on(flvjs.Events.ERROR, (errorType, errorDetail) => {
      console.error('[SourcePreviewBar] 手机投屏 FLV 播放器错误:', errorType, errorDetail)
      isPlaying.value[sourceId] = false
    })

    flvPlayer.on(flvjs.Events.LOADING_COMPLETE, () => {
      console.log('[SourcePreviewBar] 手机投屏 FLV 加载完成')
      isPlaying.value[sourceId] = true
    })

    flvPlayer.load()
    mobileScreenFlvPlayers[sourceId] = flvPlayer
    videoEl._flvPlayer = flvPlayer

    console.log('[SourcePreviewBar] 手机投屏 FLV 播放器初始化完成')
  } catch (error) {
    console.error('[SourcePreviewBar] 初始化手机投屏 FLV 播放器失败:', error)
    videoEl.src = flvUrl
    videoEl.load()
  }
}

// 手机投屏 video 元素错误处理
const onMobileCastVideoError = (event, source) => {
  const videoEl = event.target
  const err = videoEl?.error
  console.error('[SourcePreviewBar] mobileCast video 错误:', {
    code: err?.code,
    message: err?.message,
    src: videoEl?.src?.substring(0, 50),
    readyState: videoEl?.readyState,
    networkState: videoEl?.networkState,
    sourceId: source?.id
  })
  // 错误码参考:
  // 1 = MEDIA_ERR_ABORTED
  // 2 = MEDIA_ERR_NETWORK
  // 3 = MEDIA_ERR_DECODE
  // 4 = MEDIA_ERR_SRC_NOT_SUPPORTED
}

// 初始化手机 WiFi 投屏 MSE 流（WebSocket + MediaRecorder 方案）
const initMobileCastMseStream = async (source, videoEl) => {
  if (!videoEl || !source) {return}

  const sourceId = source.id

  const wsUrl = source.properties?.wsPlayUrl || source.properties?.ws_play_url || source.wsPlayUrl || ''
  if (!wsUrl) {
    console.warn('[SourcePreviewBar] 手机 WiFi 投屏无 WebSocket 地址')
    return
  }

  // 为每个 videoEl 分配唯一 ID，支持同 sourceId 的多个 video 元素
  if (!videoEl._mseId) {
    videoEl._mseId = ++mseIdCounter
  }
  const playerKey = `${sourceId}_${videoEl._mseId}`

  // 如果当前 videoEl 已有播放器且 URL 未变，跳过
  const existingPlayer = mobileCastMsePlayers.get(playerKey)
  if (existingPlayer) {
    if (videoEl._mseWsUrl === wsUrl) {
      console.log(`[SourcePreviewBar] 手机投屏 MSE 已初始化且 URL 未变，跳过 (key=${playerKey})`)
      return
    }
    console.log(`[SourcePreviewBar] 手机投屏 MSE URL 已变更，销毁旧播放器 (key=${playerKey})`)
    try {
      existingPlayer.stop()
    } catch (e) {
      console.warn('[SourcePreviewBar] 销毁旧 MSE 播放器出错:', e.message)
    }
    mobileCastMsePlayers.delete(playerKey)
  }

  console.log(`[SourcePreviewBar] 初始化手机 WiFi 投屏 MSE 流: ${source.name} WS URL: ${wsUrl} key: ${playerKey}`)

  try {
    const player = createMseCastPlayer(videoEl, wsUrl)

    player.on('ready', (info) => {
      console.log('[SourcePreviewBar] 手机 WiFi 投屏 MSE 就绪, mode:', info?.mode || 'webm')
      isPlaying.value[sourceId] = true
      // 就绪后广播 MediaStream，供其他 video 元素（如主画布）通过 captureStream 获取
      if (info?.mode !== 'jpeg') {
        try {
          const stream = videoEl.captureStream() || videoEl.mozCaptureStream?.()
          if (stream) {
            // 注册到全局注册表（用于时序问题：VideoPreview 可能晚于 ready 事件订阅）
            if (typeof window !== 'undefined') {
              if (!window.__mobileCastStreams) {window.__mobileCastStreams = {}}
              window.__mobileCastStreams[sourceId] = stream
            }
            // 通过全局事件总线广播
            window.dispatchEvent(new CustomEvent('mobileCast-stream-ready', {
              detail: { sourceId, stream }
            }))
            console.log('[SourcePreviewBar] 已广播 mobileCast MediaStream, tracks:', stream.getVideoTracks().length)
          }
        } catch (e) {
          console.warn('[SourcePreviewBar] captureStream 失败:', e.message)
        }
      } else {
        console.log('[SourcePreviewBar] JPEG 模式，跳过 captureStream')
      }
    })

    player.on('error', (err) => {
      console.error('[SourcePreviewBar] 手机 WiFi 投屏 MSE 错误:', err?.message)
      isPlaying.value[sourceId] = false
    })

    player.on('ended', () => {
      console.log('[SourcePreviewBar] 手机 WiFi 投屏 MSE 已结束')
      isPlaying.value[sourceId] = false
    })

    player.on('waiting', (data) => {
      console.log('[SourcePreviewBar] 手机 WiFi 投屏等待推流:', data?.message)
    })

    await player.start()
    mobileCastMsePlayers.set(playerKey, player)
    videoEl._msePlayer = player
    videoEl._mseWsUrl = wsUrl

    console.log('[SourcePreviewBar] 手机 WiFi 投屏 MSE 初始化完成')
  } catch (error) {
    console.error('[SourcePreviewBar] 初始化手机 WiFi 投屏 MSE 失败:', error)
    isPlaying.value[sourceId] = false
  }
}

// 设置 video 引用到 Map 中
const setVideoRef = (sourceId, el) => {
  if (el) {
    videoRefMap.value[sourceId] = el
  } else {
    // 当元素被移除时，先清理资源
    cleanupSourceResources(sourceId)
    delete videoRefMap.value[sourceId]
  }
}

// 🎯 清理指定源的资源（播放器、流等）
const cleanupSourceResources = (sourceId) => {
  console.log(`[SourcePreviewBar] cleanupSourceResources: ${sourceId}`)

  // 🎯 关键修复：注销本地视频的同步 Master
  clearMasterVideo(sourceId)

  // 1. 使用 Composable 销毁 FLV 播放器
  rtspPlayer.destroyPlayerBySourceId(sourceId)

  // 2. 清理 videoRefMap 中的视频元素引用
  const videoEl = videoRefMap.value[sourceId]
  if (videoEl) {
    // 只断开 video 元素的 srcObject 引用，不直接 stop 底层 track
    // 摄像头流是共享流，track 的生命周期由 releaseSharedCameraStream 引用计数管理
    // 其他流（screen 等）的生命周期由 sourceStore 管理
    if (videoEl.srcObject) {
      console.log(`[SourcePreviewBar] 断开 video srcObject: ${sourceId}`)
      videoEl.srcObject = null
    }

    // 清除 src
    if (videoEl.src) {
      videoEl.src = ''
    }
  }

  // 3. 清理 cameraStreams 中的共享摄像头流引用
  if (cameraStreams.value[sourceId]) {
    console.log(`[SourcePreviewBar] 释放共享摄像头流引用: ${sourceId}`)
    // 不直接 stop track，由 releaseSharedCameraStream 管理引用计数
    // 只有当引用计数归零时才会真正 stop track
    delete cameraStreams.value[sourceId]

    const src = sourceStore.sources.find(s => s.id === sourceId)
    const sharedKey = src?.deviceId || 'default-camera'
    releaseSharedCameraStream(sharedKey)
  }

  // 4. 从 videoRefMap 中移除引用
  delete videoRefMap.value[sourceId]

  // 5. 清理缩略图缓存
  delete thumbnails.value[sourceId]

  // 6. 清理播放状态
  delete isPlaying.value[sourceId]

  // 7. 清理覆盖层
  rtspPlayer.hideOverlay(sourceId)

  // 8. 清理手机投屏 FLV 播放器
  if (mobileScreenFlvPlayers[sourceId]) {
    try {
      mobileScreenFlvPlayers[sourceId].destroy()
      console.log(`[SourcePreviewBar] 销毁手机投屏 FLV 播放器: ${sourceId}`)
    } catch (error) {
      console.warn(`[SourcePreviewBar] 销毁手机投屏 FLV 播放器时出错: ${error.message}`)
    }
    delete mobileScreenFlvPlayers[sourceId]
  }

  // 9. 清理手机 WiFi 投屏 MSE 播放器（所有该 sourceId 下的播放器）
  for (const [key, player] of mobileCastMsePlayers) {
    if (key.startsWith(sourceId + '_')) {
      try {
        player.stop()
        console.log(`[SourcePreviewBar] 销毁手机 WiFi 投屏 MSE 播放器: ${key}`)
      } catch (error) {
        console.warn(`[SourcePreviewBar] 销毁手机 WiFi 投屏 MSE 播放器出错: ${error.message}`)
      }
      mobileCastMsePlayers.delete(key)
    }
  }
}

// 🎯 存储上一次的预览源列表，用于检测被移除的源
let previousPreviewSources = []

// 🎯 防抖定时器引用
let previewSourcesDebounceTimer = null

// 🎯 防抖处理预览源变化
const handlePreviewSourcesChange = async (newSources) => {
  await nextTick()

  // 🎯 找出被移除的源并清理资源
  const newSourceIds = new Set(newSources.map(s => s.id))
  const removedSources = previousPreviewSources.filter(s => !newSourceIds.has(s.id))

  removedSources.forEach((removedSource) => {
    console.log(`[SourcePreviewBar] 检测到源被移除，清理资源: ${removedSource.name}`)
    cleanupSourceResources(removedSource.id)
  })

  // 更新之前的源列表
  previousPreviewSources = [...newSources]

  // 初始化新添加的源
  newSources.forEach((source) => {
    const videoEl = videoRefMap.value[source.id]

    if (source.type === 'screen' && source.stream && videoEl) {
      videoEl.srcObject = source.stream
    } else if (['localCamera', 'localDevice', 'camera', 'usb'].includes(source.type) && videoEl) {
      //  修复：只有当视频元素还没有流时才初始化，避免重复初始化导致闪烁
      if (!videoEl.srcObject) {
        initCameraStream(source, videoEl)
      }
    } else if (source.type === 'networkCamera' && videoEl) {
      // 🎯 新增：处理网络摄像头RTSP流
      console.log('[SourcePreviewBar] 检测到网络摄像头，加载RTSP流:', source.name)
      initNetworkCameraStream(source, videoEl)
    } else if (source.type === 'localVideo' && videoEl) {
      // 🎯 关键修复：本地视频注册为 Master，实现预览到画布的同步
      // 预览区域作为主控，画布作为从属，播放/暂停/seek 操作会同步到画布
      // 🎯 本地视频默认关闭音频，只有在音频选项里勾选才开启声音
        const registerLocalVideoMaster = () => {
        registerMasterVideo(videoEl, source)
        // 🎯 注册后根据用户音频设置决定是否静音（默认静音）
        const shouldMute = source.audioEnabled !== true
        videoEl.muted = shouldMute
        if (source.audioEnabled === undefined) {
          sourceStore.updateSource(source.id, { audioEnabled: false })
        }
        console.log(`[SourcePreviewBar] 本地视频已注册为主控: ${source.name}, muted=${shouldMute}`)
      }
      if (videoEl.readyState >= 1) {
        registerLocalVideoMaster()
      } else {
        videoEl.addEventListener('loadedmetadata', registerLocalVideoMaster, { once: true })
      }
    } else if (source.type === 'mobileScreen' && source.stream && videoEl) {
      // 🎯 处理手机投屏流（二维码投屏使用 FLV URL）
      console.log('[SourcePreviewBar] 检测到手机投屏，加载流:', source.name, 'stream:', source.stream)

      if (source.stream instanceof MediaStream) {
        // USB 投屏方式：直接使用 MediaStream
        if (!videoEl.srcObject) {
          videoEl.srcObject = source.stream
        }
      } else {
        // 二维码投屏方式：使用 FLV 流
        initMobileScreenFlvStream(source, videoEl)
      }
    } else if (source.type === 'airplay' && videoEl) {
      // 🎯 处理 AirPlay 镜像投屏流
      console.log('[SourcePreviewBar] 检测到 AirPlay 投屏，加载流:', source.name)
      initMobileScreenFlvStream(source, videoEl)
    } else if (source.type === 'mobileCast') {
      if (videoEl) {
        console.log('[SourcePreviewBar] 检测到手机 WiFi 投屏，加载 MSE 流:', source.name)
        initMobileCastMseStream(source, videoEl)
      } else {
        // Video element not ready yet, retry after a tick
        console.warn('[SourcePreviewBar] mobileCast videoEl 未就绪，重试:', source.name)
        setTimeout(() => {
          const retryEl = videoRefMap.value[source.id]
          if (retryEl) {
            initMobileCastMseStream(source, retryEl)
          } else {
            console.warn('[SourcePreviewBar] mobileCast videoEl 重试仍未就绪:', source.name)
          }
        }, 300)
      }
    }
  })
}

// 监听预览源变化，初始化视频元素并清理被移除源的资源
watch(
  () => previewSources.value,
  () => {
    // 🎯 防抖处理：避免频繁变化时重复初始化
    if (previewSourcesDebounceTimer) {
      clearTimeout(previewSourcesDebounceTimer)
    }
    previewSourcesDebounceTimer = setTimeout(() => {
      handlePreviewSourcesChange(previewSources.value)
    }, 200)  // 🎯 200ms防抖延迟
  },
  { deep: true }
)

// 组件卸载时清理资源
onUnmounted(() => {
  console.log('[SourcePreviewBar] 组件卸载，清理所有播放器')

  // 停止预览录制
  if (isPreviewRecording.value) {
    stopPreviewRecording()
  }
  stopPreviewRecordTimer()

  // 🎯 清理防抖定时器
  if (previewSourcesDebounceTimer) {
    clearTimeout(previewSourcesDebounceTimer)
    previewSourcesDebounceTimer = null
  }

  // 🎯 委托给 RTSP 播放器 Composable 进行清理
  rtspPlayer.onUnmount()

  // 释放所有共享摄像头流引用（不直接 stop track，由引用计数管理）
  Object.entries(cameraStreams.value).forEach(([sourceId, stream]) => {
    const src = sourceStore.sources.find(s => s.id === sourceId)
    const sharedKey = src?.deviceId || 'default-camera'
    releaseSharedCameraStream(sharedKey)
  })
  cameraStreams.value = {}
})

// 🎯 暴露预览录制状态和方法给父组件（用于工具栏联动）
defineExpose({
  isPreviewRecording,
  previewRecordTime,
  stopPreviewRecording,
  togglePreviewRecording
})




</script>

<style scoped lang="scss">
.source-preview-bar {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;         // 🎯 关键修复：允许收缩到任意高度
  background: var(--bg-secondary, #1B263B);
  border-top: 1px solid var(--border-color, #415A77);
  border-radius: 8px;
}


.preview-container {
  flex: 1;
  min-height: 0;         // 🎯 关键修复：允许flex子元素正常收缩
  overflow-x: auto;
  overflow-y: auto;
  padding: 10px 12px;
}

.preview-grid {
  display: flex;
  gap: 12px;
  height: 100%;
  align-items: stretch;

  .preview-item {
    width: 220px;
    height: 100%;
    flex: 0 0 220px;
    background: var(--bg-primary, #0D1B2A);
    border: 2px solid var(--border-color, #415A77);
    border-radius: 8px;
    overflow: hidden;
    cursor: move;
    transition: all 0.2s ease;
    display: flex;
    flex-direction: column;

    // 🎯 触摸优化：禁用默认触摸行为，防止页面滚动
    touch-action: none;
    -webkit-user-select: none;
    user-select: none;
    -webkit-tap-highlight-color: transparent;

    &:hover {
      border-color: var(--color-primary, #4CC9F0);
      box-shadow: 0 2px 8px rgba(76, 201, 240, 0.2);
    }

    &.selected {
      border-color: var(--color-primary, #4CC9F0);
    }

    &.dragging {
      opacity: 0.6;
      transform: scale(0.98);
    }

    // 🎯 触摸激活状态（可选）
    &:active {
      transform: scale(0.95);
    }
  }

  .empty-preview {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;

    .hint {
      font-size: 12px;
      color: var(--text-secondary, #ADB5BD);
      margin-top: 8px;
    }
  }
}

.preview-video {
  position: relative;
  width: 100%;
  flex: 1;
  min-height: 0;
  background: #000;

  .video-element {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  // 🎯 本地视频进度条
  .video-progress-bar {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    background: rgba(0, 0, 0, 0.7);
    padding: 4px 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    z-index: 5;

    .progress-slider {
      flex: 1;
      height: 4px;
      -webkit-appearance: none;
      appearance: none;
      background: rgba(255, 255, 255, 0.3);
      border-radius: 2px;
      outline: none;
      cursor: pointer;

      &::-webkit-slider-thumb {
        -webkit-appearance: none;
        appearance: none;
        width: 12px;
        height: 12px;
        border-radius: 50%;
        background: var(--color-primary, #4CC9F0);
        cursor: pointer;
      }

      &::-moz-range-thumb {
        width: 12px;
        height: 12px;
        border-radius: 50%;
        background: var(--color-primary, #4CC9F0);
        cursor: pointer;
        border: none;
      }
    }

    .progress-time {
      font-size: 10px;
      color: #fff;
      white-space: nowrap;
      min-width: 80px;
      text-align: right;
    }
  }

  // 摄像头预览容器
  .camera-preview-wrapper {
    width: 100%;
    height: 100%;
    position: relative;
    background: #000;

    .video-element {
      width: 100%;
      height: 100%;
      object-fit: contain;
    }

    // 摄像头占用提示
    .camera-occupied-hint {
      position: absolute;
      top: 0;
      left: 0;
      right: 0;
      bottom: 0;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      background: rgba(0, 0, 0, 0.8);

      .hint-icon {
        font-size: 32px;
        margin-bottom: 8px;
      }

      .hint-text {
        font-size: 12px;
        color: var(--text-secondary, #ADB5BD);
      }
    }
  }

  // 文档预览容器
  .document-preview-wrapper {
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #fff;
    position: relative;

    // 嵌入的文档内容组件缩放适配
    .doc-content-inner {
      width: 100%;
      height: 100%;
      transform-origin: top left;
      pointer-events: none; // 预览条内禁止交互，防止误操作
    }

    // PDF iframe
    .pdf-preview-frame {
      width: 100%;
      height: 100%;
      border: none;
      pointer-events: none;
    }

    // 无 URL 后备图标
    .doc-icon-fallback {
      width: 100%;
      height: 100%;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      background: var(--bg-primary, #0D1B2A);

      .el-icon {
        font-size: 48px;
        color: var(--text-secondary, #ADB5BD);
        margin-bottom: 8px;
      }

      span {
        font-size: 12px;
        color: var(--text-secondary, #ADB5BD);
        text-align: center;
        padding: 0 8px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        max-width: 100%;
      }
    }
  }

  .screen-preview,
  .document-preview,
  .generic-preview {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    background: var(--bg-primary, #0D1B2A);

    .el-icon {
      font-size: 48px;
      color: var(--text-secondary, #ADB5BD);
      margin-bottom: 8px;
    }

    span {
      font-size: 14px;
      color: var(--text-secondary, #ADB5BD);
    }
  }

  .preview-overlay {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    background: linear-gradient(to bottom, rgba(0,0,0,0.7) 0%, transparent 60%, transparent 100%);
    display: flex;
    flex-direction: column;
    justify-content: flex-start;
    padding: 8px;
    opacity: 0;
    transition: opacity 0.2s ease;
    z-index: 10;
    pointer-events: none;

    .preview-item:hover & {
      opacity: 1;
      pointer-events: auto;
    }
  }

  // 🎯 操作按钮区域（视频下方）
  .preview-actions {
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 8px;
    padding: 8px;
    background: var(--bg-primary, #0D1B2A);
    border-top: 1px solid var(--border-color, #415A77);

    .el-button {
      pointer-events: auto !important;
      cursor: pointer !important;
    }
  }

  .source-info {
    display: flex;
    flex-direction: column;
    gap: 4px;

    .source-name {
      font-size: 12px;
      color: #fff;
      font-weight: 500;
      text-shadow: 0 1px 2px rgba(0,0,0,0.5);
    }
  }

  // 🎯 缩略图样式
  .thumbnail-image {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    z-index: 1;
    opacity: 0.8;
    transition: opacity 0.3s ease;
  }

  .camera-preview-wrapper {
    position: relative;
    width: 100%;
    height: 100%;

    .video-element {
      position: absolute;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      z-index: 2;
      object-fit: contain;
    }
  }
}
</style>
