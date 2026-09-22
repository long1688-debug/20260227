/**
 * 网络配置统一加载工具（前端）
 *
 * 优先通过 Tauri invoke 从 Rust 侧读取 config/network.ini；
 * 浏览器开发模式下降级使用默认值（与 INI 默认值保持一致）。
 *
 * 优先级：环境变量 > INI 配置文件 > 硬编码默认值
 */

let cachedConfig = null;
let loadPromise = null;

// 与 config/network.ini 默认值一致的硬编码兜底
const DEFAULT_CONFIG = {
  host_ip: '127.0.0.1',
  hostname: '127.0.0.1',
  mode: 'prod',
  server: { http_port: 8080, https_port: 8443, ws_port: 8082, public_host: '127.0.0.1' },
  license: { port: 8083, public_host: '127.0.0.1' },
  zlmediakit: { http_port: 801, rtmp_port: 1935, rtsp_port: 554, api_secret: '', host: '127.0.0.1' },
  frontend: { vite_port: 5182, vite_host: '127.0.0.1' },
  teacher: { public_host: '127.0.0.1' },
  tcp_mjpeg: { port_range_start: 19000, port_range_end: 19099, ip_strategy: 'auto' },
  low_latency_player: { http_port: 18200, host: '127.0.0.1' },
  inference: { port: 8000, host: '127.0.0.1' },
  ollama: { host: '127.0.0.1' }
};

function deepMerge(base, override) {
  if (!override) { return base; }
  const result = { ...base };
  for (const key of Object.keys(override)) {
    const baseVal = base[key];
    const overrideVal = override[key];
    if (baseVal && typeof baseVal === 'object' && !Array.isArray(baseVal) &&
        overrideVal && typeof overrideVal === 'object' && !Array.isArray(overrideVal)) {
      result[key] = deepMerge(baseVal, overrideVal);
    } else if (overrideVal !== undefined && overrideVal !== null && overrideVal !== '') {
      result[key] = overrideVal;
    }
  }
  return result;
}

async function loadFromTauri() {
  try {
    const core = await import('@tauri-apps/api/core');
    const config = await core.invoke('get_network_config');
    if (config && typeof config === 'object') {
      return config;
    }
  } catch (e) {
    console.warn('[networkConfig] Tauri 获取配置失败，使用默认配置:', e.message);
  }
  return null;
}

/**
 * 获取网络配置（带缓存，并发安全）
 * @returns {Promise<object>} 网络配置对象
 */
export async function getNetworkConfig() {
  if (cachedConfig) { return cachedConfig; }
  if (loadPromise) { return loadPromise; }

  loadPromise = (async () => {
    const tauriConfig = await loadFromTauri();
    const config = deepMerge(DEFAULT_CONFIG, tauriConfig || {});
    // 浏览器模式兜底：用 window.location 推断服务器地址
    if (!tauriConfig && typeof window !== 'undefined' && window.location?.hostname) {
      const host = window.location.hostname;
      if (host && host !== 'localhost' && host !== '127.0.0.1') {
        config.host_ip = host;
        config.hostname = host;
        config.server.public_host = host;
        config.license.public_host = host;
        config.teacher.public_host = host;
      }
    }
    cachedConfig = config;
    return config;
  })();

  try {
    return await loadPromise;
  } finally {
    loadPromise = null;
  }
}

/**
 * 强制刷新配置（本地缓存置空后重新加载）
 */
export async function refreshNetworkConfig() {
  cachedConfig = null;
  await getNetworkConfig();
}

/**
 * 获取对外服务 IP
 * @param {'server'|'license'|'teacher'|string} service 服务名
 */
export async function getPublicHost(service = 'server') {
  const config = await getNetworkConfig();
  switch (service) {
    case 'server': return config.server.public_host;
    case 'license': return config.license.public_host;
    case 'teacher': return config.teacher.public_host;
    default: return config.host_ip;
  }
}

/**
 * 获取服务完整 URL
 * @param {'server'|'server-https'|'license'|'zlmediakit'|'websocket'|string} service 服务名
 * @param {string} protocol 协议（http/https/ws），websocket 固定 ws
 */
export async function getServiceUrl(service = 'server', protocol = 'http') {
  const config = await getNetworkConfig();
  switch (service) {
    case 'server': return `${protocol}://${config.server.public_host}:${config.server.http_port}`;
    case 'server-https': return `https://${config.server.public_host}:${config.server.https_port}`;
    case 'license': return `${protocol}://${config.license.public_host}:${config.license.port}`;
    case 'zlmediakit': return `${protocol}://${config.zlmediakit.host}:${config.zlmediakit.http_port}`;
    case 'websocket': return `ws://${config.server.public_host}:${config.server.ws_port}`;
    default: return `${protocol}://${config.host_ip}`;
  }
}

export function clearNetworkConfigCache() {
  cachedConfig = null;
}