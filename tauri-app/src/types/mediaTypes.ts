/**
 * 媒体源类型定义
 */
export const MEDIA_TYPES = {
  // 摄像头类
  LOCAL_CAMERA: 'localCamera',
  NETWORK_CAMERA: 'networkCamera',
  CAPTURE_CARD: 'captureCard',

  // 视频类
  LOCAL_VIDEO: 'localVideo',
  NETWORK_STREAM: 'networkStream',

  // 文档类
  IMAGE: 'image',
  PDF: 'pdf',
  PPT: 'ppt',
  WORD: 'word',
  EXCEL: 'excel',

  // 投屏类
  AIRPLAY: 'airplay',        // 🍎 AirPlay镜像投屏
  MOBILE_CAST: 'mobileCast', // 📱 手机WiFi投屏

  // 其他
  WEBPAGE: 'webpage',
  REMOTE_DESKTOP: 'remoteDesktop',

  // 扩展类型
  TEXT: 'text',              // 📝 文字内容
  MINDMAP: 'mindmap',        // 🧠 思维导图
};

/**
 * 媒体类型分组
 */
export const MEDIA_TYPE_GROUPS = {
  cameras: [
    MEDIA_TYPES.LOCAL_CAMERA,
    MEDIA_TYPES.NETWORK_CAMERA,
    MEDIA_TYPES.CAPTURE_CARD,
  ],
  videos: [
    MEDIA_TYPES.LOCAL_VIDEO,
    MEDIA_TYPES.NETWORK_STREAM,
  ],
  documents: [
    MEDIA_TYPES.IMAGE,
    MEDIA_TYPES.PDF,
    MEDIA_TYPES.PPT,
    MEDIA_TYPES.WORD,
    MEDIA_TYPES.EXCEL,
  ],
  others: [
    MEDIA_TYPES.WEBPAGE,
    MEDIA_TYPES.REMOTE_DESKTOP,
    MEDIA_TYPES.TEXT,
    MEDIA_TYPES.MINDMAP,
  ],
};

/**
 * 检查是否为摄像头类型
 */
export const isCameraType = (type: string): boolean => {
  return MEDIA_TYPE_GROUPS.cameras.includes(type);
};

/**
 * 检查是否为视频类型
 */
export const isVideoType = (type: string): boolean => {
  return MEDIA_TYPE_GROUPS.videos.includes(type);
};

/**
 * 检查是否为文档类型（支持翻页）
 */
export const isDocumentType = (type: string): boolean => {
  return MEDIA_TYPE_GROUPS.documents.includes(type);
};

/**
 * 检查是否需要RTSP代理
 */
export const requiresRtspProxy = (type: string): boolean => {
  return type === MEDIA_TYPES.NETWORK_CAMERA;
};

/**
 * 获取媒体类型图标
 */
export const getMediaTypeIcon = (type: string): string => {
  const icons: Record<string, string> = {
    [MEDIA_TYPES.LOCAL_CAMERA]: '📹',
    [MEDIA_TYPES.NETWORK_CAMERA]: '🌐',
    [MEDIA_TYPES.CAPTURE_CARD]: '🎥',
    [MEDIA_TYPES.LOCAL_VIDEO]: '🎬',
    [MEDIA_TYPES.NETWORK_STREAM]: '📺',
    [MEDIA_TYPES.IMAGE]: '🖼️',
    [MEDIA_TYPES.PDF]: '📄',
    [MEDIA_TYPES.PPT]: '📊',
    [MEDIA_TYPES.WORD]: '📝',
    [MEDIA_TYPES.EXCEL]: '📈',
    [MEDIA_TYPES.WEBPAGE]: '🌍',
    [MEDIA_TYPES.REMOTE_DESKTOP]: '🖥️',
    [MEDIA_TYPES.TEXT]: '📝',
    [MEDIA_TYPES.MINDMAP]: '🧠',
  };
  return icons[type] || '📦';
};

/**
 * 获取媒体类型名称
 */
export const getMediaTypeLabel = (type: string): string => {
  const labels: Record<string, string> = {
    [MEDIA_TYPES.LOCAL_CAMERA]: '本地摄像头',
    [MEDIA_TYPES.NETWORK_CAMERA]: '网络摄像机',
    [MEDIA_TYPES.CAPTURE_CARD]: '采集卡',
    [MEDIA_TYPES.LOCAL_VIDEO]: '本地视频',
    [MEDIA_TYPES.NETWORK_STREAM]: '网络流',
    [MEDIA_TYPES.IMAGE]: '图片',
    [MEDIA_TYPES.PDF]: 'PDF文档',
    [MEDIA_TYPES.PPT]: 'PPT演示',
    [MEDIA_TYPES.WORD]: 'Word文档',
    [MEDIA_TYPES.EXCEL]: 'Excel表格',
    [MEDIA_TYPES.WEBPAGE]: '网页',
    [MEDIA_TYPES.REMOTE_DESKTOP]: '远程桌面',
    [MEDIA_TYPES.TEXT]: '文字',
    [MEDIA_TYPES.MINDMAP]: '思维导图',
  };
  return labels[type] || type;
};
