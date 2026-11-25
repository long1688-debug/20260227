<template>
  <div
    id="app"
    class="app"
  >
    <!-- 启动加载动画（Vue 挂载前由 HTML 原生显示，挂载后由 appReady 控制） -->
    <div
      v-if="!appReady"
      class="startup-loading"
    >
      <div class="loading-content">
        <div class="logo">实训教学系统</div>
        <div class="spinner" />
        <div class="hint">正在加载...</div>
      </div>
    </div>

    <!-- 加载状态指示器（仅 Tauri 模式下显示后端等待状态） -->
    <div
      v-if="backendLoading"
      class="backend-loading"
    >
      <div class="loading-content">
        <div class="spinner" />
        <p>正在启动后端服务...</p>
      </div>
    </div>

    <!-- 主路由视图 -->
    <router-view />

    <!-- 安卓「摄像直播 / 桌面投屏」全屏回显 -->
    <MobileCastOverlay />
  </div>
</template>

<script setup>
import { ref, onMounted } from 'vue';
import MobileCastOverlay from '@/components/MobileCastOverlay.vue';
import {
  initDeviceDetection,
  setupBreakpointListener,
  getDeviceInfo,
  DeviceType
} from '@/utils/device';
import { useRoleStore } from '@/stores/roleStore';

const backendLoading = ref(false);
// 悬浮工具栏 / 桌面批注等辅助窗口不显示主应用的启动加载层，
// 否则 150x150 的透明工具栏窗口会被这层不透明遮罩盖住，看起来像"没有显示"
const isAuxWindow = /#\/(toolbar|desktop-overlay)/.test(window.location.hash);
const appReady = ref(isAuxWindow);

onMounted(async () => {
  console.log('App mounted');

  // 初始化角色状态（从 Rust 后端获取当前角色）
  const roleStore = useRoleStore();
  await roleStore.initFromBackend();

  // 初始化设备检测（必须在应用挂载前完成）
  initDeviceDetection();
  setupBreakpointListener();

  // 获取设备信息并暴露到全局
  const deviceInfo = getDeviceInfo();
  window.__DEVICE_INFO__ = deviceInfo;
  console.log('[DeviceInfo] 设备信息:', deviceInfo);

  // 根据设备类型设置不同的应用行为
  setupDeviceSpecificBehavior(deviceInfo);

  // Tauri 环境检测与初始化
  if (window.__TAURI__) {
    console.log('Running in Tauri environment');
    window.__RUNTIME_ENV__ = 'tauri';

    // 初始化 Tauri 增强功能
    await initTauriFeatures();
  } else {
    console.log('Running in browser environment');
    window.__RUNTIME_ENV__ = 'browser';
  }

  // 应用加载完成，隐藏启动加载动画
  appReady.value = true;
});

/**
 * 根据设备类型设置特定行为
 */
function setupDeviceSpecificBehavior(deviceInfo) {
  switch (deviceInfo.deviceType) {
    case DeviceType.WINDOWS_TABLET:
      console.log('[Device] Windows 平板模式 - 启用触控优化');
      setupTouchOptimizations();
      break;
    case DeviceType.ANDROID_TABLET:
      console.log('[Device] Android 平板模式 - 启用触控优化和Material Design风格');
      setupTouchOptimizations();
      setupMaterialDesignStyles();
      break;
    case DeviceType.LINUX_UOS:
      console.log('[Device] UOS 系统 - 启用信创系统优化');
      setupXinchuangOptimizations();
      break;
    case DeviceType.LINUX_KYLIN:
      console.log('[Device] 麒麟系统 - 启用信创系统优化');
      setupXinchuangOptimizations();
      break;
    default:
      console.log('[Device] 桌面模式');
  }
}

/**
 * 设置触控优化
 */
function setupTouchOptimizations() {
  // 添加触控优化类
  document.documentElement.classList.add('touch-optimized');

  // 设置触摸动作支持
  document.documentElement.style.touchAction = 'manipulation';

  // 增加按钮点击区域
  document.documentElement.style.setProperty('--button-min-width', '48px');
  document.documentElement.style.setProperty('--button-min-height', '48px');
}

/**
 * 设置 Material Design 风格
 */
function setupMaterialDesignStyles() {
  document.documentElement.classList.add('material-design');
}

/**
 * 设置信创系统优化
 */
function setupXinchuangOptimizations() {
  document.documentElement.classList.add('xinchuang-optimized');

  // 信创系统字体优化
  document.documentElement.style.fontFamily = 'Noto Sans SC, Microsoft YaHei, sans-serif';
}

/**
 * Tauri 特有功能初始化
 */
async function initTauriFeatures() {
  try {
    // 获取应用信息
    try {
      const appModule = await import('@tauri-apps/api/app');
      const name = await appModule.getName();
      const version = await appModule.getVersion();
      window.__APP_INFO__ = { name, version };
      console.log(`[App] 应用: ${name} v${version}`);
    } catch (e) { console.warn('[App] 应用信息获取失败（可忽略）:', e) }

    // 检测是否为 desktop-overlay 窗口并自动导航到桌面批注路由
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      const win = getCurrentWindow();
      const label = win.label;
      console.log(`[App] 当前窗口标签: ${label}`);
      if (label === 'desktop-overlay') {
        console.log('[App] 检测到桌面悬浮窗，自动导航到 /desktop-overlay');
        // 延迟导航确保 Vue Router 已挂载
        setTimeout(() => {
          const router = window.__VUE_ROUTER__;
          if (router && typeof router.push === 'function') {
            router.push('/desktop-overlay').catch(err => {
              console.warn('[App] Vue Router 导航失败:', err);
              window.location.hash = '#/desktop-overlay';
            });
          } else {
            window.location.hash = '#/desktop-overlay';
          }
        }, 100);
      } else if (label === 'toolbar') {
        console.log('[App] 检测到工具栏窗口，自动导航到 /toolbar');
        setTimeout(() => {
          const router = window.__VUE_ROUTER__;
          if (router && typeof router.push === 'function') {
            router.push('/toolbar').catch(err => {
              console.warn('[App] Vue Router 导航失败:', err);
              window.location.hash = '#/toolbar';
            });
          } else {
            window.location.hash = '#/toolbar';
          }
        }, 100);
      }
    } catch (e) {
      console.warn('[App] 窗口标签检测失败:', e);
    }

    // 🎯 获取显示器信息用于 CSS 变量（窗口最大化由后端 main.rs 处理）
    try {
      const { primaryMonitor } = await import('@tauri-apps/api/window');

      if (typeof primaryMonitor === 'function') {
        const monitor = await primaryMonitor();

        if (monitor) {
          const screenSize = monitor.size;
          const workArea = monitor.workArea || monitor.size;

          const screenH = screenSize?.height ?? 0;
          const workH = workArea?.height ?? screenH;

          // 计算任务栏高度
          const taskbarHeight = screenH - workH;
          console.log(`[App] 任务栏高度: ${taskbarHeight}px`);

          // 设置 CSS 变量供组件使用
          if (taskbarHeight > 0 && !isNaN(taskbarHeight)) {
            document.documentElement.style.setProperty('--taskbar-height', `${taskbarHeight}px`);
          } else {
            document.documentElement.style.setProperty('--taskbar-height', '0px');
          }
          if (workH > 0 && !isNaN(workH)) {
            document.documentElement.style.setProperty('--safe-viewport-height', `${workH}px`);
          }
        }
      }
    } catch (error) {
      console.warn('[App] 获取显示器信息失败:', error);
    }

    // 监听应用就绪事件
    try {
      const { listen } = await import('@tauri-apps/api/event');
      await listen('app:ready', () => {
        console.log('[App] 后端已就绪');
        backendLoading.value = false;
      });

      // 同时监听后端就绪事件
      listen('backend:ready', () => {
        backendLoading.value = false;
      });
    } catch (e) { console.warn('[App] 事件监听失败（可忽略）:', e) }

    // 禁止拖放文件到窗口（防止意外导航）
    document.addEventListener('dragover', (e) => e.preventDefault());
    document.addEventListener('drop', (e) => e.preventDefault());

  } catch (error) {
    console.warn('[App] Tauri 特性初始化失败:', error);
  }
}
</script>

<style lang="scss">
* {
  margin: 0;
  padding: 0;
  box-sizing: border-box;
}

html, body, #app {
  width: 100%;
  height: 100%;
  overflow: hidden;
}

body {
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;
  background: var(--oem-app-bg, #05070C);
}

.app {
  width: 100%;
  height: 100%;
}

/* Element Plus 样式覆盖 */
::deep(.el-button) {
  border-radius: 6px;
}

::deep(.el-input) {
  .el-input__wrapper {
    border-radius: 6px;
  }
}

::deep(.el-select) {
  .el-input__wrapper {
    border-radius: 6px;
  }
}

::deep(.el-card) {
  border-radius: 12px;
}

/* 滚动条样式 */
::-webkit-scrollbar {
  width: 8px;
  height: 8px;
}

::-webkit-scrollbar-track {
  background: rgba(255, 255, 255, 0.05);
}

::-webkit-scrollbar-thumb {
  background: rgba(255, 255, 255, 0.2);
  border-radius: 4px;
}

::-webkit-scrollbar-thumb:hover {
  background: rgba(255, 255, 255, 0.3);
}

/* 启动加载动画 */
.startup-loading {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: var(--oem-app-bg, #05070C);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 10000;

  .loading-content {
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 24px;
  }

  .logo {
    font-size: 28px;
    font-weight: 700;
    color: var(--oem-primary, #3B82F6);
    letter-spacing: 2px;
  }

  .spinner {
    width: 48px;
    height: 48px;
    border: 4px solid rgba(59, 130, 246, 0.15);
    border-top-color: var(--oem-primary, #3B82F6);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .hint {
    font-size: 14px;
    color: #909399;
  }
}

/* 后端加载状态 */
.backend-loading {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(5, 7, 12, 0.95);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 9999;

  .loading-content {
    text-align: center;
    color: #fff;

    p {
      margin-top: 16px;
      font-size: 14px;
      color: #909399;
    }
  }

  .spinner {
    width: 40px;
    height: 40px;
    margin: 0 auto;
    border: 3px solid rgba(59, 130, 246, 0.2);
    border-top-color: var(--oem-primary, #3B82F6);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
}

@keyframes spin {
  to { transform: rotate(360deg); }
}
</style>
