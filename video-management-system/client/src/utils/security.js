import crypto from 'crypto-js';

const MODULE_SECRET = 'video-management-secret-2026';

export function generateRequestSignature(method, url, body) {
  const timestamp = Date.now().toString();
  const data = `${method}${url}${timestamp}${JSON.stringify(body || {})}`;
  const signature = crypto.HmacSHA256(data, MODULE_SECRET).toString();
  return { signature, timestamp };
}

export function setupSecurityInterceptors(axiosInstance) {
  axiosInstance.interceptors.request.use(
    config => {
      const { signature, timestamp } = generateRequestSignature(
        config.method?.toUpperCase() || 'GET',
        config.url || '',
        config.data
      );

      config.headers['X-Request-Signature'] = signature;
      config.headers['X-Request-Timestamp'] = timestamp;

      const token = localStorage.getItem('token');
      if (token) {
        config.headers.Authorization = `Bearer ${token}`;
      }

      return config;
    },
    error => {
      return Promise.reject(error);
    }
  );
}

export function enableDevToolsProtection() {
  document.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    return false;
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'F12') {
      e.preventDefault();
      return false;
    }

    if (e.ctrlKey && e.shiftKey && ['I', 'J', 'C'].includes(e.key.toUpperCase())) {
      e.preventDefault();
      return false;
    }

    if (e.ctrlKey && e.key.toUpperCase() === 'U') {
      e.preventDefault();
      return false;
    }
  });

  setInterval(() => {
    const threshold = 160;
    const widthThreshold = window.outerWidth - window.innerWidth > threshold;
    const heightThreshold = window.outerHeight - window.innerHeight > threshold;

    if (widthThreshold || heightThreshold) {
      console.warn('%c⚠️ 检测到开发者工具', 'color: red; font-size: 20px; font-weight: bold;');
    }
  }, 1000);
}

export function obfuscateSensitiveData(data) {
  if (!data) return data;

  const sensitiveFields = ['password', 'token', 'secret', 'key', 'api_key'];
  const obfuscated = { ...data };

  for (const field of sensitiveFields) {
    if (obfuscated[field]) {
      obfuscated[field] = '***';
    }
  }

  return obfuscated;
}

export default {
  generateRequestSignature,
  setupSecurityInterceptors,
  enableDevToolsProtection,
  obfuscateSensitiveData
};
