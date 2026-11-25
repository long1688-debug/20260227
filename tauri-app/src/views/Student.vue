<template>
  <div class="student-window">
    <!-- 强制直播层（仅未开考/收卷后显示；考试中隐藏避免遮挡登录与考试界面） -->
    <forced-live-player
      v-if="showForcedLive && examMode === 'normal'"
      :teacher-url="liveUrl"
      :flv-url="liveFlvUrl"
      :ws-flv-url="liveWsFlvUrl"
      :webrtc-url="liveWebrtcUrl"
      :mjpeg-url="liveMjpegUrl"
      :live-mode="liveMode"
      :teacher-name="teacherInfo.name"
      :live-title="liveTitle"
      :exit-credentials="exitCredentials"
      @connected="onLiveConnected"
      @disconnected="onLiveDisconnected"
      @subtitle-changed="onSubtitleChanged"
      @recording-changed="onRecordingChanged"
    />

    <!-- ==================== 考试登录界面（开考后未登录） ==================== -->
    <div
      v-if="examMode === 'login'"
      class="exam-overlay exam-login-overlay"
    >
      <div class="exam-login-card">
        <div class="exam-login-header">
          <span class="exam-login-icon">📝</span>
          <h2>{{ examCurrent?.title || '实训考试' }}</h2>
          <p
            v-if="examCurrent?.subject"
            class="exam-login-subject"
          >
            {{ examCurrent.subject }} · 时长 {{ examCurrent.durationMinutes || '—' }} 分钟
          </p>
          <p class="exam-login-tip">
            教师已开始考试，请输入学号和身份证号登录
          </p>
        </div>
        <div class="exam-login-body">
          <el-form
            :model="examLoginForm"
            class="exam-login-form"
            @submit.prevent="handleExamLogin"
          >
            <el-form-item label="学号">
              <el-input
                v-model.trim="examLoginForm.studentNo"
                placeholder="请输入学号，如 2024001"
                size="large"
                autocomplete="off"
                @keyup.enter="handleExamLogin"
              >
                <template #prefix>
                  🪪
                </template>
              </el-input>
            </el-form-item>
            <el-form-item label="身份证号">
              <el-input
                v-model.trim="examLoginForm.idCard"
                placeholder="请输入身份证号"
                size="large"
                type="password"
                show-password
                autocomplete="off"
                @keyup.enter="handleExamLogin"
              >
                <template #prefix>
                  🔒
                </template>
              </el-input>
            </el-form-item>
            <el-button
              type="primary"
              size="large"
              class="exam-login-btn"
              :loading="examLoading"
              @click="handleExamLogin"
            >
              登录并开始考试
            </el-button>
          </el-form>
        </div>
      </div>
    </div>

    <!-- ==================== 考试进行界面 ==================== -->
    <div
      v-else-if="examMode === 'exam'"
      class="exam-overlay exam-run-overlay"
    >
      <div class="exam-run-header">
        <div class="exam-run-title">
          <span class="exam-run-icon">📝</span>
          <span>{{ examCurrent?.title || '实训考试' }}</span>
          <el-tag
            v-if="examCurrent?.subject"
            size="small"
            class="exam-run-tag"
          >
            {{ examCurrent.subject }}
          </el-tag>
        </div>
        <div class="exam-run-meta">
          <span class="exam-run-meta-item">👨‍🎓 {{ myExamStudent?.name || '考生' }}</span>
          <span class="exam-run-meta-item">⏱️ {{ formatTime(examElapsed) }}</span>
          <span class="exam-run-meta-item">✅ {{ examCompletedCount }}/{{ examCurrent?.sop?.steps?.length || 0 }} 步</span>
          <span class="exam-run-meta-item score">🏆 {{ examScore }} 分</span>
        </div>
      </div>

      <div class="exam-run-body">
        <!-- 左侧：摄像头画面 -->
        <div class="exam-camera-panel">
          <video
            ref="examVideoRef"
            class="exam-video"
            autoplay
            muted
            playsinline
          />
          <div class="exam-camera-status">
            <span
              :class="['exam-dot', examDetectionMode === 'real' ? 'online' : 'mock']"
            />
            {{ examDetectionMode === 'real' ? '真实摄像头检测' : '模拟检测模式（摄像头不可用）' }}
          </div>
          <!-- 录制 + 上传进度指示 -->
          <div
            v-if="examRecording || examUploadProgress.status === 'uploading' || examUploadProgress.status === 'offline' || examUploadProgress.status === 'pending'"
            class="exam-recording-status"
          >
            <div class="exam-recording-indicator">
              <span
                class="rec-dot"
                :class="{ active: examRecording }"
              />
              <span v-if="examRecording">录制中 {{ formatTime(examRecordingTime) }}</span>
              <span v-else>录制已停止</span>
            </div>
            <div class="exam-upload-progress">
              <span class="upload-label">视频上传</span>
              <el-progress
                :percentage="examUploadProgress.totalChunks > 0 ? Math.round((examUploadProgress.uploadedChunks / examUploadProgress.totalChunks) * 100) : 0"
                :status="examUploadProgress.status === 'offline' ? 'warning' : (examUploadProgress.status === 'completed' ? 'success' : '')"
                :stroke-width="6"
                style="flex: 1; min-width: 80px;"
              />
              <span class="upload-detail">
                {{ examUploadProgress.uploadedChunks }}/{{ examUploadProgress.totalChunks }}片
                <template v-if="examUploadProgress.status === 'offline'">（断网缓存中）</template>
                <template v-else-if="examUploadProgress.status === 'pending'">（等待上传）</template>
                <template v-else-if="examUploadProgress.status === 'uploading'">（上传中）</template>
              </span>
            </div>
          </div>
          <div
            v-if="!examStarted"
            class="exam-start-hint"
          >
            <el-button
              type="primary"
              size="large"
              :loading="examSubmitting"
              @click="startStudentExam"
            >
              ▶ 开始考试
            </el-button>
            <p>点击开始后，系统将通过摄像头实时检测你的操作步骤</p>
          </div>
        </div>

        <!-- 右侧：步骤列表 -->
        <div class="exam-steps-panel">
          <div class="exam-steps-title">
            📋 操作步骤
          </div>
          <div class="exam-steps-list">
            <div
              v-for="(step, idx) in (examCurrent?.sop?.steps || [])"
              :key="step.id"
              :class="['exam-step-item', {
                active: examCurrentStep?.id === step.id,
                done: getExamStepStatus(step) === 'completed',
                failed: getExamStepStatus(step) === 'failed'
              }]"
            >
              <div class="exam-step-index">
                {{ getExamStepStatus(step) === 'completed' ? '✓' : (getExamStepStatus(step) === 'failed' ? '✗' : idx + 1) }}
              </div>
              <div class="exam-step-content">
                <div class="exam-step-name">
                  {{ step.name }}
                </div>
                <div
                  v-if="step.description"
                  class="exam-step-desc"
                >
                  {{ step.description }}
                </div>
              </div>
              <el-tag
                v-if="getExamStepStatus(step) === 'completed'"
                type="success"
                size="small"
              >
                完成
              </el-tag>
              <el-tag
                v-else-if="getExamStepStatus(step) === 'failed'"
                type="danger"
                size="small"
              >
                未通过
              </el-tag>
              <el-tag
                v-else-if="examCurrentStep?.id === step.id && examStarted"
                type="primary"
                size="small"
                effect="dark"
              >
                进行中
              </el-tag>
            </div>
          </div>

          <div
            v-if="examViolations.length"
            class="exam-violations"
          >
            <div class="exam-violations-title">
              ⚠️ 检测提示
            </div>
            <div
              v-for="(v, i) in examViolations"
              :key="i"
              class="exam-violation-item"
            >
              {{ v.message || v.reason || '操作不符合规范' }}
            </div>
          </div>

          <div class="exam-submit-area">
            <el-button
              type="success"
              size="large"
              :disabled="!examStarted || examSubmitting"
              :loading="examSubmitting"
              class="exam-submit-btn"
              @click="submitStudentExam"
            >
              📤 完成并提交成绩
            </el-button>
            <p class="exam-submit-tip">
              提交后成绩将实时上报给教师端
            </p>
          </div>
        </div>
      </div>
    </div>

    <!-- ==================== 考试已提交界面 ==================== -->
    <div
      v-else-if="examMode === 'submitted'"
      class="exam-overlay exam-submitted-overlay"
    >
      <div class="exam-submitted-card">
        <div class="exam-submitted-icon">
          🎉
        </div>
        <h2>成绩已提交</h2>
        <p class="exam-submitted-name">
          {{ myExamStudent?.name || '' }}（{{ myExamStudent?.studentNo || '' }}）
        </p>
        <div class="exam-submitted-score">
          {{ examResult?.score ?? '—' }}
          <span>分</span>
        </div>
        <p class="exam-submitted-tip">
          {{ examCurrent?.title || '实训考试' }}已完成，请等待教师收卷
        </p>
      </div>
    </div>

    <!-- 标题栏 -->
    <div class="title-bar">
      <div class="title">
        <span class="title-icon">📚</span>
        <span>实训教学实践系统 - 学生端</span>
      </div>
      <div class="window-controls">
        <button
          class="control-btn"
          title="最小化"
          @click="minimize"
        >
          <span>－</span>
        </button>
        <button
          class="control-btn"
          title="最大化"
          @click="maximize"
        >
          <span>□</span>
        </button>
        <button
          class="control-btn close"
          title="关闭"
          @click="close"
        >
          <span>×</span>
        </button>
      </div>
    </div>

    <!-- 主内容区 -->
    <div class="main-container">
      <!-- 侧边栏 -->
      <div class="sidebar">
        <div class="logo-section">
          <div class="logo">
            👨‍🎓
          </div>
          <div class="logo-text">
            学生端
          </div>
        </div>

        <nav class="nav-menu">
          <button
            v-for="item in menuItems"
            :key="item.key"
            :class="['nav-item', { active: activeMenu === item.key }]"
            @click="activeMenu = item.key"
          >
            <span class="icon">{{ item.icon }}</span>
            <span class="text">{{ item.label }}</span>
          </button>
        </nav>

        <div class="user-info">
          <div class="avatar">
            👤
          </div>
          <div class="user-details">
            <div class="name">
              {{ studentInfo.name }}
            </div>
            <div class="id">
              {{ studentInfo.id }}
            </div>
          </div>
        </div>
      </div>

      <!-- 内容区域 -->
      <div class="content-wrapper">
        <!-- 视频区域 -->
        <div class="video-section">
          <div class="video-container">
            <video
              ref="videoRef"
              class="video-element"
              autoplay
              muted
              playsinline
            />
            <div class="video-overlay">
              <div class="video-status-bar">
                <span :class="['status-indicator', isConnected ? 'online' : 'offline']" />
                <span class="status-text">{{ isConnected ? '已连接' : '未连接' }}</span>
              </div>

              <!-- 控制按钮 - 居中显示 -->
              <div class="video-controls-center">
                <div class="control-btn-group">
                  <button
                    class="control-btn-round"
                    :class="{ active: cameraEnabled }"
                    title="摄像头"
                    @click="toggleCamera"
                  >
                    <span class="btn-icon">{{ cameraEnabled ? '📷' : '🚫' }}</span>
                    <span class="btn-label">摄像头</span>
                  </button>

                  <button
                    class="control-btn-round"
                    :class="{ active: micEnabled }"
                    title="麦克风"
                    @click="toggleMic"
                  >
                    <span class="btn-icon">{{ micEnabled ? '🎤' : '🔇' }}</span>
                    <span class="btn-label">麦克风</span>
                  </button>

                  <button
                    class="control-btn-round hand-btn"
                    :class="{ active: isHandRaised, raised: isHandRaised }"
                    title="举手"
                    @click="toggleHand"
                  >
                    <span class="btn-icon">✋</span>
                    <span class="btn-label">{{ isHandRaised ? '已举手' : '举手' }}</span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- 功能面板 -->
        <div class="panel-section">
          <!-- 连接面板 -->
          <div
            v-if="activeMenu === 'connect'"
            class="panel-content connect-panel"
          >
            <div class="panel-header">
              <span class="header-icon">🔌</span>
              <h2>连接服务器</h2>
            </div>
            <div class="panel-body">
              <el-form
                :model="connection"
                class="connect-form"
              >
                <div class="form-row">
                  <el-form-item
                    label="服务器地址"
                    class="form-col"
                  >
                    <el-input
                      v-model="connection.serverIP"
                      placeholder="127.0.0.1"
                      size="default"
                    >
                      <template #prefix>
                        🖥️
                      </template>
                    </el-input>
                  </el-form-item>
                  <el-form-item
                    label="端口"
                    class="form-col"
                  >
                    <el-input
                      v-model="connection.serverPort"
                      placeholder="8082"
                      size="default"
                    >
                      <template #prefix>
                        🔗
                      </template>
                    </el-input>
                  </el-form-item>
                </div>
                <div class="form-row">
                  <el-form-item
                    label="学生 ID"
                    class="form-col"
                  >
                    <el-input
                      v-model="connection.studentId"
                      placeholder="S2024001"
                      size="default"
                    >
                      <template #prefix>
                        👨‍🎓
                      </template>
                    </el-input>
                  </el-form-item>
                  <el-form-item
                    label="密码"
                    class="form-col"
                  >
                    <el-input
                      v-model="connection.password"
                      type="password"
                      placeholder="请输入密码"
                      size="default"
                    >
                      <template #prefix>
                        🔒
                      </template>
                    </el-input>
                  </el-form-item>
                </div>
                <div class="form-actions">
                  <el-button
                    type="primary"
                    :loading="connecting || isDiscovering"
                    size="default"
                    class="connect-btn"
                    @click="handleConnect"
                  >
                    <span class="btn-icon">{{ isDiscovering ? '📡' : (isConnected ? '🔌' : '🔗') }}</span>
                    {{ isDiscovering ? '搜索教师端...' : (isConnected ? '断开连接' : '连接服务器') }}
                  </el-button>
                </div>
              </el-form>
            </div>
          </div>

          <!-- 远程设置面板 -->
          <div
            v-if="activeMenu === 'remote'"
            class="panel-content remote-panel"
          >
            <div class="panel-header">
              <span class="header-icon">🖥️</span>
              <h2>远程桌面设置</h2>
            </div>
            <div class="panel-body">
              <div class="remote-settings">
                <div class="setting-card">
                  <div class="setting-header">
                    <div class="setting-icon">
                      🖥️
                    </div>
                    <div class="setting-info">
                      <div class="setting-title">
                        允许远程桌面
                      </div>
                      <div class="setting-desc">
                        教师可以查看和控制您的桌面
                      </div>
                    </div>
                    <el-switch
                      v-model="remoteSettings.desktopEnabled"
                      active-color="#4ade80"
                      inactive-color="#6b7280"
                      @change="onRemoteDesktopToggle"
                    />
                  </div>
                  <div
                    v-if="remoteSettings.desktopEnabled"
                    class="setting-details"
                  >
                    <div class="detail-item">
                      <span class="detail-label">桌面共享状态</span>
                      <span class="detail-value online">🟢 已启用</span>
                    </div>
                    <div class="detail-item">
                      <span class="detail-label">连接密码</span>
                      <span class="detail-value">{{ remoteSettings.desktopPassword }}</span>
                    </div>
                  </div>
                </div>

                <div class="setting-card">
                  <div class="setting-header">
                    <div class="setting-icon">
                      📷
                    </div>
                    <div class="setting-info">
                      <div class="setting-title">
                        允许摄像头共享
                      </div>
                      <div class="setting-desc">
                        教师可以查看您的摄像头画面
                      </div>
                    </div>
                    <el-switch
                      v-model="remoteSettings.cameraEnabled"
                      active-color="#4ade80"
                      inactive-color="#6b7280"
                      @change="onCameraToggle"
                    />
                  </div>
                  <div
                    v-if="remoteSettings.cameraEnabled"
                    class="setting-details"
                  >
                    <div class="detail-item">
                      <span class="detail-label">摄像头状态</span>
                      <span class="detail-value online">🟢 已启用</span>
                    </div>
                    <div class="detail-item">
                      <span class="detail-label">当前设备</span>
                      <span class="detail-value">{{ remoteSettings.cameraDevice }}</span>
                    </div>
                  </div>
                </div>

                <div class="setting-card">
                  <div class="setting-header">
                    <div class="setting-icon">
                      🔊
                    </div>
                    <div class="setting-info">
                      <div class="setting-title">
                        允许音频共享
                      </div>
                      <div class="setting-desc">
                        教师可以听到您的麦克风声音
                      </div>
                    </div>
                    <el-switch
                      v-model="remoteSettings.audioEnabled"
                      active-color="#4ade80"
                      inactive-color="#6b7280"
                      @change="onAudioToggle"
                    />
                  </div>
                  <div
                    v-if="remoteSettings.audioEnabled"
                    class="setting-details"
                  >
                    <div class="detail-item">
                      <span class="detail-label">麦克风状态</span>
                      <span class="detail-value online">🟢 已启用</span>
                    </div>
                    <div class="detail-item">
                      <span class="detail-label">当前设备</span>
                      <span class="detail-value">{{ remoteSettings.audioDevice }}</span>
                    </div>
                  </div>
                </div>

                <div class="remote-status">
                  <div class="status-header">
                    <span class="status-icon">🔌</span>
                    <span class="status-title">连接状态</span>
                  </div>
                  <div class="status-content">
                    <div class="status-item">
                      <span class="status-label">教师连接</span>
                      <span :class="['status-indicator', isTeacherConnected ? 'connected' : 'disconnected']">
                        {{ isTeacherConnected ? '已连接' : '未连接' }}
                      </span>
                    </div>
                    <div class="status-item">
                      <span class="status-label">连接时长</span>
                      <span class="status-value">{{ connectionDuration }}</span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- 任务面板 -->
          <div
            v-if="activeMenu === 'tasks'"
            class="panel-content tasks-panel"
          >
            <div class="panel-header">
              <span class="header-icon">📋</span>
              <h2>我的任务</h2>
            </div>
            <div class="panel-body">
              <div class="task-list">
                <div
                  v-for="task in tasks"
                  :key="task.id"
                  class="task-card"
                  :class="{ completed: task.completed }"
                >
                  <div class="task-card-header">
                    <span class="task-icon">{{ task.completed ? '✅' : '📝' }}</span>
                    <div class="task-title">
                      {{ task.title }}
                    </div>
                    <el-tag
                      :type="task.completed ? 'success' : 'warning'"
                      size="small"
                    >
                      {{ task.completed ? '已完成' : '进行中' }}
                    </el-tag>
                  </div>
                  <div class="task-desc">
                    {{ task.description }}
                  </div>
                  <div class="task-actions">
                    <el-button
                      v-if="!task.completed"
                      type="primary"
                      size="small"
                      class="submit-btn"
                      @click="submitTask(task)"
                    >
                      📤 提交
                    </el-button>
                    <span
                      v-else
                      class="completed-badge"
                    >✓ 已完成</span>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- 聊天面板 -->
          <div
            v-if="activeMenu === 'chat'"
            class="panel-content chat-panel"
          >
            <div class="panel-header">
              <span class="header-icon">💬</span>
              <h2>课堂聊天</h2>
            </div>
            <div class="panel-body chat-body">
              <div
                ref="chatMessagesRef"
                class="chat-messages"
              >
                <div
                  v-for="(msg, index) in chatMessages"
                  :key="index"
                  :class="['chat-message', msg.fromMe ? 'my-message' : 'other-message']"
                >
                  <div class="message-avatar">
                    {{ msg.fromMe ? '👨‍🎓' : '👩‍🏫' }}
                  </div>
                  <div class="message-body">
                    <div class="message-header">
                      <span class="message-sender">{{ msg.sender }}</span>
                      <span class="message-time">{{ msg.time }}</span>
                    </div>
                    <div class="message-content">
                      {{ msg.content }}
                    </div>
                  </div>
                </div>
              </div>
              <div class="chat-input-area">
                <el-input
                  v-model="newMessage"
                  placeholder="输入消息..."
                  size="large"
                  class="message-input"
                  @keyup.enter="sendMessage"
                >
                  <template #append>
                    <el-button
                      type="primary"
                      @click="sendMessage"
                    >
                      📤 发送
                    </el-button>
                  </template>
                </el-input>
              </div>
            </div>
          </div>

          <!-- 记录面板 -->
          <div
            v-if="activeMenu === 'records'"
            class="panel-content records-panel"
          >
            <div class="panel-header">
              <span class="header-icon">📊</span>
              <h2>学习记录</h2>
            </div>
            <div class="panel-body">
              <el-table
                :data="records"
                style="width: 100%"
                class="records-table"
              >
                <el-table-column
                  prop="date"
                  label="日期"
                  width="120"
                >
                  <template #default="{ row }">
                    <span class="date-cell">📅 {{ row.date }}</span>
                  </template>
                </el-table-column>
                <el-table-column
                  prop="duration"
                  label="时长"
                  width="100"
                >
                  <template #default="{ row }">
                    <span class="duration-cell">⏱️ {{ row.duration }}</span>
                  </template>
                </el-table-column>
                <el-table-column
                  prop="tasks"
                  label="完成任务"
                >
                  <template #default="{ row }">
                    <span class="tasks-cell">📝 {{ row.tasks }}</span>
                  </template>
                </el-table-column>
                <el-table-column
                  prop="score"
                  label="得分"
                  width="100"
                >
                  <template #default="{ row }">
                    <el-tag
                      :type="getScoreType(row.score)"
                      size="small"
                    >
                      🏆 {{ row.score }}分
                    </el-tag>
                  </template>
                </el-table-column>
              </el-table>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 摄像头预览弹窗 -->
    <el-dialog
      v-model="cameraDialogVisible"
      title="📷 摄像头预览"
      width="720px"
      align-center
      destroy-on-close
      @close="stopCameraPreview"
    >
      <div class="camera-preview-body">
        <video
          ref="cameraPreviewRef"
          class="camera-preview-video"
          autoplay
          muted
          playsinline
        />
        <div
          v-if="!cameraPreviewStream"
          class="camera-preview-placeholder"
        >
          <span>🚫 摄像头未启动</span>
        </div>
      </div>
      <div
        v-if="cameraDevices.length"
        class="camera-device-select"
      >
        <span class="camera-select-label">摄像头设备：</span>
        <el-select
          v-model="selectedCameraDevice"
          size="default"
          style="width: 320px"
          @change="onCameraDeviceChange"
        >
          <el-option
            v-for="dev in cameraDevices"
            :key="dev.deviceId"
            :label="dev.label || '未命名设备'"
            :value="dev.deviceId"
          />
        </el-select>
      </div>
      <template #footer>
        <el-button
          type="primary"
          @click="closeCameraDialog"
        >
          关闭
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, watch, onMounted, onUnmounted, nextTick } from 'vue';
import ForcedLivePlayer from '../components/ForcedLivePlayer.vue';
import apiService from '../services/apiService';
import examSessionService, { EXAM_EVENTS } from '../services/examSessionService';
import { SOPStateMachine } from '../services/sopStateMachine';
import { SOPScoringEngine } from '../services/sopScoringEngine';
import { RealDetectionService } from '../services/realDetectionService';
import { MockDetectionService } from '../services/mockDetectionService';
import { ElMessage } from 'element-plus';

import {
  minimizeWindow,
  maximizeWindow,
  closeApp,
  setFullscreen,
  setAlwaysOnTop
} from '../utils/tauri-api.js';
import { createRecordingFileWriter, generateVideoFilename } from '../utils/video-management-api';
import { UploadQueueManager } from '../services/uploadQueueManager';
import { sha256 } from '../services/videoUploadService';

const activeMenu = ref('connect');
const videoRef = ref(null);
const chatMessagesRef = ref(null);
const isConnected = ref(false);
const connecting = ref(false);
const cameraEnabled = ref(true);
const micEnabled = ref(true);
const isHandRaised = ref(false);
const newMessage = ref('');

// 强制直播相关
const showForcedLive = ref(false);
const liveUrl = ref('');
const liveFlvUrl = ref('');
const liveWsFlvUrl = ref('');
const liveWebrtcUrl = ref('');
const liveMjpegUrl = ref('');
const liveMode = ref('');  // tcp / rtmp / auto
const liveTitle = ref('');
const teacherInfo = reactive({
  name: '',
  id: ''
});
const exitCredentials = reactive({
  username: 'admin',
  password: 'admin123'
});

// ==================== 考试会话状态（与教师端共享） ====================
// 通过 server.js 的 /api/exam/* 读取、通过 WS 广播事件同步
const examCurrent = ref(null);      // 考试会话公共快照 { running, loginAllowed, title, subject, durationMinutes, maxParticipants, enrolledCount, participants, sop }
const myExamStudent = ref(null);    // 当前学生登录信息 { studentNo, name, gender, className }
const examMode = ref('normal');     // normal=未开考(直播) | login=开考待登录 | exam=考试中 | submitted=已提交
const examLoading = ref(false);     // 登录请求中
const examLoginForm = reactive({ studentNo: '', idCard: '' });

// ==================== 学生端考试执行流程 ====================
const examVideoRef = ref(null);       // 考试摄像头画面
const examCurrentStep = ref(null);    // 当前步骤对象（SOP step）
const examElapsed = ref(0);           // 已用秒数
const examScore = ref(0);             // 实时得分
const examCompletedCount = ref(0);    // 已完成步骤数
const examViolations = ref([]);       // 违规记录
const examStarted = ref(false);       // 本次考试是否已开始执行
const examSubmitting = ref(false);    // 成绩提交中
const examResult = ref(null);         // 提交结果 { score, report }
const examDetectionMode = ref('real');// real=真实摄像头 | mock=摄像头不可用时回退模拟
const examInitializing = ref(false);  // 考试初始化中（防止重复初始化/重复开摄像头）

let examStream = null;                // 摄像头 MediaStream
let examStateMachine = null;          // SOPStateMachine
let examScoringEngine = null;         // SOPScoringEngine
let examDetection = null;             // RealDetectionService / MockDetectionService
let examTimer = null;                 // 秒级计时器

// ==================== 考试视频录制 + 断网续传 ====================
const examRecording = ref(false);           // 是否正在录制
const examUploadProgress = ref({            // 上传进度
  uploadedChunks: 0,
  totalChunks: 0,
  uploadedBytes: 0,
  pendingChunks: 0,
  status: 'idle'                            // idle | uploading | offline | pending | completed | destroyed
});
const examRecordingTime = ref(0);           // 录制时长（秒）
let examMediaRecorder = null;               // MediaRecorder 实例
let examRecordingWriter = null;             // 本地分片写入器
let examUploadQueue = null;                 // 上传队列管理器
let examChunkIndex = 0;                     // 当前分片序号
let examRecordingStartTime = 0;             // 录制开始时间戳
let examRecordingTimer = null;              // 录制计时器
let examRecordingFilename = '';             // 当前录制文件名

// ==================== 摄像头预览弹窗 ====================
const cameraDialogVisible = ref(false);
const cameraPreviewRef = ref(null);
const cameraPreviewStream = ref(null);
const cameraDevices = ref([]);
const selectedCameraDevice = ref('');

// 查询单个步骤的执行状态（pending/active/completed/failed/skipped）
const getExamStepStatus = (step) => {
  if (!examStateMachine || !examStateMachine.stepStates) { return 'pending'; }
  const state = examStateMachine.stepStates.get(step.id);
  return state ? state.status : 'pending';
};

// 未开考默认全屏置顶接收教师直播；进入登录/考试/提交后退出全屏置顶，便于学生操作
const enterFullscreenPin = async () => {
  try {
    if (window.__TAURI__) {
      await setFullscreen(true);
      await setAlwaysOnTop(true);
    }
  } catch (e) {
    console.debug('[学生端] 进入全屏置顶失败（非 Tauri 环境忽略）:', e?.message);
  }
};

const exitFullscreenPin = async () => {
  try {
    if (window.__TAURI__) {
      await setFullscreen(false);
      await setAlwaysOnTop(false);
    }
  } catch (e) {
    console.debug('[学生端] 退出全屏置顶失败（非 Tauri 环境忽略）:', e?.message);
  }
};

// 根据考试模式自动切换全屏置顶状态（normal=未开考 → 全屏置顶看直播）
watch(examMode, (mode) => {
  if (mode === 'normal') {
    enterFullscreenPin();
  } else {
    exitFullscreenPin();
  }
});

// 应用考试会话快照：根据 running / 登录态推导学生端模式
const applyExamSnapshot = (snap) => {
  examCurrent.value = snap || null;
  if (!snap || !snap.running) {
    // 未开考或已收卷：回到正常直播模式（清空登录态并释放考试资源）
    myExamStudent.value = null;
    examMode.value = 'normal';
    cleanupStudentExam();
    return;
  }
  // 已开考：未登录则进入登录界面；已登录保持考试/提交状态
  if (!myExamStudent.value && examMode.value !== 'exam' && examMode.value !== 'submitted') {
    examMode.value = 'login';
  }
};

// 释放本次考试占用的摄像头/检测/计时资源（收卷回到直播 / 组件卸载时使用）
const cleanupStudentExam = () => {
  stopExamTimer();
  cleanupExamRecording();
  closeExamCamera();
  if (examDetectionMode.value === 'real' && examDetection) {
    examDetection.destroy();
  } else if (examDetection && examDetection.stopAutoDetection) {
    examDetection.stopAutoDetection();
  }
  examDetection = null;
  examStateMachine = null;
  examScoringEngine = null;
  examStarted.value = false;
  examResult.value = null;
  examInitializing.value = false;
};

// ==================== 学生端考试执行 ====================

// 学号 + 身份证号登录考试（教师端放开登录权限后才能成功）
const handleExamLogin = async () => {
  const studentNo = examLoginForm.studentNo.trim();
  const idCard = examLoginForm.idCard.trim();
  if (!studentNo || !idCard) {
    ElMessage.warning('请输入学号和身份证号');
    return;
  }
  if (!examCurrent.value || !examCurrent.value.running) {
    ElMessage.warning('当前没有进行中的考试');
    return;
  }
  examLoading.value = true;
  try {
    const data = await examSessionService.login(studentNo, idCard);
    myExamStudent.value = (data && data.student) || { studentNo, name: studentNo, gender: '', className: '' };
    examMode.value = 'exam';
    ElMessage.success(`登录成功，欢迎 ${myExamStudent.value.name || studentNo}`);
    await initStudentExam();
  } catch (e) {
    const map = {
      LOGIN_NOT_ALLOWED: '登录尚未开放，请等待教师开考',
      STUDENT_NOT_FOUND: '学号不在本次考试名单中，请联系教师',
      ID_CARD_MISMATCH: '身份证号与名单不符，请核对后重试',
      LIMIT_REACHED: '参加人数已达上限'
    };
    ElMessage.error(map[e.code] || e.message || '登录失败');
  } finally {
    examLoading.value = false;
  }
};

// 登录成功后初始化检测服务（摄像头 + SOP 状态机 + 评分引擎）
const initStudentExam = async () => {
  if (examInitializing.value) { return; }
  const sop = examCurrent.value && examCurrent.value.sop;
  if (!sop || !sop.steps || sop.steps.length === 0) {
    ElMessage.error('教师尚未下发考试步骤（SOP），请联系教师');
    return;
  }

  examInitializing.value = true;
  try {
    examStateMachine = new SOPStateMachine(sop);
    examScoringEngine = new SOPScoringEngine(sop);
    examViolations.value = [];
    examElapsed.value = 0;
    examScore.value = 0;
    examCompletedCount.value = 0;
    examCurrentStep.value = null;
    examResult.value = null;

    // 步骤切换时同步真实检测服务的当前步骤索引
    if (examStateMachine) {
      examStateMachine.on('step_completed', () => {
        refreshExamProgress();
      });
      examStateMachine.on('step_failed', (data) => {
        examViolations.value = examStateMachine.getViolations();
        ElMessage.warning(`步骤未通过：${data.reason || '检测失败'}`);
        refreshExamProgress();
      });
    }

    // 摄像头（真实检测模式）
    const streamOk = await openExamCamera();
    if (streamOk) {
      examDetectionMode.value = 'real';
      examDetection = new RealDetectionService(examVideoRef.value, sop);
      await examDetection.initialize();
      examDetection.onEventDetected((event) => {
        if (examStateMachine) {
          examStateMachine.handleDetectedEvent(event);
        }
      });
      examDetection.onStepChanged = null; // 由下方 watch 同步索引
    } else {
      // 摄像头不可用：回退到模拟检测模式，保证考试流程可走通
      examDetectionMode.value = 'mock';
      examDetection = new MockDetectionService();
      examDetection.onEventDetected((event) => {
        if (examStateMachine) {
          examStateMachine.handleDetectedEvent(event);
        }
      });
    }
  } catch (e) {
    console.error('[学生端] 初始化考试失败:', e);
    ElMessage.error('考试初始化失败：' + (e?.message || '未知错误'));
  } finally {
    examInitializing.value = false;
  }
};

// 打开本机摄像头（考试画面），失败返回 false
const openExamCamera = async () => {
  try {
    const stream = await navigator.mediaDevices.getUserMedia({
      video: {
        width: { ideal: 640 },
        height: { ideal: 480 },
        facingMode: 'user'
      },
      audio: false
    });
    examStream = stream;
    if (examVideoRef.value) {
      examVideoRef.value.srcObject = stream;
      try {
        await examVideoRef.value.play();
      } catch (playErr) {
        console.warn('[学生端] video.play() 被阻止:', playErr?.message);
      }
    }
    return true;
  } catch (e) {
    console.warn('[学生端] 摄像头开启失败，回退模拟模式:', e?.message);
    return false;
  }
};

// 开始执行考试（按 SOP 步骤逐一检测）
const startStudentExam = async () => {
  if (examInitializing.value) {
    ElMessage.info('考试正在初始化，请稍候…');
    return;
  }
  if (!examStateMachine) {
    await initStudentExam();
  }
  if (!examStateMachine) {
    return;
  }
  try {
    examStateMachine.start();
    examStarted.value = true;
    updateDetectorStep();
    startExamTimer();

    // 启动摄像头录制（边录边传 + 断网续传 + 本地双冗余）
    await startExamRecording();

    if (examDetectionMode.value === 'real' && examDetection) {
      await examDetection.start();
      ElMessage.success('考试已开始，请按屏幕右侧步骤依次完成操作');
    } else if (examDetection) {
      examDetection.startAutoDetection();
      ElMessage.success('考试已开始（模拟检测模式），请按屏幕右侧步骤依次完成操作');
    }
  } catch (e) {
    console.error('[学生端] 开始考试失败:', e);
    ElMessage.error('开始考试失败：' + (e?.message || '未知错误'));
  }
};

// 将 SOP 状态机当前步骤同步给真实检测服务
const updateDetectorStep = () => {
  if (!examStateMachine) { return; }
  const step = examStateMachine.getCurrentStep();
  examCurrentStep.value = step || null;
  if (examDetection && examDetectionMode.value === 'real' && examStateMachine.sop) {
    const idx = examStateMachine.sop.steps.findIndex((s) => s.id === step.id);
    if (idx >= 0) {
      examDetection.setCurrentStepIndex(idx);
    }
  }
};

// 刷新界面上的实时进度（得分/完成步骤/违规）
const refreshExamProgress = () => {
  if (!examStateMachine) { return; }
  examScore.value = examStateMachine.calculateTotalScore();
  examCompletedCount.value = examStateMachine.stepStates
    ? [...examStateMachine.stepStates.values()].filter((s) => s.status === 'completed').length
    : 0;
  examViolations.value = examStateMachine.getViolations();
  examCurrentStep.value = examStateMachine.getCurrentStep() || null;
  updateDetectorStep();
};

const startExamTimer = () => {
  stopExamTimer();
  examTimer = setInterval(() => {
    examElapsed.value++;
    refreshExamProgress();
  }, 1000);
};

const stopExamTimer = () => {
  if (examTimer) {
    clearInterval(examTimer);
    examTimer = null;
  }
};

// 生成评分报告（与教师端 SOPExecutionPanel 一致）
const buildExamReport = () => {
  if (!examStateMachine || !examScoringEngine) { return null; }
  const executionData = {
    stepResults: [...examStateMachine.stepStates.entries()].map(([stepId, state]) => ({
      stepId,
      status: state.status,
      events: state.detectedEvents || [],
      violations: state.violations || [],
      confidence: (state.detectedEvents && state.detectedEvents.length)
        ? state.detectedEvents.reduce((sum, e) => sum + (e.confidence || 1.0), 0) / state.detectedEvents.length
        : 1.0,
      completionRatio: state.status === 'completed' ? 1.0 : (state.status === 'partial' ? 0.5 : 0)
    })),
    violations: examStateMachine.getViolations(),
    duration: examElapsed.value,
    startTime: examStateMachine.startTime,
    endTime: examStateMachine.endTime
  };
  return examScoringEngine.calculateScore(executionData);
};

// 停止检测与状态机（提交前收尾）
const stopStudentExam = () => {
  stopExamTimer();
  if (examStateMachine) {
    try { examStateMachine.stop(); } catch (e) { /* 未启动时忽略 */ }
  }
  if (examDetectionMode.value === 'real' && examDetection) {
    examDetection.stop();
  } else if (examDetection) {
    examDetection.stopAutoDetection();
  }
};

// 提交考试成绩（得分 + 完整评分报告 + 视频上传）
const submitStudentExam = async () => {
  if (examSubmitting.value) { return; }
  if (!myExamStudent.value) {
    ElMessage.warning('登录状态已失效，请重新登录');
    return;
  }
  stopStudentExam();
  const report = buildExamReport();
  const score = Math.round(report ? report.totalScore : examStateMachine?.calculateTotalScore() || 0);
  examSubmitting.value = true;

  // 停止录制并等待视频上传完成（最长 30s）
  let videoUploaded = false;
  try {
    const { uploadResult } = await stopExamRecording(30000);
    videoUploaded = !!uploadResult;
  } catch (e) {
    console.error('[学生端] 视频上传未完成:', e.message);
  }

  try {
    await examSessionService.submit(myExamStudent.value.studentNo, score, report);
    examResult.value = { score, report, videoUploaded };
    examMode.value = 'submitted';
    if (videoUploaded) {
      ElMessage.success(`成绩已提交（${score} 分），考试视频已上传`);
    } else {
      ElMessage.warning(`成绩已提交（${score} 分），视频未完全上传，本地已保存`);
    }
  } catch (e) {
    examSubmitting.value = false;
    ElMessage.error('提交失败：' + (e?.message || '请稍后重试'));
  }
};

// 重置本次考试（重新开始 / 再次尝试）
const resetStudentExam = () => {
  stopExamTimer();
  cleanupExamRecording();
  if (examDetectionMode.value === 'real' && examDetection) {
    examDetection.destroy();
  } else if (examDetection) {
    examDetection.stopAutoDetection();
    if (examDetection.clearEvents) { examDetection.clearEvents(); }
  }
  examDetection = null;
  examStarted.value = false;
  examElapsed.value = 0;
  examScore.value = 0;
  examCompletedCount.value = 0;
  examViolations.value = [];
  examCurrentStep.value = null;
  examResult.value = null;
  examStateMachine = null;
  examScoringEngine = null;
  initStudentExam();
};

// 释放摄像头（组件卸载 / 考试结束）
const closeExamCamera = () => {
  if (examStream) {
    examStream.getTracks().forEach((t) => t.stop());
    examStream = null;
  }
};

// ==================== 考试视频录制 + 边录边传 + 断网续传 ====================

/**
 * 开始录制考试摄像头画面
 *
 * 流程：
 *   1. 生成文件名 → 创建本地分片写入器（双冗余兜底）
 *   2. 创建 UploadQueueManager（断网续传队列）
 *   3. 启动 MediaRecorder（5s timeslice → ondataavailable 分片到达）
 *   4. 每个分片：写入本地 + 入队上传
 */
const startExamRecording = async () => {
  if (!examStream) {
    console.warn('[考试录制] 摄像头未开启，跳过录制');
    return false;
  }
  try {
    // 生成文件名
    const studentNo = myExamStudent.value?.studentNo || 'unknown';
    const timestamp = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
    examRecordingFilename = `exam_${studentNo}_${timestamp}.webm`;

    // 创建本地分片写入器（finish 时自动触发 create_redundant_copy 双冗余）
    examRecordingWriter = await createRecordingFileWriter(examRecordingFilename);

    // 创建上传队列
    examUploadQueue = new UploadQueueManager({
      studentNo,
      filename: examRecordingFilename,
      onProgress: (progress) => {
        examUploadProgress.value = progress;
      },
    });

    // 启动 MediaRecorder
    const mimeType = MediaRecorder.isTypeSupported('video/webm;codecs=vp9')
      ? 'video/webm;codecs=vp9'
      : 'video/webm;codecs=vp8';
    examMediaRecorder = new MediaRecorder(examStream, { mimeType, videoBitsPerSecond: 500000 });
    examChunkIndex = 0;

    examMediaRecorder.ondataavailable = (event) => {
      if (event.data && event.data.size > 0) {
        const chunkBlob = event.data;
        // 写入本地文件（双冗余兜底）
        if (examRecordingWriter) {
          examRecordingWriter.append(chunkBlob);
        }
        // 入队上传（断网时缓存，网络恢复后续传）
        if (examUploadQueue) {
          examUploadQueue.enqueueChunk(examChunkIndex, chunkBlob);
        }
        examChunkIndex++;
      }
    };

    examMediaRecorder.onstop = () => {
      console.log('[考试录制] MediaRecorder 已停止');
    };

    examMediaRecorder.onerror = (e) => {
      console.error('[考试录制] MediaRecorder 错误:', e);
    };

    examMediaRecorder.start(5000); // 5s 分片
    examRecording.value = true;
    examRecordingStartTime = Date.now();
    examRecordingTime.value = 0;

    // 录制计时器
    examRecordingTimer = setInterval(() => {
      examRecordingTime.value = Math.floor((Date.now() - examRecordingStartTime) / 1000);
    }, 1000);

    console.log(`[考试录制] 开始录制: ${examRecordingFilename}`);
    return true;
  } catch (e) {
    console.error('[考试录制] 启动录制失败:', e);
    examRecording.value = false;
    return false;
  }
};

/**
 * 停止录制并完成上传
 *
 * 流程：
 *   1. 停止 MediaRecorder
 *   2. 定稿本地文件（触发 create_redundant_copy 双冗余）
 *   3. 计算整文件 SHA-256
 *   4. 等待上传队列清空 → completeUpload 合并校验
 *
 * @param {number} timeoutMs - 等待上传完成的超时时间
 * @returns {Promise<{localFile: Object, uploadResult: Object|null}>}
 */
const stopExamRecording = async (timeoutMs = 30000) => {
  if (!examMediaRecorder) {
    return { localFile: null, uploadResult: null };
  }

  // 停止计时器
  if (examRecordingTimer) {
    clearInterval(examRecordingTimer);
    examRecordingTimer = null;
  }

  const durationSec = examRecordingTime.value;

  // 停止 MediaRecorder（等待 onstop 触发）
  const stopPromise = new Promise((resolve) => {
    if (examMediaRecorder.state === 'inactive') {
      resolve();
    } else {
      examMediaRecorder.onstop = () => resolve();
      examMediaRecorder.stop();
    }
  });
  await stopPromise;
  examRecording.value = false;

  let localFile = null;
  let uploadResult = null;

  // 定稿本地文件（触发双冗余）
  if (examRecordingWriter) {
    try {
      localFile = await examRecordingWriter.finish('exam_camera', durationSec);
      console.log('[考试录制] 本地文件定稿:', localFile);
    } catch (e) {
      console.error('[考试录制] 本地文件定稿失败:', e);
    }
  }

  // 完成上传
  if (examUploadQueue && examChunkIndex > 0) {
    try {
      examUploadQueue.markComplete(examChunkIndex);
      // 计算整文件 SHA-256（从本地文件读取）
      let fileHash = '';
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const filePath = localFile?.file_path || '';
        if (filePath) {
          fileHash = await invoke('compute_file_sha256', { filePath });
        }
      } catch (e) {
        console.warn('[考试录制] 计算文件 SHA-256 失败，跳过整文件校验:', e.message);
      }
      uploadResult = await examUploadQueue.finalize(fileHash, durationSec, timeoutMs);
      console.log('[考试录制] 上传完成:', uploadResult);
    } catch (e) {
      console.error('[考试录制] 上传完成失败:', e.message);
      examUploadProgress.value = { ...examUploadProgress.value, status: 'failed' };
    }
  }

  return { localFile, uploadResult };
};

/**
 * 清理录制资源（不等待上传完成）
 */
const cleanupExamRecording = () => {
  if (examRecordingTimer) {
    clearInterval(examRecordingTimer);
    examRecordingTimer = null;
  }
  if (examMediaRecorder && examMediaRecorder.state !== 'inactive') {
    try { examMediaRecorder.stop(); } catch { /* ignore */ }
  }
  examMediaRecorder = null;
  examRecordingWriter = null;
  if (examUploadQueue) {
    examUploadQueue.destroy();
    examUploadQueue = null;
  }
  examRecording.value = false;
};

// 录制相关
const isRecordingLive = ref(false);
const isRecordingCamera = ref(false);
const recordingLiveTime = ref(0);
const recordingCameraTime = ref(0);
let recordingLiveInterval = null;
let recordingCameraInterval = null;

// 远程桌面相关方法
const generatePassword = () => {
  const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
  let password = '';
  for (let i = 0; i < 8; i++) {
    password += chars.charAt(Math.floor(Math.random() * chars.length));
  }
  return password;
};

const remoteSettings = reactive({
  desktopEnabled: false,
  cameraEnabled: false,
  audioEnabled: false,
  desktopPassword: generatePassword(),
  cameraDevice: '内置摄像头',
  audioDevice: '内置麦克风'
});

const isTeacherConnected = ref(false);
const connectionDuration = ref('00:00:00');
let connectionTimer = null;

const studentInfo = reactive({});

const connection = reactive({
  serverIP: window.location.hostname || '127.0.0.1',
  serverPort: '8082',
  studentId: '',
  password: ''
});

const isDiscovering = ref(false);
let discoveryTimeout = null;
let discoveryUnlisten = null;

const loadConnectionConfig = () => {
  try {
    const saved = localStorage.getItem('student_connection_config');
    if (saved) {
      const cfg = JSON.parse(saved);
      if (cfg.serverIP) { connection.serverIP = cfg.serverIP; }
      if (cfg.serverPort) { connection.serverPort = cfg.serverPort; }
      if (cfg.studentId) { connection.studentId = cfg.studentId; }
      if (cfg.password) { connection.password = cfg.password; }
      console.log('[学生端] 已加载保存的连接配置:', cfg.serverIP + ':' + cfg.serverPort);
    }
  } catch (e) {
    console.warn('[学生端] 加载连接配置失败:', e);
  }
};

const saveConnectionConfig = () => {
  try {
    localStorage.setItem('student_connection_config', JSON.stringify({
      serverIP: connection.serverIP,
      serverPort: connection.serverPort,
      studentId: connection.studentId,
      password: connection.password
    }));
  } catch (e) {
    console.warn('[学生端] 保存连接配置失败:', e);
  }
};

const startDiscovery = async () => {
  if (isDiscovering.value) { return; }
  isDiscovering.value = true;
  console.log('[学生端] 启动自动发现教师端...');

  try {
    if (window.__TAURI__) {
      const { invoke } = await import('@tauri-apps/api/core');
      const { listen } = await import('@tauri-apps/api/event');

      await invoke('start_auto_discovery');

      let resolved = false;
      discoveryUnlisten = await listen('server-discovered', (event) => {
        const data = event.payload;
        if (data && data.ip && !resolved) {
          resolved = true;
          console.log(`[学生端] 自动发现教师端: ${data.ip}:${data.port}`);
          connection.serverIP = data.ip;
          connection.serverPort = String(data.port || 8082);
          saveConnectionConfig();
          invoke('stop_auto_discovery').catch(() => {});
          if (discoveryUnlisten) { discoveryUnlisten(); discoveryUnlisten = null; }
          if (discoveryTimeout) { clearTimeout(discoveryTimeout); discoveryTimeout = null; }
          isDiscovering.value = false;
          ElMessage.success(`已发现并连接教师端: ${data.ip}:${data.port || 8082}`);
          handleConnect();
        }
      });

      discoveryTimeout = setTimeout(() => {
        if (!resolved) {
          resolved = true;
          console.log('[学生端] 自动发现超时，使用已保存配置连接');
          isDiscovering.value = false;
          invoke('stop_auto_discovery').catch(() => {});
          if (discoveryUnlisten) { discoveryUnlisten(); discoveryUnlisten = null; }
          handleConnect();
        }
      }, 10000);
    } else {
      isDiscovering.value = false;
      handleConnect();
    }
  } catch (e) {
    console.warn('[学生端] 自动发现失败:', e);
    isDiscovering.value = false;
    handleConnect();
  }
};

const menuItems = [
  { key: 'connect', label: '连接', icon: '🔌' },
  { key: 'remote', label: '远程设置', icon: '🖥️' },
  { key: 'tasks', label: '任务', icon: '📋' },
  { key: 'chat', label: '聊天', icon: '💬' },
  { key: 'records', label: '记录', icon: '📊' }
];

const tasks = ref([]);

const chatMessages = ref([]);

const records = ref([]);

const toggleCamera = () => {
  cameraEnabled.value = !cameraEnabled.value;
  openCameraDialog();
};

const openCameraDialog = async () => {
  cameraDialogVisible.value = true;
  await nextTick();
  await refreshCameraDevices();
  await startCameraPreview();
};

const closeCameraDialog = () => {
  stopCameraPreview();
  cameraDialogVisible.value = false;
};

const refreshCameraDevices = async () => {
  try {
    await navigator.mediaDevices.getUserMedia({ video: true });
    const devices = await navigator.mediaDevices.enumerateDevices();
    cameraDevices.value = devices.filter(d => d.kind === 'videoinput');
    if (cameraDevices.value.length && !selectedCameraDevice.value) {
      selectedCameraDevice.value = cameraDevices.value[0].deviceId;
    }
  } catch (e) {
    console.warn('[学生端] 枚举摄像头设备失败:', e?.message);
    ElMessage.error('无法访问摄像头，请检查设备与权限');
  }
};

const startCameraPreview = async () => {
  try {
    stopCameraPreview();
    const constraints = {
      video: {
        width: { ideal: 640 },
        height: { ideal: 480 },
        facingMode: 'user',
        ...(selectedCameraDevice.value ? { deviceId: { exact: selectedCameraDevice.value } } : {})
      },
      audio: false
    };
    const stream = await navigator.mediaDevices.getUserMedia(constraints);
    cameraPreviewStream.value = stream;
    await nextTick();
    const video = cameraPreviewRef.value;
    if (video) {
      video.srcObject = stream;
      await video.play();
    }
  } catch (e) {
    console.warn('[学生端] 摄像头预览失败:', e?.message);
    ElMessage.error('摄像头预览失败：' + (e?.message || '未知错误'));
  }
};

const stopCameraPreview = () => {
  const stream = cameraPreviewStream.value;
  if (stream) {
    stream.getTracks().forEach(t => t.stop());
    cameraPreviewStream.value = null;
  }
  const video = cameraPreviewRef.value;
  if (video) {
    video.srcObject = null;
  }
};

const onCameraDeviceChange = async (deviceId) => {
  selectedCameraDevice.value = deviceId;
  await startCameraPreview();
};

const toggleMic = () => {
  micEnabled.value = !micEnabled.value;
};

const toggleHand = () => {
  isHandRaised.value = !isHandRaised.value;
};

const submitTask = (task) => {
  task.completed = true;
  ElMessage.success('任务已提交');
};

const sendMessage = () => {
  if (!newMessage.value.trim()) {return;}

  chatMessages.value.push({
    sender: studentInfo.name,
    content: newMessage.value,
    time: new Date().toLocaleTimeString(),
    fromMe: true
  });

  newMessage.value = '';

  nextTick(() => {
    if (chatMessagesRef.value) {
      chatMessagesRef.value.scrollTop = chatMessagesRef.value.scrollHeight;
    }
  });
};

const minimize = () => {
  minimizeWindow();
};

const maximize = () => {
  maximizeWindow();
};

const close = () => {
  closeApp();
};

const getScoreType = (score) => {
  if (score >= 90) {return 'success';}
  if (score >= 80) {return 'warning';}
  return 'danger';
};

const onRemoteDesktopToggle = (enabled) => {
  if (enabled) {
    remoteSettings.desktopPassword = generatePassword();
    ElMessage.success('远程桌面已启用，教师可以查看您的桌面');
    // 发送启用通知到服务器
    notifyRemoteDesktopChange('desktop', enabled);
  } else {
    ElMessage.info('远程桌面已禁用');
    notifyRemoteDesktopChange('desktop', enabled);
  }
};

const onCameraToggle = (enabled) => {
  if (enabled) {
    ElMessage.success('摄像头共享已启用');
    notifyRemoteDesktopChange('camera', enabled);
  } else {
    ElMessage.info('摄像头共享已禁用');
    notifyRemoteDesktopChange('camera', enabled);
  }
};

const onAudioToggle = (enabled) => {
  if (enabled) {
    ElMessage.success('音频共享已启用');
    notifyRemoteDesktopChange('audio', enabled);
  } else {
    ElMessage.info('音频共享已禁用');
    notifyRemoteDesktopChange('audio', enabled);
  }
};

const notifyRemoteDesktopChange = async (type, enabled) => {
  if (!isConnected.value) {return;}

  try {
    if (signalingWs && signalingWs.readyState === WebSocket.OPEN) {
      const message = {
        type: 'remote-desktop-change',
        sourceType: type,
        enabled: enabled,
        studentId: connection.studentId || '',
        timestamp: Date.now()
      };
      signalingWs.send(JSON.stringify(message));
      console.log(`[Student] 远程${type}状态变更已发送: ${enabled ? '启用' : '禁用'}`);
    } else {
      console.warn(`[Student] 信令服务器未连接，无法发送远程${type}状态变更`);
    }
  } catch (error) {
    console.error('通知服务器失败:', error);
  }
};

const startConnectionTimer = () => {
  if (connectionTimer) {return;}
  let seconds = 0;
  connectionTimer = setInterval(() => {
    seconds++;
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    const s = seconds % 60;
    connectionDuration.value = `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
  }, 1000);
};

const stopConnectionTimer = () => {
  if (connectionTimer) {
    clearInterval(connectionTimer);
    connectionTimer = null;
  }
  connectionDuration.value = '00:00:00';
};

// 强制直播相关方法
const onLiveConnected = () => {
  console.log('已连接到教师直播');
  isConnected.value = true;
};

const onLiveDisconnected = () => {
  console.log('与教师直播断开连接');
  isConnected.value = false;
  showForcedLive.value = false;
};

const onSubtitleChanged = (subtitle) => {
  console.log('字幕更新:', subtitle);
};

const onRecordingChanged = (data) => {
  console.log('录制状态改变:', data);
  if (data.type === 'live') {
    isRecordingLive.value = data.isRecording;
    if (data.isRecording) {
      startRecordingTimer('live');
    } else {
      stopRecordingTimer('live');
    }
  } else if (data.type === 'camera') {
    isRecordingCamera.value = data.isRecording;
    if (data.isRecording) {
      startRecordingTimer('camera');
    } else {
      stopRecordingTimer('camera');
    }
  }
};

const startRecordingTimer = (type) => {
  if (type === 'live' && !recordingLiveInterval) {
    recordingLiveInterval = setInterval(() => {
      recordingLiveTime.value++;
    }, 1000);
  } else if (type === 'camera' && !recordingCameraInterval) {
    recordingCameraInterval = setInterval(() => {
      recordingCameraTime.value++;
    }, 1000);
  }
};

const stopRecordingTimer = (type) => {
  if (type === 'live' && recordingLiveInterval) {
    clearInterval(recordingLiveInterval);
    recordingLiveInterval = null;
    recordingLiveTime.value = 0;
  } else if (type === 'camera' && recordingCameraInterval) {
    clearInterval(recordingCameraInterval);
    recordingCameraInterval = null;
    recordingCameraTime.value = 0;
  }
};

const formatTime = (seconds) => {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  return `${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
};

const handleConnect = async () => {
  connecting.value = true;

  try {
    // 🎯 通过 Tauri 事件监听直播流信息（替代不存在的 /api/live/status 路由）
    const { listen } = await import('@tauri-apps/api/event');
    let streamInfo = null;

    // 等待教师端广播流信息（超时 3 秒）
    const unlisten = await listen('live-stream-started', (event) => {
      streamInfo = event.payload.streamInfo;
      console.log('[学生端] 接收到直播流信息:', streamInfo);
    });

    // 超时后自动取消监听
    setTimeout(() => { unlisten(); }, 3000);

    isConnected.value = true;
    showForcedLive.value = true;
    liveUrl.value = `ws://${connection.serverIP}:${connection.serverPort || 8080}/live`;

    if (streamInfo) {
      // 接收到真实流地址，直接使用
      const mode = streamInfo.mode || '';
      liveMode.value = mode;
      liveFlvUrl.value = streamInfo.flv_url || '';
      liveWsFlvUrl.value = streamInfo.ws_flv_url || '';
      liveWebrtcUrl.value = streamInfo.webrtc_url || '';
      // TCP/MJPEG 地址
      liveMjpegUrl.value = streamInfo.mjpeg_url || '';

      // 如果是 TCP 模式，使用教师端返回的地址
      if (mode === 'tcp' && streamInfo.teacher_ip && streamInfo.port) {
        const ip = streamInfo.teacher_ip;
        const port = streamInfo.port;
        liveMjpegUrl.value = `http://${ip}:${port}/live/canvas.mjpeg`;
        console.log('[学生端] TCP 模式，MJPEG 地址:', liveMjpegUrl.value);
      }
    } else {
      // 服务端未返回流信息，使用 ZLMediaKit 默认地址（流 ID = canvas，HTTP端口80）
      const zlmPort = 80;
      liveFlvUrl.value = `http://${connection.serverIP}:${zlmPort}/live/canvas.live.flv`;
      liveWsFlvUrl.value = `ws://${connection.serverIP}:${zlmPort}/live/canvas.live.flv`;
      liveWebrtcUrl.value = `http://${connection.serverIP}:${zlmPort}/index/api/webrtc?app=live&stream=canvas&type=play`;
    }

    liveTitle.value = '教师直播';
    teacherInfo.name = '教师';
    teacherInfo.id = 'T2024001';

    // 🎯 启动信令 WebSocket（监听教师端直播开始/停止）
    connectToSignalingServer();

    // 保存连接配置，下次启动自动填充
    saveConnectionConfig();

    ElMessage.success('连接成功');
    connecting.value = false;
  } catch (error) {
    console.error('连接失败:', error);
    connecting.value = false;
    isConnected.value = false;
    ElMessage.error('连接失败');
  }
};

// 从后端加载当前学生信息、任务、聊天记录、学习记录
// API 不可用时保持空状态（不注入任何模拟数据）
const loadStudentData = async (studentId) => {
  // 优先使用显式传入的 studentId（URL query / 连接配置），
  // 无 id 时不发请求——否则后端会返回占位的「当前学生」假数据。
  const sid = studentId || connection.studentId
  if (!sid) {
    console.debug('[Student] 未指定 studentId，跳过学生数据加载')
    return
  }
  const sidQuery = `?studentId=${encodeURIComponent(sid)}`
  // 学生基本信息
  try {
    const res = await apiService.get('/api/students/me' + sidQuery)
    const data = res?.data || res || {}
    if (data && typeof data === 'object') {
      Object.assign(studentInfo, data)
      if (data.studentId && !connection.studentId) {
        connection.studentId = data.studentId
      }
    }
  } catch (e) {
    console.debug('[Student] 加载学生信息失败，保持空状态')
  }

  // 任务 / 聊天记录 / 学习记录
  await Promise.all([
    (async () => {
      try {
        const res = await apiService.get('/api/students/me/tasks' + sidQuery)
        const data = res?.data || res
        if (Array.isArray(data)) {tasks.value = data}
      } catch (e) {
        console.debug('[Student] 加载任务失败，保持空状态')
      }
    })(),
    (async () => {
      try {
        const res = await apiService.get('/api/students/me/chat-messages' + sidQuery)
        const data = res?.data || res
        if (Array.isArray(data)) {chatMessages.value = data}
      } catch (e) {
        console.debug('[Student] 加载聊天记录失败，保持空状态')
      }
    })(),
    (async () => {
      try {
        const res = await apiService.get('/api/students/me/records' + sidQuery)
        const data = res?.data || res
        if (Array.isArray(data)) {records.value = data}
      } catch (e) {
        console.debug('[Student] 加载学习记录失败，保持空状态')
      }
    })()
  ])
}

onMounted(() => {
  // 加载保存的连接配置
  loadConnectionConfig();

  // URL ?studentId=... 优先（教师端跳转/二维码场景），其次用保存的连接配置
  const queryStudentId = new URLSearchParams(window.location.search).get('studentId')
  if (queryStudentId) {connection.studentId = queryStudentId}
  void loadStudentData(queryStudentId)

  // 拉取当前考试会话状态（教师端可能已开考）
  syncExamSession()

  // 🎯 未开考默认：全屏置顶接收教师直播画面（开考后由 watch(examMode) 退出）
  enterFullscreenPin();

  // 🎯 自动发现教师端并自动连接（发现成功或超时后调用 handleConnect）
  startDiscovery();

  return () => {
    stopRecordingTimer('live');
    stopRecordingTimer('camera');
    stopConnectionTimer();
    disconnectFromSignalingServer();
    if (discoveryTimeout) { clearTimeout(discoveryTimeout); }
    if (discoveryUnlisten) { discoveryUnlisten(); }
  };
});

onUnmounted(() => {
  // 清理考试执行资源（摄像头/检测/计时）
  cleanupStudentExam();
  disconnectFromSignalingServer();
});

// 从服务器拉取考试会话快照（启动时同步，未开考时 examMode 保持 normal）
const syncExamSession = async () => {
  try {
    const snap = await examSessionService.getSession();
    applyExamSnapshot(snap);
  } catch (e) {
    console.debug('[学生端] 拉取考试会话失败，保持默认状态:', e?.message);
  }
};

// ============================================
// 信令服务器连接（接收教师端直播流信息）
// ============================================
let signalingWs = null;
let heartbeatTimer = null;

const connectToSignalingServer = () => {
  // 延迟连接，等组件完全挂载后
  setTimeout(() => {
    try {
      const wsUrl = `ws://${connection.serverIP}:${connection.serverPort || 8082}/ws`;
      signalingWs = new WebSocket(wsUrl);

      signalingWs.onopen = () => {
        console.log('[学生端] 信令服务器已连接');

        // 发送注册消息
        const registerMsg = {
          type: 'register',
          clientId: connection.studentId || `student_${Date.now()}`,
          clientName: studentInfo.name || '学生',
          clientType: 'student'
        };
        signalingWs.send(JSON.stringify(registerMsg));
        console.log('[学生端] 已发送注册消息:', registerMsg);

        // 启动心跳（每 30 秒）
        heartbeatTimer = setInterval(() => {
          if (signalingWs && signalingWs.readyState === WebSocket.OPEN) {
            signalingWs.send(JSON.stringify({ type: 'ping' }));
          }
        }, 30000);
      };

      signalingWs.onmessage = (event) => {
        try {
          const data = JSON.parse(event.data);

          if (data.type === 'live_stream_started' && data.streamInfo) {
            // 教师端开始直播，更新流地址
            console.log('[学生端] 收到直播流信息:', data.streamInfo);
            const mode = data.mode || data.streamInfo.mode || '';
            liveMode.value = mode;
            liveFlvUrl.value = data.streamInfo.flv_url || '';
            liveWsFlvUrl.value = data.streamInfo.ws_flv_url || '';
            liveWebrtcUrl.value = data.streamInfo.webrtc_url || '';
            // TCP/MJPEG 地址
            liveMjpegUrl.value = data.streamInfo.mjpeg_url || '';

            // TCP 模式：使用教师端 IP 和端口构建 MJPEG 地址
            if (mode === 'tcp' && data.streamInfo.teacher_ip && data.streamInfo.port) {
              const ip = data.streamInfo.teacher_ip;
              const port = data.streamInfo.port;
              liveMjpegUrl.value = `http://${ip}:${port}/live/canvas.mjpeg`;
              console.log('[学生端] TCP 模式，MJPEG 地址:', liveMjpegUrl.value);
            }

            // 如果还没显示强制直播层，显示它
            if (!showForcedLive.value && isConnected.value) {
              showForcedLive.value = true;
            }
          } else if (data.type === 'live_stream_stopped') {
            // 教师端停止直播
            console.log('[学生端] 教师端已停止直播');
            showForcedLive.value = false;
          } else if (data.type === EXAM_EVENTS.SETTINGS_UPDATED) {
            // 考试设置变化（登录开关/考试信息/人数上限），只同步快照不打断当前模式
            if (data.session) { applyExamSnapshot(data.session); }
          } else if (data.type === EXAM_EVENTS.STARTED) {
            // 教师端开考：进入登录界面
            console.log('[学生端] 考试已开始，等待学生登录');
            if (data.session) { applyExamSnapshot(data.session); }
          } else if (data.type === EXAM_EVENTS.STOPPED) {
            // 教师端收卷：回到正常直播模式
            console.log('[学生端] 考试已结束');
            if (data.session) { applyExamSnapshot(data.session); }
          } else if (data.type === EXAM_EVENTS.STUDENT_LOGGED_IN || data.type === EXAM_EVENTS.SUBMITTED) {
            // 其他学生登录/提交：仅刷新参与列表计数（快照由 HTTP 接口为准）
            if (examCurrent.value) {
              examCurrent.value = { ...examCurrent.value };
            }
          }
        } catch (e) {
          // 忽略非 JSON 消息
        }
      };

      signalingWs.onerror = (error) => {
        console.warn('[学生端] 信令服务器连接失败（不影响主要功能）:', error.message);
      };

      signalingWs.onclose = () => {
        // 3 秒后尝试重连
        setTimeout(() => {
          if (!signalingWs || signalingWs.readyState === WebSocket.CLOSED) {
            connectToSignalingServer();
          }
        }, 3000);
      };
    } catch (error) {
      console.warn('[学生端] 信令服务器连接异常:', error.message);
    }
  }, 2000);
};

const disconnectFromSignalingServer = () => {
  // 清理心跳定时器
  if (heartbeatTimer) {
    clearInterval(heartbeatTimer);
    heartbeatTimer = null;
  }

  if (signalingWs) {
    signalingWs.close();
    signalingWs = null;
  }
};
</script>

<style lang="scss" scoped>
:global(html, body) {
  margin: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  overflow: hidden;
}

.student-window {
  width: 100vw;
  height: 100vh;
  background: var(--oem-app-bg, #05070C);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.title-bar {
  height: 48px;
  background: var(--oem-panel-bg, #0A0F18);
  backdrop-filter: blur(20px);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 24px;
  -webkit-app-region: drag;
  border-bottom: 1px solid var(--oem-border, #1B2432);

  .title {
    color: var(--oem-text, #D6DFE9);
    font-size: 15px;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 10px;

    .title-icon {
      font-size: 20px;
    }
  }

  .window-controls {
    display: flex;
    gap: 8px;
    -webkit-app-region: no-drag;

    .control-btn {
      width: 36px;
      height: 36px;
      border: none;
      background: var(--oem-hover, #16202E);
      color: var(--oem-text, #D6DFE9);
      border-radius: 8px;
      cursor: pointer;
      font-size: 18px;
      transition: all 0.2s;

      &:hover {
        background: var(--oem-text-dim, #7D8DA1);
        transform: scale(1.05);
      }

      &.close:hover {
        background: #EF4444;
      }
    }
  }
}

.main-container {
  flex: 1;
  display: flex;
  overflow: hidden;
}

.sidebar {
  width: 220px;
  background: var(--oem-panel-bg, #0A0F18);
  backdrop-filter: blur(20px);
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--oem-border, #1B2432);

  .logo-section {
    padding: 30px 20px;
    text-align: center;
    border-bottom: 1px solid var(--oem-border, #1B2432);

    .logo {
      font-size: 56px;
      margin-bottom: 10px;
    }

    .logo-text {
      color: var(--oem-text, #D6DFE9);
      font-size: 18px;
      font-weight: 600;
    }
  }

  .nav-menu {
    flex: 1;
    padding: 20px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;

    .nav-item {
      display: flex;
      align-items: center;
      padding: 14px 16px;
      gap: 14px;
      border: none;
      background: transparent;
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 15px;
      cursor: pointer;
      border-radius: 10px;
      transition: all 0.3s;
      font-weight: 500;

      &:hover {
        background: var(--oem-hover, #16202E);
        color: var(--oem-text, #D6DFE9);
        transform: translateX(5px);
      }

      &.active {
        background: var(--oem-primary, #3B82F6);
        color: #fff;
        box-shadow: 0 4px 15px rgba(59, 130, 246, 0.35);

        .icon {
          transform: scale(1.1);
        }
      }

      .icon {
        font-size: 22px;
        transition: transform 0.2s;
      }

      .text {
        flex: 1;
        text-align: left;
      }
    }
  }

  .user-info {
    padding: 20px;
    background: var(--oem-panel-bg-2, #0E1522);
    display: flex;
    align-items: center;
    gap: 14px;
    border-top: 1px solid var(--oem-border, #1B2432);

    .avatar {
      font-size: 42px;
      background: var(--oem-hover, #16202E);
      border-radius: 50%;
      width: 56px;
      height: 56px;
      display: flex;
      align-items: center;
      justify-content: center;
    }

    .user-details {
      flex: 1;

      .name {
        color: var(--oem-text, #D6DFE9);
        font-size: 15px;
        font-weight: 600;
        margin-bottom: 4px;
      }

      .id {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 13px;
      }
    }
  }
}

.content-wrapper {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  min-height: 0;
}

.video-section {
  flex: 0 0 auto;
  height: 58vh;
  min-height: 320px; // 增加最小高度
  padding: 16px;
  display: flex;
  align-items: center;
  justify-content: center;

  .video-container {
    width: 100%;
    max-width: 1100px;
    height: calc(100% - 70px); // 预留 70px 给按钮
    background: var(--oem-canvas-bg, #060A10);
    border-radius: 14px;
    position: relative;
    overflow: visible;
    box-shadow: 0 15px 50px rgba(0, 0, 0, 0.5);

    .video-element {
      width: 100%;
      height: 100%;
      object-fit: cover;
      border-radius: 14px;
    }

    .video-overlay {
      position: absolute;
      top: 0;
      left: 0;
      right: 0;
      bottom: 70px; // 底部留出按钮空间
      background: linear-gradient(
        to bottom,
        rgba(0,0,0,0.6) 0%,
        transparent 15%,
        transparent 55%,
        rgba(0,0,0,0.85) 100%
      );
      display: flex;
      flex-direction: column;
      justify-content: space-between;
      padding: 16px;
      pointer-events: none;
      border-radius: 14px;

      .video-status-bar {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 6px 14px;
        background: rgba(0, 0, 0, 0.6);
        border-radius: 20px;
        align-self: flex-start;
        backdrop-filter: blur(10px);
        pointer-events: auto;

        .status-indicator {
          width: 10px;
          height: 10px;
          border-radius: 50%;
          animation: pulse 2s infinite;

          &.online {
            background: #4ade80;
            box-shadow: 0 0 15px rgba(74, 222, 128, 0.6);
          }

          &.offline {
            background: #ef4444;
            box-shadow: 0 0 10px rgba(239, 68, 68, 0.5);
          }
        }

        .status-text {
          color: #fff;
          font-size: 14px;
          font-weight: 500;
        }
      }

      .video-controls-wrapper {
        position: absolute;
        bottom: -70px; // 在视频容器下方显示
        left: 0;
        right: 0;
        display: flex;
        justify-content: center;
        align-items: center;
        pointer-events: none;

        .video-controls-center {
          display: flex;
          justify-content: center;
          align-items: center;
          pointer-events: auto;

          .control-btn-group {
            display: flex;
            gap: 10px;
            background: var(--oem-panel-bg, #0A0F18);
            padding: 8px 14px;
            border-radius: 50px;
            backdrop-filter: blur(20px);
            box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5);
            border: 1px solid var(--oem-border, #1B2432);

            .control-btn-round {
              display: flex;
              flex-direction: column;
              align-items: center;
              justify-content: center;
              gap: 4px;
              padding: 6px 10px;
              border: 2px solid var(--oem-border, #1B2432);
              background: var(--oem-hover, #16202E);
              color: var(--oem-text, #D6DFE9);
              border-radius: 10px;
              cursor: pointer;
              transition: all 0.3s;
              min-width: 60px;

              &:hover {
                background: var(--oem-panel-bg-2, #0E1522);
                border-color: var(--oem-primary, #3B82F6);
                transform: translateY(-2px);
                box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
              }

              &.active {
                border-color: #4ade80;
                background: rgba(74, 222, 128, 0.25);
                box-shadow: 0 0 15px rgba(74, 222, 128, 0.3);

                .btn-icon {
                  animation: none;
                }
              }

              &.hand-btn.raised {
                border-color: var(--oem-primary, #3B82F6);
                background: rgba(59, 130, 246, 0.25);
                box-shadow: 0 0 15px rgba(59, 130, 246, 0.3);

                .btn-icon {
                  animation: wave 1.5s infinite;
                }
              }

              .btn-icon {
                font-size: 20px;
                line-height: 1;
                transition: transform 0.2s;
                display: block;
              }

              .btn-label {
                font-size: 10px;
                color: var(--oem-text-dim, #7D8DA1);
                font-weight: 500;
                white-space: nowrap;
                text-align: center;
              }
            }
          }
        }
      }
    }
  }
}

.panel-section {
  flex: 1;
  min-height: 0;
  background: var(--oem-panel-bg, #0A0F18);
  backdrop-filter: blur(20px);
  border-top: 1px solid var(--oem-border, #1B2432);
  overflow: hidden;
  display: flex;
  flex-direction: column;

  .panel-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    min-height: 0;

    .panel-header {
      flex-shrink: 0; // 防止头部被压缩
      padding: 12px 20px;
      border-bottom: 1px solid var(--oem-border, #1B2432);
      display: flex;
      align-items: center;
      gap: 12px;

      .header-icon {
        font-size: 28px;
      }

      h2 {
        color: var(--oem-text, #D6DFE9);
        font-size: 18px;
        font-weight: 600;
        margin: 0;
      }
    }

    .panel-body {
      flex: 1;
      padding: 12px 16px;
      overflow-y: auto;
      min-height: 0;

      &::-webkit-scrollbar {
        width: 6px;
      }

      &::-webkit-scrollbar-thumb {
        background: var(--oem-border, #1B2432);
        border-radius: 3px;
      }

      &::-webkit-scrollbar-thumb:hover {
        background: var(--oem-hover, #16202E);
      }

      &::-webkit-scrollbar-track {
        background: var(--oem-app-bg, #05070C);
      }
    }
  }

  .connect-panel {
    .connect-form {
      max-width: 600px;
      margin: 0 auto;

      .form-row {
        display: grid;
        grid-template-columns: 1fr 1fr;
        gap: 12px;
        margin-bottom: 12px;

        .form-col {
          margin-bottom: 0 !important; // 覆盖 el-form-item 默认 margin
        }

        :deep(.el-form-item__label) {
          color: var(--oem-text-dim, #7D8DA1);
          font-size: 12px;
          margin-bottom: 4px !important;
        }

        :deep(.el-input__wrapper) {
          background: var(--oem-app-bg, #05070C);
          border: 1px solid var(--oem-border, #1B2432);
          border-radius: 8px;
          padding: 6px 10px;

          .el-input__inner {
            color: var(--oem-text, #D6DFE9);
            font-size: 13px;
          }

          &:focus-within {
            border-color: var(--oem-primary, #3B82F6);
            box-shadow: 0 0 0 2px rgba(59, 130, 246, 0.2);
          }
        }
      }

      .form-actions {
        margin-top: 16px;
        text-align: center;

        .connect-btn {
          width: 180px;
          height: 38px;
          font-size: 14px;
          font-weight: 600;
          background: var(--oem-primary, #3B82F6);
          border: none;
          border-radius: 10px;
          box-shadow: 0 6px 16px rgba(59, 130, 246, 0.3);

          &:hover {
            transform: translateY(-2px);
            box-shadow: 0 8px 24px rgba(59, 130, 246, 0.4);
          }

          .btn-icon {
            margin-right: 6px;
            font-size: 16px;
          }
        }
      }
    }
  }

  .tasks-panel {
    .task-list {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
      gap: 12px;

      .task-card {
        background: var(--oem-panel-bg-2, #0E1522);
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 10px;
        padding: 14px;
        transition: all 0.3s;

        &:hover {
          background: var(--oem-hover, #16202E);
          transform: translateY(-2px);
          box-shadow: 0 6px 16px rgba(0, 0, 0, 0.3);
        }

        &.completed {
          border-color: #4ade80;
          background: rgba(74, 222, 128, 0.1);
        }

        .task-card-header {
          display: flex;
          align-items: center;
          gap: 8px;
          margin-bottom: 10px;

          .task-icon {
            font-size: 20px;
          }

          .task-title {
            flex: 1;
            color: var(--oem-text, #D6DFE9);
            font-size: 14px;
            font-weight: 600;
          }
        }

        .task-desc {
          color: var(--oem-text-dim, #7D8DA1);
          font-size: 13px;
          margin-bottom: 12px;
          line-height: 1.4;
          display: -webkit-box;
          -webkit-line-clamp: 2;
          -webkit-box-orient: vertical;
          overflow: hidden;
        }

        .task-actions {
          .submit-btn {
            width: 100%;
            border-radius: 6px;
            font-weight: 500;
            font-size: 13px;
            height: 32px;
          }

          .completed-badge {
            color: #4ade80;
            font-size: 13px;
            font-weight: 600;
          }
        }
      }
    }
  }

  .chat-panel {
    .chat-body {
      display: flex;
      flex-direction: column;
      height: 100%;
      max-height: calc(42vh - 50px); // 调整以适应新的视频区域高度
    }

    .chat-messages {
      flex: 1;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 10px;
      padding-right: 6px;
      min-height: 0;

      &::-webkit-scrollbar {
        width: 6px;
      }

      &::-webkit-scrollbar-thumb {
        background: var(--oem-border, #1B2432);
        border-radius: 3px;
      }

      &::-webkit-scrollbar-thumb:hover {
        background: var(--oem-hover, #16202E);
      }

      .chat-message {
        display: flex;
        gap: 10px;
        max-width: 75%;

        &.my-message {
          align-self: flex-end;
          flex-direction: row-reverse;

          .message-body {
            background: var(--oem-primary, #3B82F6);
          }

          .message-header {
            flex-direction: row-reverse;
          }
        }

        &.other-message {
          align-self: flex-start;

          .message-body {
            background: var(--oem-hover, #16202E);
          }
        }

        .message-avatar {
          font-size: 28px;
          width: 36px;
          height: 36px;
          background: var(--oem-hover, #16202E);
          border-radius: 50%;
          display: flex;
          align-items: center;
          justify-content: center;
          flex-shrink: 0;
        }

        .message-body {
          padding: 8px 12px;
          border-radius: 12px;
          max-width: 100%;

          .message-header {
            display: flex;
            justify-content: space-between;
            align-items: center;
            gap: 8px;
            margin-bottom: 4px;

            .message-sender {
              color: var(--oem-text, #D6DFE9);
              font-size: 12px;
              font-weight: 600;
            }

            .message-time {
              color: var(--oem-text-dim, #7D8DA1);
              font-size: 10px;
            }
          }

          .message-content {
            color: var(--oem-text, #D6DFE9);
            font-size: 13px;
            line-height: 1.4;
            word-break: break-word;
          }
        }
      }
    }

    .chat-input-area {
      margin-top: 10px;
      padding-top: 10px;
      border-top: 1px solid var(--oem-border, #1B2432);
      flex-shrink: 0;

      .message-input {
        :deep(.el-input__wrapper) {
          background: var(--oem-app-bg, #05070C);
          border: 1px solid var(--oem-border, #1B2432);
          border-radius: 8px;
          padding: 6px 10px;

          .el-input__inner {
            color: var(--oem-text, #D6DFE9);
            font-size: 13px;
          }

          .el-input-group__append {
            background: var(--oem-primary, #3B82F6);
            border: none;
            color: #fff;
            font-weight: 600;
            font-size: 13px;
            padding: 8px 14px;

            &:hover {
              background: var(--oem-primary, #3B82F6);
            }
          }
        }
      }
    }
  }

  .records-panel {
    .records-table {
      font-size: 13px;

      :deep(.el-table) {
        background: transparent;
        --el-table-tr-bg-color: transparent;
        --el-table-header-bg-color: var(--oem-panel-bg-2, #0E1522);
        --el-table-text-color: var(--oem-text, #D6DFE9);
        --el-table-header-text-color: var(--oem-text-dim, #7D8DA1);
        --el-table-row-hover-bg-color: var(--oem-hover, #16202E);
        --el-table-border-color: var(--oem-border, #1B2432);
        font-size: 13px;
      }

      .date-cell, .duration-cell, .tasks-cell {
        display: flex;
        align-items: center;
        gap: 6px;
        font-size: 13px;
      }
    }
  }

  .remote-panel {
    .remote-settings {
      display: flex;
      flex-direction: column;
      gap: 16px;

      .setting-card {
        background: var(--oem-panel-bg-2, #0E1522);
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 12px;
        overflow: hidden;
        transition: all 0.3s;

        &:hover {
          background: var(--oem-hover, #16202E);
        }

        .setting-header {
          display: flex;
          align-items: center;
          padding: 14px 16px;
          gap: 12px;

          .setting-icon {
            font-size: 28px;
            width: 48px;
            height: 48px;
            background: rgba(59, 130, 246, 0.15);
            border-radius: 10px;
            display: flex;
            align-items: center;
            justify-content: center;
          }

          .setting-info {
            flex: 1;

            .setting-title {
              color: var(--oem-text, #D6DFE9);
              font-size: 15px;
              font-weight: 600;
              margin-bottom: 2px;
            }

            .setting-desc {
              color: var(--oem-text-dim, #7D8DA1);
              font-size: 12px;
            }
          }

          :deep(.el-switch) {
            --el-switch-on-color: #4ade80;
            --el-switch-off-color: #6b7280;
          }
        }

        .setting-details {
          padding: 12px 16px;
          background: var(--oem-app-bg, #05070C);
          display: flex;
          gap: 24px;

          .detail-item {
            display: flex;
            flex-direction: column;
            gap: 4px;

            .detail-label {
              color: var(--oem-text-dim, #7D8DA1);
              font-size: 12px;
            }

            .detail-value {
              color: var(--oem-text, #D6DFE9);
              font-size: 13px;
              font-weight: 500;

              &.online {
                color: #4ade80;
              }
            }
          }
        }
      }

      .remote-status {
        background: rgba(74, 222, 128, 0.1);
        border: 1px solid rgba(74, 222, 128, 0.3);
        border-radius: 12px;
        padding: 16px;

        .status-header {
          display: flex;
          align-items: center;
          gap: 8px;
          margin-bottom: 12px;

          .status-icon {
            font-size: 20px;
          }

          .status-title {
            color: var(--oem-text, #D6DFE9);
            font-size: 15px;
            font-weight: 600;
          }
        }

        .status-content {
          display: flex;
          gap: 24px;

          .status-item {
            display: flex;
            flex-direction: column;
            gap: 4px;

            .status-label {
              color: var(--oem-text-dim, #7D8DA1);
              font-size: 12px;
            }

            .status-indicator {
              font-size: 13px;
              font-weight: 600;
              padding: 4px 12px;
              border-radius: 20px;

              &.connected {
                background: rgba(74, 222, 128, 0.2);
                color: #4ade80;
              }

              &.disconnected {
                background: rgba(239, 68, 68, 0.2);
                color: #ef4444;
              }
            }

            .status-value {
              color: var(--oem-text, #D6DFE9);
              font-size: 14px;
              font-weight: 600;
            }
          }
        }
      }
    }
  }
}

@keyframes pulse {
  0%, 100% {
    opacity: 1;
    transform: scale(1);
  }
  50% {
    opacity: 0.6;
    transform: scale(1.1);
  }
}

@keyframes wave {
  0%, 100% {
    transform: rotate(0deg) scale(1);
  }
  25% {
    transform: rotate(-25deg) scale(1.1);
  }
  50% {
    transform: rotate(0deg) scale(1);
  }
  75% {
    transform: rotate(25deg) scale(1.1);
  }
}

/* ==================== 考试覆盖层 ==================== */
.exam-overlay {
  position: fixed;
  inset: 0;
  z-index: 2000;
  display: flex;
  align-items: center;
  justify-content: center;
}

.exam-login-overlay {
  background: var(--oem-app-bg, #05070C);

  .exam-login-card {
    width: 460px;
    max-width: calc(100vw - 48px);
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 20px;
    padding: 34px 36px 30px;
    backdrop-filter: blur(24px);
    box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);

    .exam-login-header {
      text-align: center;
      margin-bottom: 24px;

      .exam-login-icon {
        font-size: 46px;
        display: block;
        margin-bottom: 10px;
      }

      h2 {
        color: var(--oem-text, #D6DFE9);
        font-size: 22px;
        margin: 0 0 6px;
      }

      .exam-login-subject {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 14px;
        margin: 0 0 8px;
      }

      .exam-login-tip {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 13px;
        margin: 0;
      }
    }

    .exam-login-body {
      .exam-login-form {
        .el-form-item {
          margin-bottom: 18px;

          .el-form-item__label {
            color: var(--oem-text, #D6DFE9);
          }
        }

        .exam-login-btn {
          width: 100%;
          margin-top: 6px;
          height: 44px;
          font-size: 16px;
          border-radius: 10px;
          background: var(--oem-primary, #3B82F6);
          border: none;

          &:hover {
            opacity: 0.9;
          }
        }
      }
    }
  }
}

.exam-run-overlay {
  background: var(--oem-app-bg, #05070C);
  flex-direction: column;
  align-items: stretch;
  justify-content: stretch;
  padding: 18px 22px 22px;
  gap: 14px;
  overflow: hidden;

  .exam-run-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    padding: 10px 16px;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 14px;

    .exam-run-title {
      display: flex;
      align-items: center;
      gap: 10px;
      color: var(--oem-text, #D6DFE9);
      font-size: 18px;
      font-weight: 600;

      .exam-run-icon {
        font-size: 22px;
      }

      .exam-run-tag {
        margin-left: 4px;
      }
    }

    .exam-run-meta {
      display: flex;
      align-items: center;
      gap: 16px;
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 14px;

      .exam-run-meta-item {
        display: flex;
        align-items: center;
        gap: 4px;

        &.score {
          color: #ffd166;
          font-weight: 600;
          font-size: 16px;
        }
      }
    }
  }

  .exam-run-body {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 14px;

    .exam-camera-panel {
      flex: 1.4;
      min-width: 0;
      position: relative;
      display: flex;
      flex-direction: column;
      background: var(--oem-canvas-bg, #060A10);
      border-radius: 14px;
      overflow: hidden;
      border: 1px solid var(--oem-border, #1B2432);

      .exam-video {
        flex: 1;
        width: 100%;
        min-height: 0;
        object-fit: cover;
      }

      .exam-camera-status {
        position: absolute;
        top: 12px;
        left: 12px;
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 5px 12px;
        border-radius: 20px;
        background: rgba(0, 0, 0, 0.6);
        color: #fff;
        font-size: 13px;
        backdrop-filter: blur(8px);

        .exam-dot {
          width: 8px;
          height: 8px;
          border-radius: 50%;
          background: #4ade80;
          box-shadow: 0 0 8px rgba(74, 222, 128, 0.6);

          &.mock {
            background: #fbbf24;
            box-shadow: 0 0 8px rgba(251, 191, 36, 0.6);
          }
        }
      }

      .exam-start-hint {
        position: absolute;
        inset: 0;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        gap: 12px;
        background: rgba(0, 0, 0, 0.45);
        backdrop-filter: blur(2px);

        p {
          color: rgba(255, 255, 255, 0.7);
          font-size: 13px;
          margin: 0;
        }
      }

      .exam-recording-status {
        position: absolute;
        top: 12px;
        right: 12px;
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 8px 12px;
        border-radius: 10px;
        background: rgba(0, 0, 0, 0.65);
        color: #fff;
        font-size: 12px;
        backdrop-filter: blur(8px);
        min-width: 180px;

        .exam-recording-indicator {
          display: flex;
          align-items: center;
          gap: 6px;

          .rec-dot {
            width: 8px;
            height: 8px;
            border-radius: 50%;
            background: #6b7280;

            &.active {
              background: #ef4444;
              box-shadow: 0 0 8px rgba(239, 68, 68, 0.8);
              animation: rec-pulse 1.5s ease-in-out infinite;
            }
          }
        }

        .exam-upload-progress {
          display: flex;
          align-items: center;
          gap: 6px;

          .upload-label {
            white-space: nowrap;
          }

          .upload-detail {
            white-space: nowrap;
            color: rgba(255, 255, 255, 0.8);
          }
        }
      }

      @keyframes rec-pulse {
        0%, 100% { opacity: 1; }
        50% { opacity: 0.4; }
      }
    }

    .exam-steps-panel {
      flex: 1;
      min-width: 320px;
      max-width: 460px;
      display: flex;
      flex-direction: column;
      background: var(--oem-panel-bg-2, #0E1522);
      border: 1px solid var(--oem-border, #1B2432);
      border-radius: 14px;
      padding: 14px;
      gap: 10px;
      overflow: hidden;

      .exam-steps-title {
        color: var(--oem-text, #D6DFE9);
        font-size: 16px;
        font-weight: 600;
      }

      .exam-steps-list {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 8px;

        .exam-step-item {
          display: flex;
          align-items: center;
          gap: 10px;
          padding: 10px 12px;
          border-radius: 10px;
          background: var(--oem-app-bg, #05070C);
          border: 1px solid var(--oem-border, #1B2432);
          transition: all 0.2s;

          &.active {
            background: rgba(59, 130, 246, 0.14);
            border-color: rgba(59, 130, 246, 0.55);
            box-shadow: 0 0 12px rgba(59, 130, 246, 0.15);
          }

          &.done {
            border-color: rgba(74, 222, 128, 0.45);
          }

          &.failed {
            border-color: rgba(239, 68, 68, 0.5);
          }

          .exam-step-index {
            width: 26px;
            height: 26px;
            flex: 0 0 26px;
            border-radius: 50%;
            display: flex;
            align-items: center;
            justify-content: center;
            font-size: 13px;
            font-weight: 600;
            color: var(--oem-text-dim, #7D8DA1);
            background: var(--oem-hover, #16202E);
          }

          &.done .exam-step-index {
            background: #4ade80;
            color: #06281a;
          }

          &.failed .exam-step-index {
            background: #ef4444;
            color: #fff;
          }

          .exam-step-content {
            flex: 1;
            min-width: 0;

            .exam-step-name {
              color: var(--oem-text, #D6DFE9);
              font-size: 14px;
              font-weight: 500;
            }

            .exam-step-desc {
              color: var(--oem-text-dim, #7D8DA1);
              font-size: 12px;
              margin-top: 2px;
              overflow: hidden;
              text-overflow: ellipsis;
              display: -webkit-box;
              -webkit-line-clamp: 2;
              -webkit-box-orient: vertical;
            }
          }
        }
      }

      .exam-violations {
        max-height: 120px;
        overflow-y: auto;
        border-radius: 10px;
        padding: 10px;
        background: rgba(239, 68, 68, 0.08);
        border: 1px solid rgba(239, 68, 68, 0.25);

        .exam-violations-title {
          color: #ffb3b3;
          font-size: 13px;
          font-weight: 600;
          margin-bottom: 6px;
        }

        .exam-violation-item {
          color: rgba(255, 200, 200, 0.85);
          font-size: 12px;
          padding: 3px 0;
        }
      }

      .exam-submit-area {
        border-top: 1px solid var(--oem-border, #1B2432);
        padding-top: 12px;

        .exam-submit-btn {
          width: 100%;
          height: 42px;
          font-size: 15px;
          border-radius: 10px;
        }

        .exam-submit-tip {
          color: var(--oem-text-dim, #7D8DA1);
          font-size: 12px;
          text-align: center;
          margin: 8px 0 0;
        }
      }
    }
  }
}

.exam-submitted-overlay {
  background: var(--oem-app-bg, #05070C);

  .exam-submitted-card {
    width: 460px;
    max-width: calc(100vw - 48px);
    text-align: center;
    background: var(--oem-panel-bg, #0A0F18);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 20px;
    padding: 40px 36px;
    backdrop-filter: blur(24px);
    box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55);

    .exam-submitted-icon {
      font-size: 58px;
      margin-bottom: 10px;
    }

    h2 {
      color: var(--oem-text, #D6DFE9);
      font-size: 24px;
      margin: 0 0 8px;
    }

    .exam-submitted-name {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 14px;
      margin: 0 0 20px;
    }

    .exam-submitted-score {
      color: #ffd166;
      font-size: 68px;
      font-weight: 700;
      line-height: 1;

      span {
        font-size: 18px;
        font-weight: 500;
        margin-left: 4px;
      }
    }

    .exam-submitted-tip {
      color: var(--oem-text-dim, #7D8DA1);
      font-size: 13px;
      margin: 22px 0 0;
    }
  }
}

/* ==================== 摄像头预览弹窗 ==================== */
.camera-preview-body {
  position: relative;
  width: 100%;
  height: 400px;
  background: var(--oem-canvas-bg, #060A10);
  border-radius: 8px;
  overflow: hidden;
  border: 1px solid var(--oem-border, #1B2432);

  .camera-preview-video {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .camera-preview-placeholder {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 15px;
    background: var(--oem-app-bg, #05070C);
  }
}

.camera-device-select {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 14px;

  .camera-select-label {
    color: var(--oem-text, #D6DFE9);
    font-size: 14px;
    white-space: nowrap;
  }
}

/* ==================== 全局对话框深色主题（与教师端统一） ==================== */
:global(.el-dialog) {
  color: var(--oem-text, #D6DFE9);
  background: var(--oem-panel-bg, #0A0F18);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 8px;
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
}

:global(.el-dialog__header) {
  margin: 0 !important;
  padding: 12px 16px !important;
  background: var(--oem-app-bg, #05070C);
  border-bottom: 1px solid var(--oem-border, #1B2432);
}

:global(.el-dialog__title) {
  color: var(--oem-text, #D6DFE9) !important;
  font-size: 15px;
  font-weight: 600;
}

:global(.el-dialog__body) {
  padding: 16px 20px 20px !important;
  color: var(--oem-text, #D6DFE9);
}

:global(.el-dialog__footer) {
  padding: 10px 16px 16px !important;
  border-top: 1px solid var(--oem-border, #1B2432);
}

:global(.el-dialog__headerbtn .el-dialog__close) {
  color: var(--oem-text-dim, #7D8DA1) !important;
}

:global(.el-dialog__headerbtn:hover .el-dialog__close) {
  color: var(--oem-primary, #3B82F6) !important;
}
</style>
