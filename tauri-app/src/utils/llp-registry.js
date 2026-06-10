/**
 * 全局 LowLatencyPlayer 注册表
 *
 * 解决问题：预览栏和画布各自创建独立的 LowLatencyPlayer 实例，
 * 导致同一摄像头有两个 RTSP 连接、两套 GStreamer 解码管道，互相干扰。
 *
 * 设计思路：
 *   1. 预览栏创建播放器时，注册到全局注册表（key = 原始 sourceId）
 *   2. 用户拖拽到画布时，画布通过 originalStreamId 查找预览栏的播放器
 *   3. 画布停止预览播放器（释放 RTSP 连接 + GStreamer 管道）
 *   4. 画布以高分辨率创建新播放器，接管播放
 *
 * 这样同一时刻只有一个 LowLatencyPlayer 实例连接同一个摄像头。
 */

const _registry = new Map(); // sourceId → { player, canvas, sourceId }

/**
 * 注册一个 LowLatencyPlayer 实例
 * @param {string} sourceId - 信号源 ID
 * @param {object} entry - { player: LowLatencyPlayer, canvas: HTMLCanvasElement }
 */
export function registerLLPPlayer(sourceId, entry) {
  if (!sourceId) return;
  _registry.set(sourceId, { ...entry, sourceId });
  console.log(`[LLP-Registry] 注册播放器: ${sourceId} (当前注册数: ${_registry.size})`);
}

/**
 * 注销并销毁一个 LowLatencyPlayer 实例
 * @param {string} sourceId - 信号源 ID
 */
export async function unregisterLLPPlayer(sourceId) {
  const entry = _registry.get(sourceId);
  if (!entry) return;

  _registry.delete(sourceId);
  console.log(`[LLP-Registry] 注销播放器: ${sourceId}`);

  if (entry.player) {
    try {
      await entry.player.destroy();
      console.log(`[LLP-Registry] 播放器已销毁: ${sourceId}`);
    } catch (e) {
      console.warn(`[LLP-Registry] 销毁播放器失败: ${sourceId}`, e);
    }
  }
}

/**
 * 查找已注册的播放器
 * @param {string} sourceId - 信号源 ID
 * @returns {object|undefined} - { player, canvas, sourceId }
 */
export function getLLPPlayer(sourceId) {
  return _registry.get(sourceId);
}

/**
 * 停止指定 sourceId 的播放器（不注销注册）
 * @param {string} sourceId - 信号源 ID
 */
export async function stopLLPPlayer(sourceId) {
  const entry = _registry.get(sourceId);
  if (!entry?.player) return;

  console.log(`[LLP-Registry] 停止播放器: ${sourceId}`);
  try {
    await entry.player.destroy();
  } catch (e) {
    console.warn(`[LLP-Registry] 停止播放器失败: ${sourceId}`, e);
  }
  _registry.delete(sourceId);
}

/**
 * 从注册表中移除（不销毁播放器）
 * 用于本地清理已销毁的播放器引用
 * @param {string} sourceId - 信号源 ID
 */
export function removeFromRegistry(sourceId) {
  if (_registry.has(sourceId)) {
    _registry.delete(sourceId);
    console.log(`[LLP-Registry] 已从注册表移除: ${sourceId}`);
  }
}

/**
 * 获取所有已注册的播放器
 * @returns {Map}
 */
export function getAllLLPPlayers() {
  return new Map(_registry);
}

/**
 * 销毁所有已注册的播放器（组件卸载时调用）
 */
export async function destroyAllLLPPlayers() {
  console.log(`[LLP-Registry] 销毁所有播放器 (${_registry.size} 个)`);
  const ids = [..._registry.keys()];
  for (const id of ids) {
    await stopLLPPlayer(id);
  }
}
