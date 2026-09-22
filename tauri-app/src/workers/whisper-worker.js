/**
 * Whisper Web Worker - 离线语音识别
 * 使用 @xenova/transformers (ONNX Runtime Web) 实现纯浏览器端语音识别
 */

let transcriber = null
let isReady = false
let currentLanguage = 'zh'

// 动态加载 transformers（离线模式：禁用远程模型）
async function loadTransformers() {
  try {
    // 在 Worker 中动态导入 @xenova/transformers
    const { pipeline, env } = await import('@xenova/transformers')
    // 离线环境：禁用远程模型，只使用本地模型
    if (env) {
      env.allowLocalModels = true
      env.allowRemoteModels = false
    }
    return pipeline
  } catch (error) {
    console.error('[WhisperWorker] 加载 transformers 失败:', error)
    throw new Error('加载失败: ' + error.message)
  }
}

// 初始化 Whisper 模型
async function initWhisper(modelName = 'small', language = 'zh') {
  try {
    currentLanguage = language
    self.postMessage({
      type: 'progress',
      data: { status: 'loading', message: '正在加载 Transformers 库...' }
    })

    const pipeline = await loadTransformers()

    self.postMessage({
      type: 'progress',
      data: { status: 'loading', message: `正在加载 Whisper ${modelName} 模型...` }
    })

    // 使用 @xenova/transformers 的自动语音识别 pipeline
    transcriber = await pipeline('automatic-speech-recognition', `Xenova/whisper-${modelName}`, {
      language: language,
      task: 'transcribe',
      // 使用 ONNX Runtime Web，支持 WebGPU/WebAssembly
      quantized: true
    })

    isReady = true
    self.postMessage({
      type: 'ready',
      data: { model: modelName, language }
    })

  } catch (error) {
    console.error('[WhisperWorker] 初始化失败:', error)
    self.postMessage({
      type: 'error',
      data: {
        error: 'init_failed',
        message: 'Whisper 模型初始化失败（离线模式，请确保本地已安装模型）: ' + error.message
      }
    })
  }
}

// 识别音频
async function transcribe(audioData) {
  try {
    if (!transcriber || !isReady) {
      throw new Error('Whisper 模型未初始化')
    }

    self.postMessage({
      type: 'progress',
      data: { status: 'transcribing', message: '正在识别语音...' }
    })

    // 确保音频数据是 Float32Array，采样率 16000
    let processedAudio
    if (audioData instanceof Float32Array) {
      processedAudio = audioData
    } else if (Array.isArray(audioData)) {
      processedAudio = new Float32Array(audioData)
    } else {
      throw new Error('不支持的音频数据格式')
    }

    const result = await transcriber(processedAudio, {
      language: currentLanguage,
      task: 'transcribe',
      return_timestamps: true
    })

    // 格式化结果
    const segments = []
    if (result.chunks && result.chunks.length > 0) {
      for (const chunk of result.chunks) {
        segments.push({
          start: chunk.timestamp?.[0] || 0,
          end: chunk.timestamp?.[1] || 0,
          text: chunk.text?.trim() || ''
        })
      }
    } else if (result.text) {
      segments.push({
        start: 0,
        end: 0,
        text: result.text.trim()
      })
    }

    self.postMessage({
      type: 'result',
      data: {
        text: result.text || '',
        segments: segments
      }
    })

  } catch (error) {
    console.error('[WhisperWorker] 识别失败:', error)
    self.postMessage({
      type: 'error',
      data: {
        error: 'transcribe_failed',
        message: '语音识别失败: ' + error.message
      }
    })
  }
}

// 设置语言
function setLanguage(language) {
  currentLanguage = language
  if (transcriber && transcriber.model) {
    // 某些模型支持动态切换语言
    transcriber.model.config.language = language
  }
  self.postMessage({
    type: 'language_set',
    data: { language }
  })
}

// 销毁模型
function destroy() {
  if (transcriber) {
    transcriber = null
  }
  isReady = false
  self.postMessage({ type: 'end' })
}

// 监听主线程消息
self.onmessage = async (event) => {
  const { type, data } = event.data

  switch (type) {
    case 'init':
      await initWhisper(data.model || 'small', data.language || data.lang || 'zh')
      break

    case 'transcribe':
      await transcribe(data.audio)
      break

    case 'stop':
      destroy()
      break

    case 'set_language':
      setLanguage(data.language)
      break

    default:
      console.warn('[WhisperWorker] 未知消息类型:', type)
  }
}

// 错误处理
self.onerror = (error) => {
  console.error('[WhisperWorker] Worker 错误:', error)
  self.postMessage({
    type: 'error',
    data: {
      error: 'worker_error',
      message: error.message || 'Worker 未知错误'
    }
  })
}
