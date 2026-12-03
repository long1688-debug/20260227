<template>
  <div class="qa-assistant-panel">
    <!-- 顶部会话栏 -->
    <div class="chat-header">
      <div class="chat-title">
        <span class="chat-name">AI 问答助手</span>
        <span class="chat-sub">本地知识库 {{ knowledgeCount }} 条<template v-if="supplementalCount"> · 补充 {{ supplementalCount }} 条</template></span>
      </div>
      <span
        class="chat-status"
        :class="{ busy: isThinking }"
      >{{ isThinking ? '对方正在输入…' : '在线' }}</span>
    </div>

    <!-- 欢迎页 -->
    <div
      v-if="!conversationStarted"
      class="chat-body welcome-body"
    >
      <div class="welcome-card">
        <div class="welcome-avatar">
          AI
        </div>
        <h3>AI 问答助手</h3>
        <p>教学相关的问题，随时问我！</p>
      </div>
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
      class="chat-body"
    >
      <div
        ref="messagesContainer"
        class="messages-container"
      >
        <template
          v-for="(msg, index) in messages"
          :key="index"
        >
          <div
            v-if="showTime(index)"
            class="time-divider"
          >
            {{ msg.time }}
          </div>

          <div
            class="message"
            :class="msg.role"
          >
            <div class="avatar">
              <span>{{ msg.role === 'user' ? '我' : 'AI' }}</span>
            </div>

            <div class="bubble-wrap">
              <div
                class="bubble"
                :class="{ wide: msg.type === 'choices' }"
              >
                <div class="message-text">
                  {{ msg.content }}
                </div>

                <div
                  v-if="msg.type === 'choices'"
                  class="choice-list"
                >
                  <button
                    v-for="choice in msg.choices"
                    :key="choice.question"
                    class="choice-item"
                    :class="{ selected: msg.selectedQuestion === choice.question }"
                    @click="selectKnowledgeChoice(msg, choice)"
                  >
                    <span class="choice-title">{{ choice.question }}</span>
                    <span class="choice-score">{{ Math.round(choice.score * 100) }}%</span>
                  </button>
                  <button
                    class="choice-fallback"
                    :disabled="msg.modelFallbackStarted"
                    @click="askModelForChoices(msg)"
                  >
                    {{ msg.modelFallbackStarted ? 'AI 回答中…' : '都不合适，让 AI 回答' }}
                  </button>
                </div>
              </div>

              <div
                v-if="msg.role === 'assistant'"
                class="bubble-meta"
              >
                <span
                  class="source-tag"
                  :class="msg.source || 'kb'"
                >{{ sourceLabel(msg.source) }}</span>
                <button
                  v-if="msg.canSave && !msg.saved"
                  class="save-kb-btn"
                  @click="saveToKnowledge(msg)"
                >
                  存入知识库
                </button>
                <span
                  v-else-if="msg.saved"
                  class="saved-tag"
                >已存入知识库</span>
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
        </template>

        <!-- 对方正在输入 -->
        <div
          v-if="isThinking"
          class="message assistant"
        >
          <div class="avatar">
            <span>AI</span>
          </div>
          <div class="bubble-wrap">
            <div class="bubble">
              <div class="thinking-dots">
                <span />
                <span />
                <span />
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 输入区域 -->
    <div class="chat-input-area">
      <div class="input-box">
        <textarea
          v-model="userInput"
          placeholder="输入您的问题..."
          rows="2"
          class="input-textarea"
          @input="markTextInput"
          @keydown.enter.exact.prevent="sendMessage"
        />
        <div class="input-toolbar">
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
            {{ isThinking ? '思考中…' : '发送' }}
          </button>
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
    </div>
  </div>
</template>

<script setup>
import { ref, computed, nextTick, onMounted, onUnmounted, watch } from 'vue';
import { useQaEngine } from '@/composables/useQaEngine';
import { useTTSStore } from '@/stores/ttsStore.js';
import { initWhisper, recognizeAudio, getWhisperStatus } from '@/utils/whisper';

const conversationStarted = ref(false);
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
const { modelStatus, isProcessing, statusText, streamingText, isStreaming, initModel, query, searchKnowledge, knowledgeCount, supplementalCount, addSupplementalEntry, lastAnswerSource } = useQaEngine();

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

// 微信风格：时间变化时才显示居中的时间分隔
const showTime = (index) => {
  if (index === 0) { return true; }
  const prev = messages.value[index - 1];
  return !prev || prev.time !== messages.value[index].time;
};

// 回答来源标签 + 存入补充知识库
const sourceLabel = (source) => {
  if (source === 'model') { return 'AI 补充'; }
  if (source === 'system') { return '系统'; }
  return '知识库';
};

const applyAnswerMeta = (msg, answer) => {
  if (!msg) { return; }
  const src = lastAnswerSource.value;
  msg.source = src === 'model' ? 'model' : (src === 'kb' ? 'kb' : 'system');
  msg.canSave = src === 'model' && !!answer;
};

const saveToKnowledge = (msg) => {
  if (!msg || msg.saved || !msg.question) { return; }
  const added = addSupplementalEntry(msg.question, msg.content);
  msg.saved = true;
  if (!added) {
    console.log('[QA Panel] 该问题已在知识库中，无需重复保存');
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

  // replyIndex 需要在 try 外声明，catch 块中也要引用
  let replyIndex = -1;

  try {
    // ① 本地知识库模糊匹配：命中时优先给候选/精准答案，避免模型猜测
    const matches = searchKnowledge(question, 5);
    const bestMatch = matches[0];

    // 匹配度很高 → 直接返回知识库精准答案
    if (bestMatch && bestMatch.score >= 0.92) {
      const exactIndex = messages.value.length;
      messages.value.push({
        role: 'assistant',
        content: bestMatch.answer || '该条目暂无答案内容。',
        source: 'kb',
        time: getCurrentTime()
      });
      if (viaVoice || autoSpeakEnabled.value) {
        playVoice(bestMatch.answer, exactIndex);
      }
      return;
    }

    // 有多个相近条目 → 让用户选择最符合的一项
    if (matches.length > 0) {
      messages.value.push({
        role: 'assistant',
        type: 'choices',
        content: `知识库匹配到 ${matches.length} 个相近条目，请选择最符合的一项：`,
        choices: matches,
        sourceQuestion: question,
        selectedQuestion: '',
        modelFallbackStarted: false,
        source: 'kb',
        time: getCurrentTime()
      });
      if (autoSpeakEnabled.value) {
        playVoice('知识库匹配到多个相近条目，请选择最符合的一项。', messages.value.length - 1);
      }
      return;
    }

    // ② 没有知识库候选 → 走原有模型问答
    // 先在列表里放一条空的 AI 消息，随后由 streamingText 的 watch 实时填充（流式打字效果）
    replyIndex = messages.value.length;
    messages.value.push({
      role: 'assistant',
      content: '',
      source: 'model',
      question,
      canSave: false,
      saved: false,
      time: getCurrentTime()
    });

    // 使用问答引擎获取回答（Rust 逐 token emit → streamingText 更新 → watch 填充上面这条消息）
    const answer = await query(question);
    if (messages.value[replyIndex]) {
      messages.value[replyIndex].content = answer || '抱歉，未能生成回答。';
      applyAnswerMeta(messages.value[replyIndex], answer);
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
      messages.value[replyIndex].source = 'system';
      messages.value[replyIndex].canSave = false;
    } else {
      messages.value.push({ role: 'assistant', content: errText, source: 'system', time: getCurrentTime() });
    }
    if (viaVoice) {
      playVoice(errText, replyIndex);
    }
  } finally {
    isThinking.value = false;
    await scrollToBottom();
  }
};

// 选择知识库候选 → 输出该条目的精准答案
const selectKnowledgeChoice = (msg, choice) => {
  if (!msg || !choice) {return;}
  msg.selectedQuestion = choice.question;
  const answer = choice.answer || '该条目暂无答案内容。';
  const answerIndex = messages.value.length;
  messages.value.push({
    role: 'assistant',
    content: answer,
    source: 'kb',
    time: getCurrentTime()
  });
  if (autoSpeakEnabled.value) {
    playVoice(answer, answerIndex);
  }
  void scrollToBottom();
};

// 候选都不合适 → 让模型回答原问题
const askModelForChoices = async (msg) => {
  if (!msg || msg.modelFallbackStarted) {return;}
  msg.modelFallbackStarted = true;
  const question = msg.sourceQuestion || '';
  const replyIndex = messages.value.length;
  messages.value.push({
    role: 'assistant',
    content: '',
    source: 'model',
    question,
    canSave: false,
    saved: false,
    time: getCurrentTime()
  });
  isThinking.value = true;
  try {
    const answer = await query(question);
    if (messages.value[replyIndex]) {
      messages.value[replyIndex].content = answer || '抱歉，未能生成回答。';
      applyAnswerMeta(messages.value[replyIndex], answer);
    }
    if (autoSpeakEnabled.value) {
      playVoice(answer, replyIndex);
    }
  } catch (error) {
    console.error('[QA Panel] 模型回答失败:', error);
    if (messages.value[replyIndex]) {
      messages.value[replyIndex].content = '抱歉，处理您的问题时出现错误。请稍后重试。';
      messages.value[replyIndex].source = 'system';
      messages.value[replyIndex].canSave = false;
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
/* ===== 布局沿用微信，配色使用教师端主题变量 ===== */
.qa-assistant-panel {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
  /* 抵消 SidePanel 内容区 15px 内边距，让聊天界面铺满 */
  margin: -15px;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
  overflow: hidden !important;
  font-size: 13px;
  font-family: 'Microsoft YaHei', 'Segoe UI', system-ui, -apple-system, sans-serif;
}

/* ===== 顶部会话栏 ===== */
.chat-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  height: 52px;
  padding: 0 14px;
  flex-shrink: 0;
  background: var(--oem-panel-bg, #0A0F18);
  border-bottom: 1px solid var(--oem-border, #1B2432);

  .chat-title {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .chat-name {
    font-size: 15px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    line-height: 1.2;
  }

  .chat-sub {
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
  }

  .chat-status {
    flex-shrink: 0;
    font-size: 11px;
    color: #4ade80;

    &.busy {
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

/* ===== 聊天主体 ===== */
.chat-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--oem-app-bg, #05070C);
}

/* ---------- 欢迎页 ---------- */
.welcome-body {
  padding: 26px 16px 20px;
  overflow-y: auto;

  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.18);
    border-radius: 3px;
  }
}

.welcome-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  gap: 6px;
  margin-bottom: 20px;

  .welcome-avatar {
    width: 56px;
    height: 56px;
    border-radius: 12px;
    background: var(--oem-primary, #3B82F6);
    color: var(--oem-app-bg, #05070C);
    font-size: 18px;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 4px;
    box-shadow: 0 2px 10px rgba(59, 130, 246, 0.35);
  }

  h3 {
    font-size: 15px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    margin: 0;
  }

  p {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
    margin: 0;
  }
}

.quick-questions {
  display: flex;
  flex-direction: column;
  gap: 8px;

  .quick-q-btn {
    padding: 10px 12px;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    font-size: 12px;
    line-height: 1.4;
    text-align: left;
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover {
      border-color: var(--oem-primary, #3B82F6);
      color: var(--oem-primary, #3B82F6);
      background: var(--oem-hover, #16202E);
    }
  }
}

/* ---------- 消息列表 ---------- */
.messages-container {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 12px 12px 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;

  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: transparent;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.18);
    border-radius: 3px;
  }
}

.time-divider {
  align-self: center;
  padding: 2px 8px;
  border-radius: 3px;
  background: rgba(255, 255, 255, 0.06);
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 11px;
  line-height: 1.4;
  margin: 2px 0;
}

.message {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  max-width: 100%;

  &.user {
    flex-direction: row-reverse;
  }

  .avatar {
    width: 32px;
    height: 32px;
    border-radius: 4px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    font-weight: 600;
    color: var(--oem-app-bg, #05070C);
    background: var(--oem-text-dim, #7D8DA1);
    user-select: none;
  }

  &.assistant .avatar {
    background: var(--oem-primary, #3B82F6);
  }

  .bubble-wrap {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    max-width: calc(100% - 44px);
    min-width: 0;
  }

  &.user .bubble-wrap {
    align-items: flex-end;
  }

  .bubble {
    position: relative;
    max-width: 100%;
    padding: 9px 11px;
    border-radius: 4px;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    color: var(--oem-text, #D6DFE9);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
    word-break: break-word;

    /* 气泡小尖角 */
    &::before {
      content: '';
      position: absolute;
      top: 10px;
      border: 5px solid transparent;
    }
  }

  &.assistant .bubble::before {
    left: -10px;
    border-right-color: var(--oem-border, #1B2432);
  }

  &.user .bubble {
    background: var(--oem-primary, #3B82F6);
    border-color: var(--oem-primary, #3B82F6);
    color: var(--oem-app-bg, #05070C);

    &::before {
      right: -10px;
      border-left-color: var(--oem-primary, #3B82F6);
    }
  }

  .message-text {
    font-size: 13px;
    line-height: 1.55;
    white-space: pre-wrap;
  }

  /* 知识库候选列表 */
  .choice-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;

    .choice-item {
      display: flex;
      align-items: flex-start;
      justify-content: space-between;
      gap: 8px;
      padding: 8px 10px;
      background: var(--oem-panel-bg-2, #0E1522);
      border: 1px solid var(--oem-border, #1B2432);
      border-radius: 4px;
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
      line-height: 1.4;
      text-align: left;
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      &:hover {
        border-color: var(--oem-primary, #3B82F6);
        color: var(--oem-primary, #3B82F6);
        background: var(--oem-hover, #16202E);
      }

      &.selected {
        border-color: var(--oem-primary, #3B82F6);
        background: rgba(59, 130, 246, 0.12);
        color: var(--oem-primary, #3B82F6);
      }

      .choice-title {
        flex: 1;
        min-width: 0;
        word-break: break-word;
      }

      .choice-score {
        flex-shrink: 0;
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 11px;
      }
    }

    .choice-fallback {
      padding: 8px 10px;
      background: transparent;
      border: 1px dashed var(--oem-border, #1B2432);
      border-radius: 4px;
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 12px;
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      &:hover:not(:disabled) {
        color: var(--oem-primary, #3B82F6);
        border-color: var(--oem-primary, #3B82F6);
      }

      &:disabled {
        cursor: progress;
        opacity: 0.6;
      }
    }
  }

  .voice-play-btn {
    background: transparent;
    border: none;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 14px;
    line-height: 1;
    padding: 0 2px;
    cursor: pointer;
    opacity: 0.85;
    transition: all 0.2s;

    &:hover:not(:disabled) {
      opacity: 1;
      color: var(--oem-primary, #3B82F6);
    }

    &:disabled {
      cursor: not-allowed;
      opacity: 1;
      animation: qa-pulse 1s infinite;
    }
  }

  &.thinking .thinking-dots {
    display: flex;
    gap: 4px;
    padding: 5px 1px;

    span {
      width: 6px;
      height: 6px;
      border-radius: 50%;
      background: var(--oem-primary, #3B82F6);
      opacity: 0.6;
      animation: qa-thinking 1.4s infinite;

      &:nth-child(2) {
        animation-delay: 0.2s;
      }

      &:nth-child(3) {
        animation-delay: 0.4s;
      }
    }
  }
}

/* ===== 输入区 ===== */
.chat-input-area {
  flex: 0 0 auto;
  padding: 8px 10px 10px;
  background: var(--oem-panel-bg, #0A0F18);
  border-top: 1px solid var(--oem-border, #1B2432);
}

.input-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.input-textarea {
  width: 100%;
  min-height: 54px;
  max-height: 110px;
  padding: 9px 10px;
  background: var(--oem-app-bg, #05070C);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 4px;
  color: var(--oem-text, #D6DFE9);
  font-size: 13px;
  line-height: 1.5;
  resize: none;
  font-family: inherit;
  box-sizing: border-box;

  &::placeholder {
    color: var(--oem-text-dim, #7D8DA1);
    opacity: 0.7;
  }

  &:focus {
    outline: none;
    border-color: var(--oem-primary, #3B82F6);
  }
}

.input-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;

  .auto-speak-toggle {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
    cursor: pointer;
    user-select: none;
    white-space: nowrap;

    input[type='checkbox'] {
      accent-color: var(--oem-primary, #3B82F6);
      cursor: pointer;
      margin: 0;
    }
  }

  .voice-input-btn {
    width: 32px;
    height: 32px;
    border: 1px solid transparent;
    border-radius: 4px;
    background: transparent;
    color: var(--oem-text, #D6DFE9);
    font-size: 16px;
    line-height: 1;
    cursor: pointer;
    transition: all 0.2s;

    &:hover:not(:disabled) {
      background: var(--oem-hover, #16202E);
      border-color: var(--oem-border, #1B2432);
    }

    &.recording {
      background: #e64340;
      color: #fff;
      animation: qa-pulse 1s infinite;
    }

    &:disabled {
      opacity: 0.4;
      cursor: not-allowed;
    }
  }

  .send-btn {
    margin-left: auto;
    min-width: 64px;
    height: 32px;
    padding: 0 16px;
    border: none;
    border-radius: 4px;
    background: var(--oem-primary, #3B82F6);
    color: var(--oem-app-bg, #05070C);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover:not(:disabled) {
      background: var(--oem-primary, #3B82F6);
      filter: brightness(1.08);
    }

    &:disabled {
      opacity: 0.45;
      cursor: not-allowed;
    }
  }
}

/* 语音输入状态提示 */
.voice-recording-status {
  margin-top: 6px;

  .recording-indicator {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: #e64340;

    .recording-dot {
      width: 6px;
      height: 6px;
      background: #e64340;
      border-radius: 50%;
      animation: qa-pulse 1s infinite;
    }
  }

  .recording-text {
    margin-top: 2px;
    min-height: 14px;
    font-size: 11px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

.bubble-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 2px;
    font-size: 10px;

    .source-tag {
      padding: 1px 6px;
      border: 1px solid var(--oem-border, #1B2432);
      border-radius: 3px;
      color: var(--oem-text-dim, #7D8DA1);

      &.kb {
        color: #4ade80;
        border-color: rgba(74, 222, 128, 0.35);
        background: rgba(74, 222, 128, 0.08);
      }

      &.model {
        color: var(--oem-primary, #3B82F6);
        border-color: rgba(59, 130, 246, 0.35);
        background: rgba(59, 130, 246, 0.1);
      }

      &.system {
        color: #e6a23c;
        border-color: rgba(230, 162, 60, 0.35);
        background: rgba(230, 162, 60, 0.08);
      }
    }

    .save-kb-btn {
      padding: 0;
      background: transparent;
      border: none;
      color: var(--oem-primary, #3B82F6);
      font-size: 10px;
      cursor: pointer;
      text-decoration: underline;

      &:hover {
        filter: brightness(1.15);
      }
    }

    .saved-tag {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 10px;
    }
  }

@keyframes qa-thinking {
  0%, 60%, 100% {
    transform: translateY(0);
  }
  30% {
    transform: translateY(-5px);
  }
}

@keyframes qa-pulse {
  0%, 100% {
    opacity: 1;
  }
  50% {
    opacity: 0.5;
  }
}
</style>
