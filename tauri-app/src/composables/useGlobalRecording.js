import { ref, reactive, computed, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import {
  createRegionStreamComposer,
  createRegionAudioStream,
  resolveRegionElement,
  VIDEO_DISPLAY_AREA_SELECTOR
} from '@/utils/regionStreamComposer'
import { createVideoComposer, getBestRecordingFormat } from '@/utils/videoComposer'
import { useSubtitleStore } from '@/stores/subtitleStore'
import {
  createRecordingFileWriter,
  generateVideoFilename
} from '@/utils/video-management-api'

/**
 * 全局录制管理 Composable
 *
 * 录制对象：视频展示区域（.video-area）
 * 录制方式：区域内自合成流（画布合成 + 音频混合 + MediaRecorder）
 *   ✅ 不依赖桌面/窗口捕获，因此不受窗口遮挡、最小化、缩放、多显示器影响
 *   ✅ 录到的就是该区域真实显示的画面（含布局、画中画、批注等）
 *
 * 预览区域（摄像头、远程桌面等）的录制完全独立，由用户手动选择录制。
 * 暂停/恢复/停止只控制该录制会话。
 * 音频选项：麦克风 / 视频声音 / 混合音频
 */
export function useGlobalRecording() {
  // ==================== 状态 ====================
  const isRecording = ref(false)
  const isPaused = ref(false)
  const recordingTime = ref('00:00:00')
  let recordingTimer = null

  // 录制归属：manual 手动 / voice 语音控制 / gesture AI手势自动
  // 谁发起、谁最后接管，谁就负责后续的暂停/恢复/停止，避免三种方式互相覆盖
  const recordingSource = ref('')

  /**
   * 广播录制状态，供其他模块（如 AI 手势自动录制）保持同步
   */
  const broadcastState = () => {
    const detail = {
      recording: isRecording.value,
      paused: isPaused.value,
      source: recordingSource.value
    }
    // 同时写入全局标记，便于未监听到事件时也能查询当前状态
    window.__canvasRecordingState = detail
    window.dispatchEvent(new CustomEvent('canvas-recording-state', { detail }))
  }

  // 音频源选择
  const audioSources = reactive({
    microphone: { enabled: true, label: '麦克风' },
    videoAudio: { enabled: false, label: '视频声音' },
    mixedAudio: { enabled: false, label: '混合音频' }
  })

  // 活跃录制会话（统一管理）
  // canvasSession: { sessionId, outputPath, filename } | null
  const canvasSession = ref(null)

  // 区域流录制的运行时句柄（合成器 / 音频 / 写入器 / 录制器）
  let regionRecording = null

  // ==================== 核心方法 ====================

  /**
   * 开始录制 — 只启动全局画布录制
   * @param {HTMLElement} [canvasElement] - 录制区域元素（默认自动取 .video-area）
   * @param {Object} [options] - { watermark, micDeviceId, maxWidth, fps, source }
   *        source 为录制归属：manual / voice / gesture，默认 manual
   */
  const startRecording = async (canvasElement = null, options = {}) => {
    const { source = 'manual', ...restOptions } = options
    if (isRecording.value) {
      ElMessage.warning('录制正在进行中')
      return false
    }

    try {
      await startRegionGlobalRecording(canvasElement, restOptions)
    } catch (error) {
      console.error('[全局录制] 画布录制启动失败:', error)
      ElMessage.error(`录制启动失败: ${error.message || error}`)
      await cleanupRegionRecording()
      return false
    }

    isRecording.value = true
    isPaused.value = false
    recordingSource.value = source
    startTimer()
    broadcastState()

    const audioLabels = []
    if (audioSources.microphone.enabled) audioLabels.push('麦克风')
    if (audioSources.videoAudio.enabled) audioLabels.push('视频声音')
    if (audioSources.mixedAudio.enabled) audioLabels.push('混合音频')

    ElMessage.success(
      audioLabels.length > 0
        ? `已开始录制展示区域（音频: ${audioLabels.join('/')}）`
        : '已开始录制展示区域（无声）'
    )
    return true
  }

  /**
   * 区域流录制 — 让视频展示区域自己生成一条独立视频流（含音频）
   */
  const startRegionGlobalRecording = async (canvasElement, options = {}) => {
    const {
      watermark = null,
      // 麦克风设备优先取音频面板选中的设备
      micDeviceId = audioSources.microphone.deviceId || '',
      fps = 30,
      maxWidth = 1920,
      // 固定输出分辨率：录制文件统一 1920x1080（画面等比缩放居中，补黑边不裁切）
      outputWidth = 1920,
      outputHeight = 1080
    } = options

    // 录制区域 = 视频展示区域（.video-area），不做宽泛回退，避免录到错误区域
    const region = canvasElement || resolveRegionElement(VIDEO_DISPLAY_AREA_SELECTOR)
    if (!region) {
      throw new Error('找不到视频展示区域(.video-area)，请确保展示区域可见')
    }

    const rect = region.getBoundingClientRect()
    if (rect.width < 2 || rect.height < 2) {
      throw new Error('录制区域尺寸为 0，请确认视频展示区域可见')
    }

    const sessionId = `canvas_region_${Date.now()}`

    // 字幕状态在录制期间被逐帧读取，这里提前拿到 store 实例，避免每帧重复解析
    let subtitleStore = null
    try {
      subtitleStore = useSubtitleStore()
    } catch (e) {
      console.warn('[全局录制] 字幕状态不可用，本次录制不含字幕:', e)
    }

    // ─── 1) 合成区域视频流（不抓屏） ───
    const composer = createRegionStreamComposer({
      region,
      fps,
      maxWidth,
      outputWidth,
      outputHeight,
      watermark,
      // 字幕随帧写入视频：录制时把当前字幕叠加到底部居中
      subtitleProvider: () => {
        if (!subtitleStore || !subtitleStore.showSubtitles) { return null }

        const original = subtitleStore.displayOriginal || ''
        const translated = subtitleStore.translationEnabled
          ? (subtitleStore.displayTranslated || '')
          : ''

        // 无任何字幕内容时不绘制
        if (!original && !translated) { return null }

        return {
          original,
          translated,
          showOriginal: !subtitleStore.onlyTranslation
        }
      }
    })

    let videoStream = null
    let audio = null
    let writer = null

    try {
      videoStream = composer.start()

      // ─── 2) 采集区域音频 ───
      audio = await createRegionAudioStream({
        region,
        microphone: audioSources.microphone.enabled,
        videoAudio: audioSources.videoAudio.enabled,
        mixedAudio: audioSources.mixedAudio.enabled,
        micDeviceId
      })
      if (audio) {
        audio.tracks.forEach((track) => videoStream.addTrack(track))
      } else if (
        audioSources.microphone.enabled ||
        audioSources.videoAudio.enabled ||
        audioSources.mixedAudio.enabled
      ) {
        console.warn('[全局录制] 未采集到音频，本次录制将无声')
      }

      // ─── 3) 先确定文件名，便于录制打点拿到 outputPath ───
      const format = getBestRecordingFormat('mp4')
      const filename = await generateVideoFilename('main', '画布', format.extension)
      writer = await createRecordingFileWriter(filename)

      // ─── 4) 录制器：分片直接落盘，长视频不占用内存 ───
      const recorder = createVideoComposer(videoStream, {
        fps,
        videoBitsPerSecond: 4_000_000,
        format: format.extension,
        onChunk: (blob) => writer.append(blob),
        retainChunks: false,
        onError: (error) => console.error('[全局录制] 录制器错误:', error)
      })
      recorder.start(1000)

      regionRecording = {
        sessionId,
        composer,
        audio,
        writer,
        recorder,
        filename,
        videoStream
      }

      canvasSession.value = {
        sessionId,
        filename,
        outputPath: writer.outputPath
      }

      console.log(
        `[画布录制] ✅ 区域流录制 → ${writer.outputPath} ` +
        `(${composer.getStats().width}x${composer.getStats().height}, ${format.codecName})`
      )
      return true
    } catch (error) {
      // 启动过程失败 → 回收本次已申请的资源
      try {
        await writer?.abort()
      } catch (e) {
        /* ignore */
      }
      try {
        audio?.dispose()
      } catch (e) {
        /* ignore */
      }
      try {
        composer.dispose()
      } catch (e) {
        /* ignore */
      }
      throw error
    }
  }

  /**
   * 暂停录制
   * @param {string} [source] - 操作来源，传入后接管录制归属（用户手动/语音操作会夺回控制权）
   */
  const pauseRecording = async (source = '') => {
    if (!isRecording.value || isPaused.value) return

    try {
      regionRecording?.recorder.pause()
      isPaused.value = true
      if (source) { recordingSource.value = source }
      pauseTimer()
      broadcastState()
      ElMessage.success('录制已暂停')
    } catch (error) {
      console.error('[全局录制] 暂停失败:', error)
      ElMessage.error('暂停录制失败')
    }
  }

  /**
   * 恢复录制
   * @param {string} [source] - 操作来源，传入后接管录制归属
   */
  const resumeRecording = async (source = '') => {
    if (!isRecording.value || !isPaused.value) return

    try {
      regionRecording?.recorder.resume()
      isPaused.value = false
      if (source) { recordingSource.value = source }
      resumeTimer()
      broadcastState()
      ElMessage.success('录制已恢复')
    } catch (error) {
      console.error('[全局录制] 恢复失败:', error)
      ElMessage.error('恢复录制失败')
    }
  }

  /**
   * 停止录制 — 收尾并把文件注册进录制管理
   */
  const stopRecording = async () => {
    if (!isRecording.value) return

    const session = regionRecording
    const recordedDuration = session?.recorder?.getState().duration || elapsedSeconds
    const durationSec = Math.max(1, Math.round(recordedDuration || elapsedSeconds))

    try {
      // 停止计时/状态先置位，避免二次点击；归属一并清空后再广播
      isRecording.value = false
      isPaused.value = false
      recordingSource.value = ''
      stopTimer()
      broadcastState()

      if (session) {
        // 1) 停止录制器：触发最后一次 dataavailable，分片写完后才返回
        await session.recorder.stop()
        // 2) 等待分片队列全部落盘，再注册到视频索引
        if (session.writer.hasError) {
          throw new Error('录制分片写入失败，文件可能不完整')
        }
        await session.writer.finish('canvas', durationSec)
        console.log(`[全局录制] 视频已注册: ${session.filename}, 时长: ${durationSec}s`)
      }

      await cleanupRegionRecording()
      ElMessage.success('画布录制已停止，文件已保存')
    } catch (error) {
      console.error('[全局录制] 停止失败:', error)
      ElMessage.error(`停止录制失败: ${error.message || error}`)
      await cleanupRegionRecording()
    }
  }

  /**
   * 回收录制资源（合成器 / 音频 / 会话状态）
   */
  const cleanupRegionRecording = async () => {
    const session = regionRecording
    regionRecording = null

    if (session) {
      try {
        session.audio?.dispose()
      } catch (e) {
        console.warn('[全局录制] 释放音频资源失败:', e)
      }
      try {
        session.composer?.dispose()
      } catch (e) {
        console.warn('[全局录制] 释放合成器失败:', e)
      }
    }

    canvasSession.value = null
    // 录制结束即释放归属，下一次录制由发起方重新写入
    recordingSource.value = ''
  }

  // ==================== 计时器 ====================

  let elapsedSeconds = 0

  const tickTimer = () => {
    elapsedSeconds++
    const h = Math.floor(elapsedSeconds / 3600)
    const m = Math.floor((elapsedSeconds % 3600) / 60)
    const s = elapsedSeconds % 60
    recordingTime.value = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }

  const startTimer = () => {
    elapsedSeconds = 0
    recordingTime.value = '00:00:00'
    recordingTimer = setInterval(tickTimer, 1000)
  }

  const pauseTimer = () => {
    if (recordingTimer) {
      clearInterval(recordingTimer)
      recordingTimer = null
    }
  }

  const resumeTimer = () => {
    if (!recordingTimer) {
      recordingTimer = setInterval(tickTimer, 1000)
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
    if (isRecording.value) {
      stopRecording().catch(e => {
        console.warn('[全局录制] 卸载时停止录制失败:', e)
      })
    }
    cleanupRegionRecording()
  })

  return {
    // 状态
    isRecording,
    isPaused,
    recordingTime,
    recordingSource,
    audioSources,
    canvasSession,

    // 方法
    startRecording,
    pauseRecording,
    resumeRecording,
    stopRecording,

    // 计算属性
    sessionCount: computed(() => (canvasSession.value ? 1 : 0)),
    isCanvasRecording: computed(() => !!canvasSession.value),
    regionStats: computed(() => regionRecording?.composer?.getStats() || null)
  }
}
