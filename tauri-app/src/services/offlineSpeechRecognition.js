/**
 * 离线语音识别服务
 * 使用 Web Worker + @xenova/transformers 实现纯浏览器端语音识别
 * 无需 Rust 后端，无需联网（首次加载模型后会缓存）
 */

/**
 * 离线语音识别服务类
 */
export class OfflineSpeechRecognitionService {
  constructor(options = {}) {
    this.worker = null
    this.isRecognizing = false
    this.isReady = false
    this.onResult = options.onResult || (() => {})
    this.onError = options.onError || (() => {})
    this.onEnd = options.onEnd || (() => {})
    this.onProgress = options.onProgress || (() => {})
    this.lang = options.lang || 'zh'
    this.model = options.model || 'base'

    // 初始化 Promise
    this._readyPromise = null
    this._readyResolve = null
  }

  /**
   * 初始化服务（创建 Worker 并加载模型）
   */
  async init() {
    if (this._readyPromise) {
      return this._readyPromise
    }

    this._readyPromise = new Promise((resolve, reject) => {
      this._readyResolve = resolve

      try {
        // 使用 Vite 的 Worker 导入方式
        this.worker = new Worker(
          new URL('@/workers/whisper-worker.js', import.meta.url),
          { type: 'module' }
        )

        this.worker.onmessage = (event) => {
          const { type, data } = event.data

          switch (type) {
            case 'ready':
              console.log('[OfflineSTT] Whisper 模型已就绪')
              this.isReady = true
              this._readyResolve?.()
              break

            case 'progress':
              console.log(`[OfflineSTT] ${data.message}`)
              this.onProgress(data)
              break

            case 'result':
              this.onResult({
                final: data.text,
                interim: '',
                isFinal: true,
                segments: data.segments
              })
              break

            case 'error':
              console.error('[OfflineSTT] 错误:', data)
              this.onError({
                error: data.error,
                message: data.message
              })
              if (!this.isReady) {
                this._readyResolve?.()
                reject(new Error(data.message))
              }
              break

            case 'end':
              this.onEnd()
              break

            case 'language_set':
              console.log('[OfflineSTT] 语言已切换:', data.language)
              break
          }
        }

        this.worker.onerror = (error) => {
          console.error('[OfflineSTT] Worker 错误:', error)
          this.onError({
            error: 'worker_error',
            message: 'Worker 创建失败'
          })
          if (!this.isReady) {
            this._readyResolve?.()
            reject(error)
          }
        }

        // 发送初始化消息，加载模型
        this.worker.postMessage({
          type: 'init',
          data: {
            model: this.model,
            language: this.lang
          }
        })

      } catch (error) {
        console.error('[OfflineSTT] 初始化失败:', error)
        this.onError({
          error: 'init_failed',
          message: '初始化失败: ' + error.message
        })
        if (!this.isReady) {
          this._readyResolve?.()
          reject(error)
        }
      }
    })

    return this._readyPromise
  }

  /**
   * 开始识别音频数据
   * @param {Float32Array|Array<number>} audioData - PCM 音频数据（16kHz 单声道）
   * @returns {boolean} 是否成功提交
   */
  async start(audioData) {
    if (!this.worker) {
      throw new Error('服务未初始化，请先调用 init()')
    }

    if (this.isRecognizing) {
      console.warn('[OfflineSTT] 已有识别任务在进行中')
      return false
    }

    try {
      this.isRecognizing = true

      this.worker.postMessage({
        type: 'transcribe',
        data: {
          audio: audioData
        }
      })

      return true
    } catch (error) {
      console.error('[OfflineSTT] 开始识别失败:', error)
      this.isRecognizing = false
      return false
    }
  }

  /**
   * 停止识别
   */
  stop() {
    if (this.worker && this.isRecognizing) {
      this.worker.postMessage({ type: 'stop' })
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
    if (this.worker) {
      this.worker.postMessage({
        type: 'set_language',
        data: { language: lang }
      })
    }
  }

  /**
   * 销毁服务
   */
  destroy() {
    this.stop()
    if (this.worker) {
      this.worker.terminate()
      this.worker = null
    }
    this.isReady = false
    this._readyPromise = null
    this._readyResolve = null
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
    this.model = options.model || 'base'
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
    if (this.isRecognizing) return false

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
        model: 'base',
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
