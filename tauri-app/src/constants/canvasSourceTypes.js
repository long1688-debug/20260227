/**
 * 自由布局画布信号源类型定义
 * 🎯 与 src/types/mediaTypes.ts 保持一致，确保预览区域和画布类型兼容
 */

/**
 * 信号源类型枚举
 * 注意：类型值必须与 MEDIA_TYPES 保持一致
 */
export const SOURCE_TYPES = {
  // 摄像头类 - 与 MEDIA_TYPES 对应
  LOCAL_CAMERA: 'localCamera',       // 📹 本地摄像头
  NETWORK_CAMERA: 'networkCamera',   // 🌐 网络摄像机
  CAPTURE_CARD: 'captureCard',       // 🎥 采集卡
  
  // 视频类
  LOCAL_VIDEO: 'localVideo',         // 🎬 本地视频
  NETWORK_STREAM: 'networkStream',   // 📺 网络流
  
  // 投屏类
  AIRPLAY: 'airplay',                // 🍎 AirPlay镜像投屏
  MOBILE_CAST: 'mobileCast',         // 📱 手机WiFi投屏
  
  // 文档类
  IMAGE: 'image',                    // 🖼️ 图片文件
  PDF: 'pdf',                        // 📄 PDF文档
  PPT: 'ppt',                        // 📊 PowerPoint演示文稿
  WORD: 'word',                      // 📝 Word文档
  EXCEL: 'excel',                    // 📈 Excel表格
  
  // 其他
  WEBPAGE: 'webpage',                // 🌍 网页嵌入
  REMOTE_DESKTOP: 'remoteDesktop',   // 🖥️ 远程桌面共享
  MINDMAP: 'mindmap',                // 🧠 思维导图
  
  // 兼容旧类型（逐步淘汰）
  VIDEO: 'localVideo',               // 旧类型：视频 -> 映射到本地视频
  CAMERA: 'localCamera',             // 旧类型：摄像机 -> 映射到本地摄像头
  REMOTE_DESKTOP_LEGACY: 'remote_desktop' // 旧类型：远程桌面
};

/**
 * 信号源类型标签映射
 * 🎯 与 SOURCE_TYPES 保持同步
 */
export const SOURCE_TYPE_LABELS = {
  // 摄像头类
  [SOURCE_TYPES.LOCAL_CAMERA]: '本地摄像头',
  [SOURCE_TYPES.NETWORK_CAMERA]: '网络摄像机',
  [SOURCE_TYPES.CAPTURE_CARD]: '采集卡',
  
  // 视频类
  [SOURCE_TYPES.LOCAL_VIDEO]: '本地视频',
  [SOURCE_TYPES.NETWORK_STREAM]: '网络流',
  
  // 投屏类
  [SOURCE_TYPES.AIRPLAY]: 'AirPlay镜像',
  [SOURCE_TYPES.MOBILE_CAST]: '手机投屏',
  
  // 文档类
  [SOURCE_TYPES.IMAGE]: '图片',
  [SOURCE_TYPES.PDF]: 'PDF文档',
  [SOURCE_TYPES.PPT]: 'PPT演示',
  [SOURCE_TYPES.WORD]: 'Word文档',
  [SOURCE_TYPES.EXCEL]: 'Excel表格',
  
  // 其他
  [SOURCE_TYPES.WEBPAGE]: '网页',
  [SOURCE_TYPES.REMOTE_DESKTOP]: '远程桌面',
  [SOURCE_TYPES.MINDMAP]: '思维导图',
  [SOURCE_TYPES.TEXT]: '文字',
  
  // 兼容旧类型
  [SOURCE_TYPES.VIDEO]: '本地视频',
  [SOURCE_TYPES.CAMERA]: '本地摄像头'
};

/**
 * 信号源类型图标映射
 * 🎯 与 SOURCE_TYPES 保持同步
 */
export const SOURCE_TYPE_ICONS = {
  // 摄像头类
  [SOURCE_TYPES.LOCAL_CAMERA]: 'Camera',
  [SOURCE_TYPES.NETWORK_CAMERA]: 'VideoPlay',
  [SOURCE_TYPES.CAPTURE_CARD]: 'VideoPlay',
  
  // 视频类
  [SOURCE_TYPES.LOCAL_VIDEO]: 'VideoPlay',
  [SOURCE_TYPES.NETWORK_STREAM]: 'VideoPlay',
  
  // 投屏类
  [SOURCE_TYPES.AIRPLAY]: 'VideoPlay',
  [SOURCE_TYPES.MOBILE_CAST]: 'VideoPlay',
  
  // 文档类
  [SOURCE_TYPES.IMAGE]: 'Picture',
  [SOURCE_TYPES.PDF]: 'Document',
  [SOURCE_TYPES.PPT]: 'Files',
  [SOURCE_TYPES.WORD]: 'Document',
  [SOURCE_TYPES.EXCEL]: 'Files',
  
  // 其他
  [SOURCE_TYPES.WEBPAGE]: 'Link',
  [SOURCE_TYPES.REMOTE_DESKTOP]: 'Monitor',
  [SOURCE_TYPES.MINDMAP]: 'Connection',
  [SOURCE_TYPES.TEXT]: 'Document',
  
  // 兼容旧类型
  [SOURCE_TYPES.VIDEO]: 'VideoPlay',
  [SOURCE_TYPES.CAMERA]: 'Camera'
};

/**
 * 默认信号源配置
 */
export const DEFAULT_SOURCE_CONFIG = {
  x: 10,              // X坐标(百分比)
  y: 10,              // Y坐标(百分比)
  width: 30,          // 宽度(百分比)
  height: 25,         // 高度(百分比)
  zIndex: 1,          // 层级
  rotation: 0,        // 旋转角度
  opacity: 1,         // 透明度
  visible: true,      // 可见性
  locked: false,      // 锁定状态
  showTitle: true,    // 显示标题
  filters: {
    brightness: 100,   // 亮度(%)
    contrast: 100,     // 对比度(%)
    saturate: 100,     // 饱和度(%)
    blur: 0,           // 模糊(px)
    grayscale: 0,      // 灰度(%)
    sepia: 0,          // 复古(%)
    hueRotate: 0,      // 色相旋转(deg)
    // 🎬 蓝绿背景抠像（色键）：CSS 滤镜做不到按像素抠像，
    //    实际由 ChromaKeyLayer.vue 用 canvas 逐像素实现（见该组件注释）
    chromaKey: {
      enabled: false,     // 是否开启抠像
      color: '0x00FF00',  // 键控颜色：绿幕 '0x00FF00' / 蓝幕 '0x0000FF'
      similarity: 0.6,    // 相似度 0.05~0.8：颜色容差，**越大越容易把背景抠掉**（0.6 适配压缩过的绿幕）
      blend: 0.1,         // 边缘混合 0~0.3（越大过渡越柔和、去溢色越强）
      algo: 2             // 抠像算法版本：2 = 主导度(超绿)算法；1 = 旧的 RGB 距离算法（阈值太小，已废弃）
    }
  }
};

/**
 * 🎬 蓝绿背景抠像预设色
 */
export const CHROMA_KEY_PRESETS = {
  green: '0x00FF00',
  blue: '0x0000FF'
};

/**
 * 生成一份「干净」的默认滤镜配置（含嵌套的 chromaKey）
 * ⚠️ DEFAULT_SOURCE_CONFIG.filters 是模块级常量，直接赋给信号源会被多个源共用（浅拷贝陷阱），
 *    任何要给信号源挂 filters 的地方都必须调用本函数克隆一份
 */
export function createDefaultFilters() {
  const defaults = DEFAULT_SOURCE_CONFIG.filters;
  return {
    ...defaults,
    chromaKey: { ...defaults.chromaKey }
  };
}

/**
 * 生成 CSS filter 字符串；全部为默认值时返回 'none'（不产生额外渲染开销）
 */
export function buildFilterCSS(filters) {
  if (!filters) {return 'none';}

  const {
    brightness = 100,
    contrast = 100,
    saturate = 100,
    blur = 0,
    grayscale = 0,
    sepia = 0,
    hueRotate = 0
  } = filters;

  const isDefault = brightness === 100 && contrast === 100 && saturate === 100
    && blur === 0 && grayscale === 0 && sepia === 0 && hueRotate === 0;
  if (isDefault) {return 'none';}

  return `brightness(${brightness}%) contrast(${contrast}%) saturate(${saturate}%)`
    + ` blur(${blur}px) grayscale(${grayscale}%) sepia(${sepia}%) hue-rotate(${hueRotate}deg)`;
}

/**
 * 支持的滤镜列表
 */
export const FILTER_OPTIONS = [
  { key: 'brightness', label: '亮度', min: 0, max: 200, unit: '%' },
  { key: 'contrast', label: '对比度', min: 0, max: 200, unit: '%' },
  { key: 'saturate', label: '饱和度', min: 0, max: 200, unit: '%' },
  { key: 'blur', label: '模糊', min: 0, max: 20, unit: 'px' },
  { key: 'grayscale', label: '灰度', min: 0, max: 100, unit: '%' },
  { key: 'sepia', label: '复古', min: 0, max: 100, unit: '%' },
  { key: 'hueRotate', label: '色相', min: 0, max: 360, unit: 'deg' }
];

/**
 * 生成唯一ID
 */
export function generateSourceId() {
  return `source_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`;
}
