import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessage } from 'element-plus'
import { minimizeWindow, maximizeWindow, closeApp } from '@/utils/tauri-api.js'

export function useTeacherWindowControl() {
  const minimize = async () => {
    try {
      await minimizeWindow()
      console.log('[TeacherWindow] 窗口已最小化')
    } catch (error) {
      console.error('[TeacherWindow] 最小化窗口失败:', error)
      ElMessage.error('最小化窗口失败')
    }
  }

  const maximize = async () => {
    try {
      await maximizeWindow()
      console.log('[TeacherWindow] 窗口最大化状态已切换')
    } catch (error) {
      console.error('[TeacherWindow] 最大化窗口失败:', error)
      ElMessage.error('最大化窗口失败')
    }
  }

  const close = async () => {
    try {
      await closeApp()
      console.log('[TeacherWindow] 窗口已关闭')
    } catch (error) {
      console.error('[TeacherWindow] 关闭窗口失败:', error)
      ElMessage.error('关闭窗口失败')
    }
  }

  const toggleFullscreen = async () => {
    try {
      const appWindow = getCurrentWindow()
      await appWindow.setFullscreen(!(await appWindow.isFullscreen()))
    } catch (error) {
      console.error('[TeacherWindow] 切换全屏失败:', error)
      ElMessage.error('切换全屏失败')
    }
  }

  return {
    minimize,
    maximize,
    close,
    toggleFullscreen
  }
}
