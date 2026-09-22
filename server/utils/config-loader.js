/**
 * 全局网络配置加载工具
 * 支持优先级：环境变量 > config/network.ini > 硬编码默认值
 */

const fs = require('fs');
const path = require('path');
const os = require('os');

const CONFIG_PATH = path.join(__dirname, '..', '..', 'config', 'network.ini');
let cachedConfig = null;

/**
 * 解析 INI 文件内容
 */
function parseIni(content) {
  const result = {};
  let currentSection = null;

  content.split(/\r?\n/).forEach(line => {
    line = line.trim();
    if (!line || line.startsWith(';')) return;

    if (line.startsWith('[') && line.endsWith(']')) {
      currentSection = line.slice(1, -1);
      result[currentSection] = {};
    } else if (currentSection) {
      const eqIndex = line.indexOf('=');
      if (eqIndex > 0) {
        const key = line.slice(0, eqIndex).trim();
        const value = line.slice(eqIndex + 1).trim();
        result[currentSection][key] = value;
      }
    }
  });

  return result;
}

/**
 * 获取本机局域网 IPv4 地址（与 server.js 逻辑对齐）
 */
function getLocalIP() {
  const interfaces = os.networkInterfaces();

  const wirelessKeywords = ['wi-fi', 'wifi', 'wireless', 'wlan', '802.11'];
  const virtualKeywords = ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap', 'vethernet', 'default switch', 'hyperv', 'nat'];
  const skipSubnets = ['169.254.', '172.17.', '172.18.', '172.19.', '172.20.', '172.21.', '172.22.', '172.23.', '172.24.', '172.25.', '172.26.', '172.27.', '172.28.', '172.29.', '172.30.', '172.31.'];

  const candidates = [];

  for (const name of Object.keys(interfaces)) {
    const lowerName = name.toLowerCase();
    const isVirtual = virtualKeywords.some(k => lowerName.includes(k));

    for (const iface of interfaces[name]) {
      if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
        const isSkipSubnet = skipSubnets.some(s => iface.address.startsWith(s));
        const isWireless = wirelessKeywords.some(k => lowerName.includes(k));

        if (!isVirtual && !isSkipSubnet) {
          candidates.push({
            name,
            address: iface.address,
            isWireless,
            priority: isWireless ? 100 : 50
          });
        }
      }
    }
  }

  candidates.sort((a, b) => b.priority - a.priority);
  if (candidates.length > 0) {
    return candidates[0].address;
  }

  // 兜底
  for (const name of Object.keys(interfaces)) {
    for (const iface of interfaces[name]) {
      if (iface.family === 'IPv4' && !iface.internal && !iface.address.startsWith('127.')) {
        return iface.address;
      }
    }
  }

  return '127.0.0.1';
}

/**
 * 读取配置文件
 */
function loadConfig() {
  if (cachedConfig) return cachedConfig;

  try {
    const content = fs.readFileSync(CONFIG_PATH, 'utf-8');
    const iniConfig = parseIni(content);

    // 合并配置：环境变量 > INI > 默认值
    cachedConfig = {
      // 通用配置
      host_ip: process.env.HOST_IP || iniConfig.general?.host_ip || 'auto',
      hostname: process.env.HOSTNAME || iniConfig.general?.hostname || '',
      mode: process.env.MODE || iniConfig.general?.mode || 'prod',

      // 服务器配置
      server: {
        http_port: parseInt(process.env.SERVER_PORT || iniConfig.server?.http_port || '8080'),
        https_port: parseInt(process.env.SERVER_HTTPS_PORT || iniConfig.server?.https_port || '8443'),
        ws_port: parseInt(process.env.WS_PORT || iniConfig.server?.ws_port || '8082'),
        public_host: process.env.SERVER_PUBLIC_HOST || iniConfig.server?.public_host || 'auto',
      },

      // 许可证服务
      license: {
        port: parseInt(process.env.LICENSE_PORT || iniConfig.license?.port || '8083'),
        public_host: process.env.LICENSE_PUBLIC_HOST || iniConfig.license?.public_host || 'auto',
      },

      // ZLMediaKit
      zlmediakit: {
        http_port: parseInt(process.env.ZLM_HTTP_PORT || iniConfig.zlmediakit?.http_port || '801'),
        rtmp_port: parseInt(process.env.ZLM_RTMP_PORT || iniConfig.zlmediakit?.rtmp_port || '1935'),
        rtsp_port: parseInt(process.env.ZLM_RTSP_PORT || iniConfig.zlmediakit?.rtsp_port || '554'),
        api_secret: process.env.ZLM_SECRET || iniConfig.zlmediakit?.api_secret || '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3',
        host: process.env.ZLM_HOST || iniConfig.zlmediakit?.host || '127.0.0.1',
      },

      // 前端开发服务器
      frontend: {
        vite_port: parseInt(process.env.VITE_PORT || iniConfig.frontend?.vite_port || '5182'),
        vite_host: process.env.VITE_HOST || iniConfig.frontend?.vite_host || '127.0.0.1',
      },

      // 教师端
      teacher: {
        public_host: process.env.TEACHER_PUBLIC_HOST || iniConfig.teacher?.public_host || 'auto',
      },

      // TCP MJPEG 直播
      tcp_mjpeg: {
        port_range_start: parseInt(process.env.TCP_MJPEG_PORT_START || iniConfig.tcp_mjpeg?.port_range_start || '19000'),
        port_range_end: parseInt(process.env.TCP_MJPEG_PORT_END || iniConfig.tcp_mjpeg?.port_range_end || '19099'),
        ip_strategy: process.env.TCP_MJPEG_IP_STRATEGY || iniConfig.tcp_mjpeg?.ip_strategy || 'auto',
      },

      // 低延迟播放器
      low_latency_player: {
        http_port: parseInt(process.env.LLP_HTTP_PORT || iniConfig.low_latency_player?.http_port || '18200'),
        host: process.env.LLP_HOST || iniConfig.low_latency_player?.host || '127.0.0.1',
      },

      // Python 推理服务
      inference: {
        port: parseInt(process.env.INFERENCE_PORT || iniConfig.inference?.port || '8000'),
        host: process.env.INFERENCE_HOST || iniConfig.inference?.host || '127.0.0.1',
      },

      // Ollama
      ollama: {
        host: process.env.OLLAMA_HOST || iniConfig.ollama?.host || '127.0.0.1',
      },

      // 过滤器配置
      filter: {
        virtual_keywords: (iniConfig.filter?.virtual_keywords || 'vmware,virtual,docker,hyper-v,vbox,loopback,tun,tap,vethernet,default switch,hyperv,nat').split(','),
        skip_subnets: (iniConfig.filter?.skip_subnets || '169.254.,172.17.,172.18.,172.19.,172.20.,172.21.,172.22.,172.23.,172.24.,172.25.,172.26.,172.27.,172.28.,172.29.,172.30.,172.31.').split(','),
        wireless_keywords: (iniConfig.filter?.wireless_keywords || 'wi-fi,wifi,wireless,wlan,802.11').split(','),
      },
    };

    // 解析 auto 为实际 IP
    if (cachedConfig.host_ip === 'auto' || !cachedConfig.host_ip) {
      cachedConfig.host_ip = getLocalIP();
    }

    // 解析各服务的 public_host
    if (cachedConfig.server.public_host === 'auto') {
      cachedConfig.server.public_host = cachedConfig.host_ip;
    }
    if (cachedConfig.license.public_host === 'auto') {
      cachedConfig.license.public_host = cachedConfig.host_ip;
    }
    if (cachedConfig.teacher.public_host === 'auto') {
      cachedConfig.teacher.public_host = cachedConfig.host_ip;
    }

    // 如果没有设置 hostname，使用 host_ip
    if (!cachedConfig.hostname) {
      cachedConfig.hostname = cachedConfig.host_ip;
    }

    return cachedConfig;
  } catch (error) {
    console.error('[ConfigLoader] 加载配置文件失败:', error.message);
    console.log('[ConfigLoader] 使用默认配置');

    // 返回默认配置
    const defaultIP = getLocalIP();
    cachedConfig = {
      host_ip: defaultIP,
      hostname: defaultIP,
      mode: 'prod',
      server: { http_port: 8080, https_port: 8443, ws_port: 8082, public_host: defaultIP },
      license: { port: 8083, public_host: defaultIP },
      zlmediakit: { http_port: 801, rtmp_port: 1935, rtsp_port: 554, api_secret: '8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3', host: '127.0.0.1' },
      frontend: { vite_port: 5182, vite_host: '127.0.0.1' },
      teacher: { public_host: defaultIP },
      tcp_mjpeg: { port_range_start: 19000, port_range_end: 19099, ip_strategy: 'auto' },
      low_latency_player: { http_port: 18200, host: '127.0.0.1' },
      inference: { port: 8000, host: '127.0.0.1' },
      ollama: { host: '127.0.0.1' },
      filter: {
        virtual_keywords: ['vmware', 'virtual', 'docker', 'hyper-v', 'vbox', 'loopback', 'tun', 'tap', 'vethernet', 'default switch', 'hyperv', 'nat'],
        skip_subnets: ['169.254.', '172.17.', '172.18.', '172.19.', '172.20.', '172.21.', '172.22.', '172.23.', '172.24.', '172.25.', '172.26.', '172.27.', '172.28.', '172.29.', '172.30.', '172.31.'],
        wireless_keywords: ['wi-fi', 'wifi', 'wireless', 'wlan', '802.11'],
      },
    };
    return cachedConfig;
  }
}

/**
 * 获取对外服务地址（用于手机/接收端连接）
 */
function getPublicHost(service) {
  const config = loadConfig();

  switch (service) {
    case 'server':
      return config.server.public_host;
    case 'license':
      return config.license.public_host;
    case 'teacher':
      return config.teacher.public_host;
    default:
      return config.host_ip;
  }
}

/**
 * 获取服务 URL
 */
function getServiceUrl(service, protocol = 'http') {
  const config = loadConfig();

  switch (service) {
    case 'server':
      return `${protocol}://${config.server.public_host}:${config.server.http_port}`;
    case 'server-https':
      return `https://${config.server.public_host}:${config.server.https_port}`;
    case 'license':
      return `${protocol}://${config.license.public_host}:${config.license.port}`;
    case 'zlmediakit':
      return `${protocol}://${config.zlmediakit.host}:${config.zlmediakit.http_port}`;
    case 'zlmediakit-api':
      return `${protocol}://${config.zlmediakit.host}:${config.zlmediakit.http_port}/index/api`;
    case 'vite':
      return `${protocol}://${config.frontend.vite_host}:${config.frontend.vite_port}`;
    case 'websocket':
      return `ws://${config.server.public_host}:${config.server.ws_port}`;
    case 'tcp-mjpeg':
      return `http://${config.teacher.public_host}`; // 端口动态分配
    default:
      return `${protocol}://${config.host_ip}`;
  }
}

/**
 * 清除配置缓存（配置文件修改后调用）
 */
function clearCache() {
  cachedConfig = null;
}

/**
 * 获取当前模式
 */
function getMode() {
  return loadConfig().mode;
}

/**
 * 是否是生产模式
 */
function isProd() {
  return getMode() === 'prod';
}

/**
 * 是否是开发模式
 */
function isDev() {
  return getMode() === 'dev';
}

module.exports = {
  loadConfig,
  getPublicHost,
  getServiceUrl,
  getLocalIP,
  clearCache,
  getMode,
  isProd,
  isDev,
};
