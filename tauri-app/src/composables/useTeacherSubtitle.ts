import { ref, computed, type Ref } from 'vue'
import { ElMessage } from 'element-plus'

export interface SubtitleItem {
  startTime: string
  endTime: string
  text: string
  index?: number
}

export interface VideoSubtitleData {
  videoName?: string
  subtitles?: SubtitleItem[]
}

export interface SubtitleStoreLike {
  subtitles: SubtitleItem[]
  addSubtitle: (subtitle: Omit<SubtitleItem, 'index'>) => void
  updateSubtitle: (index: number, data: Partial<SubtitleItem>) => void
  removeSubtitle: (index: number) => void
  clearSubtitles: () => void
}

export interface RealtimeSubtitleLike {
  toggleRealtimeSubtitle: () => Promise<void>
}

export interface UseTeacherSubtitleOptions {
  subtitleStore: SubtitleStoreLike
  realtimeSubtitle: RealtimeSubtitleLike
  showSubtitleDialog: Ref<boolean>
  showSubtitleImportDialog: Ref<boolean>
  showSubtitleEditDialog: Ref<boolean>
  showVideoToSubtitleDialog: Ref<boolean>
}

export function useTeacherSubtitle(options: UseTeacherSubtitleOptions) {
  const {
    subtitleStore,
    realtimeSubtitle,
    showSubtitleDialog,
    showSubtitleImportDialog,
    showSubtitleEditDialog,
    showVideoToSubtitleDialog
  } = options

  const importedSubtitles = ref<SubtitleItem[]>([])
  const editingSubtitle = ref<SubtitleItem | null>(null)
  const globalSubtitle = ref('')
  const subtitleVisible = ref(true)
  const currentSubtitleText = ref('')
  const generatedSubtitles = ref<VideoSubtitleData[]>([])
  const activeSubtitleTab = ref('list')
  const exportFormat = ref('srt')
  const exporting = ref(false)
  const exportPreview = ref('')
  const selectedVideoIndex = ref(-1)
  const previewVideos = ref<VideoSubtitleData[]>([])

  const parseTimeToSeconds = (timeStr: string): number => {
    const match = timeStr.match(/(\d{2}):(\d{2}):(\d{2}),(\d{3})/)
    if (!match) { return 0 }
    const [, hours, minutes, seconds, milliseconds] = match
    return parseInt(hours) * 3600 + parseInt(minutes) * 60 + parseInt(seconds) + parseInt(milliseconds) / 1000
  }

  const formatTime = (seconds: number): string => {
    const hours = Math.floor(seconds / 3600)
    const minutes = Math.floor((seconds % 3600) / 60)
    const secs = Math.floor(seconds % 60)
    return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
  }

  const exportAllSubtitles = async () => {
    try {
      showSubtitleImportDialog.value = false
      showSubtitleDialog.value = true
    } catch (error) {
      console.error('导出字幕失败:', error)
      ElMessage.error('导出字幕失败')
    }
  }

  const importSubtitles = async () => {
    try {
      showSubtitleImportDialog.value = true
    } catch (error) {
      console.error('[TeacherWindow] 导入字幕失败:', error)
      ElMessage.error('导入字幕失败')
    }
  }

  const handleSubtitleImport = (file: { name: string; raw: File }) => {
    try {
      const reader = new FileReader()
      reader.onload = (e) => {
        try {
          const content = e.target?.result as string
          let subtitles: SubtitleItem[] = []

          if (file.name.endsWith('.srt')) {
            subtitles = parseSRT(content)
          } else if (file.name.endsWith('.json')) {
            subtitles = JSON.parse(content)
          } else if (file.name.endsWith('.txt')) {
            subtitles = parseTXT(content)
          }

          importedSubtitles.value = subtitles
          ElMessage.success(`成功解析 ${subtitles.length} 条字幕`)
        } catch (error) {
          console.error('[TeacherWindow] 解析字幕文件失败:', error)
          ElMessage.error('解析字幕文件失败: ' + (error as Error).message)
        }
      }
      reader.readAsText(file.raw)
    } catch (error) {
      console.error('[TeacherWindow] 导入字幕失败:', error)
      ElMessage.error('导入字幕失败')
    }
  }

  const parseSRT = (content: string): SubtitleItem[] => {
    const lines = content.split('\n')
    const subtitles: SubtitleItem[] = []
    let currentSubtitle: SubtitleItem | null = null
    let lineIndex = 0

    while (lineIndex < lines.length) {
      const line = lines[lineIndex].trim()
      if (!line) {
        if (currentSubtitle && currentSubtitle.text) {
          subtitles.push(currentSubtitle)
        }
        currentSubtitle = null
        lineIndex++
        continue
      }

      if (!currentSubtitle) {
        currentSubtitle = {
          index: parseInt(line),
          startTime: '',
          endTime: '',
          text: ''
        }
        lineIndex++
        continue
      }

      if (currentSubtitle.startTime === '') {
        const timeMatch = line.match(/(\d{2}:\d{2}:\d{2},\d{3})\s*-->\s*(\d{2}:\d{2}:\d{2},\d{3})/)
        if (timeMatch) {
          currentSubtitle.startTime = timeMatch[1]
          currentSubtitle.endTime = timeMatch[2]
        }
        lineIndex++
        continue
      }

      if (currentSubtitle.text) {
        currentSubtitle.text += '\n' + line
      } else {
        currentSubtitle.text = line
      }
      lineIndex++
    }

    if (currentSubtitle && currentSubtitle.text) {
      subtitles.push(currentSubtitle)
    }

    return subtitles
  }

  const parseTXT = (content: string): SubtitleItem[] => {
    const lines = content.split('\n').filter(line => line.trim())
    return lines.map((line, index) => ({
      index: index + 1,
      startTime: '00:00:00,000',
      endTime: '00:00:05,000',
      text: line.trim()
    }))
  }

  const confirmImportSubtitles = () => {
    try {
      importedSubtitles.value.forEach(subtitle => {
        subtitleStore.addSubtitle({
          startTime: subtitle.startTime,
          endTime: subtitle.endTime,
          text: subtitle.text
        })
      })

      ElMessage.success(`已导入 ${importedSubtitles.value.length} 条字幕`)
      showSubtitleImportDialog.value = false
      importedSubtitles.value = []
    } catch (error) {
      console.error('[TeacherWindow] 确认导入字幕失败:', error)
      ElMessage.error('导入失败')
    }
  }

  const editSubtitle = (videoIndex: number, subtitleIndex: number) => {
    try {
      const subtitles = subtitleStore.subtitles
      if (subtitleIndex >= 0 && subtitleIndex < subtitles.length) {
        const subtitle = subtitles[subtitleIndex]
        editingSubtitle.value = {
          index: subtitleIndex,
          startTime: subtitle.startTime,
          endTime: subtitle.endTime,
          text: subtitle.text
        }
        showSubtitleEditDialog.value = true
      } else {
        ElMessage.warning('字幕不存在')
      }
    } catch (error) {
      console.error('[TeacherWindow] 编辑字幕失败:', error)
      ElMessage.error('编辑失败')
    }
  }

  const saveEditedSubtitle = () => {
    try {
      if (editingSubtitle.value && editingSubtitle.value.index !== undefined) {
        const index = editingSubtitle.value.index
        subtitleStore.subtitles[index] = {
          startTime: editingSubtitle.value.startTime,
          endTime: editingSubtitle.value.endTime,
          text: editingSubtitle.value.text
        }
        ElMessage.success('字幕已保存')
        showSubtitleEditDialog.value = false
        editingSubtitle.value = null
      }
    } catch (error) {
      console.error('[TeacherWindow] 保存字幕失败:', error)
      ElMessage.error('保存失败')
    }
  }

  const deleteSubtitle = (videoIndex: number, subtitleIndex: number) => {
    try {
      if (subtitleIndex >= 0 && subtitleIndex < subtitleStore.subtitles.length) {
        subtitleStore.subtitles.splice(subtitleIndex, 1)
        ElMessage.success('字幕已删除')
      } else {
        ElMessage.warning('字幕不存在')
      }
    } catch (error) {
      console.error('[TeacherWindow] 删除字幕失败:', error)
      ElMessage.error('删除失败')
    }
  }

  const showSubtitleManager = () => {
    showSubtitleDialog.value = true
  }

  const clearAllSubtitles = () => {
    try {
      subtitleStore.clearSubtitles()
      ElMessage.success('所有字幕已清除')
    } catch (error) {
      console.error('清除字幕失败:', error)
      ElMessage.error('清除字幕失败')
    }
  }

  const clearSubtitles = () => {
    clearAllSubtitles()
  }

  const exportSubtitles = async () => {
    try {
      exporting.value = true

      let content = ''
      let filename = `subtitles_${Date.now()}`
      let mimeType = 'text/plain'

      switch (exportFormat.value) {
        case 'srt':
          content = exportToSRT()
          filename += '.srt'
          mimeType = 'text/plain'
          break
        case 'json':
          content = exportToJSON()
          filename += '.json'
          mimeType = 'application/json'
          break
        case 'txt':
          content = exportToTXT()
          filename += '.txt'
          mimeType = 'text/plain'
          break
      }

      exportPreview.value = content

      const blob = new Blob([content], { type: mimeType })
      const url = URL.createObjectURL(blob)
      const link = document.createElement('a')
      link.href = url
      link.download = filename
      link.click()
      URL.revokeObjectURL(url)

      ElMessage.success(`字幕已导出为 ${exportFormat.value.toUpperCase()} 格式`)
    } catch (error) {
      console.error('[TeacherWindow] 导出字幕失败:', error)
      ElMessage.error('导出失败: ' + (error as Error).message)
    } finally {
      exporting.value = false
    }
  }

  const exportToSRT = (): string => {
    let srtContent = ''
    let globalIndex = 1

    generatedSubtitles.value.forEach(videoSub => {
      if (videoSub.subtitles) {
        videoSub.subtitles.forEach(sub => {
          srtContent += `${globalIndex}\n`
          srtContent += `${sub.startTime} --> ${sub.endTime}\n`
          srtContent += `${sub.text}\n\n`
          globalIndex++
        })
      }
    })

    return srtContent
  }

  const exportToJSON = (): string => {
    return JSON.stringify(generatedSubtitles.value, null, 2)
  }

  const exportToTXT = (): string => {
    let txtContent = ''

    generatedSubtitles.value.forEach(videoSub => {
      if (videoSub.subtitles) {
        txtContent += `=== ${videoSub.videoName} ===\n`
        videoSub.subtitles.forEach(sub => {
          txtContent += `[${sub.startTime}] ${sub.text}\n`
        })
        txtContent += '\n'
      }
    })

    return txtContent
  }

  const toggleVideoSubtitle = async () => {
    try {
      await realtimeSubtitle.toggleRealtimeSubtitle()
    } catch (error) {
      console.error('[TeacherWindow] 切换实时字幕失败:', error)
      ElMessage.error('操作失败: ' + ((error as Error)?.message || String(error)))
    }
  }

  const onPreviewVideoSelected = (index: number) => {
    console.log('[TeacherWindow] 预览视频已选择:', index)
    selectedVideoIndex.value = index
  }

  const totalSubtitleCount = computed(() => {
    return generatedSubtitles.value.reduce((total, videoSub) => {
      return total + (videoSub.subtitles?.length || 0)
    }, 0)
  })

  const avgSubtitleCount = computed(() => {
    const videoCount = generatedSubtitles.value.length
    if (videoCount === 0) { return 0 }
    return Math.round(totalSubtitleCount.value / videoCount)
  })

  const totalDuration = computed(() => {
    let totalSeconds = 0
    generatedSubtitles.value.forEach(videoSub => {
      if (videoSub.subtitles && videoSub.subtitles.length > 0) {
        const lastSub = videoSub.subtitles[videoSub.subtitles.length - 1]
        totalSeconds += parseTimeToSeconds(lastSub.endTime)
      }
    })
    return formatTime(totalSeconds)
  })

  const handleExportSubtitles = async () => {
    try {
      await exportAllSubtitles()
    } catch (error) {
      console.error('[TeacherWindow] 导出字幕失败:', error)
    }
  }

  const handleImportSubtitles = async () => {
    try {
      await importSubtitles()
    } catch (error) {
      console.error('[TeacherWindow] 导入字幕失败:', error)
    }
  }

  const handleClearSubtitles = () => {
    try {
      clearAllSubtitles()
    } catch (error) {
      console.error('[TeacherWindow] 清除字幕失败:', error)
    }
  }

  const handleEditSubtitle = ({ videoIndex, subtitleIndex }: { videoIndex: number; subtitleIndex: number }) => {
    editSubtitle(videoIndex, subtitleIndex)
  }

  const handleDeleteSubtitle = ({ videoIndex, subtitleIndex }: { videoIndex: number; subtitleIndex: number }) => {
    deleteSubtitle(videoIndex, subtitleIndex)
  }

  return {
    importedSubtitles,
    editingSubtitle,
    globalSubtitle,
    subtitleVisible,
    currentSubtitleText,
    generatedSubtitles,
    activeSubtitleTab,
    exportFormat,
    exporting,
    exportPreview,
    selectedVideoIndex,
    previewVideos,
    exportAllSubtitles,
    importSubtitles,
    handleSubtitleImport,
    parseSRT,
    parseTXT,
    confirmImportSubtitles,
    editSubtitle,
    saveEditedSubtitle,
    deleteSubtitle,
    showSubtitleManager,
    clearAllSubtitles,
    clearSubtitles,
    exportSubtitles,
    exportToSRT,
    exportToJSON,
    exportToTXT,
    toggleVideoSubtitle,
    onPreviewVideoSelected,
    totalSubtitleCount,
    avgSubtitleCount,
    totalDuration,
    handleExportSubtitles,
    handleImportSubtitles,
    handleClearSubtitles,
    handleEditSubtitle,
    handleDeleteSubtitle
  }
}
