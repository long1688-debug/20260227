<template>
  <div class="teacher-window" :class="{ 'license-pending': !licenseVerified }">
    <!-- 许可证验证 -->
    <LicenseGuard
      v-if="!licenseVerified"
      @license-verified="onLicenseVerified"
      @license-failed="onLicenseFailed"
      @trial-expired="onTrialExpired"
    />

    <!-- 主教师界面 -->
    <div
      v-else
      class="app-shell"
    >
      <!-- 标题栏 -->
      <TitleBar>
        <template #toolbar>
          <!-- 🆕 使用独立的视频操作工具栏组件 -->
          <VideoOperationToolbar
            :is-annotation-enabled="isAnnotationEnabled"
            @enable-annotation="enableAnnotationForAll"
            @disable-annotation="disableAnnotation"
          />
        </template>
      </TitleBar>

      <!-- 主内容区 -->
      <div class="main-content-wrapper">
        <!-- 左侧内容区（视频 + 预览栏） -->
        <div class="content-area">
          <div class="main-content">
            <!-- 视频区域 -->
            <div class="video-area">
              <!-- 🆕 渲染引擎主画布（覆盖模式） -->
              <div
                v-if="useRenderEngine"
                class="render-overlay"
              >
                <RenderEngineWrapper
                  ref="renderEngineRef"
                  :sources="mappedRenderSources"
                  :layout-type="convertLayoutType(currentLayout)"
                  :width="1280"
                  :height="720"
                  :auto-start="true"
                  @ready="onRenderReady"
                  @error="onRenderError"
                  @source-ready="onSourceReady"
                  @source-error="onSourceError"
                  @element-click="onRenderElementClick"
                  @layout-change="onLayoutChange"
                />

                <!-- 浮动工具栏 -->
                <div class="render-floating-toolbar">
                  <button
                    class="tool-btn"
                    :class="{ active: isDrawingMode }"
                    @click="toggleDrawingMode"
                  >
                    <span>✏️</span>
                  </button>
                  <button
                    class="tool-btn"
                    @click="captureScreen"
                  >
                    <span>📷</span>
                  </button>
                  <button
                    class="tool-btn"
                    @click="switchRenderLayout"
                  >
                    <span>🔀</span>
                  </button>
                  <button
                    class="tool-btn"
                    @click="toggleRenderEngine"
                  >
                    <span>{{ useRenderEngine ? '🔄' : '🎬' }}</span>
                  </button>
                </div>

                <!-- YOLO 检测模式状态指示器 -->
                <div class="yolo-status-indicator">
                  <div class="status-row">
                    <span class="status-label">网络:</span>
                    <span
                      class="status-value"
                      :style="{ color: getNetworkStatusText.color }"
                    >
                      {{ getNetworkStatusText.icon }} {{ getNetworkStatusText.text }}
                    </span>
                  </div>
                  <div class="status-row">
                    <span class="status-label">检测模式:</span>
                    <span
                      class="status-value"
                      :style="{ color: getDetectionModeText.color }"
                    >
                      {{ getDetectionModeText.icon }} {{ getDetectionModeText.text }}
                    </span>
                  </div>
                </div>
              </div>

              <!-- 🆕 标准视频网格（传统模式） -->
              <VideoGrid
                v-if="!useRenderEngine"
                :key="currentLayout"
                :current-layout="currentLayout"
                :canvas-sources="mappedCanvasSources"
                :canvas-source-map="canvasSourceMap"
                :drag-over-index="dragOverIndex"
                :is-dragging="!!isDraggingSource"
                :network-quality="networkQuality"
                :custom-grid-count="customGridCount"
                :is-maximized="isMaximized"
                :maximized-index="maximizedIndex"
                :global-subtitle="globalSubtitle"
                :subtitle-visible="subtitleVisible"
                :current-subtitle-text="currentSubtitleText"
                @toggle-maximize="handleToggleMaximize"
                @show-network-detail="handleShowNetworkDetail"
                @drop="handleVideoGridDrop"
                @drag-over="onDragOver"
                @drag-leave="onDragLeave"
                @video-drop="handleVideoGridDrop"
                @pip-drop="handlePipDrop"
                @pip-drag-over="handlePipDragOver"
                @pip-drag-leave="handlePipDragLeave"
                @recording-changed="handleRecordingChanged"
                @set-video-preview-ref="handleSetVideoPreviewRef"
                @set-pip-ref="handleSetPipRef"
                @clear-cell="handleClearCell"
                @show-properties="handleShowSourceProperties"
              />

              <!-- 全局批注画布（覆盖整个视频区域，通过 annotationStore 控制显隐） -->
              <AnnotationCanvas
                @annotation-start="handleAnnotationStart"
                @annotation-end="handleAnnotationEnd"
              />

              <!-- 💡 全局覆盖层组件（显示在视频区域内） -->
              <TimerOverlay />
              <CountdownOverlay />
              <LogoOverlay />
              <SpotlightOverlay />
              <CastQrcodeOverlay />

              <!-- 🆕 实时字幕显示条（Whisper 语音识别） -->
              <div
                v-if="isVideoSubtitleRunning || videoSubtitleLoading"
                class="video-subtitle-bar"
              >
                <div
                  v-if="videoSubtitleLoading"
                  class="subtitle-loading"
                >
                  <el-icon class="is-loading">
                    <Loading />
                  </el-icon>
                  <span>正在加载语音识别模型...</span>
                </div>
                <div
                  v-else
                  class="subtitle-text"
                >
                  {{ videoSubtitleText || '正在聆听...' }}
                </div>
              </div>

              <!-- 🎯 打点标记画面提示层（canvas 实现：既显示在画面上，也会被区域流合成进录制） -->
              <canvas
                ref="markerToastCanvasRef"
                class="marker-toast-canvas"
                aria-hidden="true"
              />
            </div>

            <!-- 信号源预览栏（固定在内容区底部） -->
            <div class="global-preview-bar">
              <SourcePreviewBar
                ref="sourcePreviewBarRef"
                @rename-source="handleOpenRenameSource"
                @remove-source="handleRemoveSource"
                @drag-start="handleDragStart"
                @drag-end="handleDragEnd"
                @mouse-down="processMouseDown"
                @touch-start="processTouchStart"
                @preview-recording-change="handlePreviewRecordingChange"
                @seeked="handlePreviewSeeked"
                @edit-mindmap="handleEditMindmap"
              />
            </div>

            <!-- 🎯 思维导图编辑弹窗（双击源预览栏思维导图项触发） -->
            <el-dialog
              v-model="mindmapEditDialog.visible"
              :title="mindmapEditDialog.title"
              fullscreen
              :close-on-click-modal="false"
              destroy-on-close
              append-to-body
              class="mindmap-edit-dialog"
              @close="onMindmapEditClose"
            >
              <MindMapEditor
                v-if="mindmapEditDialog.visible"
                :initial-data="mindmapEditDialog.data"
                style="height: calc(100vh - 55px)"
                @save="handleMindmapSave"
              />
            </el-dialog>
          </div>
        </div>

        <!-- 右侧边栏（拉通到最底部） -->
        <SidePanel
          ref="sidePanelRef"
          :is-preview-recording="isPreviewRecording"
          :preview-record-time="previewRecordTime"
          :canvas-record-time="canvasRecordTime"
          :video-previews="videoPreviews"
          :canvas-source-map="canvasSourceMap"
          :is-annotation-enabled="isAnnotationEnabled"
          @start-stream="handleStartStream"
          @stop-stream="handleStopStream"
          @start-recording="handleStartRecording"
          @pause-recording="handlePauseRecording"
          @stop-recording="handleStopRecording"
          @toggle-preview-recording="handleTogglePreviewRecording"
          @rename-source="handleOpenRenameSource"
          @local-video-audio-change="handleLocalVideoAudioChange"
          @system-audio-change="handleSystemAudioChange"
          @microphone-change="handleMicrophoneChange"
          @speaker-change="handleSpeakerChange"
          @scene-change="handleSceneChange"
          @add-scene="handleAddScene"
          @remove-scene="handleRemoveScene"
          @rename-scene="handleRenameScene"
          @duplicate-scene="handleDuplicateScene"
          @record-audio-source-change="handleRecordAudioSourceChange"
          @show-add-source="handleShowAddSourceDialog"
          @toggle-annotation="enableAnnotationForAll"
          @open-settings="showSettingsDialog = true"
        >
          <template #layout>
            <div class="panel-header">
              <h3>场景布局</h3>
            </div>
            <LayoutPanel
              :scenes="scenes"
              :current-scene-id="currentSceneId"
              @scene-change="handleSceneChange"
              @add-scene="handleAddScene"
              @remove-scene="handleRemoveScene"
              @rename-scene="handleRenameScene"
              @duplicate-scene="handleDuplicateScene"
            />
          </template>

          <!-- 🎯 信号源管理面板（已移除，点击信号源按钮直接弹出添加对话框） -->
          <template #sources>
            <div style="padding: 20px; text-align: center; color: #778DA9;">
              请通过"信号源"按钮弹出管理对话框
            </div>
          </template>

          <!-- 🎯 媒体文件面板 -->
          <template #mediaFiles>
            <div style="padding: 20px; text-align: center; color: #778DA9;">
              媒体文件功能已整合到右侧面板
            </div>
          </template>
        </SidePanel>

        <!-- AI语音助手组件 - 已隐藏 -->

        <!-- 🎤 Whisper 语音输入和实时字幕 -->
      </div>

      <!-- 全局对话框和组件 -->
      <RecordingManagerDialog
        v-model="showRecordingDialog"
        :recordings="recordings"
        :recording-filter="recordingFilter"
        @play-recording="handleOpenPlayback"
        @load-recordings="loadRecordings"
        @export-recording="exportRecording"
        @delete-recording="deleteRecordingFromComposable"
      />
      <el-dialog
        v-model="showExamManagementDialog"
        :fullscreen="isExamManagementMaximized"
        :width="isExamManagementMaximized ? '100vw' : 'min(92vw, 1480px)'"
        :top="isExamManagementMaximized ? '0' : '4vh'"
        :show-close="false"
        :close-on-click-modal="false"
        class="exam-management-dialog"
        append-to-body
        destroy-on-close
      >
        <template #header>
          <div class="exam-dialog-header">
            <span class="exam-dialog-title">考试管理</span>
            <div class="exam-dialog-actions">
              <el-button
                text
                circle
                :aria-label="isExamManagementMaximized ? '还原窗口' : '最大化窗口'"
                @click="isExamManagementMaximized = !isExamManagementMaximized"
              >
                <el-icon>
                  <ScaleToOriginal v-if="isExamManagementMaximized" />
                  <FullScreen v-else />
                </el-icon>
              </el-button>
              <el-button
                text
                circle
                aria-label="关闭考试管理"
                @click="showExamManagementDialog = false"
              >
                <el-icon><Close /></el-icon>
              </el-button>
            </div>
          </div>
        </template>
        <div
          class="exam-dialog-content"
          :class="{ maximized: isExamManagementMaximized }"
        >
          <ExamManagementPanel />
        </div>
      </el-dialog>
      <SettingsDialog
        v-model="showSettingsDialog"
        :settings="settings"
        @save-settings="handleSaveSettings"
        @reset-settings="handleResetSettings"
      />
      <SubtitleManagerDialog
        v-model="showSubtitleDialog"
        @edit-subtitle="handleEditSubtitle"
        @delete-subtitle="handleDeleteSubtitle"
        @export-subtitles="handleExportSubtitles"
        @import-subtitles="handleImportSubtitles"
      />
      <AddSourceDialog
        v-model="showAddSourceDialog"
        :local-devices="localDevices"
        :capture-devices="captureDevicesList"
        :scanner-devices="scannerDevicesList"
        :sources="sourceStore.sources.filter(s => !s.isClone)"
        @submit-source-form="handleSubmitNewSource"
        @add-to-preview="handleAddToPreview"
        @remove-from-preview="handleRemoveFromPreview"
        @rename-source="handleRenameSource"
        @delete-source="handleDeleteSource"
        @update-network-camera="handleUpdateNetworkCamera"
      />
      <ScreenShareDialog
        v-model="showScreenShareDialog"
        @start="handleScreenShareStart"
      />

      <!-- 虚拟抠像对话框 -->
      <ChromakeyDialog
        v-model="showChromakeyDialog"
        @save="handleChromakeySave"
        @ai-toggle="handleAiToggle"
        @chromakey-toggle="handleChromakeyToggle"
      />

      <!-- AI抠像 + 虚拟背景对话框（完整版：含背景类型选择/图片/视频/模糊/纯色 + 录制） -->
      <VirtualBackgroundDialog
        v-model="showVirtualBackgroundDialog"
        @apply="handleVirtualBackgroundApply"
      />

      <!-- VR/360° 录制对话框 -->
      <VrRecordingDialog
        v-model="showVrDialog"
        @start="handleVrStart"
      />

      <!-- 多机位切换对话框 -->
      <MulticamDialog
        v-model="showMulticamDialog"
        @start="handleMulticamStart"
      />

      <!-- 视频转字幕对话框 -->
      <VideoToSubtitleDialog
        v-model="showVideoToSubtitleDialog"
        :video-sources="sourceStore.sources.filter(s => s.type === 'video' || s.type === 'rtsp' || s.type === 'onvif')"
        :video-to-subtitle-service="videoToSubtitleService"
        @start="handleVideoToSubtitleStart"
        @stop="handleVideoToSubtitleStop"
      />

      <!-- 多路音视频编解码对话框 -->
      <MediaCodecDialog v-model="showMediaCodecDialog" />

      <!-- 其他功能对话框 -->
      <PlaybackDialog
        v-model="showPlaybackDialog"
        :video-url="playbackVideoUrl"
        :video-path="playbackVideoPath"
      />
      <NetworkDetailDialog
        v-model="showNetworkDetailDialog"
        :network-detail="currentNetworkDetail"
      />
      <RenameSourceDialog
        v-model="showRenameSourceDialog"
        :source="renameSourceTarget"
        @rename="handleRenameSource"
      />

      <!-- 🆕 使用独立的字幕编辑对话框组件 -->
      <SubtitleEditDialog
        v-model="showSubtitleEditDialog"
        :subtitle="editingSubtitle"
        @save="saveEditedSubtitle"
      />

      <!-- 🆕 使用独立的字幕导入对话框组件 -->
      <!-- 🆕 使用独立的字幕导入对话框组件 -->
      <SubtitleImportDialog
        v-model="showSubtitleImportDialog"
        @import-subtitles="handleImportSubtitles"
      />

      <!-- 🆕 使用独立的全局通知容器组件（已替代 HandRaiseNotification） -->
      <GlobalNotifications
        :hand-raise-notifications="handRaiseNotifications"
        @accept-hand-raise="handleHandRaiseAccept"
        @reject-hand-raise="handleHandRaiseReject"
        @close-notification="handleCloseNotification"
      />

      <!-- 🆕 使用独立的弹窗窗口容器组件 -->
      <TeleportedWindows
        :show-video-meeting="showVideoMeetingWindow"
        :show-vision-analysis="showVisionAnalysis"
        :show-ai-tracking="showAiTracking"
        :show-analysis-window="showAnalysisWindow"
        :show-web-window="showWebWindow"
        @close-video-meeting="showVideoMeetingWindow = false"
        @close-vision-analysis="showVisionAnalysis = false"
        @close-ai-tracking="showAiTracking = false"
        @close-analysis-window="showAnalysisWindow = false"
        @close-web-window="showWebWindow = false"
      />

      <!-- 📥 Whisper 模型管理对话框 -->
      <el-dialog
        v-model="showModelManager"
        title="Whisper 模型管理"
        width="600px"
        :close-on-click-modal="false"
      >
        <WhisperModelManager />
      </el-dialog>

      <!-- 🆕 远程教师互动组件已集成到视频会议中 -->

      <!-- 📥 模型管理浮动按钮（已隐藏） -->
      <!-- <el-button
        @click="showModelManager = true"
        circle
        title="Whisper 模型管理"
        class="model-manager-float-btn"
      >
        <el-icon><Download /></el-icon>
      </el-button> -->
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted, nextTick, watch, onErrorCaptured } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessage } from 'element-plus'
import { Close, FullScreen, Loading, ScaleToOriginal } from '@element-plus/icons-vue'
import { useTrainingStore } from '@/stores/trainingStore'
import TitleBar from './TitleBar.vue'
import { audioMixer } from '@/utils/audioMixer'
// 🎯 RTSP 地址解析器（新增）
import { resolveRtsp } from '@/utils/rtsp-resolver'
// 🆕 重构新增组件
import VideoOperationToolbar from './teacher-window/toolbar/VideoOperationToolbar.vue'
import LayoutPanel from './teacher-window/panels/LayoutPanel.vue'
import SubtitleEditDialog from './teacher-window/dialogs/SubtitleEditDialog.vue'
import SubtitleImportDialog from './teacher-window/dialogs/SubtitleImportDialog.vue'
// 🆕 重构新增组件（第二阶段）
import GlobalNotifications from './teacher-window/common/GlobalNotifications.vue'
import TeleportedWindows from './teacher-window/common/TeleportedWindows.vue'
import VideoGrid from './teacher-window/video/VideoGrid.vue'
import AnnotationCanvas from './teacher-window/video/AnnotationCanvas.vue'
import SourcePreviewBar from './teacher-window/layout/SourcePreviewBar.vue'
import TimerOverlay from './teacher-window/overlays/TimerOverlay.vue'
import CountdownOverlay from './teacher-window/overlays/CountdownOverlay.vue'
import LogoOverlay from './teacher-window/overlays/LogoOverlay.vue'
import SpotlightOverlay from './teacher-window/overlays/SpotlightOverlay.vue'
import CastQrcodeOverlay from './teacher-window/overlays/CastQrcodeOverlay.vue'
import SidePanel from './teacher-window/SidePanel.vue'
import RecordingManagerDialog from './teacher-window/dialogs/RecordingManagerDialog.vue'
import ExamManagementPanel from './ExamManagementPanel.vue'
import SettingsDialog from './teacher-window/dialogs/SettingsDialog.vue'
import SubtitleManagerDialog from './teacher-window/dialogs/SubtitleManagerDialog.vue'
import AddSourceDialog from './teacher-window/dialogs/AddSourceDialog.vue'
// 🎯 预留功能组件（多机位、VR录制、色键抠像、视频转字幕）
import MulticamDialog from './teacher-window/dialogs/MulticamDialog.vue'
import VrRecordingDialog from './teacher-window/dialogs/VrRecordingDialog.vue'
import ChromakeyDialog from './teacher-window/dialogs/ChromakeyDialog.vue'
import VirtualBackgroundDialog from './teacher-window/dialogs/VirtualBackgroundDialog.vue'
import VideoToSubtitleDialog from './teacher-window/dialogs/VideoToSubtitleDialog.vue'
// 🆕 许可证验证组件
import LicenseGuard from './LicenseGuard.vue'
import ScreenShareDialog from './teacher-window/dialogs/ScreenShareDialog.vue'
import PlaybackDialog from './teacher-window/dialogs/PlaybackDialog.vue'
import NetworkDetailDialog from './teacher-window/dialogs/NetworkDetailDialog.vue'
import RenameSourceDialog from './teacher-window/dialogs/RenameSourceDialog.vue'
// 🆕 远程教师互动组件
// 远程互动已集成到视频会议模块中
import MediaCodecDialog from './teacher-window/dialogs/MediaCodecDialog.vue'
import VideoMeetingWindow from './VideoMeetingWindow.vue'
// 🆕 渲染引擎组件
import RenderEngineWrapper from './render/RenderEngineWrapper.vue'

// 📥 Whisper 模型管理组件
import WhisperModelManager from './WhisperModelManager.vue'
import { Download } from './icons'
// ============================================
// 核心 Composables - 必须导入才能正常工作
// ============================================
import { useRecording } from '@/composables/useRecording'
import { useVideoSync } from '@/composables/useVideoSync'
import { useNetworkMonitor } from '@/composables/useNetworkMonitor'
import { useAudioMonitor } from '@/composables/useAudioMonitor'
import { useSourceDrag } from '@/composables/useSourceDrag'
import { useSettings } from '@/composables/useSettings'

// 🆕 业务逻辑 Composables（新创建）
import { useLayoutStates } from '@/composables/useLayoutStates'
import { usePtzStore } from '@/composables/usePtzStore'
// 🎯 全局录制管理（画布录制 + 音频选择）
import { useGlobalRecording } from '@/composables/useGlobalRecording'
// 🎯 打点标记管理
import { useRecordingMarkers } from '@/composables/useRecordingMarkers'
// 🆕 离线语音识别服务（Whisper Web Worker）
import { OfflineStreamRecognitionService } from '@/services/offlineSpeechRecognition'

// ============================================
// Pinia Stores - 状态管理
// ============================================
import { useStudentStore, useTaskStore, useVisionStore, useSourceStore, useReceiverStore } from '@/stores'
import { useCanvasStore } from '@/stores/canvasStore'
import { useAnnotationStore } from '@/stores/annotationStore'
import { useSubtitleStore } from '@/stores/subtitleStore'
import { useAudioStore } from '@/stores/audioStore'
import { useLiveStreamingStore } from '@/stores/liveStreamingStore'
import { useMediaStore } from '@/stores/mediaStore'
import { useVideoSourceManager } from '@/utils/videoSource'
import apiService from '@/services/apiService'
import { proxyLocalVideo, proxyNetworkStream, stopStreamProxy, controlStreamAudio } from '@/utils/cpp-bridge.js'
import { minimizeWindow, maximizeWindow, closeApp, exitApplication, startBackendServer, stopBackendServer } from '@/utils/tauri-api.js'
import { setTrialExpiredHandler, TRIAL_MINUTES } from '@/composables/useTrial'
import { toPlayableUrl } from '@/utils/video-management-api'
import { listCaptureDevices, filterCaptureCards, filterDocumentScanners } from '@/services/captureDeviceService'
import MindMapEditor from './teacher-window/canvas/contents/MindMapEditor.vue'
import { speechRecognition } from '@/services/subtitleService'
import { videoToSubtitleService } from '@/services/videoToSubtitleService'

// ==================== 🎤 Whisper 语音识别处理 ====================

// 📝 导入说话人分离和模型管理工具
import { separateSpeakers } from '@/utils/speakerSeparator'
import { initModelManager } from '@/utils/whisperModelManager'

// 🎯 提前初始化 stores（用于 window.__sourceStore 和 window.__canvasStore）
const studentStore = useStudentStore()
const taskStore = useTaskStore()
const trainingStore = useTrainingStore()
const visionStore = useVisionStore()
const sourceStore = useSourceStore()
const canvasStore = useCanvasStore()
const annotationStore = useAnnotationStore()
const subtitleStore = useSubtitleStore()
const audioStore = useAudioStore()
const liveStreamingStore = useLiveStreamingStore()
const mediaStore = useMediaStore()
const videoSourceManager = useVideoSourceManager()
const receiverStore = useReceiverStore()

// ============================================
// 🆕 教师端连接 Node.js 服务器 WebSocket
// ============================================
let teacherWs = null
let teacherHeartbeatTimer = null

const connectToNodeServer = async () => {
  try {
    // WebSocket 地址从统一配置（config/network.ini）读取，失败时回退 127.0.0.1:8082
    let wsBase = 'ws://127.0.0.1:8082'
    try {
      const { getServiceUrl } = await import('../utils/networkConfig.js')
      const url = await getServiceUrl('websocket')
      if (url) wsBase = url
    } catch (e) {
      console.warn('[教师端] 读取WebSocket配置失败，使用默认地址:', e?.message)
    }
    const wsUrl = `${wsBase}/ws`
    teacherWs = new WebSocket(wsUrl)
    console.log('[教师端] 正在连接 Node.js 服务器:', wsUrl)

    teacherWs.onopen = () => {
      console.log('[教师端] ✅ 已连接 Node.js 服务器')

      // 发送注册消息（教师端身份）
      const registerMsg = {
        type: 'register',
        clientId: 'teacher_main',
        clientName: '教师端主控',
        clientType: 'teacher'
      }
      teacherWs.send(JSON.stringify(registerMsg))
      console.log('[教师端] 已发送注册消息:', registerMsg)

      // 启动心跳（每 30 秒）
      teacherHeartbeatTimer = setInterval(() => {
        if (teacherWs && teacherWs.readyState === WebSocket.OPEN) {
          teacherWs.send(JSON.stringify({ type: 'ping' }))
        }
      }, 30000)
    }

    teacherWs.onmessage = async (event) => {
      try {
        const data = JSON.parse(event.data)
        console.log('[教师端] 收到消息:', data.type)

        // 处理接收端注册通知
        if (data.type === 'register' && data.clientType !== 'teacher') {
          console.log('[教师端] 收到接收端注册:', data)
          const existingReceiver = receiverStore.genericReceivers.find(r => r.receiverId === data.receiverId || r.id === data.clientId)
          if (!existingReceiver) {
            // 获取本机局域网IP，确保接收端能正确连接（INI 配置 > invoke 动态获取 > 127.0.0.1 兜底）
            let teacherIP = '127.0.0.1'
            try {
              const { getPublicHost } = await import('../utils/networkConfig.js')
              const cfgIp = await getPublicHost('teacher')
              if (cfgIp && cfgIp !== '127.0.0.1' && !cfgIp.startsWith('0.')) {
                teacherIP = cfgIp
              } else {
                const localIp = await invoke('get_local_ip')
                if (localIp && localIp !== '127.0.0.1' && !localIp.startsWith('0.')) {
                  teacherIP = localIp
                }
              }
            } catch (e) {
              console.warn('[教师端] 获取本机IP失败，使用 127.0.0.1:', e)
            }
            const newId = receiverStore.addGenericReceiver({
              name: data.name || data.clientName || '未知接收端',
              receiverId: data.receiverId || data.clientId,
              teacherIP: teacherIP,
              capabilities: data.capabilities || { camera: true, remoteDesktop: true, audio: true, handRaise: true }
            })
            console.log('[教师端] 已添加接收端:', data.name || data.clientName, 'ID:', newId, 'IP:', teacherIP)
            setTimeout(() => { receiverStore.connectReceiver(newId) }, 500)
          } else {
            console.log('[教师端] 接收端已存在:', existingReceiver.name)
          }

          // 接收端接入只负责登记和建立连接，直播必须由教师通过界面手动启动。
          console.log('[教师端] 接收端已接入，等待教师手动开始直播')
        }

        // 处理接收端断开通知
        if (data.type === 'receiver_disconnected') {
          console.log('[教师端] 接收端断开:', data.receiverId)
        }

        // 处理直播流通知
        if (data.type === 'live_stream_started') {
          console.log('[教师端] 收到直播流开始通知:', data.streamInfo)
        }

        if (data.type === 'live_stream_stopped') {
          console.log('[教师端] 收到直播流停止通知')
        }
      } catch (e) {
        console.warn('[教师端] 消息解析失败:', e)
      }
    }

    teacherWs.onerror = (error) => {
      console.warn('[教师端] Node.js 服务器连接失败:', error.message)
    }

    teacherWs.onclose = () => {
      console.log('[教师端] Node.js 服务器连接断开')
      // 清理心跳定时器
      if (teacherHeartbeatTimer) {
        clearInterval(teacherHeartbeatTimer)
        teacherHeartbeatTimer = null
      }
      // 3 秒后尝试重连
      setTimeout(() => {
        if (!teacherWs || teacherWs.readyState === WebSocket.CLOSED) {
          connectToNodeServer()
        }
      }, 3000)
    }
  } catch (error) {
    console.warn('[教师端] Node.js 服务器连接异常:', error.message)
  }
}

const disconnectFromNodeServer = () => {
  // 清理心跳定时器
  if (teacherHeartbeatTimer) {
    clearInterval(teacherHeartbeatTimer)
    teacherHeartbeatTimer = null
  }

  if (teacherWs) {
    teacherWs.close()
    teacherWs = null
  }
}

// 🎯 PTZ 设备状态管理
const ptzStore = usePtzStore()

// ============================================
// 初始化核心 Composables
// ============================================
const {
  // 录制相关
  recordingConfig,
  audioChannels,
  recordings,
  recordingTemplates,
  sourceRecordingState,
  canvasRecordingStates,
  previewRecordingStates,
  currentRecordingSession,
  showPlaybackDialog,
  showRecordingDialog,
  playbackVideoRef,
  recordingFilter,

  // 多机位功能
  startMulticamRecording,
  stopMulticamRecording,
  activeCameraIndex,
  switchCamera,

  // VR/360°视频功能
  vrRecordingState,
  startVrRecording,
  stopVrRecording,

  // 音频管理
  toggleNoiseReduction,
  setChannelEnabled,
  setChannelMute,
  setChannelVolume,
  removeAudioChannel,

  // 模板管理
  loadTemplates: loadRecordingTemplates,
  saveTemplate,
  deleteTemplate: deleteRecordingTemplate,
  applyTemplate: applyRecordingTemplate,

  // 画布录制控制
  startAllCanvasRecording,
  pauseAllCanvasRecording,
  stopAllCanvasRecording,
  resumeAllCanvasRecording,

  // 录制文件管理
  loadRecordings: loadRecordingsFromComposable,
  deleteRecording: deleteRecordingFromComposable,
  exportRecording: exportRecordingFromComposable,

  // RTMP 推流
  rtmpStreamingState,
  startRtmpStream,
  stopRtmpStream
} = useRecording()

const {
  // 视频同步相关
  currentLayout,
  pipVisible,
  pipPosition,
  changeLayout,
  togglePip,
  addVideoSource,
  removeVideoSource,
  setVideoPreviewRef,
  setCanvasSource,
  videoPreviews,
  canvasSourceMap,
  videoPreviewRefs,
  // 🎯 视频同步调用函数
  registerMasterVideo,
  registerSlaveVideo,
  unregisterSlaveVideo,
  clearMasterVideo,
  seekAll,
  checkAudioSync,
  getSyncStatus,
  addSource: addSourceToVideoSync  // 获取useVideoSync的addSource函数
} = useVideoSync()

// 🎯 初始化场景布局状态管理 - 支持多场景独立存储
const {
  scenes,
  currentSceneId,
  layoutStates,
  assignSource,
  saveToStorage,
  addScene,
  removeScene,
  renameScene,
  duplicateScene,
  switchScene,
  getCurrentTemplateId
} = useLayoutStates()

// 🎯 确保 window.__layoutStates 已初始化
if (typeof window !== 'undefined' && !window.__layoutStates) {
  window.__layoutStates = layoutStates
  console.log('[TeacherWindow] 初始化 window.__layoutStates')
}

// 🎯 确保 window.__sourceStore 已初始化（用于获取信号源类型）
if (typeof window !== 'undefined' && !window.__sourceStore) {
  window.__sourceStore = sourceStore
  console.log('[TeacherWindow] 初始化 window.__sourceStore')
}

// 🎯 捕获子组件渲染错误，防止整个窗口崩溃
onErrorCaptured((err, instance, info) => {
  console.error('[TeacherWindow] 子组件渲染错误:', err)
  console.error('[TeacherWindow] 错误信息:', info)
  console.error('[TeacherWindow] 错误组件:', instance?.$options?.name || '未知组件')
  // 阻止错误向上传播，防止 WebView 崩溃
  return false
})

const {
  // 网络监控相关
  networkQuality,
  startNetworkMonitoring: startNetworkMonitor,
  stopNetworkMonitoring: stopNetworkMonitor
} = useNetworkMonitor()

const {
  // 音频监控相关
  audioLevels,
  startAudioMonitor,
  stopAudioMonitor,
  toggleMicrophone: toggleAudioMicrophone
} = useAudioMonitor()

const {
  // 设置相关
  settings,
  showSettingsDialog,
  loadSettings,
  saveSettings,
  resetSettings
} = useSettings()

// 🎯 全局录制管理（画布全局录制 + 音频选择）
const globalRecording = useGlobalRecording()

// 🎯 打点标记管理
const recordingMarkers = useRecordingMarkers()

// ============================================
// 初始化 Pinia Stores
// ============================================
// Stores 已在上方提前初始化

// ============================================
// 🆕 许可证验证相关状态
// ============================================
const licenseVerified = ref(false) // 许可证是否已验证通过

// 🎯 信号源拖拽管理（支持从预览区拖拽到画布网格）
// 🎯 修复：重命名解构以避免与 useVideoSync 冲突
const {
  dragOverIndex,
  draggedSourceType,
  isDraggingSource,
  currentSelectedSource,
  canvasSourceMap: dragCanvasSourceMap,  // 重命名以避免冲突
  videoPreviews: dragVideoPreviews,  // 🎯 修复：重命名解构以避免与 useVideoSync 冲突
  handleMouseDown,
  handleMouseMove,
  handleMouseUp,
  handleDrop,
  onTouchStart,
  cloneSourceForCanvas,
  setCurrentSelectedSource,
  setVideoPreviews
} = useSourceDrag({
  // 🎯 关键修复：传递 canvasSourceMap，确保拖拽更新的是正确的映射
  canvasSourceMap,
  videoPreviews,  // 🎯 传递 videoPreviews 用于性能优化（暂停/恢复视频渲染）
  saveLayoutMap: saveToStorage,
  assignSource,
  currentLayout,
  allSources: sourceStore.sources,  // 传递所有源给useSourceDrag
  addSourceToGlobalList: (source) => {
    // 将克隆的源添加到源存储中
    const addedSource = sourceStore.addSource(source, { forceAdd: true });
    if (addedSource?.id === source.id) {
      console.log(`[TeacherWindow] 已将克隆源添加到全局列表: ${source.name} (${source.id})`);
    }

    // 同时将克隆的源添加到useVideoSync的源列表中
    if (typeof addSourceToVideoSync === 'function') {
      addSourceToVideoSync(source);
      console.log(`[TeacherWindow] 已将克隆源添加到VideoSync列表: ${source.name} (${source.id})`);
    }
  },
  removeFromPreview: (source) => {
    console.log('[TeacherWindow] 从预览区域移除源:', source.name);

    // 从 videoPreviews 中移除
    const sourceIndex = videoPreviews.value.findIndex(s => s.id === source.id);
    if (sourceIndex !== -1) {
      if (typeof removeVideoSource === 'function') {
        removeVideoSource(source.id);
        console.log('[TeacherWindow] 已从 videoPreviews 移除:', source.name);
      } else {
        videoPreviews.value.splice(sourceIndex, 1);
      }
    }

    // 更新 addedToPreview 状态
    sourceStore.updateSource(source.id, { addedToPreview: false });
    console.log('[TeacherWindow] 已更新 addedToPreview 为 false:', source.name);
  }
})


// ============================================
// 拖拽事件处理函数（供 VideoSection 调用）
// ============================================
const onDragOver = (event, index) => {
  if (typeof handleMouseDown === 'function') {
    // 使用 handleMouseDown 内部的拖拽逻辑
  }
  dragOverIndex.value = index
}

const onDragLeave = (event) => {
  dragOverIndex.value = null
}

const onDrop = (event, index) => {
  if (typeof handleDrop === 'function') {
    const source = {
      id: event?.dataTransfer?.getData('sourceId') || `drop_${Date.now()}`,
      type: event?.dataTransfer?.getData('sourceType') || 'localVideo',
      name: event?.dataTransfer?.getData('sourceName') || 'Dropped Source'
    }
    handleDrop(event, index)
  }
}

// ============================================
// VideoGrid 画中画/录制/预览ref 事件处理
// ============================================
const handlePipDrop = (event) => {
  try {
    const sourceId = event.dataTransfer?.getData('sourceId')
    const jsonData = event.dataTransfer?.getData('application/json')
    let source = null
    if (jsonData) {
      source = JSON.parse(jsonData)
    } else if (sourceId) {
      source = sourceStore.sources.find(s => s.id === sourceId)
    }
    if (source) {
      setCanvasSource(1, source.id)
      togglePip(true)
      ElMessage.success(`已将 "${source.name}" 设置为画中画`)
    }
  } catch (error) {
    console.error('[TeacherWindow] 画中画拖放失败:', error)
  }
}

const handlePipDragOver = (event) => {
  // 画中画区域拖拽悬停视觉反馈可在此处理
}

const handlePipDragLeave = (event) => {
  // 画中画区域拖拽离开处理
}

const handleSetVideoPreviewRef = ({ el, index }) => {
  if (el && typeof setVideoPreviewRef === 'function') {
    const sourceId = canvasSourceMap.value[index]
    if (sourceId) {
      setVideoPreviewRef(sourceId, el)
    }
  }
}

const handleSetPipRef = (el) => {
  if (el) {
    videoPreviewRefs.value['pip'] = el
  }
}

// 🎯 处理 VideoSection 发出的放置事件
const handleDropSource = ({ source, slotIndex, position }) => {
  console.log('[TeacherWindow] 从VideoSection接收放置事件:', { source, slotIndex, position })

  if (!source || !slotIndex) {
    console.error('[TeacherWindow] 无效的放置数据')
    return
  }

  // 🎯 直接使用克隆和分配逻辑
  const clonedSource = cloneSourceForCanvas(source, slotIndex, true)
  if (!clonedSource) {
    console.error('[TeacherWindow] 克隆源失败')
    ElMessage.error('添加信号源失败')
    return
  }

  // 🎯 关键修复：canvasSourceMap 只存储 ID 字符串，不存储整个对象
  canvasSourceMap.value[slotIndex] = clonedSource.id

  const layout = typeof currentLayout === 'object' && 'value' in currentLayout ? currentLayout.value : currentLayout
  if (typeof assignSource === 'function') {
    assignSource(slotIndex, clonedSource.id)
  }

  if (typeof saveToStorage === 'function') {
    saveToStorage()
  }

  ElMessage.success(`已将 "${source.name}" 添加到画布 ${slotIndex}`)
}

// 🎯 处理右键菜单清空格子
const handleClearCell = (index) => {
  console.log('[TeacherWindow] 清空格子:', index)
  const sourceId = canvasSourceMap.value[index]
  if (sourceId) {
    delete canvasSourceMap.value[index]
    console.log('[TeacherWindow] 已从 canvasSourceMap 移除:', index, '->', sourceId)
  }
}

// 🎯 处理右键菜单显示属性
const handleShowSourceProperties = async (source) => {
  console.log('[TeacherWindow] 显示信号源属性:', source?.id)
  if (!source) return
  const { ElMessageBox } = await import('element-plus')
  const fields = []
  for (const [key, value] of Object.entries(source)) {
    if (typeof value === 'function') continue
    let display
    if (value == null) display = '无'
    else if (typeof value === 'object') display = JSON.stringify(value).slice(0, 200)
    else display = String(value)
    fields.push(`${key}：${display}`)
  }
  const info = fields.length > 0 ? fields.join('\n') : '无属性'
  ElMessageBox.alert(info, `信号源属性 - ${source.name || source.id || ''}`, {
    confirmButtonText: '关闭',
    customClass: 'source-properties-dialog'
  }).catch(() => {})
}

// 🎯 处理 VideoGrid 的 HTML5 拖拽放置事件
const handleVideoGridDrop = (event, index) => {
  console.log('[TeacherWindow] 从VideoGrid接收HTML5拖拽放置事件:', { index })

  try {
    // 获取拖拽的数据
    const sourceId = event.dataTransfer?.getData('sourceId')
    const sourceType = event.dataTransfer?.getData('sourceType')
    const sourceName = event.dataTransfer?.getData('sourceName')
    const jsonData = event.dataTransfer?.getData('application/json')

    console.log('[TeacherWindow] VideoGrid拖拽数据:', { sourceId, sourceType, sourceName })

    let source = null

    // 优先从 JSON 数据解析
    if (jsonData) {
      try {
        source = JSON.parse(jsonData)
        console.log('[TeacherWindow] 从 JSON 解析信号源:', source.name)
      } catch (e) {
        console.error('[TeacherWindow] JSON 解析失败:', e)
      }
    }

    // 如果没有 JSON 数据，构造基本对象
    if (!source && sourceId) {
      source = {
        id: sourceId,
        type: sourceType,
        name: sourceName
      }
      console.log('[TeacherWindow] 构造基本信号源对象')
    }

    if (!source) {
      console.warn('[TeacherWindow] 未找到有效的信号源数据')
      return
    }

    // 🎯 使用与 handleDropSource 相同的逻辑
    const clonedSource = cloneSourceForCanvas(source, index, true)
    if (!clonedSource) {
      console.error('[TeacherWindow] 克隆源失败')
      ElMessage.error('添加信号源失败')
      return
    }

    // 🎯 关键修复：canvasSourceMap 只存储 ID 字符串，不存储整个对象
    canvasSourceMap.value[index] = clonedSource.id

    const layout = typeof currentLayout === 'object' && 'value' in currentLayout ? currentLayout.value : currentLayout
    if (typeof assignSource === 'function') {
      assignSource(index, clonedSource.id)
    }

    if (typeof saveToStorage === 'function') {
      saveToStorage()
    }

    ElMessage.success(`已将 "${source.name}" 添加到画布 ${index}`)
  } catch (error) {
    console.error('[TeacherWindow] 处理VideoGrid拖拽放置失败:', error)
    ElMessage.error('拖拽失败: ' + error.message)
  }
}

// ============================================
// 设置对话框相关状态
// ============================================
const settingsActiveTab = ref('recording')
const customVideoBitrate = ref(0)
const customLiveBitrate = ref(0)

// ============================================
// 信号源管理相关状态
// ============================================
// 🎯 修复：allSources 应该从 sourceStore 同步获取
const allSources = computed(() => {
  return sourceStore.sources.map(source => ({
    ...source,
    // 确保 addedToPreview 属性存在
    addedToPreview: source.addedToPreview || false
  }))
})

// 将画布源映射转换为渲染引擎所需的格式
const mappedRenderSources = computed(() => {
  if (!useRenderEngine.value) {return []}

  const sources = []

  // 根据canvasSourceMap映射，将当前布局的源转换为渲染引擎格式
  const validIndices = getVisibleCanvasIndices(currentLayout.value)

  validIndices.forEach(index => {
    const sourceId = canvasSourceMap.value[index]
    if (sourceId) {
      const source = allSources.value.find(s => s.id === sourceId)
      if (source) {
        // 转换为渲染引擎需要的格式
        const renderSource = {
          id: source.id,
          name: source.name,
          type: mapSourceType(source.type), // 映射到渲染引擎支持的类型
          url: source.url || source.streamUrl || source.rtspUrl,
          deviceId: source.deviceId || source.properties?.deviceId,
          stream: source.stream || source.properties?.stream,
          properties: {
            ...source.properties,
            rtspUrl: source.rtspUrl,
            streamUrl: source.streamUrl,
            username: source.username,
            password: source.password,
            protocol: source.protocol
          }
        }

        console.log(`[TeacherWindow] 转换渲染源: ${source.name} -> type: ${renderSource.type}, url: ${renderSource.url}`)
        sources.push(renderSource)
      }
    }
  })

  return sources
})

// 将画布源映射转换为VideoGrid所需的格式
const mappedCanvasSources = computed(() => {
  // 保持原有的映射逻辑，用于兼容目的（当useRenderEngine为false时）
  return allSources.value.filter(source => {
    // 检查这个源是否在当前布局的canvasSourceMap中
    return Object.values(canvasSourceMap.value).some(id => id === source.id)
  })
})

const currentPage = ref(1)
const pageSize = ref(6) // 每页显示 6 个信号源
const previewVideoRefs = ref([]) // 源预览窗口视频引用

// ============================================
// 🆕 渲染引擎相关状态
// ============================================
const renderEngineRef = ref(null) // 渲染引擎组件引用
const selectedCameraId = ref('') // 当前选中的摄像头ID
const activeSources = ref([]) // 活跃的视频源列表
const renderLayoutType = ref('single') // 当前渲染布局类型
const isDrawingMode = ref(false) // 是否处于绘制模式
const useRenderEngine = ref(false) // 是否启用渲染引擎覆盖模式，默认为false（使用传统VideoSection）

// 将源类型映射到渲染引擎支持的类型
const mapSourceType = (sourceType) => {
  const typeMap = {
    'localVideo': 'video',
    'localDevice': 'camera',
    'networkCamera': 'netcam',
    'networkStream': 'netcam',
    'remoteDesktop': 'desktop',
    'screenShare': 'screen',
    'localCamera': 'camera',
    'camera': 'camera', // 兼容旧类型
    'video': 'video',   // 兼容旧类型
    'ppt': 'web',
    'pptx': 'web',
    'word': 'web',
    'doc': 'web',
    'docx': 'web',
    'pdf': 'web',
    'image': 'image',
    'captureCard': 'camera' // 采集卡映射为摄像头类型
  }

  const mappedType = typeMap[sourceType] || 'video'
  console.log(`[TeacherWindow] 映射源类型: ${sourceType} -> ${mappedType}`)
  return mappedType
}

// 将布局编号转换为渲染引擎支持的布局类型
const convertLayoutType = (layoutNum) => {
  const layoutMap = {
    1: 'single',
    2: 'grid-1x2',
    3: 'grid-1x2',
    4: 'grid-2x2',
    5: 'grid-2x2',
    7: 'grid-3x3',
    10: 'grid-3x3',
    11: 'grid-3x3',
    12: 'grid-3x3',
    13: 'grid-3x3',
    18: 'single',
  }

  return layoutMap[layoutNum] || 'single'
}

// ============================================
// 音频监控相关状态
// ============================================
const enableAudioMonitor = ref(false) // 监听
const enableTerminalMute = ref(false) // 终端静音
const enableAudioNoiseReduction = ref(false) // 音频降噪

// ============================================
// 学生、任务等管理状态
// ============================================
const activeTab = ref('students')
const students = ref([])
const tasks = ref([])
const trainings = ref([])
const analysisResults = ref([])

// ============================================
// 直播相关状态
// ============================================
const isLive = ref(false)
const liveStreamUrl = ref('')

// ============================================
// 举手相关状态
// ============================================
const handRaiseNotifications = ref([])
const handRaiseSound = ref(null)

// ============================================
// 服务器状态相关
// ============================================
// 服务器状态已移至服务端管理

// ============================================
// Web 功能导航
// ============================================
// Web 功能基础地址：默认 127.0.0.1:8080，openWebFeature 时从统一配置更新
let WEB_FEATURES_BASE_URL = 'http://127.0.0.1:8080/web'

// 打开外部链接的辅助函数
const openExternal = async (url) => {
  try {
    const { open } = await import('@tauri-apps/plugin-shell')
    await open(url)
  } catch (e) {
    console.error('使用 Tauri shell 打开链接失败:', e)
    window.open(url, '_blank')
  }
}

const openWebFeature = async (feature) => {
  // 每次打开前从统一配置刷新基础地址（带缓存，开销小）
  try {
    const { getServiceUrl } = await import('../utils/networkConfig.js')
    const url = await getServiceUrl('server')
    if (url) { WEB_FEATURES_BASE_URL = `${url}/web` }
  } catch (e) {
    console.warn('[教师端] 读取Web功能地址配置失败，使用默认值:', e?.message)
  }
  const featureUrls = {
    student: `${WEB_FEATURES_BASE_URL}/student-training.html`,
    teacher: `${WEB_FEATURES_BASE_URL}/teacher-management.html`,
    vision: `${WEB_FEATURES_BASE_URL}/vision-analysis.html`,
    api: `${WEB_FEATURES_BASE_URL}/api-test.html`,
    home: `${WEB_FEATURES_BASE_URL}/index.html`,
    status: `${WEB_FEATURES_BASE_URL}/service-status.html`,
    subtitle: `${WEB_FEATURES_BASE_URL}/subtitle-generator.html`
  }

  const url = featureUrls[feature]
  if (url) {
    await openExternal(url)
  } else {
    ElMessage.warning(`功能 "${feature}" 暂未实现`)
  }
}


// ============================================
// 布局变化监听
// ============================================
let isHandlingLayoutChange = false

// 监听布局变化，保存和恢复每个布局的独立状态
watch(currentLayout, (newLayout, oldLayout) => {
  // 如果是 handleLayoutChange 触发的，跳过处理
  if (isHandlingLayoutChange) {
    console.log(`[布局切换] watch 跳过（handleLayoutChange 已处理）`)
    isHandlingLayoutChange = false
    return
  }

  console.log(`[布局切换] watch 触发 - oldLayout: ${oldLayout}, newLayout: ${newLayout}`)

  // 保存旧布局的状态（oldLayout 为 undefined 表示初始化，不需要保存）
  if (oldLayout !== undefined && oldLayout !== newLayout) {
    console.log(`[布局切换] 从 ${oldLayout} 分屏切换到 ${newLayout} 分屏`)

    // 🎯 保存旧布局的状态（只保存批注，不操作 canvasSourceMap）
    saveCurrentLayoutState(oldLayout)

    // 🎯 切换时强制 maximizedIndex = null
    maximizedIndex.value = null
    isMaximized.value = false

    // 🎯 切换时重置视频预览区域状态（让 VideoPreview 组件重新挂载）
    // 注意：不操作 canvasSourceMap，让 useVideoSync.js 统一处理
    videoPreviews.value = []
  } else if (oldLayout === undefined) {
    console.log(`[布局切换] 初始化布局 ${newLayout}`)
  }
})

// ============================================
// 本地状态定义 (非 Composable 管理的)
// ============================================

// 🎯 注意：handRaiseNotification 已废弃，使用 handRaiseNotifications 数组替代
// const handRaiseNotification = ref({
//   show: false,
//   studentName: ''
// })

// 高级录制功能对话框
const showMulticamDialog = ref(false)
const showVrDialog = ref(false)
const showChromakeyDialog = ref(false)
const showVirtualBackgroundDialog = ref(false)

// 视频会议窗口
const showVideoMeetingWindow = ref(false)

// 🆕 智能视觉分析窗口（YOLO检测+考试评判）
const showVisionAnalysis = ref(false)

// 🆕 AI 跟踪控制窗口
const showAiTracking = ref(false)

// Analysis 全屏窗口
const showAnalysisWindow = ref(false)

// Web 全屏窗口
const showWebWindow = ref(false)

// 布局选项
// 🎯 2026-04-20 更新：统一使用新布局索引
const basicLayouts = [
  { label: '1 分屏', value: 1 },
  { label: '2 分屏', value: 2 },
  { label: '3 分屏', value: 3 },
  { label: '4 分屏', value: 4 },
  { label: '6 分屏', value: 5 },   // 新索引: 5
  { label: '9 分屏', value: 7 },   // 新索引: 7
  { label: '16 分屏', value: 10 },  // 新索引: 10
  { label: '25 分屏', value: 11 }, // 新索引: 11
  { label: '36 分屏', value: 12 }, // 新索引: 12
  { label: '49 分屏', value: 13 }  // 新索引: 13
]

// 基础功能对话框
// showRecordingDialog 已从 useRecording 导入
// showSettingsDialog 已从 useSettings 导入
// showPlaybackDialog 已从 useRecording 导入
const showSubtitleDialog = ref(false)
const showExamManagementDialog = ref(false)
const isExamManagementMaximized = ref(false)
const showAddSourceDialog = ref(false)
const showRenameSourceDialog = ref(false)
const renameSourceTarget = ref(null)
const showSubtitleEditDialog = ref(false)
const showSubtitleImportDialog = ref(false)
const importedSubtitles = ref([])
const showVideoToSubtitleDialog = ref(false)
const showScreenShareDialog = ref(false)

const handleOpenExamManagement = () => {
  isExamManagementMaximized.value = false
  showExamManagementDialog.value = true
}

// 多路音视频编解码对话框
const showMediaCodecDialog = ref(false)

// 📥 Whisper 模型管理对话框
const showModelManager = ref(false)

// 🆕 远程教师互动相关
const remoteTeacherRef = ref(null)
const showRemoteInteraction = ref(false)
const isRemoteTeacherConnected = computed(() => remoteTeacherRef.value?.isConnected || false)

// 处理远程教师连接成功
const handleRemoteTeacherConnected = (data) => {
  console.log('[TeacherWindow] 远程教师已连接:', data)
  ElMessage.success('远程教师连接成功')
}

// 处理远程教师断开连接
const handleRemoteTeacherDisconnected = () => {
  console.log('[TeacherWindow] 远程教师已断开连接')
  ElMessage.info('远程教师已断开连接')
}

// 处理远程教师视频流
const handleRemoteTeacherStream = (data) => {
  console.log('[TeacherWindow] 收到远程教师视频流:', data)
  ElMessage.success('远程教师视频流已接入')
}

// 其他功能对话框
const scannerDevicesList = ref([])
const captureDevicesList = ref([]) // 采集设备列表
const localDevices = ref([]) // 本地摄像头设备列表
const playbackVideoUrl = ref('') // 回放视频URL（asset 协议，供 <video> 使用）
const playbackVideoPath = ref('') // 回放视频绝对路径（供打点标记旁车文件查找使用）
const showNetworkDetailDialog = ref(false) // 网络详情对话框

// 字幕编辑相关
const exportedSubtitles = ref([])
const editingSubtitle = ref(null)

// 绿幕配置
const chromakeyConfig = reactive({
  enabled: false,
  color: '0x00FF00',
  similarity: 0.4,
  blend: 0.1,
  background_image: ''
})

// 双击放大相关状态
const isMaximized = ref(false)
const maximizedIndex = ref(null) // 使用 null 表示没有最大化

// 渲染引擎就绪状态
const isRenderReady = ref(false)

// 自由布局自定义格子数量
const customGridCount = ref(4) // 默认4个格子
const MAX_CUSTOM_GRID_COUNT = 49

const handleCustomCountChange = (value) => {
  console.log('[TeacherWindow] 自定义格子数量变更:', value)
  ElMessage.success(`自定义格子数量已设置为 ${value}`)
}

// 字幕状态
const globalSubtitle = ref('')
const subtitleVisible = ref(true)
const currentSubtitleText = ref('')

// 字幕管理相关状态
const generatedSubtitles = ref([]) // 所有生成的字幕数据
const activeSubtitleTab = ref('list')
const exportFormat = ref('srt')
const exporting = ref(false)
const exportPreview = ref('')
const subtitleLanguage = ref('zh')
const subtitleModel = ref('tiny')
const selectedVideoIndex = ref(-1)
const previewVideos = ref([])
const isVideoSubtitleRunning = ref(false)
const videoSubtitleText = ref('')
const videoSubtitleLoading = ref(false)
let videoSubtitleService = null

// 网络质量详情
const currentNetworkDetail = ref(null)

// 拖拽状态
// SidePanel 引用
const sidePanelRef = ref(null)

// 多机位会话ID
const multicamSessionId = ref('default')

// ASR 运行状态
const isASRRunning = ref(false)

// 全局批注相关（通过 annotationStore 统一管理）
const isAnnotationEnabled = computed(() => annotationStore.enabled)

// 工具栏录制状态
const isRecording = ref(false)          // 画布全局录制状态
const isRecordingPaused = ref(false)    // 画布全局录制暂停状态
const isPreviewRecording = ref(false)   // 预览区域录制状态
const sourcePreviewBarRef = ref(null)   // SourcePreviewBar 组件引用
const previewRecordTime = computed(() => sourcePreviewBarRef.value?.previewRecordTime || '00:00:00')
const canvasRecordTime = computed(() => globalRecording.recordingTime.value || '00:00:00')

// ============================================
// 暴露全局方法供子组件调用
// ============================================

// ============================================
// 🆕 许可证验证方法
// ============================================
// opts.auto=true 表示永久码在启动检测阶段自动进入（LicenseGuard 未渲染激活页），
// 此时不再弹"验证成功"提示，避免每次启动都出现一条消息
const onLicenseVerified = async (opts) => {
  // 必须先最大化窗口、成功后再切换到主界面：
  // 若先翻 licenseVerified，主界面会先按 600×640 渲染出来，
  // 等 maximize() 完成后窗口才跳大，看起来不是"立即全屏"。
  if (window.__TAURI__) {
    try {
      await getCurrentWindow().maximize()
    } catch (error) {
      console.error('[TeacherWindow] 最大化应用窗口失败:', error)
      ElMessage.error('窗口最大化失败，请手动调整窗口大小')
    }
  }
  licenseVerified.value = true
  if (!opts?.auto) {
    ElMessage.success('许可证验证成功，欢迎使用教师端！')
  }
  console.log('[TeacherWindow] 许可证验证通过，进入教师界面', opts?.auto ? '(永久码自动进入)' : '')
}

const onLicenseFailed = (error) => {
  console.error('[TeacherWindow] 许可证验证失败:', error)
  ElMessage.error('许可证验证失败，请检查许可证服务器状态')
}

// 🎯 30 分钟试用到期：弹出提示框 → 直接结束试用（退出应用）
// 说明：开始试用后 LicenseGuard 组件会被卸载（v-if="!licenseVerified"），
// 它内部的 watch(expired) 不会再触发，所以试用到期必须在常驻的 TeacherWindow 里处理；
// useTrial 的模块级回调（setTrialExpiredHandler）会在到期瞬间通知这里。
const TRIAL_EXIT_DELAY = 10 // 提示框展示秒数，超时未操作则自动退出
let trialExitTimer = null
let trialExpiryHandled = false

const handleTrialExpired = async () => {
  // 幂等：LicenseGuard 事件与模块级回调可能同时到达，只处理一次
  if (trialExpiryHandled) {return}
  trialExpiryHandled = true

  console.warn(`[TeacherWindow] ${TRIAL_MINUTES} 分钟试用已到期，准备退出应用`)

  try {
    const { ElMessageBox } = await import('element-plus')

    // 兜底：用户不做任何操作也要"直接退出"
    trialExitTimer = setTimeout(() => {
      trialExitTimer = null
      ElMessageBox.close()
    }, TRIAL_EXIT_DELAY * 1000)

    // 模态提示框：遮挡主界面，到期后无法继续操作
    await ElMessageBox.alert(
      `您的 ${TRIAL_MINUTES} 分钟试用时间已到，请激活许可证后再使用。\n应用将在 ${TRIAL_EXIT_DELAY} 秒后自动退出。`,
      '试用时间到',
      {
        type: 'warning',
        confirmButtonText: '立即退出',
        showClose: false,
        closeOnClickModal: false,
        closeOnPressEscape: false
      }
    )
  } catch (error) {
    // 自动超时关闭或用户点击按钮都会走到这里，属于正常流程
    console.log('[TeacherWindow] 试用到期提示框已关闭')
  }

  if (trialExitTimer) {
    clearTimeout(trialExitTimer)
    trialExitTimer = null
  }
  await exitApplication()
}

const onTrialExpired = () => {
  console.log('[TeacherWindow] 收到试用到期事件')
  handleTrialExpired()
}

// 注册模块级到期回调（LicenseGuard 卸载后依然能收到通知）
setTrialExpiredHandler(handleTrialExpired)

// ============================================
// 窗口控制函数
// ============================================
const minimize = async () => {
  try {
    await minimizeWindow()
    console.log('[TeacherWindow] 窗口已最小化')
  } catch (error) {
    console.error('[TeacherWindow] 最小化窗口失败:', error)
    ElMessage.error('最小化窗口失败')
  }
}

const maximize = async () => {
  try {
    await maximizeWindow()
    console.log('[TeacherWindow] 窗口最大化状态已切换')
  } catch (error) {
    console.error('[TeacherWindow] 最大化窗口失败:', error)
    ElMessage.error('最大化窗口失败')
  }
}

const close = async () => {
  try {
    await closeApp()
    console.log('[TeacherWindow] 窗口已关闭')
  } catch (error) {
    console.error('[TeacherWindow] 关闭窗口失败:', error)
    ElMessage.error('关闭窗口失败')
  }
}

// ============================================
// VideoHeader 按钮功能实现
// ============================================

// 刷新所有摄像头
const refreshAllCameras = async () => {
  try {
    ElMessage.info('正在刷新所有摄像头...')
    if (videoSourceManager && videoSourceManager.refreshDevices) {
      await videoSourceManager.refreshDevices()
    }
    ElMessage.success('摄像头刷新成功')
  } catch (error) {
    console.error('刷新摄像头失败', error)
    ElMessage.error('刷新摄像头失败')
  }
}

const enableAnnotationForAll = () => {
  const newState = !annotationStore.enabled
  annotationStore.setEnabled(newState)
  if (newState) {
    ElMessage.success('已启用全局批注')
  } else {
    ElMessage.info('已关闭全局批注')
  }
}

const disableAnnotation = () => {
  annotationStore.setEnabled(false)
  ElMessage.info('已关闭全局批注')
}

// 启动 ASR (语音识别转字幕)
const startASRForAll = async () => {
  try {
    if (isASRRunning.value) {
      if (speechRecognition && speechRecognition.stop) {
        speechRecognition.stop()
      }
      isASRRunning.value = false
      ElMessage.info('已停止语音识别')
    } else {
      // 设置识别结果回调，将结果更新到字幕显示
      if (speechRecognition) {
        speechRecognition.onResult = (result) => {
          const text = result.final || result.interim || ''
          if (text) {
            currentSubtitleText.value = text
            globalSubtitle.value = text
            subtitleVisible.value = true
            // 如果有最终结果，添加到字幕列表
            if (result.isFinal && result.final) {
              subtitleStore.addSubtitle({
                text: result.final,
                startTime: new Date().toISOString(),
                source: 'asr'
              })
            }
          }
        }
        speechRecognition.onError = (error) => {
          console.error('[ASR] 语音识别错误:', error)
          ElMessage.warning('语音识别错误: ' + (error.message || '未知错误'))
        }
        await speechRecognition.start()
      }
      isASRRunning.value = true
      ElMessage.success('已启动语音识别')
    }
  } catch (error) {
    console.error('启动/停止 ASR 失败:', error)
    ElMessage.error('操作失败')
  }
}

// 打开视频转字幕对话框
const openVideoToSubtitleDialog = () => {
  showVideoToSubtitleDialog.value = true
  console.log('[TeacherWindow] 打开视频转字幕对话框')
}

// ============================================
// 录制功能 - 右侧面板控制全局画布录制
// ============================================

// 🎯 录制区域 = 视频展示区域（.video-area）
// 只认 .video-area：它是视频展示区域的唯一容器（内部才是 render-overlay / VideoGrid）。
// 不再回退到 .video-grid / .render-overlay / .main-content，避免找不到展示区域时
// 静默把「信号源预览栏 + 整个左侧内容区」录进去。
const VIDEO_DISPLAY_AREA_SELECTOR = '.video-area'

const resolveVideoDisplayArea = () => {
  const el = document.querySelector(VIDEO_DISPLAY_AREA_SELECTOR)
  if (el) {
    const rect = el.getBoundingClientRect()
    console.log(
      `[录制-展示区域] 录制区域元素 ${VIDEO_DISPLAY_AREA_SELECTOR} rect=(${Math.round(rect.left)},${Math.round(rect.top)} ${Math.round(rect.width)}x${Math.round(rect.height)})`
    )
  } else {
    console.warn(`[录制-展示区域] 未找到视频展示区域元素 ${VIDEO_DISPLAY_AREA_SELECTOR}`)
  }
  return el
}

// 一键录制（工具栏/语音命令 — 只启动画布录制）
const handleStartAllCanvasRecording = async () => {
  try {
    console.log('[录制] 工具栏触发画布录制')
    const canvasElement = resolveVideoDisplayArea()
    // 组装水印配置
    const watermarkConfig = recordingConfig.enableWatermark ? {
      text: recordingConfig.watermarkText,
      position: recordingConfig.watermarkPosition,
      fontSize: recordingConfig.watermarkFontSize,
      color: recordingConfig.watermarkColor
    } : null
    const started = await globalRecording.startRecording(canvasElement, { watermark: watermarkConfig })
    if (!started) {return}
    isRecording.value = true
    isRecordingPaused.value = false

    // 启动打点标记会话（Tauri 原生）
    const sessionId = globalRecording.canvasSession.value?.sessionId || `canvas_${Date.now()}`
    const outputPath = globalRecording.canvasSession.value?.outputPath || ''
    console.log('[打点标记] 准备启动录制会话:', { sessionId, outputPath })
    try {
      await recordingMarkers.startRecordingSession(sessionId, outputPath)
      console.log('[打点标记] 录制会话已启动')
    } catch (error) {
      console.error('[打点标记] 启动录制会话失败，但不影响录制:', error)
      // 标记会话启动失败不影响录制，只是不能添加标记
    }

    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(true, false)
    }
  } catch (error) {
    console.error('[录制] 一键录制失败', error)
    isRecording.value = false
    isRecordingPaused.value = false
    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(false, false)
    }
    ElMessage.error('一键录制失败')
  }
}

// 暂停画布录制（工具栏按钮 - 仅控制画布）
const handlePauseAllCanvasRecording = async () => {
  try {
    console.log('[录制] 工具栏触发暂停/恢复画布录制')
    if (globalRecording.isPaused.value) {
      await globalRecording.resumeRecording()
      isRecordingPaused.value = false
    } else {
      await globalRecording.pauseRecording()
      isRecordingPaused.value = true
    }
    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(true, isRecordingPaused.value)
    }
  } catch (error) {
    console.error('[录制] 暂停录制失败', error)
    ElMessage.error('暂停录制失败')
  }
}

// 停止画布录制（工具栏按钮 - 仅控制画布）
const handleStopAllCanvasRecording = async () => {
  try {
    console.log('[录制] 工具栏触发停止画布录制')
    await globalRecording.stopRecording()
    isRecording.value = false
    isRecordingPaused.value = false

    // 结束打点标记会话，保存标记（Tauri 原生）
    await recordingMarkers.endRecordingSession()

    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(false, false)
    }
  } catch (error) {
    console.error('[录制] 停止录制失败', error)
    ElMessage.error('停止录制失败')
  }
}

// 打点标记 - 在录制过程中添加时间戳标记
const handleAddRecordingMarker = async () => {
  if (!isRecording.value) {
    ElMessage.warning('请先点击视频录制，再操作打点标记')
    return
  }

  const marker = await recordingMarkers.addMarker()
  if (marker) {
    // 在视频画面上显示打点提示（同时会被录进视频）
    showMarkerNotification(marker)
    console.log('[打点标记] 已添加标记:', marker)
  }
}

// ============================================
// 🎯 打点标记的画面提示（canvas 覆盖层）
// ============================================
// 用 canvas 而不是 DOM 提示框，原因有两条：
//   1) 录制走 regionStreamComposer，它只合成「视频展示区域」内的 video/img/canvas，
//      纯 CSS 文本提示不会被录进视频，用户回看时看不到打点提示；
//   2) 手动 createElement + appendChild 的 DOM 提示拿不到 <style scoped> 的样式
//      （scoped 样式只作用于模板渲染出来的元素），所以以前「打点后画面上看不到任何提示」。
// 该 canvas 常态透明（合成时等于空绘制），打点瞬间把提示画到画面上，约 2 秒后淡出清空。
const markerToastCanvasRef = ref(null)

// 提示动画时长（毫秒）：淡入 / 停留 / 淡出
const MARKER_TOAST_TIMING = { fadeIn: 180, hold: 1500, fadeOut: 420 }

let markerToastRafId = null
let markerToastDpr = 1

const stopMarkerToastLoop = () => {
  if (markerToastRafId) {
    cancelAnimationFrame(markerToastRafId)
    markerToastRafId = null
  }
}

const clearMarkerToast = () => {
  const canvas = markerToastCanvasRef.value
  if (!canvas) {return}
  const ctx = canvas.getContext('2d')
  if (ctx) {ctx.clearRect(0, 0, canvas.width, canvas.height)}
}

/** 圆角矩形路径（兼容没有 ctx.roundRect 的 WebView2） */
const markerToastRoundRect = (ctx, x, y, w, h, r) => {
  const radius = Math.max(0, Math.min(r, w / 2, h / 2))
  ctx.beginPath()
  if (typeof ctx.roundRect === 'function') {
    ctx.roundRect(x, y, w, h, radius)
    return
  }
  ctx.moveTo(x + radius, y)
  ctx.arcTo(x + w, y, x + w, y + h, radius)
  ctx.arcTo(x + w, y + h, x, y + h, radius)
  ctx.arcTo(x, y + h, x, y, radius)
  ctx.arcTo(x, y, x + w, y, radius)
  ctx.closePath()
}

/**
 * 把「✅ 标记提示」画到覆盖层画布上
 * @param {number} opacity 0~1
 * @param {string} label 标记名称（默认「标记 N」，可在回放里改名）
 * @param {string} timeStr 格式化时间戳（HH:MM:SS）
 */
const paintMarkerToast = (opacity, label, timeStr) => {
  const canvas = markerToastCanvasRef.value
  if (!canvas || opacity <= 0.005) {return}
  const ctx = canvas.getContext('2d')
  if (!ctx) {return}

  const W = canvas.width
  const H = canvas.height
  if (!W || !H) {return}

  ctx.clearRect(0, 0, W, H)

  // 先量文本，得到提示框尺寸；窗口太窄时整体等比缩小，保证不超出画面
  const measure = (u) => {
    ctx.font = `600 ${18 * u}px "Microsoft YaHei", "PingFang SC", sans-serif`
    const labelW = ctx.measureText(label).width
    ctx.font = `600 ${15 * u}px "Courier New", monospace`
    const timeW = timeStr ? ctx.measureText(timeStr).width : 0
    const padX = 18 * u
    const gap = 10 * u
    const iconW = 22 * u
    const chipW = timeStr ? timeW + 14 * u : 0
    const boxW = padX * 2 + iconW + gap + labelW + (chipW ? gap + chipW : 0)
    return { labelW, timeW, padX, gap, iconW, chipW, boxW, boxH: 46 * u }
  }

  let u = markerToastDpr
  let m = measure(u)
  const maxBoxW = W - 24 * u
  if (m.boxW > maxBoxW && maxBoxW > 0) {
    u = Math.max(0.7 * markerToastDpr, u * (maxBoxW / m.boxW))
    m = measure(u)
  }

  const x = Math.max(6, (W - m.boxW) / 2)
  const y = 18 * u
  const centerY = y + m.boxH / 2

  // 1) 圆角底 + 阴影（琥珀色，和打点标记按钮同色系）
  ctx.save()
  ctx.globalAlpha = opacity
  ctx.shadowColor = 'rgba(0, 0, 0, 0.45)'
  ctx.shadowBlur = 16 * u
  ctx.shadowOffsetY = 4 * u
  ctx.fillStyle = 'rgba(245, 158, 11, 0.96)'
  markerToastRoundRect(ctx, x, y, m.boxW, m.boxH, 10 * u)
  ctx.fill()
  ctx.restore()

  // 2) 内容：📍 + 标记名称 + 时间
  ctx.save()
  ctx.globalAlpha = opacity
  ctx.textBaseline = 'middle'

  let cursorX = x + m.padX
  ctx.font = `${m.iconW}px "Segoe UI Emoji", "Microsoft YaHei", sans-serif`
  ctx.fillStyle = '#FFFFFF'
  ctx.fillText('📍', cursorX, centerY)
  cursorX += m.iconW + m.gap

  ctx.font = `600 ${18 * u}px "Microsoft YaHei", "PingFang SC", sans-serif`
  ctx.fillStyle = '#FFFFFF'
  ctx.fillText(label, cursorX, centerY)
  cursorX += m.labelW + m.gap

  if (timeStr) {
    const chipH = 26 * u
    ctx.fillStyle = 'rgba(0, 0, 0, 0.25)'
    markerToastRoundRect(ctx, cursorX, centerY - chipH / 2, m.chipW, chipH, 6 * u)
    ctx.fill()
    ctx.font = `600 ${15 * u}px "Courier New", monospace`
    ctx.fillStyle = 'rgba(255, 255, 255, 0.95)'
    ctx.fillText(timeStr, cursorX + 7 * u, centerY)
  }
  ctx.restore()
}

/**
 * 显示打点标记画面提示（画面上可见，同时会被录进视频）
 * @param {object} marker Rust 返回的标记对象
 */
const showMarkerNotification = (marker) => {
  const canvas = markerToastCanvasRef.value
  if (!canvas) {
    console.warn('[打点标记] 未找到画面提示层画布，跳过提示')
    return
  }

  // 画布尺寸跟随视频展示区域（CSS 像素 × devicePixelRatio）
  const host = canvas.parentElement
  const rect = host ? host.getBoundingClientRect() : null
  if (rect && rect.width > 2 && rect.height > 2) {
    const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1))
    markerToastDpr = dpr
    const w = Math.max(2, Math.round(rect.width * dpr))
    const h = Math.max(2, Math.round(rect.height * dpr))
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w
      canvas.height = h
    }
  }

  // 🎯 timestamp_formatted 为 Rust 后端返回的 snake_case 字段名；label 形如「标记 1」
  const label = marker?.label || '标记'
  const timeStr = marker?.timestamp_formatted || marker?.timestampFormatted || ''

  const { fadeIn, hold, fadeOut } = MARKER_TOAST_TIMING
  const total = fadeIn + hold + fadeOut

  stopMarkerToastLoop()
  const startAt = performance.now()

  const tick = (now) => {
    const elapsed = now - startAt
    let opacity = 1
    if (elapsed < fadeIn) {
      opacity = elapsed / fadeIn
    } else if (elapsed > fadeIn + hold) {
      opacity = 1 - (elapsed - fadeIn - hold) / fadeOut
    }

    if (elapsed >= total) {
      clearMarkerToast()
      markerToastRafId = null
      return
    }

    paintMarkerToast(Math.max(0, Math.min(1, opacity)), label, timeStr)
    markerToastRafId = requestAnimationFrame(tick)
  }

  // 立刻画一帧（避免窗口被遮挡时 rAF 被节流导致提示迟迟不出现）
  paintMarkerToast(1, label, timeStr)
  markerToastRafId = requestAnimationFrame(tick)

  console.log('[打点标记] 画面提示已显示:', label, timeStr)
}

// 预览录制状态变更处理
const handlePreviewRecordingChange = ({ recording }) => {
  console.log('[录制] 预览区域录制状态变更:', recording)
  isPreviewRecording.value = recording

}

// 信号源录制切换处理（从 SidePanel 触发）
const handleTogglePreviewRecording = () => {
  if (sourcePreviewBarRef.value && sourcePreviewBarRef.value.togglePreviewRecording) {
    sourcePreviewBarRef.value.togglePreviewRecording()
  } else {
    console.warn('[录制] SourcePreviewBar 未暴露 togglePreviewRecording 方法')
  }
}

// ============================================
// 工具栏按钮处理函数
// ============================================

const handleRecordingCommand = (command) => {
  if (command === 'multicam') {
    console.log('[录制-预览区域] 触发多路摄像头录制')
    handleStartMultiRecording()
  } else if (command === 'chromakey') {
    // 启用完整版 AI抠像+虚拟背景对话框（支持背景类型选择/图片/视频/模糊/纯色）
    showVirtualBackgroundDialog.value = true
  } else if (command === 'vr') {
    showVrDialog.value = true
  }
}

// ============================================
// SidePanel 事件处理函数 - 控制视频展示区域
// ============================================

let isStartingStream = false

// 开始直播 - 直接启动画布直播推流
const handleStartStream = async (opts = {}) => {
  try {
    console.log('[TeacherWindow] 开始直播推流')

    // 检查是否已在直播或正处于启动中，避免重复注册事件导致流被重复创建
    if (liveStreamingStore.isStreaming || isStartingStream) {
      if (!opts.silent) ElMessage.warning('当前已在直播中')
      return
    }

    isStartingStream = true

    // 🎯 获取视频展示区域的精确屏幕坐标
    let cropX = 0, cropY = 0, cropWidth = 1920, cropHeight = 1080;
    try {
      // 1. 获取当前 Tauri 窗口在屏幕上的位置（外边框）
      // 动态导入 getCurrentWindow（Tauri v2 兼容）
      const windowModule = await import('@tauri-apps/api/webviewWindow')
      const getCurrentFn = windowModule.getCurrentWindow || windowModule.WebviewWindow?.getCurrent
      if (!getCurrentFn) {throw new Error('getCurrentWindow 不可用')}
      const currentWindow = getCurrentFn()
      // innerPosition 返回窗口内容区左上角的屏幕坐标（物理像素，主窗口无系统标题栏）
      const innerPos = await currentWindow.innerPosition()
      console.log('[TeacherWindow] 窗口内容区屏幕坐标(物理像素):', innerPos)

      // 2. 获取视频展示区域的 DOM 坐标（CSS 像素，相对于 webview 视口）
      const videoArea = resolveVideoDisplayArea()
      if (videoArea) {
        const rect = videoArea.getBoundingClientRect()
        // 3. 计算屏幕绝对坐标（物理像素）
        // getBoundingClientRect 返回 CSS 像素，必须乘 devicePixelRatio 换算成物理像素，
        // 再叠加窗口内容区原点（innerPos，物理像素），才能与 d3d11screencapturesrc 的
        // crop-x/crop-y/crop-width/crop-height（物理像素）对齐，否则 DPI≠100% 时画面错位/偏大。
        const dpr = window.devicePixelRatio || 1

        cropX = Math.round(rect.left * dpr + innerPos.x)
        cropY = Math.round(rect.top * dpr + innerPos.y)
        cropWidth = Math.round(rect.width * dpr)
        cropHeight = Math.round(rect.height * dpr)

        console.log('[TeacherWindow] 视频区域屏幕坐标(物理像素):', {
          cropX, cropY, cropWidth, cropHeight,
          dpr, innerPos,
          rect: { left: rect.left, top: rect.top, width: rect.width, height: rect.height }
        })
      } else {
        console.warn('[TeacherWindow] 未找到视频区域元素，使用全屏采集')
      }
    } catch (e) {
      console.warn('[TeacherWindow] 获取视频区域坐标失败:', e)
    }

    // 从设置中获取推流参数（注意 settings 是 ref，需要 .value）
    const s = settings.value
    const resolution = s.videoResolution === '4k' ? '3840x2160' :
                       s.videoResolution === '2k' ? '2560x1440' :
                       s.videoResolution === '720p' ? '1280x720' : '1920x1080'

    console.log('[TeacherWindow] 推流参数:', { resolution, fps: s.videoFrameRate, bitrate: s.videoBitrate, audioSource: s.audioSource })

    // 调用后端 API 开始画布直播推流（优先 TCP，回退 RTMP）
    const streamInfo = await liveStreamingStore.startStream({
      resolution,
      fps: s.videoFrameRate || 30,
      bitrate: s.videoBitrate || 2500,
      enable_audio: true,
      enable_system_audio: s.audioSource === 'system' || s.audioSource === 'mixed',
      enable_microphone: s.audioSource === 'mic' || s.audioSource === 'mixed',
      audio_bitrate_kbps: 128,
      // 🎯 音画同步补偿(ms)：>0 声音延后，<0 声音提前；与"系统设置→RTMP推流"共用同一全局值
      av_sync_ms: Number(s.avSyncMs ?? 0),
      // 🎯 传递视频区域屏幕坐标到后端
      crop_x: cropX,
      crop_y: cropY,
      crop_width: cropWidth,
      crop_height: cropHeight
    })

    // 根据直播模式显示不同的成功消息（silent 模式跳过提示与语音播报）
    const mode = streamInfo.mode || 'rtmp'
    if (!opts.silent) {
      if (mode === 'tcp') {
        ElMessage.success(`TCP 直播已开始\nH.264 TCP: ${streamInfo.mjpeg_url}\n学生端连接: ${streamInfo.tcp_url}`)
      } else {
        ElMessage.success(`RTMP 直播已开始\nFLV: ${streamInfo.flv_url}`)
      }

    }
  } catch (error) {
    console.error('[TeacherWindow] 开始直播失败', error)
    if (!opts.silent) ElMessage.error('开始直播失败: ' + (error.message || error))
  } finally {
    isStartingStream = false
  }
}

// 停止直播 - 调用后端停止推流
const handleStopStream = async () => {
  try {
    console.log('[TeacherWindow] 停止直播')

    await liveStreamingStore.stopStream()

    ElMessage.info('直播已停止')
  } catch (error) {
    console.error('[TeacherWindow] 停止直播失败', error)
    ElMessage.error('停止直播失败: ' + (error.message || error))
  }
}

// 开始录制（从 SidePanel 调用 - 只启动画布录制，音频源已在 AudioPanel 中配置）
const handleStartRecording = async () => {
  try {
    console.log('[录制] SidePanel 触发开始画布录制, 音频源:', globalRecording.audioSources)

    // 🎯 录制区域 = 视频展示区域（.video-area）
    const canvasElement = resolveVideoDisplayArea()

    // 组装水印配置
    const watermarkConfig = recordingConfig.enableWatermark ? {
      text: recordingConfig.watermarkText,
      position: recordingConfig.watermarkPosition,
      fontSize: recordingConfig.watermarkFontSize,
      color: recordingConfig.watermarkColor
    } : null
    const started = await globalRecording.startRecording(canvasElement, { watermark: watermarkConfig })
    if (!started) {return}

    // 🎯 同步状态到工具栏和侧面板
    isRecording.value = true
    isRecordingPaused.value = false
    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(true, false)
    }

    // 🎯 启动打点标记会话（Tauri 原生）
    const sessionId = globalRecording.canvasSession.value?.sessionId || `canvas_${Date.now()}`
    const outputPath = globalRecording.canvasSession.value?.outputPath || ''
    console.log('[打点标记] 准备启动录制会话:', { sessionId, outputPath })
    try {
      await recordingMarkers.startRecordingSession(sessionId, outputPath)
      console.log('[打点标记] 录制会话已启动')
    } catch (error) {
      console.error('[打点标记] 启动录制会话失败，但不影响录制:', error)
      // 标记会话启动失败不影响录制，只是不能添加标记
    }

  } catch (error) {
    console.error('[录制] 开始录制失败', error)
    isRecording.value = false
    isRecordingPaused.value = false
    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(false, false)
    }
    ElMessage.error('开始录制失败: ' + (error.message || error))
  }
}

// 🎯 录制音频源变更（从 AudioPanel 同步）
const handleRecordAudioSourceChange = (audioSources) => {
  console.log('[TeacherWindow] 录制音频源变更:', audioSources)
  globalRecording.audioSources.microphone.enabled = audioSources.microphone || false
  globalRecording.audioSources.videoAudio.enabled = audioSources.videoAudio || false
  globalRecording.audioSources.mixedAudio.enabled = audioSources.mixedAudio || false
}

// 暂停录制（从 SidePanel 调用）
const handlePauseRecording = async (paused) => {
  try {
    console.log('[录制] SidePanel 触发暂停/恢复录制:', paused)
    if (paused) {
      await globalRecording.pauseRecording()
      isRecordingPaused.value = true
      if (sidePanelRef.value) {
        sidePanelRef.value.setRecordingState(true, true)
      }
    } else {
      await globalRecording.resumeRecording()
      isRecordingPaused.value = false
      if (sidePanelRef.value) {
        sidePanelRef.value.setRecordingState(true, false)
      }
    }
  } catch (error) {
    console.error('[录制] 暂停/恢复录制失败', error)
    ElMessage.error('暂停/恢复录制失败')
  }
}

// 停止录制（从 SidePanel 调用）
const handleStopRecording = async () => {
  try {
    console.log('[录制] SidePanel 触发停止录制')
    await globalRecording.stopRecording()

    //  同步状态
    isRecording.value = false
    isRecordingPaused.value = false
    if (sidePanelRef.value) {
      sidePanelRef.value.setRecordingState(false, false)
    }

    // 🎯 结束打点标记会话（Tauri 原生）
    await recordingMarkers.endRecordingSession()
  } catch (error) {
    console.error('[录制] 停止录制失败', error)
    ElMessage.error('停止录制失败')
  }
}

// ============================================
// RTMP 推流功能
// ============================================
const handleStartRtmpStream = async () => {
  try {
    // 获取主画布元素作为推流源
    const canvasEl = canvasStore.mainCanvasElement || document.querySelector('#main-canvas')
    if (!canvasEl) {
      ElMessage.error('未找到可用的画布元素，无法开始推流')
      return
    }

    const rtmpConfig = {
      rtmp_url: recordingConfig.rtmpUrl || '',
      stream_key: recordingConfig.streamKey || '',
      bitrate: recordingConfig.rtmpBitrate || 4000,
      resolution: recordingConfig.resolution || '1920x1080',
      frame_rate: recordingConfig.frameRate || 30
    }

    if (!rtmpConfig.rtmp_url) {
      ElMessage.warning('请先在录制管理中配置 RTMP 推流地址')
      showRecordingDialog.value = true
      return
    }

    await startRtmpStream(canvasEl, rtmpConfig)
    ElMessage.success(`RTMP 推流已开始\n地址: ${rtmpConfig.rtmp_url}`)
  } catch (error) {
    console.error('[RTMP] 开始推流失败:', error)
    ElMessage.error('RTMP 推流失败: ' + (error.message || error))
  }
}

const handleStopRtmpStream = async () => {
  try {
    await stopRtmpStream()
    ElMessage.success('RTMP 推流已停止')
  } catch (error) {
    console.error('[RTMP] 停止推流失败:', error)
    ElMessage.error('停止 RTMP 推流失败: ' + (error.message || error))
  }
}

// ============================================
// 多路录制功能 - 顶部工具栏控制预览区域(单个信号源)
// ============================================
const handleStartMultiRecording = async () => {
  try {
    console.log('[录制-预览区域] 顶部工具栏触发多路摄像头录制')
    // 触发录制面板的多路录制开始(使用 MediaRecorder,轻量级)
    window.dispatchEvent(new CustomEvent('start-multi-recording'))
    ElMessage.success('已开始录制所有预览区域摄像头')
  } catch (error) {
    console.error('[录制-预览区域] 开始多路录制失败', error)
    ElMessage.error('开始多路录制失败')
  }
}


// ============================================
// 屏幕共享功能
// ============================================
const screenShareStream = ref(null)
const screenShareSourceId = ref(null)

const startScreenShare = async (type) => {
  try {
    let stream = null

    switch (type) {
      case 'screen':
        stream = await navigator.mediaDevices.getDisplayMedia({
          video: { cursor: 'always' },
          audio: true
        })
        break
      case 'window':
        stream = await navigator.mediaDevices.getDisplayMedia({
          video: { cursor: 'always' },
          audio: true
        })
        break
      case 'tab':
        stream = await navigator.mediaDevices.getDisplayMedia({
          video: { cursor: 'never' },
          audio: true
        })
        break
      default:
        throw new Error('未知的屏幕共享类型')
    }

    screenShareStream.value = stream

    const screenShareSource = {
      id: `screen_share_${Date.now()}`,
      name: `屏幕共享 - ${type === 'screen' ? '整个屏幕' : type === 'window' ? '窗口' : '标签页'}`,
      type: 'screen',
      stream: stream,
      status: 'online',
      audioEnabled: true,
      volume: 100
    }

    addVideoSource(screenShareSource)
    screenShareSourceId.value = screenShareSource.id

    ElMessage.success('屏幕共享已启动')
    showScreenShareDialog.value = false

    stream.getVideoTracks()[0].onended = () => {
      stopScreenShare()
    }
  } catch (error) {
    console.error('启动屏幕共享失败:', error)
    if (error.name === 'NotAllowedError') {
      ElMessage.warning('用户拒绝了屏幕共享权限')
    } else {
      ElMessage.error('启动屏幕共享失败: ' + error.message)
    }
  }
}

const stopScreenShare = () => {
  if (screenShareStream.value) {
    screenShareStream.value.getTracks().forEach(track => track.stop())
    screenShareStream.value = null
  }

  if (screenShareSourceId.value) {
    removeVideoSource(screenShareSourceId.value)
    screenShareSourceId.value = null
  }

  ElMessage.info('屏幕共享已停止')
}

// ============================================
// 字幕管理功能
// ============================================

// 导出全部字幕
const exportAllSubtitles = async () => {
  try {
    showSubtitleImportDialog.value = false
    showSubtitleDialog.value = true
  } catch (error) {
    console.error('导出字幕失败:', error)
    ElMessage.error('导出字幕失败')
  }
}

// 导入字幕
const importSubtitles = async () => {
  try {
    showSubtitleImportDialog.value = true
  } catch (error) {
    console.error('[TeacherWindow] 导入字幕失败:', error)
    ElMessage.error('导入字幕失败')
  }
}

// 处理字幕文件导入
const handleSubtitleImport = (file) => {
  try {
    const reader = new FileReader()
    reader.onload = (e) => {
      try {
        const content = e.target.result
        let subtitles = []

        if (file.name.endsWith('.srt')) {
          subtitles = parseSRT(content)
        } else if (file.name.endsWith('.json')) {
          subtitles = JSON.parse(content)
        } else if (file.name.endsWith('.txt')) {
          subtitles = parseTXT(content)
        }

        importedSubtitles.value = subtitles
        ElMessage.success(`成功解析 ${subtitles.length} 条字幕`)
      } catch (error) {
        console.error('[TeacherWindow] 解析字幕文件失败:', error)
        ElMessage.error('解析字幕文件失败: ' + error.message)
      }
    }
    reader.readAsText(file.raw)
  } catch (error) {
    console.error('[TeacherWindow] 导入字幕失败:', error)
    ElMessage.error('导入字幕失败')
  }
}

// 解析 SRT 格式字幕
const parseSRT = (content) => {
  const lines = content.split('\n')
  const subtitles = []
  let currentSubtitle = null
  let lineIndex = 0

  while (lineIndex < lines.length) {
    const line = lines[lineIndex].trim()
    if (!line) {
      if (currentSubtitle && currentSubtitle.text) {
        subtitles.push(currentSubtitle)
      }
      currentSubtitle = null
      lineIndex++
      continue
    }

    if (!currentSubtitle) {
      currentSubtitle = {
        index: parseInt(line),
        startTime: '',
        endTime: '',
        text: ''
      }
      lineIndex++
      continue
    }

    if (currentSubtitle.startTime === '') {
      const timeMatch = line.match(/(\d{2}:\d{2}:\d{2},\d{3})\s*-->\s*(\d{2}:\d{2}:\d{2},\d{3})/)
      if (timeMatch) {
        currentSubtitle.startTime = timeMatch[1]
        currentSubtitle.endTime = timeMatch[2]
      }
      lineIndex++
      continue
    }

    if (currentSubtitle.text) {
      currentSubtitle.text += '\n' + line
    } else {
      currentSubtitle.text = line
    }
    lineIndex++
  }

  if (currentSubtitle && currentSubtitle.text) {
    subtitles.push(currentSubtitle)
  }

  return subtitles
}

// 解析 TXT 格式字幕（纯文本）
const parseTXT = (content) => {
  const lines = content.split('\n').filter(line => line.trim())
  return lines.map((line, index) => ({
    index: index + 1,
    startTime: '00:00:00,000',
    endTime: '00:00:05,000',
    text: line.trim()
  }))
}

// 确认导入字幕
const confirmImportSubtitles = () => {
  try {
    // 将导入的字幕添加到 subtitleStore
    importedSubtitles.value.forEach(subtitle => {
      subtitleStore.addSubtitle({
        startTime: subtitle.startTime,
        endTime: subtitle.endTime,
        text: subtitle.text
      })
    })

    ElMessage.success(`已导入 ${importedSubtitles.value.length} 条字幕`)
    showSubtitleImportDialog.value = false
    importedSubtitles.value = []
  } catch (error) {
    console.error('[TeacherWindow] 确认导入字幕失败:', error)
    ElMessage.error('导入失败')
  }
}

// 编辑字幕
const editSubtitle = (videoIndex, subtitleIndex) => {
  try {
    // 获取字幕数据并填充到编辑表单
    const subtitles = subtitleStore.subtitles
    if (subtitleIndex >= 0 && subtitleIndex < subtitles.length) {
      const subtitle = subtitles[subtitleIndex]
      editingSubtitle.value = {
        index: subtitleIndex,
        startTime: subtitle.startTime,
        endTime: subtitle.endTime,
        text: subtitle.text
      }
      showSubtitleEditDialog.value = true
    } else {
      ElMessage.warning('字幕不存在')
    }
  } catch (error) {
    console.error('[TeacherWindow] 编辑字幕失败:', error)
    ElMessage.error('编辑失败')
  }
}

// 保存编辑的字幕
const saveEditedSubtitle = () => {
  try {
    // 更新字幕数据
    if (editingSubtitle.value && editingSubtitle.value.index !== undefined) {
      const index = editingSubtitle.value.index
      subtitleStore.subtitles[index] = {
        startTime: editingSubtitle.value.startTime,
        endTime: editingSubtitle.value.endTime,
        text: editingSubtitle.value.text
      }
      ElMessage.success('字幕已保存')
      showSubtitleEditDialog.value = false
      editingSubtitle.value = null
    }
  } catch (error) {
    console.error('[TeacherWindow] 保存字幕失败:', error)
    ElMessage.error('保存失败')
  }
}

// 删除字幕
const deleteSubtitle = (videoIndex, subtitleIndex) => {
  try {
    // 删除指定字幕
    if (subtitleIndex >= 0 && subtitleIndex < subtitleStore.subtitles.length) {
      subtitleStore.subtitles.splice(subtitleIndex, 1)
      ElMessage.success('字幕已删除')
    } else {
      ElMessage.warning('字幕不存在')
    }
  } catch (error) {
    console.error('[TeacherWindow] 删除字幕失败:', error)
    ElMessage.error('删除失败')
  }
}

// 管理字幕
const showSubtitleManager = () => {
  showSubtitleDialog.value = true
}

// 清除全部字幕
const clearAllSubtitles = () => {
  try {
    // 从 subtitleStore 清除所有字幕
    subtitleStore.clearSubtitles()
    ElMessage.success('所有字幕已清除')
  } catch (error) {
    console.error('清除字幕失败:', error)
    ElMessage.error('清除字幕失败')
  }
}

// 清除字幕（快捷方式）
const clearSubtitles = () => {
  clearAllSubtitles()
}

// ============================================
// 字幕导出功能
// ============================================

// 导出字幕（根据格式）
const exportSubtitles = async () => {
  try {
    exporting.value = true

    let content = ''
    let filename = `subtitles_${Date.now()}`
    let mimeType = 'text/plain'

    switch (exportFormat.value) {
      case 'srt':
        content = exportToSRT()
        filename += '.srt'
        mimeType = 'text/plain'
        break
      case 'json':
        content = exportToJSON()
        filename += '.json'
        mimeType = 'application/json'
        break
      case 'txt':
        content = exportToTXT()
        filename += '.txt'
        mimeType = 'text/plain'
        break
    }

    exportPreview.value = content

    // 创建下载链接
    const blob = new Blob([content], { type: mimeType })
    const url = URL.createObjectURL(blob)
    const link = document.createElement('a')
    link.href = url
    link.download = filename
    link.click()
    URL.revokeObjectURL(url)

    ElMessage.success(`字幕已导出为 ${exportFormat.value.toUpperCase()} 格式`)
  } catch (error) {
    console.error('[TeacherWindow] 导出字幕失败:', error)
    ElMessage.error('导出失败: ' + error.message)
  } finally {
    exporting.value = false
  }
}

// 导出为 SRT 格式
const exportToSRT = () => {
  let srtContent = ''
  let globalIndex = 1

  generatedSubtitles.value.forEach(videoSub => {
    if (videoSub.subtitles) {
      videoSub.subtitles.forEach(sub => {
        srtContent += `${globalIndex}\n`
        srtContent += `${sub.startTime} --> ${sub.endTime}\n`
        srtContent += `${sub.text}\n\n`
        globalIndex++
      })
    }
  })

  return srtContent
}

// 导出为 JSON 格式
const exportToJSON = () => {
  return JSON.stringify(generatedSubtitles.value, null, 2)
}

// 导出为 TXT 格式
const exportToTXT = () => {
  let txtContent = ''

  generatedSubtitles.value.forEach(videoSub => {
    if (videoSub.subtitles) {
      txtContent += `=== ${videoSub.videoName} ===\n`
      videoSub.subtitles.forEach(sub => {
        txtContent += `[${sub.startTime}] ${sub.text}\n`
      })
      txtContent += '\n'
    }
  })

  return txtContent
}

// ============================================
// 视频转字幕功能
// ============================================

// 切换视频字幕识别
const toggleVideoSubtitle = async () => {
  try {
    if (isVideoSubtitleRunning.value) {
      // 停止识别
      if (videoSubtitleService) {
        videoSubtitleService.stopStream()
        videoSubtitleService.destroy()
        videoSubtitleService = null
      }
      isVideoSubtitleRunning.value = false
      videoSubtitleText.value = ''
      ElMessage.success('已停止视频字幕识别')
    } else {
      // 开始识别 - 使用离线 Whisper 语音识别
      videoSubtitleLoading.value = true
      ElMessage.info('正在加载 Whisper 语音识别模型，请稍候...')

      videoSubtitleService = new OfflineStreamRecognitionService({
        lang: subtitleLanguage.value || 'zh',
        model: subtitleModel.value || 'tiny',
        onResult: (result) => {
          if (result.final) {
            videoSubtitleText.value = result.final
          }
        },
        onError: (err) => {
          console.error('[TeacherWindow] 字幕识别错误:', err)
          ElMessage.error('字幕识别错误: ' + (err.message || '未知错误'))
          isVideoSubtitleRunning.value = false
          videoSubtitleLoading.value = false
        },
        onEnd: () => {
          console.log('[TeacherWindow] 字幕识别已结束')
        },
        onProgress: (progress) => {
          if (progress.status === 'loading') {
            videoSubtitleLoading.value = true
          }
        }
      })

      // 初始化模型（首次需要下载/加载，可能较慢）
      await videoSubtitleService.init()

      // 开始监听麦克风并识别
      const started = await videoSubtitleService.startStream()
      if (started) {
        isVideoSubtitleRunning.value = true
        videoSubtitleLoading.value = false
        ElMessage.success('已开始视频字幕识别')
      } else {
        throw new Error('启动音频流失败')
      }
    }
  } catch (error) {
    console.error('[TeacherWindow] 视频字幕识别失败:', error)
    ElMessage.error('操作失败: ' + error.message)
    isVideoSubtitleRunning.value = false
    videoSubtitleLoading.value = false
    if (videoSubtitleService) {
      videoSubtitleService.destroy()
      videoSubtitleService = null
    }
  }
}

// 预览视频选择
const onPreviewVideoSelected = (index) => {
  console.log('[TeacherWindow] 预览视频已选择:', index)
  selectedVideoIndex.value = index
}

// 格式化专注度
const formatFocus = (percentage) => {
  return `${percentage}%`
}

// ============================================
// 信号源管理相关计算属性
// ============================================

// 本地视频源
const localVideoSources = computed(() => {
  return allSources.value.filter(s => s.type === 'localVideo')
})

// 分页显示的信号源
const paginatedSources = computed(() => {
  const start = (currentPage.value - 1) * pageSize.value
  const end = start + pageSize.value
  return allSources.value.slice(start, end)
})

// 总页数
const totalPages = computed(() => {
  return Math.ceil(allSources.value.length / pageSize.value)
})

// ============================================
// 信号源管理相关方法
// ============================================

// 从预览区域移除信号源
const removeFromPreview = (sourceId) => {
  try {
    const index = allSources.value.findIndex(s => s.id === sourceId)
    if (index !== -1) {
      allSources.value[index].addedToPreview = false
      ElMessage.success(`已移除: ${allSources.value[index].name}`)
    }
  } catch (error) {
    console.error('[TeacherWindow] 移除信号源失败:', error)
    ElMessage.error('移除失败')
  }
}

// 打开重命名对话框
const openRenameDialog = (source) => {
  renameSourceTarget.value = source
  showRenameSourceDialog.value = true
}

// 信号源类型选项
const sourceTypeOptions = [
  { label: '本地摄像头', value: 'localCamera' },
  { label: '本地视频', value: 'localVideo' },
  { label: '网络摄像头', value: 'networkCamera' },
  { label: '屏幕共享', value: 'screenShare' },
  { label: '远程桌面', value: 'remoteDesktop' }
]


// ============================================
// 布局状态管理方法
// ============================================

// 获取布局状态的键名
const getLayoutKey = (layout) => {
  return String(layout)
}

// 保存当前布局状态
// 注意：信号源状态已由 useVideoSync.js 通过 layoutStates 统一管理
// 批注的布局保存/恢复由 AnnotationCanvas 组件内部通过 layoutAnnotationsMap 自动处理
const saveCurrentLayoutState = (layout) => {
  const layoutKey = getLayoutKey(layout)
  console.log(`[布局状态] 保存布局 ${layoutKey} 的 UI 状态`)
}

// 恢复布局状态
// 注意：信号源状态已由 useVideoSync.js 通过 layoutStates 统一管理
// 批注的布局保存/恢复由 AnnotationCanvas 组件内部通过 layoutAnnotationsMap 自动处理
const restoreLayoutState = (layout) => {
  const layoutKey = getLayoutKey(layout)
  console.log(`[布局状态] 恢复布局 ${layoutKey} 的 UI 状态`)
}

// 清空所有视频预览
const clearAllVideoPreviews = () => {
  // 清理渲染引擎相关的预览引用
  dragVideoPreviews.value = []

  Object.keys(canvasSourceMap.value).forEach(key => {
    delete canvasSourceMap.value[key]
  })

  // 清空预览组件
  videoPreviews.value = []

  console.log('[布局状态] 已清空所有预览')
}

// 获取指定布局的可见画布索引（新布局索引方案）
// 🎯 2026-04-20 更新：统一使用新布局索引
// 布局索引: 1=1分屏, 2=2分屏, 3=3分屏, 4=4分屏, 5=6分屏, 7=9分屏, 10=16分屏,
//           11=25分屏, 12=36分屏, 13=49分屏, 14-17=特殊布局, 18=自由布局
// 每种布局独立索引范围
const getVisibleCanvasIndices = (layout) => {
  // 新布局索引到格子数量的映射
  const layoutCellMap = {
    1: 1,   // 1分屏
    2: 2,   // 2分屏
    3: 3,   // 3分屏
    4: 4,   // 4分屏
    5: 6,   // 6分屏
    7: 9,   // 9分屏
    10: 16, // 16分屏
    11: 25, // 25分屏
    12: 36, // 36分屏
    13: 49, // 49分屏
    14: 2,  // 特殊布局1
    15: 2,  // 特殊布局2
    16: 2,  // 特殊布局3
    17: 2   // 特殊布局4
  };

  // 特殊布局和自由布局返回空数组（使用不同渲染方式）
  if (layout === 18) {
    return [];
  }

  const count = layoutCellMap[layout];
  if (count) {
    return Array.from({ length: count }, (_, i) => i + 1);
  }
  return [1];
}


// ============================================
// 布局切换处理
// ============================================

// ==================== 场景布局切换 ====================
// 处理场景切换：保存旧场景状态，加载新场景状态，同步 currentLayout

const handleSceneChange = async (newSceneId) => {
  try {
    console.log(`[场景切换] handleSceneChange 被调用: newSceneId=${newSceneId}`)

    if (!newSceneId) {
      console.error('[场景切换] ❌ 无效的场景ID')
      return
    }

    const oldSceneId = currentSceneId.value
    if (oldSceneId === newSceneId) {
      console.log('[场景切换] 同一个场景，无需切换')
      return
    }

    isHandlingLayoutChange = true

    const oldScene = scenes.find(s => s.id === oldSceneId)
    const newScene = scenes.find(s => s.id === newSceneId)
    if (!newScene) {
      console.error(`[场景切换] ❌ 场景不存在: ${newSceneId}`)
      return
    }

    const oldTemplateId = oldScene?.templateId || currentLayout.value
    const newTemplateId = newScene.templateId
    const isOldFree = oldTemplateId === 18
    const isNewFree = newTemplateId === 18

    console.log(`[场景切换] ${oldSceneId}(模板=${oldTemplateId}) -> ${newSceneId}(模板=${newTemplateId})`)

    // 1. 保存旧场景状态
    if (!layoutStates[oldSceneId]) {
      layoutStates[oldSceneId] = { slots: {}, maximizedIndex: null, freeSources: [] }
    }

    if (isOldFree) {
      layoutStates[oldSceneId].freeSources = canvasStore.sources.map(s => {
        const cloned = JSON.parse(JSON.stringify(s))
        if (s.stream) {cloned.stream = s.stream}
        if (s.streamId) {cloned.streamId = s.streamId}
        if (s.properties?.stream) {cloned.properties.stream = s.properties.stream}
        if (s.properties?.streamId) {cloned.properties.streamId = s.properties.streamId}
        return cloned
      })
      layoutStates[oldSceneId].maximizedIndex = maximizedIndex.value
      console.log(`[场景切换] 已保存自由布局场景 ${oldSceneId}`)
    } else {
      const oldSlots = {}
      Object.keys(canvasSourceMap.value).forEach(key => {
        const sourceId = canvasSourceMap.value[key]
        if (sourceId) {
          const source = allSources.value.find(s => s.id === sourceId)
          oldSlots[key] = source ? JSON.parse(JSON.stringify(source)) : sourceId
        }
      })
      layoutStates[oldSceneId].slots = oldSlots
      layoutStates[oldSceneId].maximizedIndex = maximizedIndex.value
      console.log(`[场景切换] 已保存标准布局场景 ${oldSceneId}`)
    }

    // 2. 清空当前画布（非自由布局）
    if (!isNewFree) {
      canvasSourceMap.value = {}
      console.log('[场景切换] 已清空 canvasSourceMap')
    }

    // 3. 更新场景和布局
    currentSceneId.value = newSceneId
    currentLayout.value = newTemplateId

    // 3.5 重置画布渲染状态（因为 isHandlingLayoutChange=true 导致 watch 跳过）
    videoPreviews.value = []
    maximizedIndex.value = null
    isMaximized.value = false

    // 4. 加载新场景状态
    if (layoutStates[newSceneId]) {
      const state = layoutStates[newSceneId]

      if (isNewFree) {
        if (state.freeSources?.length > 0) {
          canvasStore.sources = state.freeSources
          console.log(`[场景切换] 已恢复自由布局场景 ${newSceneId}: ${state.freeSources.length} 个信号源`)
        } else {
          canvasStore.clearCanvas()
        }
        maximizedIndex.value = state.maximizedIndex || null
        isMaximized.value = maximizedIndex.value !== null
      } else {
        const savedSlots = state.slots || {}
        const validIndices = getVisibleCanvasIndices(newTemplateId)
        const newMap = {}
        const sourcesToRestore = []

        validIndices.forEach(idx => {
          const key = String(idx)
          const slotData = savedSlots[key] || savedSlots[idx]
          if (slotData) {
            const sid = typeof slotData === 'string' ? slotData : slotData?.id
            if (sid) {
              newMap[key] = sid
              if (typeof slotData === 'object') {sourcesToRestore.push(slotData)}
            }
          }
        })

        sourcesToRestore.forEach(obj => {
          if (!sourceStore.sources.some(s => s.id === obj.id)) {
            sourceStore.addSource(obj, { forceAdd: true })
          }
        })

        canvasSourceMap.value = newMap
        console.log(`[场景切换] 已恢复标准布局场景 ${newSceneId}: ${Object.keys(newMap).length} 个信号源`)

        maximizedIndex.value = state.maximizedIndex || null
        isMaximized.value = maximizedIndex.value !== null
      }
    } else {
      // 新场景无状态，初始化为空
      if (isNewFree) {canvasStore.clearCanvas()}
      else {canvasSourceMap.value = {}}
      maximizedIndex.value = null
      isMaximized.value = false
      console.log(`[场景切换] 场景 ${newSceneId} 无保存状态，已初始化空布局`)
    }

    saveToStorage()
    ElMessage.success(`已切换到 ${newScene.name}`)

    // 通知 AiGesturePanel 场景已切换，需要重新查找视频元素
    window.dispatchEvent(new CustomEvent('ai-gesture-scene-switched'))
  } catch (error) {
    console.error('[场景切换] 失败:', error)
    ElMessage.error('切换场景失败')
  } finally {
    setTimeout(() => { isHandlingLayoutChange = false }, 100)
  }
}

// 添加场景
const handleAddScene = ({ templateId, name }) => {
  const id = addScene(templateId, name)
  handleSceneChange(id)
  ElMessage.success(`已创建场景: ${name}`)
}

// 删除场景
const handleRemoveScene = async (sceneId) => {
  const wasCurrent = currentSceneId.value === sceneId

  // 如果删除的是当前场景，先切换到其他场景
  if (wasCurrent && scenes.length > 1) {
    const currentIndex = scenes.findIndex(s => s.id === sceneId)
    // 优先选择前一个场景，否则选第一个
    const nextScene = currentIndex > 0
      ? scenes[currentIndex - 1]
      : scenes[currentIndex + 1] || scenes[0]
    if (nextScene && nextScene.id !== sceneId) {
      await handleSceneChange(nextScene.id)
    }
  }

  // 执行删除
  if (removeScene(sceneId)) {
    ElMessage.success('场景已删除')
    saveToStorage()
  }
}

// 重命名场景
const handleRenameScene = ({ sceneId, name }) => {
  // renameScene 已在 LayoutPanel 中直接调用，此处仅做持久化
  console.log('[TeacherWindow] 场景重命名:', sceneId, name)
  saveToStorage()
}

// 复制场景
const handleDuplicateScene = async (sceneId) => {
  const newId = duplicateScene(sceneId)
  if (newId) {
    const scene = scenes.find(s => s.id === sceneId)
    ElMessage.success(`已复制场景: ${scene?.name} 副本`)
    // 切换到新复制的场景
    await handleSceneChange(newId)
    saveToStorage()
  } else {
    ElMessage.error('复制场景失败')
  }
}

// ==================== 旧版 handleLayoutChange（保留兼容）====================
const handleLayoutChange = async (newLayout) => {
  console.log(`[兼容] handleLayoutChange 被调用，转发到场景系统: newLayout=${newLayout}`)
  // 查找或创建对应模板的场景
  const scene = scenes.find(s => s.templateId === newLayout && s.id === currentSceneId.value)
  if (scene) {
    // 当前场景已经是这个模板，不做切换
    return
  }
  // 切换到第一个匹配该模板的场景，如果没有则创建
  const targetScene = scenes.find(s => s.templateId === newLayout)
  if (targetScene) {
    handleSceneChange(targetScene.id)
  } else {
    const name = basicLayouts.find(layout => layout.value === newLayout)?.label || `布局${newLayout}`
    const id = addScene(newLayout, name)
    handleSceneChange(id)
  }
}

// 🆕 统一渲染架构处理函数

// 将画布源同步到 allSources
const syncCanvasSourceToAllSources = (canvasIndex) => {
  const sourceId = canvasSourceMap.value[canvasIndex]
  if (!sourceId) {return}

  // 在 allSources 中查找并更新源
  const sourceIndex = allSources.value.findIndex(s => s.id === sourceId)
  if (sourceIndex !== -1) {
    const canvasSource = allSources.value[sourceIndex]
    // 新架构：无需同步 videoSyncGroupKey，SyncStateReplicator 自动处理
  }
}

// ============================================
// 音频监控相关方法
// ============================================

// 切换麦克风
const onMicrophoneToggle = async (mic) => {
  try {
    await toggleAudioMicrophone()
    if (mic.enabled) {
      ElMessage.success(`已启用: ${mic.label || '麦克风'}`)
    } else {
      ElMessage.info(`已禁用: ${mic.label || '麦克风'}`)
    }
  } catch (error) {
    console.error('[音频] 切换麦克风失败:', error)
    mic.enabled = !mic.enabled
    ElMessage.error('操作失败')
  }
}

// 麦克风音量调节
const onMicrophoneVolumeChange = (mic) => {
  try {
    if (window.microphoneAudioOutput) {
      window.microphoneAudioOutput.volume = mic.volume / 100
    }
    console.log(`[音频] 麦克风音量: ${mic.label || '麦克风'} - ${mic.volume}%`)
  } catch (error) {
    console.error('[音频] 调节麦克风音量失败:', error)
  }
}

// 视频音频开关切换
const onVideoAudioToggle = (source) => {
  try {
    if (source.audioEnabled) {
      ElMessage.success(`已启用音频: ${source.name}`)
    } else {
      ElMessage.info(`已禁用音频: ${source.name}`)
    }
  } catch (error) {
    console.error('[音频] 切换视频音频失败:', error)
    source.audioEnabled = !source.audioEnabled
    ElMessage.error('操作失败')
  }
}

// 视频音频音量调节
const onVideoAudioVolumeChange = (source) => {
  try {
    console.log(`[音频] 视频音量: ${source.name} - ${source.volume}%`)
  } catch (error) {
    console.error('[音频] 调节视频音量失败:', error)
  }
}

// 🎯 音频状态追踪 - 记录每个源当前正在播放音频的画布索引
const activeAudioSource = ref({}) // sourceId -> canvasIndex

// 更新信号源的音频状态到视频元素
const updateSourceAudioState = (source) => {
  try {
    console.log(`[音频] 更新 ${source.name} 的音频状态:`, {
      audioEnabled: source.audioEnabled,
      muted: source.muted,
      volume: source.volume
    })

    // 统计该源在画布中出现的次数
    const canvasOccurrences = Object.values(canvasSourceMap.value).filter(id => id === source.id).length

    // 🎯 第一步：找出该源在画布中的所有实例
    const sourceCanvasIndices = []
    for (let canvasIndex = 1; canvasIndex <= Object.keys(canvasSourceMap.value).length; canvasIndex++) {
      if (canvasSourceMap.value[canvasIndex] === source.id) {
        sourceCanvasIndices.push(canvasIndex)
      }
    }
    // 🎯 确保数组按数字顺序排序
    sourceCanvasIndices.sort((a, b) => a - b)

    // 🎯 第二步：更新预览区域的视频元素
    // 如果源已添加到画布，预览区域静音；否则预览区域可以播放音频
    // 查找所有具有该 sourceId 的视频元素
    const allVideos = document.querySelectorAll(`video[data-source-id="${source.id}"]`)
    console.log(`[音频] 找到 ${allVideos.length} 个视频元素 for ${source.name}`)

    // 更新 audioMixer 的音量
    const audioVolume = source.audioEnabled ? (source.volume || 100) / 100 : 0
    audioMixer.setVolume(source.id, audioVolume)

    if (allVideos.length > 0) {
      // 预览区域的视频（第一个找到的视频）
      const previewVideo = allVideos[0]
      const shouldMutePreview = canvasOccurrences > 0 || !source.audioEnabled
      previewVideo.muted = shouldMutePreview
      previewVideo.volume = (source.volume || 100) / 100
      console.log(`[音频] ✅ 预览视频 ${source.name}: muted=${previewVideo.muted}, volume=${previewVideo.volume}, 画布实例数=${canvasOccurrences}`)
    }

    // 🎯 第三步：更新画布中的视频元素 - 音频去重核心逻辑
    if (sourceCanvasIndices.length === 0) {
      // 该源未添加到画布，无需处理
      return
    }

    // 确定哪个实例应该播放音频（优先使用之前激活的实例，否则使用第一个）
    const previousActiveIndex = activeAudioSource.value[source.id]
    const shouldPlayAudioIndex = sourceCanvasIndices.includes(previousActiveIndex)
      ? previousActiveIndex
      : sourceCanvasIndices[0]

    // 更新活跃音频源记录
    activeAudioSource.value[source.id] = shouldPlayAudioIndex

    // 🎯 修复：使用 allVideos 数组处理画布中的视频（跳过第一个，因为第一个是预览区域的）
    const canvasVideos = allVideos.length > 1 ? Array.from(allVideos).slice(1) : []

    // 遍历所有画布实例，设置正确的静音状态
    sourceCanvasIndices.forEach((canvasIndex, index) => {
      // 从 canvasVideos 数组中获取对应的视频元素
      const canvasVideo = canvasVideos[index]

      if (canvasVideo) {
        // 判断是否为应该播放音频的实例
        const isAudioInstance = canvasIndex === shouldPlayAudioIndex
        const shouldMute = !source.audioEnabled || !isAudioInstance

        canvasVideo.muted = shouldMute
        canvasVideo.volume = (source.volume || 100) / 100

        console.log(`[音频] ✅ 画布 ${canvasIndex} 视频 ${source.name}: muted=${canvasVideo.muted}, volume=${canvasVideo.volume}, 音频实例=${isAudioInstance}`)
      } else {
        console.log(`[音频] ⚠️ 无法找到画布 ${canvasIndex} 中的视频元素: ${source.name}`)
      }
    })

  } catch (error) {
    console.error('[音频] 更新音频状态失败:', error)
  }
}

// 🎯 全局音频检查 - 确保所有视频源的音频状态正确
const checkAllAudioStates = () => {
  try {
    console.log('[音频] 执行全局音频检查')

    // 获取所有独特的视频源（同时从 sourceStore 和 mediaStore 获取）
    const uniqueSources = new Set()
    Object.values(canvasSourceMap.value).forEach(sourceId => {
      // 先从 mediaStore 查找（本地视频源）
      const mediaSource = mediaStore.sources.get(sourceId)
      if (mediaSource) {
        uniqueSources.add(mediaSource)
      } else {
        // 再从 sourceStore 查找（其他类型源）
        const source = sourceStore.sources.find(s => s.id === sourceId)
        if (source) {
          uniqueSources.add(source)
        }
      }
    })

    // 对每个源执行音频状态更新
    uniqueSources.forEach(source => {
      updateSourceAudioState(source)
    })

    console.log('[音频] 全局音频检查完成')
  } catch (error) {
    console.error('[音频] 全局音频检查失败:', error)
  }
}

// 🎯 当画布源发生变化时，自动检查音频状态
const handleCanvasSourceChange = () => {
  // 延迟执行，确保DOM已更新
  setTimeout(checkAllAudioStates, 100)
}

// 处理本地视频音频变化（从音频面板）
const handleLocalVideoAudioChange = ({ enabled, volume, sourceId }) => {
  try {
    console.log('[音频面板] 本地视频音频变化:', { enabled, volume, sourceId })

    if (sourceId) {
      // 更新指定源的音频状态
      const source = sourceStore.sources.find(s => s.id === sourceId)
      if (source) {
        // 🎯 使用 sourceStore.updateSource 确保响应式更新
        sourceStore.updateSource(sourceId, { audioEnabled: enabled, volume })
        // 获取更新后的源对象
        const updatedSource = sourceStore.sources.find(s => s.id === sourceId)
        if (updatedSource) {
          updateSourceAudioState(updatedSource)
        }
      }
    } else {
      // 更新所有本地视频源的音频状态
      sourceStore.sources.forEach(source => {
        if (source.type === 'localVideo' || source.type === 'local-file') {
          sourceStore.updateSource(source.id, { audioEnabled: enabled, volume })
          const updatedSource = sourceStore.sources.find(s => s.id === source.id)
          if (updatedSource) {
            updateSourceAudioState(updatedSource)
          }
        }
      })
    }
  } catch (error) {
    console.error('[音频面板] 处理本地视频音频变化失败:', error)
  }
}

// 处理系统音频变化（从音频面板）
const handleSystemAudioChange = ({ enabled, volume }) => {
  try {
    console.log('[音频面板] 系统音频变化:', { enabled, volume })

    // 更新所有非麦克风源的音频状态
    sourceStore.sources.forEach(source => {
      if (source.type !== 'microphone') {
        source.audioEnabled = enabled
        source.volume = volume
        updateSourceAudioState(source)
      }
    })
  } catch (error) {
    console.error('[音频面板] 处理系统音频变化失败:', error)
  }
}

// 麦克风设备切换
const handleMicrophoneChange = ({ deviceId, volume }) => {
  try {
    console.log('[TeacherWindow] 麦克风设备切换:', deviceId, '音量:', volume)

    // 更新录制配置中的麦克风设备
    if (recordingConfig) {
      recordingConfig.microphoneDeviceId = deviceId
    }

    // 更新全局录制中的音频源
    if (globalRecording?.audioSources?.microphone) {
      globalRecording.audioSources.microphone.deviceId = deviceId
      globalRecording.audioSources.microphone.volume = volume / 100
    }
  } catch (error) {
    console.error('[TeacherWindow] 麦克风设备切换失败:', error)
  }
}

// 扬声器设备切换
const handleSpeakerChange = ({ deviceId, volume }) => {
  try {
    console.log('[TeacherWindow] 扬声器设备切换:', deviceId, '音量:', volume)

    // 更新全局扬声器音量
    const mediaElements = document.querySelectorAll('audio, video')
    mediaElements.forEach(media => {
      if (!media.closest('.preview-area')) {
        media.volume = volume / 100
      }
    })
  } catch (error) {
    console.error('[TeacherWindow] 扬声器设备切换失败:', error)
  }
}

// 监听全局音频控制选项变化
watch(enableAudioMonitor, (enabled) => {
  console.log('[音频] 监听模式:', enabled ? '已启用' : '已禁用')
})

watch(enableTerminalMute, (enabled) => {
  console.log('[音频] 终端静音:', enabled ? '已启用' : '已禁用')
})

watch(enableAudioNoiseReduction, (enabled) => {
  console.log('[音频] 音频降噪:', enabled ? '已启用' : '已禁用')
})

// 获取分析类型标签
const getAnalysisTypeTag = (type) => {
  const tags = {
    '专注度': 'success',
    '情绪': 'warning',
    '行为': 'info'
  }
  return tags[type] || 'info'
}

// ============================================
// 设置对话框相关方法
// ============================================

// 选择录制路径
const selectRecordingPath = async () => {
  try {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      directory: true,
      multiple: false,
      title: '选择录像文件存放位置'
    })
    if (selected) {
      settings.value.recordingPath = selected
      ElMessage.success('已选择: ' + selected)
    }
  } catch (error) {
    if (error !== 'cancel') {
      console.error('[TeacherWindow] 选择路径失败:', error)
      ElMessage.error('选择路径失败')
    }
  }
}


// ============================================
// 学生管理相关方法
// ============================================

const addStudent = async () => {
  try {
    const { ElMessageBox } = await import('element-plus')
    const { value: name } = await ElMessageBox.prompt('请输入学生姓名', '添加学生', {
      confirmButtonText: '确定',
      cancelButtonText: '取消',
      inputPattern: /.+/,
      inputErrorMessage: '姓名不能为空'
    })

    const studentId = `student_${Date.now()}`
    const success = studentStore.addStudent({
      id: studentId,
      name: name.trim(),
      online: true,
      handRaised: false,
      remoteDesktopEnabled: false,
      cameraEnabled: false,
      audioEnabled: false
    })

    if (success) {
      ElMessage.success(`已添加学生: ${name.trim()}`)
    } else {
      ElMessage.warning('添加学生失败：学生可能已存在')
    }
  } catch (error) {
    if (error !== 'cancel' && error?.toString() !== 'cancel') {
      console.error('[TeacherWindow] 添加学生失败:', error)
      ElMessage.error('添加学生失败')
    }
  }
}

const answerHand = (student) => {
  student.handRaised = false
  ElMessage.success(`已回应 ${student.name} 的举手`)
}

const viewDetail = async (student) => {
  try {
    const { ElMessageBox } = await import('element-plus')
    ElMessageBox.alert(
      `姓名: ${student.name}\nID: ${student.id}\n状态: ${student.online ? '在线' : '离线'}\n${student.handRaised ? '正在举手' : ''}`,
      '学生详情',
      { confirmButtonText: '关闭' }
    )
  } catch (error) {
    console.error('[TeacherWindow] 查看学生详情失败:', error)
  }
}

const kickStudent = async (student) => {
  try {
    const { ElMessageBox } = await import('element-plus')
    await ElMessageBox.confirm(
      `确定要移除学生 ${student.name} 吗？`,
      '移除学生',
      { confirmButtonText: '确定', cancelButtonText: '取消', type: 'warning' }
    )
    studentStore.removeStudent(student.id)
    ElMessage.success(`已移除 ${student.name}`)
  } catch (error) {
    if (error !== 'cancel' && error?.toString() !== 'cancel') {
      console.error('[TeacherWindow] 移除学生失败:', error)
      ElMessage.error('移除学生失败')
    }
  }
}

// ============================================
// 任务管理相关方法
// ============================================

const addTask = async () => {
  try {
    const { ElMessageBox } = await import('element-plus')
    const { value: taskName } = await ElMessageBox.prompt('请输入任务名称', '发布任务', {
      confirmButtonText: '发布',
      cancelButtonText: '取消',
      inputPattern: /.+/,
      inputErrorMessage: '任务名称不能为空'
    })

    taskStore.addTask({
      name: taskName.trim(),
      type: '练习',
      status: 'published'
    })

    ElMessage.success(`已发布任务: ${taskName.trim()}`)
  } catch (error) {
    if (error !== 'cancel' && error?.toString() !== 'cancel') {
      console.error('[TeacherWindow] 发布任务失败:', error)
      ElMessage.error('发布任务失败')
    }
  }
}

const viewTaskDetail = async (task) => {
  try {
    const { ElMessageBox } = await import('element-plus')
    ElMessageBox.alert(
      `任务名称: ${task.name || task.title}\n类型: ${task.type || '未分类'}\n状态: ${task.status || '未知'}\n截止时间: ${task.deadline || '无'}`,
      '任务详情',
      { confirmButtonText: '关闭' }
    )
  } catch (error) {
    console.error('[TeacherWindow] 查看任务详情失败:', error)
  }
}

// ============================================
// 实训管理相关方法
// ============================================

const startTraining = async () => {
  try {
    const { ElMessageBox } = await import('element-plus')
    await ElMessageBox.confirm(
      '确定要开始实训吗？开始后学生将收到实训通知。',
      '开始实训',
      {
        confirmButtonText: '开始实训',
        cancelButtonText: '取消',
        type: 'info'
      }
    )

    // 发布实训任务到任务列表
    taskStore.addTask({
      name: `实训 ${new Date().toLocaleDateString()}`,
      type: '实训',
      status: 'published'
    })

    ElMessage.success('实训已开始，学生已收到通知')
  } catch (error) {
    if (error !== 'cancel' && error?.toString() !== 'cancel') {
      console.error('[TeacherWindow] 开始实训失败:', error)
      ElMessage.error('开始实训失败')
    }
  }
}

const viewTraining = async (training) => {
  try {
    const { ElMessageBox } = await import('element-plus')
    ElMessageBox.alert(
      `实训名称: ${training.name || training.title}\n状态: ${training.status || '未知'}\n${training.description || ''}`,
      '实训详情',
      { confirmButtonText: '关闭' }
    )
  } catch (error) {
    console.error('[TeacherWindow] 查看实训详情失败:', error)
  }
}

const submitTraining = async (training) => {
  try {
    const { ElMessageBox } = await import('element-plus')
    await ElMessageBox.confirm(
      `确定要提交实训 ${training.name || training.title} 吗？`,
      '提交实训',
      { confirmButtonText: '提交', cancelButtonText: '取消', type: 'info' }
    )
    trainingStore.updateTraining(training.id, { status: 'submitted', submittedAt: new Date().toISOString() })
    ElMessage.success(`已提交实训: ${training.name || training.title}`)
  } catch (error) {
    if (error !== 'cancel' && error?.toString() !== 'cancel') {
      console.error('[TeacherWindow] 提交实训失败:', error)
      ElMessage.error('提交实训失败')
    }
  }
}

// ============================================
// 视觉分析相关方法
// ============================================

const isAnalyzing = ref(false)

// 检测模式状态
const detectionMode = ref('online')
const networkStatus = ref(navigator.onLine)

// 监听网络状态变化
window.addEventListener('online', () => {
  networkStatus.value = true
  ElMessage.success('网络已连接')
})
window.addEventListener('offline', () => {
  networkStatus.value = false
  ElMessage.warning('网络已断开，将使用本地模式')
})

// 预加载 YOLO 模型
const preloadYolo = async () => {
  try {
    ElMessage.info('正在加载 YOLO 模型，请稍候...')
    const success = await visionStore.preloadYoloModel()
    updateDetectionMode()

    if (success) {
      ElMessage.success('YOLO 模型加载完成，当前模式: ' + getDetectionModeText.value.icon + ' ' + getDetectionModeText.value.text)
    } else {
      ElMessage.error('YOLO 模型加载失败')
    }
    return success
  } catch (error) {
    console.error('[TeacherWindow] YOLO 预加载失败:', error)
    ElMessage.error('YOLO 模型加载失败: ' + error.message)
    return false
  }
}

// 开始视觉分析
const startAnalysis = async () => {
  if (isAnalyzing.value) {
    ElMessage.warning('分析正在进行中')
    return
  }

  try {
    // 预加载 YOLO 模型
    const loaded = await preloadYolo()
    if (!loaded) {
      return
    }

    // 设置检测阈值
    visionStore.setConfig({ yoloThreshold: 0.6 })

    // 获取视频元素
    const videoElement = playbackVideoRef.value
    if (!videoElement) {
      ElMessage.error('未找到视频元素')
      return
    }

    // 开始分析
    isAnalyzing.value = true
    ElMessage.success('视觉分析已开始')

    // 持续分析视频帧
    const analyzeLoop = async () => {
      if (!isAnalyzing.value) {return}

      try {
        const canvas = document.createElement('canvas')
        canvas.width = videoElement.videoWidth || 640
        canvas.height = videoElement.videoHeight || 480
        const ctx = canvas.getContext('2d')

        if (videoElement.readyState >= 2) {
          ctx.drawImage(videoElement, 0, 0, canvas.width, canvas.height)
          await visionStore.analyzeFrame(canvas)
        }
      } catch (error) {
        console.error('[TeacherWindow] 帧分析失败:', error)
      }

      // 每 500ms 分析一次
      if (isAnalyzing.value) {
        setTimeout(analyzeLoop, 500)
      }
    }

    analyzeLoop()
  } catch (error) {
    console.error('[TeacherWindow] 启动分析失败:', error)
    ElMessage.error('启动分析失败: ' + error.message)
    isAnalyzing.value = false
  }
}

// 停止视觉分析
const stopAnalysis = () => {
  isAnalyzing.value = false
  visionStore.stopAnalysis()
  ElMessage.info('视觉分析已停止')
}

// 更新检测模式状态
const updateDetectionMode = () => {
  detectionMode.value = visionStore.detectionMode || 'online'
  networkStatus.value = visionStore.isOnline !== undefined ? visionStore.isOnline : navigator.onLine
}


// 获取检测模式显示文本
const getDetectionModeText = computed(() => {
  const modeMap = {
    online: { text: '在线模式', icon: '🌐', color: '#67C23A' },
    local: { text: '本地模式', icon: '💾', color: '#409EFF' },
    fallback: { text: '降级模式', icon: '⚠️', color: '#E6A23C' }
  }
  return modeMap[detectionMode.value] || modeMap.online
})

// 获取网络状态显示文本
const getNetworkStatusText = computed(() => {
  return networkStatus.value ? { text: '在线', icon: '📶', color: '#67C23A' } : { text: '离线', icon: '📵', color: '#909399' }
})

// ============================================
// 服务管理相关方法
// ============================================
// 服务状态监控已移至服务端


// ============================================
// 直播相关方法
// ============================================

// 开始直播 - 直接启动画布直播推流（复用 SidePanel 的推流逻辑）
const startLive = async () => {
  try {
    await handleStartStream()
  } catch (error) {
    console.error('[TeacherWindow] 开始直播失败:', error)
    ElMessage.error('开始直播失败')
  }
}

// 停止直播 - 调用后端停止推流（复用 SidePanel 的停止逻辑）
const stopLive = async () => {
  try {
    await handleStopStream()
  } catch (error) {
    console.error('[TeacherWindow] 停止直播失败:', error)
    ElMessage.error('停止直播失败')
  }
}

// ============================================
// 举手相关方法
// ============================================

// 计算属性：是否有学生举手
const anyHandRaised = computed(() => {
  return students.value.some(s => s.handRaised)
})

// 计算属性：第一个举手的学生姓名
const firstHandRaisedStudentName = computed(() => {
  const student = students.value.find(s => s.handRaised)
  return student ? student.name : ''
})


// 获取网络质量标签
const getNetworkQualityTag = (quality) => {
  const tags = {
    good: 'success',
    fair: 'warning',
    poor: 'danger',
    unknown: 'info'
  }
  return tags[quality] || 'info'
}

// 获取网络质量标签文字
const getNetworkQualityLabel = (quality) => {
  const labels = {
    good: '良好',
    fair: '一般',
    poor: '较差',
    unknown: '未知'
  }
  return labels[quality] || '未知'
}

// 获取源类型标签
const getSourceTypeTag = (type) => {
  const tags = {
    camera: 'success',
    local: '',
    screen: 'warning',
    network: 'info'
  }
  return tags[type] || 'info'
}

// 获取源类型标签文字
const getSourceTypeLabel = (type) => {
  const labels = {
    camera: '摄像头',
    local: '本地视频',
    screen: '屏幕共享',
    network: '网络流'
  }
  return labels[type] || type
}

// ============================================
// 布局相关功能
// ============================================

// 布局索引到格子数量的映射
const layoutCellMap = {
  1: { cols: 1, rows: 1 },
  2: { cols: 2, rows: 1 },
  3: { cols: 2, rows: 2, custom: true }, // 3分屏特殊
  4: { cols: 2, rows: 2 },
  5: { cols: 3, rows: 2 }, // 6分屏
  7: { cols: 3, rows: 3 }, // 9分屏
  10: { cols: 4, rows: 4 }, // 16分屏
  11: { cols: 5, rows: 5 }, // 25分屏
  12: { cols: 6, rows: 6 }, // 36分屏
  13: { cols: 7, rows: 7 }, // 49分屏
  14: { cols: 4, rows: 4, special: true }, // 特殊布局1
  15: { cols: 4, rows: 4, special: true }, // 特殊布局2
  16: { cols: 4, rows: 4, special: true }, // 特殊布局3
  17: { cols: 4, rows: 4, special: true }, // 特殊布局4
  18: { free: true } // 自由布局
}

// 计算网格样式
const gridStyle = computed(() => {
  const layout = currentLayout.value

  // 自由布局
  if (layout === 18) {
    return {
      display: 'block',
      position: 'relative'
    }
  }

  const config = layoutCellMap[layout]
  if (!config) {
    // 默认返回1分屏
    return {
      'grid-template-columns': '1fr',
      'grid-template-rows': '1fr'
    }
  }

  // 特殊布局（14-17）：使用 CSS 中定义的 grid-template-areas
  if (config.special) {
    // 特殊布局的样式已在 VideoGrid.vue 的 CSS 中定义
    // 这里返回空对象，让 CSS 完全控制布局
    return {}
  }

  // 3分屏特殊处理
  if (config.custom) {
    return {
      'grid-template-columns': '1fr 1fr',
      'grid-template-rows': '1fr 1fr'
    }
  }

  // 标准网格
  return {
    'grid-template-columns': `repeat(${config.cols}, 1fr)`,
    'grid-template-rows': `repeat(${config.rows}, 1fr)`
  }
})

// 格式化预览时间
// 格式化时间
const formatTime = (seconds) => {
  const hours = Math.floor(seconds / 3600)
  const minutes = Math.floor((seconds % 3600) / 60)
  const secs = Math.floor(seconds % 60)
  return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
}

// 格式化预览时间（针对源对象）
const formatPreviewTime = (source) => {
  if (!source.previewProgress) {return '00:00:00'}
  return formatTime(source.previewProgress.currentTime)
}

// 字幕统计计算属性
const totalSubtitleCount = computed(() => {
  return generatedSubtitles.value.reduce((total, videoSub) => {
    return total + (videoSub.subtitles?.length || 0)
  }, 0)
})

const avgSubtitleCount = computed(() => {
  const videoCount = generatedSubtitles.value.length
  if (videoCount === 0) {return 0}
  return Math.round(totalSubtitleCount.value / videoCount)
})

const totalDuration = computed(() => {
  let totalSeconds = 0
  generatedSubtitles.value.forEach(videoSub => {
    if (videoSub.subtitles && videoSub.subtitles.length > 0) {
      const lastSub = videoSub.subtitles[videoSub.subtitles.length - 1]
      totalSeconds += parseTimeToSeconds(lastSub.endTime)
    }
  })
  return formatTime(totalSeconds)
})

// 将时间字符串转换为秒数
const parseTimeToSeconds = (timeStr) => {
  const match = timeStr.match(/(\d{2}):(\d{2}):(\d{2}),(\d{3})/)
  if (!match) {return 0}
  const [, hours, minutes, seconds, milliseconds] = match
  return parseInt(hours) * 3600 + parseInt(minutes) * 60 + parseInt(seconds) + parseInt(milliseconds) / 1000
}

// 获取画布对应的源 ID
const getCanvasSourceId = (index) => {
  return canvasSourceMap.value[index] || null
}

// 获取画布对应的视频源
const getCanvasVideoSource = (index) => {
  const sourceId = getCanvasSourceId(index)
  if (!sourceId) {return null}
  return videoPreviews.value.find(s => s.id === sourceId)
}

// 检查画布是否在当前布局中隐藏
const isHiddenInLayout = (index) => {
  const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
  return !visibleIndices.includes(index)
}

// 获取网络质量
const getNetworkQuality = (index) => {
  const quality = networkQuality.value?.[index]
  if (!quality || quality.quality === 'unknown') {
    return 'unknown'
  }
  return quality.quality || 'unknown'
}

// 获取源类型图标
const getSourceTypeIcon = (type) => {
  const icons = {
    camera: '📷',
    localVideo: '🎬',
    screen: '🖥️',
    network: '🌐',
    usb: '📹'
  }
  return icons[type] || '📺'
}

// ============================================
// 录制文件管理功能
// ============================================

// 播放录制文件
const playRecording = async (recording) => {
  try {
    console.log('[TeacherWindow] 播放录制:', recording)
    // 统一走 handleOpenPlayback：内部会把绝对路径转成 asset URL 并传给回放对话框
    await handleOpenPlayback(recording.url || recording.filePath || recording.path)
  } catch (error) {
    console.error('[TeacherWindow] 播放录制文件失败:', error)
    ElMessage.error('播放失败')
  }
}

// 导出录制文件
const exportRecording = async (recording) => {
  try {
    console.log('[TeacherWindow] 导出录制:', recording)

    const { ElMessageBox } = await import('element-plus')
    await ElMessageBox.confirm(
      `确定导出录制文件 "${recording.name}" 吗？`,
      '导出确认',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'info'
      }
    )

    if (recording.path) {
      const link = document.createElement('a')
      link.href = recording.path
      link.download = recording.name
      link.click()
    }

    if (recording.url) {
      const response = await fetch(recording.url)
      const blob = await response.blob()
      const url = URL.createObjectURL(blob)

      const link = document.createElement('a')
      link.href = url
      link.download = recording.name
      link.click()

      URL.revokeObjectURL(url)
    }

    ElMessage.success('导出成功')
  } catch (error) {
    if (error !== 'cancel') {
      console.error('[TeacherWindow] 导出失败:', error)
      ElMessage.error('导出失败: ' + error.message)
    }
  }
}

// 删除录制文件
const deleteRecording = async (recording) => {
  try {
    console.log('[TeacherWindow] 删除录制:', recording)

    const { ElMessageBox } = await import('element-plus')
    await ElMessageBox.confirm(
      `确定删除录制文件 "${recording.name}" 吗？ 此操作不可恢复。`,
      '删除确认',
      {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        type: 'warning'
      }
    )

    if (typeof deleteRecordingFromComposable === 'function') {
      await deleteRecordingFromComposable(recording)
    } else {
      const index = recordings.value.findIndex(r => r.id === recording.id)
      if (index !== -1) {
        recordings.value.splice(index, 1)
      }
    }

    ElMessage.success('删除成功')
  } catch (error) {
    if (error !== 'cancel') {
      console.error('[TeacherWindow] 删除失败:', error)
      ElMessage.error('删除失败: ' + error.message)
    }
  }
}

// 加载录制文件列表
const loadRecordings = async () => {
  try {
    console.log('[TeacherWindow] 加载录制列表')
    if (typeof loadRecordingsFromComposable === 'function') {
      await loadRecordingsFromComposable()
    } else {
      ElMessage.warning('加载录制列表功能不可用')
    }
  } catch (error) {
    console.error('[TeacherWindow] 加载录制列表失败:', error)
    ElMessage.error('加载录制列表失败: ' + error.message)
  }
}

// 获取过滤后的录制文件
const filteredRecordings = computed(() => {
  if (!recordingFilter.value || recordingFilter.value === 'all') {
    return recordings.value
  }
  return recordings.value.filter(r => r.type === recordingFilter.value)
})

// ============================================
// 多机位和 VR 录制处理函数
// ============================================

// 多机位切换摄像头
const handleMulticamSwitchCamera = async (cameraIndex) => {
  try {
    console.log('[TeacherWindow] 切换多机位摄像头:', cameraIndex)

    if (typeof switchCamera === 'function') {
      await switchCamera(multicamSessionId.value, cameraIndex)
      console.log('[TeacherWindow] 已切换到摄像头', cameraIndex)
    } else {
      ElMessage.warning('多机位切换功能不可用')
    }
  } catch (error) {
    console.error('[TeacherWindow] 切换摄像头失败', error)
    ElMessage.error('切换摄像头失败')
  }
}


// ============================================
// 事件处理
// ============================================

// 处理面板切换
const handleSwitchPanel = (e) => {
  const tab = e.detail?.tab
  console.log('[TeacherWindow] 切换面板:', tab)
  if (tab && typeof tab === 'string') {
    activeTab.value = tab
  }
}

// 处理举手接受
const handleHandRaiseAccept = (notification) => {
  console.log('[TeacherWindow] 接受举手:', notification?.studentName || notification?.id)
  try {
    // 从通知列表中移除该通知
    const index = handRaiseNotifications.value.findIndex(n => n.id === notification?.id)
    if (index !== -1) {
      handRaiseNotifications.value.splice(index, 1)
    }
    // 标记学生为已回应
    if (notification?.studentId) {
      const student = studentStore.students.find(s => s.id === notification.studentId)
      if (student) {
        student.handRaised = false
        student.responded = true
      }
    }
    ElMessage.success(`已接受 ${notification?.studentName || '学生'} 的举手`)
  } catch (error) {
    console.error('[TeacherWindow] 处理举手接受失败:', error)
  }
}

// 处理举手拒绝
const handleHandRaiseReject = (notification) => {
  console.log('[TeacherWindow] 拒绝举手:', notification?.studentName || notification?.id)
  try {
    // 从通知列表中移除该通知
    const index = handRaiseNotifications.value.findIndex(n => n.id === notification?.id)
    if (index !== -1) {
      handRaiseNotifications.value.splice(index, 1)
    }
    // 标记学生举手已被拒绝
    if (notification?.studentId) {
      const student = studentStore.students.find(s => s.id === notification.studentId)
      if (student) {
        student.handRaised = false
      }
    }
    ElMessage.info(`已拒绝 ${notification?.studentName || '学生'} 的举手`)
  } catch (error) {
    console.error('[TeacherWindow] 处理举手拒绝失败:', error)
  }
}

// 处理标注开始
const handleAnnotationStart = () => {
  console.debug('[TeacherWindow] 标注开始')
}

// 处理标注结束
const handleAnnotationEnd = () => {
  console.debug('[TeacherWindow] 标注结束')
}

// 处理关闭通知
const handleCloseNotification = (notificationId) => {
  console.log('关闭通知:', notificationId)
  // 从通知列表中移除指定通知
  const index = handRaiseNotifications.value.findIndex(n => n.id === notificationId)
  if (index !== -1) {
    handRaiseNotifications.value.splice(index, 1)
  }
}

// 导出字幕
const handleExportSubtitles = async () => {
  try {
    console.log('[TeacherWindow] 导出全部字幕')
    await exportAllSubtitles()
  } catch (error) {
    console.error('[TeacherWindow] 导出字幕失败:', error)
  }
}

// 导入字幕
const handleImportSubtitles = async () => {
  try {
    console.log('[TeacherWindow] 导入字幕')
    await importSubtitles()
  } catch (error) {
    console.error('[TeacherWindow] 导入字幕失败:', error)
  }
}

// 清除字幕
const handleClearSubtitles = () => {
  try {
    console.log('[TeacherWindow] 清除全部字幕')
    clearAllSubtitles()
  } catch (error) {
    console.error('[TeacherWindow] 清除字幕失败:', error)
  }
}

// 处理多机位录制开始
const handleMulticamStart = async ({ config, outputConfig }) => {
  console.log('多机位录制开始', config, outputConfig)
  try {
    await startMulticamRecording(config, outputConfig)
  } catch (error) {
    console.error('启动多机位录制失败', error)
  }
}

// 处理屏幕共享开始
const handleScreenShareStart = async ({ type, stream }) => {
  console.log('[TeacherWindow] 屏幕共享开始:', type)
  try {
    // 如果对话框已经获取了 stream，直接使用它
    if (stream) {
      screenShareStream.value = stream
      const screenShareSource = {
        id: `screen_share_${Date.now()}`,
        name: `屏幕共享 - ${type === 'screen' ? '整个屏幕' : type === 'window' ? '窗口' : '标签页'}`,
        type: 'screen',
        stream: stream,
        status: 'online',
        audioEnabled: true,
        volume: 100
      }
      addVideoSource(screenShareSource)
      screenShareSourceId.value = screenShareSource.id
      ElMessage.success('屏幕共享已启动')
      showScreenShareDialog.value = false

      stream.getVideoTracks()[0].onended = () => {
        stopScreenShare()
      }
    } else {
      // 对话框未获取 stream，使用 startScreenShare 函数
      await startScreenShare(type)
    }
  } catch (error) {
    console.error('[TeacherWindow] 启动屏幕共享失败:', error)
    ElMessage.error('启动屏幕共享失败: ' + error.message)
  }
}

// 处理视频转字幕开始
const handleVideoToSubtitleStart = async ({ video, language, model }) => {
  console.log('[TeacherWindow] 视频转字幕开始:', video?.name, language, model)
  try {
    if (video?.element) {
      await videoToSubtitleService.startVideoSubtitle(video.element, {
        language,
        modelType: model || 'tiny'
      })
    } else if (video?.path) {
      await videoToSubtitleService.startVideoSubtitle(video.path, {
        language,
        modelType: model || 'tiny'
      })
    } else {
      ElMessage.warning('无法获取视频源')
    }
  } catch (error) {
    console.error('[TeacherWindow] 视频转字幕失败:', error)
    ElMessage.error('视频转字幕失败: ' + error.message)
  }
}

// 处理视频转字幕停止
const handleVideoToSubtitleStop = async () => {
  console.log('[TeacherWindow] 视频转字幕停止')
  try {
    await videoToSubtitleService.stopVideoSubtitle()
    ElMessage.info('视频转字幕已停止')
  } catch (error) {
    console.error('[TeacherWindow] 停止视频转字幕失败:', error)
    ElMessage.error('停止失败: ' + error.message)
  }
}

// 处理编辑字幕（从 SubtitleManagerDialog 触发）
const handleEditSubtitle = ({ videoIndex, subtitleIndex }) => {
  console.log('[TeacherWindow] 编辑字幕:', videoIndex, subtitleIndex)
  editSubtitle(videoIndex, subtitleIndex)
}

// 处理删除字幕（从 SubtitleManagerDialog 触发）
const handleDeleteSubtitle = ({ videoIndex, subtitleIndex }) => {
  console.log('[TeacherWindow] 删除字幕:', videoIndex, subtitleIndex)
  deleteSubtitle(videoIndex, subtitleIndex)
}

// 处理保存设置
const handleSaveSettings = async (newSettings) => {
  console.log('[TeacherWindow] 保存设置:', newSettings)
  try {
    if (newSettings) {
      // 合并新设置到当前设置
      Object.assign(settings, newSettings)

      // 🎯 同步录制模式到 recordingConfig（确保录制时使用正确的模式）
      if (newSettings.recordingMode !== undefined) {
        recordingConfig.recordingMode = newSettings.recordingMode;
        console.log('[TeacherWindow] 同步录制模式到 recordingConfig:', newSettings.recordingMode);
      }
      if (newSettings.frameRecordingQuality !== undefined) {
        recordingConfig.frameRecordingQuality = newSettings.frameRecordingQuality;
        console.log('[TeacherWindow] 同步帧录制质量到 recordingConfig:', newSettings.frameRecordingQuality);
      }
      if (newSettings.videoBitrate !== undefined) {
        recordingConfig.videoBitrate = newSettings.videoBitrate > 0 ? newSettings.videoBitrate : null;
        console.log('[TeacherWindow] 同步视频码率到 recordingConfig:', recordingConfig.videoBitrate);
      }
    }
    await saveSettings()
    ElMessage.success('设置已保存')
  } catch (error) {
    console.error('[TeacherWindow] 保存设置失败:', error)
    ElMessage.error('保存设置失败: ' + error.message)
  }
}

// 处理重置设置
const handleResetSettings = async () => {
  console.log('[TeacherWindow] 重置设置')
  try {
    await resetSettings()
    ElMessage.success('设置已重置为默认值')
  } catch (error) {
    console.error('[TeacherWindow] 重置设置失败:', error)
    ElMessage.error('重置设置失败: ' + error.message)
  }
}

// 🎯 处理显示添加信号源对话框
const handleShowAddSourceDialog = async () => {
  console.log('[TeacherWindow] 接收到打开添加信号源对话框事件')
  console.log('[TeacherWindow] showAddSourceDialog 当前值:', showAddSourceDialog.value)

  // 先立即打开对话框，不阻塞
  showAddSourceDialog.value = true
  console.log('[TeacherWindow] showAddSourceDialog 设置后值:', showAddSourceDialog.value)

  // 异步加载采集设备列表（不阻塞对话框打开）
  loadCaptureDevices().catch(err => {
    console.error('[TeacherWindow] 加载采集设备失败:', err)
  })
}

/**
 * 加载采集设备列表
 */
const loadCaptureDevices = async () => {
  try {
    console.log('[采集设备] 开始加载设备列表...')
    const devices = await listCaptureDevices()

    // 过滤采集卡和高拍仪
    captureDevicesList.value = filterCaptureCards(devices)
    scannerDevicesList.value = filterDocumentScanners(devices)

    console.log('[采集设备] 加载完成:', {
      total: devices.length,
      captureCards: captureDevicesList.value.length,
      scanners: scannerDevicesList.value.length
    })
  } catch (error) {
    console.error('[采集设备] 加载失败:', error)
    ElMessage.warning('采集设备列表加载失败: ' + (error?.message || String(error)))
  }
}

// 加载本地摄像头设备
const loadLocalCameraDevices = async () => {
  try {
    console.log('[本地摄像头] 开始加载设备列表...')

    // 🎯 必须先请求摄像头权限，否则enumerateDevices返回的设备没有label
    try {
      console.log('[本地摄像头] 请求摄像头权限...')
      const stream = await navigator.mediaDevices.getUserMedia({ video: true })
      console.log('[本地摄像头] 摄像头权限已获取')

      // 立即停止测试流，释放设备
      stream.getTracks().forEach(track => track.stop())
      console.log('[本地摄像头] 测试流已停止')
    } catch (permError) {
      console.error('[本地摄像头] 权限请求失败:', permError)
      ElMessage.error('无法获取摄像头权限，请检查：\n1. 浏览器是否允许摄像头访问\n2. 系统设置中是否授予摄像头权限\n3. 是否有其他程序占用摄像头')
      localDevices.value = []
      return
    }

    // 获取设备列表（有权限后能获取到完整的label）
    const devices = await navigator.mediaDevices.enumerateDevices()
    console.log('[本地摄像头] 设备列表获取成功')

    // 获取所有视频输入设备
    const videoDevices = devices.filter(device => device.kind === 'videoinput')

    localDevices.value = videoDevices

    console.log('[本地摄像头] 加载完成:', videoDevices.length, '个设备')
    console.log('[本地摄像头] 设备列表:', videoDevices.map(d => ({ label: d.label, deviceId: d.deviceId })))

    if (videoDevices.length === 0) {
      console.warn('[本地摄像头] 未检测到摄像头设备')
      ElMessage.warning('未检测到USB摄像头设备，请检查：\n1. 摄像头是否正确连接\n2. 摄像头驱动是否已安装\n3. 是否有其他程序正在使用摄像头')
    } else {
      ElMessage.success(`成功加载 ${videoDevices.length} 个摄像头设备`)
    }
  } catch (error) {
    console.error('[本地摄像头] 加载失败:', error)
    ElMessage.error('本地摄像头设备列表加载失败: ' + error.message)
  }
}

// 处理VR录制开始
const handleVrStart = async ({ config }) => {
  console.log('[TeacherWindow] 开始VR录制:', config)
  try {
    const result = await startVrRecording(config)
    console.log('[TeacherWindow] VR录制已启动:', result)
    ElMessage.success('VR/360° 录制已开始')
  } catch (error) {
    console.error('[TeacherWindow] VR录制启动失败:', error)
    ElMessage.error('VR录制启动失败: ' + (error.message || error))
  }
}

// 处理虚拟抠像配置保存
const handleChromakeySave = (config) => {
  Object.assign(chromakeyConfig, config)

  if (config.mode === 'ai') {
    recordingConfig.enableChromakey = config.enabled
    recordingConfig.aiKeyingEnabled = config.enabled
    recordingConfig.aiKeyingModel = config.model
    recordingConfig.aiKeyingFps = config.fps
  } else {
    recordingConfig.enableChromakey = config.enabled
    recordingConfig.chromakeyColor = config.color
    recordingConfig.chromakeySimilarity = config.similarity
    recordingConfig.chromakeyBlend = config.blend
  }

  console.log('虚拟抠像配置已保存', chromakeyConfig)
}

const handleAiToggle = ({ enabled, model, fps }) => {
  console.log('[TeacherWindow] AI 抠像实时切换:', enabled, model, fps)
  recordingConfig.aiKeyingEnabled = enabled
  recordingConfig.aiKeyingModel = model
  recordingConfig.aiKeyingFps = fps
  // 通过 sourceStore 通知 LocalCameraContent 切换抠像
  sourceStore.triggerAiKeyingToggle({ enabled, model, fps })

  // 同时控制渲染引擎中的摄像头源
  if (renderEngineRef.value) {
    if (enabled) {
      renderEngineRef.value.enableAIKeying({ fps, model });
    } else {
      renderEngineRef.value.disableSegmentation();
    }
  }
}

const handleChromakeyToggle = ({ enabled, color, similarity, blend, background_image }) => {
  console.log('[TeacherWindow] 绿幕抠像实时切换:', enabled, color, similarity, blend, background_image)
  recordingConfig.enableChromakey = enabled
  recordingConfig.chromakeyColor = color
  recordingConfig.chromakeySimilarity = similarity
  recordingConfig.chromakeyBlend = blend
  // 通过 sourceStore 通知 LocalCameraContent 切换绿幕抠像
  sourceStore.triggerChromakeyToggle({ enabled, color, similarity, blend, background_image })

  // 同时控制渲染引擎中的摄像头源
  if (renderEngineRef.value) {
    if (enabled) {
      renderEngineRef.value.enableChromakey({ color, similarity, blend, background_image });
    } else {
      renderEngineRef.value.disableSegmentation();
    }
  }
}

// 处理 VirtualBackgroundDialog 应用配置（对话框内部已通过 sourceStore.triggerAiKeyingToggle/triggerChromakeyToggle 通知各组件）
const handleVirtualBackgroundApply = (config) => {
  console.log('[TeacherWindow] 虚拟背景配置已应用:', config)
  // 同步内部录制配置状态
  if (config.keying.mode === 'ai') {
    recordingConfig.aiKeyingEnabled = true
    recordingConfig.aiKeyingModel = config.keying.model
    recordingConfig.aiKeyingFps = config.keying.fps
  } else if (config.keying.mode === 'chroma') {
    recordingConfig.enableChromakey = true
  }
}

// ============================================
// 🆕 渲染引擎相关方法
// ============================================

// 渲染引擎就绪回调
const onRenderReady = () => {
  console.log('[TeacherWindow] 渲染引擎就绪')
  // 通知所有等待渲染引擎的组件
  isRenderReady.value = true
}

// 渲染引擎错误回调
const onRenderError = (e) => {
  console.error('[TeacherWindow] 渲染引擎错误:', e.error)
  isRenderReady.value = false
  ElMessage.error('渲染引擎错误: ' + (e.error?.message || e.error || '未知错误'))
}

// 数据源就绪回调
const onSourceReady = (e) => {
  console.log('[TeacherWindow] 数据源就绪:', e.sourceId)
  // 更新信号源流状态为已连接
  if (e.sourceId) {
    sourceStore.setSourceStreamStatus(e.sourceId, 'connected')
    sourceStore.updateSource(e.sourceId, { status: 'online' })
  }
}

// 数据源错误回调
const onSourceError = (e) => {
  console.error('[TeacherWindow] 数据源错误:', e.sourceId, e.error)
  if (e.sourceId) {
    sourceStore.setSourceStreamStatus(e.sourceId, 'disconnected')
    sourceStore.updateSource(e.sourceId, { status: 'offline' })
  }
}

// 渲染元素点击回调
const onRenderElementClick = (e) => {
  console.log('[TeacherWindow] 渲染元素点击:', e.element?.id)
  // 如果点击的是摄像头元素，选中该信号源
  if (e.element?.sourceId) {
    const source = sourceStore.sources.find(s => s.id === e.element.sourceId)
    if (source) {
      sourceStore.selectSource(source)
    }
  }
}

// 切换绘制模式
const toggleDrawingMode = () => {
  isDrawingMode.value = !isDrawingMode.value
  console.log('[TeacherWindow] 绘制模式:', isDrawingMode.value ? '开启' : '关闭')
}

// 截图
const captureScreen = () => {
  if (renderEngineRef.value) {
    const dataUrl = renderEngineRef.value.capture()
    if (dataUrl) {
      const link = document.createElement('a')
      link.download = `capture_${Date.now()}.png`
      link.href = dataUrl
      link.click()
    }
  }
}

// 切换渲染布局
const switchRenderLayout = () => {
  const layouts = ['single', 'grid-1x2', 'grid-2x2', 'grid-3x3', 'picture-in-picture']
  const currentIndex = layouts.indexOf(renderLayoutType.value)
  const nextIndex = (currentIndex + 1) % layouts.length
  renderLayoutType.value = layouts[nextIndex]
  console.log('[TeacherWindow] 切换渲染布局:', renderLayoutType.value)
}

// 添加视频源到渲染引擎
const addSourceToRender = (source) => {
  const exists = activeSources.value.find(s => s.id === source.id)
  if (!exists) {
    activeSources.value.push(source)
    console.log('[TeacherWindow] 添加视频源到渲染引擎:', source.name)
  }
}

// 从渲染引擎移除视频源
const removeSourceFromRender = (sourceId) => {
  activeSources.value = activeSources.value.filter(s => s.id !== sourceId)
  console.log('[TeacherWindow] 从渲染引擎移除视频源:', sourceId)
}

// 选择摄像头
const selectCamera = async (deviceId) => {
  selectedCameraId.value = deviceId
  console.log('[TeacherWindow] 选择摄像头:', deviceId)
}

// 切换渲染引擎模式
const toggleRenderEngine = () => {
  useRenderEngine.value = !useRenderEngine.value
  console.log('[TeacherWindow] 渲染引擎模式:', useRenderEngine.value ? '开启' : '关闭')

  // 如果开启渲染引擎，自动添加第一个摄像头源
  if (useRenderEngine.value && activeSources.value.length === 0) {
    const cameraSource = sourceStore.sources.find(s => s.type === 'camera' || s.type === 'usb')
    if (cameraSource) {
      addSourceToRender(cameraSource)
    }
  }
}

// ============================================
// 视频网格事件处理函数
// ============================================

// 双击视频格子 - 切换最大化显示
const handleDoubleClick = (index) => {
  console.log('[TeacherWindow] 双击视频格子:', index, '当前最大化状态:', isMaximized.value, maximizedIndex.value)

  // 🎯 关键修复：从画布映射中获取信号源，而不是预览列表
  // canvasSourceMap 使用 1-based 索引
  const sourceId = canvasSourceMap.value[index]

  if (!sourceId) {
    console.log('[TeacherWindow] 格子没有视频源，不处理双击')
    ElMessage.warning('请先拖拽信号源到该格子')
    return
  }

  // 🎯 状态机逻辑：切换最大化状态
  // maximizedIndex === index 时还原（设置为 null），否则最大化到该索引
  if (isMaximized.value && maximizedIndex.value === index) {
    // 如果当前已经是最大化且点击的是同一个格子，则取消最大化
    isMaximized.value = false
    maximizedIndex.value = null // 使用 null 保持状态一致
    console.log('[TeacherWindow] 取消最大化')
  } else {
    // 否则设置为最大化
    isMaximized.value = true
    maximizedIndex.value = index
    console.log('[TeacherWindow] 最大化格子:', index)
  }
}

// 录制状态变化
const handleRecordingChanged = (data) => {
  console.log('[TeacherWindow] 录制状态变化', data)

  try {
    if (data && data.index !== undefined) {
      const index = data.index
      const isRecording = data.isRecording

      if (isRecording) {
        if (currentRecordingSession.value) {
          currentRecordingSession.value.isRecording = true
          currentRecordingSession.value.startTime = currentRecordingSession.value.startTime || new Date()
        }
        console.log(`[TeacherWindow] 格子 ${index} 开始录制`)
      } else {
        const stillRecording = canvasRecordingStates.value && Object.values(canvasRecordingStates.value).some(
          state => state && state.recording
        )

        if (currentRecordingSession.value && !stillRecording) {
          currentRecordingSession.value.isRecording = false
          currentRecordingSession.value.startTime = null
        }

        console.log(`[TeacherWindow] 格子 ${index} 停止录制`)
      }
    }
  } catch (error) {
    console.error('[TeacherWindow] 处理录制状态变化失败', error)
  }
}

// 🎯 处理视频格子的拖拽放置（从预览栏拖拽）
const handleVideoDrop = (event, index) => {
  console.log('[TeacherWindow] 视频格子拖拽放置，索引:', index)

  try {
    // 优先尝试获取 JSON 格式的拖拽数据（支持从视频格子/画中画拖拽）
    const jsonData = event.dataTransfer.getData('application/json')

    // 如果是从视频格子拖拽过来的
    if (jsonData) {
      const parsed = JSON.parse(jsonData)
      if (parsed.type === 'canvas') {
        // 从其他视频格子拖拽 - 执行互换
        console.log(`[TeacherWindow] 从格子 ${parsed.index} 拖拽到格子 ${index}`)

        // 获取拖拽来源格子的源
        const sourceId = parsed.sourceId
        const targetSourceId = canvasSourceMap.value[index]

        // 🎯 使用对象展开触发响应式更新
        const newMap = { ...canvasSourceMap.value }

        // 互换两个格子的源
        newMap[parsed.index] = targetSourceId || null
        newMap[index] = sourceId

        canvasSourceMap.value = newMap

        // 查找源名称
        const sourceInfo = allSources.value.find(s => s.id === sourceId)
        const targetInfo = allSources.value.find(s => s.id === targetSourceId)

        ElMessage.success(`已互换 ${sourceInfo?.name || '视频'} 和 ${targetInfo?.name || '空位'}`)
        return
      }
    }

    // 获取信号源数据
    const sourceId = event.dataTransfer?.getData('sourceId')
    const sourceType = event.dataTransfer?.getData('sourceType')
    const sourceName = event.dataTransfer?.getData('sourceName')

    console.log('[TeacherWindow] 拖拽数据:', { sourceId, sourceType, sourceName })

    if (!sourceId) {
      console.warn('[TeacherWindow] 没有找到信号源ID')
      return
    }

    // 从 allSources 中查找信号源
    const source = allSources.value.find(s => s.id === sourceId)

    if (!source) {
      console.error('[TeacherWindow] 未找到信号源:', sourceId)
      ElMessage.error('未找到信号源')
      return
    }

    // 🎯 关键修复：直接调用 handleDrop 处理放置
    if (typeof handleDrop === 'function') {
      // 创建一个模拟的拖拽事件对象，包含必要的 dataTransfer 信息
      const mockEvent = {
        preventDefault: () => {},
        dataTransfer: {
          getData: (key) => {
            if (key === 'sourceId') {return sourceId;}
            if (key === 'sourceType') {return sourceType;}
            if (key === 'sourceName') {return sourceName;}
            if (key === 'application/json') {return JSON.stringify(source);}
            return '';
          }
        }
      };
      handleDrop(mockEvent, index)
    } else {
      console.error('[TeacherWindow] handleDrop 方法不存在')
      ElMessage.error('拖拽功能不可用')
    }
  } catch (error) {
    console.error('[TeacherWindow] 处理视频拖拽失败:', error)
    ElMessage.error('拖拽失败: ' + error.message)
  }
}

// 🎯 处理从预览栏拖拽事件开始
const handleDragStart = (source) => {
  console.log('[TeacherWindow] 预览栏拖拽开始:', source.name)
  // 设置当前选中的信号源，供放置时使用
  // useSourceDrag 会处理实际拖拽逻辑
}

// 🎯 处理从预览栏拖拽事件结束
const handleDragEnd = () => {
  console.log('[TeacherWindow] 预览栏拖拽结束')
  // 清理拖拽状态
}

// 🎯 处理鼠标按下事件（用于自定义拖拽）
const processMouseDown = (event, source, isFromPreview = true) => {
  console.log('[TeacherWindow] 鼠标按下预览源:', source.name, 'fromPreview:', isFromPreview)

  // 🎯 调用 useSourceDrag 的 handleMouseDown 方法处理实际拖拽
  if (typeof handleMouseDown === 'function') {
    handleMouseDown(source, event, isFromPreview)
  } else {
    console.error('[TeacherWindow] handleMouseDown 方法不存在')
  }
}

// 🎯 处理触摸开始事件（用于触控设备拖拽）
const processTouchStart = (event, source) => {
  console.log('[TeacherWindow] 触摸开始预览源:', source.name)

  // 🎯 调用 useSourceDrag 的 onTouchStart 方法处理触摸拖拽
  if (typeof onTouchStart === 'function') {
    onTouchStart(event, source)
  } else {
    console.error('[TeacherWindow] onTouchStart 方法不存在')
  }
}

// ============================================
// 本地状态定义 (非 Composable 管理的)
// ============================================

// 🎯 注意：handRaiseNotification 已废弃，使用 handRaiseNotifications 数组替代
// const handRaiseNotification = ref({
//   show: false,
//   studentName: ''
// })

// ============================================
// 新增功能的事件处理函数
// ============================================
const handleOpenPlayback = async (videoPathOrUrl) => {
  try {
    // 传进来的可能是绝对路径（E:\视频录制\xxx.mp4）或已经是 URL，
    // 统一转成 asset 协议 URL，否则 <video> 会按相对 http 路径请求而 404（黑屏 0:00）
    const url = await toPlayableUrl(videoPathOrUrl)
    playbackVideoPath.value = videoPathOrUrl || ''
    playbackVideoUrl.value = url
    showPlaybackDialog.value = true
    console.log('[TeacherWindow] 打开回放:', videoPathOrUrl, '->', url)
  } catch (error) {
    console.error('[TeacherWindow] 打开回放失败:', error)
    ElMessage.error('打开回放失败')
  }
}

// 显示网络质量详情
const handleShowNetworkDetail = (detail) => {
  currentNetworkDetail.value = detail
  showNetworkDetailDialog.value = true
}

// 🎯 切换最大化状态（处理来自 VideoSection 的事件）
const handleToggleMaximize = (index) => {
  console.log('[TeacherWindow] 切换最大化状态, index:', index, '当前:', isMaximized.value, maximizedIndex.value)

  // 状态机逻辑：切换最大化状态
  if (isMaximized.value) {
    // 当前已最大化
    if (maximizedIndex.value === index) {
      // 双击同一个格子：退出最大化
      console.log('[TeacherWindow] 退出全屏模式')
      isMaximized.value = false
      maximizedIndex.value = null
    } else {
      // 双击不同格子：切换到新的格子最大化
      console.log('[TeacherWindow] 切换到格子', index, '全屏')
      maximizedIndex.value = index
    }
  } else {
    // 当前没有最大化：进入最大化模式
    console.log('[TeacherWindow] 进入全屏模式，格子:', index)
    isMaximized.value = true
    maximizedIndex.value = index
  }
}

// 打开重命名对话框
const handleOpenRenameSource = (source) => {
  renameSourceTarget.value = source
  showRenameSourceDialog.value = true
}


// 🎯 手机屏幕捕获功能
async function startMobileScreenCapture(source) {
  console.log('[TeacherWindow] 开始手机屏幕捕获:', source)

  try {
    // 根据连接方式选择不同的捕获方法
    if (source.connectionType === 'wifi') {
      // WiFi局域网连接 - 使用WebRTC或RTSP流
      return await captureMobileScreenViaWiFi(source)
    } else if (source.connectionType === 'usb') {
      // USB数据线连接 - 使用ADB或WebUSB
      return await captureMobileScreenViaUSB(source)
    } else if (source.connectionType === 'qrcode') {
      // 二维码扫码连接 - 通常也是基于WiFi的WebRTC
      return await captureMobileScreenViaQRCode(source)
    }
      throw new Error('不支持的连接方式: ' + source.connectionType)

  } catch (error) {
    console.error('[TeacherWindow] 手机屏幕捕获失败:', error)
    throw error
  }
}

// WiFi方式捕获手机屏幕
async function captureMobileScreenViaWiFi(source) {
  console.log('[TeacherWindow] 通过WiFi捕获手机屏幕:', source.deviceIp)

  try {
    // 调用后端API创建手机投屏流
    const { createMobileScreenStream } = await import('@/services/webRTCService')

    const streamMeta = await createMobileScreenStream(source.id, {
      connectionType: 'wifi',
      deviceIp: source.deviceIp,
      resolution: source.resolution || '1920x1080',
      framerate: source.fps || 30,
      enableAudio: true
    })

    console.log('[TeacherWindow] 手机投屏流创建成功:', streamMeta)

    // 创建一个video元素来播放流
    const videoElement = document.createElement('video')
    videoElement.src = streamMeta.wsFlvUrl || streamMeta.flvUrl || streamMeta.ws_flv_url || streamMeta.flv_url
    videoElement.autoplay = true
    videoElement.muted = false
    videoElement.playsInline = true

    // 等待视频加载
    await new Promise((resolve, reject) => {
      videoElement.onloadeddata = resolve
      videoElement.onerror = reject
      setTimeout(resolve, 3000) // 超时保护
    })

    // 从video元素创建MediaStream
    if (videoElement.captureStream) {
      const mediaStream = videoElement.captureStream()
      console.log('[TeacherWindow] 成功获取WiFi屏幕流')
      return mediaStream
    } else if (videoElement.mozCaptureStream) {
      const mediaStream = videoElement.mozCaptureStream()
      console.log('[TeacherWindow] 成功获取WiFi屏幕流 (Firefox)')
      return mediaStream
    }
      throw new Error('浏览器不支持captureStream API')

  } catch (err) {
    console.error('[TeacherWindow] WiFi屏幕捕获失败:', err)
    throw new Error('WiFi投屏失败: ' + err.message)
  }
}

// USB方式捕获手机屏幕
async function captureMobileScreenViaUSB(source) {
  console.log('[TeacherWindow] 通过USB捕获手机屏幕:', source.adbPort)

  try {
    // 调用后端API创建手机投屏流
    const { createMobileScreenStream } = await import('@/services/webRTCService')

    const streamMeta = await createMobileScreenStream(source.id, {
      connectionType: 'usb',
      adbPort: parseInt(source.adbPort) || 5555,
      resolution: source.resolution || '1920x1080',
      framerate: source.fps || 30,
      enableAudio: false // ADB屏幕捕获通常不包含音频
    })

    console.log('[TeacherWindow] USB手机投屏流创建成功:', streamMeta)

    // 创建一个video元素来播放流
    const videoElement = document.createElement('video')
    videoElement.src = streamMeta.wsFlvUrl || streamMeta.flvUrl || streamMeta.ws_flv_url || streamMeta.flv_url
    videoElement.autoplay = true
    videoElement.muted = true // USB模式可能没有音频
    videoElement.playsInline = true

    // 等待视频加载
    await new Promise((resolve, reject) => {
      videoElement.onloadeddata = resolve
      videoElement.onerror = reject
      setTimeout(resolve, 3000) // 超时保护
    })

    // 从 video元素创建MediaStream
    if (videoElement.captureStream) {
      const mediaStream = videoElement.captureStream()
      console.log('[TeacherWindow] 成功获取USB屏幕流')
      return mediaStream
    } else if (videoElement.mozCaptureStream) {
      const mediaStream = videoElement.mozCaptureStream()
      console.log('[TeacherWindow] 成功获取USB屏幕流 (Firefox)')
      return mediaStream
    }
      throw new Error('浏览器不支持captureStream API')

  } catch (err) {
    console.error('[TeacherWindow] USB屏幕捕获失败:', err)
    throw new Error('USB投屏失败，请确认ADB连接正常: ' + err.message)
  }
}

// 二维码方式捕获手机屏幕
async function captureMobileScreenViaQRCode(source) {
  console.log('[TeacherWindow] 通过二维码捕获手机屏幕')

  try {
    // 调用后端API创建手机投屏流
    const { createMobileScreenStream } = await import('@/services/webRTCService')

    const streamMeta = await createMobileScreenStream(source.id, {
      connectionType: 'qrcode',
      resolution: source.resolution || '1920x1080',
      framerate: source.fps || 30,
      enableAudio: true
    })

    console.log('[TeacherWindow] 二维码手机投屏流创建成功:', streamMeta)

    // 创建一个video元素来播放流
    const videoElement = document.createElement('video')
    videoElement.src = streamMeta.wsFlvUrl || streamMeta.flvUrl || streamMeta.ws_flv_url || streamMeta.flv_url
    videoElement.autoplay = true
    videoElement.muted = false
    videoElement.playsInline = true

    // 等待视频加载
    await new Promise((resolve, reject) => {
      videoElement.onloadeddata = resolve
      videoElement.onerror = reject
      setTimeout(resolve, 5000) // 二维码模式可能需要更长时间等待连接
    })

    // 从 video元素创建MediaStream
    if (videoElement.captureStream) {
      const mediaStream = videoElement.captureStream()
      console.log('[TeacherWindow] 成功获取二维码屏幕流')
      return mediaStream
    } else if (videoElement.mozCaptureStream) {
      const mediaStream = videoElement.mozCaptureStream()
      console.log('[TeacherWindow] 成功获取二维码屏幕流 (Firefox)')
      return mediaStream
    }
      throw new Error('浏览器不支持captureStream API')

  } catch (err) {
    console.error('[TeacherWindow] 二维码屏幕捕获失败:', err)
    throw new Error('二维码投屏失败，请确认手机已扫描并连接: ' + err.message)
  }
}

// 🎯 添加到预览区域
const handleAddToPreview = (source) => {
  console.log('[TeacherWindow] 添加到预览区域:', source.name, source.id)
  try {
    // 检查是否已经在预览条中
    const existsInPreviews = videoPreviews.value.find(s => s.id === source.id)
    if (existsInPreviews) {
      ElMessage.warning(`${source.name} 已在预览区域中`)
      return
    }

    console.log('[TeacherWindow] 步骤1: 更新 sourceStore 中的信号源状态')
    // 更新 sourceStore 中的信号源状态
    const updateResult = sourceStore.updateSource(source.id, { addedToPreview: true })
    console.log('[TeacherWindow] updateSource 结果:', updateResult)
    console.log('[TeacherWindow] sourcePreviewStatus 当前值:', sourceStore.sourcePreviewStatus[source.id])
    console.log('[TeacherWindow] previewSources 数量:', sourceStore.previewSources.length)

    console.log('[TeacherWindow] 步骤2: 将信号源添加到 videoPreviews 预览条')
    // 将信号源添加到 videoPreviews 预览条
    addVideoSource(source)
    console.log('[TeacherWindow] videoPreviews 数量:', videoPreviews.value.length)

    // 🎯 用户需求：摄像头先添加到预览区域，由用户手动拖曳到画布
    // 不自动映射到画布格子，保持用户控制
    ElMessage.success(`信号源 "${source.name}" 已添加到预览区域，可拖曳到画布格子`)
  } catch (error) {
    console.error('[TeacherWindow] 添加到预览失败:', error)
    ElMessage.error('添加到预览区域失败')
  }
}

// 🎯 从预览区域移除
const handleRemoveFromPreview = (sourceId) => {
  console.log('[TeacherWindow] 从预览区域移除:', sourceId)
  try {
    const source = allSources.value.find(s => s.id === sourceId)
    if (!source) {
      ElMessage.error('未找到信号源')
      return
    }

    // 从画布中移除
    const canvasIndex = Object.keys(canvasSourceMap.value).find(index =>
      canvasSourceMap.value[index] === sourceId
    )

    if (canvasIndex !== undefined) {
      // 🎯 注销从属视频同步
      unregisterSlaveVideo(parseInt(canvasIndex), sourceId)
      delete canvasSourceMap.value[canvasIndex]
      console.log(`[TeacherWindow] 已从画布 ${canvasIndex} 移除: ${source.name}`)
    }

    // 🎯 清理主控视频同步
    clearMasterVideo(sourceId)

    // 从 videoPreviews 中移除
    removeVideoSource(sourceId)

    // 🎯 使用 sourceStore 更新 addedToPreview 状态（保留在信号源列表）
    sourceStore.updateSource(sourceId, { addedToPreview: false })
    console.log(`[TeacherWindow] 已设置 addedToPreview = false: ${source.name}`)

    ElMessage.success(`已从预览区域移除 "${source.name}"，信号源列表保留`)
  } catch (error) {
    console.error('[TeacherWindow] 从预览移除失败:', error)
    ElMessage.error('移除失败')
  }
}

// 🎯 删除信号源
const handleDeleteSource = (sourceId) => {
  console.log('[TeacherWindow] 删除信号源:', sourceId)
  try {
    const source = allSources.value.find(s => s.id === sourceId)
    if (!source) {
      ElMessage.error('未找到信号源')
      return
    }

    // 🎯 如果已添加到预览，先从预览区域移除
    if (source.addedToPreview) {
      // 从画布中移除（如果在画布中）
      const canvasIndex = Object.keys(canvasSourceMap.value).find(index =>
        canvasSourceMap.value[index] === sourceId
      )

      if (canvasIndex !== undefined) {
        // 🎯 注销从属视频同步
        unregisterSlaveVideo(parseInt(canvasIndex), sourceId)
        delete canvasSourceMap.value[canvasIndex]
        console.log(`[TeacherWindow] 已从画布 ${canvasIndex} 移除: ${source.name}`)
      }

      // 🎯 清理主控视频同步
      clearMasterVideo(sourceId)

      // 从 videoPreviews 中移除
      removeVideoSource(sourceId)
    }

    // 从 sourceStore 中移除
    sourceStore.removeSource(sourceId)

    ElMessage.success(`已删除信号源 "${source.name}"`)
  } catch (error) {
    console.error('[TeacherWindow] 删除信号源失败:', error)
    ElMessage.error('删除信号源失败')
  }
}

// 提交新信号源表单
const handleSubmitNewSource = async (formData) => {
  console.log('[TeacherWindow] 提交新信号源表单:', formData)

  try {
    // 生成唯一ID
    const sourceId = 'source_' + Date.now() + '_' + Math.random().toString(36).substr(2, 9)

    // 根据类型创建源对象
    const newSource = {
      id: sourceId,
      name: formData.name || `新信号源_${sourceId.slice(-6)}`,
      type: formData.type,
      status: 'online',
      addedToPreview: true,  // 🎯 标记为自动添加到预览区域
      createdAt: new Date().toISOString()
    }

    // 根据不同类型设置特定属性
    if (formData.type === 'localCamera') {
      newSource.deviceId = formData.deviceId
      newSource.resolution = '1920x1080'
      newSource.fps = 30

        // 🎯 关键修复：立即获取摄像头的 MediaStream
      try {
        console.log('[TeacherWindow] 正在获取摄像头流:', formData.deviceId)
        const constraints = {
          video: {
            ...(formData.deviceId ? { deviceId: formData.deviceId } : {}),
            width: { ideal: 1920, min: 640 },
            height: { ideal: 1080, min: 480 },
            frameRate: { ideal: 30 }
          },
          audio: true
        }
        const stream = await navigator.mediaDevices.getUserMedia(constraints)
        newSource.stream = stream
        console.log('[TeacherWindow] 摄像头流获取成功:', stream.id)
      } catch (error) {
        console.error('[TeacherWindow] 获取摄像头流失败:', error)
        ElMessage.error('无法访问摄像头: ' + error.message)
        return // 终止添加流程
      }
    } else if (formData.type === 'captureCard') {
      newSource.deviceId = formData.deviceId
      newSource.resolution = formData.resolution
      newSource.interfaceType = formData.inputInterface
      newSource.fps = 30
    } else if (formData.type === 'documentScanner') {
      newSource.deviceId = formData.deviceId
      newSource.scanMode = formData.scanMode
      newSource.autoEnhance = formData.autoEnhance
      newSource.autoCrop = formData.autoCrop
      newSource.resolution = '1920x1080'
    } else if (formData.type === 'networkCamera') {
      // 🎯 参考eb4项目：立即创建信号源，后台异步解析ONVIF
      newSource.protocol = formData.protocol
      newSource.streamUrl = cleanUrl(formData.onvifUrl || formData.streamUrl || '')
      newSource.onvifUrl = cleanUrl(formData.onvifUrl || '')
      newSource.needAuth = formData.needAuth
      newSource.username = formData.username
      newSource.password = formData.password
      newSource.resolution = '1920x1080'

      // 🎯 新增：连接状态管理（参考eb4设计）
      newSource.connectionStatus = 'connecting'  // 'connecting' | 'connected' | 'failed'
      newSource.loading = true  // 加载标志
      newSource.retryCount = 0

      // 🎯 从 URL 中提取 IP 地址（供AI跟踪等模块使用）
      const urlToParse = newSource.onvifUrl || newSource.streamUrl || ''
      const ipMatch = urlToParse.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/)
      if (ipMatch) {
        newSource.address = ipMatch[1]
        console.log('[TeacherWindow] 从 URL 提取IP地址:', newSource.address)
      }

      // ✅ 先添加到列表，让预览组件立即显示（带加载动画）
      sourceStore.addSource(newSource)

      // 🚀 后台异步处理（不阻塞UI）
      console.log('[TeacherWindow] 🚀 启动后台ONVIF/RTSP连接流程...')
      startBackgroundNetworkCameraConnection(newSource.id, formData)

      // 🎯 关键：提前返回，不再等待同步解析完成
      return
    }

    console.log('[TeacherWindow] 创建新信号源:', newSource)

    // 🎯 保存到 sourceStore（会自动触发 watch 监听器添加到预览区域）
    sourceStore.addSource(newSource)

    // 🎯 关键修复：不自动映射到画布格子，让用户手动拖拽
    // 网络摄像机先添加到预览区域显示画面，用户再手动拖到画布
    console.log('[TeacherWindow] 信号源已添加到预览区域，等待用户手动拖拽到画布')

    showAddSourceDialog.value = false

  } catch (error) {
    console.error('[TeacherWindow] 添加信号源失败:', error)
    ElMessage.error('添加信号源失败: ' + error.message)
  }
}

/**
 * 清理 URL 中的反引号和多余空格
 */
function cleanUrl(url) {
  if (!url) {return url}
  return url.trim().replace(/^`\s*/, '').replace(/\s*`$/, '')
}

/**
 * 更新网络摄像机配置
 */
const handleUpdateNetworkCamera = (updatedSource) => {
  console.log('[TeacherWindow] 收到更新网络摄像机请求:', updatedSource)

  try {
    // 查找要更新的信号源
    const sourceIndex = sourceStore.sources.findIndex(s => s.id === updatedSource.id)

    if (sourceIndex === -1) {
      console.error('[TeacherWindow] ❌ 未找到要更新的信号源:', updatedSource.id)
      ElMessage.error('未找到要更新的信号源')
      return
    }

    // 清理 URL 中的反引号和多余空格
    if (updatedSource.streamUrl) {
      updatedSource.streamUrl = cleanUrl(updatedSource.streamUrl)
    }
    if (updatedSource.onvifUrl) {
      updatedSource.onvifUrl = cleanUrl(updatedSource.onvifUrl)
    }

    // 更新信号源
    sourceStore.sources[sourceIndex] = {
      ...sourceStore.sources[sourceIndex],
      ...updatedSource,
      connectionStatus: 'connecting',
      loading: true,
      retryCount: 0
    }

    console.log('[TeacherWindow] ✅ 信号源已更新，开始后台连接...')

    // 启动后台连接流程
    startBackgroundNetworkCameraConnection(updatedSource.id, updatedSource)

    ElMessage.success('网络摄像机配置已更新')
  } catch (error) {
    console.error('[TeacherWindow] 更新网络摄像机失败:', error)
    ElMessage.error('更新网络摄像机失败: ' + error.message)
  }
}

// 🎯 参考eb4项目：后台异步连接网络摄像机（不阻塞UI）
// 🚀 已升级为使用新的 RTSP 解析器（三层智能探测策略）
async function startBackgroundNetworkCameraConnection(sourceId, formData) {
  console.log('[TeacherWindow] 🚀 启动后台ONVIF/RTSP连接流程...')

  // 🎯 修复：从 sourceStore 中查找信号源（而不是 videoPreviews）
  const source = sourceStore.sources.find(s => s.id === sourceId)
  if (!source) {
    console.error('[TeacherWindow] ❌ 未找到信号源:', sourceId)
    console.error('[TeacherWindow] 当前所有信号源:', sourceStore.sources.map(s => ({ id: s.id, name: s.name })))
    return
  }

  try {
    // 🎯 关键修复：先判断协议类型
    if (formData.protocol === 'rtsp' && formData.streamUrl) {
      // 如果是RTSP协议，直接使用用户输入的地址，不进行ONVIF解析
      console.log('[TeacherWindow] 使用RTSP协议，直接应用地址:', formData.streamUrl)

      source.streamUrl = formData.streamUrl
      source.protocol = 'rtsp'
      source.connectionStatus = 'connected'
      source.loading = false
      // 🎯 关键修复：保存用户名和密码，供后续RTSP播放时使用
      source.username = formData.username || ''
      source.password = formData.password || ''
      source.needAuth = formData.needAuth || false

      ElMessage.success('RTSP地址已配置')

      // 🎯 触发预览组件重新加载
      triggerPreviewReload(sourceId)
      return
    }

    // 清理 URL 中的反引号和多余空格
    const onvifUrl = cleanUrl(formData.onvifUrl || formData.streamUrl || '')

    // 🎯 增强地址解析：支持多种格式
    let ip = ''
    let onvifPort = 2000

    // 格式1: http(s)://IP:PORT/path
    const httpMatch = onvifUrl.match(/^https?:\/\/([^:/]+)(?::(\d+))?/)
    if (httpMatch) {
      ip = httpMatch[1]
      onvifPort = parseInt(httpMatch[2] || '2000', 10)
    }
    // 格式2: rtsp://IP:PORT/path
    const rtspMatch = onvifUrl.match(/^rtsp:\/\/([^:/]+)(?::(\d+))?/)
    if (!ip && rtspMatch) {
      ip = rtspMatch[1]
      onvifPort = parseInt(rtspMatch[2] || '2000', 10)  // ONVIF端口通常不是554
    }
    // 格式3: 纯IP地址（如 192.168.1.100）
    const ipMatch = onvifUrl.match(/^(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})$/)
    if (!ip && ipMatch) {
      ip = ipMatch[1]
      onvifPort = 2000
    }
    // 格式4: IP:PORT
    const ipPortMatch = onvifUrl.match(/^(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}):(\d+)$/)
    if (!ip && ipPortMatch) {
      ip = ipPortMatch[1]
      onvifPort = parseInt(ipPortMatch[2], 10)
    }
    // 🎯 格式5: 如果还是空，尝试从 formData.ip 获取
    if (!ip && formData.ip) {
      ip = formData.ip
      onvifPort = formData.onvifPort || 2000
    }

    if (!ip) {
      console.error('[TeacherWindow] ❌ 无法从地址中提取IP:', onvifUrl)
      source.connectionStatus = 'failed'
      source.loading = false

      ElMessage.warning({
        message: '无法识别的地址格式，请输入IP地址或ONVIF地址',
        duration: 8000
      })
      return
    }

    const username = formData.username || 'admin'
    const password = formData.password || 'admin'

    // 🎯 判断是否为搜索模式
    const isManualInput = !!(formData.cameraIp && formData.cameraIp.trim() !== '')
    const isScanMode = !isManualInput

    console.log(`[TeacherWindow] ONVIF地址: ${onvifUrl}, IP: ${ip}, 端口模式: ${isScanMode ? '搜索' : '手动'}`)

    let rtspUrl = null       // 最终使用的 RTSP 地址
    let mediaUrlsStr = null  // 所有码流地址
    let ptzRegistered = false

    // ====== 第一步：先走 ptz_quick_register 一步到位（自动探测端口 + 获取RTSP + 注册PTZ）======
    if (formData.protocol === 'onvif' && ip) {
      try {
        console.log(`[TeacherWindow] ⚡ 开始快速注册（含RTSP获取）: ${ip}`)
        const ptzResult = await invoke('ptz_quick_register', {
          ip: ip,
          username: username,
          password: password,
          name: source.name || `Camera_${ip}`
        })

        if (ptzResult.registered) {
          console.log(`[TeacherWindow] ✅ 快速注册成功: ${ptzResult.device_id} (端口 ${ptzResult.onvif_port})`)
          source.ptzDeviceId = ptzResult.device_id
          source.capabilities = { ...source.capabilities, supportsPtz: true }
          ptzStore.registerPtzDevice(sourceId, ptzResult.device_id)
          ptzStore.notifyDeviceListUpdated()
          ptzRegistered = true

          if (ptzResult.rtsp_url) {
            rtspUrl = ptzResult.rtsp_url
            mediaUrlsStr = ptzResult.rtsp_url
            console.log(`[TeacherWindow] 📹 快速注册获取到RTSP: ${rtspUrl}`)
          }
        } else {
          console.log('[TeacherWindow] ⚠️ 快速注册未成功，将降级走 resolveRtsp')
        }
      } catch (e) {
        console.log(`[TeacherWindow] ⚠️ 快速注册异常: ${e.message}，将降级走 resolveRtsp`)
      }
    }

    // ====== 第二步：如果快速注册没拿到 RTSP，降级走 resolveRtsp ======
    if (!rtspUrl) {
      console.log('[TeacherWindow] 🔍 降级使用 resolveRtsp 解析RTSP...')
      const result = await resolveRtsp({
        manufacturer: detectCameraBrand(formData, source),
        host: ip,
        port: 554,
        username: username,
        password: password,
        onvifUri: formData.protocol === 'onvif' ? onvifUrl : undefined,
        onvifPort: onvifPort,
        scanMode: isScanMode
      })

      rtspUrl = result.uri
      mediaUrlsStr = result.media_urls || result.uri
      console.log('[TeacherWindow] RTSP解析成功:', { uri: result.uri, source: result.source })

      // 降级成功后补注册 PTZ（如果之前没注册成功）
      if (formData.protocol === 'onvif' && ip && !ptzRegistered) {
        try {
          console.log(`[TeacherWindow] ⚡ 降级后补注册PTZ: ${ip}`)
          const ptzResult = await invoke('ptz_quick_register', {
            ip: ip, username: username, password: password,
            name: source.name || `Camera_${ip}`
          })
          if (ptzResult.registered) {
            console.log(`[TeacherWindow] ✅ 补注册成功: ${ptzResult.device_id}`)
            source.ptzDeviceId = ptzResult.device_id
            source.capabilities = { ...source.capabilities, supportsPtz: true }
            ptzStore.registerPtzDevice(sourceId, ptzResult.device_id)
            ptzStore.notifyDeviceListUpdated()
          }
        } catch (e) {
          console.log(`[TeacherWindow] ⚠️ 补注册PTZ异常: ${e.message}`)
        }
      }
    }

    // ====== 设置最终码流地址 ======
    const mediaUrls = mediaUrlsStr ? mediaUrlsStr.split(',') : [rtspUrl]
    const autoToggle = true
    const selectedUrl = autoToggle && mediaUrls.length > 1 ? mediaUrls[mediaUrls.length - 1] : mediaUrls[0]

    source.streamUrl = selectedUrl
    source.protocol = 'rtsp'
    source.connectionStatus = 'connected'
    source.loading = false
    source.mediaUrls = mediaUrlsStr || rtspUrl

    const streamInfo = mediaUrls.length > 1 ? `${mediaUrls.length}个码流` : 'ONVIF协议'
    ElMessage.success(`网络摄像机连接成功 (${streamInfo})`)

    // 🎯 触发预览组件重新加载
    triggerPreviewReload(sourceId)

  } catch (error) {
    console.error('[TeacherWindow] ❌ RTSP解析失败:', error)

    source.connectionStatus = 'failed'
    source.loading = false

    // 🎯 自动弹出编辑对话框，让用户手动输入RTSP地址
    ElMessage.warning({
      message: `ONVIF自动解析失败，请参考以下故障排除指南后重试或手动输入RTSP地址（格式：rtsp://IP:554/路径）：\n1. 确认摄像头ONVIF功能已启用\n2. 检查用户名和密码是否正确\n3. 确认网络连接正常\n4. 验证ONVIF端口设置是否正确\n5. 确认摄像头型号支持ONVIF协议\n6. 确认摄像头在线且运行正常`,
      duration: 10000, // 延长显示时间以便用户阅读
      showClose: true
    })

    // 🎯 延迟打开 AddSourceDialog 并进入编辑模式
    setTimeout(() => {
      showAddSourceDialog.value = true
      // 通知 AddSourceDialog 进入编辑模式
      setTimeout(() => {
        window.dispatchEvent(new CustomEvent('edit-network-camera', { detail: source }))
      }, 300)
    }, 500)
  }
}

/**
 * 🎯 检测摄像机品牌（辅助函数）
 * 优先级：formData.brand > source.brand > URL推断 > generic
 */
function detectCameraBrand(formData, source) {
  // 1. 优先使用 formData 中指定的品牌
  if (formData.brand && formData.brand !== 'generic' && formData.brand !== '') {
    return formData.brand
  }

  // 2. 使用 source 中存储的品牌
  if (source.brand && source.brand !== 'generic' && source.brand !== '') {
    return source.brand
  }

  // 3. 从 URL 推断品牌
  const url = (formData.onvifUrl || formData.streamUrl || '').toLowerCase()
  if (url.includes('hikvision') || url.includes('ds-')) {return 'Hikvision'}
  if (url.includes('dahua') || url.includes('ipc-')) {return 'Dahua'}
  if (url.includes('tiandy') || url.includes('tc-')) {return 'Tiandy'}  // 天地伟业
  if (url.includes('uniview') || url.includes('unv')) {return 'Uniview'}
  if (url.includes('axis')) {return 'Axis'}
  if (url.includes('tplink') || url.includes('tp-link')) {return 'TP-Link'}
  if (url.includes('xiongmai') || url.includes('xm')) {return 'Xiongmai'}

  // 4. 默认返回通用
  return 'generic'
}

// 🎯 触发预览组件重新加载
function triggerPreviewReload(sourceId) {
  console.log('[TeacherWindow] 🔄 触发预览组件重载:', sourceId)

  // 通过事件总线通知SourcePreviewBar
  window.dispatchEvent(new CustomEvent('reload-preview', {
    detail: { sourceId }
  }))
}

// 提交重命名
const handleRenameSource = (sourceId, newName) => {
  console.log('[TeacherWindow] 重命名信号源:', { sourceId, newName })

  try {
    if (!newName || newName.trim() === '') {
      ElMessage.warning('信号源名称不能为空')
      return
    }

    const sourceIndex = videoPreviews.value.findIndex(s => s.id === sourceId)
    if (sourceIndex !== -1) {
      const oldName = videoPreviews.value[sourceIndex].name
      videoPreviews.value[sourceIndex].name = newName.trim()
      console.log(`[TeacherWindow] 信号源已重命名: "${oldName}" -> "${newName}"`)

      ElMessage.success(`信号源 "${newName}" 重命名成功`)

      showRenameSourceDialog.value = false
      renameSourceTarget.value = null
    } else {
      ElMessage.error('未找到要重命名的信号源')
    }
  } catch (error) {
    console.error('[TeacherWindow] 重命名信号源失败:', error)
    ElMessage.error('重命名信号源失败')
  }
}

// ============================================
// SourcePreviewBar 事件处理函数
// ============================================

// 🎯 预览区本地视频 seeked 事件 - 强制同步到画布
const handlePreviewSeeked = (payload) => {
  const { event, source } = payload || {}
  const video = event?.target
  if (!video || !source) {return}

  if (source.type === 'localVideo' && video.currentTime !== undefined) {
    console.log(`[TeacherWindow] 预览区 seeked 同步: sourceId=${source.id}, time=${video.currentTime.toFixed(2)}s`)
    try {
      seekAll(video.currentTime, source.id)
    } catch (e) {
      console.warn('[TeacherWindow] seekAll 调用失败:', e)
    }
  }
}

// 🎯 思维导图编辑弹窗（双击源预览栏思维导图项触发）
const mindmapEditDialog = reactive({
  visible: false,
  title: '思维导图编辑',
  source: null,
  data: null
})
const handleEditMindmap = (source) => {
  if (!source) {return}
  let mindmapData = null
  if (source.content) {
    try {
      mindmapData = typeof source.content === 'string' ? JSON.parse(source.content) : source.content
    } catch (e) {
      console.warn('[TeacherWindow] 解析思维导图数据失败:', e)
    }
  }
  mindmapEditDialog.title = source.name || '思维导图编辑'
  mindmapEditDialog.source = source
  mindmapEditDialog.data = mindmapData
  mindmapEditDialog.visible = true
}
const handleMindmapSave = (data) => {
  if (mindmapEditDialog.source) {
    mindmapEditDialog.source.content = JSON.stringify(data)
    sourceStore.updateSource(mindmapEditDialog.source.id, { content: JSON.stringify(data) })
    // 🎯 保存后确保思维导图显示在预览区格子（仅映射到当前布局可见格子）
    const sourceId = mindmapEditDialog.source.id
    const inCanvas = Object.values(canvasSourceMap.value).some(id => id === sourceId)
    console.log('[handleMindmapSave] 诊断:', {
      sourceId,
      sourceType: mindmapEditDialog.source.type,
      sourceName: mindmapEditDialog.source.name,
      inCanvas,
      canvasSourceMapBefore: { ...canvasSourceMap.value },
      currentLayout: currentLayout.value,
      visibleIndices: getVisibleCanvasIndices(currentLayout.value),
      allSourcesIds: allSources.value.map(s => s.id),
      sourceInStore: !!sourceStore.sources.find(s => s.id === sourceId)
    })
    if (!inCanvas) {
      const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
      const candidateIndices = visibleIndices.length > 0 ? visibleIndices : [1]
      let targetSlot = candidateIndices.find(i => !canvasSourceMap.value[i])
      if (targetSlot === undefined) {targetSlot = candidateIndices[0]}
      canvasSourceMap.value = { ...canvasSourceMap.value, [targetSlot]: sourceId }
      if (typeof assignSource === 'function') {
        assignSource(targetSlot, sourceId)
      }
      console.log('[handleMindmapSave] 映射后:', {
        targetSlot,
        canvasSourceMapAfter: { ...canvasSourceMap.value },
        mappedCanvasSources: mappedCanvasSources.value.map(s => ({ id: s.id, type: s.type, name: s.name }))
      })
      ElMessage.info(`思维导图已映射到格子 ${targetSlot}，当前布局: ${currentLayout.value}，可见格子: ${JSON.stringify(candidateIndices)}`)
    } else {
      ElMessage.info(`思维导图已在画布中 (inCanvas=true)，无需重新映射`)
    }
    ElMessage.success('思维导图已更新')
  } else {
    console.warn('[handleMindmapSave] mindmapEditDialog.source 为空!')
  }
  mindmapEditDialog.visible = false
}
const onMindmapEditClose = () => {
  mindmapEditDialog.visible = false
  mindmapEditDialog.source = null
  mindmapEditDialog.data = null
}

// 删除信号源
const handleRemoveSource = (source) => {
  console.log('[TeacherWindow] 删除信号源:', source.name, source.id)
  try {
    // 🎯 查找所有引用该源的克隆源（画布中的副本）
    const clonedSources = sourceStore.sources.filter(
      s => s.isClone && (s.originalStreamId === source.id || s.originalStreamId === source.streamId)
    )
    if (clonedSources.length > 0) {
      console.log('[TeacherWindow] 发现克隆源，需要同步删除:', clonedSources.map(s => s.id))

      // 1. 从 canvasSourceMap 中移除克隆源的映射
      clonedSources.forEach(clone => {
        Object.keys(canvasSourceMap.value).forEach(key => {
          if (canvasSourceMap.value[key] === clone.id) {
            delete canvasSourceMap.value[key]
            console.log('[TeacherWindow] 已从 canvasSourceMap 移除克隆源映射:', key, '->', clone.id)
          }
        })
      })

      // 2. 从 sourceStore 中移除克隆源
      clonedSources.forEach(clone => {
        sourceStore.removeSource(clone.id)
        console.log('[TeacherWindow] 已从 store 移除克隆源:', clone.id)
      })

      // 3. 清理 videoPreviews 中的克隆源
      clonedSources.forEach(clone => {
        const cloneIndex = videoPreviews.value.findIndex(s => s.id === clone.id)
        if (cloneIndex !== -1) {
          if (typeof removeVideoSource === 'function') {
            removeVideoSource(clone.id)
          } else {
            videoPreviews.value.splice(cloneIndex, 1)
          }
          console.log('[TeacherWindow] 已从 videoPreviews 移除克隆源:', clone.id)
        }
      })
    }

    // 🎯 从 canvasSourceMap 中移除原始源的映射
    Object.keys(canvasSourceMap.value).forEach(key => {
      if (canvasSourceMap.value[key] === source.id) {
        delete canvasSourceMap.value[key]
        console.log('[TeacherWindow] 已从 canvasSourceMap 移除映射:', key, '->', source.id)
      }
    })

    // 尝试从 videoPreviews 中移除（如果存在）
    const sourceIndex = videoPreviews.value.findIndex(s => s.id === source.id)
    if (sourceIndex !== -1) {
      if (typeof removeVideoSource === 'function') {
        removeVideoSource(source.id)
        console.log('[TeacherWindow] 已通过 removeVideoSource 清理源:', source.id)
      } else {
        videoPreviews.value.splice(sourceIndex, 1)
      }
    }

    // 🎯 同步更新 store，从预览中移除信号源
    sourceStore.removeSourceFromPreview(source.id)
    console.log('[TeacherWindow] 已从 store 移除预览信号源:', source.id)

    ElMessage.success(`已从预览移除 "${source.name}"${clonedSources.length > 0 ? `，画布中 ${clonedSources.length} 个副本已同步删除` : ''}`)
  } catch (error) {
    console.error('[TeacherWindow] 删除信号源失败:', error)
    ElMessage.error('删除信号源失败')
  }
}

// 预览视频时间更新
const handlePreviewTimeUpdate = ({ event, source }) => {
  console.log(`[TeacherWindow] 预览视频时间更新: ${source.name}`, event.target.currentTime)
}

// 预览视频元数据加载完成
const handlePreviewLoadedMetadata = ({ event, source }) => {
  console.log(`[TeacherWindow] 预览视频元数据加载完成: ${source.name}`, event.target.duration)
}

// 预览视频播放
const handlePreviewPlay = ({ event, source }) => {
  console.log(`[TeacherWindow] 预览视频播放: ${source.name}`)
}

// 预览视频暂停
const handlePreviewPause = ({ event, source }) => {
  console.log(`[TeacherWindow] 预览视频暂停: ${source.name}`)
}

// ============================================
// 生命周期钩子
// ============================================

// 🎯 全局调试：暴露字幕相关变量和方法到 window，方便控制台调试
const exposeDebugTools = () => {
  window.generatedSubtitles = generatedSubtitles
  window.currentSubtitleText = currentSubtitleText
  window.videoPreviews = videoPreviews
  window.canvasSourceMap = canvasSourceMap
  window.pipVisible = pipVisible

  window.debugSubtitle = () => {
    console.log('=== 字幕调试信息 ===')
    console.log('字幕数据:', generatedSubtitles.value)
    console.log('videoPreviews:', videoPreviews.value)
    console.log('当前字幕文本:', currentSubtitleText.value)
    console.log('=== 调试信息结束 ===')
  }

  window.debugLayout = () => {
    console.log('=== 布局调试信息 ===')
    console.log('当前布局:', currentLayout.value)
    console.log('画布源映射:', canvasSourceMap.value)
    console.log('layoutStates:', window.__layoutStates)
    console.log('=== 调试信息结束 ===')
  }

  console.log('✅ 调试工具已就绪:')
  console.log('  - window.debugSubtitle() - 字幕调试')
  console.log('  - window.debugLayout() - 布局调试')
}

// ==================== 事件处理函数（用于正确清理事件监听器）====================

function handleOpenVideoMeetingWindow() {
  console.log('[TeacherWindow] 打开视频会议窗口')
  showVideoMeetingWindow.value = true
}

function handleCloseVideoMeeting() {
  console.log('[TeacherWindow] 关闭视频会议窗口')
  showVideoMeetingWindow.value = false
}

function handleOpenAnalysisWindow() {
  console.log('[TeacherWindow] 打开 Analysis 全屏窗口')
  showAnalysisWindow.value = true
}

function handleOpenWebWindow() {
  console.log('[TeacherWindow] 打开 Web 全屏窗口')
  showWebWindow.value = true
}

function handleOpenVisionAnalysis() {
  console.log('[TeacherWindow] 打开智能视觉分析窗口')
  showVisionAnalysis.value = true
}

function handleOpenExamEvaluator() {
  console.log('[TeacherWindow] 打开考试评判窗口')
  showVisionAnalysis.value = true
}

function handleVideoMeetingAudioState(event) {
  const { participantId, muted } = event.detail
  console.log('[TeacherWindow] 收到视频会议音频状态变化:', participantId, muted)

  if (window.teacherWindowAudioSettings) {
    window.teacherWindowAudioSettings.participantMuted = { participantId, muted }

    if (enableTerminalMute.value && muted) {
      console.log('[TeacherWindow] 终端静音已启用，应用静音设置')
    }

    if (enableAudioNoiseReduction.value) {
      console.log('[TeacherWindow] 音频降噪已启用')
    }
  }
}

function handleVoiceStartStream() {
  handleStartStream()
}

function handleVoiceStopStream() {
  handleStopStream()
}

function handleVoiceStartRecording() {
  handleStartAllCanvasRecording()
}

function handleVoicePauseRecording() {
  handlePauseAllCanvasRecording()
}

function handleVoiceStopRecording() {
  handleStopAllCanvasRecording()
}

function handleVoiceNextLayout() {
  const layouts = [1, 2, 3, 4, 5, 7, 10, 11, 12, 13]
  const currentIndex = layouts.indexOf(currentLayout.value)
  const nextIndex = (currentIndex + 1) % layouts.length
  handleLayoutChange(layouts[nextIndex])
}

function handleVoiceShowDesktop() {
  showScreenShareDialog.value = true
}

function handleVoiceReturnTeaching() {
  handleLayoutChange(1)
}

function handleVoiceQuickRecord() {
  if (!isRecording.value) {
    handleStartAllCanvasRecording()
  }
}

// 🎯 远程关机 = 与 ReceiversPanel 的"远程关机"按钮相同：对所有已连接接收端执行 remote_power_off
const handleVoiceRemoteShutdown = async () => {
  const targets = receiverStore.genericReceivers.filter(r => r.connected)
  if (targets.length === 0) {
    ElMessage.warning('没有已连接的接收端，无法远程关机')
    return
  }
  let okCount = 0
  for (const receiver of targets) {
    try {
      const targetId = receiver.receiverId || receiver.id
      await invoke('remote_power_off', { targetId })
      okCount++
    } catch (error) {
      console.error(`[TeacherWindow] 远程关机失败 ${receiver.name}:`, error)
    }
  }
  if (okCount > 0) {
    ElMessage.success(`已向 ${okCount} 个接收端发送关机命令`)
  } else {
    ElMessage.error('远程关机失败')
  }
}

// 🎯 远程重启 = 与 ReceiversPanel 的"远程重启"按钮相同：对所有已连接接收端执行 remote_restart
const handleVoiceRemoteReboot = async () => {
  const targets = receiverStore.genericReceivers.filter(r => r.connected)
  if (targets.length === 0) {
    ElMessage.warning('没有已连接的接收端，无法远程重启')
    return
  }
  let okCount = 0
  for (const receiver of targets) {
    try {
      const targetId = receiver.receiverId || receiver.id
      await invoke('remote_restart', { targetId })
      okCount++
    } catch (error) {
      console.error(`[TeacherWindow] 远程重启失败 ${receiver.name}:`, error)
    }
  }
  if (okCount > 0) {
    ElMessage.success(`已向 ${okCount} 个接收端发送重启命令`)
  } else {
    ElMessage.error('远程重启失败')
  }
}

// 🎯 打点标记 = 与SidePanel"打点标记"按钮相同：在录制过程中添加时间戳标记
const handleVoiceAddAnnotationMarker = async () => {
  await handleAddRecordingMarker()
}

function handleOpenMulticamDialog() {
  showMulticamDialog.value = true
  console.log('[TeacherWindow] 从SidePanel打开多机位对话框')
}

function handleOpenChromakeyDialog() {
  showVirtualBackgroundDialog.value = true
  console.log('[TeacherWindow] 从SidePanel打开虚拟抠像对话框')
}

function handleOpenVrDialog() {
  showVrDialog.value = true
  console.log('[TeacherWindow] 从SidePanel打开VR录制对话框')
}

function handleOpenAiTracking() {
  showAiTracking.value = true
  console.log('[TeacherWindow] 从SidePanel打开AI跟踪窗口')
}

function handleToggleVideoSubtitle() {
  toggleVideoSubtitle()
  console.log('[TeacherWindow] 从SidePanel触发实时字幕切换')
}

function handleAiAutoSwitchSource(event) {
  const { sourceId, activity, sourceName, mode, personCount, handCount } = event.detail
  console.log('[TeacherWindow] 🤖 AI自动切换信号源:', sourceName, '模式:', mode, '活跃度:', activity, '人员:', personCount, '手部:', handCount)

  if (sourceId) {
    const isInCanvas = Object.values(canvasSourceMap.value).some(id => id === sourceId)
    if (!isInCanvas) {
      const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
      const candidateIndices = visibleIndices.length > 0 ? visibleIndices : [1]
      let targetSlot = candidateIndices.find(i => !canvasSourceMap.value[i])
      if (targetSlot === undefined) {targetSlot = 1}

      const source = sourceStore.sources.find(s => s.id === sourceId)
      if (source) {
        setCanvasSource(targetSlot, source)
      } else {
        canvasSourceMap.value = { ...canvasSourceMap.value, [targetSlot]: sourceId }
      }
      console.log('[TeacherWindow] AI切换信号源到格子:', targetSlot, sourceId)
    } else {
      console.log('[TeacherWindow] 信号源已在画面中，无需切换')
    }
  }
}

function handleAiGestureSceneSwitch(event) {
  const { gestureId, gestureName, sceneId, sceneName } = event.detail
  console.log('[TeacherWindow]  AI手势场景切换:', gestureName || gestureId, '场景:', sceneName || sceneId)
  if (sceneId) {
    handleSceneChange(sceneId)
  }
}

function handleVirtualOutputFlipChanged(event) {
  const { isFlipped } = event.detail
  console.log('[TeacherWindow] 🔄 虚拟输出镜像翻转:', isFlipped)
}

onMounted(() => {
  console.log('[TeacherWindow] 组件已挂载')
  // 初始化设置
  loadSettings()
  // 加载录制模板
  loadRecordingTemplates()
  // 加载录制列表
  loadRecordings()

  // 🎯 加载设备列表（异步）
  loadCaptureDevices()
  loadLocalCameraDevices()

  // 🎯 初始化默认视频源 - 已禁用，不再自动添加任何源
  // initializeDefaultVideoSources()

  // 🎯 暴露调试工具到 window
  exposeDebugTools()

  // 🎯 暴露音频设置到全局，供视频会议窗口使用
  window.teacherWindowAudioSettings = {
    enableAudioMonitor: enableAudioMonitor,
    enableTerminalMute: enableTerminalMute,
    enableAudioNoiseReduction: enableAudioNoiseReduction,
    participantMuted: null
  }

  console.log('[TeacherWindow] 音频设置已暴露到全局')

// 📥 初始化 Whisper 模型管理器
  initWhisperModelManager()

  // 🚀 启动内置后端服务（手机投屏/HTTP API/WebSocket），教师端启动即拉起
  startBackendServer()
    .then((pid) => console.log('[TeacherWindow] ✅ 后端服务已启动, PID=', pid))
    .catch((err) => console.warn('[TeacherWindow] ⚠️ 后端服务启动失败:', err))

  // 🆕 连接 Node.js 服务器 WebSocket，监听接收端注册通知
  connectToNodeServer()

  // 🎯 监听添加信号源事件
  window.addEventListener('show-add-source-dialog', handleShowAddSourceDialog)

  // 🎯 监听打开录制管理对话框事件（从SidePanel触发）
  window.addEventListener('open-recording-manager', () => {
    showRecordingDialog.value = true
  })
  window.addEventListener('open-exam-management', handleOpenExamManagement)

  // 🎯 监听切换面板事件
  window.addEventListener('switch-panel', handleSwitchPanel)

  // 🎯 监听打开视频会议窗口事件
  window.addEventListener('open-video-meeting-window', handleOpenVideoMeetingWindow)

  // 🎯 监听关闭视频会议窗口事件
  window.addEventListener('close-video-meeting', handleCloseVideoMeeting)

  // 🎯 监听打开 YOLO 全屏窗口事件
  // 🎯 监听打开 Analysis 全屏窗口事件
  window.addEventListener('open-analysis-window', handleOpenAnalysisWindow)

  // 🎯 监听打开 Web 全屏窗口事件
  window.addEventListener('open-web-window', handleOpenWebWindow)

  // 🎯 监听打开智能视觉分析窗口事件
  window.addEventListener('open-vision-analysis', handleOpenVisionAnalysis)

  // 🎯 监听打开考试评判窗口事件（兼容旧接口）
  window.addEventListener('open-exam-evaluator', handleOpenExamEvaluator)

  // 🎯 监听视频会议音频状态变化（关联到音频选项）
  window.addEventListener('video-meeting-audio-state', handleVideoMeetingAudioState)

  // 🎯 监听语音助手事件（从AI语音面板触发）
  window.addEventListener('voice-start-stream', handleVoiceStartStream)
  window.addEventListener('voice-stop-stream', handleVoiceStopStream)
  window.addEventListener('voice-start-recording', handleVoiceStartRecording)
  window.addEventListener('voice-pause-recording', handleVoicePauseRecording)
  window.addEventListener('voice-stop-recording', handleVoiceStopRecording)
  window.addEventListener('voice-next-layout', handleVoiceNextLayout)
  window.addEventListener('voice-show-desktop', handleVoiceShowDesktop)
  window.addEventListener('voice-return-teaching', handleVoiceReturnTeaching)
  window.addEventListener('voice-quick-record', handleVoiceQuickRecord)
  window.addEventListener('voice-remote-shutdown', handleVoiceRemoteShutdown)
  window.addEventListener('voice-remote-reboot', handleVoiceRemoteReboot)
  window.addEventListener('voice-add-annotation-marker', handleVoiceAddAnnotationMarker)

  // 🎯 监听打点标记事件（从SidePanel触发）
  window.addEventListener('add-recording-marker', handleAddRecordingMarker)

  // 🎯 监听高级功能事件（从SidePanel触发）
  window.addEventListener('open-multicam-dialog', handleOpenMulticamDialog)
  window.addEventListener('open-chromakey-dialog', handleOpenChromakeyDialog)
  window.addEventListener('open-vr-dialog', handleOpenVrDialog)
  window.addEventListener('open-ai-tracking', handleOpenAiTracking)
  // 🎯 监听实时字幕切换事件（从SidePanel触发）
  window.addEventListener('toggle-video-subtitle', handleToggleVideoSubtitle)

  //  监听AI自动切换信号源事件（从AiSourceSwitchPanel触发）
  window.addEventListener('ai-auto-switch-source', handleAiAutoSwitchSource)

  // 🎯 监听AI手势场景切换事件（从AiGesturePanel触发）
  window.addEventListener('ai-gesture-scene-switch', handleAiGestureSceneSwitch)

  // 🎯 监听虚拟输出镜像翻转事件（从VirtualOutputPanel触发）
  window.addEventListener('virtual-output-flip-changed', handleVirtualOutputFlipChanged)
})

// 🎯 监听sourceStore的变化，同步到videoPreviews
watch(() => sourceStore.sources, (newSources, oldSources) => {
  // 检查是否有新添加的源
  if (newSources.length > oldSources.length) {
    const newSource = newSources[newSources.length - 1]
    // 🎯 修复：忽略克隆源（isClone: true），克隆源不应自动添加到预览区域
    if (newSource.isClone) {
      console.log('[TeacherWindow] 跳过克隆源的自动预览添加:', newSource.name)
      return
    }
    // 🎯 信号源添加后自动添加到预览区域（addedToPreview = true）
    if (newSource.addedToPreview) {
      // 检查是否已经存在于 videoPreviews 中
      const existsInPreviews = videoPreviews.value.find(s => s.id === newSource.id)
      if (!existsInPreviews) {
        addVideoSource(newSource)
        console.log('[TeacherWindow] 已将新源自动添加到预览区域:', newSource)
      }
      // 🎯 思维导图源自动映射到可见格子（无需手动拖拽）
      if (newSource.type === 'mindmap') {
        const inCanvas = Object.values(canvasSourceMap.value).some(id => id === newSource.id)
        if (!inCanvas) {
          const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
          const candidateIndices = visibleIndices.length > 0 ? visibleIndices : [1]
          let targetSlot = candidateIndices.find(i => !canvasSourceMap.value[i])
          if (targetSlot === undefined) {targetSlot = candidateIndices[0]}
          canvasSourceMap.value = { ...canvasSourceMap.value, [targetSlot]: newSource.id }
          if (typeof assignSource === 'function') {
            assignSource(targetSlot, newSource.id)
          }
          console.log('[TeacherWindow] 思维导图源自动映射到格子:', targetSlot, newSource.id)
        }
      }
    } else {
      console.log('[TeacherWindow] 新信号源未标记为添加到预览:', newSource.name)
    }
  } else if (newSources.length < oldSources.length) {
    // 检查是否有移除的源
    const removedSource = oldSources.find(old => !newSources.find(n => n.id === old.id))
    if (removedSource) {
      removeVideoSource(removedSource.id)
      // 🎯 从canvasSourceMap中移除对应的映射
      Object.keys(canvasSourceMap.value).forEach(key => {
        if (canvasSourceMap.value[key] === removedSource.id) {
          delete canvasSourceMap.value[key]
          console.log('[TeacherWindow] 已从canvasSourceMap移除映射:', key)
        }
      })
      console.log('[TeacherWindow] 已从videoPreviews移除源:', removedSource)
    }
  } else {
    // 🎯 检查信号源的 addedToPreview 状态变化
    if (newSources.length === oldSources.length) {
      newSources.forEach((newSource, index) => {
        const oldSource = oldSources[index]
        if (oldSource && oldSource.addedToPreview !== newSource.addedToPreview) {
          if (newSource.addedToPreview) {
            // 状态从 false 变为 true：添加到预览区域
            const existsInPreviews = videoPreviews.value.find(s => s.id === newSource.id)
            if (!existsInPreviews) {
              addVideoSource(newSource)
              console.log('[TeacherWindow] 源状态变化，添加到预览区域:', newSource.name)
            }
          } else {
            // 状态从 true 变为 false：从预览区域移除
            removeVideoSource(newSource.id)
            // 从 canvasSourceMap 中移除
            Object.keys(canvasSourceMap.value).forEach(key => {
              if (canvasSourceMap.value[key] === newSource.id) {
                delete canvasSourceMap.value[key]
                console.log('[TeacherWindow] 源状态变化，从画布移除:', key)
              }
            })
            console.log('[TeacherWindow] 源状态变化，从预览区域移除:', newSource.name)
          }
        }
      })
    }
  }
}, { deep: true })

onUnmounted(() => {
  console.log('[TeacherWindow] 组件即将卸载')
  // 清理资源
  if (speechRecognition && speechRecognition.stop) {
    speechRecognition.stop()
  }
  // 🆕 清理视频字幕识别服务
  if (videoSubtitleService) {
    videoSubtitleService.stopStream()
    videoSubtitleService.destroy()
    videoSubtitleService = null
  }
  if (screenShareStream.value) {
    stopScreenShare()
  }

  // 🎯 清理事件监听器
  window.removeEventListener('show-add-source-dialog', handleShowAddSourceDialog)
  window.removeEventListener('open-recording-manager', () => {
    showRecordingDialog.value = true
  })
  window.removeEventListener('open-exam-management', handleOpenExamManagement)
  window.removeEventListener('switch-panel', handleSwitchPanel)
  window.removeEventListener('voice-start-stream', handleVoiceStartStream)
  window.removeEventListener('voice-stop-stream', handleVoiceStopStream)
  window.removeEventListener('voice-start-recording', handleVoiceStartRecording)
  window.removeEventListener('voice-pause-recording', handleVoicePauseRecording)
  window.removeEventListener('voice-stop-recording', handleVoiceStopRecording)
  window.removeEventListener('voice-next-layout', handleVoiceNextLayout)
  window.removeEventListener('voice-show-desktop', handleVoiceShowDesktop)
  window.removeEventListener('voice-return-teaching', handleVoiceReturnTeaching)
  window.removeEventListener('voice-quick-record', handleVoiceQuickRecord)
  window.removeEventListener('voice-remote-shutdown', handleVoiceRemoteShutdown)
  window.removeEventListener('voice-remote-reboot', handleVoiceRemoteReboot)
  window.removeEventListener('voice-add-annotation-marker', handleVoiceAddAnnotationMarker)
  window.removeEventListener('open-video-meeting-window', handleOpenVideoMeetingWindow)
  window.removeEventListener('close-video-meeting', handleCloseVideoMeeting)
  window.removeEventListener('open-analysis-window', handleOpenAnalysisWindow)
  window.removeEventListener('open-web-window', handleOpenWebWindow)
  window.removeEventListener('video-meeting-audio-state', handleVideoMeetingAudioState)
  window.removeEventListener('ai-auto-switch-source', handleAiAutoSwitchSource)
  window.removeEventListener('ai-gesture-scene-switch', handleAiGestureSceneSwitch)
  window.removeEventListener('virtual-output-flip-changed', handleVirtualOutputFlipChanged)
  window.removeEventListener('add-recording-marker', handleAddRecordingMarker)
  window.removeEventListener('open-multicam-dialog', handleOpenMulticamDialog)
  window.removeEventListener('open-chromakey-dialog', handleOpenChromakeyDialog)
  window.removeEventListener('open-vr-dialog', handleOpenVrDialog)
  window.removeEventListener('open-ai-tracking', handleOpenAiTracking)
  window.removeEventListener('toggle-video-subtitle', handleToggleVideoSubtitle)
  window.removeEventListener('open-vision-analysis', handleOpenVisionAnalysis)
  window.removeEventListener('open-exam-evaluator', handleOpenExamEvaluator)

// 🎯 停止打点标记画面提示动画
  stopMarkerToastLoop()

  // 🆕 断开 Node.js 服务器 WebSocket 连接
  disconnectFromNodeServer()

  // 🛑 停止内置后端服务（回收子进程，避免残留）
  stopBackendServer().catch((err) => console.warn('[TeacherWindow] ⚠️ 后端服务停止失败:', err))
})

/**
 * 初始化 Whisper 模型管理器
 */
async function initWhisperModelManager() {
  try {
    await initModelManager()
    console.log('[TeacherWindow] ✅ Whisper 模型管理器初始化成功')
  } catch (error) {
    console.error('[TeacherWindow] ❌ Whisper 模型管理器初始化失败:', error)
  }
}

/**
 * 处理 Whisper 语音识别结果
 */
async function handleVoiceRecognized(data) {
  console.log('[TeacherWindow] 🎤 语音识别结果:', data)

  const text = data.text.trim()
  if (!text) {
    console.log('[TeacherWindow] ⚠️ 未识别到有效内容')
    return
  }

  // 1. 更新全局字幕
  globalSubtitle.value = text
  subtitleVisible.value = true

  // 5秒后自动清除字幕
  setTimeout(() => {
    if (globalSubtitle.value === text) {
      globalSubtitle.value = ''
    }
  }, 5000)

  // 2. 尝试执行语音命令
  executeVoiceCommand(text)
}

/**
 * 执行语音命令
 */
async function toggleFullscreen() {
  try {
    const appWindow = getCurrentWindow()
    await appWindow.setFullscreen(!(await appWindow.isFullscreen()))
  } catch (error) {
    console.error('[TeacherWindow] 切换全屏失败:', error)
    ElMessage.error('切换全屏失败')
  }
}

function executeVoiceCommand(text) {
  const lowerText = text.toLowerCase()

  console.log('[TeacherWindow] 🎯 检查语音命令:', lowerText)

  // 录制控制
  if (lowerText.includes('开始录制') || lowerText.includes('start recording')) {
    console.log('[TeacherWindow] ✅ 执行: 开始录制')
    handleStartAllCanvasRecording()
    ElMessage.success('已开始录制')
    return
  }

  if (lowerText.includes('停止录制') || lowerText.includes('stop recording')) {
    console.log('[TeacherWindow] ✅ 执行: 停止录制')
    handleStopAllCanvasRecording()
    ElMessage.info('已停止录制')
    return
  }

  if (lowerText.includes('暂停录制') || lowerText.includes('pause recording')) {
    console.log('[TeacherWindow] ✅ 执行: 暂停录制')
    handlePauseAllCanvasRecording()
    ElMessage.info('已暂停录制')
    return
  }

  // 布局切换
  if (lowerText.includes('切换布局') || lowerText.includes('switch layout')) {
    console.log('[TeacherWindow] ✅ 执行: 切换布局')
    const layouts = [1, 2, 3, 4, 5, 7, 10, 11, 12, 13]
    const currentIndex = layouts.indexOf(currentLayout.value)
    const nextIndex = (currentIndex + 1) % layouts.length
    currentLayout.value = layouts[nextIndex]
    ElMessage.success(`已切换到${layouts[nextIndex]}分屏`)
    return
  }

  // 特定布局
  if (lowerText.includes('一分屏') || lowerText.includes('single')) {
    currentLayout.value = 1
    ElMessage.success('已切换到一分屏')
    return
  }

  if (lowerText.includes('四分屏') || lowerText.includes('four split')) {
    currentLayout.value = 4
    ElMessage.success('已切换到四分屏')
    return
  }

  if (lowerText.includes('九分屏') || lowerText.includes('nine split')) {
    currentLayout.value = 10
    ElMessage.success('已切换到九分屏')
    return
  }

  // 信号源操作
  if (lowerText.includes('添加摄像机') || lowerText.includes('add camera')) {
    console.log('[TeacherWindow] ✅ 执行: 添加摄像机')
    showAddSourceDialog.value = true
    ElMessage.info('请配置网络摄像机')
    return
  }

  if (lowerText.includes('添加信号源') || lowerText.includes('add source')) {
    console.log('[TeacherWindow] ✅ 执行: 添加信号源')
    showAddSourceDialog.value = true
    return
  }

  // 全屏切换
  if (lowerText.includes('全屏') || lowerText.includes('fullscreen')) {
    console.log('[TeacherWindow] ✅ 执行: 全屏切换')
    toggleFullscreen()
    return
  }

  // 注释/标注
  if (lowerText.includes('开启标注') || lowerText.includes('enable annotation')) {
    console.log('[TeacherWindow] ✅ 执行: 开启标注')
    enableAnnotationForAll()
    ElMessage.success('已开启标注功能')
    return
  }

  if (lowerText.includes('关闭标注') || lowerText.includes('disable annotation')) {
    console.log('[TeacherWindow] ✅ 执行: 关闭标注')
    disableAnnotation()
    ElMessage.info('已关闭标注功能')
    return
  }

  // 未识别的命令，仅记录日志
  console.log('[TeacherWindow] ⚠️ 未识别的语音命令:', text)
}

// 🎯 仅在有视频源时才设置 canvasSourceMap
if (videoPreviews.value.length > 0 && Object.keys(canvasSourceMap.value).length === 0) {
  // 将第一个源映射到第一个画布格子
  canvasSourceMap.value[1] = videoPreviews.value[0]?.id
  console.log('[TeacherWindow] 已设置默认画布源映射:', canvasSourceMap.value[1])
}

// 暴露方法给父组件或其他组件调用
defineExpose({
  minimize,
  maximize,
  close,
  refreshAllCameras,
  enableAnnotationForAll,
  startASRForAll,
  openVideoToSubtitleDialog,
  handleStartAllCanvasRecording,
  handlePauseAllCanvasRecording,
  handleStopAllCanvasRecording,
  showPlaybackDialog: handleOpenPlayback,
  showNetworkDetailDialog: handleShowNetworkDetail,
  showRenameSourceDialog: handleOpenRenameSource,
  // 多路音视频编解码
  openMediaCodecDialog: () => showMediaCodecDialog.value = true,
  getVideoPreviewRef: (index) => videoPreviews.value[index],
  restoreLayoutState,
  clearAllVideoPreviews,
  getVisibleCanvasIndices,
  getCanvasSourceId,
  getCanvasVideoSource,
  exportSubtitles,
  importSubtitles,
  clearAllSubtitles,
  showSubtitleManager,
  startLive,
  stopLive,
  handleStartRtmpStream,
  handleStopRtmpStream,
  addStudent,
  addTask,
  startTraining,
  startAnalysis,
  stopAnalysis,
  preloadYolo,
  isAnalyzing,
  detectionMode,
  networkStatus,
  updateDetectionMode,
  getDetectionModeText,
  getNetworkStatusText
})

// 🎯 组件挂载时注册事件监听器
onMounted(() => {
  console.log('[TeacherWindow] 组件已挂载')

  console.log('[TeacherWindow] ✅ 事件监听器已注册')
})

// 🎯 组件卸载时清理事件监听器
onUnmounted(() => {
  console.log('[TeacherWindow] 组件卸载，清理事件监听器')
})
</script>

<style lang="scss" scoped>
// 导入全局样式
@import '../styles/variables.scss';
@import '../styles/layout.scss';
@import '../styles/animations.scss';
@import '../styles/teacher-window.scss';

.teacher-window {
  width: 100%;
  min-height: 100vh;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #0A101A;
  color: #FFFFFF;
  overflow: hidden;
}

.teacher-window.license-pending {
  background: transparent;
}

.app-shell {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}

.exam-dialog-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 24px;
  height: 24px;
}

.exam-dialog-title {
  color: #e0e1dd;
  font-size: 14px;
  font-weight: 600;
}

.exam-dialog-actions {
  display: flex;
  align-items: center;
  gap: 2px;

  :deep(.el-button) {
    color: #9baec2;
    padding: 2px;
    width: 24px;
    height: 24px;

    &:hover {
      color: #4cc9f0;
      background: #1b263b;
    }
  }
}

.exam-dialog-content {
  display: flex;
  height: min(74vh, 850px);
  min-height: 360px;
  overflow: hidden;

  &.maximized {
    height: calc(100vh - 82px);
    min-height: 0;
  }
}

:global(.exam-management-dialog .el-dialog),
:global(.el-dialog.exam-management-dialog) {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  color: #e0e1dd;
  background: #1b263b;
  border: 1px solid #2d3a4f;
  border-radius: 8px;
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
}

:global(.exam-management-dialog .el-dialog__header),
:global(.el-dialog.exam-management-dialog .el-dialog__header) {
  margin: 0 !important;
  padding: 4px 12px !important;
  background: #0a1525;
  border-bottom: 1px solid #2d3a4f;
  min-height: 28px !important;
  height: 28px !important;
}

:global(.exam-management-dialog .el-dialog__body),
:global(.el-dialog.exam-management-dialog .el-dialog__body) {
  flex: 1;
  min-height: 0;
  padding: 16px 20px 20px;
  overflow: hidden;
  background: #1b263b;
}

// 主内容区包装器（水平布局：左侧内容区 + 右侧边栏）
.main-content-wrapper {
  flex: 1;
  display: flex;
  flex-direction: row;
  align-items: stretch;
  overflow: hidden;
  min-height: 0;
  height: 100%;
}

// 左侧内容区（视频 + 预览栏）
// 左侧内容区（视频 + 预览栏）
.left-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  min-height: 0;
}

// 左侧内容区（视频 + 预览栏）
.content-area {
  flex: 1;
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  min-height: 0;
}

.main-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
  min-height: 0;  /* 允许 flex 子元素收缩 */
}
.video-area {
  flex: 1;
  position: relative;
  overflow: hidden;
  min-height: 0;  /* 允许 flex 子元素收缩 */
  border: 1px solid #2D3A4F;
  border-radius: 8px;
  margin: 8px;
  box-shadow: inset 0 0 30px rgba(0, 0, 0, 0.4);
}

// 🎯 打点标记画面提示层
// 必须是「常态存在、永不隐藏」的 canvas：regionStreamComposer 每秒才重新收集一次图层，
// 若元素平时不存在/不可见，打点提示会出现 1 秒左右的延迟才被合成进录制。
// 因此这里只做定位，不做透明度/显隐控制（显隐由画布内容自己控制）。
.marker-toast-canvas {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  z-index: 120;
  pointer-events: none;
}

// 🆕 实时字幕显示条
.video-subtitle-bar {
  position: absolute;
  bottom: 20px;
  left: 50%;
  transform: translateX(-50%);
  max-width: 80%;
  z-index: 100;
  pointer-events: none;

  .subtitle-loading {
    display: flex;
    align-items: center;
    gap: 8px;
    background: rgba(0, 0, 0, 0.75);
    color: #fff;
    padding: 10px 20px;
    border-radius: 8px;
    font-size: 14px;
  }

  .subtitle-text {
    background: rgba(0, 0, 0, 0.75);
    color: #fff;
    padding: 10px 24px;
    border-radius: 8px;
    font-size: 18px;
    line-height: 1.6;
    text-align: center;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.8);
  }
}

// 🆕 全局预览栏（固定在内容区底部）
.global-preview-bar {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  min-height: 160px;
  max-height: 260px;
  background: #0D1B2A;
  border: 1px solid #2D3A4F;
  border-radius: 8px;
  margin: 0 8px 8px 8px;
  box-shadow: inset 0 0 20px rgba(0, 0, 0, 0.3);
  overflow: hidden;

  // 🎯 确保预览栏底部有足够的安全距离，避免被任务栏遮挡
  padding-bottom: env(safe-area-inset-bottom, 0px);
}

// 🆕 渲染引擎覆盖层样式
.render-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background: #0D1B2A;
  z-index: 50;
}

.render-floating-toolbar {
  position: absolute;
  bottom: 20px;
  right: 20px;
  display: flex;
  gap: 8px;
  padding: 8px;
  background: rgba(0, 0, 0, 0.7);
  border-radius: 12px;
  backdrop-filter: blur(10px);
  z-index: 100;
}

.tool-btn {
  width: 40px;
  height: 40px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(52, 152, 219, 0.8);
  border: none;
  border-radius: 8px;
  font-size: 18px;
  cursor: pointer;
  transition: all 0.3s ease;

  &:hover {
    background: #3498DB;
    transform: translateY(-2px);
  }

  &.active {
    background: #E74C3C;
  }
}

// YOLO 检测模式状态指示器
.yolo-status-indicator {
  position: absolute;
  top: 20px;
  right: 20px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 16px;
  background: rgba(0, 0, 0, 0.8);
  border-radius: 10px;
  backdrop-filter: blur(10px);
  z-index: 100;
  min-width: 160px;

  .status-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;

    .status-label {
      font-size: 13px;
      color: #909399;
      font-weight: 500;
    }

    .status-value {
      font-size: 13px;
      font-weight: 600;
      display: flex;
      align-items: center;
      gap: 4px;
    }
  }
}

// 工具栏样式
.video-actions {
  display: flex;
  gap: 4px;
  flex-wrap: nowrap;
  align-items: center;

  .action-btn {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 5px 8px;
    border: none;
    background: #0F2035;
    color: #E0E1DD;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s;
    font-size: 12px;
    font-family: inherit;
    white-space: nowrap;

    &:hover {
      background: #415A77;
      transform: translateY(-2px);
    }

    &.active {
      background: #4CC9F0;
      color: #0D1B2A;
      font-weight: 600;
    }

    .el-icon {
      font-size: 16px;
    }

    .dropdown-icon {
      font-size: 12px;
      margin-left: 2px;
    }
  }
}

// 布局面板样式
.layout-panel {
  padding: 15px;
}

.layout-section {
  margin-bottom: 20px;

  &:last-child {
    margin-bottom: 0;
  }
}

.section-title {
  font-size: 13px;
  font-weight: 600;
  color: #E0E1DD;
  margin-bottom: 10px;
  padding-left: 5px;
  border-left: 3px solid #4CC9F0;
}

.layout-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;

  .el-button {
    width: 100%;
  }
}

.custom-grid-controls {
  display: flex;
  align-items: center;
  gap: 10px;
}

/* 视频会议窗口过渡动画 */
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.3s ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

/* 📥 Whisper 模型管理浮动按钮 */
.model-manager-float-btn {
  position: fixed;
  bottom: 80px;
  right: 20px;
  z-index: 1000;
  width: 50px;
  height: 50px;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.15);
  transition: all 0.3s ease;

  &:hover {
    transform: scale(1.1);
    box-shadow: 0 6px 16px rgba(64, 158, 255, 0.3);
  }
}

:deep(.mindmap-edit-dialog) {
  .el-dialog__body {
    padding: 0;
    height: calc(100vh - 55px);
    overflow: hidden;
  }
}

// 原「body 挂载 DOM 提示框」的样式已删除：
// scoped 样式管不到 document.createElement 出来的元素，那段提示一直是不生效的死代码，
// 现在改为 canvas 覆盖层绘制（见 paintMarkerToast / .marker-toast-canvas）。
</style>
