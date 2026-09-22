import { ref, reactive, onUnmounted } from 'vue';
import { sanitizeSdp } from '@/utils/sdp-sanitizer';
import { validateSdp } from '@/utils/sdp-validator';
import { mapCastError } from '@/utils/cast-error-mapper';
import { logCastError } from '@/utils/cast-error-logger';
import { checkPreconditions } from '@/utils/precondition-checker';

const MAX_RETRY = 3;
const CONNECT_TIMEOUT_MS = 5000;

export function useCastSender(options = {}) {
  const currentMode = ref('screen');
  const currentFacing = ref('back');
  const enableAudio = ref(false);
  const isCasting = ref(false);
  const connectionStatus = ref('idle');
  const errorMessage = ref('');
  const errorVisible = ref(false);
  const canRetry = ref(false);
  const canDegrade = ref(false);
  const stats = reactive({
    fps: 0,
    bandwidth: 0,
    framesSent: 0,
    bytesSent: 0
  });

  let localStream = null;
  let ws = null;
  let canvas = null;
  let ctx = null;
  let captureTimer = null;
  let statsInterval = null;
  let frameCount = 0;
  let fpsCounter = 0;
  let fpsStartTime = 0;
  let retryCount = 0;
  let cachedParams = null;
  const sessionId = options.sessionId || '';
  const apiBase = options.apiBase || '';
  let connectTimeout = null;
  let previewVideo = null;

  function cacheParams(params) {
    cachedParams = { ...params };
  }

  function resetRetry() {
    retryCount = 0;
    cachedParams = null;
  }

  function getRetryCount() {
    return retryCount;
  }

  async function selectCamera(facing, constraints = {}) {
    const facingMode = facing === 'front' ? 'user' : 'environment';
    const videoConstraints = {
      facingMode,
      width: { ideal: constraints.width || 1280 },
      height: { ideal: constraints.height || 720 },
      frameRate: { ideal: constraints.frameRate || 30 }
    };
    return await navigator.mediaDevices.getUserMedia({ video: videoConstraints, audio: false });
  }

  async function getMediaStream() {
    if (currentMode.value === 'screen') {
      const constraints = {
        video: { width: { ideal: 1280 }, height: { ideal: 720 }, frameRate: { ideal: 15 } },
        audio: enableAudio.value
      };
      return await navigator.mediaDevices.getDisplayMedia(constraints);
    } 
      const stream = await selectCamera(currentFacing.value, { width: 1280, height: 720, frameRate: 30 });
      if (enableAudio.value) {
        try {
          const audioStream = await navigator.mediaDevices.getUserMedia({ audio: true, video: false });
          audioStream.getAudioTracks().forEach((track) => stream.addTrack(track));
        } catch (e) {
          console.warn('[投屏] 音频获取失败，仅视频推流');
        }
      }
      return stream;
    
  }

  function showErrorBox(message, recoverable, degradable) {
    errorMessage.value = message;
    canRetry.value = recoverable && retryCount < MAX_RETRY;
    canDegrade.value = degradable;
    errorVisible.value = true;
  }

  function hideError() {
    errorVisible.value = false;
    errorMessage.value = '';
  }

  async function startCast() {
    hideError();
    isCasting.value = true;
    connectionStatus.value = 'prechecking';

    try {
      const precondResult = await checkPreconditions({
        signalingServerUrl: apiBase,
        mediaServerUrl: apiBase.replace(/\/$/, '') + '/api/zlm/health'
      });
      if (!precondResult.passed) {
        const castError = mapCastError(new Error(precondResult.failures[0].message), 'PRECHECK');
        logCastError(castError, sessionId);
        showErrorBox(castError.userMessage, castError.recoverable, castError.degradable);
        isCasting.value = false;
        connectionStatus.value = 'idle';
        return;
      }

      connectionStatus.value = 'capturing';
      cacheParams({
        mode: currentMode.value,
        enableAudio: enableAudio.value,
        facing: currentFacing.value,
        sessionId,
        apiBase
      });

      localStream = await getMediaStream();
      localStream.getVideoTracks()[0].addEventListener('ended', stopCast);

      connectionStatus.value = 'connecting';
      await initCanvasAndConnect();

    } catch (err) {
      const stage = err.message && err.message.includes('getUserMedia') ? 'CAPTURE' : 'SIGNALING';
      const castError = mapCastError(err, stage);
      logCastError(castError, sessionId);
      showErrorBox(castError.userMessage, castError.recoverable, castError.degradable);
      isCasting.value = false;
      connectionStatus.value = 'idle';
      cleanup();
    }
  }

  async function initCanvasAndConnect() {
    previewVideo = document.createElement('video');
    previewVideo.srcObject = localStream;
    previewVideo.muted = true;
    await new Promise((resolve) => {
      previewVideo.onloadedmetadata = resolve;
      previewVideo.play();
    });

    canvas = document.createElement('canvas');
    const maxWidth = 1280;
    const scale = Math.min(1, maxWidth / previewVideo.videoWidth);
    canvas.width = Math.round(previewVideo.videoWidth * scale);
    canvas.height = Math.round(previewVideo.videoHeight * scale);
    ctx = canvas.getContext('2d');

    const wsPushUrl = `ws://${window.location.host}/ws/cast-push/${sessionId}`;
    await connectWebSocket(wsPushUrl);
  }

  function connectWebSocket(url) {
    return new Promise((resolve, reject) => {
      ws = new WebSocket(url);
      ws.binaryType = 'arraybuffer';

      connectTimeout = setTimeout(() => {
        if (ws && ws.readyState !== WebSocket.OPEN) {
          try { ws.close(); } catch (e) { }
          const timeoutError = mapCastError(new Error('WebSocket connect timeout'), 'SIGNALING');
          logCastError(timeoutError, sessionId);
          showErrorBox(timeoutError.userMessage, timeoutError.recoverable, timeoutError.degradable);
          reject(new Error('timeout'));
        }
      }, CONNECT_TIMEOUT_MS);

      ws.onopen = () => {
        clearTimeout(connectTimeout);
        connectionStatus.value = 'casting';
        startCaptureLoop();
        startStatsLoop();
        resolve();
      };

      ws.onerror = (e) => {
        clearTimeout(connectTimeout);
        const wsError = mapCastError(new Error('WebSocket error'), 'SIGNALING');
        logCastError(wsError, sessionId);
        showErrorBox(wsError.userMessage, wsError.recoverable, wsError.degradable);
        reject(e);
      };

      ws.onclose = (ev) => {
        clearTimeout(connectTimeout);
        if (ev.code !== 1000 && isCasting.value) {
          const closeError = mapCastError(new Error('WebSocket closed: ' + ev.code), 'MEDIA_CONNECT');
          logCastError(closeError, sessionId);
          showErrorBox(closeError.userMessage, closeError.recoverable, closeError.degradable);
        }
        connectionStatus.value = 'idle';
        isCasting.value = false;
      };
    });
  }

  function startCaptureLoop() {
    const targetFps = 10;
    const frameInterval = 1000 / targetFps;
    const jpegQuality = 0.7;
    fpsStartTime = Date.now();

    captureTimer = setInterval(() => {
      if (!ctx || !ws || ws.readyState !== WebSocket.OPEN || !previewVideo) {return;}

      try {
        ctx.drawImage(previewVideo, 0, 0, canvas.width, canvas.height);
        canvas.toBlob((blob) => {
          if (blob && ws && ws.readyState === WebSocket.OPEN) {
            ws.send(blob);
            stats.bytesSent += blob.size;
            stats.framesSent++;
            frameCount++;
            fpsCounter++;
          }
        }, 'image/jpeg', jpegQuality);
      } catch (e) {
        console.warn('[投屏] 捕获帧失败:', e.message);
      }
    }, frameInterval);
  }

  function startStatsLoop() {
    statsInterval = setInterval(() => {
      const now = Date.now();
      const elapsed = (now - fpsStartTime) / 1000;
      if (elapsed > 0) {
        stats.fps = Math.round(fpsCounter / elapsed);
        stats.bandwidth = Math.round((stats.bytesSent * 8) / elapsed / 1000);
      }
      fpsCounter = 0;
      fpsStartTime = now;
    }, 1000);
  }

  function stopCast() {
    if (captureTimer) { clearInterval(captureTimer); captureTimer = null; }
    if (statsInterval) { clearInterval(statsInterval); statsInterval = null; }
    if (connectTimeout) { clearTimeout(connectTimeout); connectTimeout = null; }
    if (localStream) {
      localStream.getTracks().forEach((t) => t.stop());
      localStream = null;
    }
    if (ws) {
      try { ws.close(1000); } catch (e) { }
      ws = null;
    }
    if (previewVideo) {
      previewVideo = null;
    }
    isCasting.value = false;
    connectionStatus.value = 'idle';
    resetRetry();
  }

  function cleanup() {
    stopCast();
  }

  async function retry() {
    if (retryCount >= MAX_RETRY) {
      showErrorBox('多次重试失败，请检查手机与教室网络环境后重试，或联系管理员', false, false);
      return;
    }
    retryCount++;
    hideError();
    await startCast();
  }

  async function degradeToFlv() {
    hideError();
    try {
      await fetch(`${apiBase}/api/cast-session/${sessionId}/degrade`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ protocol: 'flv' })
      });
      errorMessage.value = '已切换为 FLV 模式，请在教室端确认画面';
      errorVisible.value = true;
      canRetry.value = false;
      canDegrade.value = false;
    } catch (err) {
      showErrorBox('投屏失败：媒体服务异常，请联系管理员', false, false);
    }
  }

  function setMode(mode) {
    if (isCasting.value) {stopCast();}
    currentMode.value = mode;
  }

  function setFacing(facing) {
    if (isCasting.value) {stopCast();}
    currentFacing.value = facing;
  }

  onUnmounted(() => {
    cleanup();
  });

  return {
    currentMode,
    currentFacing,
    enableAudio,
    isCasting,
    connectionStatus,
    errorMessage,
    errorVisible,
    canRetry,
    canDegrade,
    stats,
    startCast,
    stopCast,
    retry,
    degradeToFlv,
    setMode,
    setFacing,
    hideError,
    selectCamera,
    getRetryCount,
    MAX_RETRY
  };
}
