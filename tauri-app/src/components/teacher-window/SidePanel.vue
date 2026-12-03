<template>
  <div class="side-panel">
    <!-- 快捷操作按钮（两行布局） -->
    <div class="quick-actions">
      <!-- 第一行：直播 + 录制控制 -->
      <div class="quick-action-row">
        <button
          class="quick-action-btn"
          :class="{ 'streaming-active': isStreaming }"
          :title="isStreaming ? '停止直播' : '开始直播'"
          @click="handleToggleStream"
        >
          <el-icon v-if="!isStreaming">
            <VideoCamera />
          </el-icon>
          <span v-if="!isStreaming">开始直播</span>
          <span
            v-else
            class="streaming-timer"
          >🔴 {{ streamDurationText }}</span>
        </button>
        <button
          class="quick-action-btn"
          :class="{ 'streaming-active': isRecording }"
          :disabled="isRecording"
          :title="isRecording ? `录制中 ${canvasRecordTime}` : '开始录制'"
          @click="handleStartRecording"
        >
          <el-icon><VideoCamera /></el-icon>
          <span v-if="!isRecording">开始录制</span>
          <span
            v-else
            class="streaming-timer"
          >🔴 {{ canvasRecordTime }}</span>
        </button>
        <button
          class="quick-action-btn"
          :disabled="!isRecording"
          :title="isRecordingPaused ? '恢复录制' : '暂停录制'"
          @click="handlePauseRecording"
        >
          <el-icon><VideoPause /></el-icon>
          <span>{{ isRecordingPaused ? '恢复录制' : '暂停录制' }}</span>
        </button>
      </div>
      <!-- 第二行：停止 + 通道录制 -->
      <div class="quick-action-row">
        <button
          class="quick-action-btn"
          :disabled="!isRecording"
          title="停止录制"
          @click="handleStopRecording"
        >
          <el-icon><VideoPlay /></el-icon>
          <span>停止录制</span>
        </button>
        <button
          class="quick-action-btn"
          :class="{ 'streaming-active': isPreviewRecording }"
          :title="isPreviewRecording ? '停止通道录制' : '通道录制'"
          @click="handleTogglePreviewRecording"
        >
          <el-icon><VideoCamera /></el-icon>
          <span>{{ isPreviewRecording ? `🔴 ${previewRecordTime}` : '通道录制' }}</span>
        </button>
      </div>
    </div>

    <!-- 功能标签网格（所有功能统一风格） -->
    <div class="tabs-grid">
      <!-- 第一行：布局、信号源、随堂测试、智能分析 -->
      <button
        v-for="tab in basicTabs"
        :key="tab.name"
        :class="['tab-icon-btn', { active: !tab.action && activeTab === tab.name }]"
        :title="tab.label"
        @click="handleTabClick(tab)"
      >
        <component
          :is="tab.icon"
          class="tab-icon"
        />
        <span class="tab-label">{{ tab.label }}</span>
      </button>

      <!-- 第二行：音频、AI语音、智能切换、AI手势 -->
      <button
        v-for="tab in advancedTabs.slice(0, 4)"
        :key="tab.name"
        :class="['tab-icon-btn', { active: activeTab === tab.name }]"
        :title="tab.label"
        @click="handleTabClick(tab)"
      >
        <component
          :is="tab.icon"
          class="tab-icon"
        />
        <span class="tab-label">{{ tab.label }}</span>
      </button>

      <!-- 第三行：虚拟输出、屏幕共享、移动操控、媒体文件、接收端 -->
      <button
        v-for="tab in advancedTabs.slice(4, 9)"
        :key="tab.name"
        :class="['tab-icon-btn', { active: activeTab === tab.name }]"
        :title="tab.label"
        @click="handleAdvancedTabClick(tab)"
      >
        <component
          :is="tab.icon"
          class="tab-icon"
        />
        <span class="tab-label">{{ tab.label }}</span>
      </button>

      <!-- 第四行：云台控制、文档课件、辅助工具、切换桌面、打点标记 -->
      <button
        v-for="tab in advancedTabs.slice(9)"
        :key="tab.name"
        :class="['tab-icon-btn', { active: activeTab === tab.name, 'marker-btn': tab.action === 'marker' }]"
        :disabled="tab.action === 'marker' && !isRecording"
        :title="tab.action === 'marker' && !isRecording ? '请先点击视频录制，再操作打点标记' : tab.label"
        @click="handleAdvancedTabClick(tab)"
      >
        <component
          :is="tab.icon"
          class="tab-icon"
        />
        <span class="tab-label">{{ tab.label }}</span>
      </button>

      <!-- 高级功能入口按钮 -->
      <button
        class="tab-icon-btn premium-toggle-btn"
        :class="{ active: isPremiumActive }"
        title="高级功能"
        @click="openPremiumPanel"
      >
        <Monitor class="tab-icon" />
        <span class="tab-label">高级功能</span>
      </button>

      <!-- 设置按钮 -->
      <button
        class="tab-icon-btn settings-btn"
        title="设置"
        @click="openSettings"
      >
        <Setting class="tab-icon" />
        <span class="tab-label">设置</span>
      </button>

      <!-- 批注按钮 -->
      <button
        class="tab-icon-btn annotation-btn"
        :class="{ active: props.isAnnotationEnabled }"
        title="批注"
        @click="toggleAnnotation"
      >
        <EditPen class="tab-icon" />
        <span class="tab-label">{{ props.isAnnotationEnabled ? '标注中' : '批注' }}</span>
      </button>

      <!-- 录制管理按钮 -->
      <button
        class="tab-icon-btn recording-btn"
        title="录制管理"
        @click="openRecordingManager"
      >
        <FolderOpened class="tab-icon" />
        <span class="tab-label">录制管理</span>
      </button>

      <!-- 考试管理按钮 -->
      <button
        class="tab-icon-btn exam-btn"
        title="考试管理"
        @click="openExamManagement"
      >
        <Document class="tab-icon" />
        <span class="tab-label">考试管理</span>
      </button>
    </div>

    <div class="tab-divider" />

    <!-- 侧栏仅保留入口按钮，功能面板统一在全屏弹窗中展示 -->
    <el-dialog
      v-model="panelDialogVisible"
      fullscreen
      :z-index="2000"
      append-to-body
      :close-on-click-modal="false"
      class="panel-fullscreen-dialog"
      destroy-on-close
    >
      <template #header>
        <div class="panel-dialog-header">
          <span class="panel-dialog-title">{{ activePanelTitle }}</span>
        </div>
      </template>
      <div
        class="sidepanel-content-wrapper"
        :class="{ 'qa-active': activeTab === 'qaAssistant' }"
      >
      <!-- 高级功能子功能面板：与辅助工具等面板互斥，不再单独占一块区域 -->
      <div
        v-if="isPremiumActive"
        class="premium-subgrid"
      >
        <button
          class="tab-icon-btn"
          title="多机位"
          @click="openPremiumFeature('multicam')"
        >
          <VideoCamera class="tab-icon" />
          <span class="tab-label">多机位</span>
        </button>
        <button
          class="tab-icon-btn"
          title="虚拟抠像"
          @click="openPremiumFeature('chromakey')"
        >
          <MagicStick class="tab-icon" />
          <span class="tab-label">虚拟抠像</span>
        </button>
        <button
          class="tab-icon-btn"
          title="VR录制"
          @click="openPremiumFeature('vr')"
        >
          <Headset class="tab-icon" />
          <span class="tab-label">VR录制</span>
        </button>
        <button
          class="tab-icon-btn"
          title="AI跟踪"
          @click="openPremiumFeature('aitracking')"
        >
          <Aim class="tab-icon" />
          <span class="tab-label">AI跟踪</span>
        </button>
      </div>

      <SubtitlePanel v-if="activeTab === 'ai-voice'" />
      <WebPanel v-if="activeTab === 'web'" />
      <LayoutPanel
        v-if="activeTab === 'layout'"
        @scene-change="$emit('scene-change', $event)"
        @add-scene="$emit('add-scene', $event)"
        @remove-scene="$emit('remove-scene', $event)"
        @rename-scene="$emit('rename-scene', $event)"
        @duplicate-scene="$emit('duplicate-scene', $event)"
      />
      <AudioPanel
        v-if="activeTab === 'audio'"
        @local-video-audio-change="$emit('local-video-audio-change', $event)"
        @system-audio-change="$emit('system-audio-change', $event)"
        @microphone-change="$emit('microphone-change', $event)"
        @speaker-change="$emit('speaker-change', $event)"
        @record-audio-source-change="$emit('record-audio-source-change', $event)"
      />
      <ScreenSharePanel v-if="activeTab === 'screenShare'" />
      <AiSourceSwitchPanel
        v-if="activeTab === 'ai-source-switch'"
        :video-previews="videoPreviews"
        :canvas-source-map="canvasSourceMap"
      />
      <VirtualOutputPanel v-if="activeTab === 'virtual-output'" />
      <MediaFilesPanel v-if="activeTab === 'mediaFiles'" />
      <!-- 接收端已改为弹窗显示，不再在侧边栏显示 -->
      <DocumentsPanel v-if="activeTab === 'documents'" />
      <QaAssistantPanel v-if="activeTab === 'qaAssistant'" />
      <VideoMeetingWindow v-if="activeTab === 'meeting'" />
      <PtzControlPanel v-if="activeTab === 'ptz'" />
      <MobileControlPanel v-if="activeTab === 'mobileControl'" />
      <AidToolsPanel
        v-if="activeTab === 'aidTools'"
        ref="aidToolsRef"
      />
      </div>
    </el-dialog>

    <!-- AI手势弹窗（必须在面板弹窗外部：面板弹窗 destroy-on-close 且初始不挂载） -->
    <AiGestureDialog
      v-model="showAiGestureDialog"
      append-to-body
      :z-index="2100"
    />

    <!-- 智能分析弹窗 -->
    <el-dialog
      v-model="showVisionDialog"
      title=""
      :show-close="false"
      :close-on-click-modal="false"
      fullscreen
      class="vision-analysis-dialog"
      destroy-on-close
    >
      <template #header>
        <div class="dialog-header">
          <span class="dialog-title">🤖 智能视觉分析</span>
          <span class="dialog-subtitle">YOLO检测 + 考试评判 + 实训管理</span>
        </div>
      </template>
      <div class="dialog-content">
        <VisionAnalysisWindow
          :external-camera-source="currentCameraSource.source"
          :external-camera-stream="currentCameraSource.stream"
          @close="showVisionDialog = false"
        />
      </div>
    </el-dialog>

    <!-- 接收端管理弹窗 -->
    <el-dialog
      v-model="showReceiversDialog"
      title="接收端管理"
      fullscreen
      class="receivers-management-dialog"
      destroy-on-close
    >
      <ReceiversPanel @open-assignment-panel="handleOpenAssignmentPanel" />
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted, watch, nextTick } from 'vue';
import { ElMessage } from 'element-plus';
import { useRouter } from 'vue-router';
import { Grid, VideoCamera, Notebook, Monitor, Document, Film, Microphone, VideoPause, VideoPlay, VideoMeeting, Search, Connection, DataAnalysis, Setting, Phone, EditPen, FolderOpened, Location, MagicStick, Headset, Aim } from '@/components/icons';
import { useSourceStore } from '@/stores/sourceStore';
import { useMediaStore } from '@/stores/mediaStore';
import { useLiveStreamingStore } from '@/stores/liveStreamingStore';
import SubtitlePanel from './panels/SubtitlePanel.vue';
import WebPanel from './panels/WebPanel.vue';
import LayoutPanel from './panels/LayoutPanel.vue';
import AudioPanel from './panels/AudioPanel.vue'

import ScreenSharePanel from './panels/ScreenSharePanel.vue';
import MediaFilesPanel from './panels/MediaFilesPanel.vue';
import DocumentsPanel from './panels/DocumentsPanel.vue';
import VisionAnalysisWindow from '@/components/VisionAnalysisWindow.vue';
import AidToolsPanel from './panels/AidToolsPanel.vue';
import VideoMeetingWindow from '@/components/VideoMeetingWindow.vue';
import PtzControlPanel from '@/components/PtzControlPanel.vue';
import AiSourceSwitchPanel from './panels/AiSourceSwitchPanel.vue';
import AiGestureDialog from './dialogs/AiGestureDialog.vue';
import ReceiversPanel from './panels/ReceiversPanel.vue';
import VirtualOutputPanel from './panels/VirtualOutputPanel.vue';
import QaAssistantPanel from './panels/QaAssistantPanel.vue';
import MobileControlPanel from './panels/MobileControlPanel.vue';

// 媒体和信号源 Store
const sourceStore = useSourceStore();
const mediaStore = useMediaStore();
const router = useRouter();

const props = defineProps({
  isPreviewRecording: {
    type: Boolean,
    default: false
  },
  previewRecordTime: {
    type: String,
    default: '00:00:00'
  },
  canvasRecordTime: {
    type: String,
    default: '00:00:00'
  },
  videoPreviews: {
    type: [Array, Object],
    default: () => []
  },
  canvasSourceMap: {
    type: Object,
    default: () => ({})
  },
  isAnnotationEnabled: {
    type: Boolean,
    default: false
  }
});

const emit = defineEmits([
  'start-stream',
  'stop-stream',
  'start-recording',
  'pause-recording',
  'stop-recording',
  'rename-source',
  'local-video-audio-change',
  'system-audio-change',
  'microphone-change',
  'speaker-change',
  'layout-change',
  'show-add-source',
  'record-audio-source-change',
  'toggle-preview-recording',
  'scene-change',
  'add-scene',
  'remove-scene',
  'rename-scene',
  'duplicate-scene',
  'toggle-annotation',
  'open-settings',
  'open-assignment-panel'
]);

const activeTab = ref('mediaFiles');

// 侧栏功能统一以全屏弹窗展示
const panelDialogVisible = ref(false);

// 辅助工具引用
const aidToolsRef = ref(null)

// 智能分析弹窗
const showVisionDialog = ref(false);

// 接收端管理弹窗
const showReceiversDialog = ref(false);

// AI手势弹窗
const showAiGestureDialog = ref(false);

// 高级功能面板：作为内容区里的一个普通面板，与其它功能互斥（同一位置只展示一个）
const isPremiumActive = computed(() => activeTab.value === 'premium');

// 全屏弹窗标题
const activePanelTitle = computed(() => {
  if (activeTab.value === 'premium') {return '高级功能';}
  return tabs.find(t => t.name === activeTab.value)?.label || '功能面板';
});

// 点击「高级功能」就是显示高级功能内容；各功能面板相互独立、互斥
const openPremiumPanel = () => {
  activeTab.value = 'premium';
  panelDialogVisible.value = true;
};

// 获取当前选中的摄像头源及其流
const currentCameraSource = computed(() => {
  // 从 sourceStore 中查找摄像头源
  const cameraSources = sourceStore.sources.filter(s =>
    s.type === 'camera' || s.type === 'localCamera'
  );

  // 如果有摄像头源，返回第一个（主摄像头）
  if (cameraSources.length > 0) {
    return {
      source: cameraSources[0],
      stream: cameraSources[0].stream || null
    };
  }

  return { source: null, stream: null };
});

// 系统状态
const cpuUsage = ref(0);
const memoryUsage = ref('0G');
const memoryTotal = ref('15G');

// 录制和直播状态
const isRecording = ref(false);
const isRecordingPaused = ref(false);


// 🆕 直播状态 - 从 store 读取
const liveStreamingStore = useLiveStreamingStore()
const isStreaming = computed(() => liveStreamingStore.isStreaming)

// 🆕 直播时间格式化显示
const streamDurationText = computed(() => {
  const d = liveStreamingStore.duration
  const h = Math.floor(d / 3600)
  const m = Math.floor((d % 3600) / 60)
  const s = d % 60
  if (h > 0) {
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
})

// 定时器
let systemMonitorInterval = null;

// 更新系统状态
const updateSystemStatus = async () => {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const sysInfo = await invoke('get_system_info');
    cpuUsage.value = sysInfo.cpu_usage?.toFixed(1) || '0.0';
    const memGB = ((sysInfo.memory_used || 0) / 1024 / 1024 / 1024).toFixed(1);
    memoryUsage.value = `${memGB}G`;
  } catch (e) {
    console.warn('[SidePanel] 无法获取系统信息:', e);
    cpuUsage.value = '--';
    memoryUsage.value = '--';
  }
};

// 🆕 切换直播状态
const handleToggleStream = () => {
  if (isStreaming.value) {
    console.log('[SidePanel] 停止直播')
    emit('stop-stream')
  } else {
    console.log('[SidePanel] 开始直播')
    emit('start-stream')
  }
};

// 开始录制 - 只录制全局画布（音频源已在 AudioPanel 中配置）
const handleStartRecording = () => {
  console.log('[录制] SidePanel 触发开始画布录制')
  isRecording.value = true
  isRecordingPaused.value = false
  emit('start-recording')
};

// 暂停录制 - 控制视频展示区域
const handlePauseRecording = () => {
  console.log('[录制-展示区域] SidePanel 触发暂停/恢复录制')
  isRecordingPaused.value = !isRecordingPaused.value
  emit('pause-recording', isRecordingPaused.value)
};

// 停止录制 - 控制视频展示区域
const handleStopRecording = () => {
  console.log('[录制-展示区域] SidePanel 触发停止录制')
  isRecording.value = false
  isRecordingPaused.value = false
  emit('stop-recording')
};

// 信号源录制 - 切换预览区域录制状态
const handleTogglePreviewRecording = () => {
  console.log('[SidePanel] 切换信号源录制, 当前状态:', props.isPreviewRecording)
  emit('toggle-preview-recording')
};

const handleOpenAssignmentPanel = () => {
  emit('open-assignment-panel')
};


// 打点标记 - 在录制过程中记录时间戳
const handleAddMarker = () => {
  if (!isRecording.value) {
    ElMessage.warning('请先点击视频录制，再操作打点标记')
    return
  }

  // 触发自定义事件，由父组件监听并处理标记逻辑
  window.dispatchEvent(new CustomEvent('add-recording-marker'))
  console.log('[SidePanel] 触发打点标记')
};

// 处理标签点击
const handleTabClick = (tab) => {
  console.log('[SidePanel] handleTabClick 被调用, tab:', tab)
  if (tab.action === 'dialog') {
    if (tab.name === 'visionAnalysis') {
      // 打开智能分析弹窗
      showVisionDialog.value = true
    } else if (tab.name === 'receivers') {
      // 打开接收端管理弹窗
      showReceiversDialog.value = true
    } else if (tab.name === 'ai-gesture') {
      // 打开AI手势弹窗
      showAiGestureDialog.value = true
    } else {
      // 触发添加信号源对话框（包含网络摄像机扫描功能）
      console.log('[SidePanel] 触发 show-add-source-dialog 事件')
      window.dispatchEvent(new CustomEvent('show-add-source-dialog'))
    }
  } else if (tab.action === 'window') {
    // 打开独立窗口
    window.dispatchEvent(new CustomEvent('open-video-meeting-window'))
  } else {
    activeTab.value = tab.name
    panelDialogVisible.value = true
  }
};

// 处理高级标签点击（包含action的标签）
const handleAdvancedTabClick = (tab) => {
  if (tab.action === 'window') {
    handleTabClick(tab)
  } else if (tab.action === 'dialog') {
    handleTabClick(tab)
  } else if (tab.action === 'desktop') {
    switchToDesktop()
  } else if (tab.action === 'marker') {
    handleAddMarker()
  } else {
    activeTab.value = tab.name
    panelDialogVisible.value = true
  }
};

// 打开高级功能子功能（派发事件给 TeacherWindow）
const openPremiumFeature = (feature) => {
  // 关闭当前全屏面板，避免与高级功能弹窗叠层
  panelDialogVisible.value = false
  const eventMap = {
    multicam: 'open-multicam-dialog',
    chromakey: 'open-chromakey-dialog',
    vr: 'open-vr-dialog',
    aitracking: 'open-ai-tracking'
  }
  const eventName = eventMap[feature]
  if (eventName) {
    window.dispatchEvent(new CustomEvent(eventName))
    console.log(`[SidePanel] 打开高级功能: ${feature}`)
  }
};

// 切换批注
const toggleAnnotation = () => {
  emit('toggle-annotation')
}

// 打开设置
const openSettings = () => {
  emit('open-settings')
}

// 打开录制管理对话框
const openRecordingManager = () => {
  window.dispatchEvent(new CustomEvent('open-recording-manager'))
}

// 打开考试管理对话框
const openExamManagement = () => {
  window.dispatchEvent(new CustomEvent('open-exam-management'))
}

// 🎯 切换到桌面模式：隐藏教师端，显示桌面批注窗口 + 悬浮工具栏
const switchToDesktop = async () => {
  try {
    const { invoke } = await import('@tauri-apps/api/core')

    console.log('[SidePanel] 进入桌面批注模式..., isRecording=', isRecording.value)

    await invoke('enter_annotation_mode', {
      isRecording: isRecording.value
    })
    console.log('[SidePanel] 已进入桌面批注模式')

  } catch (error) {
    console.error('[SidePanel] 切换桌面失败:', error)
    ElMessage.error('切换桌面失败: ' + (error?.message || error))
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('exit_annotation_mode')
    } catch (e) { /* 忽略 */ }
  }
}



// 监听 activeTab 变化，重置滚动位置
watch(activeTab, async () => {
  await nextTick()
  const panelContent = document.querySelector('.panel-content')
  if (panelContent) {
    panelContent.scrollTop = 0
  }

  // 修复：确保预览区域位置保持不变
  const previewArea = document.querySelector('.preview-area')
  if (previewArea) {
    // 防止预览区域位置变化
    const currentScrollTop = previewArea.scrollTop
    previewArea.style.position = 'relative'
    previewArea.style.top = '0'
    previewArea.scrollTop = currentScrollTop
  }
});

// 暴露方法供父组件更新状态
defineExpose({
  setRecordingState: (recording, paused) => {
    isRecording.value = recording
    isRecordingPaused.value = paused
  },
  setStreamingState: (streaming) => {
    // isStreaming 现在从 liveStreamingStore 读取，不再手动设置
    console.log('[SidePanel] setStreamingState 已弃用, 使用 store 管理直播状态')
  },
  setActiveTab: (tab) => {
    activeTab.value = tab
  }
});

// 基础功能标签（网格布局）
const basicTabs = [
  { name: 'layout', label: '布局', icon: Grid },
  { name: 'sources', label: '信号源', icon: VideoCamera, action: 'dialog' },
  { name: 'visionAnalysis', label: '智能分析', icon: Monitor, action: 'dialog' },
  { name: 'web', label: '随堂测试', icon: Monitor }
];

// 高级功能标签
const advancedTabs = [
  { name: 'audio', label: '音频', icon: Microphone },
  { name: 'ai-voice', label: 'AI语音', icon: Microphone },
  { name: 'ai-source-switch', label: '智能切换', icon: Connection },
  { name: 'ai-gesture', label: 'AI手势', icon: DataAnalysis, action: 'dialog' },
  { name: 'virtual-output', label: '虚拟输出', icon: VideoCamera },

  { name: 'mobileControl', label: '移动操控', icon: Phone },
  { name: 'mediaFiles', label: '媒体文件', icon: Film },
  { name: 'receivers', label: '接收端', icon: VideoCamera, action: 'dialog' },
  { name: 'meeting', label: '视频会议', icon: VideoMeeting, action: 'window' },
  { name: 'ptz', label: '云台控制', icon: Monitor },
  { name: 'documents', label: '文档课件', icon: Document },
  { name: 'aidTools', label: '辅助工具', icon: Monitor },
  { name: 'qaAssistant', label: '问答助手', icon: Search },
  { name: 'desktopSwitch', label: '切换桌面', icon: Monitor, action: 'desktop' },
  { name: 'marker', label: '打点标记', icon: Location, action: 'marker' }
];

// 所有标签（兼容旧代码）
const tabs = [...basicTabs, ...advancedTabs];

// 生命周期


onMounted(async () => {
  updateSystemStatus()
  systemMonitorInterval = setInterval(updateSystemStatus, 3000)

});

onUnmounted(() => {
  if (systemMonitorInterval) {
    clearInterval(systemMonitorInterval)
  }

});
</script>

<style lang="scss" scoped>
.side-panel {
  width: 380px;
  min-width: 360px;
  max-width: 450px;
  height: 100%; // 🎯 确保侧边栏完全填充父容器高度
  background: var(--oem-panel-bg, #0A0F18);
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  border-left: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px 0 0 8px;
  box-shadow: -4px 0 20px rgba(0, 0, 0, 0.2);

  /* 快捷操作按钮 */
  .quick-actions {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--oem-border, #1B2432);
    flex-shrink: 0;

    .quick-action-row {
      display: flex;
      gap: 4px;
      justify-content: center;
    }

    .quick-action-btn {
      display: flex;
      align-items: center;
      justify-content: center;
      flex: 1;
      gap: 4px;
      padding: 10px 14px;
      border: none;
      background: var(--oem-panel-bg-2, #0E1522);
      color: var(--oem-text, #D6DFE9);
      border-radius: 6px;
      cursor: pointer;
      transition: all 0.2s;
      font-size: 14px;
      font-family: inherit;
      white-space: nowrap;
      min-height: 44px;

      &:hover:not(:disabled), &:active:not(:disabled) {
        background: var(--oem-hover, #16202E);
        transform: translateY(-2px);
      }

      &:disabled {
        opacity: 0.4;
        cursor: not-allowed;
      }

      &.streaming-active {
        background: #DC2626;
        color: #fff;
        animation: streaming-pulse 2s infinite;

        &:hover {
          background: #EF4444;
        }
      }


      .streaming-timer {
        font-family: 'Courier New', monospace;
        font-weight: bold;
        font-size: 13px;
      }

      .el-icon {
        font-size: 16px;
      }
    }
  }

  /* 功能标签网格 */
  .tabs-grid {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 6px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--oem-border, #1B2432);
    flex-shrink: 0;

    .tab-icon-btn {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      padding: 6px 4px;
      border: none;
      background: var(--oem-canvas-bg, #05070C);
      color: var(--oem-text, #D6DFE9);
      border-radius: 6px;
      cursor: pointer;
      transition: all 0.2s;
      min-width: 56px;
      min-height: 48px;
      font-family: inherit;

      &:hover {
        background: var(--oem-hover, #16202E);
        transform: translateY(-2px);
      }

      &.active {
        background: var(--oem-primary, #3B82F6);
        color: var(--oem-app-bg, #05070C);
        font-weight: 600;
      }

      .tab-icon {
        font-size: 16px;
        margin-bottom: 2px;
        width: 16px;
        height: 16px;
        display: flex;
        align-items: center;
        justify-content: center;
        line-height: 1;
      }

      .tab-label {
        font-size: 10px;
        text-align: center;
        white-space: nowrap;
        line-height: 1.2;
      }
    }

    /* 打点标记按钮样式 - 仅在可用时显示橙色，禁用状态与网格其他按钮保持一致 */
    .tab-icon-btn.marker-btn {
      &:not(:disabled) {
        background: #F59E0B;
        color: #fff;
      }

      &:hover:not(:disabled) {
        background: #D97706;
      }
    }

    /* 批注按钮样式 */
    .tab-icon-btn.annotation-btn {
      &.active {
        background: rgba(59, 130, 246, 0.2);
        border-color: rgba(59, 130, 246, 0.5);
        color: var(--oem-primary, #3B82F6);
      }
    }

    /* 录制管理按钮样式 */
    .tab-icon-btn.recording-btn {
      &:hover {
        background: var(--oem-hover, #16202E);
      }
    }

    /* 考试管理按钮样式 */
    .tab-icon-btn.exam-btn {
      &:hover {
        background: var(--oem-hover, #16202E);
      }
    }
  }

  @keyframes slideDown {
    from {
      opacity: 0;
      transform: translateY(-8px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .tab-divider {
    height: 1px;
    background: var(--oem-border, #1B2432);
    flex-shrink: 0;
  }

  .sidepanel-content-wrapper {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    padding: 15px; // 统一 padding，避免每个面板自适应不一致

    // 🎯 修复方案：使用父容器 flex 伸缩，避免固定高度导致溢出或未填满
    > * {
      flex: 1;
      min-height: 0;
      display: flex;
      flex-direction: column;
      overflow: hidden;

      // 确保面板内容正确占满父容器
      &.layout-panel,
      &.audio-panel,
      &.media-files-panel,
      &.documents-panel,
      &.aid-tools-panel,
      &.web-panel,
      &.subtitle-panel,
      &.sources-panel,
      &.screen-share-panel {
        flex: 1;
        min-height: 0;
        padding: 0;
        margin: 0;
      }

      // 标题部分固定高度
      .panel-header,
      .function-tabs,
      .tab-content > .panel-header {
        flex-shrink: 0;
      }

      // 内部内容超出时滚动
      .panel-content,
      .tab-content,
      .preview-container,
      .video-wrapper {
        flex: 1;
        min-height: 0;
        overflow: hidden;
      }

      // 子面板的内部滚动区域
      & .panel-content {
        flex: 1;
        min-height: 0;
        overflow: hidden;
      }
    }

    // 高级功能面板：与辅助工具等面板共用同一展示位，互斥显示
    .premium-subgrid {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      gap: 8px;
      align-content: start;
      animation: slideDown 0.2s ease-out;

      .tab-icon-btn {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        padding: 8px 4px;
        border: none;
        background: var(--oem-canvas-bg, #05070C);
        color: var(--oem-text, #D6DFE9);
        border-radius: 6px;
        cursor: pointer;
        transition: all 0.2s;
        min-height: 52px;
        font-family: inherit;

        &:hover {
          background: var(--oem-hover, #16202E);
          transform: translateY(-2px);
        }

        .tab-icon {
          font-size: 16px;
          width: 16px;
          height: 16px;
          flex-shrink: 0;
          color: var(--oem-text, #D6DFE9);
          opacity: 0.8;
          margin-bottom: 2px;
          transition: color 0.2s, opacity 0.2s;
        }

        &:hover .tab-icon {
          color: var(--oem-primary, #3B82F6);
          opacity: 1;
        }

        .tab-label {
          font-size: 10px;
          text-align: center;
          white-space: nowrap;
          line-height: 1.2;
        }
      }
    }

    // 🎯 修复：确保滚动容器样式一致
    &::-webkit-scrollbar {
      width: 12px;
    }

    &::-webkit-scrollbar-track {
      background: transparent;
    }

    &::-webkit-scrollbar-thumb {
      background: rgba(255, 255, 255, 0.2);
      border-radius: 3px;

      &:hover {
        background: rgba(255, 255, 255, 0.3);
      }
    }
  }
}

// 智能分析弹窗样式
.dialog-header {
  display: flex;
  flex-direction: column;
  gap: 4px;

  .dialog-title {
    font-size: 18px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }

  .dialog-subtitle {
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

:deep(.receivers-management-dialog) {
  .el-dialog__body {
    height: calc(100vh - 56px);
    padding: 16px;
    overflow: auto;
  }

  .el-dialog__body > * {
    min-height: 100%;
  }
}

.dialog-content {
  height: 100%;
  padding: 0;
  margin: 0;
  overflow: hidden;
}

:deep(.vision-analysis-dialog) {
  .el-dialog {
    background: var(--oem-canvas-bg, #05070C);
    border-radius: 12px;
    overflow: hidden;
  }

  .el-dialog__header {
    padding: 16px 20px;
    margin: 0;
    background: var(--oem-border, #1B2432);
    border-bottom: 1px solid var(--oem-border, #1B2432);
  }

  .el-dialog__body {
    padding: 0;
    height: calc(100vh - 56px);
    overflow: hidden;
  }

  .el-dialog__headerbtn {
    top: 16px;
    right: 20px;

    .el-dialog__close {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 18px;

      &:hover {
        color: var(--oem-text, #D6DFE9);
      }
    }
  }
}

@keyframes streaming-pulse {
  0%, 100% { box-shadow: 0 0 0 0 rgba(220, 38, 38, 0.4); }
  50% { box-shadow: 0 0 0 6px rgba(220, 38, 38, 0); }
}
</style>

<!-- 面板全屏弹窗为 append-to-body，scoped 样式无法命中，这里用全局块 -->
<style lang="scss">
.panel-fullscreen-dialog {
  .el-dialog {
    display: flex;
    flex-direction: column;
    background: var(--oem-app-bg, #05070C);
  }

  .el-dialog__header {
    padding: 12px 20px;
    margin: 0;
    flex-shrink: 0;
    background: var(--oem-panel-bg, #0A0F18);
    border-bottom: 1px solid var(--oem-border, #1B2432);
  }

  .panel-dialog-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
  }

  .el-dialog__body {
    flex: 1;
    min-height: 0;
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

.sidepanel-content-wrapper {
    flex: 1;
    min-height: 0;
    width: 100%;
    padding: 16px;
    display: flex;
    flex-direction: column;
  }

  // 问答面板：输入区要贴住面板最底部，去掉内容区四周留白
  // （scoped 块对该容器设了 padding，这里用 :has 定向覆盖；消息区自身有 12px 内边距）
  .sidepanel-content-wrapper.qa-active {
    padding: 0 !important;
  }

  .sidepanel-content-wrapper > * {
    flex: 1;
    min-height: 0;
    overflow: hidden;

    // 面板内容占满并保持内部滚动
    .panel-header,
    .function-tabs,
    .tab-content > .panel-header {
      flex-shrink: 0;
    }

    .panel-content,
    .tab-content,
    .preview-container,
    .video-wrapper {
      flex: 1;
      min-height: 0;
      overflow: hidden;
    }
  }

  // 高级功能子网格（teleport 后 scoped 祖先选择器失配，这里全局补齐）
  .premium-subgrid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    align-content: start;

    .tab-icon-btn {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      padding: 10px 4px;
      border: none;
      background: var(--oem-panel-bg, #0A0F18);
      color: var(--oem-text, #D6DFE9);
      border-radius: 6px;
      cursor: pointer;
      transition: all 0.2s;
      min-height: 56px;
      font-family: inherit;

      &:hover {
        background: var(--oem-hover, #16202E);
        transform: translateY(-2px);
      }

      .tab-icon {
        font-size: 20px;
        width: 20px;
        height: 20px;
        flex-shrink: 0;
        color: var(--oem-text, #D6DFE9);
        opacity: 0.8;
        margin-bottom: 4px;
        transition: color 0.2s, opacity 0.2s;
      }

      &:hover .tab-icon {
        color: var(--oem-primary, #3B82F6);
        opacity: 1;
      }

      .tab-label {
        font-size: 11px;
        color: var(--oem-text, #D6DFE9);
        text-align: center;
        white-space: nowrap;
        line-height: 1.2;
      }
    }
  }

  .el-dialog__headerbtn {
    top: 12px;
    right: 20px;

    .el-dialog__close {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 18px;

      &:hover {
        color: var(--oem-text, #D6DFE9);
      }
    }
  }
}
</style>
