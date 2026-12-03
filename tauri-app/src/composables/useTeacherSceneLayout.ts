import { ref, computed, watch, type Ref } from 'vue'
import { ElMessage } from 'element-plus'

export interface BasicLayout {
  label: string
  value: number
}

export interface LayoutCellConfig {
  cols?: number
  rows?: number
  custom?: boolean
  special?: boolean
  free?: boolean
}

export const basicLayouts: BasicLayout[] = [
  { label: '1 分屏', value: 1 },
  { label: '2 分屏', value: 2 },
  { label: '3 分屏', value: 3 },
  { label: '4 分屏', value: 4 },
  { label: '6 分屏', value: 5 },
  { label: '9 分屏', value: 7 },
  { label: '16 分屏', value: 10 },
  { label: '25 分屏', value: 11 },
  { label: '36 分屏', value: 12 },
  { label: '49 分屏', value: 13 }
]

export const layoutCellMap: Record<number, LayoutCellConfig> = {
  1: { cols: 1, rows: 1 },
  2: { cols: 2, rows: 1 },
  3: { cols: 2, rows: 2, custom: true },
  4: { cols: 2, rows: 2 },
  5: { cols: 3, rows: 2 },
  7: { cols: 3, rows: 3 },
  10: { cols: 4, rows: 4 },
  11: { cols: 5, rows: 5 },
  12: { cols: 6, rows: 6 },
  13: { cols: 7, rows: 7 },
  14: { cols: 4, rows: 4, special: true },
  15: { cols: 4, rows: 4, special: true },
  16: { cols: 4, rows: 4, special: true },
  17: { cols: 4, rows: 4, special: true },
  18: { free: true }
}

interface UseTeacherSceneLayoutParams {
  sourceStore: any
  canvasSourceMap: Ref<Record<string, string>>
  videoPreviews: Ref<any[]>
  currentLayout: Ref<number>
  assignSource: (...args: any[]) => any
  saveToStorage: () => void
  addVideoSource: (...args: any[]) => any
  removeVideoSource: (...args: any[]) => any
  setCanvasSource: (...args: any[]) => any
  allSources: Ref<any[]>
  dragVideoPreviews: Ref<any[]>
  currentSceneId: Ref<string>
  scenes: Ref<any[]>
  layoutStates: Record<string, any>
  canvasStore: any
  addScene: (templateId: number, name: string) => string
  removeScene: (sceneId: string) => boolean
  duplicateScene: (sceneId: string) => string | null
}

export function useTeacherSceneLayout(params: UseTeacherSceneLayoutParams) {
  const {
    sourceStore,
    canvasSourceMap,
    videoPreviews,
    currentLayout,
    assignSource,
    saveToStorage,
    addVideoSource,
    removeVideoSource,
    setCanvasSource,
    allSources,
    dragVideoPreviews,
    currentSceneId,
    scenes,
    layoutStates,
    canvasStore,
    addScene,
    removeScene,
    duplicateScene
  } = params

  let isHandlingLayoutChange = false
  const isMaximized = ref(false)
  const maximizedIndex = ref<number | null>(null)
  const customGridCount = ref(4)
  const MAX_CUSTOM_GRID_COUNT = 49

  watch(currentLayout, (newLayout, oldLayout) => {
    if (isHandlingLayoutChange) {
      console.log(`[布局切换] watch 跳过（handleLayoutChange 已处理）`)
      isHandlingLayoutChange = false
      return
    }

    console.log(`[布局切换] watch 触发 - oldLayout: ${oldLayout}, newLayout: ${newLayout}`)

    if (oldLayout !== undefined && oldLayout !== newLayout) {
      console.log(`[布局切换] 从 ${oldLayout} 分屏切换到 ${newLayout} 分屏`)
      saveCurrentLayoutState(oldLayout)
      maximizedIndex.value = null
      isMaximized.value = false
      videoPreviews.value = []
    } else if (oldLayout === undefined) {
      console.log(`[布局切换] 初始化布局 ${newLayout}`)
    }
  })

  const getLayoutKey = (layout: number | string): string => {
    return String(layout)
  }

  const saveCurrentLayoutState = (layout: number | string): void => {
    const layoutKey = getLayoutKey(layout)
    console.log(`[布局状态] 保存布局 ${layoutKey} 的 UI 状态`)
  }

  const restoreLayoutState = (layout: number | string): void => {
    const layoutKey = getLayoutKey(layout)
    console.log(`[布局状态] 恢复布局 ${layoutKey} 的 UI 状态`)
  }

  const clearAllVideoPreviews = (): void => {
    dragVideoPreviews.value = []
    Object.keys(canvasSourceMap.value).forEach(key => {
      delete canvasSourceMap.value[key]
    })
    videoPreviews.value = []
    console.log('[布局状态] 已清空所有预览')
  }

  const getVisibleCanvasIndices = (layout: number): number[] => {
    const cellMap: Record<number, number> = {
      1: 1,
      2: 2,
      3: 3,
      4: 4,
      5: 6,
      7: 9,
      10: 16,
      11: 25,
      12: 36,
      13: 49,
      14: 2,
      15: 2,
      16: 2,
      17: 2
    }

    if (layout === 18) {
      return []
    }

    const count = cellMap[layout]
    if (count) {
      return Array.from({ length: count }, (_, i) => i + 1)
    }
    return [1]
  }

  const handleSceneChange = async (newSceneId: string): Promise<void> => {
    try {
      console.log(`[场景切换] handleSceneChange 被调用: newSceneId=${newSceneId}`)

      if (!newSceneId) {
        console.error('[场景切换] ❌ 无效的场景ID')
        return
      }

      const oldSceneId = currentSceneId.value
      if (oldSceneId === newSceneId) {
        console.log('[场景切换] 同一个场景，无需切换')
        return
      }

      isHandlingLayoutChange = true

      const oldScene = scenes.value.find((s: any) => s.id === oldSceneId)
      const newScene = scenes.value.find((s: any) => s.id === newSceneId)
      if (!newScene) {
        console.error(`[场景切换] ❌ 场景不存在: ${newSceneId}`)
        return
      }

      const oldTemplateId = oldScene?.templateId || currentLayout.value
      const newTemplateId = newScene.templateId
      const isOldFree = oldTemplateId === 18
      const isNewFree = newTemplateId === 18

      console.log(`[场景切换] ${oldSceneId}(模板=${oldTemplateId}) -> ${newSceneId}(模板=${newTemplateId})`)

      if (!layoutStates[oldSceneId]) {
        layoutStates[oldSceneId] = { slots: {}, maximizedIndex: null, freeSources: [] }
      }

      if (isOldFree) {
        layoutStates[oldSceneId].freeSources = canvasStore.sources.map((s: any) => {
          const cloned = JSON.parse(JSON.stringify(s))
          if (s.stream) { cloned.stream = s.stream }
          if (s.streamId) { cloned.streamId = s.streamId }
          if (s.properties?.stream) { cloned.properties.stream = s.properties.stream }
          if (s.properties?.streamId) { cloned.properties.streamId = s.properties.streamId }
          return cloned
        })
        layoutStates[oldSceneId].maximizedIndex = maximizedIndex.value
        console.log(`[场景切换] 已保存自由布局场景 ${oldSceneId}`)
      } else {
        const oldSlots: Record<string, any> = {}
        Object.keys(canvasSourceMap.value).forEach(key => {
          const sourceId = canvasSourceMap.value[key]
          if (sourceId) {
            const source = allSources.value.find((s: any) => s.id === sourceId)
            oldSlots[key] = source ? JSON.parse(JSON.stringify(source)) : sourceId
          }
        })
        layoutStates[oldSceneId].slots = oldSlots
        layoutStates[oldSceneId].maximizedIndex = maximizedIndex.value
        console.log(`[场景切换] 已保存标准布局场景 ${oldSceneId}`)
      }

      if (!isNewFree) {
        canvasSourceMap.value = {}
        console.log('[场景切换] 已清空 canvasSourceMap')
      }

      currentSceneId.value = newSceneId
      currentLayout.value = newTemplateId

      videoPreviews.value = []
      maximizedIndex.value = null
      isMaximized.value = false

      if (layoutStates[newSceneId]) {
        const state = layoutStates[newSceneId]

        if (isNewFree) {
          if (state.freeSources?.length > 0) {
            canvasStore.sources = state.freeSources
            console.log(`[场景切换] 已恢复自由布局场景 ${newSceneId}: ${state.freeSources.length} 个信号源`)
          } else {
            canvasStore.clearCanvas()
          }
          maximizedIndex.value = state.maximizedIndex || null
          isMaximized.value = maximizedIndex.value !== null
        } else {
          const savedSlots = state.slots || {}
          const validIndices = getVisibleCanvasIndices(newTemplateId)
          const newMap: Record<string, string> = {}
          const sourcesToRestore: any[] = []

          validIndices.forEach(idx => {
            const key = String(idx)
            const slotData = savedSlots[key] || savedSlots[idx]
            if (slotData) {
              const sid = typeof slotData === 'string' ? slotData : slotData?.id
              if (sid) {
                newMap[key] = sid
                if (typeof slotData === 'object') { sourcesToRestore.push(slotData) }
              }
            }
          })

          sourcesToRestore.forEach(obj => {
            if (!sourceStore.sources.some((s: any) => s.id === obj.id)) {
              sourceStore.addSource(obj, { forceAdd: true })
            }
          })

          canvasSourceMap.value = newMap
          console.log(`[场景切换] 已恢复标准布局场景 ${newSceneId}: ${Object.keys(newMap).length} 个信号源`)

          maximizedIndex.value = state.maximizedIndex || null
          isMaximized.value = maximizedIndex.value !== null
        }
      } else {
        if (isNewFree) { canvasStore.clearCanvas() }
        else { canvasSourceMap.value = {} }
        maximizedIndex.value = null
        isMaximized.value = false
        console.log(`[场景切换] 场景 ${newSceneId} 无保存状态，已初始化空布局`)
      }

      saveToStorage()

      window.dispatchEvent(new CustomEvent('ai-gesture-scene-switched'))
    } catch (error) {
      console.error('[场景切换] 失败:', error)
      ElMessage.error('切换场景失败')
    } finally {
      setTimeout(() => { isHandlingLayoutChange = false }, 100)
    }
  }

  const handleAddScene = ({ templateId, name }: { templateId: number, name: string }): void => {
    const id = addScene(templateId, name)
    handleSceneChange(id)
  }

  const handleRemoveScene = async (sceneId: string): Promise<void> => {
    const wasCurrent = currentSceneId.value === sceneId

    if (wasCurrent && scenes.value.length > 1) {
      const currentIndex = scenes.value.findIndex((s: any) => s.id === sceneId)
      const nextScene = currentIndex > 0
        ? scenes.value[currentIndex - 1]
        : scenes.value[currentIndex + 1] || scenes.value[0]
      if (nextScene && nextScene.id !== sceneId) {
        await handleSceneChange(nextScene.id)
      }
    }

    if (removeScene(sceneId)) {
      saveToStorage()
    }
  }

  const handleRenameScene = ({ sceneId, name }: { sceneId: string, name: string }): void => {
    console.log('[TeacherWindow] 场景重命名:', sceneId, name)
    saveToStorage()
  }

  const handleDuplicateScene = async (sceneId: string): Promise<void> => {
    const newId = duplicateScene(sceneId)
    if (newId) {
      await handleSceneChange(newId)
      saveToStorage()
    } else {
      ElMessage.error('复制场景失败')
    }
  }

  const handleLayoutChange = async (newLayout: number): Promise<void> => {
    console.log(`[兼容] handleLayoutChange 被调用，转发到场景系统: newLayout=${newLayout}`)
    const scene = scenes.value.find((s: any) => s.templateId === newLayout && s.id === currentSceneId.value)
    if (scene) {
      return
    }
    const targetScene = scenes.value.find((s: any) => s.templateId === newLayout)
    if (targetScene) {
      handleSceneChange(targetScene.id)
    } else {
      const name = basicLayouts.find(layout => layout.value === newLayout)?.label || `布局${newLayout}`
      const id = addScene(newLayout, name)
      handleSceneChange(id)
    }
  }

  const gridStyle = computed(() => {
    const layout = currentLayout.value

    if (layout === 18) {
      return {
        display: 'block',
        position: 'relative'
      }
    }

    const config = layoutCellMap[layout]
    if (!config) {
      return {
        'grid-template-columns': '1fr',
        'grid-template-rows': '1fr'
      }
    }

    if (config.special) {
      return {}
    }

    if (config.custom) {
      return {
        'grid-template-columns': '1fr 1fr',
        'grid-template-rows': '1fr 1fr'
      }
    }

    return {
      'grid-template-columns': `repeat(${config.cols}, 1fr)`,
      'grid-template-rows': `repeat(${config.rows}, 1fr)`
    }
  })

  const getCanvasSourceId = (index: number | string): string | null => {
    return canvasSourceMap.value[index] || null
  }

  const getCanvasVideoSource = (index: number | string): any => {
    const sourceId = getCanvasSourceId(index)
    if (!sourceId) { return null }
    return videoPreviews.value.find(s => s.id === sourceId)
  }

  const isHiddenInLayout = (index: number): boolean => {
    const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
    return !visibleIndices.includes(index)
  }

  const handleDoubleClick = (index: number): void => {
    console.log('[TeacherWindow] 双击视频格子:', index, '当前最大化状态:', isMaximized.value, maximizedIndex.value)

    const sourceId = canvasSourceMap.value[index]

    if (!sourceId) {
      console.log('[TeacherWindow] 格子没有视频源，不处理双击')
      ElMessage.warning('请先拖拽信号源到该格子')
      return
    }

    if (isMaximized.value && maximizedIndex.value === index) {
      isMaximized.value = false
      maximizedIndex.value = null
      console.log('[TeacherWindow] 取消最大化')
    } else {
      isMaximized.value = true
      maximizedIndex.value = index
      console.log('[TeacherWindow] 最大化格子:', index)
    }
  }

  const handleToggleMaximize = (index: number): void => {
    console.log('[TeacherWindow] 切换最大化状态, index:', index, '当前:', isMaximized.value, maximizedIndex.value)

    if (isMaximized.value) {
      if (maximizedIndex.value === index) {
        console.log('[TeacherWindow] 退出全屏模式')
        isMaximized.value = false
        maximizedIndex.value = null
      } else {
        console.log('[TeacherWindow] 切换到格子', index, '全屏')
        maximizedIndex.value = index
      }
    } else {
      console.log('[TeacherWindow] 进入全屏模式，格子:', index)
      isMaximized.value = true
      maximizedIndex.value = index
    }
  }

  return {
    isMaximized,
    maximizedIndex,
    customGridCount,
    MAX_CUSTOM_GRID_COUNT,
    getLayoutKey,
    saveCurrentLayoutState,
    restoreLayoutState,
    clearAllVideoPreviews,
    getVisibleCanvasIndices,
    handleSceneChange,
    handleAddScene,
    handleRemoveScene,
    handleRenameScene,
    handleDuplicateScene,
    handleLayoutChange,
    handleDoubleClick,
    handleToggleMaximize,
    getCanvasSourceId,
    getCanvasVideoSource,
    isHiddenInLayout,
    gridStyle
  }
}
