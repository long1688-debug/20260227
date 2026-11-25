<template>
  <div class="qa-assistant-panel">
    <!-- 欢迎消息 -->
    <div
      v-if="!conversationStarted"
      class="welcome-section"
    >
      <div class="welcome-icon">
        💬
      </div>
      <h3>AI 问答助手</h3>
      <p>教学相关的问题，随时问我！</p>
      <div class="quick-questions">
        <button
          v-for="q in quickQuestions"
          :key="q"
          class="quick-q-btn"
          @click="askQuestion(q)"
        >
          {{ q }}
        </button>
      </div>
    </div>

    <!-- 对话区域 -->
    <div
      v-else
      class="conversation-section"
    >
      <div
        ref="messagesContainer"
        class="messages-container"
      >
        <div
          v-for="(msg, index) in messages"
          :key="index"
          class="message"
          :class="msg.role"
        >
          <div class="message-avatar">
            {{ msg.role === 'user' ? '👤' : '🤖' }}
          </div>
          <div class="message-content">
            <div class="message-text">
              {{ msg.content }}
            </div>
            <div class="message-time">
              {{ msg.time }}
            </div>
            <!-- 语音播放按钮（仅 AI 回复） -->
            <button
              v-if="msg.role === 'assistant'"
              class="voice-play-btn"
              :disabled="isSpeaking && speakingIndex === index"
              :title="isSpeaking && speakingIndex === index ? '正在播放...' : '播放语音'"
              @click="playVoice(msg.content, index)"
            >
              {{ isSpeaking && speakingIndex === index ? '🔊' : '🔈' }}
            </button>
          </div>
        </div>
        <div
          v-if="isThinking"
          class="message assistant thinking"
        >
          <div class="message-avatar">
            🤖
          </div>
          <div class="message-content">
            <div class="thinking-dots">
              <span />
              <span />
              <span />
            </div>
          </div>
        </div>
      </div>

    </div>

    <!-- 输入区域：独立于欢迎/对话分支，任何状态下都可见可用 -->
    <div class="input-area">
      <textarea
        v-model="userInput"
        placeholder="输入您的问题..."
        rows="2"
        class="input-textarea"
        @input="markTextInput"
        @keydown.enter.exact.prevent="sendMessage"
      />
      <div class="input-buttons">
        <!-- 自动语音播报开关（仅文字输入时生效，语音输入始终直接播报） -->
        <label
          class="auto-speak-toggle"
          :title="autoSpeakTitle"
        >
          <input
            v-model="autoSpeakEnabled"
            type="checkbox"
          >
          <span>自动播报</span>
        </label>
        <!-- 语音输入按钮（Rust Whisper 本地识别） -->
        <button
          class="voice-input-btn"
          :disabled="!isVoiceSupported || isProcessingVoice"
          :class="{ 'recording': isRecording }"
          :title="!isVoiceSupported
            ? (voiceEngineStatus === 'loading' ? '语音识别引擎加载中...' : '语音识别引擎不可用')
            : (isRecording ? '点击停止录音' : '点击开始语音输入')"
          @click="toggleVoiceInput"
        >
          {{ isRecording ? '⏹️' : '🎤' }}
        </button>
        <button
          :disabled="!userInput.trim() || isThinking"
          class="send-btn"
          @click="sendMessage"
        >
          {{ isThinking ? '思考中...' : '发送' }}
        </button>
      </div>
    </div>

    <!-- 语音输入状态提示（录音中/识别中） -->
    <div
      v-if="isRecording || isProcessingVoice"
      class="voice-recording-status"
    >
      <div class="recording-indicator">
        <span class="recording-dot" />
        <span>{{ isProcessingVoice ? '正在识别...' : '正在录音...' }}</span>
      </div>
      <div class="recording-text">
        {{ voiceInputText || '请说话...' }}
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, nextTick, onMounted, onUnmounted, watch } from 'vue';
import { useQaEngine } from '@/composables/useQaEngine';
import { useTTSStore } from '@/stores/ttsStore.js';
import { initWhisper, recognizeAudio, getWhisperStatus } from '@/utils/whisper';

const conversationStarted = ref(true);
const messages = ref([]);
const userInput = ref('');
const isThinking = ref(false);
const messagesContainer = ref(null);

// 语音相关状态
const ttsStore = useTTSStore();
const isRecording = ref(false);
const isProcessingVoice = ref(false);
const isSpeaking = ref(false);
const speakingIndex = ref(-1);
// 语音引擎状态：'loading'（加载中）| 'ready'（可用）| 'failed'（不可用）
const voiceEngineStatus = ref('loading');
const voiceInputText = ref('');

// 语音引擎状态同步映射（点击时提示用）
const isVoiceSupported = computed(() => voiceEngineStatus.value === 'ready');

// 录音资源
let mediaStream = null;
let mediaRecorder = null;
let audioChunks = [];

// TTS 播报状态同步：speakingIndex 由本组件维护，播报起止跟随 ttsStore
watch(() => ttsStore.isSpeaking, (speaking) => {
  isSpeaking.value = speaking;
  if (!speaking) {
    speakingIndex.value = -1;
  }
});

// 自动语音播报开关（文字输入时可选；语音输入时强制直接播报）
const autoSpeakEnabled = ref(false);
// 当前输入来源：'text'（键盘/快捷提问）| 'voice'（语音识别）
const inputSource = ref('text');
const autoSpeakTitle = computed(() => autoSpeakEnabled.value
  ? '文字提问后自动语音播报回答（语音输入始终直接播报）'
  : '开启后文字提问的回答将自动语音播报（语音输入始终直接播报）');

// 标记当前输入来自手动键入
const markTextInput = () => {
  inputSource.value = 'text';
};

// 语音识别相关（WebView2 不支持 Web Speech API，改用 Rust Whisper 本地识别）
// 录音 → recognizeAudio → 文本写入输入框并自动发送

// 使用问答引擎
const { modelStatus, isProcessing, statusText, streamingText, isStreaming, initModel, query } = useQaEngine();

const quickQuestions = [
  '如何提高学生课堂参与度？',
  '什么是形成性评价？',
  '如何设计有效的课堂提问？',
  '有哪些好的课堂管理技巧？',
  '如何激发学生学习兴趣？',
  '什么是项目式学习？'
];

const getCurrentTime = () => {
  const now = new Date();
  return `${now.getHours().toString().padStart(2, '0')}:${now.getMinutes().toString().padStart(2, '0')}`;
};

const scrollToBottom = async () => {
  await nextTick();
  if (messagesContainer.value) {
    messagesContainer.value.scrollTop = messagesContainer.value.scrollHeight;
  }
};

const askQuestion = (question) => {
  // 快捷提问视为文字输入（重置语音来源标记）
  inputSource.value = 'text';
  userInput.value = question;
  sendMessage();
};

const sendMessage = async () => {
  const question = userInput.value.trim();
  if (!question || isThinking.value) {return;}

  // 记录本次输入来源，随后重置（语音输入：语音识别写入；文字输入：手动键入/快捷提问）
  const viaVoice = inputSource.value === 'voice';
  inputSource.value = 'text';

  // 添加用户消息
  messages.value.push({
    role: 'user',
    content: question,
    time: getCurrentTime()
  });

  userInput.value = '';
  isThinking.value = true;
  conversationStarted.value = true;
  await scrollToBottom();

  try {
    // 先在列表里放一条空的 AI 消息，随后由 streamingText 的 watch 实时填充（流式打字效果）
    const replyIndex = messages.value.length;
    messages.value.push({
      role: 'assistant',
      content: '',
      time: getCurrentTime()
    });

    // 使用问答引擎获取回答（Rust 逐 token emit → streamingText 更新 → watch 填充上面这条消息）
    const answer = await query(question);
    if (messages.value[replyIndex]) {
      messages.value[replyIndex].content = answer || '抱歉，未能生成回答。';
    }

    // 语音输入 → 直接语音回答；文字输入 → 按"自动播报"开关可选播报
    const answerIndex = messages.value.length - 1;
    if (viaVoice) {
      playVoice(answer, answerIndex);
    } else if (autoSpeakEnabled.value) {
      playVoice(answer, answerIndex);
    }
  } catch (error) {
    console.error('[QA Panel] 获取回答失败:', error);
    const errText = '抱歉，处理您的问题时出现错误。请稍后重试。';
    if (messages.value[replyIndex]) {
      messages.value[replyIndex].content = errText;
    } else {
      messages.value.push({ role: 'assistant', content: errText, time: getCurrentTime() });
    }
    if (viaVoice) {
      playVoice(errText, replyIndex);
    }
  } finally {
    isThinking.value = false;
    await scrollToBottom();
  }
};

// 流式输出：Rust 每 emit 一个 token 就更新最后一条 AI 消息，形成打字机效果
watch(streamingText, (text) => {
  if (!isStreaming.value || !text) {return;}
  const last = messages.value[messages.value.length - 1];
  if (last && last.role === 'assistant') {
    last.content = text;
    void scrollToBottom();
  }
});

// 初始化语音引擎（Rust Whisper 本地识别）
const initVoiceEngine = async () => {
  try {
    const status = await getWhisperStatus();
    if (status.disabled) {
      console.warn('[QA Panel] Whisper 后端未启用（whisper-feature 缺失）');
      voiceEngineStatus.value = 'failed';
      return;
    }
    if (!status.initialized) {
      await initWhisper({ modelType: 'small', language: 'zh' });
    }
    voiceEngineStatus.value = 'ready';
    console.log('[QA Panel] Whisper 语音引擎就绪');
  } catch (error) {
    console.error('[QA Panel] Whisper 初始化失败:', error);
    voiceEngineStatus.value = 'failed';
  }
};

// 开始录音
const startRecording = async () => {
  try {
    mediaStream = await navigator.mediaDevices.getUserMedia({
      audio: {
        echoCancellation: true,
        noiseSuppression: true,
        autoGainControl: true,
        sampleRate: 16000
      }
    });

    audioChunks = [];
    mediaRecorder = new MediaRecorder(mediaStream, {
      mimeType: 'audio/webm;codecs=opus'
    });

    mediaRecorder.ondataavailable = (event) => {
      if (event.data.size > 0) {
        audioChunks.push(event.data);
      }
    };
    // 停止录音后自动识别
    mediaRecorder.onstop = () => {
      processVoiceAudio();
    };

    mediaRecorder.start();
    isRecording.value = true;
    voiceInputText.value = '';
    console.log('[QA Panel] 开始录音');
  } catch (error) {
    console.error('[QA Panel] 录音启动失败:', error);
    voiceInputText.value = '无法访问麦克风，请检查系统录音权限';
  }
};

// 停止录音
const stopRecording = () => {
  if (mediaRecorder && mediaRecorder.state !== 'inactive') {
    mediaRecorder.stop();
  }
  if (mediaStream) {
    mediaStream.getTracks().forEach((track) => track.stop());
    mediaStream = null;
  }
  isRecording.value = false;
  isProcessingVoice.value = true;
  voiceInputText.value = '正在识别，请稍候...';
};

// 处理录音并识别
const processVoiceAudio = async () => {
  try {
    if (audioChunks.length === 0) {
      voiceInputText.value = '未录制到有效音频，请重试';
      return;
    }

    const blob = new Blob(audioChunks, { type: 'audio/webm' });
    const arrayBuffer = await blob.arrayBuffer();
    const audioContext = new AudioContext({ sampleRate: 16000 });
    const audioBuffer = await audioContext.decodeAudioData(arrayBuffer);
    const channelData = audioBuffer.getChannelData(0);

    const result = await recognizeAudio(channelData);
    const text = (result.full_text || '').trim();

    if (text) {
      // 标记输入来源为语音：语音输入提交后将直接语音回答
      inputSource.value = 'voice';
      userInput.value = text;
      voiceInputText.value = text;
      // 识别成功后自动发送
      sendMessage();
    } else {
      voiceInputText.value = '未识别到有效语音，请重试';
    }
  } catch (error) {
    console.error('[QA Panel] 语音识别失败:', error);
    voiceInputText.value = '语音识别失败，请重试';
  } finally {
    isProcessingVoice.value = false;
    audioChunks = [];
  }
};

// 切换语音输入
const toggleVoiceInput = () => {
  if (!isVoiceSupported.value) {
    alert(voiceEngineStatus.value === 'loading'
      ? '语音识别引擎正在加载，请稍候再试'
      : '语音识别引擎不可用（Whisper 初始化失败）');
    return;
  }

  if (isRecording.value) {
    stopRecording();
  } else {
    startRecording();
  }
};

// 播放语音（Rust SAPI TTS，经 ttsStore）
const playVoice = (text, index) => {
  // 正在播放 → 停止
  if (isSpeaking.value) {
    ttsStore.stop();
    isSpeaking.value = false;
    speakingIndex.value = -1;
    return;
  }

  speakingIndex.value = index;
  ttsStore.speak(text, { voiceType: 'announcement' });
};

onMounted(() => {
  // 异步初始化必须在同步钩子注册之后
  (async () => {
    try {
      await ttsStore.init();
    } catch (e) {
      console.error('[QA Panel] TTS 初始化失败:', e);
    }
    await initModel();
    await initVoiceEngine();
  })();
});

onUnmounted(() => {
  // 清理录音资源
  if (mediaStream) {
    mediaStream.getTracks().forEach((track) => track.stop());
    mediaStream = null;
  }
  if (mediaRecorder && mediaRecorder.state !== 'inactive') {
    mediaRecorder.stop();
  }
  mediaRecorder = null;

  // 停止语音播报
  ttsStore.stop();
});

defineExpose({
  sendMessage
});
</script>

<style lang="scss" scoped>
.qa-assistant-panel {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);

    .welcome-section {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: flex-start;
      padding: 12px 12px 16px;
      text-align: center;
      overflow: hidden;

      .welcome-icon {
        font-size: 32px;
        margin-bottom: 6px;
      }

      h3 {
        font-size: 14px;
        margin-bottom: 4px;
        color: var(--oem-primary, #3B82F6);
      }

      p {
        font-size: 12px;
        color: var(--oem-text-dim, #7D8DA1);
        margin-bottom: 12px;
      }

      .quick-questions {
        display: flex;
        flex-direction: column;
        gap: 6px;
        width: 100%;

        .quick-q-btn {
          padding: 8px 12px;
          background: var(--oem-panel-bg, #0A0F18);
          border: 1px solid var(--oem-border, #1B2432);
          color: var(--oem-text, #D6DFE9);
          border-radius: 8px;
          cursor: pointer;
          transition: all 0.2s;
          font-size: 12px;
          text-align: left;

          &:hover {
            background: var(--oem-hover, #16202E);
            border-color: var(--oem-primary, #3B82F6);
          }
        }
      }
    }

  .conversation-section {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;

    .messages-container {
      flex: 1;
      overflow: hidden;
      padding: 12px;
      display: flex;
      flex-direction: column;
      gap: 12px;

      .message {
        display: flex;
        gap: 8px;
        max-width: 90%;

        &.user {
          align-self: flex-end;
          flex-direction: row-reverse;

          .message-content {
            background: var(--oem-primary, #3B82F6);
            color: var(--oem-app-bg, #05070C);
          }
        }

        &.assistant {
          align-self: flex-start;

          .message-content {
            background: var(--oem-panel-bg, #0A0F18);
            border: 1px solid var(--oem-border, #1B2432);
          }
        }

        .message-avatar {
          font-size: 20px;
          flex-shrink: 0;
        }

        .message-content {
          padding: 10px 14px;
          border-radius: 12px;
          max-width: 280px;
          position: relative;

          .message-text {
            font-size: 13px;
            line-height: 1.5;
            white-space: pre-wrap;
          }

          .message-time {
            font-size: 10px;
            opacity: 0.6;
            margin-top: 4px;
            text-align: right;
          }

          .voice-play-btn {
            position: absolute;
            bottom: 4px;
            right: 4px;
            background: transparent;
            border: none;
            cursor: pointer;
            font-size: 16px;
            padding: 2px 4px;
            border-radius: 4px;
            transition: all 0.2s;
            opacity: 0.7;

            &:hover:not(:disabled) {
              opacity: 1;
              background: rgba(59, 130, 246, 0.1);
            }

            &:disabled {
              cursor: not-allowed;
              opacity: 1;
              animation: pulse 1s infinite;
            }
          }
        }

        &.thinking .message-content {
          .thinking-dots {
            display: flex;
            gap: 4px;
            padding: 8px 0;

            span {
              width: 6px;
              height: 6px;
              background: var(--oem-primary, #3B82F6);
              border-radius: 50%;
              animation: thinking 1.4s infinite;

              &:nth-child(2) { animation-delay: 0.2s; }
              &:nth-child(3) { animation-delay: 0.4s; }
            }
          }
        }
      }
    }

    .input-area {
      display: flex;
      flex-direction: column;
      gap: 8px;
      padding: 12px;
      background: var(--oem-panel-bg, #0A0F18);
      border-top: 1px solid var(--oem-border, #1B2432);

      .input-textarea {
        flex: 1;
        padding: 10px;
        background: var(--oem-app-bg, #05070C);
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 8px;
        color: var(--oem-text, #D6DFE9);
        font-size: 13px;
        resize: none;
        font-family: inherit;
        min-height: 40px;

        &:focus {
          outline: none;
          border-color: var(--oem-primary, #3B82F6);
        }
      }

      .input-buttons {
        display: flex;
        gap: 8px;
        align-items: center;

        .auto-speak-toggle {
          display: flex;
          align-items: center;
          gap: 4px;
          padding: 8px 10px;
          background: var(--oem-border, #1B2432);
          border: 1px solid var(--oem-hover, #16202E);
          border-radius: 8px;
          color: var(--oem-text, #D6DFE9);
          font-size: 11px;
          cursor: pointer;
          white-space: nowrap;
          transition: all 0.2s;
          user-select: none;

          &:hover {
            background: var(--oem-hover, #16202E);
            border-color: var(--oem-primary, #3B82F6);
          }

          input[type="checkbox"] {
            accent-color: var(--oem-primary, #3B82F6);
            cursor: pointer;
          }
        }

        .voice-input-btn {
          padding: 10px 12px;
          background: var(--oem-border, #1B2432);
          border: 1px solid var(--oem-hover, #16202E);
          border-radius: 8px;
          color: var(--oem-text, #D6DFE9);
          font-size: 18px;
          cursor: pointer;
          transition: all 0.2s;

          &:hover {
            background: var(--oem-hover, #16202E);
            border-color: var(--oem-primary, #3B82F6);
          }

          &.recording {
            background: #E63946;
            border-color: #E63946;
            animation: pulse 1s infinite;
          }
        }

        .send-btn {
          flex: 1;
          padding: 10px 20px;
          background: var(--oem-primary, #3B82F6);
          border: none;
          border-radius: 8px;
          color: var(--oem-app-bg, #05070C);
          font-weight: 600;
          cursor: pointer;
          transition: all 0.2s;
          font-size: 13px;

          &:hover:not(:disabled) {
            background: #3AB5DB;
          }

          &:disabled {
            opacity: 0.5;
            cursor: not-allowed;
          }
        }
      }
    }

    .voice-recording-status {
      padding: 8px 12px;
      background: var(--oem-app-bg, #05070C);
      border-top: 1px solid var(--oem-border, #1B2432);

      .recording-indicator {
        display: flex;
        align-items: center;
        gap: 8px;
        font-size: 12px;
        color: #E63946;
        margin-bottom: 4px;

        .recording-dot {
          width: 8px;
          height: 8px;
          background: #E63946;
          border-radius: 50%;
          animation: pulse 1s infinite;
        }
      }

      .recording-text {
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
        min-height: 16px;
      }
    }
  }

  /* status-bar removed */
}

@keyframes thinking {
  0%, 60%, 100% { transform: translateY(0); }
  30% { transform: translateY(-6px); }
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}
</style>
