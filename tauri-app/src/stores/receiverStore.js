/**
 * 接收端管理 Store
 *
 * 设计原则：学生端 = 接收端（具备高级功能如远程桌面、举手等）
 * 所有接收端统一在一个列表中管理，学生端自动从 studentStore 派生。
 */

import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import { useStudentStore } from './studentStore';

export const useReceiverStore = defineStore('receiver', () => {
  // ==================== State ====================

  /**
   * 通用接收端列表（非学生端的固定设备，如会议室大屏）
   */
  const genericReceivers = ref([]);

  let receiverCounter = 0;
  const generateId = () => {
    receiverCounter++;
    return `rcv-${Date.now()}-${receiverCounter}`;
  };

  // ==================== Getters ====================

  /**
   * 所有接收端 = 学生接收端 + 通用接收端
   * 学生接收端从 studentStore 实时派生
   */
  const allReceivers = computed(() => {
    const studentStore = useStudentStore();
    const result = [];

    // 1. 学生接收端（每个学生是一个接收端，包含摄像头和远程桌面能力）
    for (const student of studentStore.students) {
      if (!student.online) continue;

      result.push({
        id: `student-${student.id}`,
        name: student.name,
        type: 'student',
        subTypes: [],
        studentId: student.id,
        online: student.online,
        status: student.online ? 'online' : 'offline',
        handRaised: student.handRaised,
        networkQuality: student.networkQuality,
        // 信号源和推流状态
        sourceId: '',
        isStreaming: false,
        stats: null,
        // 学生特有的能力
        capabilities: {
          camera: student.cameraEnabled,
          remoteDesktop: student.remoteDesktopEnabled,
          audio: student.audioEnabled
        },
        urls: {
          camera: student.cameraUrl || null,
          remoteDesktop: student.remoteDesktopUrl || null
        },
        joinTime: student.joinTime,
        isStudent: true,
        isGeneric: false
      });
    }

    // 2. 通用接收端
    for (const gr of genericReceivers.value) {
      result.push({
        ...gr,
        isStudent: false,
        isGeneric: true,
        status: 'online',
        capabilities: {},
        urls: {}
      });
    }

    return result;
  });

  const onlineCount = computed(() => allReceivers.value.filter(r => r.status === 'online').length);
  const streamingCount = computed(() => allReceivers.value.filter(r => r.isStreaming).length);
  const studentCount = computed(() => allReceivers.value.filter(r => r.isStudent).length);
  const genericCount = computed(() => genericReceivers.value.length);

  // ==================== Actions ====================

  function addGenericReceiver(config) {
    const id = generateId();
    const receiver = {
      id,
      name: config.name || `接收端 ${genericReceivers.value.length + 1}`,
      type: config.type || 'websocket',
      sourceId: config.sourceId || '',
      isStreaming: false,
      url: config.url || '',
      quality: config.quality || 'medium',
      stats: null
    };
    genericReceivers.value.push(receiver);
    console.log(`[ReceiverStore] 添加通用接收端: ${receiver.name} (${id})`);
    return id;
  }

  function removeGenericReceiver(id) {
    const idx = genericReceivers.value.findIndex(r => r.id === id);
    if (idx === -1) return false;
    const removed = genericReceivers.value.splice(idx, 1)[0];
    console.log(`[ReceiverStore] 删除通用接收端: ${removed.name}`);
    return true;
  }

  function updateGenericReceiver(id, updates) {
    const receiver = genericReceivers.value.find(r => r.id === id);
    if (!receiver) return false;
    Object.assign(receiver, updates);
    return true;
  }

  function setReceiverStreaming(id, isStreaming) {
    const gr = genericReceivers.value.find(r => r.id === id);
    if (gr) {
      gr.isStreaming = isStreaming;
      if (!isStreaming) gr.stats = null;
    }
  }

  function setReceiverSource(id, sourceId) {
    const gr = genericReceivers.value.find(r => r.id === id);
    if (gr) gr.sourceId = sourceId;
  }

  function setReceiverStats(id, stats) {
    const gr = genericReceivers.value.find(r => r.id === id);
    if (gr) gr.stats = stats;
  }

  function getReceiverById(id) {
    return allReceivers.value.find(r => r.id === id);
  }

  // ==================== 持久化 ====================

  function saveToStorage() {
    try {
      const data = genericReceivers.value.map(r => ({
        id: r.id,
        name: r.name,
        type: r.type,
        url: r.url,
        quality: r.quality,
        sourceId: r.sourceId
      }));
      localStorage.setItem('receiver-store-generic', JSON.stringify(data));
    } catch (e) {
      console.warn('[ReceiverStore] 持久化失败:', e);
    }
  }

  function loadFromStorage() {
    try {
      const saved = localStorage.getItem('receiver-store-generic');
      if (saved) {
        const data = JSON.parse(saved);
        genericReceivers.value = data.map(r => ({
          ...r,
          isStreaming: false,
          stats: null
        }));
      }
    } catch (e) {
      console.warn('[ReceiverStore] 恢复失败:', e);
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
    addGenericReceiver,
    removeGenericReceiver,
    updateGenericReceiver,
    setReceiverStreaming,
    setReceiverSource,
    setReceiverStats,
    getReceiverById,
    saveToStorage
  };
});
