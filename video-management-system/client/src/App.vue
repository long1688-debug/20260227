<template>
  <el-container style="height: 100vh">
    <el-aside width="240px" v-if="isLoggedIn">
      <div class="logo">
        <h2>视频管理系统</h2>
      </div>
      <el-menu
        :default-active="$route.path"
        router
        background-color="#304156"
        text-color="#bfcbd9"
        active-text-color="#409EFF"
      >
        <el-menu-item index="/dashboard">
          <el-icon><Odometer /></el-icon>
          <span>首页</span>
        </el-menu-item>

        <el-sub-menu index="media">
          <template #title>
            <el-icon><VideoCamera /></el-icon>
            <span>基础资源库</span>
          </template>
          <el-menu-item index="/media/resources">媒体资源</el-menu-item>
          <el-menu-item index="/media/categories">资源分类</el-menu-item>
          <el-menu-item index="/media/transcode-monitor">转码监控</el-menu-item>
          <el-menu-item index="/media/upload-monitor">上传监控</el-menu-item>
        </el-sub-menu>

        <el-sub-menu index="courseware">
          <template #title>
            <el-icon><Document /></el-icon>
            <span>网络教学</span>
          </template>
          <el-menu-item index="/courseware/list">课件管理</el-menu-item>
          <el-menu-item index="/courseware/categories">课件分类</el-menu-item>
        </el-sub-menu>

        <el-sub-menu index="live">
          <template #title>
            <el-icon><Connection /></el-icon>
            <span>直播管理</span>
          </template>
          <el-menu-item index="/live/channels">频道管理</el-menu-item>
          <el-menu-item index="/live/categories">频道分类</el-menu-item>
          <el-menu-item index="/live/monitor">直播监控</el-menu-item>
        </el-sub-menu>

        <el-sub-menu index="recording">
          <template #title>
            <el-icon><VideoPlay /></el-icon>
            <span>录播管理</span>
          </template>
          <el-menu-item index="/recording/tasks">录制任务</el-menu-item>
          <el-menu-item index="/recording/schedule">课表管理</el-menu-item>
          <el-menu-item index="/recording/monitor">录播监控</el-menu-item>
        </el-sub-menu>

        <el-sub-menu index="education">
          <template #title>
            <el-icon><School /></el-icon>
            <span>教务管理</span>
          </template>
          <el-menu-item index="/education/subjects">科目管理</el-menu-item>
          <el-menu-item index="/education/grades">年级管理</el-menu-item>
          <el-menu-item index="/education/devices">设备管理</el-menu-item>
          <el-menu-item index="/education/rooms">教室管理</el-menu-item>
          <el-menu-item index="/education/organizations">机构管理</el-menu-item>
        </el-sub-menu>

        <el-sub-menu index="system">
          <template #title>
            <el-icon><Setting /></el-icon>
            <span>系统管理</span>
          </template>
          <el-menu-item index="/system/users">用户管理</el-menu-item>
          <el-menu-item index="/system/params">参数管理</el-menu-item>
          <el-menu-item index="/system/product-info">产品信息</el-menu-item>
        </el-sub-menu>

        <el-menu-item index="/integration">
          <el-icon><Link /></el-icon>
          <span>系统对接</span>
        </el-menu-item>
      </el-menu>
    </el-aside>

    <el-container>
      <el-header v-if="isLoggedIn" style="background: #fff; box-shadow: 0 1px 4px rgba(0,21,41,.08); display: flex; align-items: center; justify-content: space-between;">
        <div>
          <el-breadcrumb separator="/">
            <el-breadcrumb-item :to="{ path: '/' }">首页</el-breadcrumb-item>
            <el-breadcrumb-item v-if="$route.meta.title">{{ $route.meta.title }}</el-breadcrumb-item>
          </el-breadcrumb>
        </div>
        <div style="display: flex; align-items: center; gap: 16px;">
          <el-dropdown>
            <span style="cursor: pointer; display: flex; align-items: center; gap: 8px;">
              <el-icon><User /></el-icon>
              {{ userStore.userInfo?.username || '用户' }}
            </span>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item @click="$router.push('/system/profile')">个人中心</el-dropdown-item>
                <el-dropdown-item @click="handleLogout">退出登录</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </el-header>

      <el-main style="background: #f0f2f5; padding: 20px;">
        <router-view />
      </el-main>
    </el-container>
  </el-container>
  <!-- 30 分钟使用限制：剩余时间提示 + 到期全屏遮罩阻断 -->
  <TrialLimitOverlay />
</template>

<script setup>
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { useUserStore } from './stores/user'
import TrialLimitOverlay from './components/TrialLimitOverlay.vue'

const router = useRouter()
const userStore = useUserStore()

const isLoggedIn = computed(() => userStore.isLoggedIn)

const handleLogout = () => {
  userStore.logout()
  router.push('/login')
}
</script>

<style>
* {
  margin: 0;
  padding: 0;
  box-sizing: border-box;
}

body {
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif;
}

.logo {
  height: 60px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: #263445;
  color: #fff;
}

.logo h2 {
  font-size: 16px;
  font-weight: 600;
}

.el-aside {
  background: #304156;
  overflow-y: auto;
}

.el-menu {
  border-right: none !important;
}

/* 去掉 header 中 dropdown 触发器的 focus 轮廓 */
.el-header .el-dropdown:focus-visible,
.el-header .el-dropdown *:focus-visible {
  outline: none;
}
</style>
