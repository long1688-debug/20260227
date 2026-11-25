const { WebSocketServer } = require('ws');
const { castStreams, castSessions, broadcastCastEvent } = require('./state');

function getCastStream(sessionId, create = false) {
  let s = castStreams.get(sessionId);
  if (!s && create) {
    s = {
      pusher: null,
      pullers: new Set(),
      codec: null,
      mode: 'webm',
      jpegWidth: 0,
      jpegHeight: 0,
      jpegFps: 0,
      lastActive: Date.now(),
      initSegment: null
    };
    castStreams.set(sessionId, s);
  }
  return s;
}

function forwardToPullers(stream, data, isBinary = false) {
  if (!stream || stream.pullers.size === 0) return;
  for (const ws of stream.pullers) {
    try {
      if (ws.readyState === 1) {
        if (isBinary) ws.send(data, { binary: true });
        else ws.send(data);
      }
    } catch (e) {
      console.warn('[投屏WS] 转发失败:', e.message);
    }
  }
}

function notifyPullers(stream, message) {
  if (!stream) return;
  const msg = JSON.stringify(message);
  for (const ws of stream.pullers) {
    try { if (ws.readyState === 1) ws.send(msg); } catch (e) { }
  }
}

function isWebMInitSegment(data) {
  if (!Buffer.isBuffer(data) || data.length < 4) return false;
  return data[0] === 0x1A && data[1] === 0x45 && data[2] === 0xDF && data[3] === 0xA3;
}

function attachCastWebSocketServer(server, protocol = 'wss') {
  const wss = new WebSocketServer({ noServer: true });
  server.on('upgrade', (req, socket, head) => {
    const url = new URL(req.url, `http://localhost`);
    const path = url.pathname;
    if (!path.startsWith('/ws/cast-push/') && !path.startsWith('/ws/cast-play/')) {
      return;
    }
    wss.handleUpgrade(req, socket, head, (ws) => {
      wss.emit('connection', ws, req);
    });
  });

  wss.on('connection', (ws, req) => {
    const url = new URL(req.url, `http://localhost`);
    const path = url.pathname;
    const isPush = path.startsWith('/ws/cast-push/');
    const sessionId = path.split('/').pop();

    if (!sessionId) {
      ws.close(1008, '缺少 sessionId');
      return;
    }

    const stream = getCastStream(sessionId, true);
    stream.lastActive = Date.now();

    if (isPush) {
      if (stream.pusher && stream.pusher.readyState === 1) {
        ws.close(1008, '该会话已有推流端');
        return;
      }
      stream.pusher = ws;
      console.log(`[投屏WS] 推流端连接: ${sessionId}`);
      ws.on('message', (data, isBinary) => {
        stream.lastActive = Date.now();
        if (isBinary) {
          if (stream.mode === 'jpeg') {
            forwardToPullers(stream, data, true);
          } else {
            if (!stream.initSegment) {
              if (isWebMInitSegment(data)) {
                stream.initSegment = Buffer.from(data);
                console.log(`[投屏WS] 缓冲初始化段: ${data.length} 字节 (${sessionId})`);
              } else {
                stream.initSegment = Buffer.from(data);
                console.log(`[投屏WS] 缓冲首个 chunk: ${data.length} 字节, hex: ${data.slice(0, 8).toString('hex')} (${sessionId})`);
              }
            }
            forwardToPullers(stream, data, true);
          }
        } else {
          try {
            const msg = JSON.parse(data.toString());
            if (msg.type === 'init') {
              if (msg.mode === 'jpeg') {
                stream.mode = 'jpeg';
                stream.jpegWidth = msg.width;
                stream.jpegHeight = msg.height;
                stream.jpegFps = msg.fps;
                stream.codec = 'image/jpeg';
                console.log(`[投屏WS] JPEG 模式: ${msg.width}x${msg.height}@${msg.fps}fps, quality=${msg.quality} (${sessionId})`);
                notifyPullers(stream, { type: 'init', mode: 'jpeg', width: msg.width, height: msg.height, fps: msg.fps });
              } else {
                stream.mode = 'webm';
                stream.codec = msg.codec || 'video/webm;codecs=vp8';
                console.log(`[投屏WS] WebM 编码: ${stream.codec} (${sessionId})`);
                notifyPullers(stream, { type: 'init', codec: stream.codec });
              }
            } else if (msg.type === 'end') {
              notifyPullers(stream, { type: 'ended' });
            }
          } catch (e) { }
        }
      });
      ws.on('close', () => {
        if (stream.pusher === ws) stream.pusher = null;
        notifyPullers(stream, { type: 'ended' });
        console.log(`[投屏WS] 推流端断开: ${sessionId}`);
        cleanupCastStreamIfEmpty(sessionId);
      });
      ws.on('error', () => {
        if (stream.pusher === ws) stream.pusher = null;
      });
    } else {
      stream.pullers.add(ws);
      console.log(`[投屏WS] 拉流端连接: ${sessionId} (当前 ${stream.pullers.size} 个)`);

      if (stream.pusher && stream.pusher.readyState === 1) {
        if (stream.mode === 'jpeg' && stream.codec === 'image/jpeg') {
          ws.send(JSON.stringify({
            type: 'init',
            mode: 'jpeg',
            width: stream.jpegWidth,
            height: stream.jpegHeight,
            fps: stream.jpegFps
          }));
        } else if (stream.codec) {
          ws.send(JSON.stringify({ type: 'init', codec: stream.codec }));
          if (stream.initSegment) {
            try {
              ws.send(stream.initSegment, { binary: true });
              console.log(`[投屏WS] 重放初始化段: ${stream.initSegment.length} 字节 → 拉流端 (${sessionId})`);
            } catch (e) {
              console.warn('[投屏WS] 重放初始化段失败:', e.message);
            }
          }
          try {
            stream.pusher.send(JSON.stringify({ type: 'puller-joined' }));
          } catch (e) { }
        } else {
          ws.send(JSON.stringify({ type: 'waiting' }));
        }
      } else {
        ws.send(JSON.stringify({ type: 'waiting' }));
      }

      ws.on('message', () => { });
      ws.on('close', () => {
        stream.pullers.delete(ws);
        console.log(`[投屏WS] 拉流端断开: ${sessionId} (剩余 ${stream.pullers.size} 个)`);
        cleanupCastStreamIfEmpty(sessionId);
      });
      ws.on('error', () => {
        stream.pullers.delete(ws);
      });
    }
  });

  return wss;
}

function cleanupCastStreamIfEmpty(sessionId) {
  const stream = castStreams.get(sessionId);
  if (!stream) return;
  if ((!stream.pusher || stream.pusher.readyState !== 1) && stream.pullers.size === 0) {
    castStreams.delete(sessionId);
  }
}

const CAST_SESSION_EXPIRE_MS = 5 * 60 * 1000;

function cleanupExpiredCastSessions() {
  const now = Date.now();
  let deletedCount = 0;
  for (const [id, session] of castSessions.entries()) {
    if (session.status === 'waiting' && (now - session.created_at) > CAST_SESSION_EXPIRE_MS) {
      castSessions.delete(id);
      deletedCount++;
    }
  }
  if (deletedCount > 0) {
    console.log(`[投屏] 自动清理过期会话: ${deletedCount}个`);
  }
}

function cleanupAllWaitingSessions() {
  let deletedCount = 0;
  for (const [id, session] of castSessions.entries()) {
    if (session.status === 'waiting') {
      castSessions.delete(id);
      deletedCount++;
    }
  }
  if (deletedCount > 0) {
    console.log(`[投屏] 启动清理: 已清除 ${deletedCount} 个历史等待中会话`);
  } else {
    console.log('[投屏] 启动清理: 无历史等待中会话');
  }
}

module.exports = {
  getCastStream,
  forwardToPullers,
  notifyPullers,
  isWebMInitSegment,
  attachCastWebSocketServer,
  cleanupCastStreamIfEmpty,
  cleanupExpiredCastSessions,
  cleanupAllWaitingSessions,
  CAST_SESSION_EXPIRE_MS,
};
