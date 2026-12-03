// AI 文字转语音 (TTS) 服务
// 支持多种后端：浏览器原生、Web Speech API、Tauri 原生插件

/**
 * TTS 配置选项
 */
export const ttsConfig = {
  // 默认语音配置
  default: {
    lang: 'zh-CN',
    rate: 1.0,        // 语速 0.1-10
    pitch: 1.0,       // 音调 0-2
    volume: 1.0,      // 音量 0-1
    voice: null       // 特定语音
  },

  // 语音类型预设
  presets: {
    narration: { rate: 0.9, pitch: 0.95, volume: 1.0 },   // 旁白
    announcement: { rate: 1.0, pitch: 1.0, volume: 1.0 },   // 公告
    warning: { rate: 1.1, pitch: 1.1, volume: 1.0 },       // 警告
    gentle: { rate: 0.8, pitch: 0.9, volume: 0.8 }         // 温和提示
  }
};

/**
 * 根据系统语音名称推断语言标识
 */
function detectVoiceLang(name = '') {
  const lower = name.toLowerCase();
  if (lower.includes('chinese') || lower.includes('zh') || lower.includes('huihui') ||
    lower.includes('kangkang') || lower.includes('yaoyao') || lower.includes('xiaoxiao')) {
    return 'zh-CN';
  }
  if (lower.includes('english') || lower.includes('en-us') || lower.includes('zira') ||
    lower.includes('david') || lower.includes('mark')) {
    return 'en-US';
  }
  if (lower.includes('japanese') || lower.includes('ja')) { return 'ja-JP'; }
  if (lower.includes('korean') || lower.includes('ko')) { return 'ko-KR'; }
  return 'zh-CN';
}

/**
 * TTS 服务类
 * 支持浏览器原生 API 和 Tauri TTS 插件
 */
export class TTSService {
  constructor(options = {}) {
    this.synth = null;
    this.isSpeaking = false;
    this.queue = [];
    this.currentUtterance = null;
    this.onStart = options.onStart || (() => { });
    this.onEnd = options.onEnd || (() => { });
    this.onError = options.onError || ((e) => console.error('[TTS]', e));
    this.onProgress = options.onProgress || (() => { });

    // 配置
    this.config = { ...ttsConfig.default, ...options };

    // 可用语音列表
    this.voices = [];

    // 后端类型
    this.backend = 'browser'; // 'browser' | 'rust_tts'

    // 后端能力（由 Rust 端 tts_get_capabilities 提供）
    this.capabilities = {
      supportsPitch: false,
      supportsVoiceSelection: false,
      supportsPause: false,
      rateRange: [0.5, 2.0],
      pitchRange: [0.5, 2.0]
    };

    // 初始化 Promise：外部可 await ttsService.ready 等待后端探测完成
    this.ready = this.init();
  }

  /**
   * 初始化 TTS 服务
   */
  async init() {
    // 尝试初始化 Rust 后端 TTS（Windows SAPI）
    await this.initRustTTS();

    // 如果 Rust TTS 不可用，使用浏览器原生 API
    if (this.backend !== 'rust_tts') {
      this.initBrowserTTS();
    }
  }

  /**
   * 初始化 Rust 后端 TTS（Windows SAPI）
   * 通过 Tauri invoke 调用 Rust 端的 tts_speak 命令
   */
  async initRustTTS() {
    try {
      // 检查 Tauri invoke 是否可用
      if (typeof window.__TAURI_INTERNALS__ === 'undefined') {
        console.log('[TTS] 非 Tauri 环境，跳过 Rust TTS');
        return;
      }

      const { invoke } = window.__TAURI_INTERNALS__;
      const available = await invoke('tts_is_available');

      if (available) {
        this.backend = 'rust_tts';
        console.log('[TTS] ✅ Windows SAPI TTS 已启用');

        // 读取后端能力，供 UI 自适应显示可用控件
        try {
          const caps = await invoke('tts_get_capabilities');
          if (caps) {
            this.capabilities = {
              supportsPitch: !!caps.supportsPitch,
              supportsVoiceSelection: !!caps.supportsVoiceSelection,
              supportsPause: !!caps.supportsPause,
              rateRange: caps.rateRange || [0.5, 2.0],
              pitchRange: caps.pitchRange || [0.5, 2.0]
            };
          }
        } catch (e) {
          console.warn('[TTS] 读取 TTS 能力失败:', e);
        }

        // 回填已安装语音列表（SAPI 语音以系统名标识）
        try {
          const voiceNames = await invoke('tts_get_voices');
          this.voices = (voiceNames || []).map((name) => ({
            name,
            lang: detectVoiceLang(name),
            localService: true,
            voiceURI: name
          }));
          console.log('[TTS] 可用语音:', this.voices.map(v => v.name));
        } catch (e) {
          console.warn('[TTS] 获取系统语音列表失败:', e);
        }
      } else {
        console.log('[TTS] Windows SAPI TTS 不可用，使用浏览器 TTS');
      }
    } catch (e) {
      console.log('[TTS] Rust TTS 检测失败，使用浏览器 TTS:', e.message || e);
    }
  }

  /**
   * 重新拉取可用语音（系统安装新语音后调用）
   */
  async refreshVoices() {
    if (this.backend === 'rust_tts') {
      try {
        const { invoke } = window.__TAURI_INTERNALS__;
        const voiceNames = await invoke('tts_get_voices');
        this.voices = (voiceNames || []).map((name) => ({
          name,
          lang: detectVoiceLang(name),
          localService: true,
          voiceURI: name
        }));
      } catch (e) {
        console.warn('[TTS] 刷新语音列表失败:', e);
      }
      return this.voices;
    }

    this.loadVoices();
    return this.voices;
  }

  /**
   * 初始化浏览器原生 TTS
   */
  initBrowserTTS() {
    if ('speechSynthesis' in window) {
      this.synth = window.speechSynthesis;

      // WebView2 修复：先 cancel 清除可能残留的暂停/播放状态
      try { this.synth.cancel(); } catch (e) { /* ignore */ }

      // 预加载语音列表（某些浏览器需要先调用 getVoices 触发异步加载）
      this.loadVoices();

      // 监听语音列表变化（异步加载完成后触发）
      this.synth.onvoiceschanged = () => {
        this.loadVoices();
        console.log(`[TTS] 语音列表已更新: ${this.voices.length} 个语音`);
        // 语音加载完成后，检查是否有中文语音
        if (this.voices.length > 0) {
          const hasChinese = this.voices.some(v =>
            v.lang.includes('zh') || v.lang.includes('CN')
          );
          console.log(`[TTS] 中文语音: ${hasChinese ? '可用' : '不可用'}`);
        }
      };

      // WebView2 修复：定期检查 voices 是否已加载
      // 某些 WebView2 环境中 onvoiceschanged 可能不触发
      this._voiceCheckTimer = setInterval(() => {
        if (this.synth) {
          const currentVoices = this.synth.getVoices();
          if (currentVoices.length !== this.voices.length) {
            this.loadVoices();
            console.log(`[TTS] 定期检查发现语音变化: ${currentVoices.length} 个语音`);
          }
        }
      }, 2000);

      // 15 秒后停止定期检查
      setTimeout(() => {
        if (this._voiceCheckTimer) {
          clearInterval(this._voiceCheckTimer);
          this._voiceCheckTimer = null;
        }
      }, 15000);

      console.log('[TTS] 浏览器 TTS API 已初始化, voices 数量:', this.voices.length);
    } else {
      console.warn('[TTS] 浏览器不支持 speechSynthesis');
    }
  }

  /**
   * 加载可用语音
   */
  loadVoices() {
    if (!this.synth) { return; }

    this.voices = this.synth.getVoices();

    // 按语言分组
    this.voicesByLang = {};
    this.voices.forEach(voice => {
      const lang = voice.lang.split('-')[0];
      if (!this.voicesByLang[lang]) {
        this.voicesByLang[lang] = [];
      }
      this.voicesByLang[lang].push(voice);
    });

    console.log(`[TTS] 已加载 ${this.voices.length} 个语音`);
  }

  /**
   * 获取中文语音
   */
  getChineseVoice() {
    const chineseVoices = this.voices.filter(v =>
      v.lang.includes('zh') || v.lang.includes('CN')
    );

    if (chineseVoices.length > 0) {
      // 优先选择女性声音
      const femaleVoice = chineseVoices.find(v =>
        v.name.includes('female') ||
        v.name.includes('Female') ||
        v.name.includes('女') ||
        v.name.includes('Microsoft') ||
        v.name.includes('Google')
      );
      return femaleVoice || chineseVoices[0];
    }

    return null;
  }

  /**
   * 获取英文语音
   */
  getEnglishVoice() {
    const englishVoices = this.voices.filter(v =>
      v.lang.includes('en')
    );

    return englishVoices[0] || null;
  }

  /**
   * 设置语音参数
   */
  setConfig(config) {
    this.config = { ...this.config, ...config };
  }

  /**
   * 使用预设
   */
  usePreset(presetName) {
    if (ttsConfig.presets[presetName]) {
      this.setConfig(ttsConfig.presets[presetName]);
      console.log(`[TTS] 使用预设: ${presetName}`);
    }
  }

  /**
   * 朗读文本
   */
  async speak(text, options = {}) {
    if (!text || !text.trim()) {
      return false;
    }

    // 等待后端探测完成，避免首句落在错误的合成后端
    try { await this.ready; } catch (e) { /* ignore */ }

    if (this.backend === 'rust_tts') {
      return this.speakWithRustTTS(text, options);
    }
    return this.speakWithBrowser(text, options);
  }

  /**
   * 使用 Rust 后端 Windows SAPI TTS 朗读
   */
  async speakWithRustTTS(text, options = {}) {
    try {
      const { invoke } = window.__TAURI_INTERNALS__;

      this.isSpeaking = true;
      this.onStart({ text });
      console.log(`[TTS] Rust SAPI 朗读: ${text.substring(0, 50)}...`);

      const rate = options.rate ?? this.config.rate;
      const volume = options.volume ?? this.config.volume;
      const pitch = options.pitch ?? this.config.pitch;

      // voice 既可能是语音名字符串，也可能是浏览器语音对象
      const voiceOption = options.voice ?? this.config.voice;
      const voice = typeof voiceOption === 'string'
        ? voiceOption
        : (voiceOption && voiceOption.name) || null;

      const result = await invoke('tts_speak', {
        text,
        rate,
        volume,
        pitch: this.capabilities.supportsPitch ? pitch : null,
        voice: this.capabilities.supportsVoiceSelection ? voice : null
      });

      this.isSpeaking = false;
      if (result) {
        this.onEnd({ text });
        console.log('[TTS] Rust SAPI 朗读完成');
      }
      return result;
    } catch (e) {
      console.error('[TTS] Rust SAPI TTS 错误:', e);
      this.isSpeaking = false;
      this.onError(e);
      return false;
    }
  }

  /**
   * 使用浏览器原生 API 朗读
   */
  speakWithBrowser(text, options = {}) {
    if (!this.synth) {
      console.error('[TTS] synth 不可用，尝试重新初始化');
      this.initBrowserTTS();
      if (!this.synth) {
        this.onError(new Error('TTS 服务不可用'));
        return false;
      }
    }

    if (this.isSpeaking) {
      // 添加到队列
      this.queue.push({ text, options });
      console.log(`[TTS] 添加到队列，当前队列长度: ${this.queue.length}`);
      return true;
    }

    // WebView2 修复：先 cancel + 短暂等待，清除残留状态
    try { this.synth.cancel(); } catch (e) { /* ignore */ }

    // 重新加载 voices（确保有最新语音列表）
    this.loadVoices();

    // 创建语音合成对象
    const utterance = new SpeechSynthesisUtterance(text);

    // 设置参数
    utterance.lang = options.lang || this.config.lang;
    utterance.rate = options.rate || this.config.rate;
    utterance.pitch = options.pitch || this.config.pitch;
    utterance.volume = Math.max(0, Math.min(1, options.volume ?? this.config.volume));

    // 选择语音 - 只在有可用语音时才设置
    if (options.voice) {
      utterance.voice = options.voice;
    } else if (this.voices.length > 0) {
      if (utterance.lang.includes('zh')) {
        const chineseVoice = this.getChineseVoice();
        if (chineseVoice) { utterance.voice = chineseVoice; }
      } else if (utterance.lang.includes('en')) {
        const englishVoice = this.getEnglishVoice();
        if (englishVoice) { utterance.voice = englishVoice; }
      }
    } else {
      // WebView2 修复：voices 为空时，稍后重试
      console.warn('[TTS] 语音列表为空，将在 500ms 后重试');
      setTimeout(() => {
        this.loadVoices();
        this._retrySpeak(text, options);
      }, 500);
      return true;
    }

    console.log(`[TTS] 朗读参数: lang=${utterance.lang}, rate=${utterance.rate}, volume=${utterance.volume}, voice=${utterance.voice?.name || 'default'}, voices=${this.voices.length}`);

    // 事件处理
    utterance.onstart = () => {
      this.isSpeaking = true;
      this.currentUtterance = utterance;
      this.onStart({ text });
      console.log(`[TTS] 开始朗读: ${text.substring(0, 50)}...`);
    };

    utterance.onend = () => {
      console.log('[TTS] 朗读结束');
      this.isSpeaking = false;
      this.currentUtterance = null;
      this.onEnd({ text });
      this.processQueue();
    };

    utterance.onerror = (event) => {
      console.error('[TTS] 朗读错误:', event.error, 'message:', event.message, 'utterance:', event.utterance?.text?.substring(0, 30));
      this.isSpeaking = false;
      this.currentUtterance = null;
      this.onError(event);

      // WebView2 修复：如果错误是 "canceled" 或 "interrupted"，尝试重试
      if (event.error === 'canceled' || event.error === 'interrupted') {
        console.log('[TTS] 检测到 cancel/interrupt 错误，将在 300ms 后重试');
        setTimeout(() => this._retrySpeak(text, options), 300);
      }

      this.processQueue();
    };

    utterance.onboundary = (event) => {
      this.onProgress({
        name: event.name,
        charIndex: event.charIndex,
        charLength: event.charLength,
        elapsedTime: event.elapsedTime
      });
    };

    // 开始朗读
    this.synth.speak(utterance);

    // WebView2 修复：某些情况下 speak 可能不会自动触发
    // 使用多个延迟检查确保语音开始播放
    [100, 300, 600].forEach(delay => {
      setTimeout(() => {
        if (!this.synth) { return; }
        // 如果语音还没开始（paused 状态），尝试 resume
        if (this.synth.paused) {
          console.log(`[TTS] 延迟${delay}ms检测到 paused 状态，尝试 resume`);
          try { this.synth.resume(); } catch (e) { /* ignore */ }
        }
        // 如果 speaking 为 false 且 pending 为 false，可能被静默阻止了
        if (!this.synth.speaking && !this.synth.pending) {
          console.warn(`[TTS] 延迟${delay}ms检测到语音未播放，可能被浏览器阻止`);
        }
      }, delay);
    });

    return true;
  }

  /**
   * 重试朗读（用于 voices 为空或被 cancel 后的重试）
   */
  _retrySpeak(text, options = {}) {
    if (this.isSpeaking) {
      this.queue.push({ text, options });
      return;
    }

    try { this.synth?.cancel(); } catch (e) { /* ignore */ }
    this.loadVoices();

    const utterance = new SpeechSynthesisUtterance(text);
    utterance.lang = options.lang || this.config.lang;
    utterance.rate = options.rate || this.config.rate;
    utterance.pitch = options.pitch || this.config.pitch;
    utterance.volume = Math.max(0, Math.min(1, options.volume ?? this.config.volume));

    if (this.voices.length > 0) {
      if (utterance.lang.includes('zh')) {
        const chineseVoice = this.getChineseVoice();
        if (chineseVoice) { utterance.voice = chineseVoice; }
      }
    }

    utterance.onstart = () => {
      this.isSpeaking = true;
      this.currentUtterance = utterance;
      this.onStart({ text });
      console.log(`[TTS] (重试) 开始朗读: ${text.substring(0, 50)}...`);
    };

    utterance.onend = () => {
      console.log('[TTS] (重试) 朗读结束');
      this.isSpeaking = false;
      this.currentUtterance = null;
      this.onEnd({ text });
      this.processQueue();
    };

    utterance.onerror = (event) => {
      console.error('[TTS] (重试) 朗读错误:', event.error, event);
      this.isSpeaking = false;
      this.currentUtterance = null;
      this.onError(event);
      this.processQueue();
    };

    console.log(`[TTS] 重试朗读: ${text.substring(0, 50)}...`);
    this.synth?.speak(utterance);

    // 重试也加延迟检查
    setTimeout(() => {
      if (this.synth?.paused) {
        try { this.synth.resume(); } catch (e) { /* ignore */ }
      }
    }, 200);
  }

  /**
   * 处理队列
   */
  processQueue() {
    if (this.queue.length > 0 && !this.isSpeaking) {
      const next = this.queue.shift();
      setTimeout(() => {
        this.speak(next.text, next.options);
      }, 100);
    }
  }

  /**
   * 停止朗读
   */
  stop() {
    if (this.backend === 'rust_tts') {
      // 通过 Tauri invoke 调用 Rust 端的 tts_stop 命令
      if (typeof window.__TAURI_INTERNALS__ !== 'undefined') {
        const { invoke } = window.__TAURI_INTERNALS__;
        invoke('tts_stop').catch(e => {
          console.warn('[TTS] 调用 tts_stop 失败:', e);
        });
      }
    } else if (this.synth) {
      this.synth.cancel();
    }
    this.isSpeaking = false;
    this.queue = [];
    this.currentUtterance = null;
    console.log('[TTS] 已停止');
  }

  /**
   * 暂停朗读
   */
  pause() {
    if (this.backend === 'browser' && this.synth && this.isSpeaking) {
      this.synth.pause();
      console.log('[TTS] 已暂停');
    } else if (this.backend === 'rust_tts' && !this.capabilities.supportsPause) {
      console.warn('[TTS] 当前后端不支持暂停，可使用 stop() 停止朗读');
    }
  }

  /**
   * 恢复朗读
   */
  resume() {
    if (this.backend === 'browser' && this.synth) {
      this.synth.resume();
      console.log('[TTS] 已恢复');
    }
  }

  /**
   * 检查是否正在朗读
   */
  getIsSpeaking() {
    return this.isSpeaking;
  }

  /**
   * 获取队列长度
   */
  getQueueLength() {
    return this.queue.length;
  }

  /**
   * 获取可用语音列表
   */
  getAvailableVoices() {
    return this.voices;
  }

  /**
   * 获取后端能力
   */
  getCapabilities() {
    return this.capabilities;
  }

  /**
   * 获取当前后端类型
   */
  getBackend() {
    return this.backend;
  }

  /**
   * 销毁服务
   */
  destroy() {
    this.stop();
    if (this._voiceCheckTimer) {
      clearInterval(this._voiceCheckTimer);
      this._voiceCheckTimer = null;
    }
    this.synth = null;
    this.voices = [];
    console.log('[TTS] 服务已销毁');
  }
}

/**
 * AI 语音助手类
 * 结合语音识别和 TTS
 */
export class AIAudioAssistant {
  constructor(options = {}) {
    this.tts = new TTSService(options);
    this.speechRecognition = null;
    this.isListening = false;

    // 配置
    this.wakeWord = options.wakeWord || '小助手';
    this.autoResponse = options.autoResponse !== false;

    // 回调
    this.onWakeWordDetected = options.onWakeWordDetected || (() => { });
    this.onCommandRecognized = options.onCommandRecognized || (() => { });
    this.onSpeakingStart = options.onSpeakingStart || (() => { });
    this.onSpeakingEnd = options.onSpeakingEnd || (() => { });

    // 命令映射
    this.commandHandlers = new Map();

    // 初始化语音识别
    if ('webkitSpeechRecognition' in window || 'SpeechRecognition' in window) {
      const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition;
      this.speechRecognition = new SpeechRecognition();
      this.speechRecognition.lang = options.lang || 'zh-CN';
      this.speechRecognition.continuous = true;
      this.speechRecognition.interimResults = true;

      this.speechRecognition.onresult = (event) => {
        let finalTranscript = '';
        let interimTranscript = '';

        for (let i = event.resultIndex; i < event.results.length; i++) {
          const transcript = event.results[i][0].transcript;
          if (event.results[i].isFinal) {
            finalTranscript += transcript;
          } else {
            interimTranscript += transcript;
          }
        }

        if (finalTranscript) {
          this.processCommand(finalTranscript);
        }
      };

      this.speechRecognition.onerror = (event) => {
        if (event.error !== 'no-speech') {
          console.error('[AI助手] 识别错误:', event.error);
        }
      };

      this.speechRecognition.onend = () => {
        if (this.isListening) {
          try {
            this.speechRecognition.start();
          } catch (e) {
            console.warn('[AI助手] 重新启动识别失败');
          }
        }
      };
    }

    // TTS 事件
    this.tts.onStart = () => this.onSpeakingStart();
    this.tts.onEnd = () => this.onSpeakingEnd();
  }

  /**
   * 开始监听
   */
  startListening() {
    if (!this.speechRecognition) {
      console.warn('[AI助手] 语音识别不可用');
      return false;
    }

    if (this.isListening) { return true; }

    try {
      this.speechRecognition.start();
      this.isListening = true;
      console.log('[AI助手] 开始监听');
      return true;
    } catch (e) {
      console.error('[AI助手] 启动监听失败:', e);
      return false;
    }
  }

  /**
   * 停止监听
   */
  stopListening() {
    if (this.speechRecognition && this.isListening) {
      this.speechRecognition.stop();
      this.isListening = false;
      console.log('[AI助手] 已停止监听');
    }
  }

  /**
   * 处理命令
   */
  processCommand(text) {
    const normalizedText = text.toLowerCase().trim();
    console.log('[AI助手] 识别到:', text);

    // 检查唤醒词
    if (!normalizedText.includes(this.wakeWord.toLowerCase())) {
      return;
    }

    this.onWakeWordDetected(text);

    // 提取命令
    const commandText = normalizedText
      .replace(this.wakeWord.toLowerCase(), '')
      .trim();

    if (!commandText) { return; }

    // 查找命令处理器
    for (const [pattern, handler] of this.commandHandlers) {
      if (commandText.includes(pattern)) {
        this.onCommandRecognized({ text, pattern, commandText });
        const response = handler(commandText);
        if (response && this.autoResponse) {
          this.speak(response);
        }
        return;
      }
    }

    // 默认回复
    this.speak('抱歉，我没有理解您的命令');
  }

  /**
   * 注册命令
   */
  registerCommand(pattern, handler) {
    this.commandHandlers.set(pattern.toLowerCase(), handler);
  }

  /**
   * 说话
   */
  speak(text, options = {}) {
    return this.tts.speak(text, options);
  }

  /**
   * 停止说话
   */
  stopSpeaking() {
    this.tts.stop();
  }

  /**
   * 设置唤醒词
   */
  setWakeWord(word) {
    this.wakeWord = word;
  }

  /**
   * 销毁
   */
  destroy() {
    this.stopListening();
    this.tts.destroy();
    this.commandHandlers.clear();
  }
}

// 导出单例
export const ttsService = new TTSService();
export const aiAudioAssistant = new AIAudioAssistant();

// 便捷函数
export const speak = (text, options) => ttsService.speak(text, options);
export const stopSpeaking = () => ttsService.stop();
export const pauseSpeaking = () => ttsService.pause();
export const resumeSpeaking = () => ttsService.resume();
