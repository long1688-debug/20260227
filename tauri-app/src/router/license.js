import { createRouter, createWebHashHistory } from 'vue-router';
import License from '../views/License.vue';

const routes = [
  { path: '/', redirect: '/license' },
  { path: '/license', name: 'License', component: License, meta: { title: '授权管理' } }
];

const router = createRouter({
  history: createWebHashHistory(),
  routes
});

router.beforeEach((to, from, next) => {
  document.title = to.meta.title || '实训教学 - 授权管理';
  next();
});

export default router;
