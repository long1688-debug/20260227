/**
 * Class Store - 班级/课堂管理
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';
import apiService from '@/services/apiService';

export const useClassStore = defineStore('class', () => {
  // 状态
  const classes = ref([]);
  const currentClassId = ref(null);
  const loading = ref(false);
  const error = ref(null);

  // Actions
  const fetchClasses = async () => {
    loading.value = true;
    error.value = null;
    try {
      const data = await apiService.get('/api/classes');
      if (Array.isArray(data)) {
        classes.value = data;
      }
    } catch (err) {
      error.value = err.message;
      // 服务器不可用时列表保持为空，不注入默认班级
      console.debug('[ClassStore] 服务器不可用，列表保持为空');
      classes.value = [];
    } finally {
      loading.value = false;
    }
  };

  const selectClass = (classId) => {
    currentClassId.value = classId;
    console.log('[ClassStore] 选择班级:', classId);
  };

  const addClass = async (classData) => {
    try {
      const result = await apiService.post('/api/classes', classData);
      classes.value.push(result);
      console.log('[ClassStore] 添加班级:', classData);
    } catch (err) {
      // 服务器不可用时本地添加
      const newClass = { id: Date.now(), ...classData };
      classes.value.push(newClass);
      console.log('[ClassStore] 本地添加班级:', newClass);
    }
  };

  const updateClass = async (classId, updates) => {
    const index = classes.value.findIndex(c => c.id === classId);
    if (index !== -1) {
      try {
        await apiService.put(`/api/classes/${classId}`, updates);
        classes.value[index] = { ...classes.value[index], ...updates };
        console.log('[ClassStore] 更新班级:', classId, updates);
      } catch (err) {
        classes.value[index] = { ...classes.value[index], ...updates };
        console.log('[ClassStore] 本地更新班级:', classId, updates);
      }
    }
  };

  const deleteClass = async (classId) => {
    const index = classes.value.findIndex(c => c.id === classId);
    if (index !== -1) {
      try {
        await apiService.delete(`/api/classes/${classId}`);
        classes.value.splice(index, 1);
        console.log('[ClassStore] 删除班级:', classId);
      } catch (err) {
        classes.value.splice(index, 1);
        console.log('[ClassStore] 本地删除班级:', classId);
      }
    }
  };

  return {
    // State
    classes,
    currentClassId,
    loading,
    error,

    // Actions
    fetchClasses,
    selectClass,
    addClass,
    updateClass,
    deleteClass
  };
});
