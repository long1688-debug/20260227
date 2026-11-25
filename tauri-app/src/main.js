import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import zhCn from 'element-plus/dist/locale/zh-cn.mjs';
import App from './App.vue';
import router from './router';
import 'element-plus/dist/index.css';
import './styles/dark-theme-overrides.scss';
import './styles/dialog-dark-theme.scss';
import './styles/main.scss';

const app = createApp(App);
const pinia = createPinia();

window.addEventListener('unhandledrejection', (event) => {
  const reason = event.reason;
  const message = reason?._message || reason?.message || String(reason);

  if (message && (message.includes('callback id') || message.includes('Couldn\'t find callback'))) {
    return;
  }

  if (message && message.includes('flushStashedSamples')) {
    return;
  }

  console.error('[全局错误] 未处理的Promise拒绝:', reason);
  event.preventDefault();
});

window.addEventListener('error', (event) => {
  console.error('[全局错误] 运行时错误:', event.error);
  event.preventDefault();
});

app.use(pinia);
app.use(router);

if (typeof window !== 'undefined') {
  window.__VUE_ROUTER__ = router;
}

app.use(ElementPlus, { locale: zhCn });

app.config.errorHandler = (err, instance, info) => {
  console.error('[Vue错误] 组件错误:', err);
  console.error('[Vue错误] 错误信息:', info);
};

app.mount('#app');

import('@element-plus/icons-vue').then(({ default: icons }) => {
  for (const [key, component] of Object.entries(icons)) {
    app.component(key, component);
  }
}).catch(() => { });

import('./services/apiService.js').then(({ initApiBaseUrl }) => {
  initApiBaseUrl().catch(() => { });
}).catch(() => { });
import('./stores/studentStore.js').then(({ initRemoteDesktopWsUrl }) => {
  initRemoteDesktopWsUrl().catch(() => { });
}).catch(() => { });

if (import.meta.env.DEV) {
  const originalWarn = console.warn;
  console.warn = (...args) => {
    const msg = args[0];
    if (typeof msg === 'string' && msg.includes('Invalid prop') && msg.includes('ElTag')) {
      if (!window._elTagWarned) {
        window._elTagWarned = true;
        originalWarn.apply(console, args);
      }
      return;
    }
    if (typeof msg === 'string' && msg.includes('el-radio') && msg.includes('label act as value')) {
      return;
    }
    originalWarn.apply(console, args);
  };

  import('@tauri-apps/api/webviewWindow').then(({ getCurrentWindow }) => {
    const currentWindow = getCurrentWindow();
    if (currentWindow.label !== 'main') {
      console.log('[DevTools] 非主窗口(' + currentWindow.label + ')，跳过打开开发者工具');
      return;
    }
    setTimeout(() => {
      if (typeof currentWindow.openDevTools === 'function') {
        try {
          if (typeof currentWindow.isDevToolsOpen === 'function') {
            currentWindow.isDevToolsOpen().then(isOpen => {
              if (!isOpen) {
                currentWindow.openDevTools();
              }
            }).catch(() => {
              currentWindow.openDevTools();
            });
          } else {
            currentWindow.openDevTools();
          }
        } catch (error) {
          console.warn('[DevTools] 打开开发者工具失败:', error);
        }
      }
    }, 1500);
  }).catch(() => {
    console.log('[DevTools] 非 Tauri 环境，跳过打开开发者工具');
  });
}
