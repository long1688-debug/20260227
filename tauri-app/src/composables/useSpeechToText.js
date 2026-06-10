/**
 * useSpeechToText - 语音转字幕 Composable（Tauri 原生版）
 *
 * 职责：通过 Tauri 后端 Whisper 将用户语音转为文字，写入全局字幕 Store
 * 与语音控制完全分离，不做任何命令匹配
 *
 * 数据流：
 *   麦克风 → cpal 音频捕获 → AudioBuffer
 *     → speech_recognition 后台任务 → Whisper 识别
 *     → emit("speech_result") → 前端 listen → subtitleStore
 *     → GlobalSubtitle.vue 显示
 */

import { ref } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import { useSubtitleStore } from '@/stores/subtitleStore'

export function useSpeechToText(options = {}) {
  const {
    lang = 'zh',
    modelType = 'base'
  } = options

  // ==================== 状态 ====================

  const subtitleStore = useSubtitleStore()
  const isRecognizing = ref(false)
  const isInitialized = ref(false)
  const currentModel = ref(modelType)
  const currentLang = ref(lang)

  // ==================== 事件监听器 ====================

  /** @type {Function|null} */
  let unlistenSpeechResult = null
  /** @type {Function|null} */
  let unlistenSubtitleResult = null

  /**
   * 监听 Tauri 后端的语音识别事件
   */
  async function setupListeners() {
    // 监听 speech_result 事件（实时语音识别结果）
    if (!unlistenSpeechResult) {
      unlistenSpeechResult = await listen('speech_result', (event) => {
        const result = event.payload
        if (result && result.text) {
          console.log(`[SpeechToText] 实时识别: "${result.text}" (${result.processing_time_ms}ms)`)

          // 更新实时字幕
          subtitleStore.realtimeSubtitleText = result.text

          // 添加历史字幕
          subtitleStore.addSubtitle({
            text: result.text,
            startTime: result.timestamp || new Date().toISOString(),
            endTime: new Date().toISOString()
          })
        }
      })
    }

    // 监听 subtitle_result 事件（视频转字幕/兼容通道）
    if (!unlistenSubtitleResult) {
      unlistenSubtitleResult = await listen('subtitle_result', (event) => {
        const text = event.payload
        if (text && typeof text === 'string' && text.trim()) {
          console.log(`[SpeechToText] 字幕结果: "${text}"`)
          subtitleStore.realtimeSubtitleText = text
        }
      })
    }
  }

  /**
   * 移除事件监听器
   */
  function removeListeners() {
    if (unlistenSpeechResult) {
      unlistenSpeechResult()
      unlistenSpeechResult = null
    }
    if (unlistenSubtitleResult) {
      unlistenSubtitleResult()
      unlistenSubtitleResult = null
    }
  }

  // ==================== 公共方法 ====================

  /**
   * 初始化语音识别
   * 1. 初始化 Whisper 模型
   * 2. 注册事件监听器
   */
  async function init() {
    if (isInitialized.value) return true

    try {
      // 初始化 Whisper 模型
      console.log(`[SpeechToText] 初始化 Whisper (${currentModel.value}, ${currentLang.value})...`)
      await invoke('init_whisper', {
        config: {
          model_type: currentModel.value,
          language: currentLang.value,
          translate: false,
          sample_rate: 16000
        }
      })

      // 设置事件监听器
      await setupListeners()

      isInitialized.value = true
      subtitleStore.showSubtitles = true

      console.log('[SpeechToText] ✅ 初始化完成')
      return true
    } catch (error) {
      console.error('[SpeechToText] ❌ 初始化失败:', error)
      return false
    }
  }

  /**
   * 开始语音识别
   * 启动 Rust 后端的音频捕获 + 实时识别任务
   */
  async function startRecognition() {
    if (!isInitialized.value) {
      const ok = await init()
      if (!ok) return false
    }

    if (isRecognizing.value) return true

    try {
      // 先启动音频捕获
      await invoke('start_audio_capture')
      console.log('[SpeechToText] 音频捕获已启动')

      // 再启动语音识别
      await invoke('start_speech_recognition')
      isRecognizing.value = true
      subtitleStore.isRealtimeSubtitleEnabled = true

      console.log('[SpeechToText] ✅ 语音识别已启动')
      return true
    } catch (error) {
      console.error('[SpeechToText] 启动识别失败:', error)
      return false
    }
  }

  /**
   * 停止语音识别
   */
  async function stopRecognition() {
    try {
      await invoke('stop_speech_recognition')
      isRecognizing.value = false
      console.log('[SpeechToText] 语音识别已停止')
      return true
    } catch (error) {
      console.error('[SpeechToText] 停止识别失败:', error)
      return false
    }
  }

  /**
   * 切换识别状态
   */
  async function toggleRecognition() {
    if (isRecognizing.value) {
      return stopRecognition()
    } else {
      return startRecognition()
    }
  }

  /**
   * 切换模型
   */
  async function switchModel(newModel) {
    if (isRecognizing.value) {
      await stopRecognition()
    }

    currentModel.value = newModel
    isInitialized.value = false

    // 重新初始化
    try {
      await invoke('cleanup_whisper')
    } catch (e) { /* 忽略 */ }

    return init()
  }

  /**
   * 检查 Whisper 状态
   */
  async function getStatus() {
    try {
      return await invoke('get_whisper_status')
    } catch (error) {
      return { initialized: false, disabled: true }
    }
  }

  /**
   * 销毁语音识别
   */
  async function destroy() {
    if (isRecognizing.value) {
      await stopRecognition()
    }

    // 停止音频捕获
    try {
      await invoke('stop_audio_capture')
    } catch (e) { /* 忽略 */ }

    // 清理 Whisper
    try {
      await invoke('cleanup_whisper')
    } catch (e) { /* 忽略 */ }

    removeListeners()
    isInitialized.value = false
    console.log('[SpeechToText] 已销毁')
  }

  return {
    // 状态
    isRecognizing,
    isInitialized,
    currentModel,
    currentLang,

    // 方法
    init,
    startRecognition,
    stopRecognition,
    toggleRecognition,
    switchModel,
    getStatus,
    destroy
  }
}

export default useSpeechToText
