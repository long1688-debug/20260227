/**
 * 渲染引擎管理 Composable
 *
 * 职责：
 * - 管理渲染引擎的状态、布局、绘制模式等
 * - 管理视频源与渲染引擎的映射关系
 * - 提供渲染引擎的事件回调处理
 *
 * 设计模式：
 * - 依赖注入：通过 options 参数注入 store 和响应式引用，便于测试和解耦
 */

import { ref, computed, type Ref } from 'vue'
import { ElMessage } from 'element-plus'

/**
 * 渲染源接口
 */
export interface RenderSource {
  id: string
  name: string
  type: string
  url?: string
  deviceId?: string
  stream?: MediaStream
  properties: Record<string, unknown>
}

/**
 * 信号源接口（简化版，用于渲染引擎内部）
 */
export interface SourceLike {
  id: string
  name: string
  type: string
  url?: string
  streamUrl?: string
  rtspUrl?: string
  deviceId?: string
  stream?: MediaStream
  properties?: Record<string, unknown>
  username?: string
  password?: string
  protocol?: string
  addedToPreview?: boolean
  status?: string
}

/**
 * 信号源存储接口（简化版）
 */
export interface SourceStoreLike {
  sources: SourceLike[]
  setSourceStreamStatus: (sourceId: string, status: string) => void
  updateSource: (sourceId: string, updates: Partial<SourceLike>) => void
  selectSource: (source: SourceLike) => void
}

/**
 * 渲染引擎组件引用接口
 */
export interface RenderEngineRef {
  capture: () => string | null
}

/**
 * 渲染引擎事件接口
 */
export interface RenderErrorEvent {
  error: { message?: string } | string
}

export interface SourceReadyEvent {
  sourceId: string
}

export interface SourceErrorEvent {
  sourceId: string
  error: unknown
}

export interface RenderElementClickEvent {
  element?: { id?: string; sourceId?: string }
}

export interface VirtualOutputFlipEvent {
  detail: { isFlipped: boolean }
}

/**
 * Composable 选项参数
 */
export interface UseTeacherRenderOptions {
  sourceStore: SourceStoreLike
  canvasSourceMap: Ref<Record<number, string>>
  currentLayout: Ref<number>
}

/**
 * Composable 返回值接口
 */
export interface UseTeacherRenderReturn {
  renderEngineRef: Ref<RenderEngineRef | null>
  selectedCameraId: Ref<string>
  activeSources: Ref<SourceLike[]>
  renderLayoutType: Ref<string>
  isDrawingMode: Ref<boolean>
  useRenderEngine: Ref<boolean>
  isRenderReady: Ref<boolean>
  mappedRenderSources: ReturnType<typeof computed<RenderSource[]>>
  onRenderReady: () => void
  onRenderError: (e: RenderErrorEvent) => void
  onSourceReady: (e: SourceReadyEvent) => void
  onSourceError: (e: SourceErrorEvent) => void
  onRenderElementClick: (e: RenderElementClickEvent) => void
  toggleDrawingMode: () => void
  captureScreen: () => void
  switchRenderLayout: () => void
  addSourceToRender: (source: SourceLike) => void
  removeSourceFromRender: (sourceId: string) => void
  selectCamera: (deviceId: string) => Promise<void>
  toggleRenderEngine: () => void
  handleVirtualOutputFlipChanged: (event: VirtualOutputFlipEvent) => void
}

/**
 * 源类型映射到渲染引擎支持的类型
 */
function mapSourceType(sourceType: string): string {
  const typeMap: Record<string, string> = {
    'localVideo': 'video',
    'localDevice': 'camera',
    'networkCamera': 'netcam',
    'networkStream': 'netcam',
    'remoteDesktop': 'desktop',
    'screenShare': 'screen',
    'localCamera': 'camera',
    'camera': 'camera',
    'video': 'video',
    'ppt': 'web',
    'pptx': 'web',
    'word': 'web',
    'doc': 'web',
    'docx': 'web',
    'pdf': 'web',
    'image': 'image',
    'captureCard': 'camera'
  }

  const mappedType = typeMap[sourceType] || 'video'
  console.log(`[TeacherWindow] 映射源类型: ${sourceType} -> ${mappedType}`)
  return mappedType
}

/**
 * 根据布局获取可见画布索引列表
 */
function getVisibleCanvasIndices(layout: number): number[] {
  const layoutCellMap: Record<number, number> = {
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

  const count = layoutCellMap[layout]
  if (count) {
    return Array.from({ length: count }, (_, i) => i + 1)
  }
  return [1]
}

export function useTeacherRender(
  options: UseTeacherRenderOptions
): UseTeacherRenderReturn {
  const { sourceStore, canvasSourceMap, currentLayout } = options

  const renderEngineRef = ref<RenderEngineRef | null>(null)
  const selectedCameraId = ref<string>('')
  const activeSources = ref<SourceLike[]>([])
  const renderLayoutType = ref<string>('single')
  const isDrawingMode = ref<boolean>(false)
  const useRenderEngine = ref<boolean>(false)
  const isRenderReady = ref<boolean>(false)

  const allSources = computed<SourceLike[]>(() => {
    return sourceStore.sources.map(source => ({
      ...source,
      addedToPreview: source.addedToPreview || false
    }))
  })

  const mappedRenderSources = computed<RenderSource[]>(() => {
    if (!useRenderEngine.value) {
      return []
    }

    const sources: RenderSource[] = []

    const validIndices = getVisibleCanvasIndices(currentLayout.value)

    validIndices.forEach(index => {
      const sourceId = canvasSourceMap.value[index]
      if (sourceId) {
        const source = allSources.value.find(s => s.id === sourceId)
        if (source) {
          const renderSource: RenderSource = {
            id: source.id,
            name: source.name,
            type: mapSourceType(source.type),
            url: source.url || source.streamUrl || source.rtspUrl,
            deviceId: source.deviceId || source.properties?.deviceId as string | undefined,
            stream: source.stream || source.properties?.stream as MediaStream | undefined,
            properties: {
              ...source.properties,
              rtspUrl: source.rtspUrl,
              streamUrl: source.streamUrl,
              username: source.username,
              password: source.password,
              protocol: source.protocol
            }
          }

          console.log(`[TeacherWindow] 转换渲染源: ${source.name} -> type: ${renderSource.type}, url: ${renderSource.url}`)
          sources.push(renderSource)
        }
      }
    })

    return sources
  })

  const onRenderReady = (): void => {
    console.log('[TeacherWindow] 渲染引擎就绪')
    isRenderReady.value = true
  }

  const onRenderError = (e: RenderErrorEvent): void => {
    console.error('[TeacherWindow] 渲染引擎错误:', e.error)
    isRenderReady.value = false
    ElMessage.error('渲染引擎错误: ' + (e.error?.message || e.error || '未知错误'))
  }

  const onSourceReady = (e: SourceReadyEvent): void => {
    console.log('[TeacherWindow] 数据源就绪:', e.sourceId)
    if (e.sourceId) {
      sourceStore.setSourceStreamStatus(e.sourceId, 'connected')
      sourceStore.updateSource(e.sourceId, { status: 'online' })
    }
  }

  const onSourceError = (e: SourceErrorEvent): void => {
    console.error('[TeacherWindow] 数据源错误:', e.sourceId, e.error)
    if (e.sourceId) {
      sourceStore.setSourceStreamStatus(e.sourceId, 'disconnected')
      sourceStore.updateSource(e.sourceId, { status: 'offline' })
    }
  }

  const onRenderElementClick = (e: RenderElementClickEvent): void => {
    console.log('[TeacherWindow] 渲染元素点击:', e.element?.id)
    if (e.element?.sourceId) {
      const source = sourceStore.sources.find(s => s.id === e.element?.sourceId)
      if (source) {
        sourceStore.selectSource(source)
      }
    }
  }

  const toggleDrawingMode = (): void => {
    isDrawingMode.value = !isDrawingMode.value
    console.log('[TeacherWindow] 绘制模式:', isDrawingMode.value ? '开启' : '关闭')
  }

  const captureScreen = (): void => {
    if (renderEngineRef.value) {
      const dataUrl = renderEngineRef.value.capture()
      if (dataUrl) {
        const link = document.createElement('a')
        link.download = `capture_${Date.now()}.png`
        link.href = dataUrl
        link.click()
      }
    }
  }

  const switchRenderLayout = (): void => {
    const layouts = ['single', 'grid-1x2', 'grid-2x2', 'grid-3x3', 'picture-in-picture']
    const currentIndex = layouts.indexOf(renderLayoutType.value)
    const nextIndex = (currentIndex + 1) % layouts.length
    renderLayoutType.value = layouts[nextIndex]
    console.log('[TeacherWindow] 切换渲染布局:', renderLayoutType.value)
  }

  const addSourceToRender = (source: SourceLike): void => {
    const exists = activeSources.value.find(s => s.id === source.id)
    if (!exists) {
      activeSources.value.push(source)
      console.log('[TeacherWindow] 添加视频源到渲染引擎:', source.name)
    }
  }

  const removeSourceFromRender = (sourceId: string): void => {
    activeSources.value = activeSources.value.filter(s => s.id !== sourceId)
    console.log('[TeacherWindow] 从渲染引擎移除视频源:', sourceId)
  }

  const selectCamera = async (deviceId: string): Promise<void> => {
    selectedCameraId.value = deviceId
    console.log('[TeacherWindow] 选择摄像头:', deviceId)
  }

  const toggleRenderEngine = (): void => {
    useRenderEngine.value = !useRenderEngine.value
    console.log('[TeacherWindow] 渲染引擎模式:', useRenderEngine.value ? '开启' : '关闭')

    if (useRenderEngine.value && activeSources.value.length === 0) {
      const cameraSource = sourceStore.sources.find(s => s.type === 'camera' || s.type === 'usb')
      if (cameraSource) {
        addSourceToRender(cameraSource)
      }
    }
  }

  const handleVirtualOutputFlipChanged = (event: VirtualOutputFlipEvent): void => {
    const { isFlipped } = event.detail
    console.log('[TeacherWindow] 🔄 虚拟输出镜像翻转:', isFlipped)
  }

  const convertLayoutType = (layoutNum: number): string => {
    const layoutMap: Record<number, string> = {
      1: 'single',
      2: 'grid-1x2',
      3: 'grid-1x2',
      4: 'grid-2x2',
      5: 'grid-2x2',
      7: 'grid-3x3',
      10: 'grid-3x3',
      11: 'grid-3x3',
      12: 'grid-3x3',
      13: 'grid-3x3',
      18: 'single',
    }
    return layoutMap[layoutNum] || 'single'
  }

  return {
    renderEngineRef,
    selectedCameraId,
    activeSources,
    renderLayoutType,
    isDrawingMode,
    useRenderEngine,
    isRenderReady,
    mappedRenderSources,
    onRenderReady,
    onRenderError,
    onSourceReady,
    onSourceError,
    onRenderElementClick,
    toggleDrawingMode,
    captureScreen,
    switchRenderLayout,
    addSourceToRender,
    removeSourceFromRender,
    selectCamera,
    toggleRenderEngine,
    handleVirtualOutputFlipChanged,
    convertLayoutType
  }
}
