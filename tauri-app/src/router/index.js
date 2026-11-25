import { createRouter, createWebHashHistory } from 'vue-router';
import Home from '../views/Home.vue';
import Student from '../views/Student.vue';
import TeacherWindow from '../components/TeacherWindow.vue';
import ServerManagement from '../views/ServerManagement.vue';
import License from '../views/License.vue';
import brand from '@oem/brand.js';

// 其他页面组件改为懒加载，减少首屏加载时间
const Students = () => import(/* webpackChunkName: "students" */ '../views/Students.vue');
const Logs = () => import(/* webpackChunkName: "logs" */ '../views/Logs.vue');
const Status = () => import(/* webpackChunkName: "status" */ '../views/Status.vue');
const WebFeatures = () => import(/* webpackChunkName: "web" */ '../views/WebFeatures.vue');
const AdvancedRecordingTest = () => import(/* webpackChunkName: "recording" */ '../views/AdvancedRecordingTest.vue');
const MediaMixerPage = () => import(/* webpackChunkName: "media" */ '../views/MediaMixerPage.vue');
const MediaCodecTest = () => import(/* webpackChunkName: "media" */ '../views/MediaCodecTest.vue');
const MindMap = () => import(/* webpackChunkName: "mindmap" */ '../views/MindMap.vue');
const DesktopOverlay = () => import(/* webpackChunkName: "overlay" */ '../views/DesktopOverlay.vue');
const ReceiverView = () => import(/* webpackChunkName: "receiver" */ '../views/ReceiverView.vue');
const ReceiverSettings = () => import(/* webpackChunkName: "receiver" */ '../views/ReceiverSettings.vue');

const routes = [
  { path: '/', redirect: '/teacher' },
  { path: '/student', name: 'Student', component: Student, meta: { title: '学生端' } },
  { path: '/receiver', name: 'ReceiverView', component: ReceiverView, meta: { title: '接收端' } },
  { path: '/receiver-settings', name: 'ReceiverSettings', component: ReceiverSettings, meta: { title: '接收端设置' } },
  { path: '/teacher', name: 'Teacher', component: TeacherWindow, meta: { title: '教师端' } },
  { path: '/server', name: 'ServerManagement', component: ServerManagement, meta: { title: '服务端管理' } },
  { path: '/license', name: 'License', component: License, meta: { title: '注册服务器管理' } },
  { path: '/web', name: 'WebFeatures', component: WebFeatures, meta: { title: 'Web功能' } },
  { path: '/students', name: 'Students', component: Students, meta: { title: '学生管理' } },
  { path: '/logs', name: 'Logs', component: Logs, meta: { title: '系统日志' } },
  { path: '/status', name: 'Status', component: Status, meta: { title: '系统状态' } },
  { path: '/test-recording', name: 'AdvancedRecordingTest', component: AdvancedRecordingTest, meta: { title: '高级录制测试' } },
  { path: '/media-mixer', name: 'MediaMixer', component: MediaMixerPage, meta: { title: '音视频混流演示' } },
  { path: '/media-codec', name: 'MediaCodecTest', component: MediaCodecTest, meta: { title: '多路音视频编解码测试' } },
  { path: '/mindmap', name: 'MindMap', component: MindMap, meta: { title: '思维导图' } },
  { path: '/desktop-overlay', name: 'DesktopOverlay', component: DesktopOverlay, meta: { title: '桌面批注' } },
  { path: '/annotation', name: 'AnnotationOverlay', component: () => import('../views/AnnotationOverlay.vue'), meta: { title: '桌面批注' } },
  { path: '/toolbar', name: 'FloatingToolbar', component: () => import('../views/FloatingToolbar.vue'), meta: { title: '工具栏' } },
  { path: '/toolbar-debug', name: 'ToolbarDebugger', component: () => import('../views/ToolbarDebugger.vue'), meta: { title: '工具栏调试' } }
];

// 仅开发环境注册的调试页：并排预览各套 OEM 布局（不进入生产包）
if (import.meta.env.DEV) {
  routes.push({
    path: '/layout-preview',
    name: 'LayoutPreview',
    component: () => import('../views/LayoutPreview.vue'),
    meta: { title: 'OEM 布局预览' }
  });
}

const router = createRouter({
  history: createWebHashHistory(),
  routes
});

// 页面标题映射
const TITLE_MAP = {
  Home: '实训教学实践系统',
  Student: '实训教学 - 学生端',
  ReceiverView: '实训教学 - 接收端',
  ReceiverSettings: '实训教学 - 接收端设置',
  Teacher: '实训教学 - 教师端',
  ServerManagement: '实训教学 - 服务端管理',
  License: '实训教学 - 注册服务器管理',
  Students: '实训教学 - 学生管理',
  Logs: '实训教学 - 系统日志',
  Status: '实训教学 - 系统状态',
  WebFeatures: '实训教学 - Web功能',
  AdvancedRecordingTest: '实训教学 - 高级录制测试',
  MediaMixer: '实训教学 - 音视频混流演示',
  MediaCodecTest: '实训教学 - 多路音视频编解码测试',
  MindMap: '实训教学 - 思维导图'
};

router.beforeEach((to, from, next) => {
  // 设置页面标题
  const title = to.meta.title ? `${brand.appName} - ${to.meta.title}` : (TITLE_MAP[to.name] || brand.appName);
  document.title = title;

  // Tauri 环境下动态设置窗口标题
  if (window.__TAURI__) {
    import('@tauri-apps/api/webviewWindow').then((windowModule) => {
      // Tauri v2 兼容性：getCurrentWindow 可能直接导出或在 WebviewWindow 对象中
      const getCurrentFn = windowModule.getCurrentWindow || windowModule.WebviewWindow?.getCurrent;
      if (getCurrentFn) {
        getCurrentFn().setTitle(title).catch(() => { });
      }
    }).catch(() => { });
  }

  // 检查是否为学生端启动模式
  if (to.path === '/' && window.location.hash.includes('student-app')) {
    next('/student');
    return;
  }

  next();
});

// 角色切换后自动路由
router.afterEach((to) => {
  if (!window.__TAURI__) { return; }
  import('@tauri-apps/api/core').then(({ invoke }) => {
    invoke('get_current_role').then((role) => {
      if (role === 'student' && to.path === '/teacher') {
        router.replace('/student');
      } else if (role === 'teacher' && to.path === '/student') {
        router.replace('/teacher');
      }
    }).catch(() => { });
  }).catch(() => { });
});

export default router;
