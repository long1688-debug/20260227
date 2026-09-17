import { QAModelEngine } from './qa-model-engine.js';
import { LocalKnowledgeBase } from './knowledge-base.js';
import { UIManager } from './ui-manager.js';
import { VoiceManager } from './voice-manager.js';
import { ModelManager } from './model-manager.js';

class QAAssistant {
  constructor() {
    this.modelEngine = new QAModelEngine();
    this.modelManager = new ModelManager();
    this.knowledgeBase = new LocalKnowledgeBase();
    this.uiManager = new UIManager();
    this.voiceManager = new VoiceManager();
    this.isReady = false;
    this.voiceEnabled = false;
    this.autoSpeak = false;

    this.init();
  }

  async init() {
    try {
      this.uiManager.updateStatus('正在初始化...');

      await this.knowledgeBase.init();
      this.uiManager.updateStatus('知识库已加载');

      await this.modelManager.init();

      if (this.modelManager.hasModel()) {
        await this.modelEngine.init();
        this.uiManager.updateStatus('AI 模型已就绪');
      } else {
        this.uiManager.updateStatus('使用模拟模式（可下载真实模型）');
        this.setupModelDownloadUI();
      }

      this.setupVoiceControls();
      this.setupEventListeners();

      this.isReady = true;
      this.uiManager.updateVoiceStatus('语音功能已就绪');

    } catch (error) {
      console.error('初始化失败:', error);
      this.uiManager.updateStatus('初始化失败: ' + error.message);
    }
  }

  setupModelDownloadUI() {
    this.uiManager.onModelDownload(async (modelId) => {
      try {
        this.uiManager.updateStatus('正在下载模型...');

        await this.modelManager.downloadModel(modelId);

        this.uiManager.updateStatus('模型下载成功，重新加载...');
        await this.modelEngine.init();
        this.uiManager.updateStatus('AI 模型已就绪');

      } catch (error) {
        console.error('模型下载失败:', error);
        this.uiManager.updateStatus('模型下载失败: ' + error.message);
      }
    });
  }

  setupVoiceControls() {
    this.voiceManager.onTranscript((text, isFinal) => {
      if (isFinal) {
        this.uiManager.setInputText(text);
        this.handleSend(text);
      } else {
        this.uiManager.setInterimText(text);
      }
    });

    this.voiceManager.onListeningChange((isListening, error) => {
      this.uiManager.setListeningState(isListening, error);
    });

    this.voiceManager.onSpeakingChange((isSpeaking) => {
      this.uiManager.setSpeakingState(isSpeaking);
    });

    this.uiManager.onVoiceToggle((enabled) => {
      this.voiceEnabled = enabled;
      this.uiManager.updateVoiceStatus(enabled ? '语音功能已启用' : '语音功能已禁用');
    });

    this.uiManager.onVoiceInput(() => {
      if (this.voiceManager.isListening) {
        this.voiceManager.stopListening();
      } else {
        this.voiceManager.startListening();
      }
    });

    this.uiManager.onVoiceOutputToggle((autoSpeak) => {
      this.autoSpeak = autoSpeak;
    });

    this.uiManager.onStopSpeaking(() => {
      this.voiceManager.stopSpeaking();
    });
  }

  setupEventListeners() {
    this.uiManager.onSend(async (question) => {
      if (!this.isReady) {
        this.uiManager.addMessage('assistant', '模型尚未就绪，请稍后再试。');
        return;
      }

      await this.handleSend(question);
    });
  }

  async handleSend(question) {
    if (!this.isReady) {
      this.uiManager.addMessage('assistant', '模型尚未就绪，请稍后再试。');
      return;
    }

    try {
      this.uiManager.setLoading(true);

      const answer = await this.generateAnswer(question);
      this.uiManager.addMessage('assistant', answer);

      if (this.autoSpeak && this.voiceEnabled) {
        this.voiceManager.speak(answer);
      }

    } catch (error) {
      console.error('生成答案失败:', error);
      this.uiManager.addMessage('assistant', '抱歉，生成答案时出现错误。');
    } finally {
      this.uiManager.setLoading(false);
    }
  }

  async generateAnswer(question) {
    const cachedAnswer = await this.knowledgeBase.search(question);
    if (cachedAnswer) {
      return cachedAnswer;
    }

    return await this.modelEngine.generate(question);
  }
}

const assistant = new QAAssistant();
window.assistant = assistant;

export { QAAssistant };
