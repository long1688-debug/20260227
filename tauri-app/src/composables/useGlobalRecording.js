import { ref, reactive, computed, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import {
  startCanvasRecording as tauriStartCanvasRecording,
  pauseRecording as tauriPauseRecording,
  resumeRecording as tauriResumeRecording,
  stopRecording as tauriStopRecording,
  onRecordingProgress
} from '@/utils/recording-api'

/**
 * 全局录制管理 Composable
 * 
 * 仅负责全局画布（video-area / video-grid）的录制。
 * 预览区域（摄像头、远程桌面等）的录制完全独立，由用户手动选择录制。
 * 画布录制和预览录制之间无任何关联，各自独立启停。
 * 
 * 暂停/恢复/停止只控制画布录制会话。
 * 音频选项：麦克风 / 视频声音 / 混合音频
 */
export function useGlobalRecording() {
  // ==================== 状态 ====================
  const isRecording = ref(false)
  const isPaused = ref(false)
  const recordingTime = ref('00:00:00')
  let recordingTimer = null

  // 音频源选择
  const audioSources = reactive({
    microphone: { enabled: true, label: '麦克风' },
    videoAudio: { enabled: false, label: '视频声音' },
    mixedAudio: { enabled: false, label: '混合音频' }
  })

  // 活跃录制会话（统一管理）
  // canvasSession: { sessionId, outputPath } | null
  const canvasSession = ref(null)

  // 进度监听器取消函数
  let unlistenProgress = null

  // ==================== 核心方法 ====================

  /**
   * 开始录制 — 只启动全局画布录制
   */
  const startRecording = async (canvasElement = null, options = {}) => {
    if (isRecording.value) {
      ElMessage.warning('录制正在进行中')
      return
    }

    const errors = []
    let canvasStarted = false

    // ─── 画布录制 ───
    try {
      canvasStarted = await startCanvasGlobalRecording(canvasElement, options.watermark || null)
      console.log('[全局录制] 画布录制已启动')
    } catch (error) {
      console.warn('[全局录制] 画布录制启动失败:', error)
      errors.push(`画布: ${error.message || error}`)
    }

    // ─── 结果判定 ───
    if (!canvasStarted) {
      ElMessage.error('录制启动失败' + (errors.length ? `: ${errors.join('; ')}` : ''))
      return false
    }

    isRecording.value = true
    isPaused.value = false
    startTimer()

    // 监听进度
    unlistenProgress = await onRecordingProgress((payload) => {
      console.log('[全局录制] 进度:', payload)
    })

    ElMessage.success('已开始录制画布全局画面')

    if (errors.length > 0) {
      ElMessage.warning(`部分录制未启动: ${errors.join('; ')}`)
    }

    return true
  }

  /**
   * 画布录制 - 捕获整个画布区域
   * @returns {boolean} 是否成功启动
   */
  const startCanvasGlobalRecording = async (canvasElement, watermarkConfig = null) => {
    let rect
    if (canvasElement) {
      rect = canvasElement.getBoundingClientRect()
    } else {
      const canvas = document.querySelector('.video-area, .video-grid, .free-canvas, .canvas-container, [class*="canvas"]')
      if (!canvas) {
        throw new Error('找不到画布元素，请确保画布区域可见')
      }
      rect = canvas.getBoundingClientRect()
    }

    const sessionId = `canvas_global_${Date.now()}`
    const config = buildRecordingConfig(null, {
      width: Math.round(rect.width),
      height: Math.round(rect.height)
    }, watermarkConfig)

    const outputPath = await tauriStartCanvasRecording({
      session_id: sessionId,
      x: Math.round(rect.left),
      y: Math.round(rect.top),
      width: Math.round(rect.width),
      height: Math.round(rect.height),
      config
    })

    canvasSession.value = { sessionId, outputPath }
    console.log(`[画布录制] ✅ 全局录制 → ${outputPath}`)
    return true
  }

  /**
   * 暂停录制 — 暂停所有活跃会话
   */
  const pauseRecording = async () => {
    if (!isRecording.value || isPaused.value) return

    try {
      const sessionIds = getAllSessionIds()
      for (const sid of sessionIds) {
        try {
          await tauriPauseRecording(sid)
        } catch (e) {
          console.warn(`[全局录制] 暂停会话 ${sid} 失败:`, e)
        }
      }
      isPaused.value = true
      pauseTimer()
      ElMessage.success('录制已暂停')
    } catch (error) {
      console.error('[全局录制] 暂停失败:', error)
      ElMessage.error('暂停录制失败')
    }
  }

  /**
   * 恢复录制 — 恢复所有暂停的会话
   */
  const resumeRecording = async () => {
    if (!isRecording.value || !isPaused.value) return

    try {
      const sessionIds = getAllSessionIds()
      for (const sid of sessionIds) {
        try {
          await tauriResumeRecording(sid)
        } catch (e) {
          console.warn(`[全局录制] 恢复会话 ${sid} 失败:`, e)
        }
      }
      isPaused.value = false
      resumeTimer()
      ElMessage.success('录制已恢复')
    } catch (error) {
      console.error('[全局录制] 恢复失败:', error)
      ElMessage.error('恢复录制失败')
    }
  }

  /**
   * 停止录制 — 停止所有活跃会话
   */
  const stopRecording = async () => {
    if (!isRecording.value) return

    try {
      const sessionIds = getAllSessionIds()
      const results = []

      for (const sid of sessionIds) {
        try {
          const result = await tauriStopRecording(sid)
          results.push(result)
        } catch (e) {
          console.warn(`[全局录制] 停止会话 ${sid} 失败:`, e)
        }
      }

      // 清理所有状态
      isRecording.value = false
      isPaused.value = false
      canvasSession.value = null
      stopTimer()

      if (unlistenProgress) {
        unlistenProgress()
        unlistenProgress = null
      }

      ElMessage.success('画布录制已停止，文件已保存')
    } catch (error) {
      console.error('[全局录制] 停止失败:', error)
      ElMessage.error('停止录制失败')
    }
  }

  // ==================== 辅助方法 ====================

  const buildRecordingConfig = (source, canvasSize = null, watermarkConfig = null) => {
    const audioChannels = []

    if (audioSources.microphone.enabled) {
      audioChannels.push({
        channel_id: 'mic',
        device_name: '麦克风',
        volume: 1.0,
        muted: false,
        enabled: true
      })
    }
    if (audioSources.videoAudio.enabled && source) {
      audioChannels.push({
        channel_id: `video_${source.id}`,
        device_name: `${source.name} 音频`,
        volume: 1.0,
        muted: false,
        enabled: true
      })
    }
    if (audioSources.mixedAudio.enabled) {
      audioChannels.push({
        channel_id: 'mixed',
        device_name: '混合音频',
        volume: 1.0,
        muted: false,
        enabled: true
      })
    }

    // 构造水印配置（如果传入）
    const watermark = watermarkConfig ? {
      text: watermarkConfig.text || '',
      position: watermarkConfig.position || 'bottom-right',
      font_size: watermarkConfig.fontSize || 24,
      color: watermarkConfig.color || '#FFFFFF'
    } : null

    return {
      output_format: 'mp4',
      encoder: 'h264',
      preset: 'medium',
      crf: 23,
      resolution: canvasSize ? `${canvasSize.width}x${canvasSize.height}` : '1920x1080',
      frame_rate: 30,
      video_bitrate: 4000,
      audio_enabled: audioChannels.length > 0,
      audio_channels: audioChannels,
      watermark,
      chromakey: null,
      rtmp_stream: null,
      vr_config: null
    }
  }

  /**
   * 获取所有活跃会话 ID（画布）
   */
  const getAllSessionIds = () => {
    if (canvasSession.value && canvasSession.value.sessionId) {
      return [canvasSession.value.sessionId]
    }

    return []
  }

  // ==================== 计时器 ====================

  let elapsedSeconds = 0

  const startTimer = () => {
    elapsedSeconds = 0
    recordingTimer = setInterval(() => {
      elapsedSeconds++
      const h = Math.floor(elapsedSeconds / 3600)
      const m = Math.floor((elapsedSeconds % 3600) / 60)
      const s = elapsedSeconds % 60
      recordingTime.value = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
    }, 1000)
  }

  const pauseTimer = () => {
    if (recordingTimer) {
      clearInterval(recordingTimer)
      recordingTimer = null
    }
  }

  const resumeTimer = () => {
    if (!recordingTimer) {
      recordingTimer = setInterval(() => {
        elapsedSeconds++
        const h = Math.floor(elapsedSeconds / 3600)
        const m = Math.floor((elapsedSeconds % 3600) / 60)
        const s = elapsedSeconds % 60
        recordingTime.value = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
      }, 1000)
    }
  }

  const stopTimer = () => {
    if (recordingTimer) {
      clearInterval(recordingTimer)
      recordingTimer = null
    }
    recordingTime.value = '00:00:00'
    elapsedSeconds = 0
  }

  // ==================== 清理 ====================
  onUnmounted(() => {
    stopTimer()
    if (unlistenProgress) {
      unlistenProgress()
      unlistenProgress = null
    }
  })

  return {
    // 状态
    isRecording,
    isPaused,
    recordingTime,
    audioSources,
    canvasSession,

    // 方法
    startRecording,
    pauseRecording,
    resumeRecording,
    stopRecording,

    // 计算属性
    sessionCount: computed(() => getAllSessionIds().length),
    isCanvasRecording: computed(() => !!canvasSession.value)
  }
}
