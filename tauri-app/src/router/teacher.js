import { createRouter, createWebHashHistory } from 'vue-router';
import Home from '../views/Home.vue';
import TeacherWindow from '../components/TeacherWindow.vue';
import Students from '../views/Students.vue';
import Logs from '../views/Logs.vue';
import Status from '../views/Status.vue';
import WebFeatures from '../views/WebFeatures.vue';
import AdvancedRecordingTest from '../views/AdvancedRecordingTest.vue';
import MediaMixerPage from '../views/MediaMixerPage.vue';
import MediaCodecTest from '../views/MediaCodecTest.vue';
import MindMap from '../views/MindMap.vue';
import DesktopOverlay from '../views/DesktopOverlay.vue';

const routes = [
  { path: '/', redirect: '/teacher' },
  { path: '/teacher', name: 'Teacher', component: TeacherWindow, meta: { title: '教师端' } },
  { path: '/students', name: 'Students', component: Students, meta: { title: '学生管理' } },
  { path: '/logs', name: 'Logs', component: Logs, meta: { title: '系统日志' } },
  { path: '/status', name: 'Status', component: Status, meta: { title: '系统状态' } },
  { path: '/web', name: 'WebFeatures', component: WebFeatures, meta: { title: 'Web功能' } },
  { path: '/test-recording', name: 'AdvancedRecordingTest', component: AdvancedRecordingTest, meta: { title: '高级录制测试' } },
  { path: '/media-mixer', name: 'MediaMixer', component: MediaMixerPage, meta: { title: '音视频混流演示' } },
  { path: '/media-codec', name: 'MediaCodecTest', component: MediaCodecTest, meta: { title: '多路音视频编解码测试' } },
  { path: '/mindmap', name: 'MindMap', component: MindMap, meta: { title: '思维导图' } },
  { path: '/desktop-overlay', name: 'DesktopOverlay', component: DesktopOverlay, meta: { title: '桌面批注' } },
  { path: '/annotation', name: 'AnnotationOverlay', component: () => import('../views/AnnotationOverlay.vue'), meta: { title: '桌面批注' } },
  { path: '/toolbar', name: 'FloatingToolbar', component: () => import('../views/FloatingToolbar.vue'), meta: { title: '工具栏' } },
  { path: '/toolbar-debug', name: 'ToolbarDebugger', component: () => import('../views/ToolbarDebugger.vue'), meta: { title: '工具栏调试' } }
];

const router = createRouter({
  history: createWebHashHistory(),
  routes
});

const TITLE_MAP = {
  Teacher: '实训教学 - 教师端',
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
  const title = to.meta.title || TITLE_MAP[to.name] || '实训教学实践系统';
  document.title = title;
  if (window.__TAURI__) {
    import('@tauri-apps/api/webviewWindow').then((windowModule) => {
      const getCurrentFn = windowModule.getCurrentWindow || windowModule.WebviewWindow?.getCurrent;
      if (getCurrentFn) {
        getCurrentFn().setTitle(title).catch(() => { });
      }
    }).catch(() => { });
  }
  next();
});

export default router;
