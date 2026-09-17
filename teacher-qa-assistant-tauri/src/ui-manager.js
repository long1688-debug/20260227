export class UIManager {
  constructor() {
    this.toggleBtn = document.getElementById('toggle-btn');
    this.closeBtn = document.getElementById('close-btn');
    this.sendBtn = document.getElementById('send-btn');
    this.inputText = document.getElementById('input-text');
    this.messagesContainer = document.getElementById('messages');
    this.modelStatus = document.getElementById('model-status');
    this.qaPanel = document.getElementById('qa-panel');
    this.sendText = this.sendBtn.querySelector('.send-text');
    this.loadingText = this.sendBtn.querySelector('.loading-text');

    this.voiceInputBtn = document.getElementById('voice-input-btn');
    this.voiceToggleBtn = document.getElementById('voice-toggle-btn');
    this.voiceOutputBtn = document.getElementById('voice-output-btn');
    this.stopSpeakingBtn = document.getElementById('stop-speaking-btn');
    this.voiceStatus = document.getElementById('voice-status');
    this.interimText = document.getElementById('interim-text');

    this.isOpen = false;
    this.isLoading = false;
    this.isListening = false;
    this.isSpeaking = false;
    this.voiceEnabled = false;
    this.autoSpeak = false;

    this.onSendCallback = null;
    this.onVoiceInputCallback = null;
    this.onVoiceToggleCallback = null;
    this.onVoiceOutputToggleCallback = null;
    this.onStopSpeakingCallback = null;

    this.setupEventListeners();
  }

  setupEventListeners() {
    this.toggleBtn.addEventListener('click', () => this.togglePanel());
    this.closeBtn.addEventListener('click', () => this.closePanel());

    this.sendBtn.addEventListener('click', () => this.handleSend());

    this.inputText.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        this.handleSend();
      }
    });

    this.inputText.addEventListener('input', () => {
      this.autoResize();
    });

    if (this.voiceInputBtn) {
      this.voiceInputBtn.addEventListener('click', () => {
        if (this.onVoiceInputCallback) {
          this.onVoiceInputCallback();
        }
      });
    }

    if (this.voiceToggleBtn) {
      this.voiceToggleBtn.addEventListener('click', () => {
        this.voiceEnabled = !this.voiceEnabled;
        this.updateVoiceToggleState();
        if (this.onVoiceToggleCallback) {
          this.onVoiceToggleCallback(this.voiceEnabled);
        }
      });
    }

    if (this.voiceOutputBtn) {
      this.voiceOutputBtn.addEventListener('click', () => {
        this.autoSpeak = !this.autoSpeak;
        this.updateVoiceOutputState();
        if (this.onVoiceOutputToggleCallback) {
          this.onVoiceOutputToggleCallback(this.autoSpeak);
        }
      });
    }

    if (this.stopSpeakingBtn) {
      this.stopSpeakingBtn.addEventListener('click', () => {
        if (this.onStopSpeakingCallback) {
          this.onStopSpeakingCallback();
        }
      });
    }
  }

  togglePanel() {
    this.isOpen = !this.isOpen;
    if (this.isOpen) {
      this.qaPanel.classList.remove('hidden');
      this.inputText.focus();
    } else {
      this.qaPanel.classList.add('hidden');
    }
  }

  closePanel() {
    this.isOpen = false;
    this.qaPanel.classList.add('hidden');
  }

  handleSend() {
    const question = this.inputText.value.trim();
    if (!question || this.isLoading) return;

    this.addMessage('user', question);
    this.inputText.value = '';
    this.autoResize();

    if (this.onSendCallback) {
      this.onSendCallback(question);
    }
  }

  onSend(callback) {
    this.onSendCallback = callback;
  }

  onVoiceInput(callback) {
    this.onVoiceInputCallback = callback;
  }

  onVoiceToggle(callback) {
    this.onVoiceToggleCallback = callback;
  }

  onVoiceOutputToggle(callback) {
    this.onVoiceOutputToggleCallback = callback;
  }

  onStopSpeaking(callback) {
    this.onStopSpeakingCallback = callback;
  }

  addMessage(role, content) {
    const messageDiv = document.createElement('div');
    messageDiv.className = `message ${role}`;

    const contentWrapper = document.createElement('div');
    contentWrapper.className = 'message-content-wrapper';

    const contentDiv = document.createElement('div');
    contentDiv.className = 'message-content';
    contentDiv.textContent = content;

    contentWrapper.appendChild(contentDiv);

    if (role === 'assistant') {
      const speakBtn = document.createElement('button');
      speakBtn.className = 'speak-btn';
      speakBtn.innerHTML = '🔊';
      speakBtn.title = '播放语音';
      speakBtn.onclick = () => {
        if (window.assistant && window.assistant.voiceManager) {
          window.assistant.voiceManager.speak(content);
        }
      };
      contentWrapper.appendChild(speakBtn);
    }

    messageDiv.appendChild(contentWrapper);
    this.messagesContainer.appendChild(messageDiv);

    this.scrollToBottom();
  }

  updateStatus(status) {
    this.modelStatus.textContent = status;
  }

  updateVoiceStatus(status) {
    if (this.voiceStatus) {
      this.voiceStatus.textContent = status;
    }
  }

  setLoading(isLoading) {
    this.isLoading = isLoading;
    this.sendBtn.disabled = isLoading;

    if (isLoading) {
      this.sendText.classList.add('hidden');
      this.loadingText.classList.remove('hidden');
    } else {
      this.sendText.classList.remove('hidden');
      this.loadingText.classList.add('hidden');
    }
  }

  setListeningState(isListening, error) {
    this.isListening = isListening;

    if (this.voiceInputBtn) {
      if (isListening) {
        this.voiceInputBtn.classList.add('listening');
        this.voiceInputBtn.title = '点击停止录音';
      } else {
        this.voiceInputBtn.classList.remove('listening');
        this.voiceInputBtn.title = '点击开始语音输入';
      }
    }

    if (error) {
      this.updateVoiceStatus('语音识别错误: ' + error);
    }
  }

  setSpeakingState(isSpeaking) {
    this.isSpeaking = isSpeaking;

    if (this.stopSpeakingBtn) {
      if (isSpeaking) {
        this.stopSpeakingBtn.classList.remove('hidden');
      } else {
        this.stopSpeakingBtn.classList.add('hidden');
      }
    }
  }

  setInputText(text) {
    if (this.inputText) {
      this.inputText.value = text;
      this.autoResize();
    }
    if (this.interimText) {
      this.interimText.textContent = '';
    }
  }

  setInterimText(text) {
    if (this.interimText) {
      this.interimText.textContent = text;
    }
  }

  updateVoiceToggleState() {
    if (this.voiceToggleBtn) {
      if (this.voiceEnabled) {
        this.voiceToggleBtn.classList.add('enabled');
        this.voiceToggleBtn.title = '禁用语音功能';
      } else {
        this.voiceToggleBtn.classList.remove('enabled');
        this.voiceToggleBtn.title = '启用语音功能';
      }
    }
  }

  updateVoiceOutputState() {
    if (this.voiceOutputBtn) {
      if (this.autoSpeak) {
        this.voiceOutputBtn.classList.add('enabled');
        this.voiceOutputBtn.title = '禁用自动朗读';
      } else {
        this.voiceOutputBtn.classList.remove('enabled');
        this.voiceOutputBtn.title = '启用自动朗读';
      }
    }
  }

  autoResize() {
    this.inputText.style.height = 'auto';
    this.inputText.style.height = Math.min(this.inputText.scrollHeight, 100) + 'px';
  }

  scrollToBottom() {
    this.messagesContainer.scrollTop = this.messagesContainer.scrollHeight;
  }

  clearMessages() {
    this.messagesContainer.innerHTML = '';
  }
}
