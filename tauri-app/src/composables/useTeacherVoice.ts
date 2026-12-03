import { ref, type Ref } from 'vue'
import { ElMessage } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'

interface UseTeacherVoiceOptions {
  subtitleStore: {
    setRealtimeSubtitle: (text: string) => void
  }
  liveStreamingStore: Record<string, unknown>
  currentLayout: Ref<number>
  isRecording: Ref<boolean>
  showScreenShareDialog: Ref<boolean>
  showAddSourceDialog: Ref<boolean>
  receiverStore: {
    genericReceivers: Array<{
      connected: boolean
      receiverId?: string
      id: string
      name: string
    }>
  }
  handleStartStream: () => void
  handleStopStream: () => void
  handleStartAllCanvasRecording: (source: string) => Promise<void>
  handleStopAllCanvasRecording: () => Promise<void>
  handlePauseAllCanvasRecording: (source: string) => Promise<void>
  handleLayoutChange: (layout: number) => Promise<void>
  handleAddRecordingMarker: () => Promise<void>
  toggleFullscreen: () => Promise<void>
  enableAnnotationForAll: () => void
  disableAnnotation: () => void
}

export function useTeacherVoice(options: UseTeacherVoiceOptions) {
  const {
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
    disableAnnotation,
  } = options

  function handleVoiceStartStream() {
    handleStartStream()
  }

  function handleVoiceStopStream() {
    handleStopStream()
  }

  function handleVoiceStartRecording(event?: { detail?: { source?: string } }) {
    const source = event?.detail?.source === 'ai-gesture' ? 'gesture' : 'voice'
    handleStartAllCanvasRecording(source)
  }

  function handleVoicePauseRecording(event?: { detail?: { source?: string } }) {
    const source = event?.detail?.source === 'ai-gesture' ? 'gesture' : 'voice'
    handlePauseAllCanvasRecording(source)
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
      handleStartAllCanvasRecording('voice')
    }
  }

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

  const handleVoiceAddAnnotationMarker = async () => {
    await handleAddRecordingMarker()
  }

  async function handleVoiceRecognized(data: { text: string }) {
    console.log('[TeacherWindow] 🎤 语音识别结果:', data)

    const text = data.text.trim()
    if (!text) {
      console.log('[TeacherWindow] ⚠️ 未识别到有效内容')
      return
    }

    subtitleStore.setRealtimeSubtitle(text)

    executeVoiceCommand(text)
  }

  function executeVoiceCommand(text: string) {
    const lowerText = text.toLowerCase()

    console.log('[TeacherWindow] 🎯 检查语音命令:', lowerText)

    if (lowerText.includes('开始录制') || lowerText.includes('start recording')) {
      console.log('[TeacherWindow] ✅ 执行: 开始录制')
      handleStartAllCanvasRecording('voice')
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
      handlePauseAllCanvasRecording('voice')
      ElMessage.info('已暂停录制')
      return
    }

    if (lowerText.includes('切换布局') || lowerText.includes('switch layout')) {
      console.log('[TeacherWindow] ✅ 执行: 切换布局')
      const layouts = [1, 2, 3, 4, 5, 7, 10, 11, 12, 13]
      const currentIndex = layouts.indexOf(currentLayout.value)
      const nextIndex = (currentIndex + 1) % layouts.length
      currentLayout.value = layouts[nextIndex]
      ElMessage.success(`已切换到${layouts[nextIndex]}分屏`)
      return
    }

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

    if (lowerText.includes('全屏') || lowerText.includes('fullscreen')) {
      console.log('[TeacherWindow] ✅ 执行: 全屏切换')
      toggleFullscreen()
      return
    }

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

    console.log('[TeacherWindow] ⚠️ 未识别的语音命令:', text)
  }

  return {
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
    executeVoiceCommand,
  }
}
