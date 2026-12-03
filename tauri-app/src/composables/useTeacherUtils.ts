import { type Ref, type ComputedRef } from 'vue'
import { ElMessage } from 'element-plus'

interface UseTeacherUtilsOptions {
  sourceStore: any
  networkQuality: Ref<any> | ComputedRef<any>
  showAssignmentPanel: Ref<boolean>
  showMultiSitePanel: Ref<boolean>
  activeTab: Ref<string>
  generatedSubtitles: Ref<any>
  currentSubtitleText: Ref<string>
  videoPreviews: Ref<any>
  canvasSourceMap: Ref<any>
  pipVisible: Ref<boolean>
  currentLayout: Ref<any>
}

export function useTeacherUtils(options: UseTeacherUtilsOptions) {
  const {
    sourceStore,
    networkQuality,
    showAssignmentPanel,
    showMultiSitePanel,
    activeTab,
    generatedSubtitles,
    currentSubtitleText,
    videoPreviews,
    canvasSourceMap,
    pipVisible,
    currentLayout
  } = options

  let WEB_FEATURES_BASE_URL = 'http://127.0.0.1:8080/web'

  const openExternal = async (url: string) => {
    try {
      const { open } = await import('@tauri-apps/plugin-shell')
      await open(url)
    } catch (e) {
      console.error('使用 Tauri shell 打开链接失败:', e)
      window.open(url, '_blank')
    }
  }

  const openWebFeature = async (feature: string) => {
    try {
      const { getServiceUrl } = await import('../utils/networkConfig.js')
      const url = await getServiceUrl('server')
      if (url) { WEB_FEATURES_BASE_URL = `${url}/web` }
    } catch (e) {
      console.warn('[教师端] 读取Web功能地址配置失败，使用默认值:', e?.message)
    }
    const featureUrls: Record<string, string> = {
      student: `${WEB_FEATURES_BASE_URL}/student-training.html`,
      teacher: `${WEB_FEATURES_BASE_URL}/teacher-management.html`,
      vision: `${WEB_FEATURES_BASE_URL}/vision-analysis.html`,
      api: `${WEB_FEATURES_BASE_URL}/api-test.html`,
      home: `${WEB_FEATURES_BASE_URL}/index.html`,
      status: `${WEB_FEATURES_BASE_URL}/service-status.html`,
      subtitle: `${WEB_FEATURES_BASE_URL}/subtitle-generator.html`
    }

    const url = featureUrls[feature]
    if (url) {
      await openExternal(url)
    } else {
      ElMessage.warning(`功能 "${feature}" 暂未实现`)
    }
  }

  const formatFocus = (percentage: number | string) => {
    return `${percentage}%`
  }

  const getNetworkQualityTag = (quality: string) => {
    const tags: Record<string, string> = {
      good: 'success',
      fair: 'warning',
      poor: 'danger',
      unknown: 'info'
    }
    return tags[quality] || 'info'
  }

  const getNetworkQualityLabel = (quality: string) => {
    const labels: Record<string, string> = {
      good: '良好',
      fair: '一般',
      poor: '较差',
      unknown: '未知'
    }
    return labels[quality] || '未知'
  }

  const getSourceTypeTag = (type: string) => {
    const tags: Record<string, string> = {
      camera: 'success',
      local: '',
      screen: 'warning',
      network: 'info'
    }
    return tags[type] || 'info'
  }

  const getSourceTypeLabel = (type: string) => {
    const labels: Record<string, string> = {
      camera: '摄像头',
      local: '本地视频',
      screen: '屏幕共享',
      network: '网络流'
    }
    return labels[type] || type
  }

  const formatTime = (seconds: number) => {
    const hours = Math.floor(seconds / 3600)
    const minutes = Math.floor((seconds % 3600) / 60)
    const secs = Math.floor(seconds % 60)
    return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
  }

  const formatPreviewTime = (source: any) => {
    if (!source.previewProgress) { return '00:00:00' }
    return formatTime(source.previewProgress.currentTime)
  }

  const parseTimeToSeconds = (timeStr: string) => {
    const match = timeStr.match(/(\d{2}):(\d{2}):(\d{2}),(\d{3})/)
    if (!match) { return 0 }
    const [, hours, minutes, seconds, milliseconds] = match
    return parseInt(hours) * 3600 + parseInt(minutes) * 60 + parseInt(seconds) + parseInt(milliseconds) / 1000
  }

  const getNetworkQuality = (index: number) => {
    const quality = networkQuality.value?.[index]
    if (!quality || quality.quality === 'unknown') {
      return 'unknown'
    }
    return quality.quality || 'unknown'
  }

  const getSourceTypeIcon = (type: string) => {
    const icons: Record<string, string> = {
      camera: '📷',
      localVideo: '🎬',
      screen: '🖥️',
      network: '🌐',
      usb: '📹'
    }
    return icons[type] || '📺'
  }

  const handleSwitchPanel = (e: any) => {
    const tab = e.detail?.tab
    console.log('[TeacherWindow] 切换面板:', tab)
    if (tab && typeof tab === 'string') {
      activeTab.value = tab
    }
  }

  function cleanUrl(url: string) {
    if (!url) { return url }
    return url.trim().replace(/^`\s*/, '').replace(/\s*`$/, '')
  }

  const exposeDebugTools = () => {
    window.generatedSubtitles = generatedSubtitles
    window.currentSubtitleText = currentSubtitleText
    window.videoPreviews = videoPreviews
    window.canvasSourceMap = canvasSourceMap
    window.pipVisible = pipVisible

    window.debugSubtitle = () => {
      console.log('=== 字幕调试信息 ===')
      console.log('字幕数据:', generatedSubtitles.value)
      console.log('videoPreviews:', videoPreviews.value)
      console.log('当前字幕文本:', currentSubtitleText.value)
      console.log('=== 调试信息结束 ===')
    }

    window.debugLayout = () => {
      console.log('=== 布局调试信息 ===')
      console.log('当前布局:', currentLayout.value)
      console.log('画布源映射:', canvasSourceMap.value)
      console.log('layoutStates:', window.__layoutStates)
      console.log('=== 调试信息结束 ===')
    }

    console.log('✅ 调试工具已就绪:')
    console.log('  - window.debugSubtitle() - 字幕调试')
    console.log('  - window.debugLayout() - 布局调试')
  }

  return {
    WEB_FEATURES_BASE_URL,
    openExternal,
    openWebFeature,
    formatFocus,
    getNetworkQualityTag,
    getNetworkQualityLabel,
    getSourceTypeTag,
    getSourceTypeLabel,
    formatTime,
    formatPreviewTime,
    parseTimeToSeconds,
    getNetworkQuality,
    getSourceTypeIcon,
    handleSwitchPanel,
    cleanUrl,
    exposeDebugTools
  }
}
