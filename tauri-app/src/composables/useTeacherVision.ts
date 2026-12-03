import { ref, computed, type Ref } from 'vue'
import { ElMessage } from 'element-plus'

interface UseTeacherVisionOptions {
  visionStore: any
  sourceStore: any
  currentLayout: Ref<number>
  handleSceneChange: (sceneId: string) => void
  playbackVideoRef: Ref<HTMLVideoElement | null>
  canvasSourceMap: Ref<Record<number, string>>
  setCanvasSource: (slot: number, source: any) => void
  getVisibleCanvasIndices: (layout: number) => number[]
}

export function useTeacherVision(options: UseTeacherVisionOptions) {
  const {
    visionStore,
    sourceStore,
    currentLayout,
    handleSceneChange,
    playbackVideoRef,
    canvasSourceMap,
    setCanvasSource,
    getVisibleCanvasIndices
  } = options

  const showVisionAnalysis = ref(false)
  const showAiTracking = ref(false)
  const showAnalysisWindow = ref(false)
  const showWebWindow = ref(false)
  const isAnalyzing = ref(false)
  const detectionMode = ref('online')
  const networkStatus = ref(navigator.onLine)

  window.addEventListener('online', () => {
    networkStatus.value = true
    ElMessage.success('网络已连接')
  })
  window.addEventListener('offline', () => {
    networkStatus.value = false
    ElMessage.warning('网络已断开，将使用本地模式')
  })

  const preloadYolo = async (): Promise<boolean> => {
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
    } catch (error: any) {
      console.error('[TeacherWindow] YOLO 预加载失败:', error)
      ElMessage.error('YOLO 模型加载失败: ' + error.message)
      return false
    }
  }

  const startAnalysis = async (): Promise<void> => {
    if (isAnalyzing.value) {
      ElMessage.warning('分析正在进行中')
      return
    }

    try {
      const loaded = await preloadYolo()
      if (!loaded) {
        return
      }

      visionStore.setConfig({ yoloThreshold: 0.6 })

      const videoElement = playbackVideoRef.value
      if (!videoElement) {
        ElMessage.error('未找到视频元素')
        return
      }

      isAnalyzing.value = true
      ElMessage.success('视觉分析已开始')

      const analyzeLoop = async () => {
        if (!isAnalyzing.value) { return }

        try {
          const canvas = document.createElement('canvas')
          canvas.width = videoElement.videoWidth || 640
          canvas.height = videoElement.videoHeight || 480
          const ctx = canvas.getContext('2d')

          if (videoElement.readyState >= 2) {
            ctx!.drawImage(videoElement, 0, 0, canvas.width, canvas.height)
            await visionStore.analyzeFrame(canvas)
          }
        } catch (error) {
          console.error('[TeacherWindow] 帧分析失败:', error)
        }

        if (isAnalyzing.value) {
          setTimeout(analyzeLoop, 500)
        }
      }

      analyzeLoop()
    } catch (error: any) {
      console.error('[TeacherWindow] 启动分析失败:', error)
      ElMessage.error('启动分析失败: ' + error.message)
      isAnalyzing.value = false
    }
  }

  const stopAnalysis = (): void => {
    isAnalyzing.value = false
    visionStore.stopAnalysis()
    ElMessage.info('视觉分析已停止')
  }

  const updateDetectionMode = (): void => {
    detectionMode.value = visionStore.detectionMode || 'online'
    networkStatus.value = visionStore.isOnline !== undefined ? visionStore.isOnline : navigator.onLine
  }

  const getDetectionModeText = computed(() => {
    const modeMap: Record<string, { text: string; icon: string; color: string }> = {
      online: { text: '在线模式', icon: '🌐', color: '#67C23A' },
      local: { text: '本地模式', icon: '💾', color: '#409EFF' },
      fallback: { text: '降级模式', icon: '⚠️', color: '#E6A23C' }
    }
    return modeMap[detectionMode.value] || modeMap.online
  })

  const getNetworkStatusText = computed(() => {
    return networkStatus.value
      ? { text: '在线', icon: '📶', color: '#67C23A' }
      : { text: '离线', icon: '📵', color: '#909399' }
  })

  const getAnalysisTypeTag = (type: string): string => {
    const tags: Record<string, string> = {
      '专注度': 'success',
      '情绪': 'warning',
      '行为': 'info'
    }
    return tags[type] || 'info'
  }

  function handleAiAutoSwitchSource(event: CustomEvent): void {
    const { sourceId, activity, sourceName, mode, personCount, handCount } = event.detail
    console.log('[TeacherWindow] 🤖 AI自动切换信号源:', sourceName, '模式:', mode, '活跃度:', activity, '人员:', personCount, '手部:', handCount)

    if (sourceId) {
      const isInCanvas = Object.values(canvasSourceMap.value).some(id => id === sourceId)
      if (!isInCanvas) {
        const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
        const candidateIndices = visibleIndices.length > 0 ? visibleIndices : [1]
        let targetSlot = candidateIndices.find(i => !canvasSourceMap.value[i])
        if (targetSlot === undefined) { targetSlot = 1 }

        const source = sourceStore.sources.find((s: any) => s.id === sourceId)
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

  function handleAiGestureSceneSwitch(event: CustomEvent): void {
    const { gestureId, gestureName, sceneId, sceneName } = event.detail
    console.log('[TeacherWindow]  AI手势场景切换:', gestureName || gestureId, '场景:', sceneName || sceneId)
    if (sceneId) {
      handleSceneChange(sceneId)
    }
  }

  return {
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
  }
}
