import { defineStore } from 'pinia';
import { ref, computed } from 'vue';

export const useRoleStore = defineStore('role', () => {
  const currentRole = ref('teacher');
  const targetTeacherIp = ref('');

  const isTeacher = computed(() => currentRole.value === 'teacher');
  const isStudent = computed(() => currentRole.value === 'student');

  const roleLabel = computed(() => {
    const labels = { teacher: '教师端', student: '学生端' };
    return labels[currentRole.value] || currentRole.value;
  });

  const switchToTeacher = async () => {
    currentRole.value = 'teacher';
    targetTeacherIp.value = '';
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('switch_role', { role: 'teacher' });
    } catch (e) {
      console.warn('[RoleStore] Rust端角色切换失败:', e);
    }
  };

  const switchToStudent = async (teacherIp = '') => {
    currentRole.value = 'student';
    targetTeacherIp.value = teacherIp;
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('switch_role', { role: 'student', teacherIp });
    } catch (e) {
      console.warn('[RoleStore] Rust端角色切换失败:', e);
    }
  };

  const initFromBackend = async () => {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const role = await invoke('get_current_role');
      if (role) {
        currentRole.value = role;
      }
    } catch (e) {
      console.warn('[RoleStore] 获取当前角色失败:', e);
    }
  };

  return {
    currentRole,
    targetTeacherIp,
    isTeacher,
    isStudent,
    roleLabel,
    switchToTeacher,
    switchToStudent,
    initFromBackend
  };
});
