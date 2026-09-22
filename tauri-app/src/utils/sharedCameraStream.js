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
 * 判断 MediaStream 是否可用（有活跃轨道）
 */
export function isSharedStreamUsable(stream) {
  if (!stream || typeof stream.getTracks !== 'function') {return false;}
  return stream.getTracks().some(track => track.readyState === 'live');
}

/**
 * 获取或创建一个共享摄像头流（引用计数 +1）
 * @param {string} deviceId - 摄像头设备 ID
 * @param {MediaTrackConstraints} [videoConstraints] - 自定义视频约束
 * @returns {Promise<MediaStream|null>}
 */
export async function acquireSharedCameraStream(deviceId, videoConstraints = null) {
  if (!deviceId) {return null;}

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

  // 获取新流
  const constraints = {
    video: videoConstraints || {
      deviceId: { exact: deviceId },
      width: { ideal: 1920, min: 640 },
      height: { ideal: 1080, min: 480 },
      frameRate: { ideal: 30 }
    },
    audio: false
  };

  try {
    const stream = await navigator.mediaDevices.getUserMedia(constraints);
    sharedCameraStreams.set(deviceId, { stream, count: 1 });
    console.log('[sharedCameraStream] acquired new stream', deviceId, 'count: 1');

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
    if (cached) {return cached.stream;} // 降级：返回旧缓存
    return null;
  }
}

/**
 * 释放共享摄像头流的引用（引用计数 -1）
 * 当引用计数归零时，停止所有轨道并清理
 * @param {string} deviceId
 */
export function releaseSharedCameraStream(deviceId) {
  if (!deviceId) {return;}
  const cached = sharedCameraStreams.get(deviceId);
  if (!cached) {return;}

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
  if (!stream || typeof stream.getTracks !== 'function') {return null;}
  try {
    const cloned = new MediaStream();
    stream.getTracks().forEach(track => cloned.addTrack(track.clone()));
    return cloned;
  } catch (err) {
    console.error('[sharedCameraStream] clone failed:', err);
    return stream; // 降级
  }
}
