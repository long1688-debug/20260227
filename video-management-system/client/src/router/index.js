import { createRouter, createWebHistory } from 'vue-router'

const routes = [
  {
    path: '/login',
    name: 'Login',
    component: () => import('../views/Login.vue'),
    meta: { requiresAuth: false }
  },
  {
    path: '/',
    redirect: '/dashboard'
  },
  {
    path: '/dashboard',
    name: 'Dashboard',
    component: () => import('../views/Dashboard.vue'),
    meta: { requiresAuth: true, title: '首页' }
  },
  {
    path: '/media/resources',
    name: 'MediaResources',
    component: () => import('../views/media/Resources.vue'),
    meta: { requiresAuth: true, title: '媒体资源' }
  },
  {
    path: '/media/categories',
    name: 'MediaCategories',
    component: () => import('../views/media/Categories.vue'),
    meta: { requiresAuth: true, title: '资源分类' }
  },
  {
    path: '/media/transcode-monitor',
    name: 'TranscodeMonitor',
    component: () => import('../views/media/TranscodeMonitor.vue'),
    meta: { requiresAuth: true, title: '转码监控' }
  },
  {
    path: '/media/upload-monitor',
    name: 'UploadMonitor',
    component: () => import('../views/media/UploadMonitor.vue'),
    meta: { requiresAuth: true, title: '上传监控' }
  },
  {
    path: '/courseware/list',
    name: 'CoursewareList',
    component: () => import('../views/courseware/List.vue'),
    meta: { requiresAuth: true, title: '课件管理' }
  },
  {
    path: '/courseware/categories',
    name: 'CoursewareCategories',
    component: () => import('../views/courseware/Categories.vue'),
    meta: { requiresAuth: true, title: '课件分类' }
  },
  {
    path: '/live/channels',
    name: 'LiveChannels',
    component: () => import('../views/live/Channels.vue'),
    meta: { requiresAuth: true, title: '频道管理' }
  },
  {
    path: '/live/categories',
    name: 'LiveCategories',
    component: () => import('../views/live/Categories.vue'),
    meta: { requiresAuth: true, title: '频道分类' }
  },
  {
    path: '/live/monitor',
    name: 'LiveMonitor',
    component: () => import('../views/live/Monitor.vue'),
    meta: { requiresAuth: true, title: '直播监控' }
  },
  {
    path: '/recording/tasks',
    name: 'RecordingTasks',
    component: () => import('../views/recording/Tasks.vue'),
    meta: { requiresAuth: true, title: '录制任务' }
  },
  {
    path: '/recording/schedule',
    name: 'RecordingSchedule',
    component: () => import('../views/recording/Schedule.vue'),
    meta: { requiresAuth: true, title: '课表管理' }
  },
  {
    path: '/recording/monitor',
    name: 'RecordingMonitor',
    component: () => import('../views/recording/Monitor.vue'),
    meta: { requiresAuth: true, title: '录播监控' }
  },
  {
    path: '/education/subjects',
    name: 'EducationSubjects',
    component: () => import('../views/education/Subjects.vue'),
    meta: { requiresAuth: true, title: '科目管理' }
  },
  {
    path: '/education/grades',
    name: 'EducationGrades',
    component: () => import('../views/education/Grades.vue'),
    meta: { requiresAuth: true, title: '年级管理' }
  },
  {
    path: '/education/devices',
    name: 'EducationDevices',
    component: () => import('../views/education/Devices.vue'),
    meta: { requiresAuth: true, title: '设备管理' }
  },
  {
    path: '/education/rooms',
    name: 'EducationRooms',
    component: () => import('../views/education/Rooms.vue'),
    meta: { requiresAuth: true, title: '教室管理' }
  },
  {
    path: '/education/organizations',
    name: 'EducationOrganizations',
    component: () => import('../views/education/Organizations.vue'),
    meta: { requiresAuth: true, title: '机构管理' }
  },
  {
    path: '/system/users',
    name: 'SystemUsers',
    component: () => import('../views/system/Users.vue'),
    meta: { requiresAuth: true, title: '用户管理' }
  },
  {
    path: '/system/params',
    name: 'SystemParams',
    component: () => import('../views/system/Params.vue'),
    meta: { requiresAuth: true, title: '参数管理' }
  },
  {
    path: '/system/product-info',
    name: 'SystemProductInfo',
    component: () => import('../views/system/ProductInfo.vue'),
    meta: { requiresAuth: true, title: '产品信息' }
  },
  {
    path: '/integration',
    name: 'Integration',
    component: () => import('../views/Integration.vue'),
    meta: { requiresAuth: true, title: '系统对接' }
  },
  {
    path: '/profile',
    name: 'Profile',
    component: () => import('../views/Profile.vue'),
    meta: { requiresAuth: true, title: '个人信息' }
  }
]

const router = createRouter({
  history: createWebHistory(),
  routes
})

router.beforeEach((to, from, next) => {
  const token = localStorage.getItem('token')

  if (to.meta.requiresAuth !== false && !token) {
    next('/login')
  } else {
    next()
  }
})

export default router
