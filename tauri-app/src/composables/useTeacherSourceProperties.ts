import { ref, computed, type Ref } from 'vue'
import { ElMessage } from 'element-plus'

export const SOURCE_TYPE_DISPLAY: Record<string, string> = {
  localDevice: '本地设备',
  localCamera: '本地摄像头',
  camera: '本地摄像头',
  usb: 'USB 摄像头',
  networkCamera: '网络摄像机',
  networkStream: '网络串流',
  captureCard: '采集卡',
  documentScanner: '高拍仪',
  screen: '屏幕共享',
  remoteDesktop: '远程桌面',
  localVideo: '媒体文件',
  mobileScreen: '手机/平板桌面',
  mobileCast: '手机投屏',
  airplay: 'AirPlay 镜像'
}

export const NETWORK_SOURCE_TYPES: string[] = ['networkCamera', 'networkStream']

export const LOCAL_DEVICE_TYPES: string[] = ['localDevice', 'localCamera', 'camera', 'usb', 'captureCard', 'documentScanner']

interface SourceMediaInfo {
  width: number
  height: number
  frameRate: number
  label: string
}

interface EditingSourceForm {
  id: string
  name: string
  type: string
  streamUrl: string
  onvifUrl: string
  username: string
  password: string
  channel: number
  deviceId: string
  deviceCategory: string
  interfaceType: string
  resolution: string
  fps: number | null
  codec: string | string[]
  manufacturer: string
  model: string
}

interface UseTeacherSourcePropertiesOptions {
  sourceStore: any
  canvasStore: any
  editingSource: Ref<EditingSourceForm | null>
  showSourceProperties: Ref<boolean>
  peekSharedCameraStream: (deviceId: string) => MediaStream | null
  handleUpdateNetworkCamera: (params: any) => void
}

export function useTeacherSourceProperties(options: UseTeacherSourcePropertiesOptions) {
  const {
    sourceStore,
    canvasStore,
    editingSource,
    showSourceProperties,
    peekSharedCameraStream,
    handleUpdateNetworkCamera
  } = options

  const editingSourceMedia = ref<SourceMediaInfo>({ width: 0, height: 0, frameRate: 0, label: '' })

  function readSourceMediaInfo(source: any): SourceMediaInfo {
    const deviceId = source?.deviceId || source?.properties?.deviceId || ''
    const stream = source?.stream || peekSharedCameraStream(deviceId)
    const track = stream?.getVideoTracks?.()[0]
    const settings = track?.getSettings?.() || {}
    return {
      width: settings.width || 0,
      height: settings.height || 0,
      frameRate: settings.frameRate || 0,
      label: track?.label || ''
    }
  }

  function normalizeCodecName(codec: any): string {
    const text = String(codec).trim()
    const key = text.toLowerCase().replace(/[-.\s]/g, '')
    const map: Record<string, string> = {
      h264: 'H.264',
      avc: 'H.264',
      h265: 'H.265',
      hevc: 'H.265 / HEVC',
      mjpeg: 'MJPEG',
      jpeg: 'MJPEG',
      vp8: 'VP8',
      vp9: 'VP9'
    }
    return map[key] || text.toUpperCase()
  }

  function resolveCameraType(form: any, mediaInfo: SourceMediaInfo): string {
    const type = form.type || ''
    if (type === 'networkCamera') {
      const model = [form.manufacturer, form.model].filter(Boolean).join(' ')
      return model ? `网络摄像机（${model}）` : '网络摄像机（IP Camera）'
    }
    if (type === 'networkStream') { return '网络视频流' }
    if (type === 'captureCard' || form.deviceCategory === 'captureCard') {
      const iface = String(form.interfaceType || form.inputInterface || '').toUpperCase()
      return iface ? `采集卡（${iface} 采集）` : '采集卡（HDMI/SDI 采集）'
    }
    if (type === 'documentScanner' || form.deviceCategory === 'scanner') { return '高拍仪' }
    if (type === 'screen') { return '屏幕共享' }
    if (type === 'localVideo') { return '媒体文件' }
    if (type === 'mobileScreen') { return '手机/平板桌面' }
    if (type === 'mobileCast') { return '手机投屏' }
    if (type === 'airplay') { return 'AirPlay 镜像' }
    if (LOCAL_DEVICE_TYPES.includes(type)) {
      return /webcam|camera|摄像|相机/i.test(`${form.name || ''} ${mediaInfo.label || ''}`)
        ? 'USB 摄像头（UVC）'
        : '本地视频设备（UVC）'
    }
    return SOURCE_TYPE_DISPLAY[type] || type || '未知'
  }

  function resolveCodec(form: any, isNetwork: boolean): string {
    const declared = form.codec
    if (Array.isArray(declared) && declared.length) {
      return declared.map((item: any) => normalizeCodecName(item)).join(' / ')
    }
    if (typeof declared === 'string' && declared.trim()) {
      return normalizeCodecName(declared)
    }
    if (isNetwork) { return 'H.264 / H.265（RTSP 实时流，浏览器解码）' }
    if (form.type === 'localVideo') { return '按文件自身编码（浏览器解码）' }
    if (form.type === 'screen') { return '浏览器屏幕捕获流' }
    if (LOCAL_DEVICE_TYPES.includes(form.type)) { return 'UVC 原始流（MJPEG / YUY2，浏览器解码）' }
    return '未上报'
  }

  const sourceInfo = computed(() => {
    const form = editingSource.value
    const media = editingSourceMedia.value
    if (!form) {
      return { typeLabel: '', isNetwork: false, rows: [] }
    }
    const isNetwork = NETWORK_SOURCE_TYPES.includes(form.type)
    const isLocalDevice = LOCAL_DEVICE_TYPES.includes(form.type)

    let resolution = isNetwork ? '未获取到（连接后可从 ONVIF 读取）' : '未获取到'
    if (media.width && media.height) {
      resolution = `${media.width}x${media.height}`
    } else if (form.resolution && /\d/.test(form.resolution)) {
      const value = String(form.resolution).replace(/\s*[×*]\s*/i, 'x')
      resolution = isNetwork ? `${value}（配置值）` : value
    }

    let frameRate = '未获取到'
    if (media.frameRate) {
      frameRate = `${Math.round(media.frameRate)} fps`
    } else if (form.fps) {
      frameRate = `${form.fps} fps（默认配置）`
    }

    let streamUrl = '—'
    if (isNetwork) {
      streamUrl = form.streamUrl || form.onvifUrl || '未配置'
    } else if (isLocalDevice) {
      streamUrl = '本地设备直连（无网络流地址）'
    } else if (form.streamUrl) {
      streamUrl = form.streamUrl
    }

    const rows = [
      { label: '分辨率', value: resolution },
      { label: '帧率', value: frameRate },
      { label: '摄像头类型', value: resolveCameraType(form, media) },
      { label: '编码', value: resolveCodec(form, isNetwork) },
      { label: '视频流地址', value: streamUrl, span: 2 }
    ]
    if (isLocalDevice && form.deviceId) {
      rows.push({ label: '设备 ID', value: form.deviceId, span: 2 })
    }
    if (isNetwork && (form.manufacturer || form.model)) {
      rows.push({
        label: '设备型号',
        value: [form.manufacturer, form.model].filter(Boolean).join(' '),
        span: 2
      })
    }

    return {
      typeLabel: SOURCE_TYPE_DISPLAY[form.type] || form.type,
      isNetwork,
      rows
    }
  })

  function handleShowSourceProperties(source: any) {
    if (!source) { return }
    const props = source.properties || {}
    const media = readSourceMediaInfo(source)
    editingSource.value = {
      id: source.id,
      name: source.name || '',
      type: source.type || '',
      streamUrl: source.streamUrl || source.rtspUrl || source.url || '',
      onvifUrl: source.onvifUrl || '',
      username: source.username || '',
      password: source.password || '',
      channel: source.channel ?? 0,
      deviceId: source.deviceId || props.deviceId || '',
      deviceCategory: source.deviceCategory || '',
      interfaceType: source.interfaceType || '',
      resolution: source.resolution || (props.width && props.height ? `${props.width}x${props.height}` : ''),
      fps: source.fps ?? source.frameRate ?? null,
      codec: source.codec || source.videoCodecs || source.capabilities?.videoCodecs || '',
      manufacturer: source.manufacturer || '',
      model: source.model || ''
    }
    editingSourceMedia.value = media
    showSourceProperties.value = true
  }

  function saveSourceProperties() {
    const form = editingSource.value
    if (!form) { return }
    if (!form.name.trim()) {
      ElMessage.warning('信号源名称不能为空')
      return
    }
    if (NETWORK_SOURCE_TYPES.includes(form.type)) {
      handleUpdateNetworkCamera({
        id: form.id,
        name: form.name.trim(),
        streamUrl: form.streamUrl.trim(),
        onvifUrl: form.onvifUrl.trim(),
        username: form.username.trim(),
        password: form.password,
        channel: form.channel
      })
      showSourceProperties.value = false
      ElMessage.success('信号源属性已保存，正在重新连接')
      return
    }
    const name = form.name.trim()
    if (sourceStore.sources.some((s: any) => s.id === form.id)) {
      sourceStore.updateSource(form.id, { name })
    }
    if (canvasStore.sources.some((s: any) => s.id === form.id)) {
      canvasStore.updateSource(form.id, { name })
    }
    showSourceProperties.value = false
    ElMessage.success('信号源属性已保存')
  }

  return {
    editingSourceMedia,
    readSourceMediaInfo,
    normalizeCodecName,
    resolveCameraType,
    resolveCodec,
    sourceInfo,
    handleShowSourceProperties,
    saveSourceProperties
  }
}
