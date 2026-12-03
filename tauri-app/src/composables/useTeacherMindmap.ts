import { reactive } from 'vue'
import { ElMessage } from 'element-plus'

interface MindmapEditDialogState {
  visible: boolean
  title: string
  source: any
  data: any
}

interface UseTeacherMindmapOptions {
  sourceStore: any
  canvasSourceMap: any
  currentLayout: any
  allSources: any
  mappedCanvasSources: any
  getVisibleCanvasIndices: (layout: number) => number[]
  assignSource: (slot: number, sourceId: string) => void
}

export function useTeacherMindmap(options: UseTeacherMindmapOptions) {
  const {
    sourceStore,
    canvasSourceMap,
    currentLayout,
    allSources,
    mappedCanvasSources,
    getVisibleCanvasIndices,
    assignSource
  } = options

  const mindmapEditDialog = reactive<MindmapEditDialogState>({
    visible: false,
    title: '思维导图编辑',
    source: null,
    data: null
  })

  const handleEditMindmap = (source: any) => {
    if (!source) { return }
    let mindmapData = null
    if (source.content) {
      try {
        mindmapData = typeof source.content === 'string' ? JSON.parse(source.content) : source.content
      } catch (e) {
        console.warn('[TeacherWindow] 解析思维导图数据失败:', e)
      }
    }
    mindmapEditDialog.title = source.name || '思维导图编辑'
    mindmapEditDialog.source = source
    mindmapEditDialog.data = mindmapData
    mindmapEditDialog.visible = true
  }

  const handleMindmapSave = (data: any) => {
    if (mindmapEditDialog.source) {
      mindmapEditDialog.source.content = JSON.stringify(data)
      sourceStore.updateSource(mindmapEditDialog.source.id, { content: JSON.stringify(data) })
      const sourceId = mindmapEditDialog.source.id
      const inCanvas = Object.values(canvasSourceMap.value).some((id: any) => id === sourceId)
      console.log('[handleMindmapSave] 诊断:', {
        sourceId,
        sourceType: mindmapEditDialog.source.type,
        sourceName: mindmapEditDialog.source.name,
        inCanvas,
        canvasSourceMapBefore: { ...canvasSourceMap.value },
        currentLayout: currentLayout.value,
        visibleIndices: getVisibleCanvasIndices(currentLayout.value),
        allSourcesIds: allSources.value.map((s: any) => s.id),
        sourceInStore: !!sourceStore.sources.find((s: any) => s.id === sourceId)
      })
      if (!inCanvas) {
        const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
        const candidateIndices = visibleIndices.length > 0 ? visibleIndices : [1]
        let targetSlot = candidateIndices.find((i: number) => !canvasSourceMap.value[i])
        if (targetSlot === undefined) { targetSlot = candidateIndices[0] }
        canvasSourceMap.value = { ...canvasSourceMap.value, [targetSlot]: sourceId }
        if (typeof assignSource === 'function') {
          assignSource(targetSlot, sourceId)
        }
        console.log('[handleMindmapSave] 映射后:', {
          targetSlot,
          canvasSourceMapAfter: { ...canvasSourceMap.value },
          mappedCanvasSources: mappedCanvasSources.value.map((s: any) => ({ id: s.id, type: s.type, name: s.name }))
        })
        ElMessage.info(`思维导图已映射到格子 ${targetSlot}，当前布局: ${currentLayout.value}，可见格子: ${JSON.stringify(candidateIndices)}`)
      } else {
        ElMessage.info(`思维导图已在画布中 (inCanvas=true)，无需重新映射`)
      }
      ElMessage.success('思维导图已更新')
    } else {
      console.warn('[handleMindmapSave] mindmapEditDialog.source 为空!')
    }
    mindmapEditDialog.visible = false
  }

  const onMindmapEditClose = () => {
    mindmapEditDialog.visible = false
    mindmapEditDialog.source = null
    mindmapEditDialog.data = null
  }

  return {
    mindmapEditDialog,
    handleEditMindmap,
    handleMindmapSave,
    onMindmapEditClose
  }
}
