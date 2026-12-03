import { ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessage } from 'element-plus'
import { exitApplication } from '@/utils/tauri-api.js'
import { setTrialExpiredHandler, TRIAL_MINUTES } from '@/composables/useTrial'

export function useTeacherLicense() {
  const licenseVerified = ref(false)
  let trialExpiryHandled = false

  const onLicenseVerified = async (opts?: any) => {
    if (window.__TAURI__) {
      try {
        await getCurrentWindow().maximize()
      } catch (error) {
        console.error('[TeacherWindow] 最大化应用窗口失败:', error)
        ElMessage.error('窗口最大化失败，请手动调整窗口大小')
      }
    }
    licenseVerified.value = true
    if (!opts?.auto) {
      ElMessage.success('许可证验证成功，欢迎使用教师端！')
    }
    console.log('[TeacherWindow] 许可证验证通过，进入教师界面', opts?.auto ? '(永久码自动进入)' : '')
  }

  const onLicenseFailed = (error: any) => {
    console.error('[TeacherWindow] 许可证验证失败:', error)
    ElMessage.error('许可证验证失败，请检查许可证服务器状态')
  }

  const handleTrialExpired = async () => {
    if (trialExpiryHandled) { return }
    trialExpiryHandled = true

    console.warn(`[TeacherWindow] ${TRIAL_MINUTES} 分钟试用已到期，锁定界面`)

    try {
      const { ElMessageBox } = await import('element-plus')
      await ElMessageBox.alert(
        `您的 ${TRIAL_MINUTES} 分钟试用时间已到。\n\n请关闭应用后重新打开以继续试用，或激活正式许可证后长期使用。`,
        '试用时间到',
        {
          type: 'warning',
          confirmButtonText: '关闭应用',
          showClose: false,
          closeOnClickModal: false,
          closeOnPressEscape: false
        }
      )
      await exitApplication()
    } catch (error) {
      console.log('[TeacherWindow] 试用到期提示框已关闭')
    }
  }

  const onTrialExpired = () => {
    console.log('[TeacherWindow] 收到试用到期事件')
    handleTrialExpired()
  }

  setTrialExpiredHandler(handleTrialExpired)

  return {
    licenseVerified,
    onLicenseVerified,
    onLicenseFailed,
    onTrialExpired,
    handleTrialExpired
  }
}
