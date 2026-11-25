<template>
  <div class="remote-teacher-interaction">
    <!-- 远程互动状态栏 -->
    <div class="interaction-status-bar">
      <div class="status-left">
        <span
          class="status-icon"
          :class="{ connected: isConnected }"
        >
          {{ isConnected ? '🟢' : '🔴' }}
        </span>
        <span class="status-text">
          {{ isConnected ? `已连接 - ${remoteTeacherName}` : '未连接远程教师' }}
        </span>
      </div>
      <div class="status-right">
        <button
          v-if="!isConnected"
          class="btn-connect"
          @click="showConnectDialog = true"
        >
          <el-icon><Connection /></el-icon>
          连接远程教师
        </button>
        <button
          v-else
          class="btn-disconnect"
          @click="disconnect"
        >
          <el-icon><Close /></el-icon>
          断开连接
        </button>
      </div>
    </div>

    <!-- 连接对话框 -->
    <el-dialog
      v-model="showConnectDialog"
      title="连接远程教师"
      width="500px"
      :close-on-click-modal="false"
    >
      <div class="connect-dialog-content">
        <div class="form-group">
          <label>会议ID</label>
          <el-input
            v-model="meetingId"
            placeholder="输入会议ID（由对方教师提供）"
            size="large"
          >
            <template #append>
              <el-button @click="generateMeetingId">
                生成
              </el-button>
            </template>
          </el-input>
        </div>
        <div class="form-group">
          <label>会议密码（可选）</label>
          <el-input
            v-model="meetingPassword"
            type="password"
            placeholder="输入会议密码"
          />
        </div>
        <div class="form-group">
          <label>您的名称</label>
          <el-input
            v-model="teacherName"
            placeholder="输入您的名称"
          />
        </div>
        <div class="tips">
          <h4>使用说明：</h4>
          <ul>
            <li>1. 点击"生成"创建新会议，或输入对方提供的会议ID</li>
            <li>2. 将会议ID和密码告知对方教师</li>
            <li>3. 双方都加入同一会议后即可建立连接</li>
          </ul>
        </div>
      </div>
      <template #footer>
        <el-button @click="showConnectDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          :loading="isConnecting"
          @click="connect"
        >
          {{ isConnecting ? '连接中...' : '连接' }}
        </el-button>
      </template>
    </el-dialog>

    <!-- 连接成功提示 -->
    <el-dialog
      v-model="showSuccessDialog"
      title="连接成功"
      width="400px"
    >
      <div class="success-content">
        <el-icon
          class="success-icon"
          :size="64"
          color="#67c23a"
        >
          <CircleCheck />
        </el-icon>
        <p>已成功连接到远程教师</p>
        <p class="teacher-name">
          {{ remoteTeacherName }}
        </p>
        <p class="hint">
          系统已自动切换到双画面布局
        </p>
      </div>
      <template #footer>
        <el-button
          type="primary"
          @click="showSuccessDialog = false"
        >
          确定
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { ElMessage } from 'element-plus'
import { Connection, Close, CircleCheck } from '@element-plus/icons-vue'
import webrtcService from '@/services/webrtcService'
import { useVideoSync } from '@/composables/useVideoSync'
import { LAYOUT_INDICES } from '@/constants/layout'

const emit = defineEmits(['connected', 'disconnected', 'remote-stream'])

const { addSource, setCanvasSource, setLayout, removeSource } = useVideoSync()

// 状态
const isConnected = ref(false)
const isConnecting = ref(false)
const showConnectDialog = ref(false)
const showSuccessDialog = ref(false)

// 表单数据
const meetingId = ref('')
const meetingPassword = ref('')
const teacherName = ref(localStorage.getItem('teacher_name') || '教师')

// 远程教师信息
const remoteTeacherName = ref('')
const remotePeerId = ref('')
const remoteSourceId = ref('')

// 生成会议ID
const generateMeetingId = () => {
  const prefix = 'TEACHER'
  const date = new Date()
  const dateStr = `${date.getFullYear()}${String(date.getMonth() + 1).padStart(2, '0')}${String(date.getDate()).padStart(2, '0')}`
  const randomStr = Math.random().toString(36).substring(2, 6).toUpperCase()
  meetingId.value = `${prefix}-${dateStr}-${randomStr}`
  ElMessage.success('会议ID已生成，请将此ID告知对方教师')
}

// 连接远程教师
const connect = async () => {
  if (!meetingId.value.trim()) {
    ElMessage.warning('请输入会议ID')
    return
  }

  try {
    isConnecting.value = true

    // 初始化 WebRTC
    await webrtcService.initialize()

    // 获取本地媒体流
    await webrtcService.getLocalStream({
      video: {
        width: { ideal: 1920 },
        height: { ideal: 1080 },
        frameRate: { ideal: 30 }
      },
      audio: {
        echoCancellation: true,
        noiseSuppression: true
      }
    })

    // 加入会议
    await webrtcService.joinMeeting({
      id: meetingId.value,
      name: `教师互动-${meetingId.value}`,
      password: meetingPassword.value
    })

    // 设置回调
    setupCallbacks()

    isConnected.value = true
    showConnectDialog.value = false
    showSuccessDialog.value = true

    emit('connected', {
      meetingId: meetingId.value,
      peerId: webrtcService.participantId
    })

    ElMessage.success('已加入会议，等待对方教师连接...')
  } catch (error) {
    console.error('[远程互动] 连接失败:', error)
    ElMessage.error(`连接失败: ${error.message}`)
  } finally {
    isConnecting.value = false
  }
}

// 设置 WebRTC 回调
const setupCallbacks = () => {
  // 监听远程流
  webrtcService.onRemoteStream = (peerId, stream) => {
    console.log('[远程互动] 收到远程教师视频流:', peerId)
    remotePeerId.value = peerId
    remoteTeacherName.value = `远程教师-${peerId.slice(-4)}`

    // 创建远程信号源
    registerRemoteSource(stream)
  }

  // 监听参与者加入
  webrtcService.onParticipantJoin = (participant) => {
    console.log('[远程互动] 远程教师加入:', participant)
    if (participant.id !== webrtcService.participantId) {
      remoteTeacherName.value = participant.name || `远程教师-${participant.id.slice(-4)}`
      ElMessage.success(`${remoteTeacherName.value} 已加入`)
    }
  }

  // 监听参与者离开
  webrtcService.onParticipantLeave = (peerId) => {
    console.log('[远程互动] 远程教师离开:', peerId)
    if (peerId === remotePeerId.value) {
      ElMessage.warning('远程教师已断开连接')
      disconnect()
    }
  }
}

// 注册远程视频源
const registerRemoteSource = (stream) => {
  const sourceId = `webrtc-remote-${remotePeerId.value}`
  remoteSourceId.value = sourceId

  // 创建信号源对象
  const remoteSource = {
    id: sourceId,
    name: remoteTeacherName.value,
    type: 'webrtc',
    stream: stream,
    peerId: remotePeerId.value,
    isRemote: true
  }

  // 添加到信号源列表
  addSource(remoteSource)

  // 切换到2分屏布局
  setLayout(LAYOUT_INDICES.LAYOUT_2)

  // 将远程流设置到画面2
  setCanvasSource(2, remoteSource)

  emit('remote-stream', {
    peerId: remotePeerId.value,
    stream: stream,
    source: remoteSource
  })

  console.log('[远程互动] 远程视频源已注册')
}

// 断开连接
const disconnect = async () => {
  try {
    // 移除远程信号源
    if (remoteSourceId.value) {
      removeSource(remoteSourceId.value)
    }

    // 关闭 WebRTC 连接
    webrtcService.closeAll()

    isConnected.value = false
    remotePeerId.value = ''
    remoteTeacherName.value = ''
    remoteSourceId.value = ''

    emit('disconnected')

    ElMessage.info('已断开远程连接')
  } catch (error) {
    console.error('[远程互动] 断开连接失败:', error)
  }
}

// 组件卸载时清理
onUnmounted(() => {
  if (isConnected.value) {
    disconnect()
  }
})

// 暴露方法给父组件
defineExpose({
  connect,
  disconnect,
  isConnected,
  remoteTeacherName
})
</script>

<style scoped>
.remote-teacher-interaction {
  width: 100%;
}

.interaction-status-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  background: rgba(0, 0, 0, 0.6);
  border-radius: 8px;
  margin-bottom: 12px;
}

.status-left {
  display: flex;
  align-items: center;
  gap: 8px;
}

.status-icon {
  font-size: 12px;
}

.status-text {
  color: #fff;
  font-size: 14px;
}

.status-right {
  display: flex;
  gap: 8px;
}

.btn-connect,
.btn-disconnect {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 16px;
  border: none;
  border-radius: 6px;
  font-size: 14px;
  cursor: pointer;
  transition: all 0.2s;
}

.btn-connect {
  background: #409eff;
  color: #fff;
}

.btn-connect:hover {
  background: #66b1ff;
}

.btn-disconnect {
  background: #f56c6c;
  color: #fff;
}

.btn-disconnect:hover {
  background: #f78989;
}

.connect-dialog-content {
  padding: 16px 0;
}

.form-group {
  margin-bottom: 20px;
}

.form-group label {
  display: block;
  margin-bottom: 8px;
  color: #606266;
  font-size: 14px;
}

.tips {
  background: #f5f7fa;
  padding: 16px;
  border-radius: 8px;
  margin-top: 20px;
}

.tips h4 {
  margin: 0 0 12px 0;
  color: #303133;
  font-size: 14px;
}

.tips ul {
  margin: 0;
  padding-left: 20px;
  color: #606266;
  font-size: 13px;
  line-height: 1.8;
}

.success-content {
  text-align: center;
  padding: 20px 0;
}

.success-icon {
  margin-bottom: 16px;
}

.success-content p {
  margin: 8px 0;
  color: #606266;
  font-size: 14px;
}

.teacher-name {
  font-size: 18px;
  font-weight: bold;
  color: #303133;
}

.hint {
  color: #909399;
  font-size: 13px;
}
</style>
