import { type Ref } from 'vue'

export interface UseTeacherDialogHandlersOptions {
  showVideoMeetingWindow: Ref<boolean>
  showAnalysisWindow: Ref<boolean>
  showWebWindow: Ref<boolean>
  showVisionAnalysis: Ref<boolean>
  showAiTracking: Ref<boolean>
  showMulticamDialog: Ref<boolean>
  showVirtualBackgroundDialog: Ref<boolean>
  showVrDialog: Ref<boolean>
  toggleVideoSubtitle: () => void
}

export interface UseTeacherDialogHandlersReturn {
  handleOpenVideoMeetingWindow: () => void
  handleCloseVideoMeeting: () => void
  handleOpenAnalysisWindow: () => void
  handleOpenWebWindow: () => void
  handleOpenVisionAnalysis: () => void
  handleOpenExamEvaluator: () => void
  handleOpenMulticamDialog: () => void
  handleOpenChromakeyDialog: () => void
  handleOpenVrDialog: () => void
  handleOpenAiTracking: () => void
  handleToggleVideoSubtitle: () => void
}

export function useTeacherDialogHandlers(
  options: UseTeacherDialogHandlersOptions
): UseTeacherDialogHandlersReturn {
  const {
    showVideoMeetingWindow,
    showAnalysisWindow,
    showWebWindow,
    showVisionAnalysis,
    showAiTracking,
    showMulticamDialog,
    showVirtualBackgroundDialog,
    showVrDialog,
    toggleVideoSubtitle
  } = options

  const handleOpenVideoMeetingWindow = () => {
    showVideoMeetingWindow.value = true
  }

  const handleCloseVideoMeeting = () => {
    showVideoMeetingWindow.value = false
  }

  const handleOpenAnalysisWindow = () => {
    showAnalysisWindow.value = true
  }

  const handleOpenWebWindow = () => {
    showWebWindow.value = true
  }

  const handleOpenVisionAnalysis = () => {
    showVisionAnalysis.value = true
  }

  const handleOpenExamEvaluator = () => {
    showVisionAnalysis.value = true
  }

  const handleOpenMulticamDialog = () => {
    showMulticamDialog.value = true
  }

  const handleOpenChromakeyDialog = () => {
    showVirtualBackgroundDialog.value = true
  }

  const handleOpenVrDialog = () => {
    showVrDialog.value = true
  }

  const handleOpenAiTracking = () => {
    showAiTracking.value = true
  }

  const handleToggleVideoSubtitle = () => {
    toggleVideoSubtitle()
  }

  return {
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
  }
}
