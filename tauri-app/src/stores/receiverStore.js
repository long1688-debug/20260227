/**
 * 接收端管理 Store
 * 统一管理所有视频矩阵接收端，与学生数据自动同步
 *
 * 设计原则：
 * - 接收端分为两类：学生接收端（自动从学生数据派生）和 通用接收端（手动添加）
 * - 学生接收端随学生加入/离开自动增删
 * - 通用接收端可手动添加/删除/编辑
 * - 所有接收端统一在 VideoMatrixPanel 中使用，无需手动添加接收端
 */

import { defineStore } from 'pinia';
import { ref, computed, watch } from 'vue';
import { useStudentStore } from './studentStore';

const DEFAULT_WS_BASE = import.meta.env.VITE_APP_WS_BASE_URL ||
  (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1'
    ? `ws://${window.location.hostname}:8080`
    : `ws${window.location.protocol === 'https:' ? 's' : ''}://${window.location.hostname}:${window.location.port || 8080}`);

export const useReceiverStore = defineStore('receiver', () => {
  // ==================== State ====================

  /**
   * 通用接收端列表（手动添加的非学生接收端）
   */
  const genericReceivers = ref([]);

  /**
   * 接收端ID计数器
   */
  let receiverCounter = 0;
  const generateReceiverId = () => {
    receiverCounter++;
    return `rcv-${Date.now()}-${receiverCounter}`;
  };

  // ==================== Getters ====================

  /**
   * 所有接收端（学生接收端 + 通用接收端）
   * 学生接收端从 studentStore 实时派生
   */
  const allReceivers = computed(() => {
    const studentStore = useStudentStore();
    const studentReceivers = [];

    // 为每个在线学生自动生成接收端
    for (const student of studentStore.students) {
      if (!student.online) continue;

      // 摄像头接收端
      if (student.cameraEnabled && student.cameraUrl) {
        studentReceivers.push({
          id: `student-cam-${student.id}`,
          name: `${student.name} - 摄像头`,
          type: 'student',
          subType: 'camera',
          studentId: student.id,
          studentName: student.name,
          sourceId: '',
          isStreaming: false,
          status: student.online ? 'online' : 'offline',
          url: student.cameraUrl,
          quality: 'medium',
          networkQuality: student.networkQuality,
          stats: null,
          isGeneric: false
        });
      }

      // 远程桌面接收端
      if (student.remoteDesktopEnabled && student.remoteDesktopUrl) {
        studentReceivers.push({
          id: `student-rd-${student.id}`,
          name: `${student.name} - 远程桌面`,
          type: 'student',
          subType: 'remoteDesktop',
          studentId: student.id,
          studentName: student.name,
          sourceId: '',
          isStreaming: false,
          status: student.online ? 'online' : 'offline',
          url: student.remoteDesktopUrl,
          quality: 'medium',
          networkQuality: student.networkQuality,
          stats: null,
          isGeneric: false
        });
      }
    }

    // 合并通用接收端
    const generics = genericReceivers.value.map(r => ({
      ...r,
      isGeneric: true,
      status: 'online'
    }));

    return [...studentReceivers, ...generics];
  });

  /**
   * 在线接收端数量
   */
  const onlineCount = computed(() => {
    return allReceivers.value.filter(r => r.status === 'online').length;
  });

  /**
   * 推流中的接收端数量
   */
  const streamingCount = computed(() => {
    return allReceivers.value.filter(r => r.isStreaming).length;
  });

  /**
   * 学生接收端数量
   */
  const studentReceiverCount = computed(() => {
    return allReceivers.value.filter(r => r.type === 'student').length;
  });

  /**
   * 通用接收端数量
   */
  const genericReceiverCount = computed(() => {
    return genericReceivers.value.length;
  });

  /**
   * 按学生分组接收端
   */
  const receiversByStudent = computed(() => {
    const groups = {};
    for (const r of allReceivers.value) {
      if (r.studentId) {
        if (!groups[r.studentId]) {
          groups[r.studentId] = {
            studentId: r.studentId,
            studentName: r.studentName,
            receivers: []
          };
        }
        groups[r.studentId].receivers.push(r);
      }
    }
    return groups;
  });

  // ==================== Actions ====================

  /**
   * 添加通用接收端
   */
  function addGenericReceiver(config) {
    const id = generateReceiverId();
    const receiver = {
      id,
      name: config.name || `接收端 ${genericReceivers.value.length + 1}`,
      type: config.type || 'websocket',
      subType: null,
      studentId: null,
      studentName: null,
      sourceId: config.sourceId || '',
      isStreaming: false,
      status: 'online',
      url: config.url || `${DEFAULT_WS_BASE}/matrix/${id}`,
      quality: config.quality || 'medium',
      networkQuality: 'good',
      stats: null,
      isGeneric: true
    };
    genericReceivers.value.push(receiver);
    console.log(`[ReceiverStore] 添加通用接收端: ${receiver.name} (${id})`);
    return id;
  }

  /**
   * 删除通用接收端
   */
  function removeGenericReceiver(id) {
    const idx = genericReceivers.value.findIndex(r => r.id === id);
    if (idx === -1) {
      console.warn(`[ReceiverStore] 通用接收端不存在: ${id}`);
      return false;
    }
    const removed = genericReceivers.value.splice(idx, 1)[0];
    console.log(`[ReceiverStore] 删除通用接收端: ${removed.name}`);
    return true;
  }

  /**
   * 更新通用接收端配置
   */
  function updateGenericReceiver(id, updates) {
    const receiver = genericReceivers.value.find(r => r.id === id);
    if (!receiver) {
      console.warn(`[ReceiverStore] 通用接收端不存在: ${id}`);
      return false;
    }
    Object.assign(receiver, updates);
    return true;
  }

  /**
   * 更新接收端推流状态（由 VideoMatrixPanel 调用）
   */
  function setReceiverStreaming(id, isStreaming) {
    // 通用接收端
    const generic = genericReceivers.value.find(r => r.id === id);
    if (generic) {
      generic.isStreaming = isStreaming;
      if (!isStreaming) generic.stats = null;
      return;
    }
    // 学生接收端状态不持久化（由学生状态决定）
    console.log(`[ReceiverStore] 设置接收端推流状态: ${id} -> ${isStreaming}`);
  }

  /**
   * 更新接收端信号源绑定（由 VideoMatrixPanel 调用）
   */
  function setReceiverSource(id, sourceId) {
    const generic = genericReceivers.value.find(r => r.id === id);
    if (generic) {
      generic.sourceId = sourceId;
      return;
    }
    // 学生接收端也可以绑定信号源（但通常是拉学生的流，不是推流）
    console.log(`[ReceiverStore] 设置接收端信号源: ${id} -> ${sourceId}`);
  }

  /**
   * 更新接收端统计信息（由 VideoMatrixPanel 调用）
   */
  function setReceiverStats(id, stats) {
    const generic = genericReceivers.value.find(r => r.id === id);
    if (generic) {
      generic.stats = stats;
    }
  }

  /**
   * 清空所有通用接收端
   */
  function clearAllGenericReceivers() {
    genericReceivers.value = [];
    console.log('[ReceiverStore] 清空所有通用接收端');
  }

  /**
   * 获取接收端 by ID
   */
  function getReceiverById(id) {
    return allReceivers.value.find(r => r.id === id);
  }

  // ==================== 持久化 ====================

  /**
   * 保存通用接收端到 localStorage
   */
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

  /**
   * 从 localStorage 恢复通用接收端
   */
  function loadFromStorage() {
    try {
      const saved = localStorage.getItem('receiver-store-generic');
      if (saved) {
        const data = JSON.parse(saved);
        genericReceivers.value = data.map(r => ({
          ...r,
          isStreaming: false,
          stats: null,
          status: 'online',
          isGeneric: true
        }));
        console.log(`[ReceiverStore] 恢复 ${data.length} 个通用接收端`);
      }
    } catch (e) {
      console.warn('[ReceiverStore] 恢复失败:', e);
    }
  }

  // ==================== 初始化 ====================

  // 组件初始化时恢复数据
  loadFromStorage();

  // 监听通用接收端变化，自动持久化
  watch(genericReceivers, saveToStorage, { deep: true });

  return {
    // State
    genericReceivers,
    // Getters
    allReceivers,
    onlineCount,
    streamingCount,
    studentReceiverCount,
    genericReceiverCount,
    receiversByStudent,
    // Actions
    addGenericReceiver,
    removeGenericReceiver,
    updateGenericReceiver,
    setReceiverStreaming,
    setReceiverSource,
    setReceiverStats,
    clearAllGenericReceivers,
    getReceiverById,
    saveToStorage,
    loadFromStorage
  };
});
