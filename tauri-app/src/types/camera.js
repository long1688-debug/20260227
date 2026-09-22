/**
 * 统一的摄像机数据源接口（前后端共用）
 * 所有涉及摄像机的组件都应使用此接口
 *
 * 这是阶段1重构的核心：定义从后端到前端的统一数据格式
 */

/**
 * 从后端 DiscoveredCamera 标准化为前端 CameraDevice
 * @param {Object} device - 后端返回的发现结果（snake_case 字段）
 * @param {Object} options - 额外选项
 * @returns {Object} 标准化的 CameraDevice（camelCase 字段）
 */
export function normalizeDiscoveredCamera(device, options = {}) {
  const {
    idPrefix = 'camera',
    defaultPassword = '',
    defaultUsername = 'admin'
  } = options;

  const stableAddressStem = (device.address || device.ip || device.host || device.name || '').replace(/[^a-zA-Z0-9]/g, '_');
  const stablePortStem = device.port ? `_${device.port}` : '';
  const id = device.id || `${idPrefix}_${stableAddressStem || 'unknown'}${stablePortStem}`;

  return {
    // 唯一标识
    id,
    name: device.name || `摄像机 ${device.address || ''}`,
    type: 'networkCamera',

    // 连接信息
    address: device.address || '',
    port: device.port || null,
    rtspUrl: device.rtsp_url || `rtsp://${device.address}:${device.port || 554}/live/0`,
    onvifUrl: device.onvif_url || `http://${device.address}:${device.port || 80}/onvif/device_service`,
    username: device.username || defaultUsername,
    password: device.password || defaultPassword,
    protocol: (device.protocol || 'rtsp').toLowerCase(),

    // 设备信息
    manufacturer: device.manufacturer || null,
    model: device.model || null,
    serialNumber: device.serial_number || null,
    firmwareVersion: device.firmware_version || null,

    // 能力
    capabilities: device.capabilities || {
      supportsOnvif: (device.protocol || '').toLowerCase() === 'onvif',
      supportsRtsp: true,
      supportsPtz: false,
      supportsAudio: false,
      videoResolutions: [],
      videoCodecs: []
    },

    // 状态
    status: device.status || 'discovered',
    addedToPreview: false,

    // 元数据
    discoveredAt: device.discovered_at || new Date().toISOString(),
    discoveryMethod: device.discovery_method || 'unknown',

    // 播放相关（初始为空，连接时填充）
    streamUrl: device.streamUrl || device.rtsp_url || null,
    originalWidth: device.originalWidth || null,
    originalHeight: device.originalHeight || null,

    // 保留原始数据（便于调试和向后兼容）
    _raw: device
  };
}

/**
 * 从 sourceStore 中的源对象标准化为完整的 CameraDevice
 * 用于确保已存在的源对象也包含所有必需字段
 * @param {Object} source - sourceStore 中的源对象
 * @returns {Object} 标准化的 CameraDevice
 */
export function normalizeStoreSource(source) {
  if (!source || source.type !== 'networkCamera') {return source;}

  // 获取安全的 rtspUrl：不能 fallback 到 ONVIF 设备服务端点
  const safeRtspUrl = source.rtspUrl && !/^https?:\/\/[^/]+\/onvif\//i.test(source.rtspUrl)
    ? source.rtspUrl
    : (source.streamUrl && !/^https?:\/\/[^/]+\/onvif\//i.test(source.streamUrl)
      ? source.streamUrl
      : null);

  return {
    ...source,
    // 确保关键字段存在
    rtspUrl: safeRtspUrl,
    onvifUrl: source.onvifUrl || (source.address ? `http://${source.address}:${source.port || 80}/onvif/device_service` : null),
    capabilities: source.capabilities || {
      supportsOnvif: !!source.onvifUrl,
      supportsRtsp: true,
      supportsPtz: false,
      supportsAudio: false,
      videoResolutions: [],
      videoCodecs: []
    }
  };
}

/**
 * 创建用于拖拽传输的精简数据
 * 包含 sourceId 引用和完整的设备信息副本
 * @param {Object} camera - 标准化的 CameraDevice
 * @returns {Object} 拖拽数据
 */
export function createDragData(camera) {
  return {
    sourceId: camera.id,
    sourceType: camera.type,
    sourceName: camera.name,
    // 携带完整的标准化数据，避免拖拽目标再次查询
    deviceInfo: { ...camera }
  };
}

/**
 * 从拖拽数据中提取 CameraDevice
 * @param {Object} dragData - 拖拽传输的数据
 * @returns {Object|null} 标准化的 CameraDevice
 */
export function extractFromDragData(dragData) {
  if (!dragData) {return null;}

  // 如果有完整的 deviceInfo，直接返回
  if (dragData.deviceInfo && dragData.deviceInfo.type === 'networkCamera') {
    return dragData.deviceInfo;
  }

  // 如果只有 sourceId，返回基本信息
  if (dragData.sourceId && dragData.sourceType === 'networkCamera') {
    return {
      id: dragData.sourceId,
      name: dragData.sourceName || 'Unknown Camera',
      type: 'networkCamera',
      status: 'unknown'
    };
  }

  return null;
}

/**
 * 比较两个摄像机设备是否相同（基于地址去重）
 * @param {Object} a - CameraDevice A
 * @param {Object} b - CameraDevice B
 * @returns {boolean}
 */
export function isSameCamera(a, b) {
  if (!a || !b) {return false;}
  if (a.id === b.id) {return true;}
  if (a.address && b.address && a.address === b.address) {return true;}
  return false;
}

export default {
  normalizeDiscoveredCamera,
  normalizeStoreSource,
  createDragData,
  extractFromDragData,
  isSameCamera
};
