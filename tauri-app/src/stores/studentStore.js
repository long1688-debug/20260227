/**
 * 学生管理 Store
 * 管理学生列表、在线状态、举手、远程桌面等状态
 */

import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import apiService from '@/services/apiService';

// 动态确定远程桌面WebSocket地址
// Vite 会在构建时将 import.meta.env 替换为静态值
// 模块加载时先取浏览器推断值（端口 8082）；应用启动后由 initRemoteDesktopWsUrl() 从统一配置更新
let REMOTE_DESKTOP_BASE_URL = import.meta.env.VITE_APP_WS_BASE_URL ||
                                (window.location.hostname === 'localhost' || window.location.hostname === '127.0.0.1' ?
                                  `ws://${window.location.hostname}:8082` :
                                  `ws${window.location.protocol === 'https:' ? 's' : ''}://${window.location.hostname}:${window.location.port || 8082}`);

/**
 * 应用启动时调用：从统一网络配置（config/network.ini）更新远程桌面 WebSocket 地址
 */
export async function initRemoteDesktopWsUrl() {
  if (import.meta.env.VITE_APP_WS_BASE_URL) {return;} // 显式配置优先，不覆盖
  try {
    const { getServiceUrl } = await import('../utils/networkConfig.js')
    const url = await getServiceUrl('websocket')
    if (url) {
      REMOTE_DESKTOP_BASE_URL = url
      console.log('[studentStore] 远程桌面WS地址已从配置更新:', REMOTE_DESKTOP_BASE_URL)
    }
  } catch (e) {
    console.warn('[studentStore] 从配置更新WS地址失败，保持默认:', e?.message)
  }
}

export const useStudentStore = defineStore('student', () => {
  // ==================== State ====================

  /**
   * 学生列表
   */
  const students = ref([]);

  // ==================== Getters ====================

  /**
   * 在线学生数量
   */
  const onlineCount = computed(() => {
    return students.value.filter(s => s.online).length;
  });

  /**
   * 举手学生列表
   */
  const handRaiseList = computed(() => {
    return students.value.filter(s => s.handRaised);
  });

  /**
   * 是否有学生举手
   */
  const hasHandRaises = computed(() => {
    return handRaiseList.value.length > 0;
  });

  /**
   * 根据 ID 查找学生
   */
  function getStudentById(id) {
    return students.value.find(s => s.id === id);
  }

  /**
   * 学生总数
   */
  const totalCount = computed(() => {
    return students.value.length;
  });

  /**
   * 获取启用远程桌面的学生列表
   */
  const studentsWithRemoteDesktop = computed(() => {
    return students.value.filter(s => s.remoteDesktopEnabled);
  });

  /**
   * 获取启用摄像头的学生列表
   */
  const studentsWithCamera = computed(() => {
    return students.value.filter(s => s.cameraEnabled);
  });

  // ==================== Actions ====================

  /**
   * 添加学生
   * @param {Object} student - 学生对象 { id, name, online?, handRaised?, remoteDesktopEnabled?, cameraEnabled?, audioEnabled? }
   */
  function addStudent(student) {
    if (!student || !student.id) {
      console.error('[StudentStore] 添加学生失败：缺少必要字段');
      return false;
    }

    // 检查是否已存在
    if (students.value.some(s => s.id === student.id)) {
      console.warn(`[StudentStore] 学生 ${student.id} 已存在`);
      return false;
    }

    students.value.push({
      id: student.id,
      name: student.name,
      online: student.online ?? true,
      handRaised: student.handRaised ?? false,
      remoteDesktopEnabled: student.remoteDesktopEnabled ?? false,
      cameraEnabled: student.cameraEnabled ?? false,
      audioEnabled: student.audioEnabled ?? false,
      remoteDesktopUrl: student.remoteDesktopEnabled && !student.remoteDesktopUrl ? 
                        `${REMOTE_DESKTOP_BASE_URL}/remote/${student.id}` : 
                        (student.remoteDesktopUrl ?? ''),
      cameraUrl: student.cameraUrl ?? '',
      joinTime: student.joinTime ?? new Date().toISOString(),
      networkQuality: student.networkQuality ?? 'good'
    });

    console.log(`[StudentStore] 添加学生: ${student.name}`);
    return true;
  }

  /**
   * 移除学生
   * @param {string} studentId - 学生 ID
   */
  function removeStudent(studentId) {
    const index = students.value.findIndex(s => s.id === studentId);
    if (index === -1) {
      console.warn(`[StudentStore] 学生 ${studentId} 不存在`);
      return false;
    }

    const removed = students.value.splice(index, 1)[0];
    console.log(`[StudentStore] 移除学生: ${removed.name}`);
    return true;
  }

  /**
   * 更新学生在线状态
   * @param {string} studentId - 学生 ID
   * @param {boolean} online - 是否在线
   */
  function setStudentOnline(studentId, online) {
    const student = getStudentById(studentId);
    if (student) {
      student.online = online;
      console.log(`[StudentStore] 学生 ${student.name} 在线状态: ${online ? '在线' : '离线'}`);
    }
  }

  /**
   * 学生举手
   * @param {string} studentId - 学生 ID
   */
  function raiseHand(studentId) {
    const student = getStudentById(studentId);
    if (student) {
      student.handRaised = true;
      console.log(`[StudentStore] 学生 ${student.name} 举手`);
    }
  }

  /**
   * 取消举手
   * @param {string} studentId - 学生 ID
   */
  function lowerHand(studentId) {
    const student = getStudentById(studentId);
    if (student) {
      student.handRaised = false;
      console.log(`[StudentStore] 学生 ${student.name} 放下手`);
    }
  }

  /**
   * 清除所有举手
   */
  function clearAllHands() {
    students.value.forEach(s => {
      s.handRaised = false;
    });
    console.log('[StudentStore] 清除所有举手');
  }

  /**
   * 更新学生远程桌面状态
   * @param {string} studentId - 学生 ID
   * @param {boolean} enabled - 是否启用
   * @param {string} url - 远程桌面 URL
   */
  function setRemoteDesktopEnabled(studentId, enabled, url = '') {
    const student = getStudentById(studentId);
    if (student) {
      student.remoteDesktopEnabled = enabled;
      student.remoteDesktopUrl = enabled ? 
        (url || `${REMOTE_DESKTOP_BASE_URL}/remote/${studentId}`) : 
        (url || '');
      console.log(`[StudentStore] 学生 ${student.name} 远程桌面: ${enabled ? '已启用' : '已禁用'}`);
    }
  }

  /**
   * 更新学生摄像头状态
   * @param {string} studentId - 学生 ID
   * @param {boolean} enabled - 是否启用
   * @param {string} url - 摄像头 URL
   */
  function setCameraEnabled(studentId, enabled, url = '') {
    const student = getStudentById(studentId);
    if (student) {
      student.cameraEnabled = enabled;
      if (url) {
        student.cameraUrl = url;
      }
      console.log(`[StudentStore] 学生 ${student.name} 摄像头: ${enabled ? '已启用' : '已禁用'}`);
    }
  }

  /**
   * 更新学生音频状态
   * @param {string} studentId - 学生 ID
   * @param {boolean} enabled - 是否启用
   */
  function setAudioEnabled(studentId, enabled) {
    const student = getStudentById(studentId);
    if (student) {
      student.audioEnabled = enabled;
      console.log(`[StudentStore] 学生 ${student.name} 音频: ${enabled ? '已启用' : '已禁用'}`);
    }
  }

  /**
   * 更新学生网络质量
   * @param {string} studentId - 学生 ID
   * @param {string} quality - 网络质量 (excellent, good, poor, offline)
   */
  function updateNetworkQuality(studentId, quality) {
    const student = getStudentById(studentId);
    if (student) {
      student.networkQuality = quality;
      console.log(`[StudentStore] 学生 ${student.name} 网络质量: ${quality}`);
    }
  }

  /**
   * 更新学生信息
   * @param {string} studentId - 学生 ID
   * @param {Object} updates - 更新的字段
   */
  function updateStudent(studentId, updates) {
    const student = getStudentById(studentId);
    if (student) {
      Object.assign(student, updates);
      console.log(`[StudentStore] 更新学生 ${student.name} 信息`);
    }
  }

  /**
   * 踢出学生
   * @param {string} studentId - 学生 ID
   */
  function kickStudent(studentId) {
    const student = getStudentById(studentId);
    if (student) {
      student.online = false;
      student.joinTime = '';
      console.log(`[StudentStore] 踢出学生: ${student.name}`);
    }
  }

  /**
   * 批量更新学生列表
   * @param {Array} newStudents - 新的学生列表
   */
  function updateStudents(newStudents) {
    if (Array.isArray(newStudents)) {
      students.value = newStudents;
      console.log(`[StudentStore] 更新学生列表，共 ${newStudents.length} 人`);
    }
  }

  /**
   * 获取学生列表（优先从服务器，失败时使用本地数据）
   */
  async function fetchStudents() {
    console.log('[StudentStore] 正在获取学生列表...');
    try {
      const data = await apiService.get('/api/students');
      if (Array.isArray(data) && data.length > 0) {
        students.value = data;
        console.log(`[StudentStore] 从服务器获取了 ${data.length} 名学生`);
      }
    } catch (error) {
      // 服务器不可用时保留本地数据
      console.debug('[StudentStore] 服务器不可用，使用本地数据');
    }
    console.log('[StudentStore] 学生列表获取完成');
  }

  /**
   * 清空所有学生
   */
  function clearAll() {
    students.value = [];
    console.log('[StudentStore] 清空所有学生');
  }

  // ==================== Return ====================

  return {
    // State
    students,

    // Getters
    onlineCount,
    totalCount,
    handRaiseList,
    hasHandRaises,
    studentsWithRemoteDesktop,
    studentsWithCamera,
    getStudentById,

    // Actions
    addStudent,
    removeStudent,
    setStudentOnline,
    raiseHand,
    lowerHand,
    clearAllHands,
    setRemoteDesktopEnabled,
    setCameraEnabled,
    setAudioEnabled,
    updateNetworkQuality,
    updateStudent,
    kickStudent,
    updateStudents,
    fetchStudents,
    clearAll
  };
});
