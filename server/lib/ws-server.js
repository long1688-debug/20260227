const crypto = require('crypto');
const { WebSocketServer } = require('ws');
const serverMonitor = require('../services/server-monitor');
const { CONFIG, examSession, webrtcClients, webrtcMeetings, getCurrentLiveBroadcast, setWsServer } = require('./state');
const { dataStore } = require('./data-store');

function createWebSocketServer() {
  const wss = new WebSocketServer({ port: CONFIG.wsPort, host: '0.0.0.0' });

  const clients = new Set();
  const clientSessions = new Map();

  wss.on('connection', (ws, req) => {
    const pathname = new URL(req.url, 'http://localhost').pathname;
    if (pathname === '/webrtc') {
      handleWebRTCSignalingConnection(ws, req);
      return;
    }

    const clientId = `client_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`;
    ws.clientId = clientId;

    console.log(`[WebSocket] 客户端连接：${clientId}`);
    clients.add(ws);

    serverMonitor.log('info', 'WebSocket', `客户端连接：${clientId}`);

    ws.send(JSON.stringify({
      type: 'welcome',
      clientId: clientId,
      serverTime: new Date().toISOString(),
      message: '欢迎连接到实训教学系统'
    }));

    ws.on('message', (message) => {
      try {
        const data = JSON.parse(message);
        const receiverTypes = ['register', 'ping', 'capability-report', 'hand_raise', 'hand_lower', 'network-quality', 'live_stream_started', 'live_stream_stopped', 'live_stream_updated'];

        if (receiverTypes.includes(data.type)) {
          if (data.type === 'register') {
            ws.receiverId = data.receiverId;
            ws.receiverName = data.name || '未命名接收端';
            ws.receiverCapabilities = data.capabilities || {};
            console.log(`[WebSocket] 接收端注册: ${data.receiverId} (${ws.receiverName})`);

            const currentLiveBroadcast = getCurrentLiveBroadcast();
            if (currentLiveBroadcast && ws.readyState === 1) {
              ws.send(JSON.stringify(currentLiveBroadcast));
              console.log(`[WebSocket] 已向晚注册接收端补发直播状态: ${data.receiverId}`);
            }
          }
          if (data.type === 'ping') {
            ws.send(JSON.stringify({ type: 'pong', timestamp: Date.now() }));
            return;
          }
          data.clientId = clientId;
          const broadcast = JSON.stringify(data);
          clients.forEach(c => {
            if (c !== ws && c.readyState === 1) {
              c.send(broadcast);
            }
          });
        } else {
          handleMessage(ws, clientId, data, clientSessions);
        }
      } catch (error) {
        console.error(`[${clientId}] 消息解析错误:`, error);
        ws.send(JSON.stringify({
          type: 'error',
          message: '消息解析失败'
        }));
      }
    });

    ws.on('close', () => {
      console.log(`[WebSocket] 客户端断开：${clientId}`);
      clients.delete(ws);
      clientSessions.delete(clientId);

      if (ws.receiverId) {
        const disconnectMsg = JSON.stringify({
          type: 'receiver_disconnected',
          receiverId: ws.receiverId,
          timestamp: Date.now()
        });
        clients.forEach(c => {
          if (c !== ws && c.readyState === 1) {
            c.send(disconnectMsg);
          }
        });
      }

      serverMonitor.log('info', 'WebSocket', `客户端断开：${clientId}`);
    });

    ws.on('error', (error) => {
      console.error(`[${clientId}] WebSocket 错误:`, error.message);
    });

    ws.lastActivity = Date.now();
    ws.on('message', () => { ws.lastActivity = Date.now(); });
  });

  const interval = setInterval(() => {
    const now = Date.now();
    const timeout = 60000;
    wss.clients.forEach(ws => {
      if (now - ws.lastActivity > timeout) {
        console.log(`[WebSocket] 客户端 ${ws.clientId} 心跳超时，断开连接`);
        return ws.terminate();
      }
    });
  }, 30000);

  wss.on('close', () => clearInterval(interval));

  return {
    broadcast: (message, exclude = null) => {
      const msg = JSON.stringify(message);
      clients.forEach(client => {
        if (client !== exclude && client.readyState === 1) {
          client.send(msg);
        }
      });
    },
    sendToClient: (clientId, message) => {
      clients.forEach(client => {
        if (client.clientId === clientId && client.readyState === 1) {
          client.send(JSON.stringify(message));
        }
      });
    }
  };
}

function handleWebRTCSignalingConnection(ws, req) {
  const socketId = `rtc_${Date.now()}_${Math.random().toString(36).slice(2, 11)}`;
  console.log(`[视频会议] 信令连接: ${socketId} (${req.socket.remoteAddress || 'unknown'})`);

  webrtcClients.set(socketId, {
    ws,
    participantId: null,
    meetingId: null
  });

  ws.send(JSON.stringify({
    type: 'connected',
    socketId
  }));

  ws.lastActivity = Date.now();
  ws.on('message', (message) => {
    ws.lastActivity = Date.now();
    try {
      const data = JSON.parse(message);
      handleWebRTCSignalingMessage(socketId, data);
    } catch (error) {
      console.error(`[视频会议] 信令消息解析失败:`, error.message);
      ws.send(JSON.stringify({ type: 'error', message: '消息解析失败' }));
    }
  });

  ws.on('close', () => {
    handleWebRTCSignalingDisconnect(socketId);
  });

  ws.on('error', (error) => {
    console.error(`[视频会议] 信令连接错误:`, error.message);
  });
}

function handleWebRTCSignalingMessage(socketId, message) {
  const client = webrtcClients.get(socketId);
  if (!client) {
    console.warn(`[视频会议] 未知客户端: ${socketId}`);
    return;
  }

  switch (message.type) {
    case 'join':
      handleWebRTCJoin(socketId, message);
      break;
    case 'offer':
    case 'answer':
    case 'ice-candidate':
      forwardWebRTCMessage(socketId, message);
      break;
    case 'leave':
      handleWebRTCLeave(socketId);
      break;
    default:
      console.log(`[视频会议] 未知消息类型: ${message.type}`);
  }
}

function handleWebRTCJoin(socketId, message) {
  const client = webrtcClients.get(socketId);
  const { meetingId, meetingName, password } = message;

  if (!meetingId) {
    client.ws.send(JSON.stringify({ type: 'error', message: '缺少会议ID' }));
    return;
  }

  let meeting = webrtcMeetings.get(meetingId);
  if (!meeting) {
    meeting = {
      id: meetingId,
      name: meetingName || `会议-${meetingId.slice(-4)}`,
      password: password || '',
      participants: new Set(),
      createdAt: new Date()
    };
    webrtcMeetings.set(meetingId, meeting);
    console.log(`[视频会议] 创建新会议: ${meeting.name} (${meetingId})`);
  } else if (meeting.password && meeting.password !== password) {
    client.ws.send(JSON.stringify({ type: 'error', message: '会议密码错误' }));
    return;
  }

  const participantId = `participant-${crypto.randomUUID().slice(0, 8)}`;
  client.participantId = participantId;
  client.meetingId = meetingId;

  meeting.participants.add(socketId);

  client.ws.send(JSON.stringify({
    type: 'joined',
    from: participantId,
    meetingId,
    meetingName: meeting.name
  }));

  broadcastToWebRTCMeeting(meetingId, {
    type: 'participant-joined',
    from: participantId,
    name: message.name || `参会者-${participantId.slice(-4)}`,
    timestamp: new Date().toISOString()
  }, socketId);

  const participantList = Array.from(meeting.participants)
    .filter(id => id !== socketId)
    .map(id => ({
      participantId: webrtcClients.get(id)?.participantId,
      socketId: id
    }));

  client.ws.send(JSON.stringify({
    type: 'participants',
    participants: participantList
  }));

  console.log(`[视频会议] ${participantId} 加入会议 ${meetingId}`);
}

function forwardWebRTCMessage(socketId, message) {
  const client = webrtcClients.get(socketId);
  const { type, to } = message;

  if (!to) {
    console.warn(`[视频会议] 消息缺少目标: ${type}`);
    return;
  }

  const targetSocketId = Array.from(webrtcClients.keys()).find(id =>
    webrtcClients.get(id)?.participantId === to
  );

  if (!targetSocketId) {
    console.warn(`[视频会议] 目标客户端不存在: ${to}`);
    return;
  }

  const targetClient = webrtcClients.get(targetSocketId);
  if (targetClient && targetClient.ws.readyState === 1) {
    targetClient.ws.send(JSON.stringify({
      ...message,
      from: client.participantId || socketId
    }));
    console.log(`[视频会议] 转发 ${type} 消息: ${client.participantId || socketId} -> ${to}`);
  }
}

function handleWebRTCLeave(socketId) {
  const client = webrtcClients.get(socketId);

  if (client && client.meetingId && client.participantId) {
    const { meetingId, participantId } = client;

    const meeting = webrtcMeetings.get(meetingId);
    if (meeting) {
      meeting.participants.delete(socketId);
      broadcastToWebRTCMeeting(meetingId, {
        type: 'participant-left',
        from: participantId,
        timestamp: new Date().toISOString()
      }, socketId);

      if (meeting.participants.size === 0) {
        webrtcMeetings.delete(meetingId);
        console.log(`[视频会议] 会议已删除: ${meetingId}`);
      }
    }

    client.ws.send(JSON.stringify({ type: 'left', meetingId }));
    client.participantId = null;
    client.meetingId = null;
    console.log(`[视频会议] ${participantId} 离开会议 ${meetingId}`);
  }
}

function handleWebRTCSignalingDisconnect(socketId) {
  const client = webrtcClients.get(socketId);

  if (client) {
    if (client.meetingId && client.participantId) {
      const meeting = webrtcMeetings.get(client.meetingId);
      if (meeting) {
        meeting.participants.delete(socketId);
        broadcastToWebRTCMeeting(client.meetingId, {
          type: 'participant-left',
          from: client.participantId,
          timestamp: new Date().toISOString()
        }, socketId);

        if (meeting.participants.size === 0) {
          webrtcMeetings.delete(client.meetingId);
          console.log(`[视频会议] 会议已删除: ${client.meetingId}`);
        }
      }
    }

    webrtcClients.delete(socketId);
    console.log(`[视频会议] 信令客户端断开: ${socketId}`);
  }
}

function broadcastToWebRTCMeeting(meetingId, message, excludeSocketId = null) {
  const meeting = webrtcMeetings.get(meetingId);
  if (!meeting) return;

  meeting.participants.forEach(socketId => {
    if (socketId !== excludeSocketId) {
      const client = webrtcClients.get(socketId);
      if (client && client.ws.readyState === 1) {
        client.ws.send(JSON.stringify(message));
      }
    }
  });
}

function handleMessage(ws, clientId, data, clientSessions) {
  const { type, ...payload } = data;

  switch (type) {
    case 'frame_analysis':
      handleVisionAnalysis(ws, clientId, payload);
      break;
    case 'evaluation_request':
      handleEvaluationRequest(ws, clientId, payload);
      break;
    case 'student_action':
      handleStudentAction(ws, clientId, payload);
      break;
    default:
      ws.send(JSON.stringify({
        type: 'unknown_type',
        message: `未知的消息类型：${type}`
      }));
  }
}

function handleVisionAnalysis(ws, clientId, data) {
  const { detections, studentId, operationType } = data;
  const analysis = analyzeDetections(detections);

  dataStore.saveVisionResult({
    clientId,
    studentId,
    operationType,
    detections,
    analysis
  });

  ws.send(JSON.stringify({
    type: 'vision_analysis_result',
    timestamp: new Date().toISOString(),
    data: {
      detectionCount: detections?.length || 0,
      analysis,
      suggestions: generateSuggestions(analysis)
    }
  }));
}

function analyzeDetections(detections = []) {
  const DANGEROUS_TOOLS = ['knife', 'scissors', 'baseball bat', 'fork', 'hammer', 'screwdriver'];
  const TOOLS = ['knife', 'scissors', 'fork', 'spoon', 'cup', 'bottle', 'cell phone', 'laptop'];

  const analysis = {
    objectCount: 0,
    personCount: 0,
    toolCount: 0,
    dangerousObjects: [],
    safetyScore: 100,
    poseScore: 0,
    complianceScore: 100
  };

  detections.forEach(det => {
    const type = det.type || 'object';

    if (type === 'object') {
      analysis.objectCount++;

      if (det.class === 'person') {
        analysis.personCount++;
      } else if (TOOLS.includes(det.class)) {
        analysis.toolCount++;
      }

      if (DANGEROUS_TOOLS.includes(det.class)) {
        analysis.dangerousObjects.push({
          class: det.class,
          score: det.score,
          bbox: det.bbox
        });
        analysis.safetyScore -= 20;
      }
    } else if (type === 'pose') {
      analysis.poseScore = det.score || 0;
    }
  });

  analysis.safetyScore = Math.max(0, analysis.safetyScore);
  analysis.complianceScore = analysis.dangerousObjects.length === 0 ? 100 : 100 - (analysis.dangerousObjects.length * 25);

  return analysis;
}

function generateSuggestions(analysis) {
  const suggestions = [];

  if (analysis.dangerousObjects.length > 0) {
    suggestions.push({
      type: 'warning',
      message: `检测到 ${analysis.dangerousObjects.length} 个危险物品，请注意安全操作`,
      level: 'high'
    });
  }

  if (analysis.personCount === 0) {
    suggestions.push({
      type: 'info',
      message: '未检测到人员，请确保在摄像头范围内操作',
      level: 'medium'
    });
  }

  if (analysis.safetyScore < 80) {
    suggestions.push({
      type: 'alert',
      message: '安全评分较低，请检查操作规范',
      level: 'high'
    });
  }

  return suggestions;
}

function handleEvaluationRequest(ws, clientId, data) {
  const { studentId, operationId, stepId } = data;
  const evaluations = dataStore.getEvaluations(studentId, 10);

  ws.send(JSON.stringify({
    type: 'evaluation_response',
    timestamp: new Date().toISOString(),
    data: {
      studentId,
      operationId,
      history: evaluations,
      averageScore: evaluations.length > 0
        ? evaluations.reduce((sum, e) => sum + (e.score || 0), 0) / evaluations.length
        : 0
    }
  }));
}

function handleStudentAction(ws, clientId, data) {
  const { studentId, action, operationStep } = data;
  console.log(`[学生操作] ${studentId}: ${action} - 步骤：${operationStep}`);

  ws.send(JSON.stringify({
    type: 'action_ack',
    timestamp: new Date().toISOString(),
    data: {
      studentId,
      action,
      received: true
    }
  }));
}

module.exports = { createWebSocketServer };
