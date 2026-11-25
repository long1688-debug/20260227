/**
 * 接收端管理 Store
 *
 * 设计原则：学生端 = 接收端 = 通信端点
 * 所有接收端统一在一个列表中，具备完全相同的双向通信能力。
 * 区别在于：学生端从 studentStore 自动派生，通用接收端手动配置教师IP后激活。
 */

import { defineStore } from 'pinia';
import { ref, computed, reactive } from 'vue';
import { useStudentStore } from './studentStore';
import { readFile, writeFile, mkdir } from '@tauri-apps/plugin-fs';
import { appDataDir, join } from '@tauri-apps/api/path';

export const useReceiverStore = defineStore('receiver', () => {
  // ==================== State ====================

  /**
   * 通用接收端列表
   */
  const genericReceivers = ref([]);

  /**
   * 接收端 WebSocket 连接池
   * key: receiverId, value: WebSocket instance
   */
  const connections = reactive({});

  /**
   * 推流状态池（统一管理学生端和通用接收端的推流状态）
   * key: receiverId (学生端用 student-${student.id}，通用接收端用其 id)
   */
  const streamingStates = reactive({});

  /**
   * 画面-接收端分配映射
   * key: sourceId (信号源ID), value: receiverId (接收端ID)
   * 表示某个信号源画面被分配投屏到哪个接收端
   */
  const sourceReceiverMap = reactive({});

  let receiverCounter = 0;
  const generateId = () => {
    receiverCounter++;
    return `R-${Date.now()}-${receiverCounter}`;
  };

  // ==================== Getters ====================

  /**
   * 所有接收端 = 学生接收端 + 通用接收端
   */
  const allReceivers = computed(() => {
    const studentStore = useStudentStore();
    const result = [];

    // 学生接收端
    for (const student of studentStore.students) {
      if (!student.online) { continue; }

      const rid = `student-${student.id}`;
      const ss = streamingStates[rid] || {};

      result.push({
        id: rid,
        name: student.name,
        type: 'student',
        studentId: student.id,
        online: student.online,
        status: student.online ? 'online' : 'offline',
        // 能力状态
        cameraEnabled: student.cameraEnabled || false,
        remoteDesktopEnabled: student.remoteDesktopEnabled || false,
        audioEnabled: student.audioEnabled || false,
        handRaised: student.handRaised || false,
        // 网络
        networkQuality: student.networkQuality || 'unknown',
        // 连接
        connected: student.online,
        teacherIP: null,
        receiverId: student.id,
        // 信号源和推流（从 streamingStates 取）
        sourceId: ss.sourceId || '',
        isStreaming: ss.isStreaming || false,
        stats: ss.stats || null,
        // URL
        urls: {
          camera: student.cameraUrl || null,
          remoteDesktop: student.remoteDesktopUrl || null,
          liveStream: null
        },
        joinTime: student.joinTime,
        isStudent: true,
        isGeneric: false
      });
    }

    // 通用接收端
    for (const gr of genericReceivers.value) {
      const ss = streamingStates[gr.id] || {};
      result.push({
        ...gr,
        isStudent: false,
        isGeneric: true,
        status: gr.connected ? 'online' : 'offline',
        sourceId: ss.sourceId || gr.sourceId || '',
        isStreaming: ss.isStreaming || false,
        stats: ss.stats || null,
        // 学生端有的字段，通用接收端也有
        studentId: null,
        joinTime: null,
        urls: {
          camera: gr.capabilities?.camera ? `ws://${gr.teacherIP}:8080/remote/${gr.receiverId}` : null,
          remoteDesktop: gr.capabilities?.remoteDesktop ? `ws://${gr.teacherIP}:8080/remote/${gr.receiverId}` : null,
          liveStream: gr.teacherIP ? `http://${gr.teacherIP}:8080/live/canvas.mjpeg` : null
        }
      });
    }

    return result;
  });

  const onlineCount = computed(() => allReceivers.value.filter(r => r.status === 'online').length);
  const streamingCount = computed(() => allReceivers.value.filter(r => r.isStreaming).length);
  const studentCount = computed(() => allReceivers.value.filter(r => r.isStudent).length);
  const genericCount = computed(() => genericReceivers.value.length);
  const connectedGenericCount = computed(() => genericReceivers.value.filter(r => r.connected).length);

  /**
   * 获取被分配到指定接收端的信号源列表
   */
  const getSourcesByReceiver = (receiverId) => {
    return Object.entries(sourceReceiverMap)
      .filter(([, rid]) => rid === receiverId)
      .map(([sourceId]) => sourceId);
  };

  /**
   * 获取指定信号源被分配到的接收端ID
   */
  const getReceiverBySource = (sourceId) => {
    return sourceReceiverMap[sourceId] || null;
  };

  /**
   * 获取所有已分配的信号源-接收端映射
   */
  const allAssignments = computed(() => {
    return Object.entries(sourceReceiverMap).map(([sourceId, receiverId]) => ({
      sourceId,
      receiverId
    }));
  });

  // ==================== Actions ====================

  function addGenericReceiver(config) {
    const id = generateId();
    const receiver = {
      id,
      name: config.name || `接收端 ${genericReceivers.value.length + 1}`,
      type: 'generic',
      // 教师端连接配置
      teacherIP: config.teacherIP || '',
      receiverId: config.receiverId || id,
      // 电源管理
      macAddress: config.macAddress || '',
      // 通信能力（与学生端完全相同的字段）
      capabilities: {
        camera: config.capabilities?.camera ?? true,
        remoteDesktop: config.capabilities?.remoteDesktop ?? true,
        audio: config.capabilities?.audio ?? true,
        handRaise: config.capabilities?.handRaise ?? true
      },
      cameraEnabled: false,
      remoteDesktopEnabled: false,
      audioEnabled: false,
      handRaised: false,
      // 连接状态
      connected: false,
      connecting: false,
      connectionError: null,
      // 信号源和推流
      sourceId: config.sourceId || '',
      isStreaming: false,
      url: config.url || '',
      quality: config.quality || 'medium',
      stats: null,
      // 网络质量（从通信协议获取）
      networkQuality: 'unknown'
    };
    genericReceivers.value.push(receiver);
    saveToStorage();
    console.log(`[ReceiverStore] 添加接收端: ${receiver.name} (${id}), IP=${receiver.teacherIP}`);
    return id;
  }

  function removeGenericReceiver(id) {
    const idx = genericReceivers.value.findIndex(r => r.id === id);
    if (idx === -1) { return false; }
    // 断开连接
    disconnectReceiver(id);
    // 清理推流状态
    delete streamingStates[id];
    const removed = genericReceivers.value.splice(idx, 1)[0];
    saveToStorage();
    console.log(`[ReceiverStore] 删除接收端: ${removed.name}`);
    return true;
  }

  function updateGenericReceiver(id, updates) {
    const receiver = genericReceivers.value.find(r => r.id === id);
    if (!receiver) { return false; }
    Object.assign(receiver, updates);
    saveToStorage();
    return true;
  }

  // ==================== 通信能力控制 ====================

  /**
   * 设置接收端能力状态（教师端 -> 接收端）
   */
  function setCapability(id, capability, enabled) {
    const gr = genericReceivers.value.find(r => r.id === id);
    if (!gr) { return false; }

    const fieldMap = {
      camera: 'cameraEnabled',
      remoteDesktop: 'remoteDesktopEnabled',
      audio: 'audioEnabled',
      handRaise: 'handRaised'
    };
    const field = fieldMap[capability];
    if (!field) { return false; }

    gr[field] = enabled;

    // 通过 WebSocket 发送控制消息
    sendMessage(id, {
      type: 'capability-change',
      capability,
      enabled,
      timestamp: Date.now()
    });

    return true;
  }

  /**
   * 接收端上报能力状态（接收端 -> 教师端）
   */
  function reportCapability(id, capability, enabled) {
    const gr = genericReceivers.value.find(r => r.id === id);
    if (!gr) { return false; }

    const fieldMap = {
      camera: 'cameraEnabled',
      remoteDesktop: 'remoteDesktopEnabled',
      audio: 'audioEnabled',
      handRaise: 'handRaised'
    };
    const field = fieldMap[capability];
    if (field) {
      gr[field] = enabled;
    }
    return true;
  }

  /**
   * 设置举手状态
   */
  function setHandRaised(id, raised) {
    const gr = genericReceivers.value.find(r => r.id === id);
    if (gr) {
      gr.handRaised = raised;
      sendMessage(id, {
        type: 'hand_raise',
        raised,
        receiverId: gr.receiverId,
        timestamp: Date.now()
      });
    }
  }

  // ==================== WebSocket 连接管理 ====================

  /**
   * 连接接收端到教师端
   */
  function connectReceiver(id) {
    const receiver = genericReceivers.value.find(r => r.id === id);
    if (!receiver || !receiver.teacherIP) {
      console.warn(`[ReceiverStore] 无法连接 ${id}: 缺少教师端IP`);
      return false;
    }

    // 断开已有连接
    disconnectReceiver(id);

    receiver.connecting = true;
    receiver.connectionError = null;

    const wsUrl = `ws://${receiver.teacherIP}:8082/ws`;

    try {
      const ws = new WebSocket(wsUrl);
      connections[id] = ws;

      ws.onopen = () => {
        receiver.connected = true;
        receiver.connecting = false;
        console.log(`[ReceiverStore] 接收端已连接: ${receiver.name} -> ${wsUrl}`);

        // 发送注册消息
        ws.send(JSON.stringify({
          type: 'register',
          receiverId: receiver.receiverId,
          name: receiver.name,
          capabilities: receiver.capabilities,
          timestamp: Date.now()
        }));
      };

      ws.onmessage = (event) => {
        try {
          const msg = JSON.parse(event.data);
          handleIncomingMessage(id, msg);
        } catch (e) {
          console.warn('[ReceiverStore] 消息解析失败:', e);
        }
      };

      ws.onerror = (err) => {
        receiver.connectionError = '连接错误';
        receiver.connected = false;
        receiver.connecting = false;
        console.error(`[ReceiverStore] 接收端连接错误: ${receiver.name}`, err);
      };

      ws.onclose = () => {
        receiver.connected = false;
        receiver.connecting = false;
        delete connections[id];
        console.log(`[ReceiverStore] 接收端断开: ${receiver.name}`);
      };

      return true;
    } catch (err) {
      receiver.connectionError = err.message;
      receiver.connecting = false;
      console.error(`[ReceiverStore] 连接失败: ${receiver.name}`, err);
      return false;
    }
  }

  /**
   * 断开接收端连接
   */
  function disconnectReceiver(id) {
    const ws = connections[id];
    if (ws) {
      try {
        ws.close();
      } catch { }
      delete connections[id];
    }
    const receiver = genericReceivers.value.find(r => r.id === id);
    if (receiver) {
      receiver.connected = false;
      receiver.connecting = false;
    }
  }

  /**
   * 发送消息到接收端
   */
  function sendMessage(id, message) {
    const ws = connections[id];
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(message));
      return true;
    }
    return false;
  }

  /**
   * 处理接收端发来的消息
   */
  function handleIncomingMessage(receiverId, message) {
    const receiver = genericReceivers.value.find(r => r.id === receiverId);
    if (!receiver) { return; }

    switch (message.type) {
      case 'capability-report':
        // 接收端上报自身能力状态
        if (message.cameraEnabled !== undefined) { receiver.cameraEnabled = message.cameraEnabled; }
        if (message.remoteDesktopEnabled !== undefined) { receiver.remoteDesktopEnabled = message.remoteDesktopEnabled; }
        if (message.audioEnabled !== undefined) { receiver.audioEnabled = message.audioEnabled; }
        if (message.handRaised !== undefined) { receiver.handRaised = message.handRaised; }
        break;

      case 'hand_raise':
        receiver.handRaised = message.raised;
        break;

      case 'network-quality':
        receiver.networkQuality = message.quality;
        break;

      case 'pong':
        // 心跳响应
        break;

      default:
        console.log(`[ReceiverStore] 收到未知消息类型: ${message.type}`);
    }
  }

  /**
   * 批量连接所有配置了IP的接收端
   */
  function connectAll() {
    let count = 0;
    for (const receiver of genericReceivers.value) {
      if (receiver.teacherIP && !receiver.connected && !receiver.connecting) {
        if (connectReceiver(receiver.id)) { count++; }
      }
    }
    console.log(`[ReceiverStore] 批量连接 ${count} 个接收端`);
    return count;
  }

  /**
   * 断开所有接收端
   */
  function disconnectAll() {
    let count = 0;
    for (const id of Object.keys(connections)) {
      disconnectReceiver(id);
      count++;
    }
    return count;
  }

  // ==================== 心跳保活 ====================

  let heartbeatTimer = null;

  function startHeartbeat() {
    if (heartbeatTimer) { return; }
    heartbeatTimer = setInterval(() => {
      for (const [id, ws] of Object.entries(connections)) {
        if (ws.readyState === WebSocket.OPEN) {
          ws.send(JSON.stringify({ type: 'ping', timestamp: Date.now() }));
        }
      }
    }, 30000); // 30秒心跳
  }

  function stopHeartbeat() {
    if (heartbeatTimer) {
      clearInterval(heartbeatTimer);
      heartbeatTimer = null;
    }
  }

  // ==================== 推流状态管理 ====================

  function setReceiverStreaming(id, isStreaming) {
    if (!streamingStates[id]) { streamingStates[id] = {}; }
    streamingStates[id].isStreaming = isStreaming;
    if (!isStreaming) { streamingStates[id].stats = null; }
  }

  function setReceiverSource(id, sourceId) {
    if (!streamingStates[id]) { streamingStates[id] = {}; }
    streamingStates[id].sourceId = sourceId;
    // 同步到通用接收端持久化字段
    const gr = genericReceivers.value.find(r => r.id === id);
    if (gr) { gr.sourceId = sourceId; }
  }

  function setReceiverStats(id, stats) {
    if (!streamingStates[id]) { streamingStates[id] = {}; }
    streamingStates[id].stats = stats;
  }

  /**
   * 分配信号源到接收端（多画面分别投屏）
   */
  function assignSourceToReceiver(sourceId, receiverId) {
    sourceReceiverMap[sourceId] = receiverId;
    saveToStorage();
    const receiver = getReceiverById(receiverId);
    if (receiver) {
      sendMessage(receiverId, {
        type: 'source-assignment',
        sourceId,
        receiverId,
        action: 'assign',
        timestamp: Date.now()
      });
      console.log(`[ReceiverStore] 分配信号源 ${sourceId} -> 接收端 ${receiver.name}`);
    }
  }

  /**
   * 取消信号源到接收端的分配
   */
  function unassignSourceFromReceiver(sourceId) {
    const oldReceiverId = sourceReceiverMap[sourceId];
    if (oldReceiverId) {
      delete sourceReceiverMap[sourceId];
      saveToStorage();
      sendMessage(oldReceiverId, {
        type: 'source-assignment',
        sourceId,
        action: 'unassign',
        timestamp: Date.now()
      });
      console.log(`[ReceiverStore] 取消分配信号源 ${sourceId}`);
    }
  }

  /**
   * 批量分配多个信号源到同一个接收端
   */
  function assignSourcesToReceiver(sourceIds, receiverId) {
    for (const sourceId of sourceIds) {
      sourceReceiverMap[sourceId] = receiverId;
    }
    saveToStorage();
    const receiver = getReceiverById(receiverId);
    if (receiver) {
      sendMessage(receiverId, {
        type: 'source-assignment',
        sourceIds,
        receiverId,
        action: 'batch-assign',
        timestamp: Date.now()
      });
      console.log(`[ReceiverStore] 批量分配 ${sourceIds.length} 个信号源 -> 接收端 ${receiver.name}`);
    }
  }

  /**
   * 清除所有分配关系
   */
  function clearAllAssignments() {
    const oldMap = { ...sourceReceiverMap };
    for (const [sourceId, receiverId] of Object.entries(oldMap)) {
      sendMessage(receiverId, {
        type: 'source-assignment',
        sourceId,
        action: 'unassign',
        timestamp: Date.now()
      });
    }
    for (const key of Object.keys(sourceReceiverMap)) {
      delete sourceReceiverMap[key];
    }
    saveToStorage();
    console.log('[ReceiverStore] 已清除所有画面分配');
  }

  function getReceiverById(id) {
    return allReceivers.value.find(r => r.id === id);
  }

  // ==================== 持久化（Tauri 文件系统） ====================

  async function getReceiversFilePath() {
    const baseDir = await appDataDir();
    const dataDir = await join(baseDir, 'data');
    await mkdir(dataDir, { recursive: true }).catch(() => { });
    return await join(dataDir, 'receivers.json');
  }

  async function saveToStorage() {
    try {
      const data = genericReceivers.value.map(r => ({
        id: r.id,
        name: r.name,
        type: r.type,
        teacherIP: r.teacherIP,
        receiverId: r.receiverId,
        macAddress: r.macAddress,
        url: r.url,
        quality: r.quality,
        sourceId: r.sourceId,
        capabilities: r.capabilities
      }));
      const filePath = await getReceiversFilePath();
      const text = JSON.stringify({ receivers: data, assignments: sourceReceiverMap }, null, 2);
      await writeFile(filePath, new TextEncoder().encode(text));
    } catch (e) {
      console.warn('[ReceiverStore] 持久化失败:', e);
    }
  }

  async function loadFromStorage() {
    try {
      const filePath = await getReceiversFilePath();
      const bytes = await readFile(filePath);
      const text = new TextDecoder().decode(bytes);
      const parsed = JSON.parse(text);
      const data = Array.isArray(parsed) ? parsed : (parsed.receivers || []);
      const savedAssignments = Array.isArray(parsed) ? {} : (parsed.assignments || {});
      if (Array.isArray(data)) {
        genericReceivers.value = data.map(r => ({
          ...r,
          macAddress: r.macAddress || '',
          isStreaming: false,
          connected: false,
          connecting: false,
          connectionError: null,
          stats: null,
          cameraEnabled: false,
          remoteDesktopEnabled: false,
          audioEnabled: false,
          handRaised: false,
          networkQuality: 'unknown'
        }));
        console.log(`[ReceiverStore] 恢复 ${data.length} 个接收端`);
      }
      if (savedAssignments && typeof savedAssignments === 'object') {
        for (const [key, val] of Object.entries(savedAssignments)) {
          sourceReceiverMap[key] = val;
        }
        console.log(`[ReceiverStore] 恢复 ${Object.keys(savedAssignments).length} 个画面分配`);
      }
    } catch (e) {
      try {
        const saved = localStorage.getItem('receiver-store-generic');
        if (saved) {
          const data = JSON.parse(saved);
          genericReceivers.value = data.map(r => ({
            ...r,
            macAddress: r.macAddress || '',
            isStreaming: false, connected: false, connecting: false,
            connectionError: null, stats: null, cameraEnabled: false,
            remoteDesktopEnabled: false, audioEnabled: false,
            handRaised: false, networkQuality: 'unknown'
          }));
          console.log(`[ReceiverStore] 从 localStorage 恢复 ${data.length} 个接收端（迁移）`);
          saveToStorage();
        }
      } catch (_) { }
    }
  }

  loadFromStorage();

  return {
    genericReceivers,
    allReceivers,
    onlineCount,
    streamingCount,
    studentCount,
    genericCount,
    connectedGenericCount,
    connections,
    streamingStates,
    sourceReceiverMap,
    allAssignments,
    getSourcesByReceiver,
    getReceiverBySource,
    // CRUD
    addGenericReceiver,
    removeGenericReceiver,
    updateGenericReceiver,
    getReceiverById,
    // 通信
    connectReceiver,
    disconnectReceiver,
    disconnectAll,
    connectAll,
    sendMessage,
    setCapability,
    reportCapability,
    setHandRaised,
    // 心跳
    startHeartbeat,
    stopHeartbeat,
    // 推流
    setReceiverStreaming,
    setReceiverSource,
    setReceiverStats,
    // 画面分配
    assignSourceToReceiver,
    unassignSourceFromReceiver,
    assignSourcesToReceiver,
    clearAllAssignments,
    saveToStorage
  };
});
