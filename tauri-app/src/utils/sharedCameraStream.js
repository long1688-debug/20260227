/**
 * 全局共享摄像头流管理
 *
 * 解决问题：画布窗口（LocalCameraContent）和预览窗口（VideoPreview）
 * 打开同一个摄像头时，如果各自独立获取流，后获取的会失败（设备被占用），
 * 或导致性能问题（多个 getUserMedia 争抢同一设备）。
 *
 * 使用引用计数：所有使用者通过 acquire 获取流，通过 release 释放。
 * 当引用计数归零时，停止所有轨道并清理。
 */

const sharedCameraStreams = new Map();

/**
 * 本地摄像头默认采集约束
 *
 * 说明：不强制任何宽高比，只给出较高的理想分辨率，
 * 由设备返回它自身支持的最高分辨率。摄像头可能是 16:9 也可能是 4:3，
 * 显示层统一按视频真实尺寸做等比自适应，不做拉伸也不做裁切。
 */
const DEFAULT_VIDEO_CONSTRAINTS = {
  width: { ideal: 1920 },
  height: { ideal: 1080 },
  frameRate: { ideal: 30 }
};

/**
 * 构建本地摄像头视频约束（保留调用方约束，仅补齐默认项）
 * @param {MediaTrackConstraints} [baseConstraints] - 调用方原始约束
 * @returns {MediaTrackConstraints}
 */
export function buildLocalCameraVideoConstraints(baseConstraints = {}) {
  return {
    width: DEFAULT_VIDEO_CONSTRAINTS.width,
    height: DEFAULT_VIDEO_CONSTRAINTS.height,
    frameRate: DEFAULT_VIDEO_CONSTRAINTS.frameRate,
    ...baseConstraints
  };
}

/**
 * 读取流的真实采集尺寸（设备最终协商出的分辨率）
 * @param {MediaStream} stream
 * @returns {{ width: number, height: number, aspectRatio: number }}
 */
export function getActualVideoSize(stream) {
  const track = stream?.getVideoTracks?.()[0];
  const settings = track?.getSettings?.() || {};
  const width = settings.width || 0;
  const height = settings.height || 0;
  return {
    width,
    height,
    aspectRatio: width && height ? width / height : 0
  };
}

/**
 * 判断 MediaStream 是否可用（有活跃轨道）
 */
export function isSharedStreamUsable(stream) {
  if (!stream || typeof stream.getTracks !== 'function') { return false; }
  return stream.getTracks().some(track => track.readyState === 'live');
}

/**
 * 获取或创建一个共享摄像头流（引用计数 +1）
 * @param {string} deviceId - 摄像头设备 ID
 * @param {MediaTrackConstraints} [videoConstraints] - 自定义视频约束
 * @returns {Promise<MediaStream|null>}
 */
export async function acquireSharedCameraStream(deviceId, videoConstraints = null) {
  if (!deviceId) { return null; }

  const cached = sharedCameraStreams.get(deviceId);
  if (cached && isSharedStreamUsable(cached.stream)) {
    cached.count++;
    console.log('[sharedCameraStream] reuse stream', deviceId, 'count:', cached.count);
    return cached.stream;
  }

  // 清理已失效的缓存
  if (cached) {
    try { cached.stream.getTracks().forEach(t => t.stop()); } catch (e) { console.warn('[SharedCameraStream] 流停止失败:', e) }
    sharedCameraStreams.delete(deviceId);
  }

  // 获取新流（不强制宽高比，按设备真实支持的分辨率采集）
  const resolvedVideoConstraints = buildLocalCameraVideoConstraints(
    videoConstraints || { deviceId: { exact: deviceId } }
  );

  try {
    const stream = await navigator.mediaDevices.getUserMedia({ video: resolvedVideoConstraints, audio: false });
    sharedCameraStreams.set(deviceId, { stream, count: 1 });
    const actualSize = getActualVideoSize(stream);
    console.log(
      '[sharedCameraStream] acquired new stream', deviceId,
      'count: 1', `size: ${actualSize.width}x${actualSize.height}`
    );

    // 监听流结束事件，自动清理缓存
    stream.getVideoTracks().forEach(track => {
      track.addEventListener('ended', () => {
        console.log('[sharedCameraStream] track ended, auto-cleanup', deviceId);
        sharedCameraStreams.delete(deviceId);
      }, { once: true });
    });

    return stream;
  } catch (err) {
    console.error('[sharedCameraStream] failed to acquire stream for', deviceId, err);
    if (cached) { return cached.stream; } // 降级：返回旧缓存
    return null;
  }
}

/**
 * 只读查看已缓存的共享摄像头流（不改变引用计数）
 * 用于「信号源属性」等只读场景读取设备实际协商出的分辨率/帧率
 * @param {string} deviceId - 摄像头设备 ID
 * @returns {MediaStream|null}
 */
export function peekSharedCameraStream(deviceId) {
  if (!deviceId) { return null; }
  const cached = sharedCameraStreams.get(deviceId);
  if (!cached || !isSharedStreamUsable(cached.stream)) { return null; }
  return cached.stream;
}

/**
 * 释放共享摄像头流的引用（引用计数 -1）
 * 当引用计数归零时，停止所有轨道并清理
 * @param {string} deviceId
 */
export function releaseSharedCameraStream(deviceId) {
  if (!deviceId) { return; }
  const cached = sharedCameraStreams.get(deviceId);
  if (!cached) { return; }

  cached.count--;
  console.log('[sharedCameraStream] release stream', deviceId, 'count:', cached.count);

  if (cached.count <= 0) {
    try { cached.stream.getTracks().forEach(t => t.stop()); } catch (e) { console.warn('[SharedCameraStream] 流停止失败:', e) }
    sharedCameraStreams.delete(deviceId);
    console.log('[sharedCameraStream] fully released stream', deviceId);
  }
}

/**
 * 克隆 MediaStream（创建独立轨道副本）
 * @param {MediaStream} stream
 * @returns {MediaStream|null}
 */
export function cloneMediaStream(stream) {
  if (!stream || typeof stream.getTracks !== 'function') { return null; }
  try {
    const cloned = new MediaStream();
    stream.getTracks().forEach(track => cloned.addTrack(track.clone()));
    return cloned;
  } catch (err) {
    console.error('[sharedCameraStream] clone failed:', err);
    return stream; // 降级
  }
}
