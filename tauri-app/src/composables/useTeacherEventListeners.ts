import { onMounted, onUnmounted } from 'vue'

export interface UseTeacherEventListenersOptions {
  handleShowAddSourceDialog: () => void
  handleSwitchPanel: (panel: string) => void
  handleOpenVideoMeetingWindow: () => void
  handleCloseVideoMeeting: () => void
  handleOpenAnalysisWindow: () => void
  handleOpenWebWindow: () => void
  handleOpenVisionAnalysis: () => void
  handleOpenExamEvaluator: () => void
  handleOpenExamManagement: () => void
  handleVideoMeetingAudioState: (data: unknown) => void
  handleVoiceStartStream: () => void
  handleVoiceStopStream: () => void
  handleVoiceStartRecording: () => void
  handleVoicePauseRecording: () => void
  handleVoiceStopRecording: () => void
  handleVoiceNextLayout: () => void
  handleVoiceShowDesktop: () => void
  handleVoiceReturnTeaching: () => void
  handleVoiceQuickRecord: () => void
  handleVoiceRemoteShutdown: () => void
  handleVoiceRemoteReboot: () => void
  handleVoiceAddAnnotationMarker: () => void
  handleAddRecordingMarker: () => void
  handleOpenMulticamDialog: () => void
  handleOpenChromakeyDialog: () => void
  handleOpenVrDialog: () => void
  handleOpenAiTracking: () => void
  handleToggleVideoSubtitle: () => void
  handleAiAutoSwitchSource: (data: unknown) => void
  handleAiGestureSceneSwitch: (data: unknown) => void
  handleVirtualOutputFlipChanged: (data: unknown) => void
  showRecordingDialog: { value: boolean }
}

export function useTeacherEventListeners(options: UseTeacherEventListenersOptions) {
  const {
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
  } = options

  const openRecordingManagerHandler = () => {
    showRecordingDialog.value = true
  }

  onMounted(() => {
    window.addEventListener('show-add-source-dialog', handleShowAddSourceDialog)
    window.addEventListener('open-recording-manager', openRecordingManagerHandler)
    window.addEventListener('open-exam-management', handleOpenExamManagement)
    window.addEventListener('switch-panel', handleSwitchPanel)
    window.addEventListener('open-video-meeting-window', handleOpenVideoMeetingWindow)
    window.addEventListener('close-video-meeting', handleCloseVideoMeeting)
    window.addEventListener('open-analysis-window', handleOpenAnalysisWindow)
    window.addEventListener('open-web-window', handleOpenWebWindow)
    window.addEventListener('open-vision-analysis', handleOpenVisionAnalysis)
    window.addEventListener('open-exam-evaluator', handleOpenExamEvaluator)
    window.addEventListener('video-meeting-audio-state', handleVideoMeetingAudioState)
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
    window.addEventListener('add-recording-marker', handleAddRecordingMarker)
    window.addEventListener('open-multicam-dialog', handleOpenMulticamDialog)
    window.addEventListener('open-chromakey-dialog', handleOpenChromakeyDialog)
    window.addEventListener('open-vr-dialog', handleOpenVrDialog)
    window.addEventListener('open-ai-tracking', handleOpenAiTracking)
    window.addEventListener('toggle-video-subtitle', handleToggleVideoSubtitle)
    window.addEventListener('ai-auto-switch-source', handleAiAutoSwitchSource)
    window.addEventListener('ai-gesture-scene-switch', handleAiGestureSceneSwitch)
    window.addEventListener('virtual-output-flip-changed', handleVirtualOutputFlipChanged)
  })

  onUnmounted(() => {
    window.removeEventListener('show-add-source-dialog', handleShowAddSourceDialog)
    window.removeEventListener('open-recording-manager', openRecordingManagerHandler)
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
  })
}
