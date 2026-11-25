/**
 * WebRTC 信令服务器
 * 支持多房间、多参与者、P2P 连接建立
 */

const WebSocket = require('ws');
const crypto = require('crypto');

class SignalingServer {
  constructor(config = {}) {
    this.port = config.port || 8082;
    this.rooms = new Map();
    this.clients = new Map();
    this.classrooms = new Map();
    this.groups = new Map();
    this.maxGroups = config.maxGroups || 20;
    this.maxParticipantsPerGroup = config.maxParticipantsPerGroup || 10;
    this.heartbeatInterval = config.heartbeatInterval || 30000;
    this.clientTimeout = config.clientTimeout || 60000;
  }

  start() {
    this.wss = new WebSocket.Server({ port: this.port });

    this.wss.on('connection', (ws, req) => {
      const clientId = this.generateClientId();
      console.log(`[信令] 客户端连接: ${clientId}`);

      this.clients.set(clientId, {
        ws,
        roomId: null,
        participantId: clientId,
        name: `用户-${clientId.slice(-4)}`,
        joinedAt: Date.now(),
        lastHeartbeat: Date.now()
      });

      ws.on('message', (data) => {
        try {
          const message = JSON.parse(data);
          this.handleMessage(clientId, message);
        } catch (error) {
          console.error(`[信令] 消息解析失败:`, error);
        }
      });

      ws.on('close', () => {
        this.handleDisconnect(clientId);
      });

      ws.on('error', (error) => {
        console.error(`[信令] WebSocket 错误: ${clientId}`, error);
      });

      ws.on('pong', () => {
        const client = this.clients.get(clientId);
        if (client) {
          client.lastHeartbeat = Date.now();
        }
      });

      this.send(ws, {
        type: 'connected',
        clientId,
        timestamp: Date.now()
      });
    });

    this.startHeartbeat();
    console.log(`[信令] 服务器已启动，端口: ${this.port}`);
  }

  generateClientId() {
    return crypto.randomBytes(8).toString('hex');
  }

  generateRoomId() {
    return crypto.randomBytes(4).toString('hex').toUpperCase();
  }

  handleMessage(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client) return;

    switch (message.type) {
      case 'ping':
        client.lastHeartbeat = Date.now();
        this.send(client.ws, { type: 'pong', timestamp: Date.now() });
        break;

      case 'join-room':
        this.handleJoinRoom(clientId, message);
        break;

      case 'leave-room':
        this.handleLeaveRoom(clientId);
        break;

      case 'offer':
      case 'answer':
      case 'ice-candidate':
        this.relayMessage(clientId, message);
        break;

      case 'chat':
        this.handleChatMessage(clientId, message);
        break;

      case 'screenshare-started':
      case 'screenshare-stopped':
        this.broadcastToRoom(clientId, {
          type: message.type,
          from: clientId,
          fromName: client.name,
          timestamp: Date.now()
        }, false);
        break;

      case 'set-name':
        client.name = message.name || client.name;
        this.broadcastToRoom(clientId, {
          type: 'participant-updated',
          from: clientId,
          name: client.name,
          timestamp: Date.now()
        }, false);
        break;

      case 'get-room-peers':
        this.sendRoomPeers(clientId);
        break;

      case 'source-assignment':
        this.handleSourceAssignment(clientId, message);
        break;

      case 'register-classroom':
        this.handleRegisterClassroom(clientId, message);
        break;

      case 'discover-classrooms':
        this.handleDiscoverClassrooms(clientId);
        break;

      case 'unregister-classroom':
        this.handleUnregisterClassroom(clientId);
        break;

      case 'create-group':
        this.handleCreateGroup(clientId, message);
        break;

      case 'list-groups':
        this.handleListGroups(clientId);
        break;

      case 'join-group':
        this.handleJoinGroup(clientId, message);
        break;

      case 'leave-group':
        this.handleLeaveGroup(clientId);
        break;

      case 'live-stream-started':
      case 'live-stream-stopped':
      case 'live-stream-updated':
      case 'capability-change':
      case 'network-quality-request':
        this.broadcastToRoom(clientId, {
          ...message,
          from: clientId,
          timestamp: Date.now()
        }, false);
        break;

      default:
        console.log(`[信令] 未知消息类型: ${message.type}`);
    }
  }

  handleJoinRoom(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client) return;

    let roomId = message.roomId;

    if (!roomId) {
      roomId = this.generateRoomId();
    }

    if (!this.rooms.has(roomId)) {
      this.rooms.set(roomId, {
        id: roomId,
        participants: new Map(),
        createdAt: Date.now()
      });
      console.log(`[信令] 创建房间: ${roomId}`);
    }

    const room = this.rooms.get(roomId);

    if (room.participants.has(clientId)) {
      console.log(`[信令] 客户端已在房间: ${clientId}`);
      return;
    }

    if (client.roomId) {
      this.handleLeaveRoom(clientId);
    }

    room.participants.set(clientId, {
      id: clientId,
      name: message.name || client.name,
      joinedAt: Date.now()
    });

    client.roomId = roomId;
    client.name = message.name || client.name;

    this.send(client.ws, {
      type: 'room-joined',
      roomId,
      participantId: clientId,
      participants: Array.from(room.participants.values()),
      timestamp: Date.now()
    });

    this.broadcastToRoom(clientId, {
      type: 'peer-joined',
      peerId: clientId,
      name: client.name,
      timestamp: Date.now()
    }, false);

    console.log(`[信令] ${client.name} 加入房间 ${roomId}`);
  }

  handleLeaveRoom(clientId) {
    const client = this.clients.get(clientId);
    if (!client || !client.roomId) return;

    const roomId = client.roomId;
    const room = this.rooms.get(roomId);

    if (room) {
      room.participants.delete(clientId);

      this.broadcastToRoom(clientId, {
        type: 'peer-left',
        peerId: clientId,
        timestamp: Date.now()
      }, false);

      if (room.participants.size === 0) {
        this.rooms.delete(roomId);
        console.log(`[信令] 房间已删除: ${roomId}`);
      }
    }

    client.roomId = null;
    console.log(`[信令] ${client.name} 离开房间 ${roomId}`);
  }

  handleDisconnect(clientId) {
    const client = this.clients.get(clientId);
    if (!client) return;

    if (client.groupId) {
      this.handleLeaveGroup(clientId);
    }

    if (client.roomId) {
      this.handleLeaveRoom(clientId);
    }

    if (client.classroomId) {
      this.classrooms.delete(client.classroomId);
      this.broadcastToAll({
        type: 'classroom-left',
        classroomId: client.classroomId,
        timestamp: Date.now()
      });
      console.log(`[信令] 教室已注销(断开): ${client.classroomId}`);
    }

    this.clients.delete(clientId);
    console.log(`[信令] 客户端断开: ${clientId}`);
  }

  relayMessage(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client || !client.roomId) return;

    const targetPeerId = message.to;
    if (!targetPeerId) return;

    const targetClient = this.clients.get(targetPeerId);
    if (!targetClient || targetClient.roomId !== client.roomId) return;

    const relayMessage = {
      type: message.type,
      from: clientId,
      fromName: client.name,
      sdp: message.sdp,
      candidate: message.candidate,
      timestamp: Date.now()
    };

    this.send(targetClient.ws, relayMessage);
  }

  handleChatMessage(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client || !client.roomId) return;

    this.broadcastToRoom(clientId, {
      type: 'chat',
      from: clientId,
      fromName: client.name,
      content: message.content,
      timestamp: Date.now()
    }, true);
  }

  handleSourceAssignment(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client) return;

    const targetReceiverId = message.receiverId;
    if (!targetReceiverId) {
      this.broadcastToRoom(clientId, {
        ...message,
        from: clientId,
        timestamp: Date.now()
      }, false);
      return;
    }

    for (const [peerId, peer] of this.clients.entries()) {
      if (peerId === clientId) continue;
      const peerName = peer.name || '';
      if (peerName.includes(targetReceiverId) || peerId === targetReceiverId) {
        this.send(peer.ws, {
          ...message,
          from: clientId,
          timestamp: Date.now()
        });
        console.log(`[信令] source-assignment 已转发到 ${peerId}`);
        return;
      }
    }

    this.broadcastToRoom(clientId, {
      ...message,
      from: clientId,
      timestamp: Date.now()
    }, false);
  }

  handleRegisterClassroom(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client) return;

    const classroomId = message.classroomId || this.generateRoomId();
    const classroomInfo = {
      classroomId,
      name: message.name || `教室-${classroomId.slice(-4)}`,
      teacherName: message.teacherName || client.name,
      ip: message.ip || '',
      port: message.port || 8082,
      clientId,
      registeredAt: Date.now()
    };

    this.classrooms.set(classroomId, classroomInfo);
    client.classroomId = classroomId;
    client.name = classroomInfo.teacherName;

    this.send(client.ws, {
      type: 'classroom-registered',
      classroomId,
      name: classroomInfo.name,
      timestamp: Date.now()
    });

    this.broadcastClassroomList();
    console.log(`[信令] 教室已注册: ${classroomInfo.name} (${classroomId})`);
  }

  handleUnregisterClassroom(clientId) {
    const client = this.clients.get(clientId);
    if (!client || !client.classroomId) return;

    const classroomId = client.classroomId;
    this.classrooms.delete(classroomId);

    this.broadcastToAll({
      type: 'classroom-left',
      classroomId,
      timestamp: Date.now()
    });

    console.log(`[信令] 教室已注销: ${classroomId}`);
  }

  handleDiscoverClassrooms(clientId) {
    const client = this.clients.get(clientId);
    if (!client) return;

    const classrooms = Array.from(this.classrooms.values())
      .filter(c => c.clientId !== clientId)
      .map(c => ({
        classroomId: c.classroomId,
        name: c.name,
        teacherName: c.teacherName,
        ip: c.ip,
        port: c.port
      }));

    this.send(client.ws, {
      type: 'classroom-list',
      classrooms,
      timestamp: Date.now()
    });

    console.log(`[信令] 教室列表已发送: ${classrooms.length} 个教室`);
  }

  broadcastClassroomList() {
    const classrooms = Array.from(this.classrooms.values()).map(c => ({
      classroomId: c.classroomId,
      name: c.name,
      teacherName: c.teacherName,
      ip: c.ip,
      port: c.port
    }));

    this.broadcastToAll({
      type: 'classroom-list',
      classrooms,
      timestamp: Date.now()
    });
  }

  handleCreateGroup(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client) return;

    if (this.groups.size >= this.maxGroups) {
      this.send(client.ws, {
        type: 'group-create-failed',
        reason: `互动组数量已达上限(${this.maxGroups}组)`,
        timestamp: Date.now()
      });
      return;
    }

    const groupId = message.groupId || `GRP-${this.generateRoomId()}`;
    const groupName = message.name || `互动组-${groupId.slice(-4)}`;
    const maxParticipants = message.maxParticipants || this.maxParticipantsPerGroup;

    this.groups.set(groupId, {
      id: groupId,
      name: groupName,
      creatorId: clientId,
      creatorName: client.name,
      participants: new Map(),
      maxParticipants,
      createdAt: Date.now()
    });

    const group = this.groups.get(groupId);
    group.participants.set(clientId, {
      id: clientId,
      name: client.name,
      classroomId: client.classroomId || '',
      joinedAt: Date.now()
    });
    client.groupId = groupId;

    this.send(client.ws, {
      type: 'group-created',
      groupId,
      groupName,
      maxParticipants,
      participantCount: group.participants.size,
      timestamp: Date.now()
    });

    this.broadcastGroupList();
    console.log(`[信令] 互动组已创建: ${groupName} (${groupId})`);
  }

  handleListGroups(clientId) {
    const client = this.clients.get(clientId);
    if (!client) return;

    const groups = Array.from(this.groups.values()).map(g => ({
      groupId: g.id,
      name: g.name,
      creatorName: g.creatorName,
      participantCount: g.participants.size,
      maxParticipants: g.maxParticipants,
      createdAt: g.createdAt
    }));

    this.send(client.ws, {
      type: 'group-list',
      groups,
      timestamp: Date.now()
    });

    console.log(`[信令] 互动组列表已发送: ${groups.length} 个组`);
  }

  handleJoinGroup(clientId, message) {
    const client = this.clients.get(clientId);
    if (!client) return;

    const groupId = message.groupId;
    const group = this.groups.get(groupId);
    if (!group) {
      this.send(client.ws, {
        type: 'group-join-failed',
        reason: '互动组不存在',
        timestamp: Date.now()
      });
      return;
    }

    if (group.participants.size >= group.maxParticipants) {
      this.send(client.ws, {
        type: 'group-join-failed',
        reason: `互动组已满(${group.maxParticipants}台)`,
        timestamp: Date.now()
      });
      return;
    }

    if (client.groupId) {
      this.handleLeaveGroup(clientId);
    }

    group.participants.set(clientId, {
      id: clientId,
      name: client.name,
      classroomId: client.classroomId || '',
      joinedAt: Date.now()
    });
    client.groupId = groupId;

    this.send(client.ws, {
      type: 'group-joined',
      groupId,
      groupName: group.name,
      maxParticipants: group.maxParticipants,
      participantCount: group.participants.size,
      participants: Array.from(group.participants.values()),
      timestamp: Date.now()
    });

    group.participants.forEach((participant, peerId) => {
      if (peerId === clientId) return;
      const peer = this.clients.get(peerId);
      if (peer && peer.ws.readyState === WebSocket.OPEN) {
        this.send(peer.ws, {
          type: 'group-participant-joined',
          groupId,
          participantId: clientId,
          participantName: client.name,
          classroomId: client.classroomId || '',
          timestamp: Date.now()
        });
      }
    });

    this.broadcastGroupList();
    console.log(`[信令] ${client.name} 加入互动组: ${group.name}`);
  }

  handleLeaveGroup(clientId) {
    const client = this.clients.get(clientId);
    if (!client || !client.groupId) return;

    const groupId = client.groupId;
    const group = this.groups.get(groupId);
    if (!group) {
      client.groupId = null;
      return;
    }

    group.participants.delete(clientId);

    group.participants.forEach((participant, peerId) => {
      const peer = this.clients.get(peerId);
      if (peer && peer.ws.readyState === WebSocket.OPEN) {
        this.send(peer.ws, {
          type: 'group-participant-left',
          groupId,
          participantId: clientId,
          timestamp: Date.now()
        });
      }
    });

    if (group.participants.size === 0) {
      this.groups.delete(groupId);
      console.log(`[信令] 互动组已删除(无人): ${group.name} (${groupId})`);
    }

    client.groupId = null;
    this.broadcastGroupList();
    console.log(`[信令] ${client.name} 离开互动组: ${group.name}`);
  }

  broadcastGroupList() {
    const groups = Array.from(this.groups.values()).map(g => ({
      groupId: g.id,
      name: g.name,
      creatorName: g.creatorName,
      participantCount: g.participants.size,
      maxParticipants: g.maxParticipants,
      createdAt: g.createdAt
    }));

    this.broadcastToAll({
      type: 'group-list',
      groups,
      timestamp: Date.now()
    });
  }

  broadcastToAll(message) {
    for (const client of this.clients.values()) {
      if (client.ws.readyState === WebSocket.OPEN) {
        this.send(client.ws, message);
      }
    }
  }

  broadcastToRoom(senderId, message, includeSender = true) {
    const sender = this.clients.get(senderId);
    if (!sender || !sender.roomId) return;

    const room = this.rooms.get(sender.roomId);
    if (!room) return;

    room.participants.forEach((participant, peerId) => {
      if (!includeSender && peerId === senderId) return;

      const peer = this.clients.get(peerId);
      if (peer && peer.ws.readyState === WebSocket.OPEN) {
        this.send(peer.ws, message);
      }
    });
  }

  sendRoomPeers(clientId) {
    const client = this.clients.get(clientId);
    if (!client || !client.roomId) return;

    const room = this.rooms.get(client.roomId);
    if (!room) return;

    this.send(client.ws, {
      type: 'room-peers',
      peers: Array.from(room.participants.values()),
      timestamp: Date.now()
    });
  }

  send(ws, message) {
    if (ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(message));
    }
  }

  startHeartbeat() {
    this.heartbeatTimer = setInterval(() => {
      const now = Date.now();

      this.clients.forEach((client, clientId) => {
        if (now - client.lastHeartbeat > this.clientTimeout) {
          console.log(`[信令] 客户端超时: ${clientId}`);
          client.ws.terminate();
          this.handleDisconnect(clientId);
          return;
        }

        if (client.ws.readyState === WebSocket.OPEN) {
          client.ws.ping();
        }
      });
    }, this.heartbeatInterval);
  }

  stop() {
    if (this.heartbeatTimer) {
      clearInterval(this.heartbeatTimer);
    }

    this.wss?.close();
    console.log('[信令] 服务器已停止');
  }

  getStats() {
    return {
      totalClients: this.clients.size,
      totalRooms: this.rooms.size,
      totalGroups: this.groups.size,
      maxGroups: this.maxGroups,
      maxParticipantsPerGroup: this.maxParticipantsPerGroup,
      rooms: Array.from(this.rooms.entries()).map(([id, room]) => ({
        id,
        participantCount: room.participants.size
      })),
      groups: Array.from(this.groups.entries()).map(([id, group]) => ({
        id,
        name: group.name,
        participantCount: group.participants.size,
        maxParticipants: group.maxParticipants
      }))
    };
  }
}

if (require.main === module) {
  const config = {
    port: parseInt(process.env.WS_PORT || '8082'),
    heartbeatInterval: parseInt(process.env.HEARTBEAT_INTERVAL || '30000'),
    clientTimeout: parseInt(process.env.CLIENT_TIMEOUT || '60000')
  };

  const server = new SignalingServer(config);
  server.start();

  process.on('SIGINT', () => {
    console.log('\n[信令] 正在关闭...');
    server.stop();
    process.exit(0);
  });

  process.on('SIGTERM', () => {
    console.log('\n[信令] 正在关闭...');
    server.stop();
    process.exit(0);
  });
}

module.exports = SignalingServer;
