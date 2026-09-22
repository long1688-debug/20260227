import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import * as ElementPlusIconsVue from '@element-plus/icons-vue';
import zhCn from 'element-plus/dist/locale/zh-cn.mjs';
import App from './App.vue';
import router from './router';
// 🎯 注意：自定义样式必须在 Element Plus 样式之后引入，才能正确覆盖默认样式
import 'element-plus/dist/index.css';
// 🎯 深色主题覆盖样式 - 必须在 Element Plus 样式之后引入
import './styles/dark-theme-overrides.scss';
// 🎯 弹窗深色主题样式 - 必须在 Element Plus 样式之后引入
import './styles/dialog-dark-theme.scss';
import './styles/main.scss';

const app = createApp(App);
const pinia = createPinia();

// 🎯 添加全局错误捕获，防止未处理错误导致页面崩溃
window.addEventListener('unhandledrejection', (event) => {
  const reason = event.reason;
  const message = reason?._message || reason?.message || String(reason);

  // 🎯 关键修复：过滤 Tauri 回调 ID 丢失错误（页面重载时 Rust 异步操作仍在进行）
  if (message && (message.includes('callback id') || message.includes('Couldn\'t find callback'))) {
    // 静默处理，不影响正常使用
    return;
  }

  // 🎯 关键修复：过滤 flv.js 已知的 flushStashedSamples 空指针错误
  // 这是 flv.js 内部 Transmuxer 在播放器销毁/暂停时的已知缺陷，
  // 内部组件（remuxer）已被置为 null 但仍尝试刷新缓冲帧
  if (message && message.includes('flushStashedSamples')) {
    // 静默处理，不影响正常使用
    return;
  }

  console.error('[全局错误] 未处理的Promise拒绝:', reason);
  // 阻止默认的浏览器行为（如控制台错误）
  event.preventDefault();
});

window.addEventListener('error', (event) => {
  console.error('[全局错误] 运行时错误:', event.error);
  // 阻止错误冒泡，防止页面崩溃
  event.preventDefault();
});

app.use(pinia);
app.use(router);

// 暴露 router 实例到全局，供悬浮窗等独立 WebView 通过 eval 脚本导航
if (typeof window !== 'undefined') {
  window.__VUE_ROUTER__ = router;
}

app.use(ElementPlus, { locale: zhCn });

// 🎯 全局注册 Element Plus 图标
for (const [key, component] of Object.entries(ElementPlusIconsVue)) {
  app.component(key, component);
}

// 🎯 Vue级别错误处理
app.config.errorHandler = (err, instance, info) => {
  console.error('[Vue错误] 组件错误:', err);
  console.error('[Vue错误] 错误信息:', info);
  // 不抛出错误，防止应用崩溃
};

app.mount('#app');

// 🎯 启动后从统一配置（config/network.ini）更新服务器地址，不阻塞应用渲染
import('./services/apiService.js').then(({ initApiBaseUrl }) => {
  initApiBaseUrl().catch(() => {});
}).catch(() => {});
import('./stores/studentStore.js').then(({ initRemoteDesktopWsUrl }) => {
  initRemoteDesktopWsUrl().catch(() => {});
}).catch(() => {});

// 开发模式下自动打开 DevTools
if (import.meta.env.DEV) {
  // 过滤开发环境冗余日志
  const originalWarn = console.warn;
  console.warn = (...args) => {
    const msg = args[0];
    // 过滤 ElTag 的无效属性警告（高频重复）
    if (typeof msg === 'string' && msg.includes('Invalid prop') && msg.includes('ElTag')) {
      if (!window._elTagWarned) {
        window._elTagWarned = true;
        originalWarn.apply(console, args);
      }
      return;
    }
    // 过滤 el-radio label 属性弃用警告
    if (typeof msg === 'string' && msg.includes('el-radio') && msg.includes('label act as value')) {
      return;
    }
    originalWarn.apply(console, args);
  };

  import('@tauri-apps/api/webviewWindow').then(({ getCurrentWindow }) => {
    const currentWindow = getCurrentWindow();
    // 只在主窗口打开 DevTools，避免 desktop-overlay 等小窗口被 DevTools 覆盖
    if (currentWindow.label !== 'main') {
      console.log('[DevTools] 非主窗口(' + currentWindow.label + ')，跳过打开开发者工具');
      return;
    }
    setTimeout(() => {
      // 🎯 Tauri v2 兼容性：isDevToolsOpen 方法可能不存在，直接尝试打开
      if (typeof currentWindow.openDevTools === 'function') {
        try {
          // 尝试检查是否已打开（Tauri v2 中此方法可能不存在）
          if (typeof currentWindow.isDevToolsOpen === 'function') {
            currentWindow.isDevToolsOpen().then(isOpen => {
              if (!isOpen) {
                currentWindow.openDevTools();
              }
            }).catch(() => {
              // 如果检查失败，直接打开
              currentWindow.openDevTools();
            });
          } else {
            // Tauri v2 中 isDevToolsOpen 不存在，直接打开
            console.log('[DevTools] isDevToolsOpen 方法不可用，直接打开开发者工具');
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
