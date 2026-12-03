import { ref, watch, type Ref, type ComputedRef } from 'vue'
import { ElMessage } from 'element-plus'

interface UseTeacherAudioOptions {
  audioStore: any
  audioMixer: any
  sourceStore: any
  mediaStore: any
  canvasSourceMap: Ref<Record<number, string>>
  allSources: ComputedRef<any[]> | Ref<any[]>
  recordingConfig: any
  globalRecording: any
  toggleAudioMicrophone: () => Promise<void>
}

export function useTeacherAudio(options: UseTeacherAudioOptions) {
  const {
    audioStore,
    audioMixer,
    sourceStore,
    mediaStore,
    canvasSourceMap,
    allSources,
    recordingConfig,
    globalRecording,
    toggleAudioMicrophone
  } = options

  const enableAudioMonitor = ref(false)
  const enableTerminalMute = ref(false)
  const enableAudioNoiseReduction = ref(false)
  const activeAudioSource = ref<Record<string, number>>({})

  const onMicrophoneToggle = async (mic: any) => {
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

  const onMicrophoneVolumeChange = (mic: any) => {
    try {
      if ((window as any).microphoneAudioOutput) {
        (window as any).microphoneAudioOutput.volume = mic.volume / 100
      }
      console.log(`[音频] 麦克风音量: ${mic.label || '麦克风'} - ${mic.volume}%`)
    } catch (error) {
      console.error('[音频] 调节麦克风音量失败:', error)
    }
  }

  const onVideoAudioToggle = (source: any) => {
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

  const onVideoAudioVolumeChange = (source: any) => {
    try {
      console.log(`[音频] 视频音量: ${source.name} - ${source.volume}%`)
    } catch (error) {
      console.error('[音频] 调节视频音量失败:', error)
    }
  }

  const updateSourceAudioState = (source: any) => {
    try {
      console.log(`[音频] 更新 ${source.name} 的音频状态:`, {
        audioEnabled: source.audioEnabled,
        muted: source.muted,
        volume: source.volume
      })

      const canvasOccurrences = Object.values(canvasSourceMap.value).filter((id: string) => id === source.id).length

      const sourceCanvasIndices: number[] = []
      for (let canvasIndex = 1; canvasIndex <= Object.keys(canvasSourceMap.value).length; canvasIndex++) {
        if (canvasSourceMap.value[canvasIndex] === source.id) {
          sourceCanvasIndices.push(canvasIndex)
        }
      }
      sourceCanvasIndices.sort((a, b) => a - b)

      const allVideos = document.querySelectorAll(`video[data-source-id="${source.id}"]`)
      console.log(`[音频] 找到 ${allVideos.length} 个视频元素 for ${source.name}`)

      const audioVolume = source.audioEnabled ? (source.volume || 100) / 100 : 0
      audioMixer.setVolume(source.id, audioVolume)

      if (allVideos.length > 0) {
        const previewVideo = allVideos[0]
        const shouldMutePreview = canvasOccurrences > 0 || !source.audioEnabled
        previewVideo.muted = shouldMutePreview
        previewVideo.volume = (source.volume || 100) / 100
        console.log(`[音频] ✅ 预览视频 ${source.name}: muted=${previewVideo.muted}, volume=${previewVideo.volume}, 画布实例数=${canvasOccurrences}`)
      }

      if (sourceCanvasIndices.length === 0) {
        return
      }

      const previousActiveIndex = activeAudioSource.value[source.id]
      const shouldPlayAudioIndex = sourceCanvasIndices.includes(previousActiveIndex)
        ? previousActiveIndex
        : sourceCanvasIndices[0]

      activeAudioSource.value[source.id] = shouldPlayAudioIndex

      const canvasVideos = allVideos.length > 1 ? Array.from(allVideos).slice(1) : []

      sourceCanvasIndices.forEach((canvasIndex, index) => {
        const canvasVideo = canvasVideos[index]

        if (canvasVideo) {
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

  const checkAllAudioStates = () => {
    try {
      console.log('[音频] 执行全局音频检查')

      const uniqueSources = new Set()
      Object.values(canvasSourceMap.value).forEach((sourceId: string) => {
        const mediaSource = mediaStore.sources.get(sourceId)
        if (mediaSource) {
          uniqueSources.add(mediaSource)
        } else {
          const source = sourceStore.sources.find((s: any) => s.id === sourceId)
          if (source) {
            uniqueSources.add(source)
          }
        }
      })

      uniqueSources.forEach((source: any) => {
        updateSourceAudioState(source)
      })

      console.log('[音频] 全局音频检查完成')
    } catch (error) {
      console.error('[音频] 全局音频检查失败:', error)
    }
  }

  const handleCanvasSourceChange = () => {
    setTimeout(checkAllAudioStates, 100)
  }

  const handleLocalVideoAudioChange = ({ enabled, volume, sourceId }: { enabled: boolean, volume: number, sourceId?: string }) => {
    try {
      console.log('[音频面板] 本地视频音频变化:', { enabled, volume, sourceId })

      if (sourceId) {
        const source = sourceStore.sources.find((s: any) => s.id === sourceId)
        if (source) {
          sourceStore.updateSource(sourceId, { audioEnabled: enabled, volume })
          const updatedSource = sourceStore.sources.find((s: any) => s.id === sourceId)
          if (updatedSource) {
            updateSourceAudioState(updatedSource)
          }
        }
      } else {
        sourceStore.sources.forEach((source: any) => {
          if (source.type === 'localVideo' || source.type === 'local-file') {
            sourceStore.updateSource(source.id, { audioEnabled: enabled, volume })
            const updatedSource = sourceStore.sources.find((s: any) => s.id === source.id)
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

  const handleSystemAudioChange = ({ enabled, volume }: { enabled: boolean, volume: number }) => {
    try {
      console.log('[音频面板] 系统音频变化:', { enabled, volume })

      sourceStore.sources.forEach((source: any) => {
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

  const handleMicrophoneChange = ({ deviceId, volume }: { deviceId: string, volume: number }) => {
    try {
      console.log('[TeacherWindow] 麦克风设备切换:', deviceId, '音量:', volume)

      if (recordingConfig) {
        recordingConfig.microphoneDeviceId = deviceId
      }

      if (globalRecording?.audioSources?.microphone) {
        globalRecording.audioSources.microphone.deviceId = deviceId
        globalRecording.audioSources.microphone.volume = volume / 100
      }
    } catch (error) {
      console.error('[TeacherWindow] 麦克风设备切换失败:', error)
    }
  }

  const handleSpeakerChange = ({ deviceId, volume }: { deviceId: string, volume: number }) => {
    try {
      console.log('[TeacherWindow] 扬声器设备切换:', deviceId, '音量:', volume)

      const mediaElements = document.querySelectorAll('audio, video')
      mediaElements.forEach((media: HTMLMediaElement) => {
        if (!media.closest('.preview-area')) {
          media.volume = volume / 100
        }
      })
    } catch (error) {
      console.error('[TeacherWindow] 扬声器设备切换失败:', error)
    }
  }

  function handleVideoMeetingAudioState(event: CustomEvent) {
    const { participantId, muted } = event.detail
    console.log('[TeacherWindow] 收到视频会议音频状态变化:', participantId, muted)

    if ((window as any).teacherWindowAudioSettings) {
      (window as any).teacherWindowAudioSettings.participantMuted = { participantId, muted }

      if (enableTerminalMute.value && muted) {
        console.log('[TeacherWindow] 终端静音已启用，应用静音设置')
      }

      if (enableAudioNoiseReduction.value) {
        console.log('[TeacherWindow] 音频降噪已启用')
      }
    }
  }

  watch(enableAudioMonitor, (enabled) => {
    console.log('[音频] 监听模式:', enabled ? '已启用' : '已禁用')
  })

  watch(enableTerminalMute, (enabled) => {
    console.log('[音频] 终端静音:', enabled ? '已启用' : '已禁用')
  })

  watch(enableAudioNoiseReduction, (enabled) => {
    console.log('[音频] 音频降噪:', enabled ? '已启用' : '已禁用')
  })

  return {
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
  }
}
