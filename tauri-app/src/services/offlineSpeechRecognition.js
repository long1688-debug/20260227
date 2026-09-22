/**
 * 离线语音识别服务
 * 使用 Rust 后端 (whisper-rs / whisper.cpp + 本地 ggml 模型) 实现离线语音识别
 * 无需联网，性能优于前端 WASM 方案
 */

import { invoke } from '@tauri-apps/api/core'

/**
 * 离线语音识别服务类
 * 对外接口与原 Web Worker 版本保持一致，内部改用 Rust 后端推理
 */
export class OfflineSpeechRecognitionService {
  constructor(options = {}) {
    this.isRecognizing = false
    this.isReady = false
    this.onResult = options.onResult || (() => {})
    this.onError = options.onError || (() => {})
    this.onEnd = options.onEnd || (() => {})
    this.onProgress = options.onProgress || (() => {})
    this.lang = options.lang || 'zh'
    this.model = options.model || 'small'

    // 实际使用的模型类型（init 时可能因本地模型不存在而回退）
    this._resolvedModel = this.model
  }

  /**
   * 初始化服务（加载本地 Whisper ggml 模型到 Rust 后端）
   * 先尝试请求的模型，失败后自动回退到 small 模型
   * （check_whisper_model_exists 使用简单相对路径可能失效，因此直接用 init_whisper 测试，
   * 它内部的 resolve_model_path 有多路径回退策略，更可靠）
   */
  async init() {
    if (this.isReady) {return}

    const modelCandidates = []

    // 优先使用请求的模型（如果不是 small）
    if (this.model !== 'small') {
      modelCandidates.push(this.model)
    }
    // small 作为回退
    modelCandidates.push('small')

    let lastError = null

    for (const modelType of modelCandidates) {
      this.onProgress({ status: 'loading', message: `正在加载 Whisper ${modelType} 模型...` })

      try {
        await invoke('init_whisper', {
          config: {
            model_type: modelType,
            language: this.lang,
            translate: false,
            sample_rate: 16000,
            model_path: null
          }
        })

        this._resolvedModel = modelType
        this.isReady = true
        console.log(`[OfflineSTT] Whisper 模型已就绪 (${modelType}, ${this.lang})`)
        this.onProgress({ status: 'ready', message: '模型加载完成' })
        return

      } catch (error) {
        const message = typeof error === 'string' ? error : (error.message || String(error))
        console.warn(`[OfflineSTT] 尝试加载 ${modelType} 失败:`, message)
        lastError = error

        // 如果是模型未找到类错误，尝试回退下一个候选模型
        if (message.includes('找不到模型') || message.includes('不存在')) {
          continue
        }

        // 其他错误（如模型损坏、GPU 错误等）直接抛出
        break
      }
    }

    // 所有候选模型都失败
    const message = typeof lastError === 'string' ? lastError : (lastError?.message || String(lastError))
    console.error('[OfflineSTT] 初始化失败:', message)
    this.onError({ error: 'init_failed', message: 'Whisper 模型初始化失败: ' + message })
    throw new Error(message)
  }

  /**
   * 开始识别音频数据
   * @param {Float32Array|Array<number>} audioData - PCM 音频数据（16kHz 单声道）
   * @returns {boolean} 是否成功提交
   */
  async start(audioData) {
    if (!this.isReady) {
      throw new Error('服务未初始化，请先调用 init()')
    }

    if (this.isRecognizing) {
      console.warn('[OfflineSTT] 已有识别任务在进行中')
      return false
    }

    try {
      this.isRecognizing = true

      // Tauri v2 不支持 Float32Array → Vec<f32> 直接序列化（会被当成 map）
      // 必须转为普通 Array 才能正确序列化为 sequence
      const audioArray = audioData instanceof Float32Array
        ? Array.from(audioData)
        : audioData

      const result = await invoke('recognize_audio', { audioData: audioArray })

      // 结果格式与原 worker 输出对齐
      const segments = (result.segments || []).map(seg => ({
        start: seg.start || 0,
        end: seg.end || 0,
        text: (seg.text || '').trim()
      }))

      this.onResult({
        final: result.full_text || '',
        interim: '',
        isFinal: true,
        segments
      })

      return true
    } catch (error) {
      const message = typeof error === 'string' ? error : (error.message || String(error))
      console.error('[OfflineSTT] 识别失败:', message)
      this.onError({ error: 'transcribe_failed', message: '语音识别失败: ' + message })
      return false
    } finally {
      this.isRecognizing = false
    }
  }

  /**
   * 停止识别
   */
  stop() {
    if (this.isRecognizing) {
      this.isRecognizing = false
      return true
    }
    return false
  }

  /**
   * 设置识别语言
   * @param {string} lang - 语言代码，如 'zh', 'en'
   */
  setLanguage(lang) {
    this.lang = lang
    // 语言变更后需要重新初始化模型才能生效（Rust 端在 init_whisper 时配置 language）
    if (this.isReady) {
      console.log('[OfflineSTT] 语言已切换，将在下次 init 时生效:', lang)
    }
  }

  /**
   * 销毁服务
   */
  async destroy() {
    this.stop()
    if (this.isReady) {
      try {
        await invoke('cleanup_whisper')
      } catch (e) {
        console.warn('[OfflineSTT] 清理 Whisper 资源失败:', e)
      }
    }
    this.isReady = false
  }
}

/**
 * 实时音频流识别服务
 * 持续监听麦克风并定期识别
 */
export class OfflineStreamRecognitionService {
  constructor(options = {}) {
    this.recognition = null
    this.audioContext = null
    this.mediaStream = null
    this.processor = null
    this.isRecognizing = false
    this.onResult = options.onResult || (() => {})
    this.onError = options.onError || (() => {})
    this.onEnd = options.onEnd || (() => {})
    this.onProgress = options.onProgress || (() => {})
    this.lang = options.lang || 'zh'
    this.model = options.model || 'small'
    this.bufferSize = options.bufferSize || 4096
    this.recognitionInterval = options.recognitionInterval || 3000
    this.recognitionTimer = null
  }

  async init() {
    try {
      this.audioContext = new (window.AudioContext || window.webkitAudioContext)({
        sampleRate: 16000
      })

      this.recognition = new OfflineSpeechRecognitionService({
        lang: this.lang,
        model: this.model,
        onResult: this.onResult,
        onError: this.onError,
        onEnd: this.onEnd,
        onProgress: this.onProgress
      })

      await this.recognition.init()
    } catch (error) {
      console.error('[OfflineStream] 初始化失败:', error)
      throw error
    }
  }

  async startStream() {
    if (this.isRecognizing) {return false}

    try {
      this.mediaStream = await navigator.mediaDevices.getUserMedia({
        audio: {
          channelCount: 1,
          sampleRate: 16000,
          echoCancellation: true,
          noiseSuppression: true
        }
      })

      const source = this.audioContext.createMediaStreamSource(this.mediaStream)
      this.processor = this.audioContext.createScriptProcessor(this.bufferSize, 1, 1)

      const audioBuffer = []
      this.processor.onaudioprocess = (event) => {
        const inputData = event.inputBuffer.getChannelData(0)
        audioBuffer.push(new Float32Array(inputData))
      }

      source.connect(this.processor)
      this.processor.connect(this.audioContext.destination)

      this.isRecognizing = true

      this.recognitionTimer = setInterval(async () => {
        if (audioBuffer.length > 0) {
          const totalLength = audioBuffer.reduce((sum, arr) => sum + arr.length, 0)
          const mergedAudio = new Float32Array(totalLength)
          let offset = 0
          for (const chunk of audioBuffer) {
            mergedAudio.set(chunk, offset)
            offset += chunk.length
          }
          await this.recognition.start(mergedAudio)
          audioBuffer.length = 0
        }
      }, this.recognitionInterval)

      return true
    } catch (error) {
      console.error('[OfflineStream] 启动失败:', error)
      this.onError({ error: 'stream_start_failed', message: '启动音频流失败: ' + error.message })
      return false
    }
  }

  stopStream() {
    if (this.recognitionTimer) {
      clearInterval(this.recognitionTimer)
      this.recognitionTimer = null
    }
    if (this.processor) {
      this.processor.disconnect()
      this.processor = null
    }
    if (this.mediaStream) {
      this.mediaStream.getTracks().forEach(track => track.stop())
      this.mediaStream = null
    }
    this.recognition?.stop()
    this.isRecognizing = false
  }

  destroy() {
    this.stopStream()
    this.recognition?.destroy()
    if (this.audioContext) {
      this.audioContext.close()
      this.audioContext = null
    }
  }
}

/**
 * 本地字幕生成服务
 */
export class LocalSubtitleGenerator {
  constructor(options = {}) {
    this.service = null
    this.isGenerating = false
    this.progress = 0
    this.onProgress = options.onProgress || (() => {})
    this.modelType = options.modelType || 'whisper'
    this.subtitles = []
  }

  async generateFromFile(file) {
    if (this.isGenerating) {
      throw new Error('正在生成中')
    }

    this.isGenerating = true
    this.progress = 0
    this.subtitles = []

    try {
      this.service = new OfflineSpeechRecognitionService({
        lang: 'zh',
        model: 'small',
        onResult: (result) => {
          console.log('[SubtitleGen] 识别结果:', result)
          if (result.segments) {
            this.subtitles.push(...result.segments)
          }
        },
        onProgress: (progress) => {
          this.onProgress(progress)
        }
      })

      await this.service.init()

      const audioData = await this.readAudioFile(file)
      await this.service.start(audioData)

      return this.subtitles
    } catch (error) {
      console.error('[SubtitleGen] 生成字幕失败:', error)
      throw error
    } finally {
      this.isGenerating = false
      this.progress = 0
      this.service?.destroy()
    }
  }

  async readAudioFile(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = async (event) => {
        try {
          const audioContext = new (window.AudioContext || window.webkitAudioContext)()
          const audioBuffer = await audioContext.decodeAudioData(event.target.result)
          const audioData = audioBuffer.getChannelData(0)
          resolve(audioData)
        } catch (error) {
          reject(error)
        }
      }
      reader.onerror = reject
      reader.readAsArrayBuffer(file)
    })
  }

  generateSampleSubtitles(duration) {
    return [
      { start: 0, end: 3.5, text: '大家好，欢迎来到今天的课程' },
      { start: 3.5, end: 7.2, text: '今天我们要学习的是计算机网络基础' },
      { start: 7.2, end: 11.8, text: '首先，让我们了解一下什么是网络协议' }
    ]
  }
}
