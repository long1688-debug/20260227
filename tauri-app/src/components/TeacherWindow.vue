<template>
  <div
    class="teacher-window"
    :class="{ 'license-pending': !licenseVerified }"
  >
    <!-- 许可证验证 -->
    <LicenseGuard
      v-if="!licenseVerified"
      @license-verified="onLicenseVerified"
      @license-failed="onLicenseFailed"
      @trial-expired="onTrialExpired"
    />

    <!-- 主教师界面 -->
    <template v-else>
      <DefaultLayout>
        <!-- 标题栏 -->
        <template #titlebar>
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
        </template>

        <!-- 视频区域 -->
        <template #canvas>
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
                @distribute="handleDistributeSource"
              />

              <!-- 全局批注画布（覆盖整个视频区域，通过 annotationStore 控制显隐） -->
              <AnnotationCanvas
                @annotation-start="handleAnnotationStart"
                @annotation-end="handleAnnotationEnd"
              />

              <!-- 🆕 实时字幕叠加层（画布底部居中，双语显示，随录制帧一同写入视频） -->
              <GlobalSubtitle />

              <!-- 💡 全局覆盖层组件（显示在视频区域内） -->
              <TimerOverlay />
              <CountdownOverlay />
              <LogoOverlay />
              <SpotlightOverlay />
              <CastQrcodeOverlay />

              <!-- 🎯 打点标记画面提示层（canvas 实现：既显示在画面上，也会被区域流合成进录制） -->
              <canvas
                ref="markerToastCanvasRef"
                class="marker-toast-canvas"
                aria-hidden="true"
              />
        </template>

        <!-- 信号源预览栏 -->
        <template #preview>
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
        </template>

        <!-- 右侧边栏（拉通到最底部） -->
        <template #sidepanel>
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
          @open-assignment-panel="showAssignmentPanel = true"
          @open-multi-site-panel="showMultiSitePanel = true"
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

        </SidePanel>
        </template>
      </DefaultLayout>

      <!-- 全局对话框和组件 -->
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
        v-model="showAssignmentPanel"
        title=""
        fullscreen
        :close-on-click-modal="true"
        class="assignment-dialog"
        :z-index="2000"
        append-to-body
        :show-close="false"
      >
        <SourceReceiverAssignmentPanel
          @close="showAssignmentPanel = false"
        />
      </el-dialog>
      <el-dialog
        v-model="showMultiSitePanel"
        title=""
        fullscreen
        :close-on-click-modal="true"
        class="multi-site-dialog"
        :z-index="2000"
        append-to-body
        :show-close="false"
      >
        <MultiSiteInteractionPanel
          @close="showMultiSitePanel = false"
        />
      </el-dialog>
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
      <DistributeDialog
        v-model="showDistributeDialog"
        :source="distributeSource"
      />
      <el-dialog
        v-model="showSourceProperties"
        title="信号源属性"
        fullscreen
      >
        <div
          v-if="editingSource"
          class="source-properties"
        >
          <el-form
            :model="editingSource"
            label-width="110px"
          >
            <el-form-item label="名称">
              <el-input v-model="editingSource.name" />
            </el-form-item>
            <el-form-item label="类型">
              <el-input
                :model-value="sourceInfo.typeLabel"
                disabled
              />
            </el-form-item>
            <template v-if="sourceInfo.isNetwork">
              <el-form-item label="视频流 URL">
                <el-input v-model="editingSource.streamUrl" placeholder="RTSP / RTMP / HTTP 流地址" />
              </el-form-item>
              <el-form-item label="ONVIF URL">
                <el-input v-model="editingSource.onvifUrl" placeholder="http://192.168.1.64/onvif/device_service" />
              </el-form-item>
              <el-form-item label="用户名">
                <el-input v-model="editingSource.username" />
              </el-form-item>
              <el-form-item label="密码">
                <el-input v-model="editingSource.password" type="password" show-password />
              </el-form-item>
              <el-form-item label="通道">
                <el-input-number v-model="editingSource.channel" :min="0" :max="64" />
              </el-form-item>
            </template>
          </el-form>

          <el-divider content-position="left">
            设备信息
          </el-divider>

          <el-descriptions
            :column="2"
            border
          >
            <el-descriptions-item
              v-for="item in sourceInfo.rows"
              :key="item.label"
              :label="item.label"
              :span="item.span || 1"
            >
              {{ item.value }}
            </el-descriptions-item>
          </el-descriptions>
        </div>
        <template #footer>
          <el-button @click="showSourceProperties = false">取消</el-button>
          <el-button
            type="primary"
            @click="saveSourceProperties"
          >保存</el-button>
        </template>
      </el-dialog>
      <ScreenShareDialog
        v-model="showScreenShareDialog"
        @start="handleScreenShareStart"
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
        fullscreen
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
    </template>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted, nextTick, watch, onErrorCaptured } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessage } from 'element-plus'
import { Close, FullScreen, ScaleToOriginal } from '@element-plus/icons-vue'
import { useTrainingStore } from '@/stores/trainingStore'
import TitleBar from './TitleBar.vue'
import { audioMixer } from '@/utils/audioMixer'
import { buildLocalCameraVideoConstraints, getActualVideoSize, peekSharedCameraStream } from '@/utils/sharedCameraStream'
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
import GlobalSubtitle from './teacher-window/video/GlobalSubtitle.vue'
import SourcePreviewBar from './teacher-window/layout/SourcePreviewBar.vue'
import TimerOverlay from './teacher-window/overlays/TimerOverlay.vue'
import CountdownOverlay from './teacher-window/overlays/CountdownOverlay.vue'
import LogoOverlay from './teacher-window/overlays/LogoOverlay.vue'
import SpotlightOverlay from './teacher-window/overlays/SpotlightOverlay.vue'
import CastQrcodeOverlay from './teacher-window/overlays/CastQrcodeOverlay.vue'
import SidePanel from './teacher-window/SidePanel.vue'
import RecordingManagerDialog from './teacher-window/dialogs/RecordingManagerDialog.vue'
import SourceReceiverAssignmentPanel from './teacher-window/panels/SourceReceiverAssignmentPanel.vue'
import DefaultLayout from '@/layouts'
import MultiSiteInteractionPanel from './teacher-window/panels/MultiSiteInteractionPanel.vue'
import ExamManagementPanel from './ExamManagementPanel.vue'
import SettingsDialog from './teacher-window/dialogs/SettingsDialog.vue'
import SubtitleManagerDialog from './teacher-window/dialogs/SubtitleManagerDialog.vue'
import AddSourceDialog from './teacher-window/dialogs/AddSourceDialog.vue'
import DistributeDialog from './teacher-window/dialogs/DistributeDialog.vue'
// 🎯 预留功能组件（多机位、VR录制、色键抠像、视频转字幕）
import MulticamDialog from './teacher-window/dialogs/MulticamDialog.vue'
import VrRecordingDialog from './teacher-window/dialogs/VrRecordingDialog.vue'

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
// 🎯 实时字幕（全局单例：Whisper 语音识别 + 大模型翻译）
import { useRealtimeSubtitle } from '@/composables/useRealtimeSubtitle'

// ============================================
// Pinia Stores - 状态管理
// ============================================
import { useStudentStore, useTaskStore, useVisionStore, useSourceStore, useReceiverStore } from '@/stores'
import { useMultiSiteStore } from '@/stores/multiSiteStore'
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

import { useTeacherWebSocket } from '@/composables/useTeacherWebSocket'
import { useTeacherLicense } from '@/composables/useTeacherLicense'
import { useTeacherWindowControl } from '@/composables/useTeacherWindowControl'
import { useTeacherScreenShare } from '@/composables/useTeacherScreenShare'
import { useTeacherSubtitle } from '@/composables/useTeacherSubtitle'
import { useTeacherMobileCast } from '@/composables/useTeacherMobileCast'
import { useTeacherVision } from '@/composables/useTeacherVision'
import { useTeacherRender } from '@/composables/useTeacherRender'
import { useTeacherMindmap } from '@/composables/useTeacherMindmap'
import { useTeacherStudentTask } from '@/composables/useTeacherStudentTask'
import { useTeacherAudio } from '@/composables/useTeacherAudio'
import { useTeacherSceneLayout } from '@/composables/useTeacherSceneLayout'
import { useTeacherRecording } from '@/composables/useTeacherRecording'
import { useTeacherVoice } from '@/composables/useTeacherVoice'
import { useTeacherSourceProperties } from '@/composables/useTeacherSourceProperties'
import { useTeacherUtils } from '@/composables/useTeacherUtils'
import { useTeacherSource } from '@/composables/useTeacherSource'
import { useTeacherEventListeners } from '@/composables/useTeacherEventListeners'
import { useTeacherDialogHandlers } from '@/composables/useTeacherDialogHandlers'
import { useTeacherSourceWatch } from '@/composables/useTeacherSourceWatch'
import { useTeacherSettingsHandlers } from '@/composables/useTeacherSettingsHandlers'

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
const multiSiteStore = useMultiSiteStore()

const { connectToNodeServer, disconnectFromNodeServer } = useTeacherWebSocket(receiverStore)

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

const { selectRecordingPath, handleSaveSettings, handleResetSettings } = useTeacherSettingsHandlers({
  settings,
  recordingConfig,
  saveSettings,
  resetSettings
})

// 🎯 全局录制管理（画布全局录制 + 音频选择）
const globalRecording = useGlobalRecording()

// 🎯 打点标记管理
const recordingMarkers = useRecordingMarkers()

// 🎯 实时字幕（全局单例：语音识别 + 翻译）
const realtimeSubtitle = useRealtimeSubtitle()

// ============================================
// 初始化 Pinia Stores
// ============================================
// Stores 已在上方提前初始化

const { licenseVerified, onLicenseVerified, onLicenseFailed, onTrialExpired, handleTrialExpired } = useTeacherLicense()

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

// 将画布源映射转换为VideoGrid所需的格式
const mappedCanvasSources = computed(() => {
  // 保持原有的映射逻辑，用于兼容目的（当useRenderEngine为false时）
  return allSources.value.filter(source => {
    // 检查这个源是否在当前布局的canvasSourceMap中
    return Object.values(canvasSourceMap.value).some(id => id === source.id)
  })
})

const {
  isMaximized,
  maximizedIndex,
  customGridCount,
  MAX_CUSTOM_GRID_COUNT,
  getLayoutKey,
  saveCurrentLayoutState,
  restoreLayoutState,
  clearAllVideoPreviews,
  getVisibleCanvasIndices,
  handleSceneChange,
  handleAddScene,
  handleRemoveScene,
  handleRenameScene,
  handleDuplicateScene,
  handleLayoutChange,
  handleDoubleClick,
  handleToggleMaximize,
  getCanvasSourceId,
  getCanvasVideoSource,
  isHiddenInLayout,
  gridStyle
} = useTeacherSceneLayout({
  sourceStore,
  canvasSourceMap,
  videoPreviews,
  currentLayout,
  assignSource,
  saveToStorage,
  addVideoSource,
  removeVideoSource,
  setCanvasSource,
  allSources,
  dragVideoPreviews,
  currentSceneId,
  scenes,
  layoutStates,
  canvasStore,
  addScene,
  removeScene,
  duplicateScene
})

const {
  renderEngineRef,
  selectedCameraId,
  activeSources,
  renderLayoutType,
  isDrawingMode,
  useRenderEngine,
  isRenderReady,
  mappedRenderSources,
  onRenderReady,
  onRenderError,
  onSourceReady,
  onSourceError,
  onRenderElementClick,
  toggleDrawingMode,
  captureScreen,
  switchRenderLayout,
  addSourceToRender,
  removeSourceFromRender,
  selectCamera,
  toggleRenderEngine,
  handleVirtualOutputFlipChanged,
  convertLayoutType
} = useTeacherRender({
  sourceStore,
  canvasSourceMap,
  currentLayout,
  allSources,
  getVisibleCanvasIndices
})

// convertLayoutType 已从 useTeacherRender composable 导入

// ============================================
// 音频监控相关状态
// ============================================
const {
  enableAudioMonitor,
  enableTerminalMute,
  enableAudioNoiseReduction,
  activeAudioSource,
  onMicrophoneToggle,
  onMicrophoneVolumeChange,
  onVideoAudioToggle,
  onVideoAudioVolumeChange,
  updateSourceAudioState,
  checkAllAudioStates,
  handleCanvasSourceChange,
  handleLocalVideoAudioChange,
  handleSystemAudioChange,
  handleMicrophoneChange,
  handleSpeakerChange,
  handleVideoMeetingAudioState
} = useTeacherAudio({
  audioStore,
  audioMixer,
  sourceStore,
  mediaStore,
  canvasSourceMap,
  allSources,
  recordingConfig,
  globalRecording,
  toggleAudioMicrophone
})

// ============================================
// 学生、任务等管理状态
// ============================================
const {
  activeTab,
  students,
  tasks,
  trainings,
  analysisResults,
  handRaiseNotifications,
  handRaiseSound,
  addStudent,
  answerHand,
  viewDetail,
  kickStudent,
  addTask,
  viewTaskDetail,
  startTraining,
  viewTraining,
  submitTraining,
  anyHandRaised,
  firstHandRaisedStudentName,
  handleHandRaiseAccept,
  handleHandRaiseReject,
  handleCloseNotification
} = useTeacherStudentTask(studentStore, taskStore, trainingStore)

// ============================================
// 直播相关状态
// ============================================
const isLive = ref(false)
const liveStreamUrl = ref('')

// ============================================
// 举手相关状态
// ============================================

// ============================================
// 服务器状态相关
// ============================================
// 服务器状态已移至服务端管理

// ============================================
// Web 功能导航
// ============================================
// ============================================
// 布局变化监听（已迁移到 useTeacherSceneLayout composable）
// ============================================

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

const showVirtualBackgroundDialog = ref(false)

const playbackVideoUrl = ref('')
const playbackVideoPath = ref('')
const sidePanelRef = ref(null)

// 视频会议窗口
const showVideoMeetingWindow = ref(false)

// 布局选项（已迁移到 useTeacherSceneLayout composable）

// 基础功能对话框
// showRecordingDialog 已从 useRecording 导入
// showSettingsDialog 已从 useSettings 导入
// showPlaybackDialog 已从 useRecording 导入
const showSubtitleDialog = ref(false)
const showExamManagementDialog = ref(false)
const isExamManagementMaximized = ref(true)

/** 信号源属性编辑对话框 */
const showSourceProperties = ref(false)
const editingSource = ref(null)

const showSubtitleEditDialog = ref(false)
const showSubtitleImportDialog = ref(false)
const showVideoToSubtitleDialog = ref(false)
const showScreenShareDialog = ref(false)

const handleOpenExamManagement = () => {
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


// 字幕编辑相关
const exportedSubtitles = ref([])

// 自由布局自定义格子数量
const handleCustomCountChange = (value) => {
  console.log('[TeacherWindow] 自定义格子数量变更:', value)
  ElMessage.success(`自定义格子数量已设置为 ${value}`)
}

// 字幕状态
// 字幕管理相关状态
const {
  importedSubtitles,
  editingSubtitle,
  globalSubtitle,
  subtitleVisible,
  currentSubtitleText,
  generatedSubtitles,
  activeSubtitleTab,
  exportFormat,
  exporting,
  exportPreview,
  selectedVideoIndex,
  previewVideos,
  exportAllSubtitles,
  importSubtitles,
  handleSubtitleImport,
  parseSRT,
  parseTXT,
  confirmImportSubtitles,
  editSubtitle,
  saveEditedSubtitle,
  deleteSubtitle,
  showSubtitleManager,
  clearAllSubtitles,
  clearSubtitles,
  exportSubtitles,
  exportToSRT,
  exportToJSON,
  exportToTXT,
  toggleVideoSubtitle,
  onPreviewVideoSelected,
  totalSubtitleCount,
  avgSubtitleCount,
  totalDuration,
  handleExportSubtitles,
  handleImportSubtitles,
  handleClearSubtitles,
  handleEditSubtitle,
  handleDeleteSubtitle
} = useTeacherSubtitle({
  subtitleStore,
  realtimeSubtitle,
  showSubtitleDialog,
  showSubtitleImportDialog,
  showSubtitleEditDialog,
  showVideoToSubtitleDialog
})

// 网络质量详情
const currentNetworkDetail = ref(null)



const {
  isRecording,
  isRecordingPaused,
  isPreviewRecording,
  sourcePreviewBarRef,
  previewRecordTime,
  canvasRecordTime,
  isInteractiveRecording,
  interactiveRecordTime,
  multiSiteSessions,
  markerToastCanvasRef,
  isStartingStream,
  multicamSessionId,
  chromakeyConfig,
  VIDEO_DISPLAY_AREA_SELECTOR,
  resolveVideoDisplayArea,
  handleStartAllCanvasRecording,
  handlePauseAllCanvasRecording,
  handleStopAllCanvasRecording,
  handleAddRecordingMarker,
  handlePreviewRecordingChange,
  handleTogglePreviewRecording,
  handleRecordingCommand,
  handleStartStream,
  handleStopStream,
  handleStartRecording,
  handleRecordAudioSourceChange,
  handlePauseRecording,
  handleStopRecording,
  handleStartRtmpStream,
  handleStopRtmpStream,
  handleStartMultiRecording,
  stopMarkerToastLoop,
  clearMarkerToast,
  showMarkerNotification,
  playRecording,
  exportRecording,
  deleteRecording,
  loadRecordings,
  filteredRecordings,
  handleMulticamSwitchCamera,
  handleMulticamStart,
  handleVrStart,
  handleVirtualBackgroundApply,
  handleRecordingChanged,
  handleOpenPlayback,
  startLive,
  stopLive
} = useTeacherRecording({
  recordingConfig,
  globalRecording,
  recordingMarkers,
  canvasStore,
  liveStreamingStore,
  sidePanelRef,
  settings,
  showRecordingDialog,
  showPlaybackDialog,
  recordings,
  recordingFilter,
  startRtmpStream,
  stopRtmpStream,
  loadRecordingsFromComposable,
  deleteRecordingFromComposable,
  exportRecordingFromComposable,
  startMulticamRecording,
  stopMulticamRecording,
  vrRecordingState,
  startVrRecording,
  stopVrRecording,
  multiSiteStore,
  switchCamera,
  currentRecordingSession,
  canvasRecordingStates,
  showVirtualBackgroundDialog,
  showVrDialog,
  showMulticamDialog,
  playbackVideoPath,
  playbackVideoUrl
})

// 全局批注相关（通过 annotationStore 统一管理）
const isAnnotationEnabled = computed(() => annotationStore.enabled)

// 录制控制面板
// 互动录制处理函数
const handleStartInteractiveRecording = () => {
  isInteractiveRecording.value = true
  handleStartRecording()
  console.log('[TeacherWindow] 互动录制已启动')
}

const handleStopInteractiveRecording = () => {
  isInteractiveRecording.value = false
  handleStopRecording()
  console.log('[TeacherWindow] 互动录制已停止')
}

// 画面投屏分配面板
const showAssignmentPanel = ref(false)
const showMultiSitePanel = ref(false)

// ============================================
// 暴露全局方法供子组件调用
// ============================================

const { minimize, maximize, close, toggleFullscreen } = useTeacherWindowControl()

// ============================================
// VideoHeader 按钮功能实现
// ============================================



// 启动 ASR (语音识别转字幕)
// 统一走全局实时字幕：识别结果写入 subtitleStore，由 GlobalSubtitle 渲染，
// 并同步叠加进录制帧，避免多套识别服务重复占用麦克风
const startASRForAll = async () => {
  try {
    await realtimeSubtitle.toggleRealtimeSubtitle()
  } catch (error) {
    console.error('[TeacherWindow] 切换语音识别失败:', error)
    ElMessage.error('操作失败')
  }
}

// 打开视频转字幕对话框
const openVideoToSubtitleDialog = () => {
  showVideoToSubtitleDialog.value = true
  console.log('[TeacherWindow] 打开视频转字幕对话框')
}

const { startScreenShare, stopScreenShare, screenShareStream, screenShareSourceId, handleScreenShareStart } = useTeacherScreenShare({
  addVideoSource,
  removeVideoSource,
  showScreenShareDialog
})

// ============================================
// 信号源管理相关计算属性
// ============================================



// ============================================
// 信号源管理相关方法
// ============================================






// ============================================
// 布局状态管理方法（已迁移到 useTeacherSceneLayout composable）
// ============================================


// ============================================
// 布局切换处理（已迁移到 useTeacherSceneLayout composable）
// ============================================

// 🆕 统一渲染架构处理函数



// ============================================
// 设置对话框相关方法（已迁移到 useTeacherSettingsHandlers composable）
// ============================================


// ============================================
// 视觉分析相关方法（已迁移到 useTeacherVision composable）
// ============================================
const {
  showVisionAnalysis,
  showAiTracking,
  showAnalysisWindow,
  showWebWindow,
  isAnalyzing,
  detectionMode,
  networkStatus,
  preloadYolo,
  startAnalysis,
  stopAnalysis,
  updateDetectionMode,
  getDetectionModeText,
  getNetworkStatusText,
  getAnalysisTypeTag,
  handleAiAutoSwitchSource,
  handleAiGestureSceneSwitch
} = useTeacherVision({
  visionStore,
  currentLayout,
  handleSceneChange: (sceneId) => {
    if (typeof handleSceneChange === 'function') {
      handleSceneChange(sceneId)
    }
  },
  sourceStore,
  playbackVideoRef,
  canvasSourceMap,
  setCanvasSource,
  getVisibleCanvasIndices
})

// ============================================
// 服务管理相关方法
// ============================================
// 服务状态监控已移至服务端


// ============================================
// 直播相关方法
// ============================================

// startLive/stopLive 已从 useTeacherRecording composable 导入

// ============================================
// 事件处理
// ============================================

// 处理标注开始
const handleAnnotationStart = () => {
  console.debug('[TeacherWindow] 标注开始')
}

// 处理标注结束
const handleAnnotationEnd = () => {
  console.debug('[TeacherWindow] 标注结束')
}

// handleScreenShareStart 已从 useTeacherScreenShare composable 导入

// handleSaveSettings 已从 useTeacherSettingsHandlers composable 导入
// handleResetSettings 已从 useTeacherSettingsHandlers composable 导入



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
// 显示网络质量详情
const handleShowNetworkDetail = (detail) => {
  currentNetworkDetail.value = detail
  showNetworkDetailDialog.value = true
}




const {
  startMobileScreenCapture,
  captureMobileScreenViaWiFi,
  captureMobileScreenViaUSB,
  captureMobileScreenViaQRCode
} = useTeacherMobileCast({ sourceStore, addVideoSource, showScreenShareDialog })

const {
  currentPage,
  pageSize,
  previewVideoRefs,
  scannerDevicesList,
  captureDevicesList,
  localDevices,
  showNetworkDetailDialog,
  renameSourceTarget,
  sourceTypeOptions,
  showAddSourceDialog,
  showRenameSourceDialog,
  showDistributeDialog,
  distributeSource,
  localVideoSources,
  paginatedSources,
  totalPages,
  onDragOver,
  onDragLeave,
  onDrop,
  handlePipDrop,
  handlePipDragOver,
  handlePipDragLeave,
  handleSetVideoPreviewRef,
  handleSetPipRef,
  handleDropSource,
  handleClearCell,
  handleDistributeSource,
  handleVideoGridDrop,
  refreshAllCameras,
  enableAnnotationForAll,
  disableAnnotation,
  removeFromPreview,
  openRenameDialog,
  syncCanvasSourceToAllSources,
  handleShowAddSourceDialog,
  loadCaptureDevices,
  loadLocalCameraDevices,
  handleVideoDrop,
  handleDragStart,
  handleDragEnd,
  processMouseDown,
  processTouchStart,
  handleOpenRenameSource,
  handleAddToPreview,
  handleRemoveFromPreview,
  handleDeleteSource,
  handleSubmitNewSource,
  cleanUrl,
  buildDefaultSourceName,
  buildUniqueSourceName,
  loadPersistedCameras,
  handleUpdateNetworkCamera,
  startBackgroundNetworkCameraConnection,
  detectCameraBrand,
  triggerPreviewReload,
  handleRenameSource,
  handlePreviewSeeked,
  handleRemoveSource,
  handlePreviewTimeUpdate,
  handlePreviewLoadedMetadata,
  handlePreviewPlay,
  handlePreviewPause
} = useTeacherSource({
  sourceStore,
  canvasSourceMap,
  videoPreviews,
  currentLayout,
  addVideoSource,
  removeVideoSource,
  setCanvasSource,
  togglePip,
  setVideoPreviewRef,
  videoPreviewRefs,
  assignSource,
  saveToStorage,
  allSources,
  dragOverIndex,
  draggedSourceType,
  isDraggingSource,
  currentSelectedSource,
  handleMouseDown,
  handleDrop,
  cloneSourceForCanvas,
  setCurrentSelectedSource,
  setVideoPreviews,
  getVisibleCanvasIndices,
  mappedCanvasSources,
  annotationStore,
  videoSourceManager,
  resolveRtsp,
  unregisterSlaveVideo,
  clearMasterVideo,
  seekAll,
  onTouchStart,
  ptzStore
})

const {
  editingSourceMedia,
  readSourceMediaInfo,
  normalizeCodecName,
  resolveCameraType,
  resolveCodec,
  sourceInfo,
  handleShowSourceProperties,
  saveSourceProperties
} = useTeacherSourceProperties({
  sourceStore,
  canvasStore,
  editingSource,
  showSourceProperties,
  peekSharedCameraStream,
  handleUpdateNetworkCamera
})

const {
  handleVoiceStartStream,
  handleVoiceStopStream,
  handleVoiceStartRecording,
  handleVoicePauseRecording,
  handleVoiceStopRecording,
  handleVoiceNextLayout,
  handleVoiceShowDesktop,
  handleVoiceReturnTeaching,
  handleVoiceQuickRecord,
  handleVoiceRemoteShutdown,
  handleVoiceRemoteReboot,
  handleVoiceAddAnnotationMarker,
  handleVoiceRecognized,
  executeVoiceCommand
} = useTeacherVoice({
  subtitleStore,
  liveStreamingStore,
  currentLayout,
  isRecording,
  showScreenShareDialog,
  showAddSourceDialog,
  receiverStore,
  handleStartStream,
  handleStopStream,
  handleStartAllCanvasRecording,
  handleStopAllCanvasRecording,
  handlePauseAllCanvasRecording,
  handleLayoutChange,
  handleAddRecordingMarker,
  toggleFullscreen,
  enableAnnotationForAll,
  disableAnnotation
})

const {
  mindmapEditDialog,
  handleEditMindmap,
  handleMindmapSave,
  onMindmapEditClose
} = useTeacherMindmap({
  sourceStore,
  canvasSourceMap,
  currentLayout,
  allSources,
  mappedCanvasSources,
  getVisibleCanvasIndices,
  assignSource
})

const {
  openExternal,
  openWebFeature,
  formatFocus,
  getNetworkQualityTag,
  getNetworkQualityLabel,
  getSourceTypeTag,
  getSourceTypeLabel,
  formatTime,
  formatPreviewTime,
  parseTimeToSeconds,
  getNetworkQuality,
  getSourceTypeIcon,
  handleSwitchPanel,
  exposeDebugTools
} = useTeacherUtils({
  sourceStore,
  networkQuality,
  showAssignmentPanel,
  showMultiSitePanel,
  activeTab,
  generatedSubtitles,
  currentSubtitleText,
  videoPreviews,
  canvasSourceMap,
  pipVisible,
  currentLayout
})

// ============================================
// 生命周期钩子
// ============================================

// ==================== 事件处理函数（用于正确清理事件监听器）====================

const {
  handleOpenVideoMeetingWindow,
  handleCloseVideoMeeting,
  handleOpenAnalysisWindow,
  handleOpenWebWindow,
  handleOpenVisionAnalysis,
  handleOpenExamEvaluator,
  handleOpenMulticamDialog,
  handleOpenChromakeyDialog,
  handleOpenVrDialog,
  handleOpenAiTracking,
  handleToggleVideoSubtitle
} = useTeacherDialogHandlers({
  showVideoMeetingWindow,
  showAnalysisWindow,
  showWebWindow,
  showVisionAnalysis,
  showAiTracking,
  showMulticamDialog,
  showVirtualBackgroundDialog,
  showVrDialog,
  toggleVideoSubtitle
})

onMounted(() => {
  console.log('[TeacherWindow] 组件已挂载')
  loadSettings()
  loadRecordingTemplates()
  loadRecordings()
  loadCaptureDevices()
  loadLocalCameraDevices()
  loadPersistedCameras()
  exposeDebugTools()

  window.teacherWindowAudioSettings = {
    enableAudioMonitor: enableAudioMonitor,
    enableTerminalMute: enableTerminalMute,
    enableAudioNoiseReduction: enableAudioNoiseReduction,
    participantMuted: null
  }

  initWhisperModelManager()

  startBackendServer()
    .then((pid) => console.log('[TeacherWindow] ✅ 后端服务已启动, PID=', pid))
    .catch((err) => console.warn('[TeacherWindow] ⚠️ 后端服务启动失败:', err))

  connectToNodeServer()
})

useTeacherEventListeners({
  handleShowAddSourceDialog,
  handleSwitchPanel,
  handleOpenVideoMeetingWindow,
  handleCloseVideoMeeting,
  handleOpenAnalysisWindow,
  handleOpenWebWindow,
  handleOpenVisionAnalysis,
  handleOpenExamEvaluator,
  handleOpenExamManagement,
  handleVideoMeetingAudioState,
  handleVoiceStartStream,
  handleVoiceStopStream,
  handleVoiceStartRecording,
  handleVoicePauseRecording,
  handleVoiceStopRecording,
  handleVoiceNextLayout,
  handleVoiceShowDesktop,
  handleVoiceReturnTeaching,
  handleVoiceQuickRecord,
  handleVoiceRemoteShutdown,
  handleVoiceRemoteReboot,
  handleVoiceAddAnnotationMarker,
  handleAddRecordingMarker,
  handleOpenMulticamDialog,
  handleOpenChromakeyDialog,
  handleOpenVrDialog,
  handleOpenAiTracking,
  handleToggleVideoSubtitle,
  handleAiAutoSwitchSource,
  handleAiGestureSceneSwitch,
  handleVirtualOutputFlipChanged,
  showRecordingDialog
})

useTeacherSourceWatch({
  sourceStore,
  videoPreviews,
  canvasSourceMap,
  currentLayout,
  addVideoSource,
  removeVideoSource,
  getVisibleCanvasIndices,
  assignSource
})

onUnmounted(() => {
  console.log('[TeacherWindow] 组件即将卸载')
  if (speechRecognition && speechRecognition.stop) {
    speechRecognition.stop()
  }
  if (screenShareStream.value) {
    stopScreenShare()
  }

  stopMarkerToastLoop()
  disconnectFromNodeServer()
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
  background: var(--oem-app-bg, #05070C);
  color: #FFFFFF;
  overflow: hidden;
}

.teacher-window.license-pending {
  background: transparent;
}

.exam-dialog-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 24px;
  height: 24px;
}

.exam-dialog-title {
  color: var(--oem-text, #D6DFE9);
  font-size: 14px;
  font-weight: 600;
}

.exam-dialog-actions {
  display: flex;
  align-items: center;
  gap: 2px;

  :deep(.el-button) {
    color: #9baec2;
    padding: 4px;
    width: 44px;
    height: 44px;

    &:hover, &:active {
      color: var(--oem-primary, #3B82F6);
      background: var(--oem-panel-bg, #0A0F18);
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
  color: var(--oem-text, #D6DFE9);
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
}

:global(.exam-management-dialog .el-dialog__header),
:global(.el-dialog.exam-management-dialog .el-dialog__header) {
  margin: 0 !important;
  padding: 4px 12px !important;
  background: var(--oem-app-bg, #05070C);
  border-bottom: 1px solid var(--oem-border, #1B2432);
  min-height: 28px !important;
  height: 28px !important;
}

:global(.exam-management-dialog .el-dialog__body),
:global(.el-dialog.exam-management-dialog .el-dialog__body) {
  flex: 1;
  min-height: 0;
  padding: 16px 20px 20px;
  overflow: hidden;
  background: var(--oem-panel-bg, #0A0F18);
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

// 🆕 渲染引擎覆盖层样式
.render-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background: var(--oem-app-bg, #05070C);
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
  width: 48px;
  height: 48px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(52, 152, 219, 0.8);
  border: none;
  border-radius: 8px;
  font-size: 22px;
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
    gap: 4px;
    padding: 10px 14px;
    border: none;
    background: var(--oem-panel-bg-2, #0E1522);
    color: var(--oem-text, #D6DFE9);
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s;
    font-size: 14px;
    font-family: inherit;
    white-space: nowrap;
    min-height: 44px;

    &:hover {
      background: var(--oem-hover, #16202E);
      transform: translateY(-2px);
    }

    &.active {
      background: var(--oem-primary, #3B82F6);
      color: var(--oem-app-bg, #05070C);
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
  color: var(--oem-text, #D6DFE9);
  margin-bottom: 10px;
  padding-left: 5px;
  border-left: 3px solid var(--oem-primary, #3B82F6);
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
