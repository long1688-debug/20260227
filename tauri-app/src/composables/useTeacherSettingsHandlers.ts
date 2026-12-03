import { type Ref } from 'vue'
import { ElMessage } from 'element-plus'

export interface UseTeacherSettingsHandlersOptions {
  settings: Ref<Record<string, unknown>>
  recordingConfig: Record<string, unknown>
  saveSettings: () => Promise<void>
  resetSettings: () => Promise<void>
}

export interface UseTeacherSettingsHandlersReturn {
  selectRecordingPath: () => Promise<void>
  handleSaveSettings: (newSettings: Record<string, unknown>) => Promise<void>
  handleResetSettings: () => Promise<void>
}

export function useTeacherSettingsHandlers(
  options: UseTeacherSettingsHandlersOptions
): UseTeacherSettingsHandlersReturn {
  const { settings, recordingConfig, saveSettings, resetSettings } = options

  const selectRecordingPath = async () => {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({
        directory: true,
        multiple: false,
        title: '选择录像文件存放位置'
      })
      if (selected) {
        settings.value.recordingPath = selected
        ElMessage.success('已选择: ' + selected)
      }
    } catch (error) {
      if (error !== 'cancel') {
        console.error('[TeacherWindow] 选择路径失败:', error)
        ElMessage.error('选择路径失败')
      }
    }
  }

  const handleSaveSettings = async (newSettings: Record<string, unknown>) => {
    try {
      if (newSettings) {
        Object.assign(settings, newSettings)

        if (newSettings.recordingMode !== undefined) {
          recordingConfig.recordingMode = newSettings.recordingMode
        }
        if (newSettings.frameRecordingQuality !== undefined) {
          recordingConfig.frameRecordingQuality = newSettings.frameRecordingQuality
        }
        if (newSettings.videoBitrate !== undefined) {
          recordingConfig.videoBitrate = newSettings.videoBitrate > 0 ? newSettings.videoBitrate : null
        }
      }
      await saveSettings()
      ElMessage.success('设置已保存')
    } catch (error) {
      console.error('[TeacherWindow] 保存设置失败:', error)
      ElMessage.error('保存设置失败: ' + (error as Error).message)
    }
  }

  const handleResetSettings = async () => {
    try {
      await resetSettings()
      ElMessage.success('设置已重置为默认值')
    } catch (error) {
      console.error('[TeacherWindow] 重置设置失败:', error)
      ElMessage.error('重置设置失败: ' + (error as Error).message)
    }
  }

  return {
    selectRecordingPath,
    handleSaveSettings,
    handleResetSettings
  }
}
