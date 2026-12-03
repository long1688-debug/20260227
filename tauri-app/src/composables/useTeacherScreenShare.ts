import { ref, type Ref } from 'vue'
import { ElMessage } from 'element-plus'
import { SourceType, type VideoSource } from './useSourceManager'

export type ScreenShareType = 'screen' | 'window' | 'tab'

export interface ScreenShareSource extends VideoSource {
  stream: MediaStream
  status: string
  audioEnabled: boolean
  volume: number
}

export interface UseTeacherScreenShareOptions {
  addVideoSource: (source: ScreenShareSource) => void
  removeVideoSource: (sourceId: string) => void
  showScreenShareDialog: Ref<boolean>
}

export interface UseTeacherScreenShareReturn {
  screenShareStream: Ref<MediaStream | null>
  screenShareSourceId: Ref<string | null>
  startScreenShare: (type: ScreenShareType) => Promise<void>
  stopScreenShare: () => void
  handleScreenShareStart: (event: { type: ScreenShareType; stream?: MediaStream }) => Promise<void>
}

export function useTeacherScreenShare(
  options: UseTeacherScreenShareOptions
): UseTeacherScreenShareReturn {
  const { addVideoSource, removeVideoSource, showScreenShareDialog } = options

  const screenShareStream = ref<MediaStream | null>(null)
  const screenShareSourceId = ref<string | null>(null)

  const startScreenShare = async (type: ScreenShareType): Promise<void> => {
    try {
      let stream: MediaStream | null = null

      const videoConstraints: any = type === 'tab'
        ? { cursor: 'never' }
        : { cursor: 'always' }

      stream = await navigator.mediaDevices.getDisplayMedia({
        video: videoConstraints,
        audio: true
      })

      screenShareStream.value = stream

      const screenShareSource: ScreenShareSource = {
        id: `screen_share_${Date.now()}`,
        name: `屏幕共享 - ${type === 'screen' ? '整个屏幕' : type === 'window' ? '窗口' : '标签页'}`,
        type: SourceType.SCREEN,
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
    } catch (error: any) {
      console.error('启动屏幕共享失败:', error)
      if (error.name === 'NotAllowedError') {
        ElMessage.warning('用户拒绝了屏幕共享权限')
      } else {
        ElMessage.error('启动屏幕共享失败: ' + error.message)
      }
    }
  }

  const stopScreenShare = (): void => {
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

  const handleScreenShareStart = async ({ type, stream }: { type: ScreenShareType; stream?: MediaStream }) => {
    try {
      if (stream) {
        screenShareStream.value = stream
        const screenShareSource: ScreenShareSource = {
          id: `screen_share_${Date.now()}`,
          name: `屏幕共享 - ${type === 'screen' ? '整个屏幕' : type === 'window' ? '窗口' : '标签页'}`,
          type: SourceType.SCREEN,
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
        await startScreenShare(type)
      }
    } catch (error: any) {
      console.error('[TeacherWindow] 启动屏幕共享失败:', error)
      ElMessage.error('启动屏幕共享失败: ' + error.message)
    }
  }

  return {
    screenShareStream,
    screenShareSourceId,
    startScreenShare,
    stopScreenShare,
    handleScreenShareStart
  }
}
