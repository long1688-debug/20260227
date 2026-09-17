// 前端安全保护脚本
// 防止开发者工具调试和代码分析

(function () {
  'use strict';

  // 防止开发者工具调试
  const preventDebugging = () => {
    // 检测开发者工具
    const detectDevTools = () => {
      const threshold = 160;
      const widthThreshold = window.outerWidth - window.innerWidth > threshold;
      const heightThreshold = window.outerHeight - window.innerHeight > threshold;

      if (widthThreshold || heightThreshold) {
        console.warn('检测到开发者工具，部分功能可能受限');
        return true;
      }
      return false;
    };

    // 禁用右键菜单
    document.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      return false;
    });

    // 禁用特定快捷键
    document.addEventListener('keydown', (e) => {
      // F12
      if (e.key === 'F12') {
        e.preventDefault();
        return false;
      }

      // Ctrl+Shift+I / Ctrl+Shift+J / Ctrl+Shift+C
      if (e.ctrlKey && e.shiftKey && ['I', 'J', 'C'].includes(e.key.toUpperCase())) {
        e.preventDefault();
        return false;
      }

      // Ctrl+U (查看源代码)
      if (e.ctrlKey && e.key.toUpperCase() === 'U') {
        e.preventDefault();
        return false;
      }
    });

    // 定时检测开发者工具
    setInterval(() => {
      detectDevTools();
    }, 1000);
  };

  // 代码混淆保护
  const obfuscateCode = () => {
    // 检测代码是否被反编译
    const checkIntegrity = () => {
      const originalCode = `(${obfuscateCode.toString()})()`;
      const currentCode = document.currentScript?.textContent;

      if (currentCode && currentCode !== originalCode) {
        console.warn('代码完整性验证失败');
      }
    };

    checkIntegrity();
  };

  // 请求签名生成
  const generateRequestSignature = (method, url, body) => {
    const timestamp = Date.now().toString();
    const data = `${method}${url}${timestamp}${JSON.stringify(body || {})}`;

    // 简单的哈希实现（实际应使用更安全的算法）
    let hash = 0;
    for (let i = 0; i < data.length; i++) {
      const char = data.charCodeAt(i);
      hash = ((hash << 5) - hash) + char;
      hash = hash & hash;
    }

    return {
      signature: hash.toString(16),
      timestamp
    };
  };

  // 全局配置
  window.SECURITY_CONFIG = {
    enableDevToolsProtection: true,
    enableCodeObfuscation: true,
    enableRequestSigning: true,
    generateRequestSignature
  };

  // 初始化安全保护
  const initSecurity = () => {
    if (window.SECURITY_CONFIG.enableDevToolsProtection) {
      preventDebugging();
    }

    if (window.SECURITY_CONFIG.enableCodeObfuscation) {
      obfuscateCode();
    }
  };

  // 页面加载完成后初始化
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initSecurity);
  } else {
    initSecurity();
  }

  // 导出到全局
  window.generateRequestSignature = generateRequestSignature;
})();
