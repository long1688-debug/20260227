/**
 * 播放器工厂 - 阶段4重构
 * 提供播放器可用性检测工具
 */

/**
 * 检测低延迟播放器是否可用（Tauri原生环境）
 */
export function isLowLatencyAvailable() {
  return typeof window !== 'undefined' && !!window.__TAURI__;
}
