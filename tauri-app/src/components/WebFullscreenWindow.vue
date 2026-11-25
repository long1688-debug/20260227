<template>
  <div class="web-fullscreen-window">
    <!-- 标题栏 -->
    <div class="window-header">
      <div class="header-title">
        <span class="title-icon">🌐</span>
        <span>Web 全屏模式</span>
        <el-tag
          type="info"
          size="small"
        >
          Web 功能
        </el-tag>
      </div>
      <div class="header-actions">
        <el-button
          size="small"
          :type="isBroadcasting ? 'danger' : 'success'"
          @click="handleToggleBroadcast"
        >
          {{ isBroadcasting ? '⏹️ 停止直播' : '📡 开始直播' }}
        </el-button>
        <el-tag
          v-if="isBroadcasting"
          type="success"
          size="small"
          effect="dark"
        >
          🔴 直播中 {{ formattedDuration }}
        </el-tag>
        <el-button
          size="small"
          type="danger"
          @click="$emit('close')"
        >
          ✕ 关闭
        </el-button>
      </div>
    </div>

    <!-- 主内容区 -->
    <div class="window-content">
      <div class="web-placeholder">
        <div class="placeholder-icon">
          🌐
        </div>
        <div class="placeholder-text">
          Web 全屏模式
        </div>
        <div class="placeholder-hint">
          点击下方按钮切换到 Web 面板进行详细操作
        </div>
        <el-button
          type="primary"
          @click="$emit('close')"
        >
          返回 Web 面板
        </el-button>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, computed } from 'vue'
import { ElMessage } from 'element-plus'
import { usePanelBroadcast } from '@/composables/usePanelBroadcast'

const emit = defineEmits(['close'])

const {
  isBroadcasting,
  formattedDuration,
  startBroadcast,
  stopBroadcast
} = usePanelBroadcast({ streamName: 'web-fullscreen' })

// 切换直播状态
const handleToggleBroadcast = async () => {
  if (isBroadcasting.value) {
    await stopBroadcast()
    ElMessage.info('Web 直播已停止')
  } else {
    await startBroadcast('web')
    ElMessage.success('Web 直播已开始')
  }
}
</script>

<style scoped lang="scss">
.web-fullscreen-window {
  position: fixed;
  top: 0;
  left: 0;
  width: 100vw;
  height: 100vh;
  background: var(--oem-app-bg, #05070C);
  z-index: 9999;
  display: flex;
  flex-direction: column;
}

.window-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 20px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-bottom: 1px solid var(--oem-border, #1B2432);

  .header-title {
    display: flex;
    align-items: center;
    gap: 10px;

    .title-icon {
      font-size: 20px;
    }

    span {
      font-size: 16px;
      font-weight: 600;
      color: var(--oem-text, #D6DFE9);
    }
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 10px;
  }
}

.window-content {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.web-placeholder {
  text-align: center;
  color: var(--oem-text-dim, #7D8DA1);

  .placeholder-icon {
    font-size: 80px;
    margin-bottom: 20px;
  }

  .placeholder-text {
    font-size: 24px;
    font-weight: 600;
    color: var(--oem-text, #D6DFE9);
    margin-bottom: 10px;
  }

  .placeholder-hint {
    font-size: 14px;
    margin-bottom: 30px;
  }
}
</style>
