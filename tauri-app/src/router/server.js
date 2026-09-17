import { createRouter, createWebHashHistory } from 'vue-router';
import ServerManagement from '../views/ServerManagement.vue';

const routes = [
  { path: '/', redirect: '/server' },
  { path: '/server', name: 'ServerManagement', component: ServerManagement, meta: { title: '服务端管理' } }
];

const router = createRouter({
  history: createWebHashHistory(),
  routes
});

router.beforeEach((to, from, next) => {
  document.title = to.meta.title || '实训教学 - 服务端管理';
  next();
});

export default router;
