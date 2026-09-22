import { createRouter, createWebHashHistory } from 'vue-router';
import ReceiverView from '../views/ReceiverView.vue';
import ReceiverSettings from '../views/ReceiverSettings.vue';

const routes = [
  { path: '/', redirect: '/receiver' },
  { path: '/receiver', name: 'ReceiverView', component: ReceiverView, meta: { title: '接收端' } },
  { path: '/receiver-settings', name: 'ReceiverSettings', component: ReceiverSettings, meta: { title: '接收端设置' } },
];

const router = createRouter({
  history: createWebHashHistory(),
  routes,
});

router.beforeEach((to, _from, next) => {
  document.title = (to.meta.title as string) || '实训教学接收端';
  next();
});

export default router;
