import { watch } from 'vue'

export interface UseTeacherSourceWatchOptions {
  sourceStore: {
    sources: Array<{
      id: string
      name: string
      type: string
      addedToPreview: boolean
      isClone?: boolean
    }>
  }
  videoPreviews: { value: Array<{ id: string }> }
  canvasSourceMap: { value: Record<number, string> }
  currentLayout: { value: number }
  addVideoSource: (source: unknown) => void
  removeVideoSource: (sourceId: string) => void
  getVisibleCanvasIndices: (layout: number) => number[]
  assignSource: (slot: number, sourceId: string) => void
}

export function useTeacherSourceWatch(options: UseTeacherSourceWatchOptions) {
  const {
    sourceStore,
    videoPreviews,
    canvasSourceMap,
    currentLayout,
    addVideoSource,
    removeVideoSource,
    getVisibleCanvasIndices,
    assignSource
  } = options

  watch(() => sourceStore.sources, (newSources, oldSources) => {
    if (newSources.length > oldSources.length) {
      const newSource = newSources[newSources.length - 1]
      if (newSource.isClone) {
        return
      }
      if (newSource.addedToPreview) {
        const existsInPreviews = videoPreviews.value.find(s => s.id === newSource.id)
        if (!existsInPreviews) {
          addVideoSource(newSource)
        }
        if (newSource.type === 'mindmap') {
          const inCanvas = Object.values(canvasSourceMap.value).some(id => id === newSource.id)
          if (!inCanvas) {
            const visibleIndices = getVisibleCanvasIndices(currentLayout.value)
            const candidateIndices = visibleIndices.length > 0 ? visibleIndices : [1]
            let targetSlot = candidateIndices.find(i => !canvasSourceMap.value[i])
            if (targetSlot === undefined) { targetSlot = candidateIndices[0] }
            canvasSourceMap.value = { ...canvasSourceMap.value, [targetSlot]: newSource.id }
            if (typeof assignSource === 'function') {
              assignSource(targetSlot, newSource.id)
            }
          }
        }
      }
    } else if (newSources.length < oldSources.length) {
      const removedSource = oldSources.find(old => !newSources.find(n => n.id === old.id))
      if (removedSource) {
        removeVideoSource(removedSource.id)
        Object.keys(canvasSourceMap.value).forEach(key => {
          if (canvasSourceMap.value[key] === removedSource.id) {
            delete canvasSourceMap.value[key]
          }
        })
      }
    } else {
      if (newSources.length === oldSources.length) {
        newSources.forEach((newSource, index) => {
          const oldSource = oldSources[index]
          if (oldSource && oldSource.addedToPreview !== newSource.addedToPreview) {
            if (newSource.addedToPreview) {
              const existsInPreviews = videoPreviews.value.find(s => s.id === newSource.id)
              if (!existsInPreviews) {
                addVideoSource(newSource)
              }
            } else {
              removeVideoSource(newSource.id)
              Object.keys(canvasSourceMap.value).forEach(key => {
                if (canvasSourceMap.value[key] === newSource.id) {
                  delete canvasSourceMap.value[key]
                }
              })
            }
          }
        })
      }
    }
  }, { deep: true })
}
