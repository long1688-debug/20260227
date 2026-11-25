const crypto = require('crypto');
const os = require('os');
const path = require('path');
const { CONFIG, castSessions, broadcastCastEvent } = require('../lib/state');
const { sendJSON, parseBody, getLocalIP, fixIceCandidateLines } = require('../lib/utils');
const { sanitizeSdp } = require('../services/sdp-sanitizer');

module.exports = async function (req, res, pathname, url, extra) {
  const { isHttpsRequest, requestProtocol, requestPort } = extra;

  if (pathname === '/api/cast-sessions' && req.method === 'GET') {
    const sessions = Array.from(castSessions.values());
    sendJSON(res, { success: true, data: sessions });
    return true;
  }

  if (pathname === '/api/cast-sessions' && req.method === 'DELETE') {
    const statusFilter = url.searchParams.get('status') || 'waiting';
    let deletedCount = 0;
    for (const [id, session] of castSessions.entries()) {
      if (statusFilter === 'all' || session.status === statusFilter) {
        castSessions.delete(id);
        deletedCount++;
      }
    }
    console.log(`[投屏] 批量删除会话: ${deletedCount}个 (status=${statusFilter})`);
    sendJSON(res, { success: true, message: `已删除${deletedCount}个会话`, deleted_count: deletedCount });
    return true;
  }

  if (pathname === '/api/cast-sessions' && req.method === 'POST') {
    const body = await parseBody(req);
    const serverIp = req.headers.host?.split(':')[0] || getLocalIP();
    const httpsPort = CONFIG.httpsPort;

    let existingSession = null;
    for (const [id, session] of castSessions.entries()) {
      if (session.status === 'waiting') {
        existingSession = session;
        break;
      }
    }

    if (existingSession) {
      existingSession.device_name = body.device_name || existingSession.device_name;
      console.log(`[投屏] 复用已有会话: ${existingSession.session_id}, streamId: ${existingSession.stream_id}`);
      sendJSON(res, { success: true, data: existingSession });
    } else {
      const sessionId = `cast_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
      const streamId = `live_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
      const wsProto = requestProtocol === 'https' ? 'wss' : 'ws';
      const wsPort = requestProtocol === 'https' ? httpsPort : CONFIG.httpPort;
      const session = {
        session_id: sessionId,
        stream_id: streamId,
        device_name: body.device_name || '移动设备',
        status: 'waiting',
        ws_push_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-push/${sessionId}`,
        ws_play_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-play/${sessionId}`,
        webrtc_push_url: `${requestProtocol}://${serverIp}:${requestPort}/api/cast-session/${sessionId}/sdp`,
        webrtc_play_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/index/api/webrtc?app=live&stream=${streamId}&type=play`,
        flv_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
        ws_flv_url: `ws://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
        server_http_port: CONFIG.httpPort,
        server_https_port: CONFIG.httpsPort,
        created_at: Date.now()
      };
      castSessions.set(sessionId, session);
      console.log(`[投屏] 新会话已创建: ${sessionId}, streamId: ${streamId}`);
      console.log(`[投屏] WS推流地址: ${session.ws_push_url}`);
      console.log(`[投屏] WS拉流地址: ${session.ws_play_url}`);
      broadcastCastEvent('cast_session_created', { session });
      sendJSON(res, { success: true, data: session });
    }
    return true;
  }

  if (pathname === '/api/cast-session/create' && req.method === 'POST') {
    const body = await parseBody(req);
    const serverIp = req.headers.host?.split(':')[0] || getLocalIP();
    const httpsPort = CONFIG.httpsPort;

    let existingSession = null;
    for (const [id, session] of castSessions.entries()) {
      if (session.status === 'waiting') {
        existingSession = session;
        break;
      }
    }

    if (existingSession) {
      existingSession.device_name = body.device_name || existingSession.device_name;
      console.log(`[投屏] 复用已有会话(手机端): ${existingSession.session_id}, streamId: ${existingSession.stream_id}`);
      sendJSON(res, { success: true, data: existingSession });
    } else {
      const sessionId = `cast_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
      const streamId = `live_${Date.now()}_${crypto.randomBytes(4).toString('hex')}`;
      const wsProto = requestProtocol === 'https' ? 'wss' : 'ws';
      const wsPort = requestProtocol === 'https' ? httpsPort : CONFIG.httpPort;
      const session = {
        session_id: sessionId,
        stream_id: streamId,
        device_name: body.device_name || '移动设备',
        status: 'waiting',
        ws_push_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-push/${sessionId}`,
        ws_play_url: `${wsProto}://${serverIp}:${wsPort}/ws/cast-play/${sessionId}`,
        webrtc_push_url: `${requestProtocol}://${serverIp}:${requestPort}/api/cast-session/${sessionId}/sdp`,
        webrtc_play_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/index/api/webrtc?app=live&stream=${streamId}&type=play`,
        flv_url: `http://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
        ws_flv_url: `ws://${serverIp}:${CONFIG.zlmHttpPort}/live/${streamId}.live.flv`,
        server_http_port: CONFIG.httpPort,
        server_https_port: CONFIG.httpsPort,
        created_at: Date.now()
      };
      castSessions.set(sessionId, session);
      console.log(`[投屏] 新会话已创建(手机端): ${sessionId}, streamId: ${streamId}`);
      console.log(`[投屏] WS推流地址: ${session.ws_push_url}`);
      console.log(`[投屏] WS拉流地址: ${session.ws_play_url}`);
      broadcastCastEvent('cast_session_created', { session });
      sendJSON(res, { success: true, data: session });
    }
    return true;
  }

  if (pathname.match(/^\/api\/cast-session\/[^/]+\/connect$/) && req.method === 'POST') {
    const sessionId = pathname.split('/')[3];
    const session = castSessions.get(sessionId);
    if (session) {
      const body = await parseBody(req);
      session.status = 'connected';
      session.device_name = body.device_name || session.device_name;
      session.connected_at = Date.now();
      console.log(`[投屏] 设备已连接: ${sessionId}, 设备: ${session.device_name}`);
      broadcastCastEvent('cast_session_connected', { session_id: sessionId, device_name: session.device_name });
      sendJSON(res, { success: true, data: session });
    } else {
      sendJSON(res, { success: false, message: '会话不存在' }, 404);
    }
    return true;
  }

  if (pathname.match(/^\/api\/cast-session\/[^/]+\/disconnect$/) && req.method === 'POST') {
    const sessionId = pathname.split('/')[3];
    const session = castSessions.get(sessionId);
    if (session) {
      session.status = 'disconnected';
      session.disconnected_at = Date.now();
      console.log(`[投屏] 设备已断开: ${sessionId}`);
      broadcastCastEvent('cast_session_disconnected', { session_id: sessionId });
      sendJSON(res, { success: true, data: session });
    } else {
      sendJSON(res, { success: false, message: '会话不存在' }, 404);
    }
    return true;
  }

  if (pathname.match(/^\/api\/cast-session\/[^/]+$/) && req.method === 'GET') {
    const sessionId = pathname.split('/')[3];
    const session = castSessions.get(sessionId);
    if (session) {
      sendJSON(res, { success: true, data: session });
    } else {
      sendJSON(res, { success: false, message: '会话不存在' }, 404);
    }
    return true;
  }

  if (pathname.match(/^\/api\/cast-session\/[^/]+$/) && req.method === 'DELETE') {
    const sessionId = pathname.split('/').pop();
    const session = castSessions.get(sessionId);
    if (session) {
      castSessions.delete(sessionId);
      console.log('[投屏] 会话已删除:', sessionId);
      sendJSON(res, { success: true, message: '会话已删除' });
    } else {
      sendJSON(res, { success: false, message: '会话不存在' }, 404);
    }
    return true;
  }

  if (pathname.match(/^\/api\/cast-session\/[^/]+\/sdp$/) && req.method === 'POST') {
    const sessionId = pathname.split('/')[3];
    const session = castSessions.get(sessionId);
    if (!session) {
      sendJSON(res, { success: false, message: '会话不存在' }, 404);
      return true;
    }

    try {
      const body = await parseBody(req);
      const offerSdp = typeof body === 'string' ? body : (body.sdp || JSON.stringify(body));

      try {
        console.log('[投屏] 来自手机的请求头:', JSON.stringify(req.headers || {}));
      } catch (e) {
        console.log('[投屏] 无法序列化请求头');
      }
      console.log(`[投屏] Offer SDP:\n${offerSdp}`);

      const zlmUrl = `http://${CONFIG.zlmHost}:${CONFIG.zlmHttpPort}/index/api/whip?secret=${CONFIG.zlmSecret}&app=live&stream=${session.stream_id}`;
      console.log(`[投屏] 转发 SDP 到 ZLMediaKit (WHIP): ${zlmUrl}`);

      const zlmResp = await fetch(zlmUrl, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/sdp',
          'Host': `${CONFIG.zlmHost}:${CONFIG.zlmHttpPort}`
        },
        body: offerSdp
      });

      console.log(`[投屏] ZLMediaKit 响应状态: ${zlmResp.status}`);
      try {
        const zlmHeaders = {};
        if (zlmResp.headers && typeof zlmResp.headers.forEach === 'function') {
          zlmResp.headers.forEach((v, k) => { zlmHeaders[k] = v; });
        }
        console.log('[投屏] ZLMediaKit 响应头:', zlmHeaders);
      } catch (e) {
        console.log('[投屏] 无法读取 ZLMediaKit 响应头');
      }

      if (!zlmResp.ok) {
        const errText = await zlmResp.text();
        throw new Error(`ZLMediaKit 响应 ${zlmResp.status}: ${errText}`);
      }

      const answerSdp = await zlmResp.text();
      console.log(`[投屏] ZLMediaKit 原始 Answer SDP:\n${answerSdp}`);

      const serverIp = getLocalIP();
      const interfaces = os.networkInterfaces();
      const allLocalIps = new Set();
      for (const name of Object.keys(interfaces)) {
        for (const iface of interfaces[name]) {
          if (iface.family === 'IPv4' && !iface.address.startsWith('127.')) {
            allLocalIps.add(iface.address);
          }
        }
      }

      let finalAnswerSdp = answerSdp;
      for (const ip of allLocalIps) {
        if (ip !== serverIp && !ip.startsWith('127.')) {
          finalAnswerSdp = finalAnswerSdp.split(ip).join(serverIp);
        }
      }
      finalAnswerSdp = finalAnswerSdp
        .replace(/\b127\.0\.0\.1\b/g, serverIp)
        .replace(/\b0\.0\.0\.0\b/g, serverIp);

      finalAnswerSdp = finalAnswerSdp
        .replace(/(a=ice-ufrag:)([^\r\n]*)/g, (m, p1, p2) => p1 + p2.replace(/[^A-Za-z0-9+/]/g, 'A'))
        .replace(/(a=ice-pwd:)([^\r\n]*)/g, (m, p1, p2) => p1 + p2.replace(/[^A-Za-z0-9+/]/g, 'A'));

      finalAnswerSdp = fixIceCandidateLines(finalAnswerSdp, { filterTcpCandidates: true })
        .replace(/(\S)a=candidate:/g, '$1\r\na=candidate:')
        .replace(/a=candidate:candidate\b/gi, 'a=candidate:')
        .replace(/a=candidate:\scandidate\b/gi, 'a=candidate:')
        .trim();

      try {
        const { sanitized, report } = sanitizeSdp(finalAnswerSdp, { filterTcpCandidates: true });
        if (report.tcpFilteredCount > 0) {
          console.log(`[SDP规整] 会话 ${sessionId} 过滤 ${report.tcpFilteredCount} 个 TCP 候选`);
        }
        finalAnswerSdp = sanitized;
      } catch (sanitizeErr) {
        console.error(`[SDP规整] 会话 ${sessionId} 规整失败:`, sanitizeErr.message);
      }

      console.log(`[投屏] 修复后的 Answer SDP:\n${finalAnswerSdp}`);

      session.status = 'streaming';
      session.webrtc_connected = true;

      res.writeHead(200, { 'Content-Type': 'application/sdp' });
      res.end(finalAnswerSdp);

      console.log(`[投屏] SDP 交换成功: ${sessionId}`);
    } catch (error) {
      console.error(`[投屏] SDP 交换失败: ${sessionId}`, error);
      sendJSON(res, { success: false, message: 'SDP 交换失败: ' + error.message }, 500);
    }
    return true;
  }

  return false;
};
