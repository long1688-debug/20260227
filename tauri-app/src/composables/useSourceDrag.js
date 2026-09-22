import { ref } from 'vue';
import { ElMessage } from 'element-plus';
import { useSourceStore } from '../stores/sourceStore';
import { useCanvasStore } from '../stores/canvasStore';
import streamRegistry from '../utils/streamRegistry.js';
import { extractFromDragData, normalizeStoreSource } from '../types/camera.js';

export { streamRegistry };

/**
 * 检查 MediaStream 是否可用（有活跃的视频轨道）
 */
const isUsableStream = (mediaStream) => {
  if (!mediaStream || typeof mediaStream.getVideoTracks !== 'function') {return false;}
  return mediaStream.getVideoTracks().some(track => track.readyState === 'live');
};

/**
 * 🎯 新增：克隆 MediaStream 以支持同一摄像头在多个格子上显示
 * @param {MediaStream} stream - 原始媒体流
 * @param {string} suffix - 后缀标识
 * @returns {MediaStream} - 克隆的媒体流
 */
const cloneMediaStream = (stream, suffix = '') => {
  if (!stream) {return null;}

  try {
    const clonedStream = new MediaStream();
    stream.getTracks().forEach(track => {
      // 🎯 注意：克隆的轨道是独立的，但共享原始源的媒体数据
      clonedStream.addTrack(track.clone());
    });
    console.log(`[MediaStream] 克隆流 ${suffix}: 原始轨道数=${stream.getTracks().length}, 克隆轨道数=${clonedStream.getTracks().length}`);
    return clonedStream;
  } catch (error) {
    console.error('[MediaStream] 克隆流失败:', error);
    return stream; // 降级：返回原始流
  }
};

const copyLowLatencyPlayerProperties = (target, source) => {
  if (!target || !source) {return;}

  for (const key of ['_lowLatencyPlayer', '_llpSessionId']) {
    if (Object.prototype.hasOwnProperty.call(source, key)) {
      Object.defineProperty(target, key, {
        value: source[key],
        writable: true,
        enumerable: false,
        configurable: true
      });
    }
  }
};

/**
 * 信号源拖拽管理 Composable
 * 处理信号源从列表拖拽到画布网格的逻辑
 * 使用鼠标事件替代 HTML5 拖拽 API，以兼容 Tauri 桌面应用
 */
export function useSourceDrag(options = {}) {
  // 🎯 画中画支持：传入懒加载函数获取 pipVideoPreview 和 pipVisible
  // 使用函数避免在 useSourceDrag 调用时 pipVideoPreview/pipVisible 未定义的问题
  const {
    videoPreviews,           // 预览区域的视频源数组
    canvasSourceMap,         // 画布源映射
    currentLayout,           // 当前布局索引
    removeFromPreview,       // 从预览区域移除源的函数
    // 🎯 关键修复：以下两个参数之前未从 options 解构，导致 typeof 检查始终为 undefined
    assignSource,            // 将信号源分配到布局槽位的函数（来自 useLayoutStates）
    saveLayoutMap,           // 保存布局状态到 localStorage 的函数（来自 useLayoutStates）
    // 🎯 画中画支持
    getPipVideoPreview,      // 懒加载函数：获取画中画视频预览组件
    getPipVisible,           // 懒加载函数：获取画中画可见状态
  } = options

  // 暴露给外部使用的拖拽状态
  const isDraggingSource = ref(null);

  const getCurrentLayoutValue = () => {
    if (currentLayout && typeof currentLayout === 'object' && 'value' in currentLayout) {
      return currentLayout.value;
    }
    return currentLayout;
  };

  // 拖拽状态
  const dragOverIndex = ref(null);
  // isDraggingSource 已在第75行声明
  const currentSelectedSource = ref(null);

  // 🎯 缓存：存储已克隆的摄像头流，key 为 source.id，value 为克隆的流
  const clonedStreamsCache = new Map();

  // 鼠标拖拽状态
  let mouseDragState = {
    isDragging: false,
    source: null,
    startX: 0,
    startY: 0,
    ghostElement: null,
    isFromPreview: false,  // 🎯 标识是否从预览区域拖拽
    lastMouseEvent: null   // 🎯 记录最后的鼠标移动事件，供 mouseup 重新检测目标
  };

  // 🎯 方案A：统一的拖拽信号源解析函数
  // 🎯 阶段3重构：统一的拖拽信号源解析函数
  // 从不同的拖拽事件中提取实际拖拽的信号源
  const resolveDraggedSource = (event, fallbackSource = null) => {
    // 1. 优先从 HTML5 dataTransfer 获取（使用统一格式）
    if (event?.dataTransfer) {
      const jsonData = event.dataTransfer.getData('application/json');
      if (jsonData) {
        try {
          const parsed = JSON.parse(jsonData);
          // 尝试从统一拖拽格式中提取
          const extracted = extractFromDragData(parsed);
          if (extracted) {
            console.log('[resolveDraggedSource] 从统一拖拽格式解析:', extracted.name, 'type:', extracted.type, 'id:', extracted.id);
            return extracted;
          }
          // 兼容旧格式
          console.log('[resolveDraggedSource] 从 HTML5 拖拽解析(旧格式):', parsed.name, 'type:', parsed.type, 'id:', parsed.id);
          return parsed;
        } catch (e) {
          console.error('[resolveDraggedSource] JSON 解析失败:', e);
        }
      }
    }

    // 2. 从 mouseDragState 获取（鼠标/触摸拖拽）
    if (mouseDragState.source) {
      console.log('[resolveDraggedSource] 从 mouseDragState 获取:', mouseDragState.source.name, 'type:', mouseDragState.source.type);
      return mouseDragState.source;
    }

    // 3. 最后使用 fallback（不应该走到这里）
    if (fallbackSource) {
      console.warn('[resolveDraggedSource] 使用 fallback:', fallbackSource.name);
      return fallbackSource;
    }

    console.error('[resolveDraggedSource] 无法解析拖拽的信号源');
    return null;
  };

  // 🎯 方案A:统一的信号源克隆函数
  // 确保每次拖拽都创建克隆,不影响预览区域
  const cloneSourceForCanvas = (source, canvasIndex, addToGlobalSources = true) => {
    if (!source) {
      console.error('[cloneSourceForCanvas] 源信号源为空');
      return null;
    }

    // 🎯 关键修复：保留原始streamId，让预览和画布共享同一个RTSP代理流
    const originalStreamId = source.streamId || source.id;

    // 创建克隆
    const newId = `${source.id}_canvas_${Date.now()}`;
    const clonedSource = {
      ...source,
      id: newId,
      canvasIndex, // 标记属于哪个画布
      isClone: true, // 标记为克隆
      addedToPreview: false, // 🎯 关键修复:克隆源不应显示在预览区域
      originalStreamId: originalStreamId, // 🎯 保留原始streamId，用于复用RTSP代理
      // 🎯 确保本地摄像头设备 ID 不丢失（兼容多种属性路径）
      deviceId: source.deviceId || source.device?.deviceId || source.properties?.deviceId || '',
    };

    console.log(`[cloneSourceForCanvas] 克隆源属性: id=${newId}, type=${source.type}, deviceId=${clonedSource.deviceId}, hasStream=${!!source.stream}`);

    const sourceStore = useSourceStore();
    const sourceId = source.streamId || source.id;
    const originalSource = sourceStore.sources.find(s => s.id === sourceId || s.streamId === sourceId);
    const lowLatencySource = originalSource || source;
    if (lowLatencySource?.type === 'networkCamera') {
      copyLowLatencyPlayerProperties(clonedSource, lowLatencySource);
    }

    // 🎯 阶段3重构：使用统一数据格式处理网络摄像机
    if (source.type === 'networkCamera') {
      const normalized = normalizeStoreSource(source);
      Object.assign(clonedSource, {
        rtspUrl: normalized.rtspUrl,
        onvifUrl: normalized.onvifUrl,
        username: normalized.username,
        password: normalized.password,
        protocol: normalized.protocol || 'rtsp',
        capabilities: normalized.capabilities
      });
    }

    // Tauri 环境适配
    const isTauriEnv = typeof window !== 'undefined' && window.__TAURI__ !== undefined;
    if (isTauriEnv) {
      // 处理本地文件路径
      if (source.type === 'localVideo' && source.filePath) {
        clonedSource.url = `tauri://localhost/${source.filePath}`;
      }
      // 网络摄像头 - 保留原始分辨率和解码会话
      if (source.type === 'networkCamera') {
        if (source.originalWidth) {clonedSource.originalWidth = source.originalWidth;}
        if (source.originalHeight) {clonedSource.originalHeight = source.originalHeight;}
        // 复用预览区的解码会话（不可枚举属性，需显式复制）
        if (source._lowLatencyPlayer) {
          Object.defineProperty(clonedSource, '_lowLatencyPlayer', {
            value: source._lowLatencyPlayer,
            writable: true,
            enumerable: false,
            configurable: true
          });
        }
        if (source._llpSessionId) {
          Object.defineProperty(clonedSource, '_llpSessionId', {
            value: source._llpSessionId,
            writable: true,
            enumerable: false,
            configurable: true
          });
        }
      }
    }

    if (source.stream && isUsableStream(source.stream)) {
      // 🎯 每次拖入都重新克隆，不复用旧缓存（旧缓存中的 track 可能已 ended）
      const clonedStream = cloneMediaStream(source.stream, `${source.name}_${canvasIndex}`);
      if (clonedStream) {
        clonedSource.stream = clonedStream;
      } else {
        clonedSource.stream = source.stream;
      }
    } else if (source.streamId) {
      // 从 streamRegistry 恢复（JSON 序列化会丢失 MediaStream）
      const cached = streamRegistry.get(source.streamId);
      if (cached && isUsableStream(cached)) {
        const cs = cloneMediaStream(cached, `${source.name}_${canvasIndex}`);
        if (cs) {
          clonedSource.stream = cs;
        }
      } else if (source.stream) {
        // 降级：使用 source.stream（可能已失效）
        clonedSource.stream = source.stream;
      }
    }

    // 如果需要添加到全局源列表
    if (addToGlobalSources && options && typeof options.addSourceToGlobalList === 'function') {
      options.addSourceToGlobalList(clonedSource);
      console.log(`[cloneSourceForCanvas] 已将克隆源添加到全局列表: ${clonedSource.name} (${clonedSource.id})`);
    }

    console.log(`[cloneSourceForCanvas] 克隆成功: ${source.name} type: ${source.type} hasStream: ${!!source.stream} newId: ${newId}`);
    return clonedSource;
  };

  // 🎯 性能优化：暂停/恢复视频渲染
  const pauseVideoRendering = () => {
    console.log('[性能优化] 暂停所有视频渲染');
    if (videoPreviews && videoPreviews.value && Array.isArray(videoPreviews.value)) {
      videoPreviews.value.forEach((previewRef, index) => {
        if (previewRef && typeof previewRef.pauseVideo === 'function') {
          console.log(`[性能优化] 暂停画布 ${index} 的视频`);
          previewRef.pauseVideo();
        }
      });
    } else {
      console.warn('[性能优化] videoPreviews 未定义或无效，跳过暂停操作');
    }
  };

  const resumeVideoRendering = () => {
    console.log('[性能优化] 恢复所有视频渲染');
    if (videoPreviews && videoPreviews.value && Array.isArray(videoPreviews.value)) {
      videoPreviews.value.forEach((previewRef, index) => {
        if (previewRef && typeof previewRef.resumeVideo === 'function') {
          console.log(`[性能优化] 恢复画布 ${index} 的视频`);
          previewRef.resumeVideo();
        }
      });
    } else {
      console.warn('[性能优化] videoPreviews 未定义或无效，跳过恢复操作');
    }
  };

  // 🎯 为触摸拖拽添加的别名函数
  const pauseAllVideosForDrag = pauseVideoRendering;
  const resumeAllVideosAfterDrag = resumeVideoRendering;

  /**
   * 创建拖拽的幽灵元素
   */
  const createDragGhost = (source, x, y) => {
    const ghost = document.createElement('div');
    ghost.className = 'drag-ghost-element';
    ghost.innerHTML = `
      <div class="drag-ghost-content">
        <span class="drag-ghost-icon">${getSourceIcon(source.type)}</span>
        <span class="drag-ghost-name">${source.name}</span>
      </div>
    `;
    ghost.style.cssText = `
      position: fixed;
      left: ${x}px;
      top: ${y}px;
      padding: 8px 16px;
      background: rgba(76, 201, 240, 0.9);
      color: white;
      border-radius: 6px;
      font-size: 12px;
      pointer-events: none;
      z-index: 10000;
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
      transform: translate(-50%, -50%);
    `;
    document.body.appendChild(ghost);
    return ghost;
  };

  /**
   * 获取源类型图标
   */
  const getSourceIcon = (type) => {
    const icons = {
      localCamera: '📹',
      captureCard: '🎥',
      documentScanner: '📷',
      networkCamera: '🌐',
      mrCamera: '🥽',
      remoteDesktop: '🖥️',
      remoteCamera: '📡',
      mobileCamera: '📱',
      mobileScreen: '📲',
      localVideo: '🎬',
      networkStream: '📺',
      webpage: '🌍',
      ppt: '📊',
      word: '📝',
      mindmap: '🧠'
    };
    return icons[type] || '📺';
  };

  // 🎯 统一的拖拽目标检测函数（供 onMouseMove 和 handleMouseUp 共用）
  const detectDropTarget = (clientX, clientY) => {
    // 临时隐藏 ghost 元素，避免它遮挡 elementsFromPoint 检测
    const ghostWasVisible = mouseDragState.ghostElement && mouseDragState.ghostElement.style.display !== 'none';
    if (ghostWasVisible) {
      mouseDragState.ghostElement.style.display = 'none';
    }

    const elements = document.elementsFromPoint(clientX, clientY) || [];

    // 恢复 ghost 元素显示
    if (ghostWasVisible && mouseDragState.ghostElement) {
      mouseDragState.ghostElement.style.display = '';
    }

    if (elements.length === 0) {
      return null;
    }

    // 查找最上层的 video-item
    for (const el of elements) {
      const videoItem = el.closest ? (el.closest('.video-item') || el.closest('.cell-wrapper-mask')) : null;
      if (videoItem) {
        const actualVideoItem = videoItem.classList.contains('video-item') ? videoItem : videoItem.parentElement?.closest('.video-item');
        if (actualVideoItem && actualVideoItem.dataset && actualVideoItem.dataset.index) {
          const index = parseInt(actualVideoItem.dataset.index, 10);
          if (!isNaN(index)) {
            return index;
          }
        }
      }
    }

    // 如果没有找到 .video-item，尝试检测渲染引擎容器（Canvas）
    for (const el of elements) {
      const renderContainer = el.closest ? (el.closest('.render-engine-wrapper') || el.closest('.video-display-container') || el.closest('.video-grid')) : null;
      if (renderContainer) {
        const rect = renderContainer.getBoundingClientRect();
        const relativeX = clientX - rect.left;
        const relativeY = clientY - rect.top;

        const foundIndex = calculateSlotFromPosition(relativeX, relativeY, rect.width, rect.height);
        if (foundIndex !== null) {
          return foundIndex;
        }
      }
    }

    return null;
  };

  const TYPE_MAP = {
    'localCamera': 'localCamera',
    'networkCamera': 'networkCamera',
    'captureCard': 'captureCard',
    'localVideo': 'localVideo',
    'networkStream': 'networkStream',
    'image': 'image',
    'pdf': 'pdf',
    'ppt': 'ppt',
    'word': 'word',
    'excel': 'excel',
    'webpage': 'webpage',
    'remoteDesktop': 'remoteDesktop',
    'screen': 'localVideo',
    'camera': 'localCamera',
    'usb': 'localCamera',
    'localDevice': 'localCamera',
    'mobileScreen': 'localCamera',
    'airplay': 'airplay',
    'mobileCast': 'mobileCast',
    'mindmap': 'mindmap',
    'text': 'text',
  };

  const dropToFreeCanvas = (clientX, clientY, source) => {
    console.log('[dropToFreeCanvas] 拖拽到自由画布:', {
      name: source?.name,
      type: source?.type,
      hasStream: !!source?.stream,
      streamIsMediaStream: source?.stream instanceof MediaStream,
      streamUsable: source?.stream ? isUsableStream(source.stream) : false,
      hasFile: !!source?.file,
      fileIsFile: source?.file instanceof File,
      hasFilePath: !!source?.filePath,
      hasUrl: !!source?.url,
      hasDeviceId: !!source?.deviceId,
      streamId: source?.streamId
    });

    const freeCanvasEl = document.querySelector('.free-canvas');
    if (!freeCanvasEl) {return false;}

    const rect = freeCanvasEl.getBoundingClientRect();
    if (clientX < rect.left || clientX > rect.right || clientY < rect.top || clientY > rect.bottom) {
      return false;
    }

    const canvasStore = useCanvasStore();
    const canvasType = TYPE_MAP[source.type] || source.type;
    const x = ((clientX - rect.left) / rect.width) * 100;
    const y = ((clientY - rect.top) / rect.height) * 100;

    // 克隆 MediaStream，与网格画布的 cloneSourceForCanvas 逻辑一致
    let clonedStream = null;
    if (source.stream && isUsableStream(source.stream)) {
      clonedStream = cloneMediaStream(source.stream, `${source.name}_freeCanvas`);
    } else if (source.streamId) {
      const cached = streamRegistry.get(source.streamId);
      if (cached && isUsableStream(cached)) {
        clonedStream = cloneMediaStream(cached, `${source.name}_freeCanvas`);
      }
    }

    canvasStore.addSource(canvasType, {
      name: source.name,
      x: Math.max(0, Math.min(100 - 20, x - 10)),
      y: Math.max(0, Math.min(100 - 15, y - 7.5)),
      width: 40,
      height: 30,
      url: source.url || source.streamUrl,
      streamUrl: source.streamUrl,
      rtspUrl: source.rtspUrl,
      stream: clonedStream,
      streamId: source.streamId,
      deviceId: source.deviceId || source.device?.deviceId || source.properties?.deviceId,
      filePath: source.filePath,
      file: source.file,
      properties: {
        sourceId: source.id,
        originalType: source.type,
        url: source.url,
        streamUrl: source.streamUrl,
        rtspUrl: source.rtspUrl,
        stream: clonedStream,
        streamId: source.streamId,
        deviceId: source.deviceId || source.device?.deviceId || source.properties?.deviceId,
        file: source.file,
        filePath: source.filePath,
        videoState: source.videoState || {},
        ...source.properties
      }
    });

    ElMessage.success(`已添加 ${source.name} 到自由画布`);
    return true;
  };

  // 🎯 处理鼠标拖拽开始
  const handleMouseDown = (source, event, isFromPreview = false) => {
    // 🎯 阻止 HTML5 原生拖拽事件，避免同时触发两条拖拽路径
    if (event && typeof event.preventDefault === 'function') {
      event.preventDefault();
      event.stopPropagation();
    }

    // 🎯 防重复保护：如果已经在拖拽中，先清理旧状态再开始新拖拽
    if (mouseDragState.isDragging) {
      console.warn('[鼠标拖拽] 检测到重复触发，清理旧拖拽状态后重新开始');
      // 移除旧监听器（防止累积）
      document.removeEventListener('mousemove', handleMouseMove);
      document.removeEventListener('mouseup', handleMouseUp);
      // 清理旧 ghost 元素
      if (mouseDragState.ghostElement && mouseDragState.ghostElement.parentNode) {
        document.body.removeChild(mouseDragState.ghostElement);
      }
    }

    console.log(`[鼠标拖拽] 开始拖拽: ${source.name} ${source.type}`);

    // 🎯 更新 isDraggingSource 状态，通知 VideoSection 和 FreeCanvas 正在拖拽
    isDraggingSource.value = source.id;

    mouseDragState = {
      isDragging: true,
      source: { ...source }, // 创建副本防止意外修改
      startX: event.clientX,
      startY: event.clientY,
      ghostElement: null,
      isFromPreview,
      lastMouseEvent: null
    };

    // 创建拖拽ghost元素
    const ghost = document.createElement('div');
    ghost.style.cssText = `
      position: fixed;
      top: ${event.clientY}px;
      left: ${event.clientX}px;
      padding: 8px 12px;
      background: rgba(0, 0, 0, 0.8);
      color: white;
      border-radius: 4px;
      font-size: 14px;
      pointer-events: none;
      z-index: 9999;
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    `;
    ghost.textContent = source.name;
    document.body.appendChild(ghost);
    mouseDragState.ghostElement = ghost;

    // 添加mousemove和mouseup事件监听器
    document.addEventListener('mousemove', handleMouseMove);
    document.addEventListener('mouseup', handleMouseUp);

    // 性能优化：暂停视频渲染
    pauseVideoRendering();
  };

  /**
   * 鼠标移动 - 拖拽中（合并了 handleMouseMove 的功能）
   */
  const onMouseMove = (event) => {
    if (!mouseDragState.isDragging) {return;}

    event.preventDefault();

    // 🎯 记录最后的鼠标事件，供 handleMouseUp 在 dragOverIndex 失效时重新检测
    mouseDragState.lastMouseEvent = { clientX: event.clientX, clientY: event.clientY };

    // 更新幽灵元素位置
    if (mouseDragState.ghostElement) {
      mouseDragState.ghostElement.style.left = `${event.clientX + 10}px`;
      mouseDragState.ghostElement.style.top = `${event.clientY + 10}px`;
    }

    // 🎯 使用统一的检测函数
    const foundIndex = detectDropTarget(event.clientX, event.clientY);

    if (foundIndex !== null) {
      dragOverIndex.value = foundIndex;
      console.log(`[鼠标拖拽] 检测到画布 ${foundIndex}`);
    } else {
      if (dragOverIndex.value !== null) {
        console.log('[鼠标拖拽] 目标丢失，清除 dragOverIndex');
      }
      dragOverIndex.value = null;
    }
  };

  /**
   * 🎯 根据鼠标在容器中的位置计算目标槽位
   * 这是一个简化的实现，实际应该根据当前布局来计算
   */
  const calculateSlotFromPosition = (x, y, width, height) => {
    // 获取当前布局（使用统一的函数）
    const layout = getCurrentLayoutValue() || 1;

    // 🎯 使用与 TeacherWindow.vue 一致的布局配置
    const layoutCellMap = {
      1: { cols: 1, rows: 1 },
      2: { cols: 2, rows: 1 },
      3: { cols: 2, rows: 2, custom: true }, // 3分屏特殊
      4: { cols: 2, rows: 2 },
      5: { cols: 3, rows: 2 }, // 6分屏
      7: { cols: 3, rows: 3 }, // 9分屏
      10: { cols: 4, rows: 4 }, // 16分屏
      11: { cols: 5, rows: 5 }, // 25分屏
      12: { cols: 6, rows: 6 }, // 36分屏
      13: { cols: 7, rows: 7 }, // 49分屏
      14: { cols: 4, rows: 4, special: true }, // 特殊布局1
      15: { cols: 4, rows: 4, special: true }, // 特殊布局2
      16: { cols: 4, rows: 4, special: true }, // 特殊布局3
      17: { cols: 4, rows: 4, special: true }, // 特殊布局4
    };

    // special 布局 (14-17) - 简化处理，返回 1
    if (layout >= 14 && layout <= 17) {
      return 1;
    }
    // pip 布局
    if (layout === 'pip' || layout === 'PIP') {
      return 1;
    }
    // 自由布局
    if (layout === 18 || layout === 'free') {
      return 1;
    }

    const config = layoutCellMap[layout];
    if (!config) {
      return 1;
    }

    const { cols, rows } = config;

    // 计算鼠标所在的网格单元
    const cellWidth = width / cols;
    const cellHeight = height / rows;
    const col = Math.floor(x / cellWidth);
    const row = Math.floor(y / cellHeight);
    const index = row * cols + col + 1; // 1-based index

    // 🎯 确保返回的索引在有效范围内
    const totalCells = cols * rows;
    const validIndex = Math.min(index, totalCells);

    console.log(`[鼠标拖拽] 布局 ${layout}: ${cols}x${rows}, 鼠标位置 (${x.toFixed(0)},${y.toFixed(0)}) -> 槽位 ${validIndex}`);

    return validIndex;
  };

  // 处理鼠标移动（别名，兼容其他地方可能调用）
  const handleMouseMove = onMouseMove;

  // 处理鼠标释放
  const handleMouseUp = () => {
    if (!mouseDragState.isDragging) {return;}

    // 移除事件监听器
    document.removeEventListener('mousemove', handleMouseMove);
    document.removeEventListener('mouseup', handleMouseUp);

    // 清理ghost元素
    if (mouseDragState.ghostElement) {
      document.body.removeChild(mouseDragState.ghostElement);
      mouseDragState.ghostElement = null;
    }

    // 性能优化：恢复视频渲染
    resumeVideoRendering();

    // 🎯 自由布局优先：检测是否拖拽到 FreeCanvas
    const layout = getCurrentLayoutValue();
    const lastMouseEvent = mouseDragState.lastMouseEvent;
    const draggedSource = resolveDraggedSource(null, mouseDragState.source);

    if ((layout === 18 || layout === 'free') && draggedSource && lastMouseEvent) {
      if (dropToFreeCanvas(lastMouseEvent.clientX, lastMouseEvent.clientY, draggedSource)) {
        console.log('[鼠标拖拽] ✅ 已放置到自由画布');
        mouseDragState.isDragging = false;
        mouseDragState.source = null;
        isDraggingSource.value = null;
        dragOverIndex.value = null;
        currentSelectedSource.value = null;
        return;
      }
    }

    // 🎯 关键修复：在 mouseup 时重新检测放置目标
    let dropIndex = dragOverIndex.value;

    if (dropIndex === null && lastMouseEvent) {
      console.log('[鼠标拖拽] dragOverIndex 为 null，使用最后鼠标位置重新检测');
      dropIndex = detectDropTarget(lastMouseEvent.clientX, lastMouseEvent.clientY);
      if (dropIndex !== null) {
        console.log(`[鼠标拖拽] 重新检测到有效目标: ${dropIndex}`);
      }
    }

    console.log('[鼠标拖拽] 放置，目标索引:', dropIndex);
    console.log('[鼠标拖拽] mouseDragState.source:', mouseDragState.source);

    if (draggedSource && dropIndex !== null) {
      console.log(`[鼠标拖拽] 放置到索引 ${dropIndex}，源:`, draggedSource.name);

      // 🎯 无论从哪里拖拽，都创建克隆（不从预览区域移除原始源）
      const sourceToDrop = cloneSourceForCanvas(draggedSource, dropIndex, true);

      if (sourceToDrop) {
        console.log('[鼠标拖拽] 创建克隆源:', sourceToDrop.id, '保留预览区域原始源');

        // 🎯 关键修复：直接更新 canvasSourceMap 和布局状态，
        // 而不是调用 handleDropToCanvas（handleDrop 内部会再次 cloneSourceForCanvas，导致重复添加）
        // 🎯 修复：使用对象展开创建新引用，确保 Vue 响应式触发
        canvasSourceMap.value = {
          ...canvasSourceMap.value,
          [dropIndex]: sourceToDrop.id
        };

        const layout = getCurrentLayoutValue();
        if (typeof assignSource === 'function') {
          assignSource(dropIndex, sourceToDrop.id);
          console.log(`[拖拽] ✅ 已保存到 layoutStates: 布局${layout} 槽位${dropIndex} -> ${sourceToDrop.id}`);
        }
        if (typeof saveLayoutMap === 'function') {
          saveLayoutMap();
          console.log(`[拖拽] ✅ 已保存布局状态到 localStorage`);
        }
      } else {
        console.error('[鼠标拖拽] 克隆源失败');
      }
    } else if (!draggedSource) {
      console.warn('[鼠标拖拽] 未找到有效的信号源数据');
    } else if (dropIndex === null) {
      console.warn('[鼠标拖拽] 未放置到有效区域');
    }

    // 结束拖拽状态
    mouseDragState.isDragging = false;
    mouseDragState.source = null;  // 🎯 关键修复：清除源引用，防止重复使用

    // 🎯 重置 isDraggingSource 状态，允许 VideoSection 和 FreeCanvas 处理拖拽事件
    isDraggingSource.value = null;
    dragOverIndex.value = null;
    currentSelectedSource.value = null;  // 🎯 清除当前选中源
  };

  /**
   * 🎯 触摸开始 - 触控设备拖拽起点
   */
  const onTouchStart = (event, source) => {
    // 阻止默认行为（防止滚动）
    event.preventDefault();
    event.stopPropagation();

    const touch = event.touches[0];
    console.log('[触摸拖拽] 开始拖拽:', source.name, source.type);

    // 🎯 需求8修复：暂停所有视频渲染以提升性能
    pauseAllVideosForDrag();

    // 设置拖拽状态
    mouseDragState.isDragging = true;
    mouseDragState.source = source;
    mouseDragState.startX = touch.clientX;
    mouseDragState.startY = touch.clientY;
    mouseDragState.isFromPreview = true;  // 🎯 标识从预览区域开始拖拽

    // 创建幽灵元素
    mouseDragState.ghostElement = createDragGhost(source, touch.clientX, touch.clientY);

    // 保存源对象引用
    currentSelectedSource.value = source;
    isDraggingSource.value = source.id;
    draggedSourceType.value = source.type;

    // 添加全局触摸事件监听
    document.addEventListener('touchmove', onTouchMove, { passive: false });
    document.addEventListener('touchend', onTouchEnd);
    document.addEventListener('touchcancel', onTouchEnd);
  };

  /**
   * 🎯 触摸移动 - 触控设备拖拽中
   */
  const onTouchMove = (event) => {
    if (!mouseDragState.isDragging) {return;}

    event.preventDefault();

    const touch = event.touches[0];

    // 更新幽灵元素位置
    if (mouseDragState.ghostElement) {
      mouseDragState.ghostElement.style.left = `${touch.clientX}px`;
      mouseDragState.ghostElement.style.top = `${touch.clientY}px`;
      mouseDragState.ghostElement.style.pointerEvents = 'none';
    }

    // 检测触摸点下方的元素
    const elementBelow = document.elementFromPoint(touch.clientX, touch.clientY);

    if (!elementBelow) {
      console.log('[触摸拖拽] 未检测到元素');
      return;
    }

    // 查找 video-item（现在画中画是独立的布局，不再需要检测 pip-inlay）
    // 🎯 修复：同时检测 .video-item 和 .cell-wrapper-mask（遮罩层）
    let videoItem = elementBelow.closest('.video-item');
    if (!videoItem) {
      const maskElement = elementBelow.closest('.cell-wrapper-mask');
      if (maskElement) {
        videoItem = maskElement.parentElement?.closest('.video-item');
      }
    }

    if (videoItem) {
      const index = parseInt(videoItem.dataset.index);
      if (!isNaN(index)) {
        dragOverIndex.value = index;
        console.log(`[触摸拖拽] 检测到画布 ${index}`);
      }
    } else {
      dragOverIndex.value = null;
    }
  };

  /**
   * 🎯 触摸结束 - 触控设备放置
   */
  const onTouchEnd = (event) => {
    if (!mouseDragState.isDragging) {return;}

    if (event) {
      event.preventDefault();
      event.stopPropagation();
    }

    console.log('[触摸拖拽] 放置，目标索引:', dragOverIndex.value);
    console.log('[触摸拖拽] currentSelectedSource:', currentSelectedSource.value);

    // 🎯 需求8修复：恢复所有视频渲染
    resumeAllVideosAfterDrag();

    // 移除幽灵元素
    if (mouseDragState.ghostElement) {
      mouseDragState.ghostElement.remove();
      mouseDragState.ghostElement = null;
    }

    // 移除全局事件监听
    document.removeEventListener('touchmove', onTouchMove);
    document.removeEventListener('touchend', onTouchEnd);
    document.removeEventListener('touchcancel', onTouchEnd);

    // 🎯 方案A：统一的拖拽信号源解析
    const draggedSource = resolveDraggedSource(null);
    if (!draggedSource) {
      console.warn('[触摸拖拽] 未找到有效的信号源数据');
      ElMessage.warning('拖拽数据无效，请重试');
      return;
    }

    // 🎯 自由布局优先：检测是否拖拽到 FreeCanvas
    const layout = getCurrentLayoutValue();
    if (layout === 18 || layout === 'free') {
      const touch = event.changedTouches?.[0];
      if (touch && dropToFreeCanvas(touch.clientX, touch.clientY, draggedSource)) {
        console.log('[触摸拖拽] ✅ 已放置到自由画布');
        mouseDragState.isDragging = false;
        mouseDragState.source = null;
        isDraggingSource.value = null;
        dragOverIndex.value = null;
        currentSelectedSource.value = null;
        return;
      }
    }

    // 处理放置逻辑
    if (dragOverIndex.value !== null) {
      console.log(`[触摸拖拽] 放置到索引 ${dragOverIndex.value}，源:`, draggedSource.name);

      // 🎯 关键修复：无论从哪里拖拽，都创建克隆（不从预览区域移除原始源）
      const sourceToDrop = cloneSourceForCanvas(draggedSource, dragOverIndex.value, true);

      if (sourceToDrop) {
        console.log('[触摸拖拽] 创建克隆源:', sourceToDrop.id, '保留预览区域原始源');

        // 🎯 关键修复：直接更新 canvasSourceMap 和布局状态，
        // 而不是调用 handleDropToCanvas（handleDrop 内部会再次 cloneSourceForCanvas，导致重复添加）
        // 🎯 修复：使用对象展开创建新引用，确保 Vue 响应式触发
        canvasSourceMap.value = {
          ...canvasSourceMap.value,
          [dragOverIndex.value]: sourceToDrop.id
        };

        const layout = getCurrentLayoutValue();
        if (typeof assignSource === 'function') {
          assignSource(dragOverIndex.value, sourceToDrop.id);
          console.log(`[拖拽] ✅ 已保存到 layoutStates: 布局${layout} 槽位${dragOverIndex.value} -> ${sourceToDrop.id}`);
        }
        if (typeof saveLayoutMap === 'function') {
          saveLayoutMap();
          console.log(`[拖拽] ✅ 已保存布局状态到 localStorage`);
        }
      } else {
        console.error('[触摸拖拽] 克隆源失败');
        ElMessage.error('克隆信号源失败');
      }
    } else {
      console.warn('[触摸拖拽] 未放置到有效区域', { dragOverIndex: dragOverIndex.value });
      ElMessage.warning('未放置到有效区域');
    }

    // 重置拖拽状态
    mouseDragState.isDragging = false;
    mouseDragState.source = null;
    mouseDragState.isFromPreview = false;  // 🎯 重置拖拽来源标志
    dragOverIndex.value = null;
    isDraggingSource.value = null;
    currentSelectedSource.value = null;  // 🎯 清除当前选中源
  };

  // 🎯 处理放置事件
  const handleDrop = (event, targetCanvasIndex) => {
    // 🎯 兼容标准 DOM 事件和自定义对象
    if (event && typeof event.preventDefault === 'function') {
      event.preventDefault();
    }

    console.log(`[鼠标拖拽] 放置，目标索引: ${targetCanvasIndex}`);
    console.log(`[鼠标拖拽] currentSelectedSource:`, currentSelectedSource.value);
    console.log(`[鼠标拖拽] mouseDragState.source:`, mouseDragState.source);

    // 解析拖拽的信号源
    const source = resolveDraggedSource(event, currentSelectedSource.value || mouseDragState.source);
    if (!source) {
      console.error('[鼠标拖拽] 无法解析信号源');
      return;
    }

    console.log(`[鼠标拖拽] 放置到索引 ${targetCanvasIndex}，源: ${source.name}`);

    // 🎯 关键修复：无论从哪里拖拽，都创建克隆（不从预览区域移除原始源）
    const clonedSource = cloneSourceForCanvas(source, targetCanvasIndex, true);

    if (!clonedSource) {
      console.error('[鼠标拖拽] 克隆源失败');
      return;
    }

    console.log(`[鼠标拖拽] 创建克隆源: ${clonedSource.id}，保留预览区域原始源`);

    // 🎯 关键修复：更新画布源映射，只存储 ID 字符串
    // 🎯 修复：使用对象展开创建新引用，确保 Vue 响应式触发
    canvasSourceMap.value = {
      ...canvasSourceMap.value,
      [targetCanvasIndex]: clonedSource.id
    };

    // 保存到布局状态
    const layout = getCurrentLayoutValue();
    if (typeof assignSource === 'function') {
      assignSource(targetCanvasIndex, clonedSource.id);
      console.log(`[拖拽] ✅ 已保存到 layoutStates: 布局${layout} 槽位${targetCanvasIndex} -> ${clonedSource.id}`);
    }

    // 通知布局管理器
    if (typeof saveLayoutMap === 'function') {
      saveLayoutMap();
      console.log(`[拖拽] ✅ 已保存布局状态到 localStorage，槽位${targetCanvasIndex} -> ${clonedSource.id}`);
    }

    // 重置拖拽状态
    dragOverIndex.value = null;
    isDraggingSource.value = false;
    mouseDragState.isDragging = false;
    mouseDragState.source = null;  // 🎯 关键修复：清除源引用，防止重复使用
    currentSelectedSource.value = null;  // 🎯 清除当前选中源

    // 隐藏ghost元素
    if (mouseDragState.ghostElement) {
      document.body.removeChild(mouseDragState.ghostElement);
      mouseDragState.ghostElement = null;
    }

    console.log(`[拖拽] canvasSourceMap 更新:`, canvasSourceMap.value);
    console.log(`[拖拽] 画布已重新渲染`);
  };

  // 🎯 为触摸拖拽添加的放置到画布函数（别名）
  const handleDropToCanvas = handleDrop;

  /**
   * 清理拖拽状态
   */
  const cleanupDragState = () => {
    dragOverIndex.value = null;
    isDraggingSource.value = null;
    currentSelectedSource.value = null;
    mouseDragState.isDragging = false;
    if (mouseDragState.ghostElement) {
      mouseDragState.ghostElement.remove();
      mouseDragState.ghostElement = null;
    }
    document.removeEventListener('mousemove', onMouseMove);
    document.removeEventListener('mouseup', onMouseUp);
  };

  // ============================================
  // 返回所有需要的响应式状态和方法
  // ============================================
  return {
    // 响应式状态
    dragOverIndex,
    isDraggingSource,
    currentSelectedSource,
    canvasSourceMap,
    videoPreviews,

    // 鼠标拖拽方法
    handleMouseDown,
    handleMouseMove,
    handleMouseUp,

    // 触摸拖拽方法
    onTouchStart,

    // 放置处理方法
    handleDrop,
    handleDropToCanvas,

    // 辅助方法
    setCurrentSelectedSource: (source) => {
      currentSelectedSource.value = source;
    },
    setVideoPreviews: (previews) => {
      videoPreviews.value = previews;
    },
    cleanupDragState,

    // 性能优化方法
    pauseVideoRendering,
    resumeVideoRendering,

    // 拖拽解析方法
    resolveDraggedSource,
    cloneSourceForCanvas
  };
}
