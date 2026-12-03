<template>
  <div class="subtitle-panel">
    <!-- AI语音功能切换标签 -->
    <div class="function-tabs">
      <button
        v-for="tab in tabs"
        :key="tab.id"
        :class="['tab-btn', { active: activeTab === tab.id }]"
        @click="switchTab(tab.id)"
      >
        <el-icon><component :is="tab.icon" /></el-icon>
        <span>{{ tab.label }}</span>
      </button>
    </div>

    <!-- 实时字幕功能 -->
    <div
      v-if="activeTab === 'realtime'"
      class="tab-content"
    >
      <!-- 语音识别 -->
      <WhisperVoiceInput
        ref="whisperVoiceRef"
        @recognized="handleVoiceRecognized"
      />

      <div class="status-section">
        <div class="status-item">
          <span class="status-label">状态：</span>
          <span :class="['status-value', subtitleEnabled ? 'active' : 'inactive']">
            {{ subtitleEnabled ? '已开启' : '已关闭' }}
          </span>
        </div>
        <button
          :class="['toggle-btn', { active: subtitleEnabled }]"
          :disabled="realtimeLoading"
          @click="toggleSubtitle"
        >
          <el-icon><component :is="subtitleEnabled ? VideoPause : VideoPlay" /></el-icon>
          <span>{{ realtimeLoading ? '切换中...' : (subtitleEnabled ? '关闭字幕' : '开启字幕') }}</span>
        </button>
      </div>

      <div class="settings-section">
        <div class="section-title">
          识别设置
        </div>
        <div class="setting-item">
          <label>识别语言</label>
          <select
            v-model="subtitleLanguage"
            @change="applyRecognitionSettings"
          >
            <option value="zh">
              中文
            </option>
            <option value="en">
              英文
            </option>
            <option value="zh+en">
              中英混合
            </option>
          </select>
        </div>
        <div class="setting-item">
          <label>识别模型</label>
          <select
            v-model="subtitleModel"
            @change="applyRecognitionSettings"
          >
            <option
              v-for="model in AVAILABLE_MODELS"
              :key="model.id"
              :value="model.id"
            >
              {{ model.name }} ({{ model.size }}){{ model.downloaded ? '' : '（未下载）' }}
            </option>
          </select>
        </div>
      </div>

      <div class="settings-section">
        <div class="section-title">
          字幕翻译
        </div>
        <div class="setting-item">
          <label>开启翻译</label>
          <el-switch
            :model-value="subtitleStore.translationEnabled"
            @update:model-value="handleTranslationToggle"
          />
        </div>
        <div
          v-if="subtitleStore.translationEnabled"
          class="setting-item"
        >
          <label>目标语言</label>
          <select
            :value="subtitleStore.targetLanguage"
            @change="handleTargetLanguageChange"
          >
            <option
              v-for="lang in translateLanguages"
              :key="lang.value"
              :value="lang.value"
            >
              {{ lang.label }}
            </option>
          </select>
        </div>
        <div
          v-if="subtitleStore.translationEnabled"
          class="setting-item"
        >
          <label>显示原文</label>
          <el-switch
            :model-value="subtitleStore.showOriginalText"
            @update:model-value="handleShowOriginalToggle"
          />
        </div>
        <div
          v-if="subtitleStore.translationEnabled && !subtitleStore.showOriginalText"
          class="translation-hint"
        >
          中文语音将仅展示译文
        </div>
      </div>

      <div class="current-subtitle">
        <div class="section-title">
          当前字幕
        </div>
        <div
          v-if="!subtitleStore.onlyTranslation"
          class="subtitle-display"
        >
          <span v-if="currentSubtitleText">{{ currentSubtitleText }}</span>
        </div>
        <div
          v-if="subtitleStore.translationEnabled && currentTranslatedText"
          class="subtitle-display translated"
        >
          <span>{{ currentTranslatedText }}</span>
        </div>
      </div>

      <div class="subtitle-stats">
        <div class="stat-item">
          <div class="stat-label">
            已生成字幕
          </div>
          <div class="stat-value">
            {{ subtitleCount }} 条
          </div>
        </div>
        <div class="stat-item">
          <div class="stat-label">
            录制时长
          </div>
          <div class="stat-value">
            {{ formatDuration(totalDuration) }}
          </div>
        </div>
      </div>
    </div>

    <!-- 视频生成字幕功能 -->
    <div
      v-if="activeTab === 'video'"
      class="tab-content"
    >
      <div class="section-title">
        选择视频源
      </div>
      <div class="video-source-list">
        <div
          v-if="videoSources.length === 0"
          class="empty-state"
        >
          暂无录制视频，请先录制视频
        </div>
        <div
          v-for="video in videoSources"
          :key="video.id || video.path"
          :class="['video-source-item', { selected: selectedVideo?.path === video.path }]"
          @click="selectedVideo = video"
        >
          <div class="source-name">
            {{ video.name || video.filename || '未命名' }}
          </div>
          <div class="source-type">
            {{ video.duration ? formatDuration(video.duration) : '未知时长' }}
          </div>
        </div>
      </div>

      <div class="video-import-row">
        <button
          class="action-btn"
          @click="pickVideoFile"
        >
          <el-icon><FolderOpened /></el-icon>
          <span>导入本地视频</span>
        </button>
        <span
          v-if="selectedVideo"
          class="selected-video-name"
        >当前：{{ selectedVideo.name }}</span>
      </div>

      <div class="settings-section">
        <div class="section-title">
          生成设置
        </div>
        <div class="setting-item">
          <label>识别语言</label>
          <select v-model="videoSubtitleLanguage">
            <option value="zh">
              中文
            </option>
            <option value="en">
              英文
            </option>
            <option value="zh+en">
              中英混合
            </option>
          </select>
        </div>
        <div class="setting-item">
          <label>识别模型</label>
          <select v-model="videoSubtitleModel">
            <option
              v-for="model in AVAILABLE_MODELS"
              :key="model.id"
              :value="model.id"
            >
              {{ model.name }} ({{ model.size }}){{ model.downloaded ? '' : '（未下载）' }}
            </option>
          </select>
        </div>
      </div>

      <div class="action-section">
        <button
          class="action-btn primary"
          :disabled="!selectedVideo || isGenerating"
          @click="startGenerateSubtitle"
        >
          <el-icon><VideoPlay v-if="!isGenerating" /><Loading v-else /></el-icon>
          <span>{{ isGenerating ? '生成中...' : '开始生成字幕' }}</span>
        </button>
        <button
          v-if="isGenerating"
          class="action-btn danger"
          @click="stopGenerateSubtitle"
        >
          <el-icon><VideoStop /></el-icon>
          <span>停止</span>
        </button>
      </div>

      <div
        v-if="isGenerating || videoProgress.percent > 0"
        class="progress-section"
      >
        <div class="progress-head">
          <span>{{ videoProgress.message || '处理中...' }}</span>
          <span>{{ Math.round((videoProgress.percent || 0) * 100) }}%</span>
        </div>
        <div class="progress-track">
          <div
            class="progress-fill"
            :style="{ width: Math.round((videoProgress.percent || 0) * 100) + '%' }"
          />
        </div>
        <div
          v-if="videoProgress.segmentTotal > 0"
          class="progress-meta"
        >
          语音段 {{ videoProgress.segmentIndex }}/{{ videoProgress.segmentTotal }} · 已处理 {{ formatSrtTime(videoProgress.processedMs) }} / {{ formatSrtTime(videoProgress.totalMs) }}
        </div>
      </div>

      <div
        v-if="generatedSubtitles.length > 0"
        class="result-section"
      >
        <div class="section-title">
          生成结果（{{ generatedSubtitles.length }} 条）
        </div>
        <div class="subtitle-preview">
          <div
            v-for="(subtitle, index) in generatedSubtitles.slice(0, 20)"
            :key="index"
            class="subtitle-item"
          >
            <div class="subtitle-time">
              {{ subtitle.startTime }}
            </div>
            <div class="subtitle-text">
              {{ subtitle.text }}
            </div>
          </div>
        </div>
        <div class="result-actions">
          <button
            class="action-btn"
            @click="viewFullSubtitles"
          >
            查看全部
          </button>
          <button
            class="action-btn"
            @click="exportVideoSrt"
          >
            导出 SRT
          </button>
          <button
            class="action-btn"
            @click="importSubtitles"
          >
            导入到字幕库
          </button>
        </div>
      </div>
    </div>

    <!-- 字幕管理功能 -->
    <div
      v-if="activeTab === 'manage'"
      class="tab-content"
    >
      <div class="filter-section">
        <div class="filter-row">
          <label>搜索字幕</label>
          <input
            v-model="searchText"
            placeholder="输入关键词搜索..."
            @input="debouncedFilterSubtitles"
          >
        </div>
        <div class="filter-row">
          <label>日期范围</label>
          <input
            v-model="startDate"
            type="date"
            @change="debouncedFilterSubtitles"
          >
          <span>至</span>
          <input
            v-model="endDate"
            type="date"
            @change="debouncedFilterSubtitles"
          >
        </div>
      </div>

      <div class="subtitle-list">
        <div
          v-for="subtitle in filteredSubtitles.slice(0, 100)"
          :key="subtitle.id"
          class="subtitle-list-item"
          @click="editSubtitle(subtitle)"
        >
          <div class="list-time">
            {{ subtitle.startTime || '无时间' }}
          </div>
          <div class="list-text">
            {{ subtitle.text }}
          </div>
          <div class="list-actions">
            <button
              class="icon-btn"
              title="编辑"
              @click.stop="editSubtitle(subtitle)"
            >
              <el-icon><Edit /></el-icon>
            </button>
            <button
              class="icon-btn"
              title="删除"
              @click.stop="deleteSubtitle(subtitle)"
            >
              <el-icon><Delete /></el-icon>
            </button>
          </div>
        </div>
        <div
          v-if="filteredSubtitles.length === 0"
          class="empty-state"
        >
          {{ subtitleStoreLoading ? '加载中...' : '暂无字幕数据' }}
        </div>
        <div
          v-if="filteredSubtitles.length > 100"
          class="load-more-hint"
        >
          仅显示前 100 条，共 {{ filteredSubtitles.length }} 条
        </div>
      </div>

      <div class="batch-actions">
        <button
          class="action-btn"
          @click="exportSubtitles"
        >
          <el-icon><Download /></el-icon>
          <span>导出字幕</span>
        </button>
        <button
          class="action-btn danger"
          @click="clearAllSubtitles"
        >
          <el-icon><Delete /></el-icon>
          <span>清空全部</span>
        </button>
      </div>
    </div>

    <!-- 语音助手功能 -->
    <div
      v-if="activeTab === 'voice'"
      class="tab-content"
    >
      <!-- 监听状态 -->
      <div class="assistant-status-section">
        <div class="assistant-status-item">
          <span class="status-label">当前状态：</span>
          <span :class="['status-value', isListening ? 'active' : 'inactive']">
            {{ assistantStatus }}
          </span>
          <span
            v-if="isListening"
            class="recognize-count"
          >识别 {{ recognizeCount }} 次</span>
        </div>

        <!-- 音频活动指示器 -->
        <div
          v-if="isListening"
          class="audio-activity-bar"
        >
          <span class="activity-label">麦克风：</span>
          <div class="activity-track">
            <div
              class="activity-fill"
              :style="{ width: (audioActivity * 100) + '%' }"
              :class="{ active: audioActivity > 0.05 }"
            />
          </div>
          <span :class="['activity-status', audioDataCount > 0 ? 'ok' : 'none']">
            {{ audioDataCount > 0 ? `收音 ${audioDataCount}` : '无输入' }}
          </span>
        </div>

        <!-- 麦克风状态指示 -->
        <div
          v-if="isListening"
          :class="['mic-status-bar', micStatusClass]"
        >
          <span class="mic-icon">{{ micStatusIcon }}</span>
          <span class="mic-status-text">{{ micStatusText }}</span>
        </div>

        <div class="assistant-recognized">
          <span class="recognized-label">最近识别：</span>
          <span class="recognized-text">
            {{ lastRecognizedText }}
          </span>
        </div>

        <!-- 唤醒词检测反馈 -->
        <div
          v-if="isListening"
          :class="['wake-word-feedback', { detected: wakeWordDetected }]"
        >
          <span class="feedback-icon">{{ wakeWordDetected ? '✨' : '🎤' }}</span>
          <span class="feedback-text">
            {{ wakeWordDetected ? '已检测到唤醒词！' : '等待唤醒词...' }}
          </span>
        </div>

        <!-- 诊断提示 -->
        <div
          v-if="isListening && audioDataCount > 100 && recognizeCount === 0"
          class="diagnostic-hint"
        >
          ⚠ 麦克风有输入但 Whisper 未识别出文字，可能原因：模型精度不足/采样率不匹配/说的太短
        </div>
        <div
          v-if="isListening && recognizeCount > 0 && !lastRecognizedText"
          class="diagnostic-hint"
        >
          ℹ Whisper 已识别但结果为空
        </div>
      </div>

      <!-- 唤醒词设置 -->
      <div class="settings-section">
        <div class="section-title">
          唤醒词设置
        </div>
        <div class="input-group">
          <label>当前唤醒词：</label>
          <div class="wake-word-display">
            {{ wakeWord }}
          </div>
        </div>
        <div class="input-group">
          <label>修改唤醒词：</label>
          <input
            v-model="newWakeWord"
            placeholder="输入新的唤醒词"
            @keyup.enter="updateWakeWord"
          >
          <button
            class="btn-small"
            @click="updateWakeWord"
          >
            确定
          </button>
        </div>
      </div>

      <!-- 语音命令列表 -->
      <div class="section-title">
        支持的命令
      </div>
      <div class="command-list">
        <div
          v-for="command in voiceCommands"
          :key="command.id"
          :class="['command-item', { executing: lastCommand === command.id }]"
          @click="runCommandById(command.id)"
        >
          <div class="command-icon">
            <el-icon><component :is="command.icon" /></el-icon>
          </div>
          <div class="command-info">
            <div class="command-phrase">
              「{{ command.phrase }}」
            </div>
            <div class="command-desc">
              {{ command.description }}
            </div>
          </div>
          <div class="command-status">
            <span
              v-if="lastCommand === command.id"
              class="status-badge success"
            >已执行</span>
            <span
              v-else
              class="status-badge hint"
            >点击执行</span>
          </div>
        </div>
      </div>

      <!-- 最近执行的命令 -->
      <div
        class="section-title"
        style="margin-top: 16px;"
      >
        最近命令
      </div>
      <div
        v-if="recentCommands.length === 0"
        class="empty-state"
      >
        暂无执行记录
      </div>
      <div
        v-else
        class="recent-list"
      >
        <div
          v-for="(cmd, index) in recentCommands"
          :key="index"
          class="recent-item"
        >
          <div class="recent-time">
            {{ cmd.time }}
          </div>
          <div class="recent-cmd">
            {{ cmd.command }}
          </div>
          <div :class="['recent-result', cmd.success ? 'success' : 'error']">
            {{ cmd.success ? '成功' : '失败' }}
          </div>
        </div>
      </div>

      <!-- 快捷操作 -->
      <div class="action-section">
        <button
          :class="['action-btn', { active: isListening }]"
          :disabled="isInitializing"
          @click="toggleListening"
        >
          <el-icon><VideoPlay v-if="!isListening" /><VideoStop v-else /></el-icon>
          <span>{{ isInitializing ? '初始化中...' : (isListening ? '停止监听' : '开始监听') }}</span>
        </button>
        <button
          class="action-btn"
          @click="clearHistory"
        >
          <el-icon><Delete /></el-icon>
          <span>清空记录</span>
        </button>
      </div>
    </div>

    <!-- 字幕编辑对话框 -->
    <div
      v-if="showEditDialog"
      class="dialog-overlay"
      @click.self="showEditDialog = false"
    >
      <div class="dialog">
        <div class="dialog-header">
          <div class="dialog-title">
            编辑字幕
          </div>
          <button
            class="dialog-close"
            @click="showEditDialog = false"
          >
            <el-icon><Close /></el-icon>
          </button>
        </div>
        <div class="dialog-body">
          <div class="form-group">
            <label>开始时间</label>
            <input
              v-model="editingSubtitle.startTime"
              type="text"
              placeholder="00:00:00"
            >
          </div>
          <div class="form-group">
            <label>结束时间</label>
            <input
              v-model="editingSubtitle.endTime"
              type="text"
              placeholder="00:00:00"
            >
          </div>
          <div class="form-group">
            <label>字幕内容</label>
            <textarea
              v-model="editingSubtitle.text"
              rows="3"
            />
          </div>
        </div>
        <div class="dialog-footer">
          <button
            class="dialog-btn"
            @click="showEditDialog = false"
          >
            取消
          </button>
          <button
            class="dialog-btn primary"
            @click="saveSubtitle"
          >
            保存
          </button>
        </div>
      </div>
    </div>

    <!-- 导出对话框 -->
    <div
      v-if="showExportDialog"
      class="dialog-overlay"
      @click.self="showExportDialog = false"
    >
      <div class="dialog">
        <div class="dialog-header">
          <div class="dialog-title">
            导出字幕
          </div>
          <button
            class="dialog-close"
            @click="showExportDialog = false"
          >
            <el-icon><Close /></el-icon>
          </button>
        </div>
        <div class="dialog-body">
          <div class="form-group">
            <label>导出格式</label>
            <select
              v-model="exportFormat"
              class="export-select"
            >
              <option value="srt">
                SRT 字幕文件
              </option>
              <option value="txt">
                TXT 纯文本
              </option>
              <option value="json">
                JSON 数据
              </option>
            </select>
          </div>
          <div class="form-group">
            <label>预览</label>
            <textarea
              v-model="exportPreview"
              rows="8"
              readonly
              class="export-preview"
            />
          </div>
        </div>
        <div class="dialog-footer">
          <button
            class="dialog-btn"
            @click="showExportDialog = false"
          >
            取消
          </button>
          <button
            class="dialog-btn primary"
            @click="doExport"
          >
            下载文件
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { ElMessage, ElMessageBox } from 'element-plus';
import { invoke } from '@tauri-apps/api/core';
import { save, open } from '@tauri-apps/plugin-dialog';
import { writeFile } from '@tauri-apps/plugin-fs';
import {
  VideoPlay, VideoPause, VideoStop, Loading, Edit, Delete, Download, Close,
  Microphone, VideoCamera, Document, Grid, Monitor, FolderOpened
} from '@/components/icons';
import WhisperVoiceInput from '@/components/WhisperVoiceInput.vue';
import { useVoiceAssistant } from '@/composables/useVoiceAssistant';
import { useRealtimeSubtitle, TRANSLATE_LANGUAGES } from '@/composables/useRealtimeSubtitle';
import { useSubtitleStore } from '@/stores/subtitleStore';
import { videoToSubtitleService, formatSrtTime, buildSrt } from '@/services/videoToSubtitleService';
import { AVAILABLE_MODELS, resolveModelType } from '@/utils/whisperModelManager';

// ===== 标签页 =====
const tabs = [
  { id: 'voice', label: '语音助手', icon: Microphone },
  { id: 'realtime', label: '实时字幕', icon: Microphone },
  { id: 'video', label: '视频转字幕', icon: VideoCamera },
  { id: 'manage', label: '字幕管理', icon: Document }
];
const activeTab = ref('voice');

// ===== 语音助手 =====
const {
  isListening,
  isInitializing,
  wakeWord,
  recentCommands,
  lastCommand,
  lastRecognizedText,
  recognizeCount,
  audioActivity,
  audioDataCount,
  assistantStatus,
  wakeWordDetected,
  awaitingCommand,
  micStatus,
  commandList: voiceCommandDefs,
  startListening,
  stopListening,
  setWakeWord,
  clearHistory,
  runCommandById
} = useVoiceAssistant();

const newWakeWord = ref('');

// 语音命令列表（带图标）
const voiceCommands = [
  { id: 'start-stream', phrase: '开始直播', description: '启动直播推流', icon: VideoPlay },
  { id: 'stop-stream', phrase: '停止直播', description: '停止直播推流', icon: VideoPause },
  { id: 'start-recording', phrase: '开始录制', description: '启动本地录制', icon: VideoCamera },
  { id: 'pause-recording', phrase: '暂停录制', description: '暂停录制', icon: VideoPause },
  { id: 'stop-recording', phrase: '停止录制', description: '停止本地录制', icon: VideoPause },
  { id: 'next-layout', phrase: '切换下一个场景', description: '切换到下一个布局', icon: Grid },
  { id: 'show-desktop', phrase: '展示桌面', description: '共享屏幕/桌面', icon: Monitor },
  { id: 'return-teaching', phrase: '返回示教', description: '返回示教模式', icon: Document },
  { id: 'quick-record', phrase: '一键录制', description: '快速开始录制', icon: VideoCamera }
];

// ===== 实时字幕 =====
const subtitleStore = useSubtitleStore();
const {
  isRecognizing: realtimeRecognizing,
  startRealtimeSubtitle,
  stopRealtimeSubtitle,
  toggleRealtimeSubtitle,
  updateRecognitionSettings,
  translateCurrentSubtitle
} = useRealtimeSubtitle();

// 可选的翻译目标语言（不少于 12 种）
const translateLanguages = TRANSLATE_LANGUAGES;

const subtitleEnabled = computed(() => realtimeRecognizing.value || subtitleStore.isRealtimeSubtitleEnabled);
const realtimeLoading = ref(false);
const subtitleLanguage = ref('zh');
const subtitleModel = ref(resolveModelType('small'));
const currentSubtitleText = computed(() => subtitleStore.realtimeSubtitleText || subtitleStore.currentSubtitle || '');
const currentTranslatedText = computed(() => subtitleStore.realtimeTranslatedText || '');
const subtitleCount = computed(() => subtitleStore.subtitles.length);
const totalDuration = ref(0);

// ===== 麦克风状态相关 =====
const micStatusClass = computed(() => {
  const statusMap = {
    '正常': 'mic-normal',
    '音量过低': 'mic-low',
    '无信号': 'mic-none',
    '未知': 'mic-unknown'
  };
  return statusMap[micStatus.value] || 'mic-unknown';
});

const micStatusIcon = computed(() => {
  const iconMap = {
    '正常': '🎤',
    '音量过低': '🔇',
    '无信号': '⚠️',
    '未知': '❓'
  };
  return iconMap[micStatus.value] || '❓';
});

const micStatusText = computed(() => {
  const textMap = {
    '正常': '麦克风正常',
    '音量过低': '音量过低，请靠近麦克风',
    '无信号': '无信号，请检查麦克风',
    '未知': '检测中...'
  };
  return textMap[micStatus.value] || '检测中...';
});

// ===== 视频转字幕 =====
const selectedVideo = ref(null);
const videoSources = ref([]);
const videoSubtitleLanguage = ref('zh');
const videoSubtitleModel = ref(resolveModelType('small'));
const isGenerating = ref(false);
const generatedSubtitles = ref([]);
const videoProgress = ref({
  percent: 0,
  stage: '',
  message: '',
  segmentIndex: 0,
  segmentTotal: 0,
  processedMs: 0,
  totalMs: 0
});
let videoSubtitleListener = null;
let videoSubtitleTextListener = null;

// ===== 字幕管理 =====
const searchText = ref('');
const startDate = ref('');
const endDate = ref('');
const filteredSubtitles = ref([]);
const subtitleStoreLoading = ref(false);
const showEditDialog = ref(false);
const editingSubtitle = ref({ id: '', startTime: '', endTime: '', text: '' });

// ===== 导出对话框 =====
const showExportDialog = ref(false);
const exportFormat = ref('srt');
const exportPreview = ref('');

// ===== 切换标签页 =====
function switchTab(tabId) {
  activeTab.value = tabId;
  if (tabId === 'manage') {
    loadAllSubtitles();
  } else if (tabId === 'video') {
    loadVideoSources();
  }
}

// ===== 实时字幕：切换开关 =====
async function toggleSubtitle() {
  realtimeLoading.value = true;
  try {
    await toggleRealtimeSubtitle();
  } catch (error) {
    console.error('[SubtitlePanel] 切换实时字幕失败:', error);
  } finally {
    realtimeLoading.value = false;
  }
}

// ===== 实时字幕：应用设置 =====
async function applyRecognitionSettings() {
  try {
    await updateRecognitionSettings({
      language: subtitleLanguage.value,
      modelType: subtitleModel.value,
      sampleRate: 16000
    });
  } catch (error) {
    console.warn('[SubtitlePanel] 更新识别设置失败:', error);
  }
}

// ===== 字幕翻译设置 =====
async function handleTranslationToggle(enabled) {
  subtitleStore.setTranslationEnabled(enabled);
  if (enabled) {
    // 开启后立刻翻译当前这句，避免等下一句才有译文
    await translateCurrentSubtitle();
    ElMessage.success('字幕翻译已开启');
  } else {
    ElMessage.info('字幕翻译已关闭');
  }
}

async function handleTargetLanguageChange(event) {
  const lang = event.target.value;
  subtitleStore.setTargetLanguage(lang);
  await translateCurrentSubtitle();
}

function handleShowOriginalToggle(show) {
  subtitleStore.setShowOriginalText(show);
}

// ===== 视频转字幕：加载视频源 =====
async function loadVideoSources() {
  try {
    const videos = await invoke('list_recorded_videos');
    if (Array.isArray(videos)) {
      videoSources.value = videos.map(v => ({
        id: v.id || v.path,
        name: v.name || v.filename || (v.path ? v.path.split(/[\\/]/).pop() : '未命名'),
        path: v.filePath || v.path || v.url,
        duration: v.duration || 0,
        type: v.type || '录制视频'
      })).filter(v => v.path);
    }
    console.log('[SubtitlePanel] 加载视频源:', videoSources.value.length, '个');
  } catch (error) {
    console.warn('[SubtitlePanel] 加载视频源失败:', error);
    videoSources.value = [];
  }
}

// ===== 视频转字幕：选择本地视频文件 =====
async function pickVideoFile() {
  try {
    const selected = await open({
      multiple: false,
      filters: [
        {
          name: '视频/音频文件',
          extensions: ['mp4', 'mkv', 'avi', 'mov', 'flv', 'wmv', 'webm', 'ts', 'm4v', 'mp3', 'wav', 'm4a', 'aac', 'flac']
        }
      ]
    });
    if (!selected) { return; }

    const path = typeof selected === 'string' ? selected : (selected.path || '');
    if (!path) { return; }

    const name = path.split(/[\\/]/).pop();
    const item = { id: path, name, path, duration: 0, type: '本地视频' };
    videoSources.value = [item, ...videoSources.value.filter(v => v.path !== path)];
    selectedVideo.value = item;
    ElMessage.success('已选择视频: ' + name);
  } catch (error) {
    console.error('[SubtitlePanel] 选择视频文件失败:', error);
    ElMessage.error('选择视频文件失败: ' + (error?.message || String(error)));
  }
}

// ===== 视频转字幕：开始离线转写 =====
async function startGenerateSubtitle() {
  if (!selectedVideo.value) {
    ElMessage.warning('请选择视频源');
    return;
  }
  if (isGenerating.value) { return; }

  isGenerating.value = true;
  generatedSubtitles.value = [];
  videoProgress.value = {
    percent: 0,
    stage: 'extracting',
    message: '正在抽取视频音轨...',
    segmentIndex: 0,
    segmentTotal: 0,
    processedMs: 0,
    totalMs: 0
  };

  try {
    await videoToSubtitleService.startOfflineJob(selectedVideo.value.path, {
      language: videoSubtitleLanguage.value === 'zh+en' ? 'zh' : videoSubtitleLanguage.value,
      modelType: videoSubtitleModel.value,
      onProgress: (progress) => {
        videoProgress.value = { ...progress };
      },
      onSegment: (segment) => {
        generatedSubtitles.value.push({
          id: `${Date.now()}-${generatedSubtitles.value.length}`,
          startTime: formatSrtTime(segment.startMs),
          endTime: formatSrtTime(segment.endMs),
          text: segment.text,
          videoId: selectedVideo.value.id
        });
      },
      onDone: (payload) => {
        isGenerating.value = false;
        if (payload?.canceled) {
          ElMessage.info('视频转字幕已取消');
          return;
        }
        videoProgress.value = {
          ...videoProgress.value,
          percent: 1,
          stage: 'done',
          message: '转写完成'
        };
        ElMessage.success(`转写完成，共 ${generatedSubtitles.value.length} 条字幕`);
      },
      onError: (payload) => {
        isGenerating.value = false;
        videoProgress.value = {
          ...videoProgress.value,
          stage: 'error',
          message: payload?.message || '转写失败'
        };
        ElMessage.error('转写失败: ' + (payload?.message || '未知错误'));
      }
    });

    ElMessage.success('已开始离线转写');
  } catch (error) {
    console.error('[SubtitlePanel] 启动视频转字幕失败:', error);
    isGenerating.value = false;
    ElMessage.error('启动视频转字幕失败: ' + (error?.message || String(error)));
  }
}

// ===== 视频转字幕：停止生成 =====
async function stopGenerateSubtitle() {
  try {
    await videoToSubtitleService.cancelOfflineJob();
  } catch (error) {
    console.error('[SubtitlePanel] 停止视频转字幕失败:', error);
  } finally {
    isGenerating.value = false;
    if (generatedSubtitles.value.length > 0) {
      ElMessage.success(`已生成 ${generatedSubtitles.value.length} 条字幕`);
    }
  }
}

// ===== 视频转字幕：导出 SRT =====
async function exportVideoSrt() {
  if (generatedSubtitles.value.length === 0) {
    ElMessage.warning('没有可导出的字幕');
    return;
  }

  try {
    const baseName = (selectedVideo.value?.name || 'video').replace(/[\\/]/g, '_');
    const target = await save({
      defaultPath: `${baseName}.srt`,
      filters: [{ name: 'SRT 字幕', extensions: ['srt'] }]
    });
    if (!target) { return; }

    const srt = buildSrt(
      generatedSubtitles.value.map((item) => ({
        startMs: timecodeToMs(item.startTime),
        endMs: timecodeToMs(item.endTime),
        text: item.text
      }))
    );
    await writeFile(target, srt);
    ElMessage.success('SRT 已导出: ' + target);
  } catch (error) {
    console.error('[SubtitlePanel] 导出 SRT 失败:', error);
    ElMessage.error('导出 SRT 失败: ' + (error?.message || String(error)));
  }
}

// ===== 时间戳转毫秒 =====
function timecodeToMs(timecode) {
  if (!timecode) { return 0; }
  const normalized = String(timecode).replace(',', '.');
  const parts = normalized.split(':');
  if (parts.length !== 3) { return 0; }
  const hours = Number(parts[0]) || 0;
  const minutes = Number(parts[1]) || 0;
  const seconds = Number(parts[2]) || 0;
  return ((hours * 3600 + minutes * 60 + seconds) * 1000);
}
function cleanupVideoListeners() {
  if (videoSubtitleListener) {
    videoSubtitleListener();
    videoSubtitleListener = null;
  }
  if (videoSubtitleTextListener) {
    videoSubtitleTextListener();
    videoSubtitleTextListener = null;
  }
}

// ===== 视频转字幕：查看全部 =====
function viewFullSubtitles() {
  activeTab.value = 'manage';
  loadAllSubtitles();
}

// ===== 视频转字幕：导入到字幕库 =====
async function importSubtitles() {
  if (generatedSubtitles.value.length === 0) {
    ElMessage.warning('没有可导入的字幕');
    return;
  }
  try {
    for (const sub of generatedSubtitles.value) {
      await subtitleStore.saveSubtitles(sub);
    }
    ElMessage.success(`已导入 ${generatedSubtitles.value.length} 条字幕到字幕库`);
  } catch (error) {
    console.error('[SubtitlePanel] 导入字幕失败:', error);
    ElMessage.error('导入字幕失败: ' + error.message);
  }
}

// ===== 字幕管理：加载全部 =====
async function loadAllSubtitles() {
  subtitleStoreLoading.value = true;
  try {
    const all = await subtitleStore.fetchAllSubtitles();
    filteredSubtitles.value = [...all];
  } catch (error) {
    console.error('[SubtitlePanel] 加载字幕失败:', error);
  } finally {
    subtitleStoreLoading.value = false;
  }
}

// ===== 字幕管理：搜索过滤（防抖）=====
let filterTimer = null;
function debouncedFilterSubtitles() {
  if (filterTimer) {clearTimeout(filterTimer);}
  filterTimer = setTimeout(() => {
    filterSubtitles();
  }, 300);
}

async function filterSubtitles() {
  try {
    const results = await subtitleStore.searchSubtitles(
      searchText.value,
      startDate.value,
      endDate.value
    );
    filteredSubtitles.value = [...results];
  } catch (error) {
    console.error('[SubtitlePanel] 搜索字幕失败:', error);
  }
}

// ===== 字幕管理：编辑 =====
function editSubtitle(subtitle) {
  editingSubtitle.value = { ...subtitle };
  showEditDialog.value = true;
}

async function saveSubtitle() {
  try {
    await subtitleStore.updateSubtitle(editingSubtitle.value.id, {
      startTime: editingSubtitle.value.startTime,
      endTime: editingSubtitle.value.endTime,
      text: editingSubtitle.value.text
    });
    showEditDialog.value = false;
    ElMessage.success('字幕已保存');
    await loadAllSubtitles();
  } catch (error) {
    console.error('[SubtitlePanel] 保存字幕失败:', error);
    ElMessage.error('保存字幕失败: ' + error.message);
  }
}

// ===== 字幕管理：删除 =====
async function deleteSubtitle(subtitle) {
  try {
    await ElMessageBox.confirm('确认删除该条字幕？', '提示', {
      type: 'warning',
      confirmButtonText: '删除',
      cancelButtonText: '取消'
    });
    await subtitleStore.deleteSubtitle(subtitle.id);
    ElMessage.success('字幕已删除');
    await loadAllSubtitles();
  } catch (error) {
    if (error !== 'cancel' && error?.message !== 'cancel') {
      console.error('[SubtitlePanel] 删除字幕失败:', error);
    }
  }
}

// ===== 字幕管理：导出 =====
async function exportSubtitles() {
  if (filteredSubtitles.value.length === 0) {
    ElMessage.warning('没有可导出的字幕');
    return;
  }
  try {
    exportPreview.value = await subtitleStore.exportAllSubtitles(exportFormat.value);
    showExportDialog.value = true;
  } catch (error) {
    ElMessage.error('生成导出预览失败: ' + error.message);
  }
}

// 监听导出格式变化，更新预览
watch(exportFormat, async () => {
  if (showExportDialog.value) {
    try {
      exportPreview.value = await subtitleStore.exportAllSubtitles(exportFormat.value);
    } catch (e) {
      exportPreview.value = '';
    }
  }
});

async function doExport() {
  try {
    const ext = exportFormat.value === 'srt' ? 'srt' : (exportFormat.value === 'json' ? 'json' : 'txt');
    const filePath = await save({
      defaultPath: `subtitles_${Date.now()}.${ext}`,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }]
    });
    if (!filePath) {return;}
    await writeFile(filePath, new TextEncoder().encode(exportPreview.value));
    showExportDialog.value = false;
    ElMessage.success('字幕已导出到: ' + filePath);
  } catch (error) {
    ElMessage.error('导出失败: ' + error.message);
  }
}

// ===== 字幕管理：清空全部 =====
async function clearAllSubtitles() {
  try {
    await ElMessageBox.confirm('确认清空全部字幕？此操作不可恢复！', '危险操作', {
      type: 'error',
      confirmButtonText: '确认清空',
      cancelButtonText: '取消'
    });
    await subtitleStore.clearAllSubtitles();
    filteredSubtitles.value = [];
    ElMessage.success('所有字幕已清空');
  } catch (error) {
    if (error !== 'cancel' && error?.message !== 'cancel') {
      console.error('[SubtitlePanel] 清空字幕失败:', error);
    }
  }
}

// ===== 语音助手：切换监听 =====
async function toggleListening() {
  if (isListening.value) {
    await stopListening();
    ElMessage.info('语音监听已停止');
  } else {
    const ok = await startListening();
    if (ok) {
      ElMessage.success('语音监听已启动，说「' + wakeWord.value + '」唤醒');
    } else {
      ElMessage.error('语音监听启动失败，请检查麦克风和模型');
    }
  }
}

// ===== 语音助手：更新唤醒词 =====
function updateWakeWord() {
  if (!newWakeWord.value.trim()) {
    ElMessage.warning('请输入新的唤醒词');
    return;
  }
  setWakeWord(newWakeWord.value.trim());
  newWakeWord.value = '';
  ElMessage.success(`唤醒词已更新为「${wakeWord.value}」`);
}

// ===== Whisper 语音识别回调（实时字幕标签页内）=====
const whisperVoiceRef = ref(null);

async function handleVoiceRecognized(data) {
  console.log('[SubtitlePanel] 语音识别结果:', data);
  const text = (data?.text || '').trim();
  if (!text) { return; }

  // 写入统一的字幕状态，画布字幕与录制帧叠加共用这份数据
  subtitleStore.setRealtimeSubtitle(text);
  if (subtitleStore.translationEnabled) {
    await translateCurrentSubtitle();
  }
  totalDuration.value += (data.duration || 0) / 1000;
}

// ===== 格式化时长 =====
function formatDuration(seconds) {
  const s = Math.floor(seconds || 0);
  const hours = Math.floor(s / 3600);
  const minutes = Math.floor((s % 3600) / 60);
  const secs = s % 60;
  return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

// ===== 生命周期 =====
onMounted(() => {
  console.log('[SubtitlePanel] 挂载');
  // 初始加载字幕数据
  subtitleStore.fetchAllSubtitles().then(all => {
    filteredSubtitles.value = [...all];
  }).catch(() => {});
});

onUnmounted(() => {
  console.log('[SubtitlePanel] 卸载');
  cleanupVideoListeners();
  if (filterTimer) {clearTimeout(filterTimer);}
  // 停止语音助手监听
  if (isListening.value) {
    stopListening();
  }
});
</script>

<style lang="scss" scoped>
.subtitle-panel {
  display: flex;
  flex-direction: column;
  padding: 4px;
  overflow: hidden;
  flex: 1;
  min-height: 0;
  height: 100%;
}

/* 功能标签 */
.function-tabs {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
  padding: 12px;
  background: var(--oem-app-bg, #05070C);
  border-radius: 8px;
  flex-shrink: 0;

  .tab-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 10px;
    background: var(--oem-panel-bg-2, #0E1522);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    color: var(--oem-text-dim, #7D8DA1);
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover {
      background: var(--oem-hover, #16202E);
      color: var(--oem-text, #D6DFE9);
    }

    &.active {
      background: var(--oem-primary, #3B82F6);
      color: var(--oem-app-bg, #05070C);
      border-color: var(--oem-primary, #3B82F6);

      .el-icon {
        color: var(--oem-app-bg, #05070C);
      }
    }

    .el-icon {
      font-size: 20px;
    }

    span {
      font-size: 11px;
    }
  }
}

.tab-content {
  flex: 1;
  background: var(--oem-app-bg, #05070C);
  border-radius: 8px;
  padding: 12px;
  overflow: auto; // 允许滚动
  min-height: 0;

  // 滚动条样式
  &::-webkit-scrollbar {
    width: 6px;
  }

  &::-webkit-scrollbar-track {
    background: transparent;
  }

  &::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.15);
    border-radius: 3px;
  }
}

.section-title {
  color: var(--oem-text, #D6DFE9);
  font-size: 13px;
  font-weight: 500;
  margin-bottom: 10px;
}

/* 实时字幕 */
.status-section {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-radius: 6px;
  margin-bottom: 12px;

  .status-item {
    display: flex;
    align-items: center;
    gap: 8px;

    .status-label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 12px;
    }

    .status-value {
      font-size: 12px;
      font-weight: 500;

      &.active {
        color: var(--oem-primary, #3B82F6);
      }

      &.inactive {
        color: var(--oem-text-dim, #7D8DA1);
      }
    }
  }

  .toggle-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    background: var(--oem-hover, #16202E);
    border: none;
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;
    font-size: 12px;

    &:hover:not(:disabled) {
      background: var(--oem-text-dim, #7D8DA1);
    }

    &.active {
      background: var(--oem-primary, #3B82F6);
      color: var(--oem-app-bg, #05070C);
    }

    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }

    .el-icon {
      font-size: 16px;
    }
  }
}

.settings-section {
  margin-bottom: 12px;

  .input-group {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;

    label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 12px;
      white-space: nowrap;
    }

    input {
      flex: 1;
      padding: 8px 12px;
      background: var(--oem-panel-bg-2, #0E1522);
      border: 1px solid var(--oem-hover, #16202E);
      border-radius: 4px;
      color: var(--oem-text, #D6DFE9);
      font-size: 13px;
      font-family: inherit;

      &::placeholder {
        color: var(--oem-text-dim, #7D8DA1);
      }

      &:focus {
        outline: none;
        border-color: var(--oem-primary, #3B82F6);
      }
    }

    .wake-word-display {
      flex: 1;
      padding: 8px 12px;
      background: var(--oem-panel-bg-2, #0E1522);
      border: 1px solid var(--oem-primary, #3B82F6);
      border-radius: 4px;
      color: var(--oem-primary, #3B82F6);
      font-size: 13px;
      font-weight: 500;
    }

    .btn-small {
      padding: 8px 16px;
      background: var(--oem-primary, #3B82F6);
      border: none;
      border-radius: 4px;
      color: var(--oem-app-bg, #05070C);
      font-size: 12px;
      cursor: pointer;
      font-weight: 500;
      transition: all 0.2s;

      &:hover {
        background: #38B6FF;
      }
    }
  }

  .setting-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;

    &:last-child {
      margin-bottom: 0;
    }

    label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 12px;
    }

    select {
      flex: 1;
      max-width: 180px;
      padding: 6px 10px;
      background: var(--oem-panel-bg-2, #0E1522);
      border: 1px solid var(--oem-hover, #16202E);
      border-radius: 4px;
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
      font-family: inherit;

      &:focus {
        outline: none;
        border-color: var(--oem-primary, #3B82F6);
      }
    }
  }
}

.current-subtitle {
  margin-bottom: 12px;

  .subtitle-display {
    padding: 12px;
    background: var(--oem-panel-bg-2, #0E1522);
    border: 1px solid var(--oem-hover, #16202E);
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    font-size: 13px;
    min-height: 60px;
    line-height: 1.5;

    .placeholder {
      color: var(--oem-text-dim, #7D8DA1);
    }
  }

  .subtitle-display.translated {
    margin-top: 8px;
    min-height: 40px;
    color: #9FB6D4;
  }
}

.translation-hint {
  margin-top: 6px;
  padding: 6px 10px;
  background: rgba(59, 130, 246, 0.12);
  border: 1px solid rgba(59, 130, 246, 0.35);
  border-radius: 4px;
  color: var(--oem-primary, #3B82F6);
  font-size: 11px;
}

.subtitle-stats {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;

  .stat-item {
    background: var(--oem-panel-bg-2, #0E1522);
    border-radius: 6px;
    padding: 12px;
    text-align: center;

    .stat-label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
      margin-bottom: 4px;
    }

    .stat-value {
      color: var(--oem-text, #D6DFE9);
      font-size: 18px;
      font-weight: 600;
    }
  }
}

/* 视频生成字幕 */
.video-import-row {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 12px;

  .action-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 10px 14px;
    background: var(--oem-panel-bg-2, #0E1522);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover {
      border-color: var(--oem-primary, #3B82F6);
      color: var(--oem-primary, #3B82F6);
    }

    .el-icon {
      font-size: 16px;
    }
  }

  .selected-video-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 11px;
  }
}

.progress-section {
  margin-bottom: 12px;

  .progress-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 11px;
  }

  .progress-track {
    height: 6px;
    background: var(--oem-panel-bg-2, #0E1522);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 3px;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: var(--oem-primary, #3B82F6);
    transition: width 0.3s ease;
  }

  .progress-meta {
    margin-top: 6px;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 11px;
  }
}
.video-source-list {
  margin-bottom: 12px;
  max-height: 250px;
  overflow-y: auto;

  .video-source-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px;
    background: var(--oem-panel-bg-2, #0E1522);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 6px;
    margin-bottom: 6px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      border-color: var(--oem-text-dim, #7D8DA1);
    }

    &.selected {
      background: rgba(59, 130, 246, 0.1);
      border-color: var(--oem-primary, #3B82F6);

      .source-name {
        color: var(--oem-primary, #3B82F6);
      }
    }

    .source-name {
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
      font-weight: 500;
    }

    .source-type {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
    }
  }
}

.action-section {
  margin-bottom: 12px;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;

  .action-btn {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px;
    background: var(--oem-primary, #3B82F6);
    border: none;
    border-radius: 6px;
    color: var(--oem-app-bg, #05070C);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover:not(:disabled) {
      background: #38B6FF;
    }

    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }

    &.danger {
      background: #FF5252;
      color: var(--oem-text, #D6DFE9);

      &:hover:not(:disabled) {
        background: #E53935;
      }
    }

    &.active {
      background: var(--oem-primary, #3B82F6);
    }

    .el-icon {
      font-size: 18px;
    }
  }
}

.result-section {
  .subtitle-preview {
    background: var(--oem-panel-bg-2, #0E1522);
    border-radius: 6px;
    padding: 8px;
    max-height: 200px;
    overflow: hidden;
    margin-bottom: 8px;

    .subtitle-item {
      display: flex;
      gap: 8px;
      padding: 6px;
      border-bottom: 1px solid var(--oem-border, #1B2432);

      &:last-child {
        border-bottom: none;
      }

      .subtitle-time {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 10px;
        min-width: 60px;
      }

      .subtitle-text {
        color: var(--oem-text, #D6DFE9);
        font-size: 11px;
        flex: 1;
      }
    }
  }

  .result-actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
}

/* 字幕管理 */
.filter-section {
  margin-bottom: 12px;

  .filter-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;

    &:last-child {
      margin-bottom: 0;
    }

    label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
      min-width: 60px;
    }

    input[type="text"],
    input[type="date"] {
      flex: 1;
      padding: 6px 10px;
      background: var(--oem-panel-bg-2, #0E1522);
      border: 1px solid var(--oem-hover, #16202E);
      border-radius: 4px;
      color: var(--oem-text, #D6DFE9);
      font-size: 11px;
      font-family: inherit;

      &:focus {
        outline: none;
        border-color: var(--oem-primary, #3B82F6);
      }
    }

    span {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
    }
  }
}

.subtitle-list {
  background: var(--oem-panel-bg-2, #0E1522);
  border-radius: 6px;
  padding: 8px;
  max-height: 300px;
  overflow: hidden;
  margin-bottom: 12px;

  .subtitle-list-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    border-bottom: 1px solid var(--oem-border, #1B2432);
    cursor: pointer;
    transition: background 0.2s;

    &:hover {
      background: var(--oem-app-bg, #05070C);
    }

    &:last-child {
      border-bottom: none;
    }

    .list-time {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 10px;
      min-width: 60px;
    }

    .list-text {
      color: var(--oem-text, #D6DFE9);
      font-size: 11px;
      flex: 1;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .list-actions {
      display: flex;
      gap: 4px;

      .icon-btn {
        display: flex;
        align-items: center;
        justify-content: center;
        width: 44px;
        height: 44px;
        background: transparent;
        border: none;
        border-radius: 4px;
        color: var(--oem-text-dim, #7D8DA1);
        cursor: pointer;
        transition: all 0.2s;

        &:hover {
          background: var(--oem-hover, #16202E);
          color: var(--oem-text, #D6DFE9);
        }

        .el-icon {
          font-size: 12px;
        }
      }
    }
  }

  .empty-state {
    color: var(--oem-text-dim, #7D8DA1);
    text-align: center;
    padding: 30px;
    font-size: 12px;
  }

  .load-more-hint {
    color: var(--oem-text-dim, #7D8DA1);
    text-align: center;
    padding: 8px;
    font-size: 11px;
  }
}

.batch-actions {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}

/* 语音助手 */
.assistant-status-section {
  padding: 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-radius: 6px;
  margin-bottom: 12px;

  .assistant-status-item {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;

    .status-label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 12px;
    }

    .status-value {
      font-size: 12px;
      font-weight: 500;

      &.active {
        color: var(--oem-primary, #3B82F6);
      }

      &.inactive {
        color: var(--oem-text-dim, #7D8DA1);
      }
    }

    .recognize-count {
      margin-left: auto;
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
      padding: 2px 8px;
      background: var(--oem-app-bg, #05070C);
      border-radius: 10px;
    }
  }

  .assistant-recognized {
    display: flex;
    align-items: baseline;
    gap: 4px;

    .recognized-label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
      flex-shrink: 0;
    }

    .recognized-text {
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
      word-break: break-all;

      &.placeholder {
        color: var(--oem-text-dim, #7D8DA1);
      }
    }
  }

  .audio-activity-bar {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;

    .activity-label {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 11px;
      flex-shrink: 0;
    }

    .activity-track {
      flex: 1;
      height: 6px;
      background: var(--oem-app-bg, #05070C);
      border-radius: 3px;
      overflow: hidden;

      .activity-fill {
        height: 100%;
        background: var(--oem-hover, #16202E);
        border-radius: 3px;
        transition: width 0.1s;

        &.active {
          background: var(--oem-primary, #3B82F6);
        }
      }
    }

    .activity-status {
      font-size: 10px;
      flex-shrink: 0;

      &.ok {
        color: var(--oem-primary, #3B82F6);
      }

      &.none {
        color: #FF5252;
      }
    }
  }

  .mic-status-bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    border-radius: 6px;
    margin-bottom: 8px;
    font-size: 12px;
    transition: all 0.3s;

    .mic-icon {
      font-size: 14px;
    }

    .mic-status-text {
      flex: 1;
    }

    &.mic-normal {
      background: rgba(59, 130, 246, 0.1);
      color: var(--oem-primary, #3B82F6);
      border: 1px solid rgba(59, 130, 246, 0.3);
    }

    &.mic-low {
      background: rgba(255, 183, 77, 0.1);
      color: #FFB74D;
      border: 1px solid rgba(255, 183, 77, 0.3);
    }

    &.mic-none {
      background: rgba(255, 82, 82, 0.1);
      color: #FF5252;
      border: 1px solid rgba(255, 82, 82, 0.3);
    }

    &.mic-unknown {
      background: rgba(119, 141, 169, 0.1);
      color: var(--oem-text-dim, #7D8DA1);
      border: 1px solid rgba(119, 141, 169, 0.3);
    }
  }

  .diagnostic-hint {
    color: #FFB74D;
    font-size: 11px;
    padding: 6px 8px;
    background: rgba(255, 183, 77, 0.1);
    border-radius: 4px;
    margin-top: 6px;
  }

  .wake-word-feedback {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    background: var(--oem-app-bg, #05070C);
    border-radius: 6px;
    margin-top: 8px;
    border: 1px solid var(--oem-panel-bg, #0A0F18);
    transition: all 0.3s ease;

    .feedback-icon {
      font-size: 16px;
      flex-shrink: 0;
    }

    .feedback-text {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 12px;
      font-weight: 500;
    }

    &.detected {
      background: rgba(59, 130, 246, 0.15);
      border-color: var(--oem-primary, #3B82F6);

      .feedback-text {
        color: var(--oem-primary, #3B82F6);
      }
    }
  }
}

.command-list {
  max-height: 350px;
  overflow: hidden;
  margin-bottom: 12px;

  .command-item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px;
    background: var(--oem-panel-bg-2, #0E1522);
    border-radius: 6px;
    margin-bottom: 8px;
    border: 1px solid transparent;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: var(--oem-hover, #16202E);
    }

    &.executing {
      border-color: var(--oem-primary, #3B82F6);
    }

    &:last-child {
      margin-bottom: 0;
    }

    .command-icon {
      width: 32px;
      height: 32px;
      background: var(--oem-hover, #16202E);
      border-radius: 6px;
      display: flex;
      align-items: center;
      justify-content: center;

      .el-icon {
        font-size: 16px;
        color: var(--oem-text, #D6DFE9);
      }
    }

    .command-info {
      flex: 1;

      .command-phrase {
        color: var(--oem-primary, #3B82F6);
        font-size: 13px;
        font-weight: 500;
        margin-bottom: 2px;
      }

      .command-desc {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 11px;
      }
    }

    .command-status {
      .status-badge {
        padding: 3px 8px;
        border-radius: 10px;
        font-size: 10px;

        &.success {
          background: rgba(59, 130, 246, 0.2);
          color: var(--oem-primary, #3B82F6);
        }

        &.hint {
          background: rgba(119, 141, 169, 0.15);
          color: var(--oem-text-dim, #7D8DA1);
        }
      }
    }
  }
}

.recent-list {
  max-height: 200px;
  overflow: hidden;
  margin-bottom: 12px;

  .recent-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    background: var(--oem-panel-bg-2, #0E1522);
    border-radius: 4px;
    margin-bottom: 6px;

    &:last-child {
      margin-bottom: 0;
    }

    .recent-time {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 10px;
      min-width: 50px;
    }

    .recent-cmd {
      flex: 1;
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
    }

    .recent-result {
      padding: 2px 6px;
      border-radius: 10px;
      font-size: 10px;

      &.success {
        background: rgba(59, 130, 246, 0.2);
        color: var(--oem-primary, #3B82F6);
      }

      &.error {
        background: rgba(255, 82, 82, 0.2);
        color: #FF5252;
      }
    }
  }
}

.empty-state {
  color: var(--oem-text-dim, #7D8DA1);
  text-align: center;
  padding: 20px;
  font-size: 12px;
}

/* 对话框 */
.dialog-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.7);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 9999;
}

.dialog {
  background: var(--oem-panel-bg-2, #0E1522);
  border-radius: 12px;
  width: 400px;
  max-width: 90%;
  box-shadow: 0 8px 40px rgba(0, 0, 0, 0.5);

  .dialog-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 16px 20px;
    border-bottom: 1px solid var(--oem-border, #1B2432);

    .dialog-title {
      color: var(--oem-text, #D6DFE9);
      font-size: 15px;
      font-weight: 500;
    }

    .dialog-close {
      width: 24px;
      height: 24px;
      display: flex;
      align-items: center;
      justify-content: center;
      background: transparent;
      border: none;
      color: var(--oem-text-dim, #7D8DA1);
      cursor: pointer;
      border-radius: 4px;
      transition: all 0.2s;

      &:hover {
        background: #FF5252;
        color: white;
      }

      .el-icon {
        font-size: 14px;
      }
    }
  }

  .dialog-body {
    padding: 20px;

    .form-group {
      margin-bottom: 16px;

      &:last-child {
        margin-bottom: 0;
      }

      label {
        display: block;
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 12px;
        margin-bottom: 6px;
      }

      input[type="text"],
      textarea,
      select.export-select {
        width: 100%;
        padding: 10px 12px;
        background: var(--oem-app-bg, #05070C);
        border: 1px solid var(--oem-hover, #16202E);
        border-radius: 6px;
        color: var(--oem-text, #D6DFE9);
        font-size: 13px;
        font-family: inherit;
        resize: vertical;

        &::placeholder {
          color: var(--oem-text-dim, #7D8DA1);
        }

        &:focus {
          outline: none;
          border-color: var(--oem-primary, #3B82F6);
        }
      }

      .export-preview {
        font-family: 'Consolas', 'Courier New', monospace;
        font-size: 11px;
      }
    }
  }

  .dialog-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 16px 20px;
    border-top: 1px solid var(--oem-border, #1B2432);

    .dialog-btn {
      padding: 8px 20px;
      background: var(--oem-hover, #16202E);
      border: none;
      border-radius: 6px;
      color: var(--oem-text, #D6DFE9);
      font-size: 13px;
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      &:hover {
        background: var(--oem-text-dim, #7D8DA1);
      }

      &.primary {
        background: var(--oem-primary, #3B82F6);
        color: var(--oem-app-bg, #05070C);

        &:hover {
          background: #38B6FF;
        }
      }
    }
  }
}

/* Whisper 语音识别样式 */
:deep(.whisper-voice-input) {
  margin-bottom: 16px;
}

:deep(.whisper-voice-input .voice-input-btn) {
  width: 100%;
  height: 40px;
  font-size: 14px;
}
</style>
