<template>
  <div
    class="receiver-view"
    :class="{ 'disconnected': !isConnected }"
  >
    <!-- 全屏直播画面 -->
    <div
      ref="videoContainer"
      class="video-container"
      @click="onContainerClick"
      @touchstart="onTouchStart"
      @touchmove="onTouchMove"
    >
      <video
        ref="videoRef"
        class="video-element"
        autoplay
        muted
        playsinline
        @error="onVideoError"
        @waiting="onVideoWaiting"
        @playing="onVideoPlaying"
      />

      <!-- 举手状态指示器（举手时显示在左上角） -->
      <transition name="fade">
        <div
          v-if="handRaised"
          class="hand-indicator"
        >
          <span class="hand-icon">✋</span>
          <span class="hand-text">已举手</span>
        </div>
      </transition>

      <!-- 画面分配指示器（右上角，教师分配画面时显示） -->
      <transition name="fade">
        <div
          v-if="assignedSources.length > 0"
          class="assignment-indicator"
        >
          <span class="assignment-icon">📺</span>
          <span class="assignment-text">
            {{ assignmentMode === 'source' ? `指定画面: ${assignedSources.join(', ')}` : '合成画面' }}
          </span>
        </div>
      </transition>

      <!-- 连接状态指示器（左上角，几秒后淡出） -->
      <transition name="fade">
        <div
          v-if="showStatus"
          class="status-indicator"
        >
          <span :class="['status-dot', isConnected ? 'online' : 'offline']" />
          <span class="status-text">{{ statusText }}</span>
        </div>
      </transition>

      <!-- 未连接时的加载动画 -->
      <div
        v-if="!isConnected && !connecting"
        class="disconnected-overlay"
      >
        <div class="loading-spinner" />
        <div class="loading-text">
          等待教师直播...
        </div>
        <div class="loading-detail">
          {{ disconnectReason || '正在尝试连接服务器' }}
        </div>
      </div>

      <!-- 连接中动画 -->
      <div
        v-if="connecting"
        class="connecting-overlay"
      >
        <div class="connecting-spinner" />
        <div class="connecting-text">
          正在连接...
        </div>
      </div>
    </div>

    <!-- 浮动操作按钮栏（点击画面时出现） -->
    <transition name="slide-up">
      <div
        v-if="showFloatBar"
        class="float-toolbar"
        @click.stop
      >
        <!-- 举手按钮（最突出） -->
        <button
          class="float-btn float-btn--primary"
          :class="{ active: handRaised }"
          title="举手 (H)"
          @click="toggleHand"
        >
          <span class="float-btn-icon">✋</span>
          <span class="float-btn-label">{{ handRaised ? '已举手' : '举手' }}</span>
        </button>

        <!-- 功能按钮组 -->
        <div class="float-btn-group">
          <button
            class="float-btn float-btn--secondary"
            :class="{ active: remoteDesktopActive }"
            title="远程桌面"
            @click="toggleRemoteDesktop"
          >
            <span class="float-btn-icon">🖥️</span>
            <span class="float-btn-label">桌面</span>
          </button>

          <button
            class="float-btn float-btn--secondary"
            :class="{ active: cameraActive }"
            title="摄像头"
            @click="toggleCamera"
          >
            <span class="float-btn-icon">📷</span>
            <span class="float-btn-label">摄像头</span>
          </button>

          <button
            class="float-btn float-btn--secondary"
            :class="{ active: audioActive }"
            title="音频"
            @click="toggleAudio"
          >
            <span class="float-btn-icon">🔊</span>
            <span class="float-btn-label">音频</span>
          </button>

          <button
            class="float-btn float-btn--secondary"
            title="全屏 (F11)"
            @click="toggleFullscreen"
          >
            <span class="float-btn-icon">⛶</span>
            <span class="float-btn-label">全屏</span>
          </button>

          <button
            class="float-btn float-btn--secondary"
            title="重新连接"
            @click="requestReconnect"
          >
            <span class="float-btn-icon">↻</span>
            <span class="float-btn-label">重连</span>
          </button>

          <button
            class="float-btn float-btn--danger"
            title="退出"
            @click="confirmExit"
          >
            <span class="float-btn-icon">✕</span>
            <span class="float-btn-label">退出</span>
          </button>
        </div>
      </div>
    </transition>

    <!-- 隐藏的ForcedLivePlayer用于强制接管直播 -->
    <forced-live-player
      v-if="showForcedLive"
      :teacher-url="liveUrl"
      :flv-url="liveFlvUrl"
      :ws-flv-url="liveWsFlvUrl"
      :webrtc-url="liveWebrtcUrl"
      :mjpeg-url="liveMjpegUrl"
      :live-mode="liveMode"
      :teacher-name="teacherInfo.name"
      :live-title="liveTitle"
      @connected="onLiveConnected"
      @disconnected="onLiveDisconnected"
    />
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, onUnmounted, computed } from 'vue';
import ForcedLivePlayer from '../components/ForcedLivePlayer.vue';

// ==================== 状态 ====================
const videoRef = ref(null);
const videoContainer = ref(null);
const isConnected = ref(false);
const connecting = ref(false);
const showForcedLive = ref(false);
const showStatus = ref(false);
const disconnectReason = ref('');

// 浮动按钮栏状态
const showFloatBar = ref(false);
let floatBarTimer = null;
const FLOAT_BAR_HIDE_DELAY = 3000; // 3秒后自动隐藏

// 连接配置（从Tauri后端获取，字段名与后端 ReceiverConfig 对齐）
const config = reactive({
  server_ip: window.location.hostname || '127.0.0.1',
  server_port: 8080,
  receiver_id: 'R001',
  auto_start: false,
  allow_remote_desktop: false,
  show_camera_on_start: false,
  hardware_decode: 'auto',
  hardware_encode: 'auto',
  auto_discover: true,
  discovered_server_ip: null,
  discovered_server_port: null,
});

// 直播URL
const liveUrl = ref('');
const liveFlvUrl = ref('');
const liveWsFlvUrl = ref('');
const liveWebrtcUrl = ref('');
const liveMjpegUrl = ref('');
const liveMode = ref('');
const liveTitle = ref('');
const teacherInfo = reactive({ name: '', id: '' });

// 状态显示计时器
let statusTimer = null;
let reconnectTimer = null;
let reconnectAttempts = 0;
const MAX_RECONNECT_ATTEMPTS = 10;
const RECONNECT_INTERVAL = 5000;

// ==================== 计算属性 ====================
const statusText = computed(() => {
  if (connecting.value) {return '连接中...';}
  return isConnected.value ? '已连接' : '未连接';
});

// ==================== 视频事件 ====================
const onVideoError = (e) => {
  console.warn('[ReceiverView] 视频错误:', e);
  isConnected.value = false;
  disconnectReason.value = '视频流中断';
  scheduleReconnect();
};

const onVideoWaiting = () => {
  console.log('[ReceiverView] 视频缓冲中...');
};

const onVideoPlaying = () => {
  console.log('[ReceiverView] 视频开始播放');
  isConnected.value = true;
  showStatusBriefly('已连接');
  reconnectAttempts = 0;
};

// ==================== 浮动按钮栏交互 ====================
const onContainerClick = () => {
  showFloatBar.value = !showFloatBar.value;
  if (showFloatBar.value) {
    startFloatBarTimer();
  } else {
    clearFloatBarTimer();
  }
};

// 触摸支持
let touchStartY = 0;
const TOUCH_THRESHOLD = 10;

const onTouchStart = (e) => {
  touchStartY = e.touches[0].clientY;
};

const onTouchMove = (e) => {
  // 忽略轻微滑动，避免误触发
  const deltaY = Math.abs(e.touches[0].clientY - touchStartY);
  if (deltaY > TOUCH_THRESHOLD) {
    // 滑动时隐藏按钮栏
    hideFloatBar();
  }
};

const startFloatBarTimer = () => {
  clearFloatBarTimer();
  floatBarTimer = setTimeout(() => {
    showFloatBar.value = false;
  }, FLOAT_BAR_HIDE_DELAY);
};

const clearFloatBarTimer = () => {
  if (floatBarTimer) {
    clearTimeout(floatBarTimer);
    floatBarTimer = null;
  }
};

const hideFloatBar = () => {
  showFloatBar.value = false;
  clearFloatBarTimer();
};

// ==================== 连接管理 ====================
const loadConfig = async () => {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const saved = await invoke('get_receiver_config');
      if (saved) {
        Object.assign(config, saved);
      }
    }
  } catch (e) {
    console.warn('[ReceiverView] 加载配置失败:', e);
  }
};

// ==================== 自动发现 ====================
let discoveryTimeout = null;
const isDiscovering = ref(false);

const startDiscovery = async () => {
  if (isDiscovering.value) {return;}
  isDiscovering.value = true;

  console.log('[ReceiverView] 启动自动发现...');

  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const { listen } = await import('@tauri-apps/api/event');

      // 启动后台 UDP 监听
      await invoke('start_auto_discovery');

      let discoveryUnlisten = null;
      let resolved = false;

      // 监听发现事件
      discoveryUnlisten = await listen('server-discovered', (event) => {
        const data = event.payload;
        if (data && data.ip && !resolved) {
          resolved = true;
          console.log(`[ReceiverView] 自动发现教师端: ${data.ip}:${data.port}`);
          // 更新配置
          config.server_ip = data.ip;
          config.server_port = data.port || 8080;
          config.discovered_server_ip = data.ip;
          config.discovered_server_port = data.port || 8080;
          // 停止发现
          invoke('stop_auto_discovery').catch(() => {});
          if (discoveryUnlisten) {discoveryUnlisten();}
          // 清除超时
          if (discoveryTimeout) {
            clearTimeout(discoveryTimeout);
            discoveryTimeout = null;
          }
          isDiscovering.value = false;
          showStatusBriefly(`发现教师端: ${data.ip}`);
          connect();
        }
      });

      // 10 秒后超时回退到手动配置
      discoveryTimeout = setTimeout(() => {
        if (!resolved) {
          resolved = true;
          console.log('[ReceiverView] 自动发现超时，回退到手动配置');
          isDiscovering.value = false;
          invoke('stop_auto_discovery').catch(() => {});
          if (discoveryUnlisten) {discoveryUnlisten();}
          showStatusBriefly('未自动发现，使用手动配置');
          connect();
        }
      }, 10000);
    } else {
      isDiscovering.value = false;
      connect();
    }
  } catch (e) {
    console.warn('[ReceiverView] 自动发现失败:', e);
    isDiscovering.value = false;
    connect();
  }
};

const connect = async () => {
  if (connecting.value || isConnected.value) {return;}
  connecting.value = true;

  try {
    // 🎯 通过 Tauri 事件监听直播流信息（替代不存在的 /api/live/status 路由）
    const { listen } = await import('@tauri-apps/api/event');
    let streamInfo = null;

    // 等待教师端广播流信息（超时 3 秒）
    const unlisten = await listen('live-stream-started', (event) => {
      streamInfo = event.payload.streamInfo;
      console.log('[ReceiverView] 接收到直播流信息:', streamInfo);
    });

    // 超时后自动取消监听
    setTimeout(() => { unlisten(); }, 3000);

    isConnected.value = true;
    showForcedLive.value = true;
    liveUrl.value = `ws://${config.server_ip}:${config.server_port}/live`;

    if (streamInfo) {
      const mode = streamInfo.mode || '';
      liveMode.value = mode;
      liveFlvUrl.value = streamInfo.flv_url || '';
      liveWsFlvUrl.value = streamInfo.ws_flv_url || '';
      liveWebrtcUrl.value = streamInfo.webrtc_url || '';
      liveMjpegUrl.value = streamInfo.mjpeg_url || '';

      if (mode === 'tcp' && streamInfo.teacher_ip && streamInfo.port) {
        liveMjpegUrl.value = `http://${streamInfo.teacher_ip}:${streamInfo.port}/live/canvas.mjpeg`;
      }
    } else {
      const zlmPort = 80;
      liveFlvUrl.value = `http://${config.server_ip}:${zlmPort}/live/canvas.live.flv`;
      liveWsFlvUrl.value = `ws://${config.server_ip}:${zlmPort}/live/canvas.live.flv`;
      liveWebrtcUrl.value = `http://${config.server_ip}:${zlmPort}/index/api/webrtc?app=live&stream=canvas&type=play`;
    }

    liveTitle.value = '教师直播';
    teacherInfo.name = '教师';
    teacherInfo.id = 'T001';

    showStatusBriefly('已连接');
    reconnectAttempts = 0;

    // 通知后端显示窗口（有直播画面时）
    await showWindow();

    // 启动信令连接
    connectSignaling();
  } catch (error) {
    console.error('[ReceiverView] 连接失败:', error);
    isConnected.value = false;
    disconnectReason.value = '连接失败';
    scheduleReconnect();
  } finally {
    connecting.value = false;
  }
};

const disconnect = async () => {
  isConnected.value = false;
  showForcedLive.value = false;
  disconnectSignaling();

  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }

  // 断开时隐藏窗口到托盘
  await hideWindow();
};

const scheduleReconnect = () => {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
  }

  reconnectAttempts++;
  if (reconnectAttempts > MAX_RECONNECT_ATTEMPTS) {
    disconnectReason.value = '连接次数过多，已停止重试';
    return;
  }

  reconnectTimer = setTimeout(() => {
    console.log(`[ReceiverView] 第${reconnectAttempts}次重连...`);
    disconnectReason.value = `第${reconnectAttempts}次重连...`;
    connect();
  }, RECONNECT_INTERVAL);
};

const requestReconnect = () => {
  reconnectAttempts = 0;
  disconnect();
  setTimeout(() => connect(), 500);
  showStatusBriefly('正在重连...');
};

// ==================== 信令服务器 ====================
let signalingWs = null;
let heartbeatTimer = null;

// 能力状态
const remoteDesktopActive = ref(false);
const cameraActive = ref(false);
const audioActive = ref(false);

// 画面分配状态
const assignedSources = ref([]);
const assignmentMode = ref('canvas');

const capabilities = computed(() => ({
  camera: true,
  remoteDesktop: config.allow_remote_desktop !== false,
  audio: true,
  handRaise: true
}));

const connectSignaling = () => {
  if (signalingWs) {return;}

  try {
    const wsUrl = `ws://${config.server_ip}:${config.server_port}/ws`;
    signalingWs = new WebSocket(wsUrl);

    signalingWs.onopen = () => {
      console.log('[ReceiverView] 信令已连接');

      // 发送注册消息
      signalingWs.send(JSON.stringify({
        type: 'register',
        receiverId: config.receiver_id,
        name: `接收端-${config.receiver_id}`,
        capabilities: capabilities.value,
        timestamp: Date.now()
      }));

      // 上报当前能力状态
      reportCapability();

      // 启动心跳
      startHeartbeat();
    };

    signalingWs.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data);

        if (data.type === 'live_stream_started' && data.streamInfo) {
          const mode = data.mode || data.streamInfo.mode || '';
          console.log('[H264] 收到直播开始广播: mode=' + mode, 'teacher_ip=' + data.streamInfo.teacher_ip, 'port=' + data.streamInfo.port, 'tcp_url=' + data.streamInfo.tcp_url);
          liveMode.value = mode;
          liveFlvUrl.value = data.streamInfo.flv_url || '';
          liveWsFlvUrl.value = data.streamInfo.ws_flv_url || '';
          liveWebrtcUrl.value = data.streamInfo.webrtc_url || '';
          liveMjpegUrl.value = data.streamInfo.mjpeg_url || '';

          if (mode === 'h264_tcp' && data.streamInfo.teacher_ip && data.streamInfo.port) {
            startH264TcpClient(data.streamInfo.teacher_ip, data.streamInfo.port);
          } else if (mode === 'tcp' && data.streamInfo.teacher_ip && data.streamInfo.port) {
            liveMjpegUrl.value = `http://${data.streamInfo.teacher_ip}:${data.streamInfo.port}/live/canvas.mjpeg`;
          }

          if (!showForcedLive.value && isConnected.value) {
            showForcedLive.value = true;
          }
          showStatusBriefly('直播开始');
        } else if (data.type === 'live_stream_stopped') {
          stopH264TcpClient();
          showForcedLive.value = false;
          isConnected.value = false;
          disconnectReason.value = '直播已停止';
          hideWindow();
          scheduleReconnect();
        } else if (data.type === 'live_stream_updated' && data.streamInfo) {
          liveFlvUrl.value = data.streamInfo.flv_url || liveFlvUrl.value;
          liveWsFlvUrl.value = data.streamInfo.ws_flv_url || liveWsFlvUrl.value;
          showStatusBriefly('直播更新');
        } else if (data.type === 'capability-change') {
          // 教师端要求开启/关闭某个能力
          handleCapabilityChange(data.capability, data.enabled);
        } else if (data.type === 'pong') {
          // 心跳响应，无需处理
        } else if (data.type === 'network-quality-request') {
          // 教师端请求网络质量报告
          signalingWs.send(JSON.stringify({
            type: 'network-quality',
            quality: getNetworkQuality(),
            receiverId: config.receiver_id,
            timestamp: Date.now()
          }));
        } else if (data.type === 'source-assignment') {
          handleSourceAssignment(data);
        }
      } catch (e) {
        // ignore
      }
    };

    signalingWs.onerror = (err) => {
      console.warn('[ReceiverView] 信令错误');
    };

    signalingWs.onclose = () => {
      signalingWs = null;
      stopHeartbeat();
      // 停止所有推流
      stopAllPushStreams();
    };
  } catch (err) {
    console.warn('[ReceiverView] 信令连接异常:', err);
  }
};

const disconnectSignaling = () => {
  stopHeartbeat();
  stopAllPushStreams();
  if (signalingWs) {
    try {
      signalingWs.close();
    } catch {}
    signalingWs = null;
  }
};

// ==================== 心跳 ====================
const startHeartbeat = () => {
  stopHeartbeat();
  heartbeatTimer = setInterval(() => {
    if (signalingWs && signalingWs.readyState === WebSocket.OPEN) {
      signalingWs.send(JSON.stringify({
        type: 'ping',
        receiverId: config.receiver_id,
        timestamp: Date.now()
      }));
    }
  }, 30000);
};

const stopHeartbeat = () => {
  if (heartbeatTimer) {
    clearInterval(heartbeatTimer);
    heartbeatTimer = null;
  }
};

// ==================== 能力控制 ====================
const reportCapability = () => {
  if (signalingWs && signalingWs.readyState === WebSocket.OPEN) {
    signalingWs.send(JSON.stringify({
      type: 'capability-report',
      receiverId: config.receiver_id,
      cameraEnabled: cameraActive.value,
      remoteDesktopEnabled: remoteDesktopActive.value,
      audioEnabled: audioActive.value,
      handRaised: handRaised.value,
      timestamp: Date.now()
    }));
  }
};

const handleCapabilityChange = (capability, enabled) => {
  switch (capability) {
    case 'remoteDesktop':
      if (enabled && !remoteDesktopActive.value) {
        startRemoteDesktop();
      } else if (!enabled && remoteDesktopActive.value) {
        stopRemoteDesktop();
      }
      break;
    case 'camera':
      if (enabled && !cameraActive.value) {
        startCamera();
      } else if (!enabled && cameraActive.value) {
        stopCamera();
      }
      break;
    case 'audio':
      if (enabled && !audioActive.value) {
        startAudio();
      } else if (!enabled && audioActive.value) {
        stopAudio();
      }
      break;
  }
  reportCapability();
  showStatusBriefly(`${capability === 'remoteDesktop' ? '远程桌面' : capability === 'camera' ? '摄像头' : '音频'} ${enabled ? '已开启' : '已关闭'}`);
};

const handleSourceAssignment = (data) => {
  const { sourceId, sourceIds, action } = data;

  if (action === 'assign' && sourceId) {
    if (!assignedSources.value.includes(sourceId)) {
      assignedSources.value.push(sourceId);
    }
    assignmentMode.value = 'source';
    showStatusBriefly(`已分配画面: ${sourceId}`);
    console.log('[ReceiverView] 画面分配 - 指定:', sourceId);
  } else if (action === 'batch-assign' && Array.isArray(sourceIds)) {
    assignedSources.value = [...new Set([...assignedSources.value, ...sourceIds])];
    assignmentMode.value = 'source';
    showStatusBriefly(`已分配 ${sourceIds.length} 个画面`);
    console.log('[ReceiverView] 画面分配 - 批量:', sourceIds);
  } else if (action === 'unassign' && sourceId) {
    assignedSources.value = assignedSources.value.filter(s => s !== sourceId);
    if (assignedSources.value.length === 0) {
      assignmentMode.value = 'canvas';
    }
    showStatusBriefly(`已取消画面: ${sourceId}`);
    console.log('[ReceiverView] 画面分配 - 取消:', sourceId);
  }

  if (assignedSources.value.length === 0) {
    assignmentMode.value = 'canvas';
    showStatusBriefly('恢复合成画面');
  }
};

const getNetworkQuality = () => {
  // 简单判断：信令连接存活即为 good
  if (signalingWs && signalingWs.readyState === WebSocket.OPEN) {return 'good';}
  return 'offline';
};

// ==================== 推流管理 ====================
// 远程桌面推流
let desktopStream = null;
let desktopWs = null;
let desktopCanvas = null;
let desktopCtx = null;
let desktopTimer = null;

const startRemoteDesktop = async () => {
  if (remoteDesktopActive.value) {return;}
  try {
    // 获取屏幕画面流
    if (navigator.mediaDevices && navigator.mediaDevices.getDisplayMedia) {
      desktopStream = await navigator.mediaDevices.getDisplayMedia({
        video: { frameRate: 15, width: { ideal: 1280 }, height: { ideal: 720 } },
        audio: false
      });
    } else if (window.__TAURI__) {
      // Tauri 环境下使用 canvas 截屏（降级方案）
      desktopCanvas = document.createElement('canvas');
      desktopCanvas.width = 1280;
      desktopCanvas.height = 720;
      desktopCtx = desktopCanvas.getContext('2d');
    } else {
      showStatusBriefly('当前环境不支持远程桌面');
      return;
    }

    // 连接推流 WebSocket
    const pushUrl = `ws://${config.server_ip}:8080/remote/${config.receiver_id}`;
    desktopWs = new WebSocket(pushUrl);
    desktopWs.binaryType = 'arraybuffer';

    desktopWs.onopen = () => {
      remoteDesktopActive.value = true;
      reportCapability();
      startDesktopCapture();
      console.log('[ReceiverView] 远程桌面推流已启动');
    };

    desktopWs.onclose = () => {
      stopRemoteDesktop();
    };

    desktopWs.onerror = () => {
      console.warn('[ReceiverView] 远程桌面推流连接失败');
      stopRemoteDesktop();
    };
  } catch (e) {
    console.warn('[ReceiverView] 启动远程桌面失败:', e);
    showStatusBriefly('远程桌面启动失败');
  }
};

const startDesktopCapture = () => {
  if (desktopTimer) {clearInterval(desktopTimer);}
  const video = document.createElement('video');
  if (desktopStream) {
    video.srcObject = desktopStream;
    video.play();
  }

  desktopCanvas = desktopCanvas || document.createElement('canvas');
  desktopCanvas.width = 1280;
  desktopCanvas.height = 720;
  desktopCtx = desktopCanvas.getContext('2d');

  desktopTimer = setInterval(async () => {
    if (!desktopWs || desktopWs.readyState !== WebSocket.OPEN) {return;}
    try {
      if (desktopStream && video.readyState >= 2) {
        desktopCtx.drawImage(video, 0, 0, 1280, 720);
      } else {
        // 降级：填充黑色
        desktopCtx.fillStyle = '#1a1a2e';
        desktopCtx.fillRect(0, 0, 1280, 720);
        desktopCtx.fillStyle = '#666';
        desktopCtx.font = '24px sans-serif';
        desktopCtx.textAlign = 'center';
        desktopCtx.fillText('远程桌面', 640, 360);
      }
      const blob = await new Promise(r => desktopCanvas.toBlob(r, 'image/jpeg', 0.7));
      if (blob && desktopWs.readyState === WebSocket.OPEN) {
        desktopWs.send(blob);
      }
    } catch {}
  }, 67); // ~15fps
};

const stopRemoteDesktop = () => {
  if (desktopTimer) { clearInterval(desktopTimer); desktopTimer = null; }
  if (desktopStream) {
    desktopStream.getTracks().forEach(t => t.stop());
    desktopStream = null;
  }
  if (desktopWs) { try { desktopWs.close() } catch {}; desktopWs = null; }
  desktopCanvas = null;
  desktopCtx = null;
  if (remoteDesktopActive.value) {
    remoteDesktopActive.value = false;
    reportCapability();
  }
};

// 摄像头推流
let cameraStream = null;
let cameraWs = null;
let cameraCanvas = null;
let cameraCtx = null;
let cameraTimer = null;

const startCamera = async () => {
  if (cameraActive.value) {return;}
  try {
    cameraStream = await navigator.mediaDevices.getUserMedia({
      video: { width: { ideal: 640 }, height: { ideal: 480 }, frameRate: 15 },
      audio: false
    });

    const pushUrl = `ws://${config.server_ip}:8080/remote/${config.receiver_id}-camera`;
    cameraWs = new WebSocket(pushUrl);
    cameraWs.binaryType = 'arraybuffer';

    cameraWs.onopen = () => {
      cameraActive.value = true;
      reportCapability();
      startCameraCapture();
      console.log('[ReceiverView] 摄像头推流已启动');
    };

    cameraWs.onclose = () => stopCamera();
    cameraWs.onerror = () => stopCamera();
  } catch (e) {
    console.warn('[ReceiverView] 启动摄像头失败:', e);
    showStatusBriefly('摄像头启动失败');
  }
};

const startCameraCapture = () => {
  if (cameraTimer) {clearInterval(cameraTimer);}
  const video = document.createElement('video');
  video.srcObject = cameraStream;
  video.play();

  cameraCanvas = document.createElement('canvas');
  cameraCanvas.width = 640;
  cameraCanvas.height = 480;
  cameraCtx = cameraCanvas.getContext('2d');

  cameraTimer = setInterval(async () => {
    if (!cameraWs || cameraWs.readyState !== WebSocket.OPEN) {return;}
    try {
      if (video.readyState >= 2) {
        cameraCtx.drawImage(video, 0, 0, 640, 480);
        const blob = await new Promise(r => cameraCanvas.toBlob(r, 'image/jpeg', 0.7));
        if (blob && cameraWs.readyState === WebSocket.OPEN) {
          cameraWs.send(blob);
        }
      }
    } catch {}
  }, 67);
};

const stopCamera = () => {
  if (cameraTimer) { clearInterval(cameraTimer); cameraTimer = null; }
  if (cameraStream) {
    cameraStream.getTracks().forEach(t => t.stop());
    cameraStream = null;
  }
  if (cameraWs) { try { cameraWs.close() } catch {}; cameraWs = null; }
  cameraCanvas = null;
  cameraCtx = null;
  if (cameraActive.value) {
    cameraActive.value = false;
    reportCapability();
  }
};

// 音频推流
let audioStream = null;
let audioWs = null;
let audioContext = null;
let audioProcessor = null;

const startAudio = async () => {
  if (audioActive.value) {return;}
  try {
    audioStream = await navigator.mediaDevices.getUserMedia({
      audio: { echoCancellation: true, noiseSuppression: true },
      video: false
    });

    const pushUrl = `ws://${config.server_ip}:8080/remote/${config.receiver_id}-audio`;
    audioWs = new WebSocket(pushUrl);
    audioWs.binaryType = 'arraybuffer';

    audioWs.onopen = () => {
      audioActive.value = true;
      reportCapability();
      startAudioProcessing();
      console.log('[ReceiverView] 音频推流已启动');
    };

    audioWs.onclose = () => stopAudio();
    audioWs.onerror = () => stopAudio();
  } catch (e) {
    console.warn('[ReceiverView] 启动音频失败:', e);
    showStatusBriefly('音频启动失败');
  }
};

const startAudioProcessing = () => {
  audioContext = new (window.AudioContext || window.webkitAudioContext)();
  const source = audioContext.createMediaStreamSource(audioStream);
  // 使用低采样率减少带宽
  const processor = audioContext.createScriptProcessor(4096, 1, 1);

  processor.onaudioprocess = (e) => {
    if (!audioWs || audioWs.readyState !== WebSocket.OPEN) {return;}
    const data = e.inputBuffer.getChannelData(0);
    // 转为 16bit PCM
    const pcm = new Int16Array(data.length);
    for (let i = 0; i < data.length; i++) {
      pcm[i] = Math.max(-32768, Math.min(32767, data[i] * 32767));
    }
    audioWs.send(pcm.buffer);
  };

  source.connect(processor);
  processor.connect(audioContext.destination);
  audioProcessor = processor;
};

const stopAudio = () => {
  if (audioProcessor) { try { audioProcessor.disconnect() } catch {}; audioProcessor = null; }
  if (audioContext) { try { audioContext.close() } catch {}; audioContext = null; }
  if (audioStream) {
    audioStream.getTracks().forEach(t => t.stop());
    audioStream = null;
  }
  if (audioWs) { try { audioWs.close() } catch {}; audioWs = null; }
  if (audioActive.value) {
    audioActive.value = false;
    reportCapability();
  }
};

const stopAllPushStreams = () => {
  stopRemoteDesktop();
  stopCamera();
  stopAudio();
};

// ==================== 状态显示 ====================
const showStatusBriefly = (text) => {
  showStatus.value = true;
  if (statusTimer) {
    clearTimeout(statusTimer);
  }
  statusTimer = setTimeout(() => {
    showStatus.value = false;
  }, 3000);
};

// ==================== 窗口显示/隐藏控制 ====================
const showWindow = async () => {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('show_receiver');
      console.log('[ReceiverView] 窗口已显示并置顶');
    }
  } catch (e) {
    console.warn('[ReceiverView] 显示窗口失败:', e);
  }
};

const hideWindow = async () => {
  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('hide_receiver');
      console.log('[ReceiverView] 窗口已隐藏到托盘');
    }
  } catch (e) {
    console.warn('[ReceiverView] 隐藏窗口失败:', e);
  }
};

// ==================== 强制直播回调 ====================
const onLiveConnected = async () => {
  isConnected.value = true;
  showStatusBriefly('已连接');
  // 直播连接成功时显示窗口
  await showWindow();
};

const onLiveDisconnected = () => {
  isConnected.value = false;
  disconnectReason.value = '直播断开';
  showForcedLive.value = false;
  scheduleReconnect();
};

// ==================== 举手功能 ====================
const handRaised = ref(false);
let handTimer = null;

const toggleHand = () => {
  handRaised.value = !handRaised.value;

  // 通过信令服务器发送举手状态
  if (signalingWs && signalingWs.readyState === WebSocket.OPEN) {
    signalingWs.send(JSON.stringify({
      type: 'hand_raise',
      raised: handRaised.value,
      receiverId: config.receiver_id,
      timestamp: Date.now()
    }));
  }

  // 显示举手状态提示
  if (handRaised.value) {
    showStatus.value = true;
    if (handTimer) {clearTimeout(handTimer);}
    handTimer = setTimeout(() => {
      showStatus.value = false;
    }, 2000);
  }

  showStatusBriefly(handRaised.value ? '已举手' : '取消举手');

  // 操作后刷新浮动栏计时器
  if (showFloatBar.value) {
    startFloatBarTimer();
  }
};

// ==================== 远程桌面/摄像头/音频切换 ====================
const toggleRemoteDesktop = () => {
  if (remoteDesktopActive.value) {
    stopRemoteDesktop();
  } else {
    startRemoteDesktop();
  }
  if (showFloatBar.value) {startFloatBarTimer();}
};

const toggleCamera = () => {
  if (cameraActive.value) {
    stopCamera();
  } else {
    startCamera();
  }
  if (showFloatBar.value) {startFloatBarTimer();}
};

const toggleAudio = () => {
  if (audioActive.value) {
    stopAudio();
  } else {
    startAudio();
  }
  if (showFloatBar.value) {startFloatBarTimer();}
};

// ==================== 全屏功能 ====================
const toggleFullscreen = () => {
  if (!document.fullscreenElement) {
    videoContainer.value?.requestFullscreen();
  } else {
    document.exitFullscreen();
  }

  // 操作后刷新浮动栏计时器
  if (showFloatBar.value) {
    startFloatBarTimer();
  }
};

// ==================== 退出功能 ====================
const confirmExit = async () => {
  if (window.__TAURI__) {
    const { confirm } = await import('@tauri-apps/plugin-dialog');
    const confirmed = await confirm('确定要退出接收端吗？', {
      title: '退出确认',
      kind: 'warning'
    });
    if (confirmed) {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('receiver_exit');
    }
  } else if (confirm('确定要退出接收端吗？')) {
      window.close();
    }
};

// ==================== 键盘快捷键 ====================
const onKeyDown = (e) => {
  // F11 切换全屏
  if (e.key === 'F11') {
    e.preventDefault();
    toggleFullscreen();
  }
  // ESC 退出全屏或隐藏按钮栏
  if (e.key === 'Escape') {
    if (document.fullscreenElement) {
      document.exitFullscreen();
    } else if (showFloatBar.value) {
      hideFloatBar();
    }
  }
  // H 键举手
  if (e.key === 'h' || e.key === 'H') {
    toggleHand();
  }
  // R 键重连
  if (e.key === 'r' || e.key === 'R') {
    requestReconnect();
  }
  // Space 键显示/隐藏浮动栏
  if (e.key === ' ' || e.key === 'Space') {
    e.preventDefault();
    onContainerClick();
  }
};

// ==================== 生命周期 ====================
onMounted(async () => {
  // 加载配置
  await loadConfig();

  // 优先自动发现教师端，失败后回退到手动配置
  if (config.auto_discover !== false) {
    await startDiscovery();
  } else {
    connect();
  }

  // 监听键盘
  document.addEventListener('keydown', onKeyDown);

  // 监听后端消息
  if (window.__TAURI__) {
    const { listen } = await import('@tauri-apps/api/event');

    // 监听后端发送的重新连接指令
    listen('receiver-reconnect', () => {
      requestReconnect();
    });

    // 监听配置变更
    listen('receiver-config-changed', async () => {
      await loadConfig();
      disconnect();
      setTimeout(() => connect(), 500);
    });

    // 监听举手信号
    listen('receiver-hand-raise', () => {
      if (!handRaised.value) {
        toggleHand();
      }
    });
  }
});

// ==================== H.264 TCP 客户端 ====================
let h264Decoder = null;
let h264Canvas = null;
let h264Img = null;
let h264Unlisten = null;
const h264KeyFramePending = true;

async function startH264TcpClient(host, port) {
  console.log('[H264] 启动 TCP 客户端:', host, port);
  stopH264TcpClient();

  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const { listen } = await import('@tauri-apps/api/event');

    // 创建 canvas 和 img 用于渲染
    const videoContainer = document.querySelector('.video-element');
    if (videoContainer) {
      h264Canvas = document.createElement('canvas');
      h264Img = document.createElement('img');
      h264Img.style.cssText = 'width:100%;height:100%;object-fit:contain;position:absolute;top:0;left:0;';
      videoContainer.appendChild(h264Img);
    }

    // 初始化 WebCodecs 解码器
    console.log('[H264] WebCodecs 检查: VideoDecoder ' + ('VideoDecoder' in window ? '可用' : '不可用') + ', isConfigSupported=' + (typeof VideoDecoder?.isConfigSupported === 'function' ? 'yes' : 'no'));
    if ('VideoDecoder' in window) {
      h264Decoder = new VideoDecoder({
        output: (frame) => {
          if (h264Canvas && h264Img) {
            if (h264Canvas.width !== frame.width) {h264Canvas.width = frame.width;}
            if (h264Canvas.height !== frame.height) {h264Canvas.height = frame.height;}
            h264Canvas.getContext('2d').drawImage(frame, 0, 0);
            h264Canvas.toBlob((blob) => {
              if (blob && h264Img) {
                h264Img.src = URL.createObjectURL(blob);
              }
            }, 'image/jpeg', 0.7);
          }
          decodedCount++;
          if (decodedCount === 1) {
            console.log('[H264] 解码输出首帧:', frame.displayWidth + 'x' + frame.displayHeight);
          } else if (decodedCount % 30 === 0) {
            console.log('[H264] 已解码输出', decodedCount, '帧, 尺寸', frame.displayWidth + 'x' + frame.displayHeight);
          }
          frame.close();
        },
        error: (e) => console.error('[H264] 解码错误:', e)
      });
      console.log('[H264] WebCodecs VideoDecoder 已创建');
    } else {
      console.warn('[H264] WebCodecs 不可用，无法解码');
    }

    // 监听 H.264 数据事件（未配置时也送入，以便在首帧 SPS 处初始化解码器）
    h264Unlisten = await listen('h264-video-data', (event) => {
      if (!h264Decoder) {return;}
      const data = new Uint8Array(event.payload.data);
      feedH264Decoder(data);
    });

    await listen('h264-client-first-frame', () => {
      console.log('[H264] 已收到首帧数据 (等待解码配置...)');
      showStatusBriefly('H.264 直播已连接');
    });

    await listen('h264-client-connected', (e) => {
      console.log('[H264] 已连接教师端 TCP 服务:', e.payload?.host, e.payload?.port);
    });

    await listen('h264-client-error', (e) => {
      console.error('[H264] TCP 客户端错误:', e.payload?.message || '');
    });

    await invoke('start_h264_tcp_client', { host, port });
    console.log('[H264] start_h264_tcp_client 调用成功');
  } catch (e) {
    console.error('[H264] 启动失败:', e);
  }
}

let h264DecoderConfigured = false;
let h264FrameCount = 0;
let decodedCount = 0;
let h264DropCount = 0;

function feedH264Decoder(data) {
  // WebCodecs VideoDecoder 需要完整的 Annex-B Access Unit（包含所有 NALU + start code）
  if (!h264Decoder) {return;}

  // 扫描本帧中的所有 NALU：判断关键帧，并寻找 SPS(7) 用于配置解码器
  let isKeyFrame = false;
  let spsOffset = -1;
  let offset = 0;
  while (offset < data.length - 4) {
    if (data[offset] === 0 && data[offset + 1] === 0 && data[offset + 2] === 0 && data[offset + 3] === 1) {
      const naluType = data[offset + 4] & 0x1F;
      if (naluType === 5) { isKeyFrame = true; }
      if (naluType === 7 && spsOffset === -1) { spsOffset = offset; }
    }
    offset++;
  }

  // 解码器尚未配置：必须等到 SPS 才能配置（SPS 之前的增量帧直接丢弃）
  if (!h264DecoderConfigured) {
    if (spsOffset < 0) {
      h264DropCount++;
      if (h264DropCount <= 5) {
        console.log('[H264] 解码器未配置且本帧无 SPS, 丢弃', data.length, 'bytes, key=', isKeyFrame);
      }
      return;
    }
    try {
      const spsStart = spsOffset + 4;
      const profileIdc = data[spsStart + 1];
      const levelIdc = data[spsStart + 3];
      const profile = profileIdc === 100 ? '6400' : profileIdc === 77 ? '4D00' : '4200';
      const level = levelIdc.toString(16).toUpperCase().padStart(2, '0');
      const codecString = `avc1.${profile}${level}`;
      h264Decoder.configure({
        codec: codecString,
        optimizeForLatency: true,
      });
      h264DecoderConfigured = true;
      console.log('[H264] 解码器已配置:', codecString, '(profile_idc=' + profileIdc + ', level_idc=' + levelIdc + ')');
    } catch (e) {
      // 降级到默认配置
      try {
        h264Decoder.configure({
          codec: 'avc1.64001E',
          optimizeForLatency: true,
        });
        h264DecoderConfigured = true;
        console.log('[H264] 解码器已配置(降级): avc1.64001E, 原因:', e?.message || e);
      } catch (e2) {
        console.error('[H264] 解码器配置失败:', e2);
        return;
      }
    }
  }

  // 将整个 Annex-B 数据作为一帧传入
  const chunk = new EncodedVideoChunk({
    type: isKeyFrame ? 'key' : 'delta',
    timestamp: performance.now() * 1000,
    data: data,
  });
  try {
    h264Decoder.decode(chunk);
    h264FrameCount++;
    if (h264FrameCount === 1) {
      console.log('[H264] 首帧已送入解码器:', data.length, 'bytes, key=', isKeyFrame, ', 解码器状态=', h264Decoder.state);
    } else if (h264FrameCount % 30 === 0) {
      console.log('[H264] 已送入解码器', h264FrameCount, '帧 (最近一帧', data.length + 'B, key=' + isKeyFrame + ')');
    }
  } catch (e) {
    console.error('[H264] 解码失败:', e);
  }
}

async function stopH264TcpClient() {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('stop_h264_tcp_client');
  } catch {}
  if (h264Unlisten) { h264Unlisten(); h264Unlisten = null; }
  if (h264Decoder) { try { h264Decoder.close(); } catch {} h264Decoder = null; }
  h264DecoderConfigured = false;
  h264FrameCount = 0;
  decodedCount = 0;
  if (h264Img) { h264Img.remove(); h264Img = null; }
  if (h264Canvas) { h264Canvas = null; }
}

onUnmounted(() => {
  document.removeEventListener('keydown', onKeyDown);
  disconnect();
  stopAllPushStreams();
  stopH264TcpClient();
  if (statusTimer) {clearTimeout(statusTimer);}
  if (reconnectTimer) {clearTimeout(reconnectTimer);}
  if (handTimer) {clearTimeout(handTimer);}
  if (floatBarTimer) {clearTimeout(floatBarTimer);}
});
</script>

<style lang="scss" scoped>
// ==================== 基础布局 ====================
.receiver-view {
  width: 100vw;
  height: 100vh;
  background: var(--oem-app-bg, #05070C);
  overflow: hidden;
  position: relative;
}

.video-container {
  width: 100%;
  height: 100%;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--oem-canvas-bg, #060A10);
  cursor: pointer; // 提示用户可以点击
}

.video-element {
  width: 100%;
  height: 100%;
  object-fit: contain;
  background: #000;
}

// ==================== 状态指示器 ====================
.status-indicator {
  position: absolute;
  top: 16px;
  left: 16px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 20px;
  backdrop-filter: blur(10px);
  pointer-events: none;
  z-index: 10;

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;

    &.online {
      background: #22c55e;
      box-shadow: 0 0 8px rgba(34, 197, 94, 0.6);
      animation: pulse 2s infinite;
    }

    &.offline {
      background: #ef4444;
      box-shadow: 0 0 6px rgba(239, 68, 68, 0.5);
    }
  }

  .status-text {
    color: var(--oem-text, #D6DFE9);
    font-size: 12px;
    font-weight: 500;
  }
}

// ==================== 举手状态指示器 ====================
.hand-indicator {
  position: absolute;
  top: 16px;
  right: 16px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  background: rgba(245, 158, 11, 0.25);
  border: 1px solid rgba(245, 158, 11, 0.5);
  border-radius: 24px;
  backdrop-filter: blur(10px);
  pointer-events: none;
  z-index: 10;

  .hand-icon {
    font-size: 20px;
    animation: wave 1.5s infinite;
  }

  .hand-text {
    color: #fbbf24;
    font-size: 14px;
    font-weight: 600;
  }
}

// ==================== 画面分配指示器 ====================
.assignment-indicator {
  position: absolute;
  top: 16px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  background: rgba(59, 130, 246, 0.25);
  border: 1px solid rgba(59, 130, 246, 0.5);
  border-radius: 24px;
  backdrop-filter: blur(10px);
  pointer-events: none;
  z-index: 10;

  .assignment-icon {
    font-size: 18px;
  }

  .assignment-text {
    color: #93c5fd;
    font-size: 13px;
    font-weight: 500;
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

// ==================== 未连接/连接中覆盖层 ====================
.disconnected-overlay,
.connecting-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 20px;
  background: var(--oem-app-bg, #05070C);
  z-index: 20;

  .loading-spinner,
  .connecting-spinner {
    width: 56px;
    height: 56px;
    border: 4px solid var(--oem-border, #1B2432);
    border-top-color: var(--oem-primary, #3B82F6);
    border-radius: 50%;
    animation: spin 1s linear infinite;
  }

  .loading-text {
    color: var(--oem-text, #D6DFE9);
    font-size: 18px;
    font-weight: 500;
  }

  .loading-detail {
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 14px;
  }

  .connecting-text {
    color: var(--oem-text, #D6DFE9);
    font-size: 16px;
  }
}

.connecting-overlay {
  background: var(--oem-app-bg, #05070C);

  .connecting-spinner {
    width: 48px;
    height: 48px;
    border-width: 3px;
  }
}

// ==================== 浮动按钮栏（点击画面时出现） ====================
.float-toolbar {
  position: absolute;
  bottom: 40px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  z-index: 30;
  padding: 20px 24px;
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 20px;
  backdrop-filter: blur(16px);
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5);
  user-select: none;
}

.float-btn {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px 20px;
  border-radius: 14px;
  font-size: 15px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s ease;
  border: 1px solid transparent;
  white-space: nowrap;

  .float-btn-icon {
    font-size: 22px;
    width: 28px;
    text-align: center;
    flex-shrink: 0;
  }

  .float-btn-label {
    min-width: 60px;
  }

  &--primary {
    background: var(--oem-primary, #3B82F6);
    color: #fff;
    border-color: var(--oem-primary, #3B82F6);
    box-shadow: 0 4px 15px rgba(59, 130, 246, 0.3);
    padding: 14px 24px;
    font-size: 16px;

    &:hover {
      transform: translateY(-2px);
      box-shadow: 0 6px 24px rgba(59, 130, 246, 0.5);
      background: var(--oem-primary, #3B82F6);
      filter: brightness(1.1);
    }

    &:active {
      transform: translateY(0) scale(0.98);
    }

    &.active {
      background: rgba(245, 158, 11, 0.9);
      border-color: rgba(245, 158, 11, 0.5);
      box-shadow: 0 4px 15px rgba(245, 158, 11, 0.3);

      &:hover {
        background: rgba(245, 158, 11, 1);
        box-shadow: 0 6px 24px rgba(245, 158, 11, 0.5);
      }
    }
  }

  &--secondary {
    background: var(--oem-hover, #16202E);
    color: var(--oem-text, #D6DFE9);
    border-color: var(--oem-border, #1B2432);

    &:hover {
      background: var(--oem-panel-bg-2, #0E1522);
      border-color: var(--oem-primary, #3B82F6);
      color: var(--oem-text, #D6DFE9);
    }
  }

  &--danger {
    background: var(--oem-hover, #16202E);
    color: var(--oem-text, #D6DFE9);
    border-color: var(--oem-border, #1B2432);

    &:hover {
      background: rgba(239, 68, 68, 0.2);
      border-color: rgba(239, 68, 68, 0.5);
      color: #fca5a5;
    }
  }
}

.float-btn-group {
  display: flex;
  gap: 8px;
  align-items: center;
  justify-content: center;

  .float-btn {
    padding: 10px 14px;
    font-size: 13px;

    .float-btn-icon {
      font-size: 18px;
      width: 22px;
    }

    .float-btn-label {
      min-width: auto;
    }
  }
}

// ==================== 动画 ====================
@keyframes pulse {
  0%, 100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.5;
    transform: scale(1.5);
  }
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

@keyframes wave {
  0%, 100% {
    transform: rotate(0deg);
  }
  25% {
    transform: rotate(-15deg);
  }
  50% {
    transform: rotate(0deg);
  }
  75% {
    transform: rotate(15deg);
  }
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.5s ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

// 浮动栏滑入动画
.slide-up-enter-active {
  transition: all 0.35s cubic-bezier(0.34, 1.56, 0.64, 1);
}

.slide-up-leave-active {
  transition: all 0.25s cubic-bezier(0.36, 0, 0.66, -0.56);
}

.slide-up-enter-from,
.slide-up-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(20px) scale(0.9);
}
</style>
