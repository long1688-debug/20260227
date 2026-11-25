/**
 * 多地互动管理 Store
 *
 * 管理跨教室/多地点的实时互动教学：
 * - 教室发现（通过信令服务器注册和发现）
 * - 互动会话管理（发起、加入、离开）
 * - 远程教师流自动注册为信号源
 * - 互动状态追踪
 */

import { defineStore } from 'pinia';
import { ref, computed, reactive } from 'vue';
import webrtcService from '@/services/webrtcService';
import { useVideoSync } from '@/composables/useVideoSync';
import { LAYOUT_INDICES } from '@/constants/layout';

export const useMultiSiteStore = defineStore('multiSite', () => {
  // ==================== State ====================

  /**
   * 已发现的教室列表
   */
  const discoveredClassrooms = ref([]);

  /**
   * 当前教室信息
   */
  const currentClassroom = reactive({
    id: '',
    name: '',
    teacherName: '',
    ip: '',
    port: 8082,
    registered: false,
  });

  /**
   * 活跃互动会话列表
   * 每个会话代表与一个远程教室的互动连接
   */
  const activeSessions = ref([]);

  /**
   * 信令服务器连接状态
   */
  const signalingConnected = ref(false);

  /**
   * 是否正在发现教室
   */
  const isDiscovering = ref(false);

  /**
   * 远程流注册的信号源映射
   * key: peerId, value: sourceId
   */
  const remoteSourceMap = reactive({});

  /**
   * 发现的互动组列表
   */
  const discoveredGroups = ref([]);

  /**
   * 当前所在互动组信息
   */
  const currentGroup = reactive({
    id: '',
    name: '',
    maxParticipants: 10,
    participantCount: 0,
    participants: [],
    joined: false,
  });

  const MAX_PARTICIPANTS_PER_GROUP = 10;

  let discoveryTimer = null;
  const DISCOVERY_INTERVAL = 5000;

  // ==================== Getters ====================

  const sessionCount = computed(() => activeSessions.value.length);
  const hasActiveSession = computed(() => activeSessions.value.length > 0);
  const connectedClassrooms = computed(() =>
    activeSessions.value.filter(s => s.status === 'connected')
  );
  const groupCount = computed(() => discoveredGroups.value.length);
  const isInGroup = computed(() => currentGroup.joined);
  const currentGroupParticipants = computed(() => currentGroup.participants);

  // ==================== Actions ====================

  /**
   * 注册当前教室到信令服务器
   */
  async function registerClassroom() {
    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      const classroomId = currentClassroom.id || generateClassroomId();
      currentClassroom.id = classroomId;

      webrtcService.socket.send(JSON.stringify({
        type: 'register-classroom',
        classroomId,
        name: currentClassroom.name || `教室-${classroomId.slice(-4)}`,
        teacherName: currentClassroom.teacherName || '教师',
        ip: currentClassroom.ip,
        port: currentClassroom.port,
        timestamp: Date.now(),
      }));

      currentClassroom.registered = true;
      signalingConnected.value = true;
      console.log('[MultiSite] 教室已注册:', classroomId);
      return classroomId;
    } catch (e) {
      console.error('[MultiSite] 注册教室失败:', e);
      return null;
    }
  }

  /**
   * 开始教室发现
   */
  async function startDiscovery() {
    if (isDiscovering.value) {return;}
    isDiscovering.value = true;

    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      webrtcService.socket.send(JSON.stringify({
        type: 'discover-classrooms',
        timestamp: Date.now(),
      }));

      setupDiscoveryCallbacks();

      discoveryTimer = setInterval(() => {
        if (webrtcService.connected) {
          webrtcService.socket.send(JSON.stringify({
            type: 'discover-classrooms',
            timestamp: Date.now(),
          }));
        }
      }, DISCOVERY_INTERVAL);

      console.log('[MultiSite] 教室发现已启动');
    } catch (e) {
      console.error('[MultiSite] 启动发现失败:', e);
      isDiscovering.value = false;
    }
  }

  /**
   * 停止教室发现
   */
  function stopDiscovery() {
    isDiscovering.value = false;
    if (discoveryTimer) {
      clearInterval(discoveryTimer);
      discoveryTimer = null;
    }
    console.log('[MultiSite] 教室发现已停止');
  }

  /**
   * 设置发现回调
   */
  function setupDiscoveryCallbacks() {
    const originalOnMessage = webrtcService.socket.onmessage;
    webrtcService.socket.onmessage = async (event) => {
      try {
        const message = JSON.parse(event.data);
        if (message.type === 'classroom-list') {
          discoveredClassrooms.value = (message.classrooms || []).filter(
            c => c.classroomId !== currentClassroom.id
          );
          console.log('[MultiSite] 发现', discoveredClassrooms.value.length, '个教室');
        } else if (message.type === 'classroom-joined') {
          handleClassroomJoined(message);
        } else if (message.type === 'classroom-left') {
          handleClassroomLeft(message);
        } else if (message.type === 'group-list') {
          discoveredGroups.value = message.groups || [];
          console.log('[MultiSite] 发现', discoveredGroups.value.length, '个互动组');
        } else if (message.type === 'group-created') {
          currentGroup.id = message.groupId;
          currentGroup.name = message.groupName;
          currentGroup.maxParticipants = message.maxParticipants;
          currentGroup.participantCount = message.participantCount;
          currentGroup.joined = true;
          console.log('[MultiSite] 互动组已创建:', message.groupName);
        } else if (message.type === 'group-joined') {
          currentGroup.id = message.groupId;
          currentGroup.name = message.groupName;
          currentGroup.maxParticipants = message.maxParticipants;
          currentGroup.participantCount = message.participantCount;
          currentGroup.participants = message.participants || [];
          currentGroup.joined = true;
          console.log('[MultiSite] 已加入互动组:', message.groupName);
        } else if (message.type === 'group-participant-joined') {
          if (message.groupId === currentGroup.id) {
            currentGroup.participants.push({
              id: message.participantId,
              name: message.participantName,
              classroomId: message.classroomId,
            });
            currentGroup.participantCount = currentGroup.participants.length;
          }
        } else if (message.type === 'group-participant-left') {
          if (message.groupId === currentGroup.id) {
            currentGroup.participants = currentGroup.participants.filter(
              p => p.id !== message.participantId
            );
            currentGroup.participantCount = currentGroup.participants.length;
          }
        } else if (message.type === 'group-create-failed') {
          console.error('[MultiSite] 创建互动组失败:', message.reason);
        } else if (message.type === 'group-join-failed') {
          console.error('[MultiSite] 加入互动组失败:', message.reason);
        }
      } catch (e) {
        // ignore
      }
      if (originalOnMessage) {
        originalOnMessage.call(webrtcService.socket, event);
      }
    };
  }

  /**
   * 发起与远程教室的互动
   */
  async function startInteraction(classroomId) {
    const classroom = discoveredClassrooms.value.find(c => c.classroomId === classroomId);
    if (!classroom) {
      console.warn('[MultiSite] 未找到教室:', classroomId);
      return false;
    }

    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      const meetingId = `interaction-${currentClassroom.id}-${classroomId}`;
      await webrtcService.joinMeeting({
        id: meetingId,
        name: `${currentClassroom.name}-${currentClassroom.teacherName}`,
        password: '',
      });

      const session = {
        id: meetingId,
        classroomId,
        classroomName: classroom.name,
        teacherName: classroom.teacherName,
        ip: classroom.ip,
        status: 'connecting',
        peerId: null,
        sourceId: null,
        startTime: Date.now(),
      };

      activeSessions.value.push(session);
      setupInteractionCallbacks(session);
      console.log('[MultiSite] 发起互动:', classroom.name);
      return true;
    } catch (e) {
      console.error('[MultiSite] 发起互动失败:', e);
      return false;
    }
  }

  /**
   * 设置互动回调
   */
  function setupInteractionCallbacks(session) {
    const { addSource, setCanvasSource, setLayout, removeSource } = useVideoSync();

    webrtcService.onRemoteStream = (peerId, stream) => {
      console.log('[MultiSite] 收到远程流:', peerId, '来自', session.classroomName);
      session.peerId = peerId;
      session.status = 'connected';

      const sourceId = `remote-${peerId}`;
      remoteSourceMap[peerId] = sourceId;

      const remoteSource = {
        id: sourceId,
        name: `${session.classroomName}-${session.teacherName}`,
        type: 'webrtc',
        stream: stream,
        peerId: peerId,
        isRemote: true,
        classroomId: session.classroomId,
      };

      addSource(remoteSource);

      if (activeSessions.value.length === 1) {
        setLayout(LAYOUT_INDICES.LAYOUT_2);
        setCanvasSource(2, remoteSource);
      }

      session.sourceId = sourceId;
    };

    webrtcService.onParticipantJoin = (participant) => {
      if (participant.id !== webrtcService.participantId) {
        session.teacherName = participant.name || session.teacherName;
        session.status = 'connected';
        console.log('[MultiSite] 远程教师加入:', participant.name);
      }
    };

    webrtcService.onParticipantLeave = (peerId) => {
      const sid = remoteSourceMap[peerId];
      if (sid) {
        removeSource(sid);
        delete remoteSourceMap[peerId];
      }
      session.status = 'disconnected';
      console.log('[MultiSite] 远程教师离开:', peerId);
    };
  }

  /**
   * 结束与远程教室的互动
   */
  function endInteraction(sessionId) {
    const idx = activeSessions.value.findIndex(s => s.id === sessionId);
    if (idx === -1) {return;}

    const session = activeSessions.value[idx];
    const { removeSource } = useVideoSync();

    if (session.sourceId) {
      removeSource(session.sourceId);
    }
    if (session.peerId && remoteSourceMap[session.peerId]) {
      delete remoteSourceMap[session.peerId];
    }

    activeSessions.value.splice(idx, 1);
    console.log('[MultiSite] 结束互动:', session.classroomName);
  }

  /**
   * 结束所有互动
   */
  function endAllInteractions() {
    for (const session of [...activeSessions.value]) {
      endInteraction(session.id);
    }
    webrtcService.closeAll();
    console.log('[MultiSite] 已结束所有互动');
  }

  /**
   * 创建互动组
   */
  async function createGroup(name) {
    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      webrtcService.socket.send(JSON.stringify({
        type: 'create-group',
        name: name || `互动组-${Date.now().toString(36).slice(-4).toUpperCase()}`,
        maxParticipants: MAX_PARTICIPANTS_PER_GROUP,
        timestamp: Date.now(),
      }));

      console.log('[MultiSite] 正在创建互动组:', name);
      return true;
    } catch (e) {
      console.error('[MultiSite] 创建互动组失败:', e);
      return false;
    }
  }

  /**
   * 刷新互动组列表
   */
  async function refreshGroups() {
    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      webrtcService.socket.send(JSON.stringify({
        type: 'list-groups',
        timestamp: Date.now(),
      }));

      console.log('[MultiSite] 正在刷新互动组列表');
      return true;
    } catch (e) {
      console.error('[MultiSite] 刷新互动组列表失败:', e);
      return false;
    }
  }

  /**
   * 加入互动组
   */
  async function joinGroup(groupId) {
    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      webrtcService.socket.send(JSON.stringify({
        type: 'join-group',
        groupId,
        timestamp: Date.now(),
      }));

      console.log('[MultiSite] 正在加入互动组:', groupId);
      return true;
    } catch (e) {
      console.error('[MultiSite] 加入互动组失败:', e);
      return false;
    }
  }

  /**
   * 离开互动组
   */
  async function leaveGroup() {
    if (!currentGroup.joined) {return;}

    try {
      if (!webrtcService.connected) {
        await webrtcService.initialize();
      }

      webrtcService.socket.send(JSON.stringify({
        type: 'leave-group',
        timestamp: Date.now(),
      }));

      currentGroup.id = '';
      currentGroup.name = '';
      currentGroup.maxParticipants = 10;
      currentGroup.participantCount = 0;
      currentGroup.participants = [];
      currentGroup.joined = false;

      console.log('[MultiSite] 已离开互动组');
      return true;
    } catch (e) {
      console.error('[MultiSite] 离开互动组失败:', e);
      return false;
    }
  }

  /**
   * 处理教室加入通知
   */
  function handleClassroomJoined(message) {
    if (message.classroomId !== currentClassroom.id) {
      const exists = discoveredClassrooms.value.find(c => c.classroomId === message.classroomId);
      if (!exists) {
        discoveredClassrooms.value.push({
          classroomId: message.classroomId,
          name: message.name,
          teacherName: message.teacherName,
          ip: message.ip,
          port: message.port || 8082,
        });
      }
    }
  }

  /**
   * 处理教室离开通知
   */
  function handleClassroomLeft(message) {
    discoveredClassrooms.value = discoveredClassrooms.value.filter(
      c => c.classroomId !== message.classroomId
    );
    const session = activeSessions.value.find(s => s.classroomId === message.classroomId);
    if (session) {
      endInteraction(session.id);
    }
  }

  /**
   * 生成教室ID
   */
  function generateClassroomId() {
    const date = new Date();
    const dateStr = `${date.getFullYear()}${String(date.getMonth() + 1).padStart(2, '0')}${String(date.getDate()).padStart(2, '0')}`;
    const randomStr = Math.random().toString(36).substring(2, 6).toUpperCase();
    return `CR-${dateStr}-${randomStr}`;
  }

  /**
   * 设置当前教室信息
   */
  function setCurrentClassroom(info) {
    Object.assign(currentClassroom, info);
  }

  return {
    discoveredClassrooms,
    currentClassroom,
    activeSessions,
    signalingConnected,
    isDiscovering,
    remoteSourceMap,
    discoveredGroups,
    currentGroup,
    sessionCount,
    hasActiveSession,
    connectedClassrooms,
    groupCount,
    isInGroup,
    currentGroupParticipants,
    registerClassroom,
    startDiscovery,
    stopDiscovery,
    startInteraction,
    endInteraction,
    endAllInteractions,
    setCurrentClassroom,
    createGroup,
    refreshGroups,
    joinGroup,
    leaveGroup,
  };
});
