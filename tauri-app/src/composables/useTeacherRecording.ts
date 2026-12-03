/**
 * 录制管理 Composable
 *
 * 职责：
 * - 管理画布录制、预览录制、多路录制、VR录制等全部录制功能
 * - 管理打点标记及画面提示
 * - 管理直播推流（TCP/RTMP）
 * - 管理录制文件的播放、导出、删除、加载
 * - 管理多机位录制和虚拟背景/绿幕配置
 *
 * 设计模式：
 * - 依赖注入：通过 options 参数注入 store、ref、函数等，便于测试和解耦
 */

import { ref, computed, reactive, type Ref, type ComputedRef } from 'vue'
import { ElMessage } from 'element-plus'
import { toPlayableUrl } from '@/utils/video-management-api'

// ============================================
// 类型定义
// ============================================

/** 录制配置 */
interface RecordingConfig {
  enableWatermark: boolean
  watermarkText: string
  watermarkPosition: string
  watermarkFontSize: number
  watermarkColor: string
  rtmpUrl: string
  streamKey: string
  rtmpBitrate: number
  resolution: string
  frameRate: number
  aiKeyingEnabled: boolean
  aiKeyingModel: string
  aiKeyingFps: number
  enableChromakey: boolean
  [key: string]: unknown
}

/** 全局录制管理接口 */
interface GlobalRecordingLike {
  startRecording: (element: Element | null, opts?: Record<string, unknown>) => Promise<boolean>
  stopRecording: () => Promise<void>
  pauseRecording: (source?: string) => Promise<void>
  resumeRecording: (source?: string) => Promise<void>
  isPaused: Ref<boolean>
  recordingTime: Ref<string>
  audioSources: {
    microphone: { enabled: boolean; deviceId?: string; volume?: number }
    videoAudio: { enabled: boolean }
    mixedAudio: { enabled: boolean }
  }
  canvasSession: Ref<{ sessionId: string; outputPath: string } | null>
}

/** 打点标记管理接口 */
interface RecordingMarkersLike {
  startRecordingSession: (sessionId: string, outputPath: string) => Promise<void>
  endRecordingSession: () => Promise<void>
  addMarker: () => Promise<Record<string, unknown> | null>
}

/** 画布存储接口 */
interface CanvasStoreLike {
  mainCanvasElement: Element | null
  sources: Array<Record<string, unknown>>
  [key: string]: unknown
}

/** 直播推流存储接口 */
interface LiveStreamingStoreLike {
  isStreaming: boolean
  startStream: (opts: Record<string, unknown>) => Promise<Record<string, unknown>>
  stopStream: () => Promise<void>
}

/** 录制文件 */
interface RecordingFile {
  id: string
  name: string
  url?: string
  path?: string
  filePath?: string
  type?: string
}

/** 设置接口 */
interface SettingsLike {
  videoResolution: string
  videoFrameRate: number
  videoBitrate: number
  audioSource: string
  avSyncMs?: number | string
  [key: string]: unknown
}

/** SidePanel 引用接口 */
interface SidePanelRefLike {
  setRecordingState: (recording: boolean, paused: boolean) => void
  [key: string]: unknown
}

/** SourcePreviewBar 引用接口 */
interface SourcePreviewBarRefLike {
  togglePreviewRecording: () => void
  previewRecordTime: string
  [key: string]: unknown
}

/** 多站点存储接口 */
interface MultiSiteStoreLike {
  activeSessions: Array<Record<string, unknown>>
}

/** VR 录制状态接口 */
interface VrRecordingStateLike {
  [key: string]: unknown
}

/** 绿幕配置 */
interface ChromakeyConfig {
  enabled: boolean
  color: string
  similarity: number
  blend: number
  background_image: string
}

/** Composable 依赖参数 */
export interface UseTeacherRecordingOptions {
  recordingConfig: RecordingConfig
  globalRecording: GlobalRecordingLike
  recordingMarkers: RecordingMarkersLike
  canvasStore: CanvasStoreLike
  liveStreamingStore: LiveStreamingStoreLike
  sidePanelRef: Ref<SidePanelRefLike | null>
  settings: Ref<SettingsLike>
  showRecordingDialog: Ref<boolean>
  showPlaybackDialog: Ref<boolean>
  recordings: Ref<RecordingFile[]>
  recordingFilter: Ref<string>
  startRtmpStream: (canvasEl: Element, config: Record<string, unknown>) => Promise<void>
  stopRtmpStream: () => Promise<void>
  loadRecordingsFromComposable: () => Promise<void>
  deleteRecordingFromComposable: (recording: RecordingFile) => Promise<void>
  exportRecordingFromComposable: (recording: RecordingFile) => Promise<void>
  startMulticamRecording: (config: Record<string, unknown>, outputConfig: Record<string, unknown>) => Promise<void>
  stopMulticamRecording: () => Promise<void>
  vrRecordingState: VrRecordingStateLike
  startVrRecording: (config: Record<string, unknown>) => Promise<unknown>
  stopVrRecording: () => Promise<void>
  multiSiteStore: MultiSiteStoreLike
  switchCamera: (sessionId: string, cameraIndex: number) => Promise<void>
  currentRecordingSession: Ref<Record<string, unknown> | null>
  canvasRecordingStates: Ref<Map<number, Record<string, unknown>> | Record<string, Record<string, unknown>>>
  showVirtualBackgroundDialog: Ref<boolean>
  showVrDialog: Ref<boolean>
  showMulticamDialog: Ref<boolean>
  playbackVideoPath: Ref<string>
  playbackVideoUrl: Ref<string>
}

/** Composable 返回值接口 */
export interface UseTeacherRecordingReturn {
  // 状态
  isRecording: Ref<boolean>
  isRecordingPaused: Ref<boolean>
  isPreviewRecording: Ref<boolean>
  sourcePreviewBarRef: Ref<SourcePreviewBarRefLike | null>
  previewRecordTime: ComputedRef<string>
  canvasRecordTime: ComputedRef<string>
  isInteractiveRecording: Ref<boolean>
  interactiveRecordTime: Ref<string>
  multiSiteSessions: ComputedRef<Array<Record<string, unknown>>>
  markerToastCanvasRef: Ref<HTMLCanvasElement | null>
  isStartingStream: boolean
  multicamSessionId: Ref<string>
  chromakeyConfig: ChromakeyConfig
  VIDEO_DISPLAY_AREA_SELECTOR: string

  // 录制方法
  resolveVideoDisplayArea: () => Element | null
  handleStartAllCanvasRecording: (source?: string) => Promise<void>
  handlePauseAllCanvasRecording: (source?: string) => Promise<void>
  handleStopAllCanvasRecording: () => Promise<void>
  handleAddRecordingMarker: () => Promise<void>
  handlePreviewRecordingChange: (data: { recording: boolean }) => void
  handleTogglePreviewRecording: () => void
  handleRecordingCommand: (command: string) => void
  handleStartStream: (opts?: Record<string, unknown>) => Promise<void>
  handleStopStream: () => Promise<void>
  handleStartRecording: () => Promise<void>
  handleRecordAudioSourceChange: (audioSources: Record<string, boolean>) => void
  handlePauseRecording: (paused: boolean) => Promise<void>
  handleStopRecording: () => Promise<void>
  handleStartRtmpStream: () => Promise<void>
  handleStopRtmpStream: () => Promise<void>
  handleStartMultiRecording: () => Promise<void>

  // 打点标记画面提示
  stopMarkerToastLoop: () => void
  clearMarkerToast: () => void
  showMarkerNotification: (marker: Record<string, unknown>) => void

  // 录制文件管理
  playRecording: (recording: RecordingFile) => Promise<void>
  exportRecording: (recording: RecordingFile) => Promise<void>
  deleteRecording: (recording: RecordingFile) => Promise<void>
  loadRecordings: () => Promise<void>
  filteredRecordings: ComputedRef<RecordingFile[]>
  handleMulticamSwitchCamera: (cameraIndex: number) => Promise<void>

  // 多机位和 VR
  handleMulticamStart: (data: { config: Record<string, unknown>; outputConfig: Record<string, unknown> }) => Promise<void>
  handleVrStart: (data: { config: Record<string, unknown> }) => Promise<void>
  handleVirtualBackgroundApply: (config: Record<string, unknown>) => void

  // 录制状态变化
  handleRecordingChanged: (data: Record<string, unknown>) => void

  // 回放
  handleOpenPlayback: (videoPathOrUrl: string) => Promise<void>

  // 直播
  startLive: () => Promise<void>
  stopLive: () => Promise<void>
}

// ============================================
// Composable 实现
// ============================================

export function useTeacherRecording(options: UseTeacherRecordingOptions): UseTeacherRecordingReturn {
  const {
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
  } = options

  // ============================================
  // 内部状态
  // ============================================
  const VIDEO_DISPLAY_AREA_SELECTOR = '.video-area'

  const isRecording = ref(false)
  const isRecordingPaused = ref(false)
  const isPreviewRecording = ref(false)
  const sourcePreviewBarRef = ref<SourcePreviewBarRefLike | null>(null)
  const previewRecordTime = computed(() => sourcePreviewBarRef.value?.previewRecordTime || '00:00:00')
  const canvasRecordTime = computed(() => globalRecording.recordingTime.value || '00:00:00')

  const isInteractiveRecording = ref(false)
  const interactiveRecordTime = ref('00:00:00')
  const multiSiteSessions = computed(() => multiSiteStore.activeSessions)

  const markerToastCanvasRef = ref<HTMLCanvasElement | null>(null)
  const MARKER_TOAST_TIMING = { fadeIn: 180, hold: 1500, fadeOut: 420 }
  let markerToastRafId: number | null = null
  let markerToastDpr = 1

  let isStartingStream = false

  const multicamSessionId = ref('default')

  const chromakeyConfig = reactive<ChromakeyConfig>({
    enabled: false,
    color: '0x00FF00',
    similarity: 0.4,
    blend: 0.1,
    background_image: ''
  })

  // ============================================
  // 视频展示区域解析
  // ============================================
  const resolveVideoDisplayArea = (): Element | null => {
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

  // ============================================
  // 一键录制（工具栏/语音命令 — 只启动画布录制）
  // ============================================
  const handleStartAllCanvasRecording = async (source = 'manual'): Promise<void> => {
    try {
      console.log('[录制] 工具栏触发画布录制')
      const canvasElement = resolveVideoDisplayArea()
      const watermarkConfig = recordingConfig.enableWatermark ? {
        text: recordingConfig.watermarkText,
        position: recordingConfig.watermarkPosition,
        fontSize: recordingConfig.watermarkFontSize,
        color: recordingConfig.watermarkColor
      } : null
      const started = await globalRecording.startRecording(canvasElement, { watermark: watermarkConfig, source })
      if (!started) { return }
      isRecording.value = true
      isRecordingPaused.value = false

      const sessionId = globalRecording.canvasSession.value?.sessionId || `canvas_${Date.now()}`
      const outputPath = globalRecording.canvasSession.value?.outputPath || ''
      console.log('[打点标记] 准备启动录制会话:', { sessionId, outputPath })
      try {
        await recordingMarkers.startRecordingSession(sessionId, outputPath)
        console.log('[打点标记] 录制会话已启动')
      } catch (error) {
        console.error('[打点标记] 启动录制会话失败，但不影响录制:', error)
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

  // ============================================
  // 暂停画布录制（工具栏按钮 - 仅控制画布）
  // ============================================
  const handlePauseAllCanvasRecording = async (source = 'manual'): Promise<void> => {
    try {
      console.log('[录制] 工具栏触发暂停/恢复画布录制')
      if (globalRecording.isPaused.value) {
        await globalRecording.resumeRecording(source)
        isRecordingPaused.value = false
      } else {
        await globalRecording.pauseRecording(source)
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

  // ============================================
  // 停止画布录制（工具栏按钮 - 仅控制画布）
  // ============================================
  const handleStopAllCanvasRecording = async (): Promise<void> => {
    try {
      console.log('[录制] 工具栏触发停止画布录制')
      await globalRecording.stopRecording()
      isRecording.value = false
      isRecordingPaused.value = false

      await recordingMarkers.endRecordingSession()

      if (sidePanelRef.value) {
        sidePanelRef.value.setRecordingState(false, false)
      }
    } catch (error) {
      console.error('[录制] 停止录制失败', error)
      ElMessage.error('停止录制失败')
    }
  }

  // ============================================
  // 打点标记 - 在录制过程中添加时间戳标记
  // ============================================
  const handleAddRecordingMarker = async (): Promise<void> => {
    if (!isRecording.value) {
      ElMessage.warning('请先点击视频录制，再操作打点标记')
      return
    }

    const marker = await recordingMarkers.addMarker()
    if (marker) {
      showMarkerNotification(marker)
      console.log('[打点标记] 已添加标记:', marker)
    }
  }

  // ============================================
  // 打点标记的画面提示（canvas 覆盖层）
  // ============================================
  const stopMarkerToastLoop = (): void => {
    if (markerToastRafId) {
      cancelAnimationFrame(markerToastRafId)
      markerToastRafId = null
    }
  }

  const clearMarkerToast = (): void => {
    const canvas = markerToastCanvasRef.value
    if (!canvas) { return }
    const ctx = canvas.getContext('2d')
    if (ctx) { ctx.clearRect(0, 0, canvas.width, canvas.height) }
  }

  const markerToastRoundRect = (ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void => {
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

  const paintMarkerToast = (opacity: number, label: string, timeStr: string): void => {
    const canvas = markerToastCanvasRef.value
    if (!canvas || opacity <= 0.005) { return }
    const ctx = canvas.getContext('2d')
    if (!ctx) { return }

    const W = canvas.width
    const H = canvas.height
    if (!W || !H) { return }

    ctx.clearRect(0, 0, W, H)

    const measure = (u: number) => {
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

    ctx.save()
    ctx.globalAlpha = opacity
    ctx.shadowColor = 'rgba(0, 0, 0, 0.45)'
    ctx.shadowBlur = 16 * u
    ctx.shadowOffsetY = 4 * u
    ctx.fillStyle = 'rgba(245, 158, 11, 0.96)'
    markerToastRoundRect(ctx, x, y, m.boxW, m.boxH, 10 * u)
    ctx.fill()
    ctx.restore()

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

  const showMarkerNotification = (marker: Record<string, unknown>): void => {
    const canvas = markerToastCanvasRef.value
    if (!canvas) {
      console.warn('[打点标记] 未找到画面提示层画布，跳过提示')
      return
    }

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

    const label = (marker?.label as string) || '标记'
    const timeStr = (marker?.timestamp_formatted as string) || (marker?.timestampFormatted as string) || ''

    const { fadeIn, hold, fadeOut } = MARKER_TOAST_TIMING
    const total = fadeIn + hold + fadeOut

    stopMarkerToastLoop()
    const startAt = performance.now()

    const tick = (now: number): void => {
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

    paintMarkerToast(1, label, timeStr)
    markerToastRafId = requestAnimationFrame(tick)

    console.log('[打点标记] 画面提示已显示:', label, timeStr)
  }

  // ============================================
  // 预览录制状态变更处理
  // ============================================
  const handlePreviewRecordingChange = ({ recording }: { recording: boolean }): void => {
    console.log('[录制] 预览区域录制状态变更:', recording)
    isPreviewRecording.value = recording
  }

  // ============================================
  // 信号源录制切换处理（从 SidePanel 触发）
  // ============================================
  const handleTogglePreviewRecording = (): void => {
    if (sourcePreviewBarRef.value && sourcePreviewBarRef.value.togglePreviewRecording) {
      sourcePreviewBarRef.value.togglePreviewRecording()
    } else {
      console.warn('[录制] SourcePreviewBar 未暴露 togglePreviewRecording 方法')
    }
  }

  // ============================================
  // 工具栏按钮处理函数
  // ============================================
  const handleRecordingCommand = (command: string): void => {
    if (command === 'multicam') {
      console.log('[录制-预览区域] 触发多路摄像头录制')
      handleStartMultiRecording()
    } else if (command === 'chromakey') {
      showVirtualBackgroundDialog.value = true
    } else if (command === 'vr') {
      showVrDialog.value = true
    }
  }

  // ============================================
  // 开始直播 - 直接启动画布直播推流
  // ============================================
  const handleStartStream = async (opts: Record<string, unknown> = {}): Promise<void> => {
    try {
      console.log('[TeacherWindow] 开始直播推流')

      if (liveStreamingStore.isStreaming || isStartingStream) {
        if (!opts.silent) { ElMessage.warning('当前已在直播中') }
        return
      }

      isStartingStream = true

      let cropX = 0, cropY = 0, cropWidth = 1920, cropHeight = 1080
      try {
        const windowModule = await import('@tauri-apps/api/webviewWindow')
        const getCurrentFn = windowModule.getCurrentWindow || windowModule.WebviewWindow?.getCurrent
        if (!getCurrentFn) { throw new Error('getCurrentWindow 不可用') }
        const currentWindow = getCurrentFn()
        const innerPos = await currentWindow.innerPosition()
        console.log('[TeacherWindow] 窗口内容区屏幕坐标(物理像素):', innerPos)

        const videoArea = resolveVideoDisplayArea()
        if (videoArea) {
          const rect = videoArea.getBoundingClientRect()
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

      const s = settings.value
      const resolution = s.videoResolution === '4k' ? '3840x2160' :
        s.videoResolution === '2k' ? '2560x1440' :
          s.videoResolution === '720p' ? '1280x720' : '1920x1080'

      console.log('[TeacherWindow] 推流参数:', { resolution, fps: s.videoFrameRate, bitrate: s.videoBitrate, audioSource: s.audioSource })

      const streamInfo = await liveStreamingStore.startStream({
        resolution,
        fps: s.videoFrameRate || 30,
        bitrate: s.videoBitrate || 2500,
        enable_audio: true,
        enable_system_audio: s.audioSource === 'system' || s.audioSource === 'mixed',
        enable_microphone: s.audioSource === 'mic' || s.audioSource === 'mixed',
        audio_bitrate_kbps: 128,
        av_sync_ms: Number(s.avSyncMs ?? 0),
        crop_x: cropX,
        crop_y: cropY,
        crop_width: cropWidth,
        crop_height: cropHeight
      })

      const mode = (streamInfo as Record<string, unknown>)?.mode || 'rtmp'
      if (!opts.silent) {
        if (mode === 'tcp') {
          ElMessage.success(`TCP 直播已开始\nH.264 TCP: ${(streamInfo as Record<string, unknown>).mjpeg_url}\n学生端连接: ${(streamInfo as Record<string, unknown>).tcp_url}`)
        } else {
          ElMessage.success(`RTMP 直播已开始\nFLV: ${(streamInfo as Record<string, unknown>).flv_url}`)
        }
      }
    } catch (error) {
      console.error('[TeacherWindow] 开始直播失败', error)
      if (!opts.silent) { ElMessage.error('开始直播失败: ' + (error instanceof Error ? error.message : String(error))) }
    } finally {
      isStartingStream = false
    }
  }

  // ============================================
  // 停止直播
  // ============================================
  const handleStopStream = async (): Promise<void> => {
    try {
      console.log('[TeacherWindow] 停止直播')
      await liveStreamingStore.stopStream()
      ElMessage.info('直播已停止')
    } catch (error) {
      console.error('[TeacherWindow] 停止直播失败', error)
      ElMessage.error('停止直播失败: ' + (error instanceof Error ? error.message : String(error)))
    }
  }

  // ============================================
  // 开始录制（从 SidePanel 调用）
  // ============================================
  const handleStartRecording = async (): Promise<void> => {
    try {
      console.log('[录制] SidePanel 触发开始画布录制, 音频源:', globalRecording.audioSources)

      const canvasElement = resolveVideoDisplayArea()

      const watermarkConfig = recordingConfig.enableWatermark ? {
        text: recordingConfig.watermarkText,
        position: recordingConfig.watermarkPosition,
        fontSize: recordingConfig.watermarkFontSize,
        color: recordingConfig.watermarkColor
      } : null
      const started = await globalRecording.startRecording(canvasElement, { watermark: watermarkConfig, source: 'manual' })
      if (!started) { return }

      isRecording.value = true
      isRecordingPaused.value = false
      if (sidePanelRef.value) {
        sidePanelRef.value.setRecordingState(true, false)
      }

      const sessionId = globalRecording.canvasSession.value?.sessionId || `canvas_${Date.now()}`
      const outputPath = globalRecording.canvasSession.value?.outputPath || ''
      console.log('[打点标记] 准备启动录制会话:', { sessionId, outputPath })
      try {
        await recordingMarkers.startRecordingSession(sessionId, outputPath)
        console.log('[打点标记] 录制会话已启动')
      } catch (error) {
        console.error('[打点标记] 启动录制会话失败，但不影响录制:', error)
      }

    } catch (error) {
      console.error('[录制] 开始录制失败', error)
      isRecording.value = false
      isRecordingPaused.value = false
      if (sidePanelRef.value) {
        sidePanelRef.value.setRecordingState(false, false)
      }
      ElMessage.error('开始录制失败: ' + (error instanceof Error ? error.message : String(error)))
    }
  }

  // ============================================
  // 录制音频源变更（从 AudioPanel 同步）
  // ============================================
  const handleRecordAudioSourceChange = (audioSources: Record<string, boolean>): void => {
    console.log('[TeacherWindow] 录制音频源变更:', audioSources)
    globalRecording.audioSources.microphone.enabled = audioSources.microphone || false
    globalRecording.audioSources.videoAudio.enabled = audioSources.videoAudio || false
    globalRecording.audioSources.mixedAudio.enabled = audioSources.mixedAudio || false
  }

  // ============================================
  // 暂停录制（从 SidePanel 调用）
  // ============================================
  const handlePauseRecording = async (paused: boolean): Promise<void> => {
    try {
      console.log('[录制] SidePanel 触发暂停/恢复录制:', paused)
      if (paused) {
        await globalRecording.pauseRecording('manual')
        isRecordingPaused.value = true
        if (sidePanelRef.value) {
          sidePanelRef.value.setRecordingState(true, true)
        }
      } else {
        await globalRecording.resumeRecording('manual')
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

  // ============================================
  // 停止录制（从 SidePanel 调用）
  // ============================================
  const handleStopRecording = async (): Promise<void> => {
    try {
      console.log('[录制] SidePanel 触发停止录制')
      await globalRecording.stopRecording()

      isRecording.value = false
      isRecordingPaused.value = false
      if (sidePanelRef.value) {
        sidePanelRef.value.setRecordingState(false, false)
      }

      await recordingMarkers.endRecordingSession()
    } catch (error) {
      console.error('[录制] 停止录制失败', error)
      ElMessage.error('停止录制失败')
    }
  }

  // ============================================
  // RTMP 推流功能
  // ============================================
  const handleStartRtmpStream = async (): Promise<void> => {
    try {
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

      await startRtmpStream(canvasEl as Element, rtmpConfig)
      ElMessage.success(`RTMP 推流已开始\n地址: ${rtmpConfig.rtmp_url}`)
    } catch (error) {
      console.error('[RTMP] 开始推流失败:', error)
      ElMessage.error('RTMP 推流失败: ' + (error instanceof Error ? error.message : String(error)))
    }
  }

  const handleStopRtmpStream = async (): Promise<void> => {
    try {
      await stopRtmpStream()
      ElMessage.success('RTMP 推流已停止')
    } catch (error) {
      console.error('[RTMP] 停止推流失败:', error)
      ElMessage.error('停止 RTMP 推流失败: ' + (error instanceof Error ? error.message : String(error)))
    }
  }

  // ============================================
  // 多路录制功能
  // ============================================
  const handleStartMultiRecording = async (): Promise<void> => {
    try {
      console.log('[录制-预览区域] 顶部工具栏触发多路摄像头录制')
      window.dispatchEvent(new CustomEvent('start-multi-recording'))
      ElMessage.success('已开始录制所有预览区域摄像头')
    } catch (error) {
      console.error('[录制-预览区域] 开始多路录制失败', error)
      ElMessage.error('开始多路录制失败')
    }
  }

  // ============================================
  // 录制文件管理
  // ============================================
  const playRecording = async (recording: RecordingFile): Promise<void> => {
    try {
      console.log('[TeacherWindow] 播放录制:', recording)
      await handleOpenPlayback(recording.url || recording.filePath || recording.path || '')
    } catch (error) {
      console.error('[TeacherWindow] 播放录制文件失败:', error)
      ElMessage.error('播放失败')
    }
  }

  const exportRecording = async (recording: RecordingFile): Promise<void> => {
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
        ElMessage.error('导出失败: ' + (error instanceof Error ? error.message : String(error)))
      }
    }
  }

  const deleteRecording = async (recording: RecordingFile): Promise<void> => {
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
        ElMessage.error('删除失败: ' + (error instanceof Error ? error.message : String(error)))
      }
    }
  }

  const loadRecordings = async (): Promise<void> => {
    try {
      console.log('[TeacherWindow] 加载录制列表')
      if (typeof loadRecordingsFromComposable === 'function') {
        await loadRecordingsFromComposable()
      } else {
        ElMessage.warning('加载录制列表功能不可用')
      }
    } catch (error) {
      console.error('[TeacherWindow] 加载录制列表失败:', error)
      ElMessage.error('加载录制列表失败: ' + (error instanceof Error ? error.message : String(error)))
    }
  }

  const filteredRecordings = computed<RecordingFile[]>(() => {
    if (!recordingFilter.value || recordingFilter.value === 'all') {
      return recordings.value
    }
    return recordings.value.filter(r => r.type === recordingFilter.value)
  })

  // ============================================
  // 多机位切换摄像头
  // ============================================
  const handleMulticamSwitchCamera = async (cameraIndex: number): Promise<void> => {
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
  // 多机位录制开始
  // ============================================
  const handleMulticamStart = async ({ config, outputConfig }: { config: Record<string, unknown>; outputConfig: Record<string, unknown> }): Promise<void> => {
    console.log('多机位录制开始', config, outputConfig)
    try {
      await startMulticamRecording(config, outputConfig)
    } catch (error) {
      console.error('启动多机位录制失败', error)
    }
  }

  // ============================================
  // VR 录制开始
  // ============================================
  const handleVrStart = async ({ config }: { config: Record<string, unknown> }): Promise<void> => {
    console.log('[TeacherWindow] 开始VR录制:', config)
    try {
      const result = await startVrRecording(config)
      console.log('[TeacherWindow] VR录制已启动:', result)
      ElMessage.success('VR/360° 录制已开始')
    } catch (error) {
      console.error('[TeacherWindow] VR录制启动失败:', error)
      ElMessage.error('VR录制启动失败: ' + (error instanceof Error ? error.message : String(error)))
    }
  }

  // ============================================
  // 虚拟背景配置应用
  // ============================================
  const handleVirtualBackgroundApply = (config: Record<string, unknown>): void => {
    console.log('[TeacherWindow] 虚拟背景配置已应用:', config)
    const keying = config.keying as Record<string, unknown>
    if (keying?.mode === 'ai') {
      recordingConfig.aiKeyingEnabled = true
      recordingConfig.aiKeyingModel = keying.model as string
      recordingConfig.aiKeyingFps = keying.fps as number
    } else if (keying?.mode === 'chroma') {
      recordingConfig.enableChromakey = true
    }
  }

  // ============================================
  // 录制状态变化
  // ============================================
  const handleRecordingChanged = (data: Record<string, unknown>): void => {
    console.log('[TeacherWindow] 录制状态变化', data)

    try {
      if (data && data.index !== undefined) {
        const index = data.index
        const isRec = data.isRecording as boolean

        if (isRec) {
          if (currentRecordingSession.value) {
            (currentRecordingSession.value as Record<string, unknown>).isRecording = true
            ;(currentRecordingSession.value as Record<string, unknown>).startTime = (currentRecordingSession.value as Record<string, unknown>).startTime || new Date()
          }
          console.log(`[TeacherWindow] 格子 ${index} 开始录制`)
        } else {
          const states = canvasRecordingStates.value
          const stillRecording = states && Object.values(states as Record<string, Record<string, unknown>>).some(
            state => state && state.recording
          )

          if (currentRecordingSession.value && !stillRecording) {
            ;(currentRecordingSession.value as Record<string, unknown>).isRecording = false
            ;(currentRecordingSession.value as Record<string, unknown>).startTime = null
          }

          console.log(`[TeacherWindow] 格子 ${index} 停止录制`)
        }
      }
    } catch (error) {
      console.error('[TeacherWindow] 处理录制状态变化失败', error)
    }
  }

  // ============================================
  // 打开回放
  // ============================================
  const handleOpenPlayback = async (videoPathOrUrl: string): Promise<void> => {
    try {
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

  const startLive = async (): Promise<void> => {
    try {
      await handleStartStream()
    } catch (error) {
      console.error('[TeacherWindow] 开始直播失败:', error)
      ElMessage.error('开始直播失败')
    }
  }

  const stopLive = async (): Promise<void> => {
    try {
      await handleStopStream()
    } catch (error) {
      console.error('[TeacherWindow] 停止直播失败:', error)
      ElMessage.error('停止直播失败')
    }
  }

  return {
    // 状态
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

    // 录制方法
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

    // 打点标记画面提示
    stopMarkerToastLoop,
    clearMarkerToast,
    showMarkerNotification,

    // 录制文件管理
    playRecording,
    exportRecording,
    deleteRecording,
    loadRecordings,
    filteredRecordings,
    handleMulticamSwitchCamera,

    // 多机位和 VR
    handleMulticamStart,
    handleVrStart,
    handleVirtualBackgroundApply,

    // 录制状态变化
    handleRecordingChanged,

    // 回放
    handleOpenPlayback,

    // 直播
    startLive,
    stopLive
  }
}
