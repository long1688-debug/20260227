import { ref, computed, type Ref, type ComputedRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ElMessage } from 'element-plus'
import { listCaptureDevices, filterCaptureCards, filterDocumentScanners } from '@/services/captureDeviceService'
import { buildLocalCameraVideoConstraints, getActualVideoSize } from '@/utils/sharedCameraStream'

interface Source {
  id: string
  name: string
  type: string
  status?: string
  addedToPreview?: boolean
  isClone?: boolean
  originalStreamId?: string
  streamId?: string
  deviceId?: string
  resolution?: string
  fps?: number
  stream?: MediaStream
  protocol?: string
  streamUrl?: string
  onvifUrl?: string
  needAuth?: boolean
  username?: string
  password?: string
  connectionStatus?: string
  loading?: boolean
  retryCount?: number
  address?: string
  mediaUrls?: string
  ptzDeviceId?: string
  capabilities?: Record<string, any>
  brand?: string
  createdAt?: string
  [key: string]: any
}

interface FormData {
  type: string
  name?: string
  deviceId?: string
  resolution?: string
  inputInterface?: string
  scanMode?: string
  autoEnhance?: boolean
  autoCrop?: boolean
  protocol?: string
  onvifUrl?: string
  streamUrl?: string
  needAuth?: boolean
  username?: string
  password?: string
  brand?: string
  ip?: string
  onvifPort?: number
  cameraIp?: string
  deviceCategory?: string
  [key: string]: any
}

interface UseTeacherSourceParams {
  sourceStore: any
  canvasSourceMap: Ref<Record<number, string>>
  videoPreviews: Ref<Source[]>
  currentLayout: Ref<number>
  addVideoSource: (source: Source) => void
  removeVideoSource: (sourceId: string) => void
  setCanvasSource: (index: number, sourceId: string) => void
  togglePip: (visible: boolean) => void
  setVideoPreviewRef: (sourceId: string, el: HTMLElement) => void
  videoPreviewRefs: Ref<Record<string, HTMLElement>>
  assignSource: (slotIndex: number, sourceId: string) => void
  saveToStorage: () => void
  allSources: ComputedRef<Source[]>
  dragOverIndex: Ref<number | null>
  draggedSourceType: Ref<string | null>
  isDraggingSource: Ref<boolean>
  currentSelectedSource: Ref<Source | null>
  handleMouseDown: (source: Source, event: MouseEvent, isFromPreview: boolean) => void
  handleDrop: (event: any, index: number) => void
  cloneSourceForCanvas: (source: Source, slotIndex: number, clone: boolean) => Source | null
  setCurrentSelectedSource: (source: Source) => void
  setVideoPreviews: (previews: Source[]) => void
  getVisibleCanvasIndices: (layout: number) => number[]
  mappedCanvasSources: ComputedRef<Source[]>
  annotationStore: any
  videoSourceManager: any
  resolveRtsp: (params: any) => Promise<any>
  unregisterSlaveVideo?: (canvasIndex: number, sourceId: string) => void
  clearMasterVideo?: (sourceId: string) => void
  seekAll?: (time: number, sourceId: string) => void
  onTouchStart?: (event: TouchEvent, source: Source) => void
  ptzStore?: any
}

export function useTeacherSource(params: UseTeacherSourceParams) {
  const {
    sourceStore,
    canvasSourceMap,
    videoPreviews,
    currentLayout,
    addVideoSource,
    removeVideoSource,
    setCanvasSource,
    togglePip,
    setVideoPreviewRef,
    videoPreviewRefs,
    assignSource,
    saveToStorage,
    allSources,
    dragOverIndex,
    draggedSourceType,
    isDraggingSource,
    currentSelectedSource,
    handleMouseDown,
    handleDrop,
    cloneSourceForCanvas,
    setCurrentSelectedSource,
    setVideoPreviews,
    getVisibleCanvasIndices,
    mappedCanvasSources,
    annotationStore,
    videoSourceManager,
    resolveRtsp,
    unregisterSlaveVideo,
    clearMasterVideo,
    seekAll,
    onTouchStart,
    ptzStore
  } = params

  // ============================================
  // 内部管理状态
  // ============================================
  const currentPage = ref(1)
  const pageSize = ref(6)
  const previewVideoRefs = ref<HTMLElement[]>([])
  const scannerDevicesList = ref<any[]>([])
  const captureDevicesList = ref<any[]>([])
  const localDevices = ref<MediaDeviceInfo[]>([])
  const playbackVideoUrl = ref('')
  const playbackVideoPath = ref('')
  const showNetworkDetailDialog = ref(false)
  const renameSourceTarget = ref<Source | null>(null)
  const sidePanelRef = ref<any>(null)

  // 对话框状态（信号源管理相关）
  const showAddSourceDialog = ref(false)
  const showRenameSourceDialog = ref(false)
  const showDistributeDialog = ref(false)
  const distributeSource = ref<Source | null>(null)

  const sourceTypeOptions = [
    { label: '本地摄像头', value: 'localCamera' },
    { label: '本地视频', value: 'localVideo' },
    { label: '网络摄像头', value: 'networkCamera' },
    { label: '屏幕共享', value: 'screenShare' },
    { label: '远程桌面', value: 'remoteDesktop' }
  ]

  // ============================================
  // 拖拽事件处理函数（供 VideoSection 调用）
  // ============================================
  const onDragOver = (event: DragEvent, index: number) => {
    if (typeof handleMouseDown === 'function') {
      // 使用 handleMouseDown 内部的拖拽逻辑
    }
    dragOverIndex.value = index
  }

  const onDragLeave = (event: DragEvent) => {
    dragOverIndex.value = null
  }

  const onDrop = (event: DragEvent, index: number) => {
    if (typeof handleDrop === 'function') {
      const source = {
        id: event?.dataTransfer?.getData('sourceId') || `drop_${Date.now()}`,
        type: event?.dataTransfer?.getData('sourceType') || 'localVideo',
        name: event?.dataTransfer?.getData('sourceName') || 'Dropped Source'
      }
      handleDrop(event, index)
    }
  }

  // ============================================
  // VideoGrid 画中画/录制/预览ref 事件处理
  // ============================================
  const handlePipDrop = (event: DragEvent) => {
    try {
      const sourceId = event.dataTransfer?.getData('sourceId')
      const jsonData = event.dataTransfer?.getData('application/json')
      let source: Source | null = null
      if (jsonData) {
        source = JSON.parse(jsonData)
      } else if (sourceId) {
        source = sourceStore.sources.find((s: Source) => s.id === sourceId) || null
      }
      if (source) {
        setCanvasSource(1, source.id)
        togglePip(true)
      }
    } catch (error) {
      console.error('[TeacherWindow] 画中画拖放失败:', error)
    }
  }

  const handlePipDragOver = (event: DragEvent) => {
    // 画中画区域拖拽悬停视觉反馈可在此处理
  }

  const handlePipDragLeave = (event: DragEvent) => {
    // 画中画区域拖拽离开处理
  }

  const handleSetVideoPreviewRef = ({ el, index }: { el: HTMLElement; index: number }) => {
    if (el && typeof setVideoPreviewRef === 'function') {
      const sourceId = canvasSourceMap.value[index]
      if (sourceId) {
        setVideoPreviewRef(sourceId, el)
      }
    }
  }

  const handleSetPipRef = (el: HTMLElement) => {
    if (el) {
      videoPreviewRefs.value['pip'] = el
    }
  }

  // ============================================
  // 信号源放置/清空处理
  // ============================================
  const handleDropSource = ({ source, slotIndex, position }: { source: Source; slotIndex: number; position: any }) => {
    console.log('[TeacherWindow] 从VideoSection接收放置事件:', { source, slotIndex, position })

    if (!source || !slotIndex) {
      console.error('[TeacherWindow] 无效的放置数据')
      return
    }

    const clonedSource = cloneSourceForCanvas(source, slotIndex, true)
    if (!clonedSource) {
      console.error('[TeacherWindow] 克隆源失败')
      ElMessage.error('添加信号源失败')
      return
    }

    canvasSourceMap.value[slotIndex] = clonedSource.id

    const layout = typeof currentLayout === 'object' && 'value' in currentLayout ? currentLayout.value : currentLayout
    if (typeof assignSource === 'function') {
      assignSource(slotIndex, clonedSource.id)
    }

    if (typeof saveToStorage === 'function') {
      saveToStorage()
    }
  }

  const handleClearCell = (index: number) => {
    console.log('[TeacherWindow] 清空格子:', index)
    const sourceId = canvasSourceMap.value[index]
    if (sourceId) {
      delete canvasSourceMap.value[index]
      console.log('[TeacherWindow] 已从 canvasSourceMap 移除:', index, '->', sourceId)
    }
  }

  // ============================================
  // 信号源分发 / VideoGrid 拖拽
  // ============================================
  const handleDistributeSource = (source: Source) => {
    distributeSource.value = source || null
    showDistributeDialog.value = true
  }

  const handleVideoGridDrop = (event: DragEvent, index: number) => {
    console.log('[TeacherWindow] 从VideoGrid接收HTML5拖拽放置事件:', { index })

    try {
      const sourceId = event.dataTransfer?.getData('sourceId')
      const sourceType = event.dataTransfer?.getData('sourceType')
      const sourceName = event.dataTransfer?.getData('sourceName')
      const jsonData = event.dataTransfer?.getData('application/json')

      console.log('[TeacherWindow] VideoGrid拖拽数据:', { sourceId, sourceType, sourceName })

      let source: Source | null = null

      if (jsonData) {
        try {
          source = JSON.parse(jsonData)
          console.log('[TeacherWindow] 从 JSON 解析信号源:', source.name)
        } catch (e) {
          console.error('[TeacherWindow] JSON 解析失败:', e)
        }
      }

      if (!source && sourceId) {
        source = {
          id: sourceId,
          type: sourceType,
          name: sourceName
        }
        console.log('[TeacherWindow] 构造基本信号源对象')
      }

      if (!source) {
        console.warn('[TeacherWindow] 未找到有效的信号源数据')
        return
      }

      const clonedSource = cloneSourceForCanvas(source, index, true)
      if (!clonedSource) {
        console.error('[TeacherWindow] 克隆源失败')
        ElMessage.error('添加信号源失败')
        return
      }

      canvasSourceMap.value[index] = clonedSource.id

      const layout = typeof currentLayout === 'object' && 'value' in currentLayout ? currentLayout.value : currentLayout
      if (typeof assignSource === 'function') {
        assignSource(index, clonedSource.id)
      }

      if (typeof saveToStorage === 'function') {
        saveToStorage()
      }

    } catch (error: any) {
      console.error('[TeacherWindow] 处理VideoGrid拖拽放置失败:', error)
      ElMessage.error('拖拽失败: ' + error.message)
    }
  }

  // ============================================
  // 摄像头刷新 / 标注控制
  // ============================================
  const refreshAllCameras = async () => {
    try {
      ElMessage.info('正在刷新所有摄像头...')
      if (videoSourceManager && videoSourceManager.refreshDevices) {
        await videoSourceManager.refreshDevices()
      }
      ElMessage.success('摄像头刷新成功')
    } catch (error) {
      console.error('刷新摄像头失败', error)
      ElMessage.error('刷新摄像头失败')
    }
  }

  const enableAnnotationForAll = () => {
    const newState = !annotationStore.enabled
    annotationStore.setEnabled(newState)
  }

  const disableAnnotation = () => {
    annotationStore.setEnabled(false)
  }

  // ============================================
  // 信号源列表计算属性
  // ============================================
  const localVideoSources = computed(() => {
    return allSources.value.filter(s => s.type === 'localVideo')
  })

  const paginatedSources = computed(() => {
    const start = (currentPage.value - 1) * pageSize.value
    const end = start + pageSize.value
    return allSources.value.slice(start, end)
  })

  const totalPages = computed(() => {
    return Math.ceil(allSources.value.length / pageSize.value)
  })

  // ============================================
  // 预览区移除 / 重命名对话框
  // ============================================
  const removeFromPreview = (sourceId: string) => {
    try {
      const index = allSources.value.findIndex(s => s.id === sourceId)
      if (index !== -1) {
        allSources.value[index].addedToPreview = false
        ElMessage.success(`已移除: ${allSources.value[index].name}`)
      }
    } catch (error) {
      console.error('[TeacherWindow] 移除信号源失败:', error)
      ElMessage.error('移除失败')
    }
  }

  const openRenameDialog = (source: Source) => {
    renameSourceTarget.value = source
    showRenameSourceDialog.value = true
  }

  // ============================================
  // 画布源同步
  // ============================================
  const syncCanvasSourceToAllSources = (canvasIndex: number) => {
    const sourceId = canvasSourceMap.value[canvasIndex]
    if (!sourceId) { return }

    const sourceIndex = allSources.value.findIndex(s => s.id === sourceId)
    if (sourceIndex !== -1) {
      const canvasSource = allSources.value[sourceIndex]
      // 新架构：无需同步 videoSyncGroupKey，SyncStateReplicator 自动处理
    }
  }

  // ============================================
  // 添加信号源对话框 / 设备加载
  // ============================================
  const handleShowAddSourceDialog = async () => {
    console.log('[TeacherWindow] 接收到打开添加信号源对话框事件')
    console.log('[TeacherWindow] showAddSourceDialog 当前值:', showAddSourceDialog.value)

    showAddSourceDialog.value = true
    console.log('[TeacherWindow] showAddSourceDialog 设置后值:', showAddSourceDialog.value)

    loadCaptureDevices().catch(err => {
      console.error('[TeacherWindow] 加载采集设备失败:', err)
    })
  }

  const loadCaptureDevices = async () => {
    try {
      console.log('[采集设备] 开始加载设备列表...')
      const devices = await listCaptureDevices()

      captureDevicesList.value = filterCaptureCards(devices)
      scannerDevicesList.value = filterDocumentScanners(devices)

      console.log('[采集设备] 加载完成:', {
        total: devices.length,
        captureCards: captureDevicesList.value.length,
        scanners: scannerDevicesList.value.length
      })
    } catch (error: any) {
      console.error('[采集设备] 加载失败:', error)
      ElMessage.warning('采集设备列表加载失败: ' + (error?.message || String(error)))
    }
  }

  const loadLocalCameraDevices = async () => {
    try {
      console.log('[本地摄像头] 开始加载设备列表...')

      try {
        console.log('[本地摄像头] 请求摄像头权限...')
        const stream = await navigator.mediaDevices.getUserMedia({ video: true })
        console.log('[本地摄像头] 摄像头权限已获取')

        stream.getTracks().forEach(track => track.stop())
        console.log('[本地摄像头] 测试流已停止')
      } catch (permError) {
        console.error('[本地摄像头] 权限请求失败:', permError)
        ElMessage.error('无法获取摄像头权限，请检查：\n1. 浏览器是否允许摄像头访问\n2. 系统设置中是否授予摄像头权限\n3. 是否有其他程序占用摄像头')
        localDevices.value = []
        return
      }

      const devices = await navigator.mediaDevices.enumerateDevices()
      console.log('[本地摄像头] 设备列表获取成功')

      const videoDevices = devices.filter(device => device.kind === 'videoinput')

      localDevices.value = videoDevices

      console.log('[本地摄像头] 加载完成:', videoDevices.length, '个设备')
      console.log('[本地摄像头] 设备列表:', videoDevices.map(d => ({ label: d.label, deviceId: d.deviceId })))

      if (videoDevices.length === 0) {
        console.warn('[本地摄像头] 未检测到摄像头设备')
        ElMessage.warning('未检测到USB摄像头设备，请检查：\n1. 摄像头是否正确连接\n2. 摄像头驱动是否已安装\n3. 是否有其他程序正在使用摄像头')
      } else {
        ElMessage.success(`成功加载 ${videoDevices.length} 个摄像头设备`)
      }
    } catch (error: any) {
      console.error('[本地摄像头] 加载失败:', error)
      ElMessage.error('本地摄像头设备列表加载失败: ' + error.message)
    }
  }

  // ============================================
  // 视频格子拖拽 / 预览栏拖拽
  // ============================================
  const handleVideoDrop = (event: DragEvent, index: number) => {
    console.log('[TeacherWindow] 视频格子拖拽放置，索引:', index)

    try {
      const jsonData = event.dataTransfer?.getData('application/json')

      if (jsonData) {
        const parsed = JSON.parse(jsonData)
        if (parsed.type === 'canvas') {
          console.log(`[TeacherWindow] 从格子 ${parsed.index} 拖拽到格子 ${index}`)

          const sourceId = parsed.sourceId
          const targetSourceId = canvasSourceMap.value[index]

          const newMap = { ...canvasSourceMap.value }

          newMap[parsed.index] = targetSourceId || null
          newMap[index] = sourceId

          canvasSourceMap.value = newMap

          const sourceInfo = allSources.value.find(s => s.id === sourceId)
          const targetInfo = allSources.value.find(s => s.id === targetSourceId)

          ElMessage.success(`已互换 ${sourceInfo?.name || '视频'} 和 ${targetInfo?.name || '空位'}`)
          return
        }
      }

      const sourceId = event.dataTransfer?.getData('sourceId')
      const sourceType = event.dataTransfer?.getData('sourceType')
      const sourceName = event.dataTransfer?.getData('sourceName')

      console.log('[TeacherWindow] 拖拽数据:', { sourceId, sourceType, sourceName })

      if (!sourceId) {
        console.warn('[TeacherWindow] 没有找到信号源ID')
        return
      }

      const source = allSources.value.find(s => s.id === sourceId)

      if (!source) {
        console.error('[TeacherWindow] 未找到信号源:', sourceId)
        ElMessage.error('未找到信号源')
        return
      }

      if (typeof handleDrop === 'function') {
        const mockEvent = {
          preventDefault: () => {},
          dataTransfer: {
            getData: (key: string) => {
              if (key === 'sourceId') { return sourceId }
              if (key === 'sourceType') { return sourceType }
              if (key === 'sourceName') { return sourceName }
              if (key === 'application/json') { return JSON.stringify(source) }
              return ''
            }
          }
        }
        handleDrop(mockEvent, index)
      } else {
        console.error('[TeacherWindow] handleDrop 方法不存在')
        ElMessage.error('拖拽功能不可用')
      }
    } catch (error: any) {
      console.error('[TeacherWindow] 处理视频拖拽失败:', error)
      ElMessage.error('拖拽失败: ' + error.message)
    }
  }

  const handleDragStart = (source: Source) => {
    console.log('[TeacherWindow] 预览栏拖拽开始:', source.name)
  }

  const handleDragEnd = () => {
    console.log('[TeacherWindow] 预览栏拖拽结束')
  }

  const processMouseDown = (event: MouseEvent, source: Source, isFromPreview = true) => {
    console.log('[TeacherWindow] 鼠标按下预览源:', source.name, 'fromPreview:', isFromPreview)

    if (typeof handleMouseDown === 'function') {
      handleMouseDown(source, event, isFromPreview)
    } else {
      console.error('[TeacherWindow] handleMouseDown 方法不存在')
    }
  }

  const processTouchStart = (event: TouchEvent, source: Source) => {
    console.log('[TeacherWindow] 触摸开始预览源:', source.name)

    if (typeof onTouchStart === 'function') {
      onTouchStart(event, source)
    } else {
      console.error('[TeacherWindow] onTouchStart 方法不存在')
    }
  }

  // ============================================
  // 重命名对话框打开
  // ============================================
  const handleOpenRenameSource = (source: Source) => {
    renameSourceTarget.value = source
    showRenameSourceDialog.value = true
  }

  // ============================================
  // 添加到预览 / 从预览移除 / 删除信号源
  // ============================================
  const handleAddToPreview = (source: Source) => {
    console.log('[TeacherWindow] 添加到预览区域:', source.name, source.id)
    try {
      const existsInPreviews = videoPreviews.value.find(s => s.id === source.id)
      if (existsInPreviews) {
        ElMessage.warning(`${source.name} 已在预览区域中`)
        return
      }

      console.log('[TeacherWindow] 步骤1: 更新 sourceStore 中的信号源状态')
      const updateResult = sourceStore.updateSource(source.id, { addedToPreview: true })
      console.log('[TeacherWindow] updateSource 结果:', updateResult)
      console.log('[TeacherWindow] sourcePreviewStatus 当前值:', sourceStore.sourcePreviewStatus[source.id])
      console.log('[TeacherWindow] previewSources 数量:', sourceStore.previewSources.length)

      console.log('[TeacherWindow] 步骤2: 将信号源添加到 videoPreviews 预览条')
      addVideoSource(source)
      console.log('[TeacherWindow] videoPreviews 数量:', videoPreviews.value.length)

    } catch (error) {
      console.error('[TeacherWindow] 添加到预览失败:', error)
      ElMessage.error('添加到预览区域失败')
    }
  }

  const handleRemoveFromPreview = (sourceId: string) => {
    console.log('[TeacherWindow] 从预览区域移除:', sourceId)
    try {
      const source = allSources.value.find(s => s.id === sourceId)
      if (!source) {
        ElMessage.error('未找到信号源')
        return
      }

      const canvasIndex = Object.keys(canvasSourceMap.value).find(index =>
        canvasSourceMap.value[index] === sourceId
      )

      if (canvasIndex !== undefined) {
        if (typeof unregisterSlaveVideo === 'function') {
          unregisterSlaveVideo(parseInt(canvasIndex), sourceId)
        }
        delete canvasSourceMap.value[canvasIndex]
        console.log(`[TeacherWindow] 已从画布 ${canvasIndex} 移除: ${source.name}`)
      }

      if (typeof clearMasterVideo === 'function') {
        clearMasterVideo(sourceId)
      }

      removeVideoSource(sourceId)

      sourceStore.updateSource(sourceId, { addedToPreview: false })
      console.log(`[TeacherWindow] 已设置 addedToPreview = false: ${source.name}`)

    } catch (error) {
      console.error('[TeacherWindow] 从预览移除失败:', error)
      ElMessage.error('移除失败')
    }
  }

  const handleDeleteSource = (sourceId: string) => {
    console.log('[TeacherWindow] 删除信号源:', sourceId)
    try {
      const source = allSources.value.find(s => s.id === sourceId)
      if (!source) {
        ElMessage.error('未找到信号源')
        return
      }

      if (source.addedToPreview) {
        const canvasIndex = Object.keys(canvasSourceMap.value).find(index =>
          canvasSourceMap.value[index] === sourceId
        )

        if (canvasIndex !== undefined) {
          if (typeof unregisterSlaveVideo === 'function') {
            unregisterSlaveVideo(parseInt(canvasIndex), sourceId)
          }
          delete canvasSourceMap.value[canvasIndex]
          console.log(`[TeacherWindow] 已从画布 ${canvasIndex} 移除: ${source.name}`)
        }

        if (typeof clearMasterVideo === 'function') {
          clearMasterVideo(sourceId)
        }

        removeVideoSource(sourceId)
      }

      sourceStore.removeSource(sourceId)

    } catch (error) {
      console.error('[TeacherWindow] 删除信号源失败:', error)
      ElMessage.error('删除信号源失败')
    }
  }

  // ============================================
  // 提交新信号源表单
  // ============================================
  const handleSubmitNewSource = async (formData: FormData) => {
    console.log('[TeacherWindow] 提交新信号源表单:', formData)

    try {
      const sourceId = 'source_' + Date.now() + '_' + Math.random().toString(36).substr(2, 9)

      const hasName = !!(formData.name && formData.name.trim())
      let sourceName = hasName ? formData.name.trim() : buildDefaultSourceName(formData)
      sourceName = buildUniqueSourceName(sourceName, formData.type)

      const newSource: Source = {
        id: sourceId,
        name: sourceName,
        type: formData.type,
        status: formData.type === 'networkCamera' ? 'offline' : 'online',
        addedToPreview: true,
        createdAt: new Date().toISOString()
      }

      if (formData.type === 'localCamera') {
        newSource.deviceId = formData.deviceId
        newSource.resolution = ''
        newSource.fps = 30

        try {
          console.log('[TeacherWindow] 正在获取摄像头流:', formData.deviceId)
          const videoConstraints = buildLocalCameraVideoConstraints(
            formData.deviceId ? { deviceId: formData.deviceId } : {}
          )
          const stream = await navigator.mediaDevices.getUserMedia({ video: videoConstraints, audio: true })
          newSource.stream = stream
          const actualSize = getActualVideoSize(stream)
          if (actualSize.width && actualSize.height) {
            newSource.resolution = `${actualSize.width}x${actualSize.height}`
          }
          console.log('[TeacherWindow] 摄像头流获取成功:', stream.id, `size: ${actualSize.width}x${actualSize.height}`)
        } catch (error: any) {
          console.error('[TeacherWindow] 获取摄像头流失败:', error)
          ElMessage.error('无法访问摄像头: ' + error.message)
          return
        }
      } else if (formData.type === 'captureCard') {
        newSource.deviceId = formData.deviceId
        newSource.resolution = formData.resolution
        newSource.interfaceType = formData.inputInterface
        newSource.fps = 30
      } else if (formData.type === 'documentScanner') {
        newSource.deviceId = formData.deviceId
        newSource.scanMode = formData.scanMode
        newSource.autoEnhance = formData.autoEnhance
        newSource.autoCrop = formData.autoCrop
        newSource.resolution = '1920x1080'
      } else if (formData.type === 'networkCamera') {
        newSource.protocol = formData.protocol
        newSource.streamUrl = cleanUrl(formData.onvifUrl || formData.streamUrl || '')
        newSource.onvifUrl = cleanUrl(formData.onvifUrl || '')
        newSource.needAuth = formData.needAuth
        newSource.username = formData.username
        newSource.password = formData.password
        newSource.resolution = '1920x1080'

        newSource.connectionStatus = 'connecting'
        newSource.loading = true
        newSource.retryCount = 0

        const urlToParse = newSource.onvifUrl || newSource.streamUrl || ''
        const ipMatch = urlToParse.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/)
        if (ipMatch) {
          newSource.address = ipMatch[1]
          console.log('[TeacherWindow] 从 URL 提取IP地址:', newSource.address)
        }

        sourceStore.addSource(newSource)

        console.log('[TeacherWindow] 🚀 启动后台ONVIF/RTSP连接流程...')
        startBackgroundNetworkCameraConnection(newSource.id, formData)

        return
      }

      console.log('[TeacherWindow] 创建新信号源:', newSource)

      sourceStore.addSource(newSource)

      console.log('[TeacherWindow] 信号源已添加到预览区域，等待用户手动拖拽到画布')

      showAddSourceDialog.value = false

    } catch (error: any) {
      console.error('[TeacherWindow] 添加信号源失败:', error)
      ElMessage.error('添加信号源失败: ' + error.message)
    }
  }

  // ============================================
  // URL 清理 / 默认名称生成 / 唯一名称保证
  // ============================================
  function cleanUrl(url: string): string {
    if (!url) { return url }
    return url.trim().replace(/^`\s*/, '').replace(/\s*`$/, '')
  }

  function buildDefaultSourceName(formData: FormData): string {
    if (formData.type === 'networkCamera') {
      const url = formData.onvifUrl || formData.streamUrl || ''
      const ipMatch = url.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/)
      const ipTail = ipMatch ? ipMatch[1].split('.').pop() : ''
      return ipTail ? `网络摄像机_${ipTail}` : '网络摄像机'
    }
    if (formData.type === 'localDevice') {
      const labels: Record<string, string> = { camera: 'USB摄像头', captureCard: '采集卡', scanner: '高拍仪' }
      const label = labels[formData.deviceCategory] || '本地设备'
      const device = formData.deviceCategory === 'camera'
        ? localDevices.value.find(d => d.deviceId === formData.deviceId)
        : (formData.deviceCategory === 'captureCard'
          ? captureDevicesList.value.find(d => d.id === formData.deviceId)
          : scannerDevicesList.value.find(d => d.id === formData.deviceId))
      const deviceName = (device as any)?.label || (device as any)?.name
      return deviceName ? `${label}_${deviceName}` : label
    }
    return '新信号源'
  }

  function buildUniqueSourceName(baseName: string, type: string): string {
    const base = (baseName || '').trim() || '新信号源'
    const taken = (name: string) => sourceStore.sources.some((s: Source) => s.type === type && (s.name || '').trim() === name)
    if (!taken(base)) { return base }
    for (let i = 2; i < 1000; i++) {
      const candidate = `${base} (${i})`
      if (!taken(candidate)) { return candidate }
    }
    return `${base} (${Date.now() % 10000})`
  }

  // ============================================
  // 加载持久化的网络摄像机
  // ============================================
  async function loadPersistedCameras() {
    try {
      const { getAllCameras } = await import('@/services/cameraDatabaseApi.js')
      const cameras = await getAllCameras()
      if (!cameras || cameras.length === 0) {
        console.log('[TeacherWindow] 无持久化网络摄像机')
        return
      }
      for (const camera of cameras) {
        const source: Source = {
          id: camera.id,
          name: camera.name,
          type: 'networkCamera',
          protocol: camera.protocol || 'rtsp',
          streamUrl: camera.stream_url || '',
          onvifUrl: camera.onvif_url || '',
          needAuth: !!camera.need_auth,
          username: camera.username || '',
          password: camera.password || '',
          resolution: camera.resolution || '1920x1080',
          status: camera.status || 'offline',
          connectionStatus: 'disconnected',
          loading: false,
          addedToPreview: false,
          createdAt: camera.created_at || new Date().toISOString()
        }
        const urlToParse = source.onvifUrl || source.streamUrl || ''
        const ipMatch = urlToParse.match(/(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})/)
        if (ipMatch) { source.address = ipMatch[1] }
        sourceStore.addSource(source, { forceAdd: true })
      }
      console.log(`[TeacherWindow] ✅ 已加载 ${cameras.length} 个持久化网络摄像机`)
    } catch (e) {
      console.warn('[TeacherWindow] 加载持久化摄像机失败:', e)
    }
  }

  // ============================================
  // 更新网络摄像机 / 后台连接
  // ============================================
  const handleUpdateNetworkCamera = (updatedSource: Source) => {
    console.log('[TeacherWindow] 收到更新网络摄像机请求:', updatedSource)

    try {
      const sourceIndex = sourceStore.sources.findIndex((s: Source) => s.id === updatedSource.id)

      if (sourceIndex === -1) {
        console.error('[TeacherWindow] ❌ 未找到要更新的信号源:', updatedSource.id)
        ElMessage.error('未找到要更新的信号源')
        return
      }

      if (updatedSource.streamUrl) {
        updatedSource.streamUrl = cleanUrl(updatedSource.streamUrl)
      }
      if (updatedSource.onvifUrl) {
        updatedSource.onvifUrl = cleanUrl(updatedSource.onvifUrl)
      }

      sourceStore.sources[sourceIndex] = {
        ...sourceStore.sources[sourceIndex],
        ...updatedSource,
        connectionStatus: 'connecting',
        loading: true,
        retryCount: 0
      }

      console.log('[TeacherWindow] ✅ 信号源已更新，开始后台连接...')

      startBackgroundNetworkCameraConnection(updatedSource.id, updatedSource)

      ElMessage.success('网络摄像机配置已更新')
    } catch (error: any) {
      console.error('[TeacherWindow] 更新网络摄像机失败:', error)
      ElMessage.error('更新网络摄像机失败: ' + error.message)
    }
  }

  async function startBackgroundNetworkCameraConnection(sourceId: string, formData: FormData) {
    console.log('[TeacherWindow] 🚀 启动后台ONVIF/RTSP连接流程...')

    const source = sourceStore.sources.find((s: Source) => s.id === sourceId)
    if (!source) {
      console.error('[TeacherWindow] ❌ 未找到信号源:', sourceId)
      console.error('[TeacherWindow] 当前所有信号源:', sourceStore.sources.map((s: Source) => ({ id: s.id, name: s.name })))
      return
    }

    try {
      if (formData.protocol === 'rtsp' && formData.streamUrl) {
        console.log('[TeacherWindow] 使用RTSP协议，直接应用地址:', formData.streamUrl)

        source.streamUrl = formData.streamUrl
        source.protocol = 'rtsp'
        source.connectionStatus = 'connected'
        source.loading = false
        source.username = formData.username || ''
        source.password = formData.password || ''
        source.needAuth = formData.needAuth || false

        ElMessage.success('RTSP地址已配置')

        triggerPreviewReload(sourceId)
        return
      }

      const onvifUrl = cleanUrl(formData.onvifUrl || formData.streamUrl || '')

      let ip = ''
      let onvifPort = 2000

      const httpMatch = onvifUrl.match(/^https?:\/\/([^:/]+)(?::(\d+))?/)
      if (httpMatch) {
        ip = httpMatch[1]
        onvifPort = parseInt(httpMatch[2] || '2000', 10)
      }
      const rtspMatch = onvifUrl.match(/^rtsp:\/\/([^:/]+)(?::(\d+))?/)
      if (!ip && rtspMatch) {
        ip = rtspMatch[1]
        onvifPort = parseInt(rtspMatch[2] || '2000', 10)
      }
      const ipMatch = onvifUrl.match(/^(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3})$/)
      if (!ip && ipMatch) {
        ip = ipMatch[1]
        onvifPort = 2000
      }
      const ipPortMatch = onvifUrl.match(/^(\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}):(\d+)$/)
      if (!ip && ipPortMatch) {
        ip = ipPortMatch[1]
        onvifPort = parseInt(ipPortMatch[2], 10)
      }
      if (!ip && formData.ip) {
        ip = formData.ip
        onvifPort = formData.onvifPort || 2000
      }

      if (!ip) {
        console.error('[TeacherWindow] ❌ 无法从地址中提取IP:', onvifUrl)
        source.connectionStatus = 'failed'
        source.loading = false

        ElMessage.warning({
          message: '无法识别的地址格式，请输入IP地址或ONVIF地址',
          duration: 8000
        })
        return
      }

      const username = formData.username || 'admin'
      const password = formData.password || 'admin'

      const isManualInput = !!(formData.cameraIp && formData.cameraIp.trim() !== '')
      const isScanMode = !isManualInput

      console.log(`[TeacherWindow] ONVIF地址: ${onvifUrl}, IP: ${ip}, 端口模式: ${isScanMode ? '搜索' : '手动'}`)

      let rtspUrl: string | null = null
      let mediaUrlsStr: string | null = null
      let ptzRegistered = false

      if (formData.protocol === 'onvif' && ip) {
        try {
          console.log(`[TeacherWindow] ⚡ 开始快速注册（含RTSP获取）: ${ip}`)
          const ptzResult = await invoke('ptz_quick_register', {
            ip: ip,
            username: username,
            password: password,
            name: source.name || `Camera_${ip}`
          })

          if (ptzResult.registered) {
            console.log(`[TeacherWindow] ✅ 快速注册成功: ${ptzResult.device_id} (端口 ${ptzResult.onvif_port})`)
            source.ptzDeviceId = ptzResult.device_id
            source.capabilities = { ...source.capabilities, supportsPtz: true }
            if (ptzStore) {
              ptzStore.registerPtzDevice(sourceId, ptzResult.device_id)
              ptzStore.notifyDeviceListUpdated()
            }
            ptzRegistered = true

            if (ptzResult.rtsp_url) {
              rtspUrl = ptzResult.rtsp_url
              mediaUrlsStr = ptzResult.rtsp_url
              console.log(`[TeacherWindow] 📹 快速注册获取到RTSP: ${rtspUrl}`)
            }
          } else {
            console.log('[TeacherWindow] ⚠️ 快速注册未成功，将降级走 resolveRtsp')
          }
        } catch (e: any) {
          console.log(`[TeacherWindow] ⚠️ 快速注册异常: ${e.message}，将降级走 resolveRtsp`)
        }
      }

      if (!rtspUrl) {
        console.log('[TeacherWindow] 🔍 降级使用 resolveRtsp 解析RTSP...')
        const result = await resolveRtsp({
          manufacturer: detectCameraBrand(formData, source),
          host: ip,
          port: 554,
          username: username,
          password: password,
          onvifUri: formData.protocol === 'onvif' ? onvifUrl : undefined,
          onvifPort: onvifPort,
          scanMode: isScanMode
        })

        rtspUrl = result.uri
        mediaUrlsStr = result.media_urls || result.uri
        console.log('[TeacherWindow] RTSP解析成功:', { uri: result.uri, source: result.source })

        if (formData.protocol === 'onvif' && ip && !ptzRegistered) {
          try {
            console.log(`[TeacherWindow] ⚡ 降级后补注册PTZ: ${ip}`)
            const ptzResult = await invoke('ptz_quick_register', {
              ip: ip, username: username, password: password,
              name: source.name || `Camera_${ip}`
            })
            if (ptzResult.registered) {
              console.log(`[TeacherWindow] ✅ 补注册成功: ${ptzResult.device_id}`)
              source.ptzDeviceId = ptzResult.device_id
              source.capabilities = { ...source.capabilities, supportsPtz: true }
              if (ptzStore) {
                ptzStore.registerPtzDevice(sourceId, ptzResult.device_id)
                ptzStore.notifyDeviceListUpdated()
              }
            }
          } catch (e: any) {
            console.log(`[TeacherWindow] ⚠️ 补注册PTZ异常: ${e.message}`)
          }
        }
      }

      const mediaUrls = mediaUrlsStr ? mediaUrlsStr.split(',') : [rtspUrl]
      const autoToggle = true
      const selectedUrl = autoToggle && mediaUrls.length > 1 ? mediaUrls[mediaUrls.length - 1] : mediaUrls[0]

      source.streamUrl = selectedUrl
      source.protocol = 'rtsp'
      source.connectionStatus = 'connected'
      source.loading = false
      source.mediaUrls = mediaUrlsStr || rtspUrl

      sourceStore.persistCamera(sourceId)

      const streamInfo = mediaUrls.length > 1 ? `${mediaUrls.length}个码流` : 'ONVIF协议'
      ElMessage.success(`网络摄像机连接成功 (${streamInfo})`)

      triggerPreviewReload(sourceId)

    } catch (error: any) {
      console.error('[TeacherWindow] ❌ RTSP解析失败:', error)

      source.connectionStatus = 'failed'
      source.loading = false

      ElMessage.warning({
        message: `ONVIF自动解析失败，请参考以下故障排除指南后重试或手动输入RTSP地址（格式：rtsp://IP:554/路径）：\n1. 确认摄像头ONVIF功能已启用\n2. 检查用户名和密码是否正确\n3. 确认网络连接正常\n4. 验证ONVIF端口设置是否正确\n5. 确认摄像头型号支持ONVIF协议\n6. 确认摄像头在线且运行正常`,
        duration: 10000,
        showClose: true
      })

      setTimeout(() => {
        showAddSourceDialog.value = true
        setTimeout(() => {
          window.dispatchEvent(new CustomEvent('edit-network-camera', { detail: source }))
        }, 300)
      }, 500)
    }
  }

  function detectCameraBrand(formData: FormData, source: Source): string {
    if (formData.brand && formData.brand !== 'generic' && formData.brand !== '') {
      return formData.brand
    }

    if (source.brand && source.brand !== 'generic' && source.brand !== '') {
      return source.brand
    }

    const url = (formData.onvifUrl || formData.streamUrl || '').toLowerCase()
    if (url.includes('hikvision') || url.includes('ds-')) { return 'Hikvision' }
    if (url.includes('dahua') || url.includes('ipc-')) { return 'Dahua' }
    if (url.includes('tiandy') || url.includes('tc-')) { return 'Tiandy' }
    if (url.includes('uniview') || url.includes('unv')) { return 'Uniview' }
    if (url.includes('axis')) { return 'Axis' }
    if (url.includes('tplink') || url.includes('tp-link')) { return 'TP-Link' }
    if (url.includes('xiongmai') || url.includes('xm')) { return 'Xiongmai' }

    return 'generic'
  }

  function triggerPreviewReload(sourceId: string) {
    console.log('[TeacherWindow] 🔄 触发预览组件重载:', sourceId)

    window.dispatchEvent(new CustomEvent('reload-preview', {
      detail: { sourceId }
    }))
  }

  // ============================================
  // 重命名信号源
  // ============================================
  const handleRenameSource = (sourceId: string, newName: string) => {
    console.log('[TeacherWindow] 重命名信号源:', { sourceId, newName })

    try {
      if (!newName || newName.trim() === '') {
        ElMessage.warning('信号源名称不能为空')
        return
      }

      const sourceIndex = videoPreviews.value.findIndex(s => s.id === sourceId)
      if (sourceIndex !== -1) {
        const oldName = videoPreviews.value[sourceIndex].name
        videoPreviews.value[sourceIndex].name = newName.trim()
        console.log(`[TeacherWindow] 信号源已重命名: "${oldName}" -> "${newName}"`)

        ElMessage.success(`信号源 "${newName}" 重命名成功`)

        showRenameSourceDialog.value = false
        renameSourceTarget.value = null
      } else {
        ElMessage.error('未找到要重命名的信号源')
      }
    } catch (error) {
      console.error('[TeacherWindow] 重命名信号源失败:', error)
      ElMessage.error('重命名信号源失败')
    }
  }

  // ============================================
  // 预览区 seeked 同步
  // ============================================
  const handlePreviewSeeked = (payload: { event: any; source: Source }) => {
    const { event, source } = payload || {}
    const video = event?.target
    if (!video || !source) { return }

    if (source.type === 'localVideo' && video.currentTime !== undefined) {
      console.log(`[TeacherWindow] 预览区 seeked 同步: sourceId=${source.id}, time=${video.currentTime.toFixed(2)}s`)
      try {
        if (typeof seekAll === 'function') {
          seekAll(video.currentTime, source.id)
        }
      } catch (e) {
        console.warn('[TeacherWindow] seekAll 调用失败:', e)
      }
    }
  }

  // ============================================
  // 删除信号源（含克隆源清理）
  // ============================================
  const handleRemoveSource = (source: Source) => {
    console.log('[TeacherWindow] 删除信号源:', source.name, source.id)
    try {
      const clonedSources = sourceStore.sources.filter(
        (s: Source) => s.isClone && (s.originalStreamId === source.id || s.originalStreamId === source.streamId)
      )
      if (clonedSources.length > 0) {
        console.log('[TeacherWindow] 发现克隆源，需要同步删除:', clonedSources.map((s: Source) => s.id))

        clonedSources.forEach((clone: Source) => {
          Object.keys(canvasSourceMap.value).forEach(key => {
            if (canvasSourceMap.value[key] === clone.id) {
              delete canvasSourceMap.value[key]
              console.log('[TeacherWindow] 已从 canvasSourceMap 移除克隆源映射:', key, '->', clone.id)
            }
          })
        })

        clonedSources.forEach((clone: Source) => {
          sourceStore.removeSource(clone.id)
          console.log('[TeacherWindow] 已从 store 移除克隆源:', clone.id)
        })

        clonedSources.forEach((clone: Source) => {
          const cloneIndex = videoPreviews.value.findIndex(s => s.id === clone.id)
          if (cloneIndex !== -1) {
            if (typeof removeVideoSource === 'function') {
              removeVideoSource(clone.id)
            } else {
              videoPreviews.value.splice(cloneIndex, 1)
            }
            console.log('[TeacherWindow] 已从 videoPreviews 移除克隆源:', clone.id)
          }
        })
      }

      Object.keys(canvasSourceMap.value).forEach(key => {
        if (canvasSourceMap.value[key] === source.id) {
          delete canvasSourceMap.value[key]
          console.log('[TeacherWindow] 已从 canvasSourceMap 移除映射:', key, '->', source.id)
        }
      })

      const sourceIndex = videoPreviews.value.findIndex(s => s.id === source.id)
      if (sourceIndex !== -1) {
        if (typeof removeVideoSource === 'function') {
          removeVideoSource(source.id)
          console.log('[TeacherWindow] 已通过 removeVideoSource 清理源:', source.id)
        } else {
          videoPreviews.value.splice(sourceIndex, 1)
        }
      }

      sourceStore.removeSourceFromPreview(source.id)
      console.log('[TeacherWindow] 已从 store 移除预览信号源:', source.id)

    } catch (error) {
      console.error('[TeacherWindow] 删除信号源失败:', error)
      ElMessage.error('删除信号源失败')
    }
  }

  // ============================================
  // 预览视频事件处理
  // ============================================
  const handlePreviewTimeUpdate = ({ event, source }: { event: any; source: Source }) => {
    console.log(`[TeacherWindow] 预览视频时间更新: ${source.name}`, event.target.currentTime)
  }

  const handlePreviewLoadedMetadata = ({ event, source }: { event: any; source: Source }) => {
    console.log(`[TeacherWindow] 预览视频元数据加载完成: ${source.name}`, event.target.duration)
  }

  const handlePreviewPlay = ({ event, source }: { event: any; source: Source }) => {
    console.log(`[TeacherWindow] 预览视频播放: ${source.name}`)
  }

  const handlePreviewPause = ({ event, source }: { event: any; source: Source }) => {
    console.log(`[TeacherWindow] 预览视频暂停: ${source.name}`)
  }

  return {
    // 内部状态
    currentPage,
    pageSize,
    previewVideoRefs,
    scannerDevicesList,
    captureDevicesList,
    localDevices,
    playbackVideoUrl,
    playbackVideoPath,
    showNetworkDetailDialog,
    renameSourceTarget,
    sourceTypeOptions,
    sidePanelRef,
    showAddSourceDialog,
    showRenameSourceDialog,
    showDistributeDialog,
    distributeSource,

    // 计算属性
    localVideoSources,
    paginatedSources,
    totalPages,

    // 拖拽事件处理
    onDragOver,
    onDragLeave,
    onDrop,

    // 画中画/预览ref 事件处理
    handlePipDrop,
    handlePipDragOver,
    handlePipDragLeave,
    handleSetVideoPreviewRef,
    handleSetPipRef,

    // 信号源放置/清空
    handleDropSource,
    handleClearCell,

    // 信号源分发 / VideoGrid 拖拽
    handleDistributeSource,
    handleVideoGridDrop,

    // 摄像头刷新 / 标注控制
    refreshAllCameras,
    enableAnnotationForAll,
    disableAnnotation,

    // 预览区移除 / 重命名对话框
    removeFromPreview,
    openRenameDialog,

    // 画布源同步
    syncCanvasSourceToAllSources,

    // 添加信号源对话框 / 设备加载
    handleShowAddSourceDialog,
    loadCaptureDevices,
    loadLocalCameraDevices,

    // 视频格子拖拽 / 预览栏拖拽
    handleVideoDrop,
    handleDragStart,
    handleDragEnd,
    processMouseDown,
    processTouchStart,

    // 重命名对话框打开
    handleOpenRenameSource,

    // 添加到预览 / 从预览移除 / 删除信号源
    handleAddToPreview,
    handleRemoveFromPreview,
    handleDeleteSource,

    // 提交新信号源
    handleSubmitNewSource,

    // URL 清理 / 名称生成
    cleanUrl,
    buildDefaultSourceName,
    buildUniqueSourceName,

    // 加载持久化摄像机
    loadPersistedCameras,

    // 更新网络摄像机 / 后台连接
    handleUpdateNetworkCamera,
    startBackgroundNetworkCameraConnection,
    detectCameraBrand,
    triggerPreviewReload,

    // 重命名
    handleRenameSource,

    // 预览区 seeked 同步
    handlePreviewSeeked,

    // 删除信号源（含克隆源清理）
    handleRemoveSource,

    // 预览视频事件处理
    handlePreviewTimeUpdate,
    handlePreviewLoadedMetadata,
    handlePreviewPlay,
    handlePreviewPause
  }
}
