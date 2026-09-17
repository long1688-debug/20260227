export class VoiceManager {
  constructor() {
    this.recognition = null;
    this.synthesis = window.speechSynthesis;
    this.isListening = false;
    this.isSpeaking = false;
    this.onTranscriptCallback = null;
    this.onListeningChangeCallback = null;
    this.onSpeakingChangeCallback = null;

    this.initSpeechRecognition();
  }

  initSpeechRecognition() {
    const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition;

    if (!SpeechRecognition) {
      console.warn('浏览器不支持语音识别功能');
      this.recognition = null;
      return;
    }

    this.recognition = new SpeechRecognition();
    this.recognition.lang = 'zh-CN';
    this.recognition.continuous = false;
    this.recognition.interimResults = true;
    this.recognition.maxAlternatives = 1;

    this.recognition.onresult = (event) => {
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

      if (finalTranscript && this.onTranscriptCallback) {
        this.onTranscriptCallback(finalTranscript, true);
      } else if (interimTranscript && this.onTranscriptCallback) {
        this.onTranscriptCallback(interimTranscript, false);
      }
    };

    this.recognition.onstart = () => {
      this.isListening = true;
      if (this.onListeningChangeCallback) {
        this.onListeningChangeCallback(true);
      }
    };

    this.recognition.onend = () => {
      this.isListening = false;
      if (this.onListeningChangeCallback) {
        this.onListeningChangeCallback(false);
      }
    };

    this.recognition.onerror = (event) => {
      console.error('语音识别错误:', event.error);
      this.isListening = false;
      if (this.onListeningChangeCallback) {
        this.onListeningChangeCallback(false, event.error);
      }
    };
  }

  startListening() {
    if (!this.recognition) {
      console.warn('语音识别不可用');
      return false;
    }

    if (this.isListening) {
      this.stopListening();
      return false;
    }

    try {
      this.recognition.start();
      return true;
    } catch (error) {
      console.error('启动语音识别失败:', error);
      return false;
    }
  }

  stopListening() {
    if (this.recognition && this.isListening) {
      this.recognition.stop();
    }
  }

  onTranscript(callback) {
    this.onTranscriptCallback = callback;
  }

  onListeningChange(callback) {
    this.onListeningChangeCallback = callback;
  }

  speak(text, options = {}) {
    const {
      rate = 1.0,
      pitch = 1.0,
      volume = 1.0,
      lang = 'zh-CN'
    } = options;

    if (!this.synthesis) {
      console.warn('浏览器不支持语音合成');
      return false;
    }

    this.stopSpeaking();

    const utterance = new SpeechSynthesisUtterance(text);
    utterance.rate = rate;
    utterance.pitch = pitch;
    utterance.volume = volume;
    utterance.lang = lang;

    const chineseVoice = this.synthesis.getVoices().find(voice =>
      voice.lang.includes('zh') || voice.lang.includes('CN')
    );

    if (chineseVoice) {
      utterance.voice = chineseVoice;
    }

    utterance.onstart = () => {
      this.isSpeaking = true;
      if (this.onSpeakingChangeCallback) {
        this.onSpeakingChangeCallback(true);
      }
    };

    utterance.onend = () => {
      this.isSpeaking = false;
      if (this.onSpeakingChangeCallback) {
        this.onSpeakingChangeCallback(false);
      }
    };

    utterance.onerror = (event) => {
      console.error('语音合成错误:', event);
      this.isSpeaking = false;
      if (this.onSpeakingChangeCallback) {
        this.onSpeakingChangeCallback(false);
      }
    };

    this.synthesis.speak(utterance);
    return true;
  }

  stopSpeaking() {
    if (this.synthesis && this.isSpeaking) {
      this.synthesis.cancel();
      this.isSpeaking = false;
      if (this.onSpeakingChangeCallback) {
        this.onSpeakingChangeCallback(false);
      }
    }
  }

  onSpeakingChange(callback) {
    this.onSpeakingChangeCallback = callback;
  }

  isSpeechRecognitionSupported() {
    return !!(window.SpeechRecognition || window.webkitSpeechRecognition);
  }

  isSpeechSynthesisSupported() {
    return !!window.speechSynthesis;
  }

  getAvailableVoices() {
    if (!this.synthesis) return [];
    return this.synthesis.getVoices();
  }

  destroy() {
    this.stopListening();
    this.stopSpeaking();

    if (this.recognition) {
      this.recognition.onresult = null;
      this.recognition.onstart = null;
      this.recognition.onend = null;
      this.recognition.onerror = null;
    }
  }
}
