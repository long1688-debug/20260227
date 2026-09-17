import { createRouter, createWebHashHistory } from 'vue-router';
import Student from '../views/Student.vue';

const routes = [
  { path: '/', redirect: '/student' },
  { path: '/student', name: 'Student', component: Student, meta: { title: '学生端' } }
];

const router = createRouter({
  history: createWebHashHistory(),
  routes
});

router.beforeEach((to, from, next) => {
  document.title = to.meta.title || '实训教学 - 学生端';
  next();
});

export default router;
