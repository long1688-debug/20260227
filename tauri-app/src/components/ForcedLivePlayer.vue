<template>
  <div class="forced-live-player" :class="{ fullscreen: isFullscreen }">
    <!-- 直播视频区域 -->
    <div class="live-container">
      <video
        ref="videoRef"
        class="live-video"
        autoplay
        playsinline
        @loadedmetadata="onVideoLoaded"
        @play="onPlay"
        @pause="onPause"
      ></video>

      <!-- 直播状态指示器 -->
      <div class="live-status">
        <div class="live-badge">
          <span class="live-dot"></span>
          <span class="live-text">LIVE</span>
        </div>
        <div class="live-info">
          <span class="teacher-name">{{ teacherName }}</span>
          <span class="live-title">{{ liveTitle }}</span>
        </div>
      </div>

      <!-- 字幕叠加 -->
      <div v-if="subtitleVisible" class="subtitle-overlay">
        <div class="subtitle-text">{{ currentSubtitle }}</div>
      </div>

      <!-- 退出全屏按钮 -->
      <div class="exit-button" @click="showExitDialog">
        <el-icon><close /></el-icon>
        <span>退出全屏</span>
      </div>

      <!-- 录制指示器 -->
      <div v-if="isRecording" class="recording-indicator">
        <span class="rec-dot"></span>
        <span class="rec-text">录制中 {{ recordingTime }}</span>
      </div>

      <!-- 连接状态 -->
      <div v-if="!connected" class="connection-status">
        <el-icon class="loading"><loading /></el-icon>
        <span>正在连接直播...</span>
      </div>
    </div>

    <!-- 退出全屏验证对话框 -->
    <el-dialog
      v-model="showExitDialogVisible"
      title="退出全屏验证"
      width="400px"
      :close-on-click-modal="false"
      :show-close="false"
    >
      <div class="exit-verification">
        <el-alert
          title="安全提示"
          type="warning"
          :closable="false"
          show-icon
          style="margin-bottom: 20px"
        >
          退出全屏需要输入用户名和密码进行验证
        </el-alert>

        <el-form :model="exitForm" label-width="80px">
          <el-form-item label="用户名">
            <el-input
              v-model="exitForm.username"
              placeholder="请输入用户名"
              @keyup.enter="verifyExit"
            />
          </el-form-item>
          <el-form-item label="密码">
            <el-input
              v-model="exitForm.password"
              type="password"
              placeholder="请输入密码"
              show-password
              @keyup.enter="verifyExit"
            />
          </el-form-item>
        </el-form>

        <div v-if="exitError" class="exit-error">
          <el-icon><warning /></el-icon>
          <span>{{ exitError }}</span>
        </div>
      </div>

      <template #footer>
        <el-button @click="cancelExit">取消</el-button>
        <el-button type="primary" @click="verifyExit">确定退出</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { ElMessage } from 'element-plus';
import { Close, Loading, Warning } from '@/components/icons';

const props = defineProps({
  // MJPEG 流地址（TCP 直播模式，浏览器 <img> 直接加载）
  mjpegUrl: {
    type: String,
    default: ''
  },
  // 直播模式: tcp / flv / webrtc / websocket
  liveMode: {
    type: String,
    default: ''  // 自动检测
  },
  // FLV 直播流地址（优先使用）
  flvUrl: {
    type: String,
    default: ''
  },
  // WebSocket-FLV 地址（低延迟备选）
  wsFlvUrl: {
    type: String,
    default: ''
  },
  // WebRTC 播放地址
  webrtcUrl: {
    type: String,
    default: ''
  },
  // 教师端 WebSocket 地址（旧版兼容，仅在其他地址未配置时使用）
  teacherUrl: {
    type: String,
    default: 'ws://127.0.0.1:8080/live'
  },
  // 教师名称
  teacherName: {
    type: String,
    default: '教师'
  },
  // 直播标题
  liveTitle: {
    type: String,
    default: '在线直播'
  },
  // 退出凭证（用户名和密码）
  exitCredentials: {
    type: Object,
    default: () => ({
      username: 'admin',
      password: 'admin123'
    })
  }
});

const emit = defineEmits([
  'connected',
  'disconnected',
  'play',
  'pause',
  'subtitleChanged',
  'recordingChanged'
]);

// 视频元素
const videoRef = ref(null);

// 状态
const isFullscreen = ref(true);
const connected = ref(false);
const isPlaying = ref(false);
const subtitleVisible = ref(true);
const currentSubtitle = ref('');
const showExitDialogVisible = ref(false);

// 退出验证
const exitForm = ref({
  username: '',
  password: ''
});
const exitError = ref('');

// WebSocket
const websocket = ref(null);

// 🎯 监听 mjpegUrl 变化，教师端广播到达后自动重连
watch(() => props.mjpegUrl, (newUrl, oldUrl) => {
  if (newUrl && newUrl !== oldUrl) {
    console.log('[LivePlayer] mjpegUrl 变化，重新连接:', newUrl);
    disconnectFromLive();
    connectToLive();
  }
}, { immediate: false });

// 录制
const isRecording = ref(false);
const recordingTime = ref('00:00:00');
let mediaRecorder = null;
let recordedChunks = [];
let recordingStartTime = null;

// 进入全屏
onMounted(() => {
  requestFullscreen();
  connectToLive();
  startRecording();
});

// 退出全屏
onUnmounted(() => {
  exitFullscreen();
  disconnectFromLive();
  stopRecording();
});

// 请求全屏
async function requestFullscreen() {
  try {
    const element = document.documentElement;

    if (element.requestFullscreen) {
      await element.requestFullscreen();
    } else if (element.webkitRequestFullscreen) {
      await element.webkitRequestFullscreen();
    } else if (element.msRequestFullscreen) {
      await element.msRequestFullscreen();
    }

    isFullscreen.value = true;

    // 监听全屏变化
    document.addEventListener('fullscreenchange', handleFullscreenChange);
    document.addEventListener('webkitfullscreenchange', handleFullscreenChange);

  } catch (error) {
    console.error('进入全屏失败:', error);
    ElMessage.error('进入全屏失败');
  }
}

// 退出全屏
function exitFullscreen() {
  try {
    if (document.exitFullscreen) {
      document.exitFullscreen();
    } else if (document.webkitExitFullscreen) {
      document.webkitExitFullscreen();
    } else if (document.msExitFullscreen) {
      document.msExitFullscreen();
    }

    isFullscreen.value = false;

  } catch (error) {
    console.error('退出全屏失败:', error);
  }
}

// 处理全屏变化
function handleFullscreenChange() {
  const isCurrentlyFullscreen = !!(
    document.fullscreenElement ||
    document.webkitFullscreenElement ||
    document.msFullscreenElement
  );

  if (!isCurrentlyFullscreen && isFullscreen.value) {
    // 用户尝试退出全屏，显示验证对话框
    showExitDialog();

    // 重新进入全屏
    setTimeout(() => {
      requestFullscreen();
    }, 100);
  }
}

// 显示退出对话框
function showExitDialog() {
  showExitDialogVisible.value = true;
  exitForm.value.username = '';
  exitForm.value.password = '';
  exitError.value = '';
}

// 验证退出
function verifyExit() {
  const { username, password } = props.exitCredentials;

  if (exitForm.value.username === username && exitForm.value.password === password) {
    // 验证成功
    showExitDialogVisible.value = false;
    exitFullscreen();
    disconnectFromLive();
    stopRecording();

    ElMessage.success('已退出直播');
  } else {
    // 验证失败
    exitError.value = '用户名或密码错误';
    exitForm.value.password = '';
  }
}

// 取消退出
function cancelExit() {
  showExitDialogVisible.value = false;
  exitForm.value.username = '';
  exitForm.value.password = '';
  exitError.value = '';
}

// FLV.js 播放器实例
let flvPlayer = null;

// 连接到直播 — 优先使用 TCP/MJPEG，其次 FLV/WebRTC，回退到旧版 WebSocket
async function connectToLive() {
  // 如果 mjpegUrl 为空，说明教师端还没开始直播，等待广播
  if (!props.mjpegUrl && !props.wsFlvUrl && !props.flvUrl && !props.webrtcUrl) {
    console.log('[LivePlayer] 暂无直播流地址，等待教师端广播...');
    connected.value = false;
    return;
  }

  // 优先级：mjpegUrl (TCP) > wsFlvUrl > flvUrl > webrtcUrl > teacherUrl (旧版)
  if (props.mjpegUrl) {
    await connectViaMjpeg();
  } else if (props.wsFlvUrl || props.flvUrl) {
    await connectViaFlv();
  } else if (props.webrtcUrl) {
    await connectViaWebRTC();
  } else {
    connectViaWebSocket();
  }
}

// TCP/MJPEG 低延迟播放（浏览器原生 <img> 加载）
async function connectViaMjpeg() {
  try {
    console.log('[LivePlayer] 使用 TCP/MJPEG 连接:', props.mjpegUrl);

    // MJPEG 流可以直接用 <img> 标签加载，浏览器原生支持
    // 不需要任何 JavaScript 解码，延迟最低
    const img = new Image();
    img.onload = () => {
      console.log('[LivePlayer] MJPEG 首帧加载成功');
    };
    img.onerror = () => {
      console.warn('[LivePlayer] MJPEG 加载失败，尝试回退');
      // MJPEG 加载失败，回退到 FLV
      if (props.wsFlvUrl || props.flvUrl) {
        connectViaFlv();
      } else {
        connectViaWebSocket();
      }
    };
    img.src = props.mjpegUrl;

    // 将 MJPEG 流渲染到 video 元素的方式：
    // 由于 MJPEG 是 HTTP 流，我们使用 <img> 元素直接显示
    // 在 video 元素的位置上方叠加一个 img 元素
    const container = videoRef.value?.parentElement;
    if (container) {
      // 移除之前可能存在的 MJPEG img 元素
      const oldImg = container.querySelector('.mjpeg-stream-img');
      if (oldImg) oldImg.remove();

      const mjpegImg = document.createElement('img');
      mjpegImg.className = 'mjpeg-stream-img';
      mjpegImg.src = props.mjpegUrl;
      mjpegImg.style.cssText = 'width:100%;height:100%;object-fit:contain;position:absolute;top:0;left:0;z-index:1;background:#000;';
      mjpegImg.alt = '直播画面';
      container.style.position = 'relative';
      container.appendChild(mjpegImg);
    }

    connected.value = true;
    isPlaying.value = true;
    emit('connected');
    emit('play');

    ElMessage.success('已通过 TCP/MJPEG 连接到直播');

  } catch (error) {
    console.error('[LivePlayer] MJPEG 连接失败:', error);
    // 回退到 FLV
    if (props.wsFlvUrl || props.flvUrl) {
      connectViaFlv();
    } else {
      connectViaWebSocket();
    }
  }
}

// FLV.js 低延迟播放
async function connectViaFlv() {
  try {
    // 动态加载 flv.js
    let flvjs = null;
    try {
      flvjs = await import('flv.js');
    } catch (e) {
      console.warn('[LivePlayer] flv.js 未安装，尝试通过全局对象');
      flvjs = window.flvjs;
    }

    if (!flvjs || !flvjs.isSupported()) {
      console.warn('[LivePlayer] FLV.js 不可用，回退到 WebSocket 模式');
      connectViaWebSocket();
      return;
    }

    // 优先使用 WebSocket-FLV（延迟更低），其次使用 HTTP-FLV
    const url = props.wsFlvUrl || props.flvUrl;
    const isWs = url.startsWith('ws://') || url.startsWith('wss://');

    console.log(`[LivePlayer] 使用 ${isWs ? 'WebSocket-FLV' : 'HTTP-FLV'} 连接: ${url}`);

    const player = flvjs.createPlayer({
      type: 'flv',
      isLive: true,
      url: url,
      hasAudio: true,
      hasVideo: true,
    }, {
      enableWorker: true,
      enableStashBuffer: false,  // 禁用缓冲，最低延迟
      stashInitialSize: 128,     // 最小初始缓冲
      lazyLoad: false,
      lazyLoadMaxDuration: 0,
      seekType: 'range',
      autoCleanupSourceBuffer: true,
      autoCleanupMaxBackwardDuration: 1,
      autoCleanupMinBackwardDuration: 1,
    });

    player.attachMediaElement(videoRef.value);
    player.load();
    player.play();

    flvPlayer = player;
    connected.value = true;
    emit('connected');

    player.on(flvjs.Events.ERROR, (errorType, errorDetail, errorInfo) => {
      console.error('[LivePlayer] FLV 播放错误:', errorType, errorDetail);
      if (errorType === flvjs.ErrorTypes.NETWORK_ERROR) {
        ElMessage.error('直播网络错误，尝试重连...');
        // 自动重连
        setTimeout(() => {
          if (flvPlayer) {
            flvPlayer.unload();
            flvPlayer.detachMediaElement();
            flvPlayer.destroy();
            flvPlayer = null;
            connectViaFlv();
          }
        }, 3000);
      }
    });

    player.on(flvjs.Events.LOADING_COMPLETE, () => {
      console.log('[LivePlayer] FLV 流加载完成');
    });

    ElMessage.success('已通过 FLV 连接到直播');

  } catch (error) {
    console.error('[LivePlayer] FLV 连接失败:', error);
    // 回退到旧版 WebSocket
    console.log('[LivePlayer] 回退到 WebSocket 模式');
    connectViaWebSocket();
  }
}

// WebRTC 播放
async function connectViaWebRTC() {
  try {
    console.log('[LivePlayer] 使用 WebRTC 连接:', props.webrtcUrl);

    const pc = new RTCPeerConnection({
      iceServers: []
    });

    pc.ontrack = (event) => {
      if (event.streams && event.streams[0]) {
        videoRef.value.srcObject = event.streams[0];
        connected.value = true;
        emit('connected');
        ElMessage.success('已通过 WebRTC 连接到直播');
      }
    };

    // 向 ZLMediaKit 发送 offer
    const offer = await pc.createOffer();
    await pc.setLocalDescription(offer);

    const response = await fetch(props.webrtcUrl, {
      method: 'POST',
      headers: { 'Content-Type': 'application/sdp' },
      body: offer.sdp
    });

    if (!response.ok) {
      throw new Error(`WebRTC 信令失败: ${response.status}`);
    }

    const answerSdp = await response.text();

    // 客户端 SDP 规整：过滤 TCP 候选并修复常见粘连问题，避免浏览器解析失败
    function sanitizeSdpClient(sdpText) {
      try {
        let text = sdpText.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
        text = text.replace(/(\S)(?=a=candidate:)/g, '$1\n');
        const lines = text.split('\n');
        const out = [];
        for (let line of lines) {
          if (!line.startsWith('a=candidate:')) { out.push(line); continue; }
          let rest = line.substring('a=candidate:'.length).trim();
          rest = rest.replace(/^candidate[\s:]*/i, '').trim();
          rest = rest.replace(/tcptype(passive|active|so)/gi, 'tcptype $1');
          const parts = rest.split(/\s+/).filter(p => p);
          if (parts.length < 6) continue;
          let transport = parts[2] || '';
          transport = String(transport).replace(/\d+$/i, '');
          if (transport.toLowerCase() === 'tcp') continue; // 过滤 TCP 候选
          const foundation = parts[0] && parts[0].toLowerCase() === 'tcp' ? '1' : parts[0];
          const componentId = parts[1] || '1';
          const priority = parts[3] || '0';
          const addr = parts[4] || '';
          const port = parts[5] || '';
          const restAttrs = parts.slice(6).join(' ');
          out.push('a=candidate:' + [foundation, componentId, transport, priority, addr, port, restAttrs].filter(p => p !== undefined).join(' '));
        }
        return out.join('\r\n');
      } catch (e) {
        console.warn('[LivePlayer] SDP 规整失败，使用原始 SDP', e);
        return sdpText;
      }
    }

    const sanitized = sanitizeSdpClient(answerSdp);
    await pc.setRemoteDescription(new RTCSessionDescription({
      type: 'answer',
      sdp: sanitized
    }));

  } catch (error) {
    console.error('[LivePlayer] WebRTC 连接失败:', error);
    ElMessage.error('WebRTC 连接失败，尝试其他方式');
    connectViaWebSocket();
  }
}

// 旧版 WebSocket + Base64 模式（兼容回退）
function connectViaWebSocket() {
  try {
    websocket.value = new WebSocket(props.teacherUrl);

    websocket.value.onopen = () => {
      connected.value = true;
      emit('connected');
      ElMessage.success('已连接到直播');
    };

    websocket.value.onmessage = (event) => {
      handleMessage(event.data);
    };

    websocket.value.onerror = (error) => {
      console.error('WebSocket 错误:', error);
      ElMessage.error('连接失败');
    };

    websocket.value.onclose = () => {
      connected.value = false;
      isPlaying.value = false;
      emit('disconnected');
      ElMessage.warning('直播连接已断开');
    };

  } catch (error) {
    console.error('连接直播失败:', error);
    ElMessage.error('连接直播失败');
  }
}

// 断开连接
function disconnectFromLive() {
  // 清理 MJPEG img 元素
  if (videoRef.value?.parentElement) {
    const mjpegImg = videoRef.value.parentElement.querySelector('.mjpeg-stream-img');
    if (mjpegImg) {
      mjpegImg.src = '';  // 停止加载
      mjpegImg.remove();
    }
  }

  // 清理 FLV 播放器
  if (flvPlayer) {
    try {
      flvPlayer.pause();
      flvPlayer.unload();
      flvPlayer.detachMediaElement();
      flvPlayer.destroy();
    } catch (e) {
      console.warn('[LivePlayer] FLV 清理错误:', e);
    }
    flvPlayer = null;
  }

  // 清理旧版 WebSocket
  if (websocket.value) {
    websocket.value.close();
    websocket.value = null;
  }
  connected.value = false;
}

// 处理消息
function handleMessage(data) {
  try {
    const message = JSON.parse(data);

    switch (message.type) {
      case 'video':
        // 视频流数据
        if (videoRef.value && message.data) {
          videoRef.value.src = `data:video/mp4;base64,${message.data}`;
        }
        break;

      case 'subtitle':
        // 字幕数据
        currentSubtitle.value = message.text || '';
        emit('subtitleChanged', { text: message.text });
        break;

      case 'status':
        // 状态更新
        if (message.playing !== undefined) {
          isPlaying.value = message.playing;
        }
        break;

      default:
        console.warn('未知消息类型:', message.type);
    }

  } catch (error) {
    console.error('处理消息失败:', error);
  }
}

// 视频加载完成
function onVideoLoaded() {
  console.log('视频加载完成');
}

// 播放
function onPlay() {
  isPlaying.value = true;
  emit('play');
}

// 暂停
function onPause() {
  isPlaying.value = false;
  emit('pause');
}

// 开始录制
function startRecording() {
  if (!videoRef.value) {
    return;
  }

  try {
    // 捕获视频流
    const stream = videoRef.value.captureStream();

    mediaRecorder = new MediaRecorder(stream, {
      mimeType: 'video/webm;codecs=vp9'
    });

    recordedChunks = [];
    mediaRecorder.ondataavailable = (event) => {
      if (event.data.size > 0) {
        recordedChunks.push(event.data);
      }
    };

    mediaRecorder.onstop = () => {
      const blob = new Blob(recordedChunks, { type: 'video/webm' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `live_recording_${Date.now()}.webm`;
      a.click();
      URL.revokeObjectURL(url);

      emit('recordingChanged', { recording: false });
      ElMessage.success('录制已保存');
    };

    mediaRecorder.start(1000);
    isRecording.value = true;
    recordingStartTime = Date.now();
    updateRecordingTime();

    emit('recordingChanged', { recording: true });
    ElMessage.success('开始录制直播');

  } catch (error) {
    console.error('开始录制失败:', error);
    ElMessage.error('开始录制失败');
  }
}

// 停止录制
function stopRecording() {
  if (mediaRecorder && mediaRecorder.state !== 'inactive') {
    mediaRecorder.stop();
    isRecording.value = false;
  }
}

// 更新录制时间
function updateRecordingTime() {
  if (isRecording.value && recordingStartTime) {
    const elapsed = Date.now() - recordingStartTime;
    const hours = Math.floor(elapsed / 3600000);
    const minutes = Math.floor((elapsed % 3600000) / 60000);
    const seconds = Math.floor((elapsed % 60000) / 1000);
    recordingTime.value = `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
    setTimeout(updateRecordingTime, 1000);
  }
}

// 暴露方法
defineExpose({
  connect: connectToLive,
  disconnect: disconnectFromLive,
  startRecording,
  stopRecording,
  toggleSubtitle: () => {
    subtitleVisible.value = !subtitleVisible.value;
  }
});
</script>

<style lang="scss" scoped>
.forced-live-player {
  width: 100vw;
  height: 100vh;
  background: #000;
  display: flex;
  align-items: center;
  justify-content: center;
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 9999;

  &.fullscreen {
    position: fixed;
  }
}

.live-container {
  width: 100%;
  height: 100%;
  position: relative;
  overflow: hidden;
}

.live-video {
  width: 100%;
  height: 100%;
  object-fit: contain;
  background: #000;
}

/* MJPEG 流 img 元素样式（TCP 直播模式） */
:deep(.mjpeg-stream-img) {
  width: 100% !important;
  height: 100% !important;
  object-fit: contain !important;
  position: absolute !important;
  top: 0 !important;
  left: 0 !important;
  z-index: 1 !important;
  background: #000 !important;
}

.live-status {
  position: absolute;
  top: 20px;
  left: 20px;
  display: flex;
  align-items: center;
  gap: 12px;
  z-index: 10;
}

.live-badge {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(239, 68, 68, 0.9);
  color: white;
  padding: 6px 12px;
  border-radius: 4px;
  font-weight: bold;
  font-size: 14px;

  .live-dot {
    width: 10px;
    height: 10px;
    background: white;
    border-radius: 50%;
    animation: pulse 1.5s infinite;
  }
}

.live-info {
  background: rgba(0, 0, 0, 0.7);
  color: white;
  padding: 8px 16px;
  border-radius: 8px;
  display: flex;
  flex-direction: column;
  gap: 4px;

  .teacher-name {
    font-size: 12px;
    opacity: 0.8;
  }

  .live-title {
    font-size: 16px;
    font-weight: 500;
  }
}

.subtitle-overlay {
  position: absolute;
  bottom: 100px;
  left: 50%;
  transform: translateX(-50%);
  background: rgba(0, 0, 0, 0.5);
  color: white;
  padding: 8px 20px;
  border-radius: 6px;
  max-width: 85%;
  width: auto;
  min-width: 180px;
  z-index: 10;
  height: auto;

  .subtitle-text {
    font-size: 24px;
    text-align: center;
    line-height: 1.5;
  }
}

.exit-button {
  position: absolute;
  top: 20px;
  right: 20px;
  background: rgba(239, 68, 68, 0.9);
  color: white;
  padding: 10px 20px;
  border-radius: 8px;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 8px;
  z-index: 10;
  transition: all 0.3s;

  &:hover {
    background: rgba(220, 38, 38, 1);
    transform: scale(1.05);
  }
}

.recording-indicator {
  position: absolute;
  bottom: 20px;
  right: 20px;
  background: rgba(239, 68, 68, 0.9);
  color: white;
  padding: 10px 16px;
  border-radius: 8px;
  display: flex;
  align-items: center;
  gap: 8px;
  z-index: 10;

  .rec-dot {
    width: 12px;
    height: 12px;
    background: white;
    border-radius: 50%;
    animation: pulse 1s infinite;
  }
}

.connection-status {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  background: rgba(0, 0, 0, 0.8);
  color: white;
  padding: 20px 40px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 18px;
  z-index: 100;

  .el-icon {
    font-size: 24px;
    animation: spin 1s linear infinite;
  }
}

.exit-verification {
  .exit-error {
    margin-top: 12px;
    padding: 10px;
    background: rgba(239, 68, 68, 0.1);
    color: #ef4444;
    border-radius: 4px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
  }
}

@keyframes pulse {
  0%, 100% {
    opacity: 1;
  }
  50% {
    opacity: 0.5;
  }
}

@keyframes spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}
</style>
