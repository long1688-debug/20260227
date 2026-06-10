/**
 * useVoiceControl - 语音控制 Composable
 *
 * 职责：监听用户语音，识别唤醒词 + 命令，执行对应的软件功能
 * 与语音识别（实时字幕）完全分离
 *
 * 架构：
 *   用户说话 → SpeechRecognition → 识别文本
 *     ├── 实时字幕: 通过 onTranscript 回调通知外部（不阻塞命令）
 *     └── 语音控制: 检测唤醒词 → 匹配命令 → 执行操作
 */

import { ref, computed } from 'vue'

// 默认命令列表
export const DEFAULT_COMMANDS = [
  { id: 'start-stream',   phrase: '开始直播', description: '启动直播推流', icon: 'VideoPlay' },
  { id: 'stop-stream',    phrase: '停止直播', description: '停止直播推流', icon: 'VideoStop' },
  { id: 'start-recording', phrase: '开始录制', description: '启动本地录制', icon: 'VideoCamera' },
  { id: 'pause-recording', phrase: '暂停录制', description: '暂停录制', icon: 'VideoPause' },
  { id: 'stop-recording',  phrase: '停止录制', description: '停止本地录制', icon: 'VideoStop' },
  { id: 'next-layout',     phrase: '切换下一个场景', description: '切换到下一个布局', icon: 'Grid' },
  { id: 'show-desktop',    phrase: '展示桌面', description: '共享屏幕/桌面', icon: 'Monitor' },
  { id: 'return-teaching', phrase: '返回示教', description: '返回示教模式', icon: 'Monitor' },
  { id: 'quick-record',    phrase: '一键录制', description: '一键启动录制', icon: 'VideoCamera' }
]

/**
 * 语音控制 Composable
 *
 * @param {Object} options
 * @param {string}  options.wakeWord          - 唤醒词，默认 '小助手'
 * @param {Array}   options.commands          - 命令列表
 * @param {Function} options.onCommand        - 命令执行回调 (commandId, commandText) => void
 * @param {Function} options.onTranscript     - 识别到语音时的回调 (text, isFinal) => void（用于实时字幕）
 * @param {Function} options.onWakeWordDetected - 检测到唤醒词回调
 * @param {boolean} options.continuous        - 是否持续监听，默认 true
 * @param {string}  options.lang              - 识别语言，默认 'zh-CN'
 */
export function useVoiceControl(options = {}) {
  const {
    wakeWord: initialWakeWord = '小助手',
    commands: customCommands = null,
    onCommand = null,
    onTranscript = null,
    onWakeWordDetected = null,
    continuous = true,
    lang = 'zh-CN'
  } = options

  // ==================== 状态 ====================

  /** 是否正在监听 */
  const isListening = ref(false)

  /** 当前识别的临时文本 */
  const currentSpeech = ref('')

  /** 是否检测到唤醒词 */
  const wakeWordDetected = ref(false)

  /** 唤醒词 */
  const wakeWord = ref(initialWakeWord)

  /** 命令列表 */
  const commands = ref(customCommands || [...DEFAULT_COMMANDS])

  /** 最后执行的命令 */
  const lastCommand = ref(null)

  /** 最近执行的命令历史 */
  const recentCommands = ref([])

  /** 最大历史记录数 */
  const MAX_HISTORY = 20

  // ==================== 语音识别实例 ====================

  /** @type {SpeechRecognition|null} */
  let recognition = null

  /** 防重复启动的标记 */
  let isStarting = false

  // ==================== 计算属性 ====================

  /** 浏览器是否支持语音识别 */
  const isSupported = computed(() => {
    return !!(window.SpeechRecognition || window.webkitSpeechRecognition)
  })

  /** 当前可用命令列表 */
  const availableCommands = computed(() => commands.value)

  // ==================== 方法 ====================

  /**
   * 初始化语音识别
   */
  function initRecognition() {
    if (recognition) return

    const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition
    if (!SpeechRecognition) {
      console.warn('[VoiceControl] 浏览器不支持 SpeechRecognition')
      return
    }

    recognition = new SpeechRecognition()
    recognition.lang = lang
    recognition.continuous = continuous
    recognition.interimResults = true
    recognition.maxAlternatives = 1

    // 识别开始
    recognition.onstart = () => {
      console.log('[VoiceControl] 开始监听语音...')
      isListening.value = true
    }

    // 识别结束
    recognition.onend = () => {
      console.log('[VoiceControl] 语音监听结束')
      isListening.value = false

      // 如果还需要持续监听，自动重启
      if (continuous && !isStarting) {
        setTimeout(() => {
          if (!isListening.value) {
            startListening()
          }
        }, 300)
      }
    }

    // 识别错误
    recognition.onerror = (event) => {
      console.error('[VoiceControl] 语音识别错误:', event.error, event.message)

      // no-speech 或 aborted 错误时尝试重启
      if (event.error === 'no-speech' || event.error === 'aborted') {
        isListening.value = false
        setTimeout(() => {
          if (!isListening.value && !isStarting) {
            startListening()
          }
        }, 500)
      }
    }

    // 识别结果
    recognition.onresult = (event) => {
      let finalTranscript = ''
      let interimTranscript = ''

      for (let i = event.resultIndex; i < event.results.length; i++) {
        const transcript = event.results[i][0].transcript
        if (event.results[i].isFinal) {
          finalTranscript += transcript
        } else {
          interimTranscript += transcript
        }
      }

      // 临时结果 → 实时字幕
      if (interimTranscript) {
        currentSpeech.value = interimTranscript
        onTranscript?.(interimTranscript, false)
      }

      // 最终结果 → 字幕 + 命令检测
      if (finalTranscript) {
        currentSpeech.value = ''
        onTranscript?.(finalTranscript, true)

        // 检测命令（不影响字幕输出）
        detectCommand(finalTranscript)
      }
    }
  }

  /**
   * 开始监听
   */
  function startListening() {
    if (!isSupported.value) {
      console.warn('[VoiceControl] 浏览器不支持语音识别')
      return false
    }

    if (isStarting || isListening.value) return true

    isStarting = true
    initRecognition()

    try {
      recognition.start()
      console.log('[VoiceControl] ✅ 语音控制监听已启动')
      return true
    } catch (error) {
      console.error('[VoiceControl] 启动监听失败:', error)
      isStarting = false
      return false
    } finally {
      setTimeout(() => { isStarting = false }, 500)
    }
  }

  /**
   * 停止监听
   */
  function stopListening() {
    if (recognition) {
      try {
        recognition.stop()
      } catch (e) {
        // 忽略 stop 时的错误
      }
    }
    isListening.value = false
    console.log('[VoiceControl] 语音控制监听已停止')
  }

  /**
   * 切换监听状态
   */
  function toggleListening() {
    if (isListening.value) {
      stopListening()
    } else {
      startListening()
    }
  }

  /**
   * 检测语音命令
   * 与字幕输出完全独立，不会影响字幕
   *
   * @param {string} text - 识别到的文本
   */
  function detectCommand(text) {
    const normalizedText = text.toLowerCase().trim()

    // 检查是否包含唤醒词
    if (!normalizedText.includes(wakeWord.value.toLowerCase())) {
      return // 不含唤醒词 → 纯对话内容，不是命令
    }

    // 检测到唤醒词
    wakeWordDetected.value = true
    onWakeWordDetected?.()

    // 移除唤醒词，提取命令部分
    const commandText = normalizedText.replace(wakeWord.value.toLowerCase(), '').trim()

    if (!commandText) {
      // 只说了唤醒词，没有具体命令
      console.log('[VoiceControl] 检测到唤醒词，等待命令...')
      return
    }

    // 匹配命令
    const matchedCommand = commands.value.find(cmd =>
      commandText.includes(cmd.phrase.toLowerCase())
    )

    if (matchedCommand) {
      console.log(`[VoiceControl] 匹配到命令: ${matchedCommand.id} - ${matchedCommand.description}`)
      executeCommand(matchedCommand)
    } else {
      console.log(`[VoiceControl] 未匹配到命令: "${commandText}"`)
    }

    // 重置唤醒词检测状态（延迟）
    setTimeout(() => {
      wakeWordDetected.value = false
    }, 3000)
  }

  /**
   * 执行命令
   * @param {Object} command
   */
  function executeCommand(command) {
    lastCommand.value = command.id

    // 记录历史
    recentCommands.value = [{
      command: command.phrase,
      description: command.description,
      time: new Date().toLocaleTimeString(),
      success: true
    }, ...recentCommands.value].slice(0, MAX_HISTORY)

    // 通过 CustomEvent 发送命令（兼容现有架构）
    const eventName = `voice-${command.id}`
    window.dispatchEvent(new CustomEvent(eventName))

    // 回调通知
    onCommand?.(command.id, command.phrase)
  }

  /**
   * 注册新命令
   * @param {Object} command - { id, phrase, description, icon }
   */
  function registerCommand(command) {
    const existing = commands.value.find(c => c.id === command.id)
    if (existing) {
      Object.assign(existing, command)
    } else {
      commands.value.push(command)
    }
  }

  /**
   * 移除命令
   * @param {string} commandId
   */
  function unregisterCommand(commandId) {
    commands.value = commands.value.filter(c => c.id !== commandId)
  }

  /**
   * 设置唤醒词
   * @param {string} word
   */
  function setWakeWord(word) {
    if (word && word.trim()) {
      wakeWord.value = word.trim()
      localStorage.setItem('voiceWakeWord', wakeWord.value)
      console.log(`[VoiceControl] 唤醒词已更新: "${wakeWord.value}"`)
    }
  }

  /**
   * 从 localStorage 加载唤醒词
   */
  function loadWakeWord() {
    const saved = localStorage.getItem('voiceWakeWord')
    if (saved) {
      wakeWord.value = saved
    }
  }

  /**
   * 销毁语音控制
   */
  function destroy() {
    stopListening()
    if (recognition) {
      recognition.onstart = null
      recognition.onend = null
      recognition.onerror = null
      recognition.onresult = null
      recognition = null
    }
    recentCommands.value = []
    console.log('[VoiceControl] 语音控制已销毁')
  }

  // 初始化时加载唤醒词
  loadWakeWord()

  return {
    // 状态
    isListening,
    isSupported,
    currentSpeech,
    wakeWord,
    wakeWordDetected,
    commands: availableCommands,
    lastCommand,
    recentCommands,

    // 方法
    startListening,
    stopListening,
    toggleListening,
    setWakeWord,
    registerCommand,
    unregisterCommand,
    executeCommand,
    destroy
  }
}

export default useVoiceControl
