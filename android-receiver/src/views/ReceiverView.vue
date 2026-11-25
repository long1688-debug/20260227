<template>
  <div class="receiver-view" :class="{ disconnected: !store.isConnected }">
    <div
      ref="videoContainer"
      class="video-container"
      @click="onContainerTap"
      @touchstart="onTouchStart"
      @touchmove="onTouchMove"
    >
      <ForcedLivePlayer
        v-if="store.isStreaming && store.liveStreamUrl"
        :url="store.liveStreamUrl"
        :mode="store.liveMode"
        :hardware-decode="store.config.hardware_decode"
        @playing="onVideoPlaying"
        @error="onVideoError"
      />

      <div v-if="!store.isStreaming && !store.connecting" class="disconnected-overlay">
        <div class="loading-spinner" />
        <div class="loading-text">等待教师直播...</div>
        <div class="loading-detail">{{
          store.isConnected
            ? '已连接到教师端，等待直播开始'
            : (store.disconnectReason || '正在尝试连接服务器')
        }}</div>
      </div>

      <div v-if="store.connecting" class="connecting-overlay">
        <div class="connecting-spinner" />
        <div class="connecting-text">正在连接...</div>
      </div>

      <transition name="fade">
        <div v-if="store.handRaised" class="hand-indicator">
          <span class="hand-icon">✋</span>
          <span class="hand-text">已举手</span>
        </div>
      </transition>

      <transition name="fade">
        <div v-if="store.showStatus" class="status-indicator">
          <span :class="['status-dot', store.isConnected ? 'online' : 'offline']" />
          <span class="status-text">{{ store.statusText }}</span>
        </div>
      </transition>
    </div>

    <transition name="slide-up">
      <FloatToolbar
        v-if="store.showFloatBar"
        :hand-raised="store.handRaised"
        :is-immersive="store.immersiveMode"
        @toggle-hand="signaling.toggleHand()"
        @toggle-fullscreen="toggleFullscreen"
        @reconnect="signaling.requestReconnect()"
        @exit="confirmExit"
        @open-settings="openSettings"
      />
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue';
import { useRouter } from 'vue-router';
import { useReceiverStore } from '../stores/receiverStore';
import { useReceiverSignaling } from '../composables/useReceiverSignaling';
import { useTouchInteraction } from '../composables/useTouchInteraction';
import { useImmersiveMode } from '../composables/useImmersiveMode';
import ForcedLivePlayer from '../components/ForcedLivePlayer.vue';
import FloatToolbar from '../components/FloatToolbar.vue';
import { ConfigPlugin, UdpDiscoveryPlugin, NotificationPlugin } from '../plugins/capacitor-plugins';

const router = useRouter();
const store = useReceiverStore();
const signaling = useReceiverSignaling();
const touch = useTouchInteraction();
const immersive = useImmersiveMode();

const videoContainer = ref<HTMLElement | null>(null);

let discoveryTimer: ReturnType<typeof setTimeout> | null = null;

onMounted(async () => {
  try {
    await loadConfig();
    immersive.enterImmersive();
    startAutoDiscovery();
    startConnection();
  } catch (e) {
    console.error('[接收端] 初始化失败:', e);
  }
});

onUnmounted(() => {
  signaling.cleanup();
  immersive.exitImmersive();
  if (discoveryTimer) {
    clearTimeout(discoveryTimer);
    discoveryTimer = null;
  }
});

async function loadConfig() {
  try {
    console.log('[配置] 开始加载...');
    const result = await ConfigPlugin.get({ key: 'receiver_config' });
    console.log('[配置] ConfigPlugin.get 返回:', JSON.stringify(result));
    if (result.value) {
      const config = JSON.parse(result.value);
      console.log('[配置] 解析成功:', JSON.stringify(config));
      store.updateConfig(config);
      store.isConfigLoaded = true;
    } else {
      console.log('[配置] 无保存的配置，使用默认值');
    }
  } catch (e) {
    console.warn('[配置] 加载失败:', e);
  }
}

function startAutoDiscovery() {
  console.log('[发现] auto_discover =', store.config.auto_discover);
  if (!store.config.auto_discover) return;

  try {
    UdpDiscoveryPlugin.addListener('server-discovered', (data: any) => {
      console.log(`[发现] 教师端: ${data.ip}:${data.port}`);
      store.updateConfig({
        discovered_server_ip: data.ip,
        discovered_server_port: data.port,
      });
      UdpDiscoveryPlugin.stopDiscovery();
      if (discoveryTimer) {
        clearTimeout(discoveryTimer);
        discoveryTimer = null;
      }
      if (!store.isConnected) {
        signaling.connectSignaling();
      }
    });

    UdpDiscoveryPlugin.startDiscovery();

    discoveryTimer = setTimeout(() => {
      try {
        UdpDiscoveryPlugin.stopDiscovery();
      } catch {}
      if (!store.isConnected) {
        console.log('[发现] 10秒超时，使用手动配置');
        store.setDisconnectReason('未自动发现，使用手动配置');
        signaling.connectSignaling();
      }
    }, 10000);
  } catch (e) {
    console.warn('[发现] 自动发现启动失败:', e);
    signaling.connectSignaling();
  }
}

function startConnection() {
  if (!store.config.auto_discover) {
    signaling.connectSignaling();
  }
}

function onContainerTap() {
  touch.onContainerTap();
}

function onTouchStart(e: TouchEvent) {
  touch.onTouchStart(e);
}

function onTouchMove(e: TouchEvent) {
  touch.onTouchMove(e);
}

function onVideoPlaying() {
  store.setConnected(true);
  store.resetReconnectAttempts();
  signaling.showStatusTemporarily();
}

function onVideoError() {
  console.error('[视频] 播放错误');
  store.setDisconnectReason('直播流不可用，正在重连...');
}

function toggleFullscreen() {
  immersive.toggleImmersive();
}

function openSettings() {
  router.push('/receiver-settings');
}

function confirmExit() {
  if (confirm('确认退出？')) {
    signaling.cleanup();
    immersive.exitImmersive();
    NotificationPlugin.hideNotification();
    window.close();
  }
}
</script>

<style scoped>
.receiver-view {
  width: 100%;
  height: 100%;
  background: var(--oem-app-bg, #05070C);
  position: relative;
  overflow: hidden;
}

.video-container {
  width: 100%;
  height: 100%;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--oem-canvas-bg, #060A10);
}

.disconnected-overlay,
.connecting-overlay {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
}

.loading-spinner,
.connecting-spinner {
  width: 48px;
  height: 48px;
  border: 4px solid var(--oem-border, #1B2432);
  border-top-color: var(--oem-primary, #3B82F6);
  border-radius: 50%;
  animation: spin 1s linear infinite;
  margin-bottom: 16px;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.loading-text,
.connecting-text {
  font-size: 18px;
  margin-bottom: 8px;
}

.loading-detail {
  font-size: 14px;
  color: var(--oem-text-dim, #7D8DA1);
}

.hand-indicator {
  position: absolute;
  top: 20px;
  left: 20px;
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-border, #1B2432);
  padding: 8px 16px;
  border-radius: 20px;
  color: var(--oem-text, #D6DFE9);
  font-size: 16px;
}

.hand-icon {
  font-size: 24px;
}

.status-indicator {
  position: absolute;
  top: 20px;
  right: 20px;
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-border, #1B2432);
  padding: 6px 12px;
  border-radius: 16px;
  color: var(--oem-text, #D6DFE9);
  font-size: 14px;
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.status-dot.online {
  background: #4caf50;
}

.status-dot.offline {
  background: #f44336;
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.3s;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

.slide-up-enter-active,
.slide-up-leave-active {
  transition: transform 0.3s ease, opacity 0.3s ease;
}

.slide-up-enter-from,
.slide-up-leave-to {
  transform: translateY(100%);
  opacity: 0;
}
</style>
