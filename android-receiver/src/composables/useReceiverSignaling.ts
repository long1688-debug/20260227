import { ref, type Ref } from 'vue';
import { useReceiverStore } from '../stores/receiverStore';
import type { SignalingMessage, ReceiverConfig, LiveMode } from '../types/receiver';
import { DEFAULT_CONFIG } from '../types/receiver';

export function useReceiverSignaling() {
  const store = useReceiverStore();

  let ws: WebSocket | null = null;
  let heartbeatTimer: ReturnType<typeof setInterval> | null = null;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let floatBarTimer: ReturnType<typeof setTimeout> | null = null;
  let statusTimer: ReturnType<typeof setTimeout> | null = null;

  const isConnecting = ref(false);

  function getConfig(): ReceiverConfig {
    return store.config ?? DEFAULT_CONFIG;
  }

  function connectSignaling(): boolean {
    console.log('[信令] connectSignaling 开始');
    if (store.connecting || store.isConnected) {
      console.log('[信令] 跳过: 已在连接中或已连接');
      return false;
    }

    const cfg = getConfig();
    console.log('[信令] 配置:', JSON.stringify(cfg));
    const serverIp = cfg.discovered_server_ip || cfg.server_ip;
    const serverPort = cfg.discovered_server_port || cfg.server_port;
    console.log(`[信令] serverIp=${serverIp}, serverPort=${serverPort}, wsPort=${serverPort + 2}`);

    if (!serverIp || serverIp === '127.0.0.1') {
      const reason = serverIp === '127.0.0.1' ? '请先在设置中配置教师端IP' : '缺少教师端IP';
      console.warn('[信令] IP 无效:', reason);
      store.setConnectionError(reason);
      store.setDisconnectReason(reason);
      return false;
    }

    disconnectSignaling();

    store.setConnecting(true);
    store.setConnectionError(null);

    const wsUrl = `ws://${serverIp}:${serverPort + 2}/ws`;
    console.log(`[信令] 正在连接 WebSocket: ${wsUrl}`);

    try {
      ws = new WebSocket(wsUrl);

      ws.onopen = () => {
        console.log(`[信令] ✅ WebSocket 已连接: ${wsUrl}`);
        store.setConnected(true);
        store.setConnecting(false);
        store.resetReconnectAttempts();

        sendRegister();
        startHeartbeat();
        reportCapability();
      };

      ws.onmessage = (event: MessageEvent) => {
        try {
          const msg: SignalingMessage = JSON.parse(event.data);
          console.log('[信令] 收到消息:', msg.type);
          handleMessage(msg);
        } catch (e) {
          console.warn('[信令] 消息解析失败:', e);
        }
      };

      ws.onerror = (e) => {
        console.error('[信令] ❌ WebSocket 连接错误:', e);
        store.setConnectionError('连接错误');
        store.setConnected(false);
        store.setConnecting(false);
      };

      ws.onclose = (e) => {
        console.log(`[信令] 连接断开 code=${e.code} reason=${e.reason}`);
        store.setConnected(false);
        store.setConnecting(false);
        stopHeartbeat();
        stopAllPushStreams();
        scheduleReconnect();
      };

      return true;
    } catch (err) {
      store.setConnectionError((err as Error).message);
      store.setConnecting(false);
      console.error('[信令] 连接失败:', err);
      return false;
    }
  }

  function disconnectSignaling() {
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    stopHeartbeat();
    if (ws) {
      try {
        ws.onclose = null;
        ws.close();
      } catch { }
      ws = null;
    }
    store.setConnected(false);
    store.setConnecting(false);
  }

  function sendRegister() {
    if (ws?.readyState === WebSocket.OPEN) {
      const cfg = getConfig();
      ws.send(JSON.stringify({
        type: 'register',
        receiverId: cfg.receiver_id,
        name: 'Android接收端',
        capabilities: store.capabilities,
        timestamp: Date.now(),
      }));
    }
  }

  function reportCapability() {
    if (ws?.readyState !== WebSocket.OPEN) return;
    const cfg = getConfig();
    ws.send(JSON.stringify({
      type: 'capability-report',
      receiverId: cfg.receiver_id,
      cameraEnabled: store.cameraEnabled,
      remoteDesktopEnabled: store.remoteDesktopEnabled,
      audioEnabled: store.audioEnabled,
      handRaised: store.handRaised,
      timestamp: Date.now(),
    }));
  }

  function handleMessage(msg: SignalingMessage) {
    switch (msg.type) {
      case 'live_stream_started':
        handleLiveStreamStarted(msg);
        break;
      case 'live_stream_stopped':
        handleLiveStreamStopped();
        break;
      case 'live_stream_updated':
        handleLiveStreamUpdated(msg);
        break;
      case 'capability-change':
        handleCapabilityChange(msg);
        break;
      case 'power-command':
        handlePowerCommand(msg);
        break;
      case 'network-quality-request':
        handleNetworkQualityRequest();
        break;
      case 'pong':
        break;
      case 'enter_annotation_mode':
        store.setAnnotationMode(true);
        break;
      case 'exit_annotation_mode':
        store.setAnnotationMode(false);
        break;
      case 'show_annotation':
        break;
      case 'hide_annotation':
        break;
      case 'toggle_annotation':
        store.setAnnotationMode(!store.annotationMode);
        break;
      case 'toolbar_command':
        break;
      default:
        console.log(`[信令] 收到未知消息类型: ${msg.type}`);
    }
  }

  function parseTcpEndpoint(value: unknown): { host: string; port: number } | null {
    if (typeof value !== 'string') return null;
    // tcp://host:port[/path], including IPv6 in brackets. 信令可能带有空白，
    // 统一在入口处 trim，避免把 TCP 地址误判成 FLV。
    const normalized = value.trim();
    const match = normalized.match(/^tcp:\/\/(\[[^\]]+\]|[^/:]+):(\d+)/i);
    if (!match) return null;
    const port = Number(match[2]);
    if (!Number.isInteger(port) || port < 1 || port > 65535) return null;
    return { host: match[1].replace(/^\[|\]$/g, ''), port };
  }

  function formatTcpEndpoint(host: string, port: number): string {
    const normalizedHost = host.trim().replace(/^\[|\]$/g, '');
    const displayHost = normalizedHost.includes(':') ? `[${normalizedHost}]` : normalizedHost;
    return `tcp://${displayHost}:${port}`;
  }

  function getH264Endpoint(msg: SignalingMessage, streamInfo: Record<string, any>) {
    // 优先使用明确的 TCP URL；teacher_ip + port 可能来自旧消息，端口未必
    // 是 H.264 私有协议端口。
    const explicitEndpoint = parseTcpEndpoint(streamInfo.tcp_url)
      || parseTcpEndpoint(streamInfo.mjpeg_url)
      || parseTcpEndpoint(streamInfo.flv_url)
      || parseTcpEndpoint(msg.url);
    if (explicitEndpoint) return explicitEndpoint;

    const host = String(streamInfo.teacher_ip || streamInfo.host || '').trim();
    const port = Number(streamInfo.port);
    if (host && Number.isInteger(port) && port > 0 && port <= 65535) {
      return { host, port };
    }
    return null;
  }

  function isH264TcpStream(msg: SignalingMessage, streamInfo: Record<string, any>): boolean {
    const mode = String(msg.liveMode || streamInfo.mode || '').trim().toLowerCase();
    const codec = String(streamInfo.codec || '').trim().toLowerCase();
    const streamFormat = String(streamInfo.streamFormat || streamInfo.stream_format || '').trim().toLowerCase();
    const urls = [streamInfo.tcp_url, streamInfo.mjpeg_url, streamInfo.flv_url, msg.url]
      .filter((value): value is string => typeof value === 'string')
      .map((value) => value.trim().toLowerCase());
    return mode === 'h264_tcp'
      || mode === 'tcp_h264'
      || codec === 'avc'
      || codec === 'h264'
      || streamFormat === 'annex-b'
      || urls.some((url) => url.startsWith('tcp://'));
  }

  function applyLiveStream(msg: SignalingMessage, setStreaming: boolean) {
    const streamInfo = (msg.streamInfo || {}) as Record<string, any>;
    const mode = String(msg.liveMode || streamInfo.mode || '').trim().toLowerCase();

    if (isH264TcpStream(msg, streamInfo)) {
      const endpoint = getH264Endpoint(msg, streamInfo);
      if (!endpoint) {
        console.warn('[信令] H.264 TCP 直播缺少有效 host/port:', streamInfo);
        return;
      }
      const tcpUrl = formatTcpEndpoint(endpoint.host, endpoint.port);
      console.log(`[信令] H.264 TCP 直播: ${tcpUrl}`);
      store.setLiveStreamUrl(tcpUrl);
      store.setLiveMode('h264_tcp');
      if (setStreaming) store.setStreaming(true);
      return;
    }

    let url = '';
    let liveMode: LiveMode = 'mjpeg';

    if (streamInfo && Object.keys(streamInfo).length > 0) {
      let mjpegUrl = streamInfo.mjpeg_url || '';

      // 兼容旧版 TCP/MJPEG 服务端：mode=tcp 时地址是 HTTP multipart 流。
      if (mode === 'tcp' && streamInfo.teacher_ip && streamInfo.port && !mjpegUrl) {
        mjpegUrl = `http://${streamInfo.teacher_ip}:${streamInfo.port}/live/canvas.mjpeg`;
      }

      if (mjpegUrl) {
        url = mjpegUrl;
        liveMode = 'mjpeg';
      } else if (streamInfo.flv_url) {
        url = streamInfo.flv_url;
        liveMode = 'flv';
      } else {
        url = (msg.url as string) || '';
        liveMode = 'mjpeg';
      }
    } else {
      url = (msg.url as string) || '';
      liveMode = 'mjpeg';
    }

    console.log(`[信令] 直播流: url=${url}, mode=${liveMode}`);
    if (url) store.setLiveStreamUrl(url);
    store.setLiveMode(liveMode);
    if (setStreaming) store.setStreaming(true);
  }

  function handleLiveStreamStarted(msg: SignalingMessage) {
    applyLiveStream(msg, true);
  }

  function handleLiveStreamStopped() {
    store.setStreaming(false);
    store.setLiveStreamUrl('');
  }

  function handleLiveStreamUpdated(msg: SignalingMessage) {
    // 更新事件也可能是在错过 started 后到达的第一条直播消息。
    applyLiveStream(msg, true);
  }

  function handleCapabilityChange(msg: SignalingMessage) {
    const capability = msg.capability as string;
    const enabled = msg.enabled as boolean;

    const cfg = getConfig();
    if (!cfg.allow_remote_desktop && capability === 'remoteDesktop' && enabled) {
      console.warn('[信令] 未允许远程桌面');
      return;
    }

    switch (capability) {
      case 'camera':
        store.setCameraEnabled(enabled);
        break;
      case 'remoteDesktop':
        store.setRemoteDesktopEnabled(enabled);
        break;
      case 'audio':
        store.setAudioEnabled(enabled);
        break;
      case 'handRaise':
        store.handRaised = enabled;
        break;
    }
    reportCapability();
  }

  function handlePowerCommand(msg: SignalingMessage) {
    console.log(`[电源命令] 收到: action=${msg.action}`);
  }

  function handleNetworkQualityRequest() {
    if (ws?.readyState !== WebSocket.OPEN) return;
    const cfg = getConfig();
    const quality = store.isConnected ? 'good' : 'offline';
    ws.send(JSON.stringify({
      type: 'network-quality',
      quality,
      receiverId: cfg.receiver_id,
      timestamp: Date.now(),
    }));
  }

  function startHeartbeat() {
    if (heartbeatTimer) return;
    heartbeatTimer = setInterval(() => {
      if (ws?.readyState === WebSocket.OPEN) {
        const cfg = getConfig();
        ws.send(JSON.stringify({
          type: 'ping',
          receiverId: cfg.receiver_id,
          timestamp: Date.now(),
        }));
      }
    }, store.heartbeatInterval);
  }

  function stopHeartbeat() {
    if (heartbeatTimer) {
      clearInterval(heartbeatTimer);
      heartbeatTimer = null;
    }
  }

  function scheduleReconnect() {
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
    }
    if (store.reconnectAttempts >= store.maxReconnectAttempts) {
      store.setDisconnectReason('连接次数过多，已停止重试');
      console.warn('[信令] 达到最大重连次数');
      return;
    }
    store.incrementReconnectAttempts();
    store.setDisconnectReason(`正在重连... (${store.reconnectAttempts}/${store.maxReconnectAttempts})`);
    reconnectTimer = setTimeout(() => {
      connectSignaling();
    }, store.reconnectInterval);
  }

  function requestReconnect() {
    store.resetReconnectAttempts();
    disconnectSignaling();
    setTimeout(() => {
      connectSignaling();
    }, 500);
  }

  function toggleHand() {
    if (!store.isConnected) {
      console.warn('[举手] 未连接教师端');
      return;
    }
    if (ws?.readyState !== WebSocket.OPEN) {
      console.warn('[举手] WebSocket 未连接');
      return;
    }
    store.toggleHand();
    const cfg = getConfig();
    ws.send(JSON.stringify({
      type: store.handRaised ? 'hand_raise' : 'hand_lower',
      receiverId: cfg.receiver_id,
      raised: store.handRaised,
      timestamp: Date.now(),
    }));
  }

  function stopAllPushStreams() {
    store.setCameraEnabled(false);
    store.setRemoteDesktopEnabled(false);
    store.setAudioEnabled(false);
  }

  function showFloatBarTemporarily() {
    store.setShowFloatBar(true);
    if (floatBarTimer) {
      clearTimeout(floatBarTimer);
    }
    floatBarTimer = setTimeout(() => {
      store.setShowFloatBar(false);
    }, 3000);
  }

  function showStatusTemporarily() {
    store.setShowStatus(true);
    if (statusTimer) {
      clearTimeout(statusTimer);
    }
    statusTimer = setTimeout(() => {
      store.setShowStatus(false);
    }, 3000);
  }

  function cleanup() {
    disconnectSignaling();
    stopAllPushStreams();
    if (floatBarTimer) {
      clearTimeout(floatBarTimer);
      floatBarTimer = null;
    }
    if (statusTimer) {
      clearTimeout(statusTimer);
      statusTimer = null;
    }
  }

  return {
    isConnecting,
    connectSignaling,
    disconnectSignaling,
    startHeartbeat,
    stopHeartbeat,
    scheduleReconnect,
    requestReconnect,
    toggleHand,
    reportCapability,
    showFloatBarTemporarily,
    showStatusTemporarily,
    cleanup,
  };
}
