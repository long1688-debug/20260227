import { ref, reactive, onMounted } from 'vue'
import { ElMessage } from 'element-plus'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

/**
 * 打点标记管理 Composable (Tauri 原生集成版)
 *
 * 负责在画布录制过程中记录时间戳标记，
 * 并将标记与录制文件绑定存储到 Tauri 后端，以便后期快速定位或剪辑。
 */
export function useRecordingMarkers() {
  // ==================== 状态 ====================

  // 当前录制会话的标记列表
  const markers = reactive([])

  // 当前录制会话ID
  const currentSessionId = ref(null)

  // 录制文件路径
  const recordingFilePath = ref(null)

  // 所有录制会话的标记历史（持久化存储）
  const markerHistory = reactive([])

  // 是否已初始化
  const isInitialized = ref(false)

  // ==================== 核心方法 ====================

  /**
   * 开始新的录制会话（调用 Tauri 后端）
   * @param {string} sessionId - 录制会话ID
   * @param {string} filePath - 录制文件路径
   */
  const startRecordingSession = async (sessionId, filePath) => {
    console.log('[打点标记] startRecordingSession 调用:', { sessionId, filePath })
    try {
      await invoke('start_marker_session', {
        sessionId,
        filePath
      })

      currentSessionId.value = sessionId
      recordingFilePath.value = filePath
      markers.length = 0

      console.log('[打点标记] 开始新的录制会话:', { sessionId, filePath })
    } catch (error) {
      console.error('[打点标记] 启动录制会话失败:', error)
      ElMessage.error('启动录制会话失败: ' + (error.message || error))
      throw error
    }
  }

  /**
   * 添加打点标记（调用 Tauri 后端）
   * @returns {object|null} 标记对象，如果不在录制中则返回null
   */
  const addMarker = async () => {
    console.log('[打点标记] addMarker 调用, currentSessionId:', currentSessionId.value)

    if (!currentSessionId.value) {
      ElMessage.warning('请先点击视频录制，再操作打点标记')
      return null
    }

    try {
      const marker = await invoke('add_recording_marker')

      markers.push(marker)
      console.log('[打点标记] 添加标记:', marker)

      return marker
    } catch (error) {
      const errorMsg = error.message || error.toString()
      console.error('[打点标记] 添加标记失败:', error)

      if (errorMsg.includes('请先点击视频录制')) {
        ElMessage.warning(errorMsg)
      } else {
        ElMessage.error('添加标记失败: ' + errorMsg)
      }
      return null
    }
  }

  /**
   * 结束当前录制会话，保存标记（调用 Tauri 后端）
   */
  const endRecordingSession = async () => {
    try {
      await invoke('end_marker_session')

      // 重新加载标记历史
      await loadMarkersFromStorage()

      console.log('[打点标记] 录制会话结束，标记已保存')
    } catch (error) {
      console.error('[打点标记] 结束录制会话失败:', error)
      ElMessage.error('结束录制会话失败')
    } finally {
      currentSessionId.value = null
      recordingFilePath.value = null
      markers.length = 0
    }
  }

  /**
   * 跳转到指定标记（用于回放时快速定位）
   * @param {object} marker - 标记对象
   */
  const jumpToMarker = (marker) => {
    console.log('[打点标记] 跳转到标记:', marker)
    // 触发自定义事件，由播放器监听并执行跳转
    window.dispatchEvent(new CustomEvent('recording-marker-jump', {
      detail: {
        timestamp: marker.timestamp,
        marker: marker
      }
    }))
  }

  /**
   * 获取指定录制文件的标记列表（调用 Tauri 后端）
   * @param {string} filePath - 录制文件路径
   * @returns {array} 标记列表
   */
  const getMarkersForFile = async (filePath) => {
    try {
      const markersList = await invoke('get_markers_for_file', { filePath })
      return markersList
    } catch (error) {
      console.error('[打点标记] 获取标记列表失败:', error)
      return []
    }
  }

  /**
   * 删除指定标记（调用 Tauri 后端）
   * @param {string} markerId - 标记ID
   */
  const removeMarker = async (markerId) => {
    try {
      await invoke('remove_recording_marker', { markerId })

      // 从本地状态中移除
      const index = markers.findIndex(m => m.id === markerId)
      if (index !== -1) {
        markers.splice(index, 1)
      }

      console.log('[打点标记] 删除标记:', markerId)
    } catch (error) {
      console.error('[打点标记] 删除标记失败:', error)
      ElMessage.error('删除标记失败')
    }
  }

  /**
   * 清空所有标记历史（调用 Tauri 后端）
   */
  const clearAllMarkers = async () => {
    try {
      await invoke('clear_all_markers')

      // 清空本地状态
      markerHistory.length = 0
      markers.length = 0
      currentSessionId.value = null
      recordingFilePath.value = null

      ElMessage.success('已清空所有标记')
    } catch (error) {
      console.error('[打点标记] 清空标记失败:', error)
      ElMessage.error('清空标记失败')
    }
  }

  /**
   * 从 Tauri 后端加载标记
   */
  const loadMarkersFromStorage = async () => {
    try {
      const sessions = await invoke('get_all_marker_sessions')
      markerHistory.length = 0
      markerHistory.push(...sessions)
      console.log('[打点标记] 加载历史标记:', sessions.length, '个会话')
    } catch (error) {
      console.error('[打点标记] 加载标记失败:', error)
    }
  }

  // ==================== 辅助方法 ====================

  /**
   * 格式化时间戳（秒 -> HH:MM:SS）
   */
  const formatTimestamp = (seconds) => {
    const h = Math.floor(seconds / 3600)
    const m = Math.floor((seconds % 3600) / 60)
    const s = seconds % 60
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
  }

  // ==================== 初始化 ====================

  onMounted(async () => {
    // 加载标记数据
    await loadMarkersFromStorage()
    isInitialized.value = true

    // 监听 Tauri 后端推送的标记添加事件
    await listen('marker-added', (event) => {
      const marker = event.payload
      console.log('[打点标记] 收到后端推送的标记:', marker)
      // 如果当前有活跃会话，添加到本地列表
      if (currentSessionId.value && marker.session_id === currentSessionId.value) {
        markers.push(marker)
      }
    })
  })

  return {
    // 状态
    markers,
    currentSessionId,
    recordingFilePath,
    markerHistory,
    isInitialized,

    // 方法
    startRecordingSession,
    addMarker,
    endRecordingSession,
    jumpToMarker,
    getMarkersForFile,
    removeMarker,
    clearAllMarkers,
    loadMarkersFromStorage,
    formatTimestamp
  }
}
