import { defineStore } from 'pinia';
import { ref, computed, reactive } from 'vue';
import type {
  ReceiverConfig,
  CapabilityState,
  NetworkQuality,
  LiveMode,
  AnnotationTool,
  ToolbarPosition,
} from '../types/receiver';
import { DEFAULT_CONFIG } from '../types/receiver';

export const useReceiverStore = defineStore('receiver', () => {
  const config = ref<ReceiverConfig>({ ...DEFAULT_CONFIG });
  const isConnected = ref(false);
  const connecting = ref(false);
  const connectionError = ref<string | null>(null);
  const disconnectReason = ref<string | null>(null);

  const capabilities = reactive<CapabilityState>({
    camera: true,
    remoteDesktop: true,
    audio: true,
    handRaise: true,
  });

  const cameraEnabled = ref(false);
  const remoteDesktopEnabled = ref(false);
  const audioEnabled = ref(false);
  const handRaised = ref(false);

  const networkQuality = ref<NetworkQuality>('unknown');
  const liveMode = ref<LiveMode>('flv');
  const liveStreamUrl = ref<string>('');
  const isStreaming = ref(false);

  const immersiveMode = ref(false);
  const annotationMode = ref(false);
  const activeTool = ref<AnnotationTool>('select');
  const isRecording = ref(false);

  const toolbarPosition = ref<ToolbarPosition>({ x: 0, y: 0 });

  const reconnectAttempts = ref(0);
  const maxReconnectAttempts = 10;
  const reconnectInterval = 5000;
  const heartbeatInterval = 30000;

  const showFloatBar = ref(false);
  const showStatus = ref(false);

  const isConfigLoaded = ref(false);

  const statusText = computed(() => {
    if (connecting.value) return '正在连接...';
    if (isConnected.value) return '已连接';
    if (reconnectAttempts.value > 0) {
      return `正在重连... (${reconnectAttempts.value}/${maxReconnectAttempts})`;
    }
    return '未连接';
  });

  function updateConfig(updates: Partial<ReceiverConfig>) {
    Object.assign(config.value, updates);
  }

  function setCapability(capability: keyof CapabilityState, enabled: boolean) {
    capabilities[capability] = enabled;
  }

  function setCameraEnabled(enabled: boolean) {
    cameraEnabled.value = enabled;
    setCapability('camera', enabled);
  }

  function setRemoteDesktopEnabled(enabled: boolean) {
    remoteDesktopEnabled.value = enabled;
    setCapability('remoteDesktop', enabled);
  }

  function setAudioEnabled(enabled: boolean) {
    audioEnabled.value = enabled;
    setCapability('audio', enabled);
  }

  function toggleHand() {
    handRaised.value = !handRaised.value;
  }

  function setNetworkQuality(quality: NetworkQuality) {
    networkQuality.value = quality;
  }

  function setLiveMode(mode: LiveMode) {
    liveMode.value = mode;
  }

  function setLiveStreamUrl(url: string) {
    liveStreamUrl.value = url;
  }

  function setStreaming(streaming: boolean) {
    isStreaming.value = streaming;
  }

  function setImmersiveMode(enabled: boolean) {
    immersiveMode.value = enabled;
  }

  function setAnnotationMode(enabled: boolean) {
    annotationMode.value = enabled;
  }

  function setActiveTool(tool: AnnotationTool) {
    activeTool.value = tool;
  }

  function setRecording(recording: boolean) {
    isRecording.value = recording;
  }

  function setToolbarPosition(pos: ToolbarPosition) {
    toolbarPosition.value = pos;
  }

  function resetReconnectAttempts() {
    reconnectAttempts.value = 0;
  }

  function incrementReconnectAttempts() {
    reconnectAttempts.value++;
  }

  function setShowFloatBar(show: boolean) {
    showFloatBar.value = show;
  }

  function setShowStatus(show: boolean) {
    showStatus.value = show;
  }

  function setConnected(connected: boolean) {
    isConnected.value = connected;
    if (connected) {
      connecting.value = false;
      connectionError.value = null;
      disconnectReason.value = null;
    }
  }

  function setConnecting(value: boolean) {
    connecting.value = value;
  }

  function setConnectionError(error: string | null) {
    connectionError.value = error;
  }

  function setDisconnectReason(reason: string | null) {
    disconnectReason.value = reason;
  }

  return {
    config,
    isConnected,
    connecting,
    connectionError,
    disconnectReason,
    capabilities,
    cameraEnabled,
    remoteDesktopEnabled,
    audioEnabled,
    handRaised,
    networkQuality,
    liveMode,
    liveStreamUrl,
    isStreaming,
    immersiveMode,
    annotationMode,
    activeTool,
    isRecording,
    toolbarPosition,
    reconnectAttempts,
    maxReconnectAttempts,
    reconnectInterval,
    heartbeatInterval,
    showFloatBar,
    showStatus,
    isConfigLoaded,
    statusText,
    updateConfig,
    setCapability,
    setCameraEnabled,
    setRemoteDesktopEnabled,
    setAudioEnabled,
    toggleHand,
    setNetworkQuality,
    setLiveMode,
    setLiveStreamUrl,
    setStreaming,
    setImmersiveMode,
    setAnnotationMode,
    setActiveTool,
    setRecording,
    setToolbarPosition,
    resetReconnectAttempts,
    incrementReconnectAttempts,
    setShowFloatBar,
    setShowStatus,
    setConnected,
    setConnecting,
    setConnectionError,
    setDisconnectReason,
  };
});
