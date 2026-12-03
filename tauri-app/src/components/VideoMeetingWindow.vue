<template>
  <div
    class="video-meeting-window"
    :class="{ maximized: isMaximized }"
  >
    <!-- 标题栏 -->
    <div class="title-bar">
      <div class="window-title">
        <span v-if="isMeetingActive">{{ currentMeeting.name }}</span>
        <span v-else>视频会议</span>
      </div>
      <div class="window-spacer" />
      <div class="window-controls">
        <button
          class="window-btn maximize"
          :title="isMaximized ? '还原' : '最大化'"
          @click="toggleMaximize"
        >
          <svg
            v-if="!isMaximized"
            viewBox="0 0 16 16"
            width="14"
            height="14"
          ><path
            fill="currentColor"
            d="M3 3h4v1H4v3H3V3zm10 0v4h-1V4H9V3h4zM3 13v-4h1v3h3v1H3zm10 0H9v-1h3V9h1v4z"
          /></svg>
          <svg
            v-else
            viewBox="0 0 16 16"
            width="14"
            height="14"
          ><path
            fill="currentColor"
            d="M5 5h4v1H6v3H5V5zm6 1V6h-1v1h1v2h-1V6zM5 11v1h1v-1H5v-1H4v1h1zm6 0h1v1h-1v-1zm1 2v-1h-1v1h-1v1h2v-1z"
          /></svg>
        </button>
        <button
          class="window-btn close"
          @click="handleClose"
        >
          <el-icon><Close /></el-icon>
        </button>
      </div>
    </div>

    <!-- 主内容区 -->
    <div class="main-content">
      <!-- 会话前状态：创建/加入会议 -->
      <div
        v-if="!isMeetingActive"
        class="meeting-entry"
      >
        <div class="entry-container">
          <div class="entry-tabs">
            <button
              :class="['entry-tab', { active: entryMode === 'create' }]"
              @click="entryMode = 'create'"
            >
              创建会议
            </button>
            <button
              :class="['entry-tab', { active: entryMode === 'join' }]"
              @click="entryMode = 'join'"
            >
              加入会议
            </button>
            <button
              :class="['entry-tab', { active: entryMode === 'schedule' }]"
              @click="entryMode = 'schedule'"
            >
              预约会议
            </button>
          </div>

          <!-- 创建会议 -->
          <div
            v-if="entryMode === 'create'"
            class="entry-form"
          >
            <div class="form-group">
              <label>会议名称</label>
              <input
                v-model="newMeetingName"
                placeholder="输入会议名称"
              >
            </div>
            <div class="form-group">
              <label>会议密码（可选）</label>
              <input
                v-model="newMeetingPassword"
                type="password"
                placeholder="设置会议密码"
              >
            </div>
            <div class="form-group checkbox">
              <input
                id="require-pwd"
                v-model="requirePassword"
                type="checkbox"
              >
              <label for="require-pwd">启用密码</label>
            </div>
            <button
              type="button"
              class="submit-btn"
              @click="createMeeting"
            >
              创建并开始
            </button>
          </div>

          <!-- 加入会议 -->
          <div
            v-if="entryMode === 'join'"
            class="entry-form"
          >
            <div class="form-group">
              <label>会议ID</label>
              <input
                v-model="joinMeetingId"
                placeholder="输入会议ID"
              >
            </div>
            <div class="form-group">
              <label>会议密码</label>
              <input
                v-model="joinMeetingPassword"
                type="password"
                placeholder="输入会议密码"
              >
            </div>
            <div class="form-group checkbox">
              <input
                id="save-info"
                v-model="saveMeetingInfo"
                type="checkbox"
              >
              <label for="save-info">记住会议信息</label>
            </div>
            <button
              type="button"
              class="submit-btn"
              @click="joinMeeting"
            >
              加入会议
            </button>
          </div>

          <!-- 预约会议 -->
          <div
            v-if="entryMode === 'schedule'"
            class="entry-form"
          >
            <div class="form-group">
              <label>会议名称</label>
              <input
                v-model="scheduleMeetingName"
                placeholder="输入会议名称"
              >
            </div>
            <div class="form-group">
              <label>会议日期</label>
              <input
                v-model="scheduleMeetingDate"
                type="date"
              >
            </div>
            <div class="form-group">
              <label>会议时间</label>
              <input
                v-model="scheduleMeetingTime"
                type="time"
              >
            </div>
            <div class="form-group">
              <label>会议密码（可选）</label>
              <input
                v-model="scheduleMeetingPassword"
                type="password"
                placeholder="设置会议密码"
              >
            </div>
            <div class="form-group checkbox">
              <input
                id="schedule-pwd"
                v-model="scheduleRequirePassword"
                type="checkbox"
              >
              <label for="schedule-pwd">启用密码</label>
            </div>
            <button
              type="button"
              class="submit-btn"
              @click="scheduleMeeting"
            >
              预约会议
            </button>
          </div>

          <!-- 预约会议列表 -->
          <div class="scheduled-list">
            <div class="section-header">
              <span class="section-title">预约会议</span>
            </div>
            <div
              v-if="scheduledMeetings.length === 0"
              class="empty-state"
            >
              暂无预约会议
            </div>
            <div
              v-else
              class="meeting-list"
            >
              <div
                v-for="meeting in scheduledMeetings"
                :key="meeting.id"
                class="meeting-item"
              >
                <div class="meeting-info">
                  <div class="meeting-name">
                    {{ meeting.name }}
                  </div>
                  <div class="meeting-time">
                    {{ formatDate(meeting.scheduledTime) }} {{ meeting.scheduledTime.split('T')[1]?.slice(0, 5) }}
                  </div>
                </div>
                <div class="meeting-status">
                  <span :class="['status-badge', meeting.status]">{{ getMeetingStatusText(meeting.status) }}</span>
                </div>
                <div class="meeting-actions">
                  <button
                    v-if="meeting.status === 'upcoming'"
                    class="action-btn primary"
                    @click="joinScheduledMeeting(meeting)"
                  >
                    加入
                  </button>
                  <button
                    class="action-btn danger"
                    @click="cancelScheduledMeeting(meeting)"
                  >
                    取消
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- 会议进行中状态 -->
      <div
        v-else
        class="meeting-active"
      >
        <!-- 视频网格区域 -->
        <div class="video-grid-container">
          <div
            class="video-grid"
            :class="`grid-${videoGridLayout}`"
          >
            <!-- 本地视频 -->
            <div class="video-item local">
              <!-- 本地摄像头预览 -->
              <video
                v-if="localStream"
                ref="localVideoRef"
                autoplay
                playsinline
                muted
                class="local-video-mirror"
              />
              <!-- 无摄像头时的占位符 -->
              <div
                v-else
                class="video-placeholder"
              >
                <el-icon><User /></el-icon>
                <span>我 (教师)</span>
              </div>
              <div class="video-status-badge online">
                在线
              </div>
              <div class="local-video-label">
                我 (教师)
              </div>
            </div>

            <!-- 远程视频 -->
            <div
              v-for="participant in remoteParticipants"
              :key="participant.id"
              class="video-item"
              :class="{
                muted: participant.muted,
                speaking: participant.speaking,
                'video-disabled': !participant.videoEnabled
              }"
              :data-participant-id="participant.id"
            >
              <!-- 视频元素 -->
              <video
                v-if="participant.stream && participant.videoEnabled"
                ref="remoteVideoElements"
                autoplay
                playsinline
                :muted="participant.muted"
                @loadedmetadata="onVideoLoaded(participant.id)"
                @play="onVideoPlay(participant.id)"
              />

              <!-- 视频占位符（视频关闭时显示） -->
              <div
                v-else
                class="video-placeholder"
              >
                <el-icon><User /></el-icon>
                <span>{{ participant.name }}</span>
              </div>

              <div
                class="video-status-badge"
                :class="participant.status"
              >
                {{ getStatusText(participant.status) }}
              </div>
              <div
                v-if="participant.muted"
                class="mute-indicator"
              >
                <el-icon><VideoPause /></el-icon>
              </div>
              <div
                v-if="!participant.videoEnabled"
                class="video-disabled-indicator"
              >
                <el-icon><VideoCamera /></el-icon>
              </div>
            </div>
          </div>
        </div>

        <!-- 侧边栏控制面板 -->
        <div class="side-panel">
          <!-- 会议信息 -->
          <div class="panel-section">
            <div class="panel-title">
              会议信息
            </div>
            <div class="meeting-info-card">
              <div class="info-row">
                <span class="info-label">会议名称：</span>
                <span class="info-value">{{ currentMeeting.name }}</span>
              </div>
              <div class="info-row">
                <span class="info-label">会议ID：</span>
                <span class="info-value meeting-id">{{ currentMeeting.id }}</span>
                <button
                  class="copy-btn"
                  @click="copyMeetingId"
                >
                  <el-icon><CopyDocument /></el-icon>
                </button>
              </div>
              <div class="info-row">
                <span class="info-label">会议时长：</span>
                <span class="info-value">{{ meetingDuration }}</span>
              </div>
              <div class="info-row">
                <span class="info-label">参会人数：</span>
                <span class="info-value">
                  {{ localParticipants.length + remoteParticipants.length }}/{{ maxParticipants + 1 }}
                </span>
              </div>
            </div>
          </div>

          <!-- 互动模式 -->
          <div class="panel-section">
            <div class="panel-title">
              互动模式
            </div>
            <div class="mode-buttons">
              <button
                :class="['mode-btn', { active: meetingMode === 'video' }]"
                @click="setMeetingMode('video')"
              >
                <el-icon><VideoCamera /></el-icon>
                <span>视频互动</span>
              </button>
              <button
                :class="['mode-btn', { active: meetingMode === 'screen' }]"
                @click="setMeetingMode('screen')"
              >
                <el-icon><Monitor /></el-icon>
                <span>屏幕共享</span>
              </button>
            </div>
          </div>

          <!-- 屏幕共享远程控制 -->
          <div
            v-if="meetingMode === 'screen'"
            class="panel-section"
          >
            <div class="panel-title">
              屏幕控制
            </div>
            <button
              class="remote-control-btn"
              :disabled="!isRemoteControlEnabled"
              @click="toggleRemoteControl"
            >
              <el-icon><Monitor /></el-icon>
              <span>{{ isRemoteControlActive ? '停止远程控制' : '发起远程控制' }}</span>
            </button>
          </div>

          <!--  远程教师互动 -->
          <div class="panel-section remote-interaction-section">
            <div class="panel-title">
              <span>远程教师互动</span>
              <span
                v-if="isRemoteTeacherConnected"
                class="connected-badge"
              >
                🟢 已连接
              </span>
            </div>

            <!-- 未连接状态 -->
            <div
              v-if="!isRemoteTeacherConnected"
              class="remote-interaction-empty"
            >
              <div class="empty-icon">
                📡
              </div>
              <div class="empty-text">
                未连接远程教师
              </div>
              <button
                class="connect-btn"
                @click="showRemoteConnectDialog = true"
              >
                <el-icon><Connection /></el-icon>
                连接远程教师
              </button>
            </div>

            <!-- 已连接状态 -->
            <div
              v-else
              class="remote-interaction-connected"
            >
              <div class="remote-teacher-info">
                <div class="teacher-avatar">
                  👨‍🏫
                </div>
                <div class="teacher-details">
                  <div class="teacher-name">
                    {{ remoteTeacherName }}
                  </div>
                  <div class="teacher-status">
                    视频流传输中
                  </div>
                </div>
              </div>
              <button
                class="disconnect-btn"
                @click="disconnectRemoteTeacher"
              >
                <el-icon><Close /></el-icon>
                断开连接
              </button>
            </div>
          </div>

          <!-- 多地互动 -->
          <div class="panel-section multi-site-section">
            <div class="panel-title">
              <span>多地互动</span>
              <span
                v-if="multiSiteStore.isInGroup"
                class="connected-badge"
              >
                🟢 {{ multiSiteStore.currentGroup.name }}
              </span>
            </div>

            <!-- 教室注册 -->
            <div class="multi-site-register">
              <input
                v-model="localClassroomName"
                class="ms-input"
                placeholder="教室名称"
              >
              <input
                v-model="localTeacherName"
                class="ms-input"
                placeholder="教师名称"
              >
              <button
                class="ms-btn primary"
                @click="handleRegisterClassroom"
              >
                {{ multiSiteStore.currentClassroom.registered ? '已注册' : '注册' }}
              </button>
            </div>

            <!-- 教室发现 -->
            <div class="multi-site-discovery">
              <button
                class="ms-btn"
                :class="{ active: multiSiteStore.isDiscovering }"
                @click="toggleDiscovery"
              >
                {{ multiSiteStore.isDiscovering ? '停止发现' : '开始发现' }}
              </button>
              <div
                v-if="multiSiteStore.discoveredClassrooms.length > 0"
                class="discovered-classrooms"
              >
                <div
                  v-for="classroom in multiSiteStore.discoveredClassrooms"
                  :key="classroom.classroomId"
                  class="discovered-classroom-item"
                >
                  <span class="classroom-name">{{ classroom.name }}</span>
                  <button
                    class="ms-btn-small"
                    @click="handleStartInteraction(classroom.classroomId)"
                  >
                    互动
                  </button>
                </div>
              </div>
            </div>

            <!-- 互动组管理 -->
            <div class="multi-site-groups">
              <div class="ms-group-create">
                <input
                  v-model="newGroupName"
                  class="ms-input"
                  placeholder="互动组名称"
                >
                <button
                  class="ms-btn primary"
                  @click="handleCreateGroup"
                >
                  创建
                </button>
                <button
                  class="ms-btn"
                  @click="handleRefreshGroups"
                >
                  刷新
                </button>
              </div>

              <!-- 当前所在组 -->
              <div
                v-if="multiSiteStore.isInGroup"
                class="current-group-info"
              >
                <div class="current-group-header">
                  <span>{{ multiSiteStore.currentGroup.name }}</span>
                  <span class="group-capacity">
                    {{ multiSiteStore.currentGroup.participantCount }}/{{ multiSiteStore.currentGroup.maxParticipants }}
                  </span>
                  <button
                    class="ms-btn-small danger"
                    @click="handleLeaveGroup"
                  >
                    离开
                  </button>
                </div>
              </div>

              <!-- 活跃互动组列表 -->
              <div
                v-if="!multiSiteStore.isInGroup && multiSiteStore.discoveredGroups.length > 0"
                class="group-list"
              >
                <div
                  v-for="group in multiSiteStore.discoveredGroups"
                  :key="group.groupId"
                  class="group-list-item"
                >
                  <span class="group-name">{{ group.name }}</span>
                  <span class="group-capacity">
                    {{ group.participantCount }}/{{ group.maxParticipants }}
                  </span>
                  <button
                    class="ms-btn-small"
                    :disabled="group.participantCount >= group.maxParticipants"
                    @click="handleJoinGroup(group.groupId)"
                  >
                    加入
                  </button>
                </div>
              </div>
            </div>

            <!-- 活跃互动会话 -->
            <div
              v-if="multiSiteStore.activeSessions.length > 0"
              class="active-sessions"
            >
              <div class="sessions-title">
                互动会话 ({{ multiSiteStore.activeSessions.length }})
              </div>
              <div
                v-for="session in multiSiteStore.activeSessions"
                :key="session.id"
                class="session-item"
              >
                <span>{{ session.classroomName }}</span>
                <span :class="['session-status', session.status]">
                  {{ session.status === 'connected' ? '已连接' : '连接中' }}
                </span>
                <button
                  class="ms-btn-small danger"
                  @click="handleEndInteraction(session.id)"
                >
                  断开
                </button>
              </div>
            </div>
          </div>

          <!-- 参会者列表 -->
          <div class="panel-section">
            <div class="panel-title">
              <span>远程参会</span>
              <span class="count">{{ remoteParticipants.length }}/{{ maxParticipants }}</span>
            </div>
            <!-- 测试按钮 -->
            <div class="test-controls">
              <button
                v-if="isDevMode"
                class="test-btn"
                @click="addParticipant"
              >
                <el-icon><User /></el-icon>
                <span>模拟加入</span>
              </button>
            </div>
            <div class="participants-list">
              <div
                v-for="participant in remoteParticipants"
                :key="participant.id"
                class="participant-item"
              >
                <div class="participant-avatar">
                  <el-icon><User /></el-icon>
                </div>
                <div class="participant-info">
                  <div class="participant-name">
                    {{ participant.name }}
                  </div>
                  <div
                    class="participant-status"
                    :class="participant.status"
                  >
                    {{ getStatusText(participant.status) }}
                  </div>
                </div>
                <div class="participant-actions">
                  <button
                    class="action-btn-small"
                    :title="participant.muted ? '取消静音' : '静音'"
                    @click="toggleMute(participant)"
                  >
                    <el-icon>
                      <Microphone v-if="!participant.muted" />
                      <VideoPause v-else />
                    </el-icon>
                  </button>
                  <button
                    class="action-btn-small"
                    :title="participant.videoEnabled ? '关闭视频' : '开启视频'"
                    @click="toggleVideo(participant)"
                  >
                    <el-icon><VideoCamera /></el-icon>
                  </button>
                  <button
                    class="action-btn-small danger"
                    title="移除参会者"
                    @click="removeParticipant(participant)"
                  >
                    <el-icon><VideoStop /></el-icon>
                  </button>
                </div>
              </div>
            </div>
          </div>

          <!-- 📝 会议纪要 -->
          <div class="panel-section meeting-notes-section">
            <div class="panel-title">
              <span>会议纪要</span>
              <el-tag
                v-if="meetingNotes.length > 0"
                size="small"
                type="success"
              >
                {{ meetingNotes.length }}条
              </el-tag>
            </div>

            <!-- 会议记录控制 -->
            <div class="meeting-notes-controls">
              <button
                class="notes-control-btn"
                :class="{ active: isRecordingNotes }"
                :disabled="!isMeetingActive"
                @click="toggleMeetingNotesRecording"
              >
                <el-icon><Microphone v-if="!isRecordingNotes" /><VideoStop v-else /></el-icon>
                <span>{{ isRecordingNotes ? '停止记录' : '开始记录' }}</span>
              </button>
            </div>

            <!-- 会议记录列表 -->
            <div
              v-if="meetingNotes.length > 0"
              class="meeting-notes-list"
            >
              <div
                v-for="(note, index) in meetingNotes"
                :key="index"
                class="note-item"
              >
                <div class="note-header">
                  <span class="note-time">{{ formatNoteTime(note.timestamp) }}</span>
                  <span class="note-speaker">{{ note.speaker || '未知' }}</span>
                </div>
                <div class="note-content">
                  {{ note.content }}
                </div>
              </div>
            </div>
            <div
              v-else
              class="empty-notes"
            >
              <el-empty
                description="暂无会议记录"
                :image-size="80"
              />
            </div>

            <!-- 导出按钮 -->
            <div
              v-if="meetingNotes.length > 0"
              class="meeting-notes-actions"
            >
              <button
                class="export-btn"
                @click="exportMeetingNotes('txt')"
              >
                <el-icon><Document /></el-icon>
                <span>导出TXT</span>
              </button>
              <button
                class="export-btn"
                @click="exportMeetingNotes('json')"
              >
                <el-icon><Files /></el-icon>
                <span>导出JSON</span>
              </button>
            </div>
          </div>

          <!-- 邀请按钮 -->
          <div class="panel-section">
            <button
              class="invite-btn"
              @click="inviteParticipants"
            >
              <el-icon><CopyDocument /></el-icon>
              <span>复制邀请信息</span>
            </button>
          </div>

          <!-- 会议控制 -->
          <div class="panel-section controls">
            <div class="control-row">
              <button
                class="control-btn"
                :class="{ recording: isRecording }"
                :disabled="!isMeetingActive"
                @click="toggleRecord"
              >
                <el-icon><VideoCamera /></el-icon>
                <span>{{ isRecording ? '停止录制' : '开始录制' }}</span>
              </button>
            </div>
            <div class="control-row">
              <button
                class="control-btn"
                :disabled="!isMeetingActive"
                @click="openCameraDialog"
              >
                <el-icon><Plus /></el-icon>
                <span>{{ cameraMode === 'virtual' ? '切换摄像头' : '添加摄像头' }}</span>
              </button>
            </div>
            <button
              class="control-btn end-meeting"
              @click="toggleMeeting"
            >
              <el-icon><VideoStop /></el-icon>
              <span>结束会议</span>
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- 📹 摄像头选择对话框 -->
    <ElDialog
      v-model="showCameraDialog"
      title="选择摄像头"
      width="450px"
      :close-on-click-modal="false"
    >
      <div class="camera-dialog-content">
        <!-- 摄像头模式选择 -->
        <div class="camera-mode-section">
          <div class="section-title">
            选择摄像头模式
          </div>
          <ElRadioGroup
            v-model="cameraMode"
            class="mode-radio-group"
          >
            <ElRadio label="physical">
              <span class="radio-icon">📷</span>
              <span>物理摄像头</span>
              <span class="radio-desc">使用电脑摄像头</span>
            </ElRadio>
            <ElRadio label="virtual">
              <span class="radio-icon">🖥️</span>
              <span>窗口画面</span>
              <span class="radio-desc">共享窗口/屏幕作为画面</span>
            </ElRadio>
          </ElRadioGroup>
        </div>

        <!-- 物理摄像头选择 -->
        <div
          v-if="cameraMode === 'physical'"
          class="camera-select-section"
        >
          <div class="section-title">
            选择摄像头设备
          </div>
          <ElSelect
            v-model="selectedCameraId"
            placeholder="请选择摄像头"
            style="width: 100%"
            :disabled="availableCameras.length === 0"
          >
            <ElOption
              v-for="camera in availableCameras"
              :key="camera.id"
              :label="camera.name"
              :value="camera.id"
            />
          </ElSelect>
          <div
            v-if="availableCameras.length === 0"
            class="empty-tip"
          >
            <span class="empty-icon">📷</span>
            <span>未检测到摄像头设备</span>
          </div>
        </div>

        <!-- 虚拟摄像头说明 -->
        <div
          v-if="cameraMode === 'virtual'"
          class="virtual-camera-section"
        >
          <div class="section-title">
            虚拟摄像头说明
          </div>
          <div class="virtual-info">
            <div class="info-item">
              <span class="info-icon">🖥️</span>
              <span>自动捕获教师示教窗口的视频展示区域</span>
            </div>
            <div class="info-item">
              <span class="info-icon">🎯</span>
              <span>无需手动选择，系统自动识别教师窗口</span>
            </div>
            <div class="info-item">
              <span class="info-icon">🎤</span>
              <span>音频使用主机麦克风</span>
            </div>
            <div class="info-item">
              <span class="info-icon">👥</span>
              <span>远程参会者看到教师端的视频画面</span>
            </div>
            <div class="info-item">
              <span class="info-icon">⚠️</span>
              <span>停止共享后自动切回物理摄像头</span>
            </div>
          </div>
        </div>
      </div>

      <template #footer>
        <ElButton @click="showCameraDialog = false">
          取消
        </ElButton>
        <ElButton
          type="primary"
          :disabled="cameraMode === 'physical' && !selectedCameraId"
          @click="switchCamera"
        >
          {{ cameraMode === 'physical' ? '使用摄像头' : '启用虚拟摄像头' }}
        </ElButton>
      </template>
    </ElDialog>

    <!-- 📡 连接远程教师对话框 -->
    <ElDialog
      v-model="showRemoteConnectDialog"
      title="连接远程教师"
      width="480px"
      :close-on-click-modal="false"
    >
      <div class="remote-connect-dialog-content">
        <div class="remote-connect-section">
          <div class="section-title">
            方式一：分享会议信息
          </div>
          <div class="info-row">
            <span class="info-label">会议ID：</span>
            <span class="info-value">{{ currentMeeting?.id || '未创建会议' }}</span>
            <button
              v-if="currentMeeting"
              class="copy-btn"
              @click="copyMeetingInfo"
            >
              <el-icon><CopyDocument /></el-icon>
            </button>
          </div>
          <div class="info-row">
            <span class="info-label">信令地址：</span>
            <span class="info-value">{{ signalingUrl }}</span>
          </div>
          <div class="info-tip">
            将会议ID和信令地址发送给远程教师，对方通过"加入会议"功能即可连接。
          </div>
        </div>

        <div class="remote-connect-divider">
          或
        </div>

        <div class="remote-connect-section">
          <div class="section-title">
            方式二：输入对方 Peer ID 直连
          </div>
          <div class="peer-input-row">
            <input
              v-model="remotePeerIdInput"
              class="peer-id-input"
              placeholder="输入远程教师的 Peer ID"
            >
            <ElButton
              type="primary"
              :loading="remoteConnecting"
              @click="connectByPeerId"
            >
              连接
            </ElButton>
          </div>
        </div>
      </div>
      <template #footer>
        <ElButton @click="showRemoteConnectDialog = false">
          关闭
        </ElButton>
      </template>
    </ElDialog>
  </div>
</template>

<script setup>
import { ref, computed, watch, onUnmounted, nextTick } from 'vue';
import { ElMessage, ElDialog, ElSelect, ElOption, ElButton, ElRadioGroup, ElRadio } from 'element-plus';
import { VideoCamera, User, Monitor, Microphone, VideoStop, VideoPause, CopyDocument, Close, Document, Files, Plus, Connection } from '@/components/icons';
import webrtcService from '@/services/webrtcService';
import meetingStatsService from '@/services/meetingStats';
import { useMultiSiteStore } from '@/stores/multiSiteStore';

const multiSiteStore = useMultiSiteStore();

const localClassroomName = ref('');
const localTeacherName = ref(localStorage.getItem('teacher_name') || '教师');
const newGroupName = ref('');

const handleRegisterClassroom = async () => {
  multiSiteStore.setCurrentClassroom({
    name: localClassroomName.value || `教室-${Date.now().toString(36).slice(-4).toUpperCase()}`,
    teacherName: localTeacherName.value,
  });
  const id = await multiSiteStore.registerClassroom();
  if (id) {
    ElMessage.success('教室已注册');
    localClassroomName.value = multiSiteStore.currentClassroom.name;
  } else {
    ElMessage.error('注册失败');
  }
};

const toggleDiscovery = () => {
  if (multiSiteStore.isDiscovering) {
    multiSiteStore.stopDiscovery();
  } else {
    if (!multiSiteStore.currentClassroom.registered) {
      ElMessage.warning('请先注册本机教室');
      return;
    }
    multiSiteStore.startDiscovery();
  }
};

const handleStartInteraction = async (classroomId) => {
  const success = await multiSiteStore.startInteraction(classroomId);
  if (success) {
    ElMessage.success('互动已发起');
  } else {
    ElMessage.error('发起互动失败');
  }
};

const handleEndInteraction = (sessionId) => {
  multiSiteStore.endInteraction(sessionId);
  ElMessage.info('已断开互动');
};

const handleCreateGroup = async () => {
  const success = await multiSiteStore.createGroup(newGroupName.value);
  if (success) {
    ElMessage.success('互动组创建成功');
    newGroupName.value = '';
  } else {
    ElMessage.error('创建互动组失败');
  }
};

const handleRefreshGroups = async () => {
  await multiSiteStore.refreshGroups();
  ElMessage.info('互动组列表已刷新');
};

const handleJoinGroup = async (groupId) => {
  const success = await multiSiteStore.joinGroup(groupId);
  if (success) {
    ElMessage.success('已加入互动组');
  } else {
    ElMessage.error('加入互动组失败');
  }
};

const handleLeaveGroup = async () => {
  await multiSiteStore.leaveGroup();
  ElMessage.info('已离开互动组');
};

const isDevMode = import.meta.env.DEV

// 入口模式：create = 创建会议, join = 加入会议, schedule = 预约会议
const entryMode = ref('create');

// 创建会议表单
const newMeetingName = ref('');
const newMeetingPassword = ref('');
const requirePassword = ref(false);

// 加入会议表单
const joinMeetingId = ref('');
const joinMeetingPassword = ref('');
const saveMeetingInfo = ref(false);

// 预约会议表单
const scheduleMeetingName = ref('');
const scheduleMeetingDate = ref('');
const scheduleMeetingTime = ref('');
const scheduleMeetingPassword = ref('');
const scheduleRequirePassword = ref(false);

// 会议模式：video = 视频互动, screen = 屏幕共享
const meetingMode = ref('video');

// 会议状态
const isMeetingActive = ref(false);
const isRecording = ref(false);
const isRemoteControlEnabled = ref(true);
const isRemoteControlActive = ref(false);

// WebRTC 连接状态
const isWebRTCConnected = ref(false);
const webRTCInitializing = ref(false);

// 屏幕共享状态
const screenShareStream = ref(null);
const isScreenSharing = ref(false);

// 录制状态
const mediaRecorder = null;
const recordedChunks = [];
const recordedBlob = ref(null);

// 📹 摄像头相关状态
const showCameraDialog = ref(false);
const availableCameras = ref([]);
const selectedCameraId = ref('');
const cameraMode = ref('physical'); // physical: 物理摄像头, virtual: 虚拟摄像头
const videoGridRef = ref(null);

// 远程连接对话框状态
const showRemoteConnectDialog = ref(false);

// 远程教师互动状态
const isRemoteTeacherConnected = ref(false);
const remoteTeacherName = ref('');
const remoteTeacherPeerId = ref(null);
const remotePeerIdInput = ref('');
const remoteConnecting = ref(false);
const signalingUrl = ref('ws://127.0.0.1:8082/webrtc');
const disconnectRemoteTeacher = () => {
  if (remoteTeacherPeerId.value && webrtcService.peers.has(remoteTeacherPeerId.value)) {
    webrtcService.peers.get(remoteTeacherPeerId.value).close();
    webrtcService.peers.delete(remoteTeacherPeerId.value);
  }
  isRemoteTeacherConnected.value = false;
  remoteTeacherName.value = '';
  remoteTeacherPeerId.value = null;
  ElMessage.success('已断开远程教师连接');
};

const copyMeetingInfo = () => {
  if (!currentMeeting.value) {return;}
  const info = `会议ID: ${currentMeeting.value.id}\n信令地址: ${signalingUrl.value}`;
  navigator.clipboard.writeText(info).then(() => {
    ElMessage.success('会议信息已复制到剪贴板');
  }).catch(() => {
    ElMessage.warning('复制失败，请手动复制');
  });
};

const connectByPeerId = async () => {
  const peerId = remotePeerIdInput.value.trim();
  if (!peerId) {
    ElMessage.warning('请输入远程教师的 Peer ID');
    return;
  }
  if (!isMeetingActive.value) {
    ElMessage.warning('请先创建或加入会议');
    return;
  }
  try {
    remoteConnecting.value = true;
    await webrtcService.createPeerConnection(peerId);
    await webrtcService.sendOffer(peerId);
    remoteTeacherPeerId.value = peerId;
    remoteTeacherName.value = `远程教师-${peerId.slice(-4)}`;
    isRemoteTeacherConnected.value = true;
    showRemoteConnectDialog.value = false;
    ElMessage.success('正在连接远程教师...');
  } catch (error) {
    console.error('[视频会议] 连接远程教师失败:', error);
    ElMessage.error(`连接失败: ${error.message}`);
  } finally {
    remoteConnecting.value = false;
  }
};

// 窗口最大化状态（默认全屏）
const isMaximized = ref(true);
const toggleMaximize = () => {
  isMaximized.value = !isMaximized.value;
};
const virtualCanvasRef = ref(null);
let virtualStreamInterval = null;

// 📝 会议记录状态
const isRecordingNotes = ref(false);
const meetingNotes = ref([]);
let speechRecognition = null;

// 自动布局计算属性 - 根据参会人数自动调整
const videoGridLayout = computed(() => {
  const totalParticipants = localParticipants.value.length + remoteParticipants.value.length;

  // 根据总人数返回网格布局
  if (totalParticipants <= 1) {return 1;}      // 1格：1x1
  if (totalParticipants <= 4) {return 2;}      // 4格：2x2
  if (totalParticipants <= 9) {return 3;}      // 9格：3x3
  if (totalParticipants <= 16) {return 4;}     // 16格：4x4
  if (totalParticipants <= 25) {return 5;}     // 25格：5x5
  if (totalParticipants <= 36) {return 6;}     // 36格：6x6
  return 7;                                    // 49格：7x7（最大支持49人）
});

// 最大参会人数
const maxParticipants = 10;

// 当前会议信息
const currentMeeting = ref({
  id: '',
  name: '',
  password: '',
  createdBy: ''
});

// 预约会议列表
const scheduledMeetings = ref([]);

// 本地参会者
const localParticipants = ref([
  { id: 'local-1', name: '我 (教师)', status: 'online' }
]);

// 远程参会者（通过 WebRTC 信令动态加入）
const remoteParticipants = ref([]);

// 🎯 本地视频流与引用
const localStream = ref(null);
const localVideoRef = ref(null);

// 🎯 视频元素引用
const remoteVideoElements = ref([]);

// 🎯 视频加载完成处理
const onVideoLoaded = (participantId) => {
  const participant = remoteParticipants.value.find(p => p.id === participantId);
  if (participant && participant.stream) {
    const videoElement = remoteVideoElements.value.find((el, index) =>
      remoteParticipants.value[index]?.id === participantId
    );
    if (videoElement) {
      videoElement.srcObject = participant.stream;
      console.log(`[视频会议] ${participant.name} 视频元素已加载`);
    }
  }
};

// 🎯 视频播放处理
const onVideoPlay = (participantId) => {
  console.log(`[视频会议] 参会者 ${participantId} 视频开始播放`);
};

// 添加参会者
const addParticipant = () => {
  const existingCount = remoteParticipants.value.length;
  if (existingCount >= maxParticipants) {
    ElMessage.warning(`已达到最大参会人数限制（${maxParticipants}人）`);
    return;
  }

  const newParticipant = {
    id: `remote-${Date.now()}`,
    name: `推车-${String(existingCount + 1).padStart(2, '0')}`,
    status: 'online',
    muted: false,
    speaking: false,
    videoEnabled: true
  };

  remoteParticipants.value.push(newParticipant);

  // 记录统计（模拟）
  meetingStatsService.logParticipantJoin(newParticipant);

  ElMessage.success(`${newParticipant.name} 已加入会议`);
};

// 移除参会者
const removeParticipant = (participant) => {
  const index = remoteParticipants.value.findIndex(p => p.id === participant.id);
  if (index !== -1) {
    remoteParticipants.value.splice(index, 1);

    // 记录统计
    meetingStatsService.logParticipantLeave(participant.id);

    ElMessage.info(`${participant.name} 已离开会议`);
  }
};

// 切换视频开关（是否显示视频画面）
const toggleVideo = (participant) => {
  participant.videoEnabled = !participant.videoEnabled;
  console.log(`[视频会议] ${participant.name} 视频画面${participant.videoEnabled ? '已开启' : '已关闭'}`);

  // 🎯 关联到视频显示区域：通过视频元素控制显示/隐藏
  if (participant.stream) {
    const videoElement = document.querySelector(`[data-participant-id="${participant.id}"] video`);
    if (videoElement) {
      if (participant.videoEnabled) {
        videoElement.style.display = 'block';
        console.log(`[视频会议] 已显示 ${participant.name} 的视频画面`);
      } else {
        videoElement.style.display = 'none';
        console.log(`[视频会议] 已隐藏 ${participant.name} 的视频画面`);
      }
    }
  }

  // 通过 WebRTC 发送视频状态变化
  if (webrtcService.connected) {
    webrtcService.broadcastData({
      type: 'video-state-change',
      participantId: participant.id,
      videoEnabled: participant.videoEnabled
    });
  }

  ElMessage.success(`${participant.name} 视频${participant.videoEnabled ? '已开启' : '已关闭'}`);
};

// 会议时长
const meetingStartTime = ref(null);
const meetingDuration = computed(() => {
  if (!meetingStartTime.value) {return '00:00:00';}
  const diff = Date.now() - meetingStartTime.value;
  const hours = Math.floor(diff / 3600000);
  const minutes = Math.floor((diff % 3600000) / 60000);
  const seconds = Math.floor((diff % 60000) / 1000);
  return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
});

// 自动布局切换监听
let lastLayout = 1;
watch(videoGridLayout, (newLayout) => {
  if (isMeetingActive.value && newLayout !== lastLayout) {
    const layoutNames = {
      1: '1格',
      2: '4格',
      3: '9格',
      4: '16格',
      5: '25格',
      6: '36格',
      7: '49格'
    };
    const layoutName = layoutNames[newLayout] || `${newLayout}格`;
    console.log(`[视频会议] 自动布局切换: ${layoutName}`);
    ElMessage.success(`参会人数变化，自动切换到${layoutName}布局`);
    lastLayout = newLayout;
  }
});

// 关闭窗口
const handleClose = () => {
  if (isMeetingActive.value) {
    ElMessage.warning('会议正在进行中，请先结束会议');
    return;
  }
  window.dispatchEvent(new CustomEvent('close-video-meeting'));
};

// 生成会议ID
const generateMeetingId = () => {
  const prefix = 'MTG';
  const date = new Date();
  const dateStr = `${date.getFullYear()}${String(date.getMonth() + 1).padStart(2, '0')}${String(date.getDate()).padStart(2, '0')}`;
  const randomStr = Math.random().toString(36).substring(2, 6).toUpperCase();
  return `${prefix}-${dateStr}-${randomStr}`;
};

// 创建会议
const createMeeting = async () => {
  if (!newMeetingName.value.trim()) {
    ElMessage.warning('请输入会议名称');
    return;
  }

  try {
    webRTCInitializing.value = true;

    // 初始化 WebRTC 服务
    await webrtcService.initialize();

    // 获取本地媒体流
    await webrtcService.getLocalStream({ video: true, audio: true });

    // 保存本地流并绑定到预览
    localStream.value = webrtcService.getLocalMediaStream();
    await nextTick();
    if (localVideoRef.value && localStream.value) {
      localVideoRef.value.srcObject = localStream.value;
    }

    const meetingId = generateMeetingId();
    currentMeeting.value = {
      id: meetingId,
      name: newMeetingName.value,
      password: requirePassword.value ? newMeetingPassword.value : '',
      createdBy: 'local'
    };

    // 加入会议
    await webrtcService.joinMeeting(currentMeeting.value);

    // 开始统计会话
    meetingStatsService.startSession(currentMeeting.value);

    isMeetingActive.value = true;
    isWebRTCConnected.value = true;
    meetingStartTime.value = Date.now();

    // 设置 WebRTC 回调
    setupWebRTCCallbacks();

    ElMessage.success(`会议已创建\n会议ID：${meetingId}`);

    // 清空表单
    newMeetingName.value = '';
    newMeetingPassword.value = '';
    requirePassword.value = false;
  } catch (error) {
    console.error('[视频会议] 创建会议失败:', error);
    ElMessage.error(`创建会议失败: ${error.message}`);
  } finally {
    webRTCInitializing.value = false;
  }
};

// 加入会议
const joinMeeting = async () => {
  if (!joinMeetingId.value.trim()) {
    ElMessage.warning('请输入会议ID');
    return;
  }

  try {
    webRTCInitializing.value = true;

    // 初始化 WebRTC 服务
    await webrtcService.initialize();

    // 获取本地媒体流
    await webrtcService.getLocalStream({ video: true, audio: true });

    // 保存本地流并绑定到预览
    localStream.value = webrtcService.getLocalMediaStream();
    await nextTick();
    if (localVideoRef.value && localStream.value) {
      localVideoRef.value.srcObject = localStream.value;
    }

    currentMeeting.value = {
      id: joinMeetingId.value,
      name: '远程会议',
      password: joinMeetingPassword.value,
      createdBy: 'remote'
    };

    // 加入会议
    await webrtcService.joinMeeting(currentMeeting.value);

    isMeetingActive.value = true;
    isWebRTCConnected.value = true;
    meetingStartTime.value = Date.now();

    // 设置 WebRTC 回调
    setupWebRTCCallbacks();

    ElMessage.success('已成功加入会议');

    if (saveMeetingInfo.value) {
      localStorage.setItem('lastMeetingId', joinMeetingId.value);
    }
  } catch (error) {
    console.error('[视频会议] 加入会议失败:', error);
    ElMessage.error(`加入会议失败: ${error.message}`);
  } finally {
    webRTCInitializing.value = false;
  }
};

// 预约会议
const scheduleMeeting = () => {
  if (!scheduleMeetingName.value.trim()) {
    ElMessage.warning('请输入会议名称');
    return;
  }
  if (!scheduleMeetingDate.value || !scheduleMeetingTime.value) {
    ElMessage.warning('请选择会议日期和时间');
    return;
  }

  const scheduledTime = `${scheduleMeetingDate.value}T${scheduleMeetingTime.value}`;
  const meetingId = generateMeetingId();

  scheduledMeetings.value.push({
    id: meetingId,
    name: scheduleMeetingName.value,
    scheduledTime,
    password: scheduleRequirePassword.value ? scheduleMeetingPassword.value : '',
    status: 'upcoming'
  });

  ElMessage.success(`会议已预约\n会议ID：${meetingId}\n时间：${formatDate(scheduledTime)}`);

  scheduleMeetingName.value = '';
  scheduleMeetingDate.value = '';
  scheduleMeetingTime.value = '';
  scheduleMeetingPassword.value = '';
  scheduleRequirePassword.value = false;
};

// 加入预约会议
const joinScheduledMeeting = (meeting) => {
  currentMeeting.value = {
    id: meeting.id,
    name: meeting.name,
    password: meeting.password,
    createdBy: 'local'
  };

  isMeetingActive.value = true;
  meetingStartTime.value = Date.now();
  ElMessage.success('已成功加入会议');
};

// 取消预约会议
const cancelScheduledMeeting = (meeting) => {
  const index = scheduledMeetings.value.findIndex(m => m.id === meeting.id);
  if (index !== -1) {
    scheduledMeetings.value.splice(index, 1);
    ElMessage.info('预约会议已取消');
  }
};

// 结束会议
const toggleMeeting = () => {
  // 结束统计会话
  const session = meetingStatsService.endSession();
  if (session) {
    console.log('[视频会议] 会议统计:', meetingStatsService.formatDuration(session.duration));
    meetingStatsService.saveToLocalStorage();
  }

  // 关闭 WebRTC 连接
  webrtcService.closeAll();
  isWebRTCConnected.value = false;

  // 清空本地视频预览
  if (localVideoRef.value) {
    localVideoRef.value.srcObject = null;
  }
  localStream.value = null;

  isMeetingActive.value = false;
  isRecording.value = false;
  isRemoteControlActive.value = false;
  meetingStartTime.value = null;
  currentMeeting.value = { id: '', name: '', password: '', createdBy: '' };

  // 清空远程参会者
  remoteParticipants.value = [];

  ElMessage.info('会议已结束');
};

// 复制会议ID
const copyMeetingId = () => {
  const meetingInfo = `会议ID: ${currentMeeting.value.id}\n会议名称: ${currentMeeting.value.name}`;
  navigator.clipboard.writeText(meetingInfo);
  ElMessage.success('会议信息已复制到剪贴板');
};

// 复制邀请信息
const inviteParticipants = () => {
  const inviteInfo = `邀请您参加视频会议\n会议ID: ${currentMeeting.value.id}\n会议名称: ${currentMeeting.value.name}${currentMeeting.value.password ? `\n会议密码: ${currentMeeting.value.password}` : ''}`;
  navigator.clipboard.writeText(inviteInfo);
  ElMessage.success('邀请信息已复制到剪贴板');
};

// 设置会议模式
const setMeetingMode = async (mode) => {
  if (mode === 'screen' && !isScreenSharing.value) {
    // 切换到屏幕共享模式
    try {
      await startScreenShare();
    } catch (error) {
      console.error('[视频会议] 启动屏幕共享失败:', error);
      ElMessage.error('启动屏幕共享失败');
      return;
    }
  } else if (mode === 'video' && isScreenSharing.value) {
    // 切换到视频模式，停止屏幕共享
    stopScreenShare();
  }

  meetingMode.value = mode;
  ElMessage.success(`已切换到${mode === 'video' ? '视频互动' : '屏幕共享'}模式`);
};

// 开始屏幕共享
const startScreenShare = async () => {
  try {
    console.log('[视频会议] 启动屏幕共享');

    const stream = await navigator.mediaDevices.getDisplayMedia({
      video: {
        cursor: 'always'
      },
      audio: {
        echoCancellation: true,
        noiseSuppression: true,
        sampleRate: 44100
      }
    });

    screenShareStream.value = stream;
    isScreenSharing.value = true;

    // 本地预览切换到屏幕共享画面
    await nextTick();
    if (localVideoRef.value) {
      localVideoRef.value.srcObject = stream;
      localVideoRef.value.classList.remove('local-video-mirror');
    }

    // 替换本地视频轨道
    const localStream = webrtcService.getLocalMediaStream();
    if (localStream) {
      const videoTracks = stream.getVideoTracks();
      const peerConnections = webrtcService.peers;

      // 向所有 P2P 连接替换视频轨道
      peerConnections.forEach((pc, peerId) => {
        const senders = pc.getSenders();
        const videoSender = senders.find(sender =>
          sender.track && sender.track.kind === 'video'
        );

        if (videoSender && videoTracks.length > 0) {
          videoSender.replaceTrack(videoTracks[0]);
          console.log('[视频会议] 已替换视频轨道到:', peerId);
        }
      });
    }

    // 监听流结束事件
    stream.getVideoTracks()[0].onended = () => {
      console.log('[视频会议] 屏幕共享已停止');
      stopScreenShare();
    };

    ElMessage.success('屏幕共享已启动');

    // 记录统计
    meetingStatsService.logScreenShare(true);
  } catch (error) {
    console.error('[视频会议] 屏幕共享失败:', error);
    if (error.name === 'NotAllowedError') {
      ElMessage.warning('用户取消了屏幕共享');
    } else {
      throw error;
    }
  }
};

// 停止屏幕共享
const stopScreenShare = () => {
  try {
    console.log('[视频会议] 停止屏幕共享');

    if (screenShareStream.value) {
      screenShareStream.value.getTracks().forEach(track => track.stop());
      screenShareStream.value = null;
    }

    isScreenSharing.value = false;

    // 恢复本地摄像头预览
    const cameraStream = webrtcService.getLocalMediaStream();
    nextTick(() => {
      if (localVideoRef.value && cameraStream) {
        localVideoRef.value.srcObject = cameraStream;
        localVideoRef.value.classList.add('local-video-mirror');
      }
    });

    // 恢复摄像头视频
    const localStream = webrtcService.getLocalMediaStream();
    if (localStream) {
      const peerConnections = webrtcService.peers;

      peerConnections.forEach((pc, peerId) => {
        const senders = pc.getSenders();
        const videoSender = senders.find(sender =>
          sender.track && sender.track.kind === 'video'
        );

        const cameraTrack = localStream.getVideoTracks()[0];
        if (videoSender && cameraTrack) {
          videoSender.replaceTrack(cameraTrack);
          console.log('[视频会议] 已恢复摄像头视频到:', peerId);
        }
      });
    }

    // 切换回视频模式
    if (meetingMode.value === 'screen') {
      meetingMode.value = 'video';
    }

    ElMessage.info('屏幕共享已停止');

    // 记录统计
    meetingStatsService.logScreenShare(false);
  } catch (error) {
    console.error('[视频会议] 停止屏幕共享失败:', error);
  }
};

// 切换录制
const toggleRecord = async () => {
  if (!isRecording.value) {
    // 开始录制
    await startRecording();
  } else {
    // 停止录制
    stopRecording();
  }
};

// 开始录制
const startRecording = async () => {
  try {
    console.log('[视频会议] 开始录制');

    // 记录统计
    meetingStatsService.logRecordingStart();

    // 创建 MediaStream 用于录制
    const streams = [];

    // 添加本地流
    const localStream = webrtcService.getLocalMediaStream();
    if (localStream) {
      streams.push(localStream);
    }

    // 添加所有远程流
    webrtcService.remoteStreams.forEach((stream, peerId) => {
      streams.push(stream);
    });

    // 合并所有音频轨道（避免音频冲突）
    const audioTracks = streams.flatMap(s => s.getAudioTracks());
    const videoTracks = streams.flatMap(s => s.getVideoTracks());

    // 创建新的 MediaStream（只保留第一个视频轨道，但保留所有音频轨道）
    const combinedStream = new MediaStream([
      ...(videoTracks.length > 0 ? [videoTracks[0]] : []),
      ...audioTracks
    ]);

    // 创建 MediaRecorder
    const options = { mimeType: 'video/webm; codecs=vp9' };
    if (!MediaRecorder.isTypeSupported(options.mimeType)) {
      options.mimeType = 'video/webm; codecs=vp8';
      if (!MediaRecorder.isTypeSupported(options.mimeType)) {
        options.mimeType = 'video/webm';
      }
    }

    const recorder = new MediaRecorder(combinedStream, options);
    recordedChunks.length = 0;

    recorder.ondataavailable = (event) => {
      if (event.data && event.data.size > 0) {
        recordedChunks.push(event.data);
      }
    };

    recorder.onstop = () => {
      const blob = new Blob(recordedChunks, { type: 'video/webm' });
      recordedBlob.value = blob;
      console.log('[视频会议] 录制完成, 大小:', blob.size, 'bytes');
      ElMessage.success(`录制已完成，文件大小: ${(blob.size / 1024 / 1024).toFixed(2)} MB`);

      // 记录统计
      meetingStatsService.logRecordingEnd({
        mimeType: blob.type,
        size: blob.size
      });

      // 下载录制文件
      downloadRecording(blob);
    };

    recorder.start(1000); // 每秒收集一次数据
    window.videoMeetingRecorder = recorder;

    isRecording.value = true;
    ElMessage.success('互动录制已开始');
  } catch (error) {
    console.error('[视频会议] 开始录制失败:', error);
    ElMessage.error('开始录制失败');
  }
};

// 停止录制
const stopRecording = () => {
  try {
    console.log('[视频会议] 停止录制');

    const recorder = window.videoMeetingRecorder;
    if (recorder && recorder.state !== 'inactive') {
      recorder.stop();

      // 记录统计
      meetingStatsService.logRecordingEnd({
        mimeType: recordedBlob.value?.type,
        size: recordedBlob.value?.size
      });
    }

    isRecording.value = false;
    ElMessage.info('互动录制已停止');
  } catch (error) {
    console.error('[视频会议] 停止录制失败:', error);
  }
};

// 下载录制文件
const downloadRecording = (blob) => {
  try {
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `meeting_${currentMeeting.value.id}_${Date.now()}.webm`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  } catch (error) {
    console.error('[视频会议] 下载录制失败:', error);
  }
};

// 📹 摄像头管理功能

// 打开摄像头选择对话框
const openCameraDialog = async () => {
  try {
    await enumerateCameras();
    showCameraDialog.value = true;
  } catch (error) {
    console.error('[视频会议] 打开摄像头对话框失败:', error);
    ElMessage.error('获取摄像头设备列表失败');
  }
};

// 枚举系统摄像头设备
const enumerateCameras = async () => {
  try {
    const devices = await navigator.mediaDevices.enumerateDevices();
    const cameras = devices.filter(device => device.kind === 'videoinput');
    availableCameras.value = cameras.map(camera => ({
      id: camera.deviceId,
      name: camera.label || `摄像头 ${availableCameras.value.length + 1}`
    }));
    if (availableCameras.value.length > 0 && !selectedCameraId.value) {
      selectedCameraId.value = availableCameras.value[0].id;
    }
    console.log('[视频会议] 已枚举摄像头设备:', availableCameras.value);
  } catch (error) {
    console.error('[视频会议] 枚举摄像头设备失败:', error);
    availableCameras.value = [];
  }
};

// 切换摄像头
const switchCamera = async () => {
  if (!isMeetingActive.value) {
    ElMessage.warning('请先加入会议');
    return;
  }

  try {
    if (cameraMode.value === 'physical') {
      // 使用物理摄像头
      await switchToPhysicalCamera(selectedCameraId.value);
    } else {
      // 使用虚拟摄像头（视频展示区域画面）
      await switchToVirtualCamera();
    }
    showCameraDialog.value = false;
    ElMessage.success(cameraMode.value === 'physical' ? '已切换摄像头' : '已切换到虚拟摄像头');
  } catch (error) {
    console.error('[视频会议] 切换摄像头失败:', error);
    ElMessage.error('切换摄像头失败: ' + error.message);
  }
};

// 切换到物理摄像头
const switchToPhysicalCamera = async (deviceId) => {
  try {
    // 获取新的摄像头流
    const stream = await navigator.mediaDevices.getUserMedia({
      video: {
        deviceId: { exact: deviceId },
        width: { ideal: 1920, min: 640 },
        height: { ideal: 1080, min: 480 },
        frameRate: { ideal: 30 }
      },
      audio: true
    });

    // 更新本地预览
    await nextTick();
    if (localVideoRef.value) {
      localVideoRef.value.srcObject = stream;
      localVideoRef.value.classList.add('local-video-mirror');
    }

    // 更新 WebRTC 视频轨道
    const peerConnections = webrtcService.peers;
    const videoTracks = stream.getVideoTracks();

    peerConnections.forEach((pc, peerId) => {
      const senders = pc.getSenders();
      const videoSender = senders.find(sender =>
        sender.track && sender.track.kind === 'video'
      );
      if (videoSender && videoTracks.length > 0) {
        videoSender.replaceTrack(videoTracks[0]);
        console.log('[视频会议] 已替换视频轨道到:', peerId);
      }
    });

    // 更新 webrtcService 的本地流
    webrtcService.updateLocalStream(stream);
    localStream.value = stream;

    // 停止虚拟摄像头
    stopVirtualCamera();

    console.log('[视频会议] 已切换到物理摄像头:', deviceId);
  } catch (error) {
    console.error('[视频会议] 切换到物理摄像头失败:', error);
    throw error;
  }
};

// 切换到虚拟摄像头（参考直播到学生端的实现原理）
const switchToVirtualCamera = async () => {
  try {
    // 停止当前的物理摄像头流
    if (localStream.value) {
      localStream.value.getVideoTracks().forEach(track => track.stop());
    }

    // 创建虚拟摄像头流（参考直播推流实现：捕获指定屏幕/窗口画面）
    const virtualStream = await createVirtualCameraStream();

    // 更新本地预览
    await nextTick();
    if (localVideoRef.value) {
      localVideoRef.value.srcObject = virtualStream;
      localVideoRef.value.classList.remove('local-video-mirror');
    }

    // 更新 WebRTC 视频轨道
    const peerConnections = webrtcService.peers;
    const videoTracks = virtualStream.getVideoTracks();

    peerConnections.forEach((pc, peerId) => {
      const senders = pc.getSenders();
      const videoSender = senders.find(sender =>
        sender.track && sender.track.kind === 'video'
      );
      if (videoSender && videoTracks.length > 0) {
        videoSender.replaceTrack(videoTracks[0]);
        console.log('[视频会议] 已替换视频轨道为虚拟摄像头:', peerId);
      }
    });

    // 更新 webrtcService 的本地流
    webrtcService.updateLocalStream(virtualStream);
    localStream.value = virtualStream;

    console.log('[视频会议] 已切换到虚拟摄像头');
  } catch (error) {
    console.error('[视频会议] 切换到虚拟摄像头失败:', error);
    throw error;
  }
};

// 创建虚拟摄像头流（自动捕获教师示教窗口的视频展示区域）
// 使用后端 API 截图教师示教窗口画面
const createVirtualCameraStream = async () => {
  // 步骤 1：创建隐藏的 Canvas
  const canvas = document.createElement('canvas');
  canvas.width = 1920;
  canvas.height = 1080;
  canvas.style.position = 'fixed';
  canvas.style.left = '-99999px';
  canvas.style.top = '0';
  // 步骤 2：使用 getDisplayMedia 捕获屏幕/窗口
  const displayStream = await navigator.mediaDevices.getDisplayMedia({
    video: {
      cursor: 'always',
      width: { ideal: 1920 },
      height: { ideal: 1080 },
      frameRate: { ideal: 30 }
    },
    audio: false
  });

  const videoTrack = displayStream.getVideoTracks()[0];

  videoTrack.addEventListener('ended', () => {
    console.log('[视频会议] 屏幕共享已结束');
    document.body.removeChild(canvas);
  });

  // 将屏幕流绘制到 canvas 以保持统一接口
  const ctx = canvas.getContext('2d');
  const video = document.createElement('video');
  video.srcObject = displayStream;
  video.autoplay = true;
  video.playsInline = true;

  video.onloadedmetadata = () => {
    canvas.width = video.videoWidth || 1920;
    canvas.height = video.videoHeight || 1080;

    const drawFrame = () => {
      if (video.readyState === 4) {
        ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
      }
      requestAnimationFrame(drawFrame);
    };
    drawFrame();
  };

  // 步骤 4：获取麦克风音频
  let audioStream = null;
  try {
    audioStream = await navigator.mediaDevices.getUserMedia({
      audio: {
        echoCancellation: true,
        noiseSuppression: true,
        sampleRate: 44100
      }
    });
    console.log('[视频会议] 已获取麦克风音频');
  } catch (error) {
    console.warn('[视频会议] 获取麦克风失败，仅使用视频:', error);
  }

  // 步骤 5：合并视频和音频
  const tracks = [videoTrack];
  if (audioStream) {
    tracks.push(...audioStream.getAudioTracks());
  }

  const virtualStream = new MediaStream(tracks);
  virtualStream.canvas = canvas;
  virtualStream.videoElement = video;

  console.log('[视频会议] 虚拟摄像头流创建完成（屏幕共享）');
  return virtualStream;
};

// 使用 flv.js 拉流并通过 Canvas 捕获生成 MediaStream
const createFlvCanvasStream = (flvUrl) => {
  return new Promise((resolve, reject) => {
    import('flv.js').then(({ default: flvjs }) => {
      if (!flvjs.isSupported()) {
        reject(new Error('浏览器不支持 FLV 播放'));
        return;
      }

      const video = document.createElement('video');
      video.style.position = 'fixed';
      video.style.left = '-99999px';
      video.style.top = '0';
      video.style.width = '1920px';
      video.style.height = '1080px';
      video.autoplay = true;
      video.playsInline = true;
      document.body.appendChild(video);

      const flvPlayer = flvjs.createPlayer({
        type: 'flv',
        url: flvUrl,
        isLive: true,
        hasAudio: false,
        hasVideo: true
      });

      flvPlayer.attachMediaElement(video);
      flvPlayer.load();
      flvPlayer.play().catch(() => {});

      flvPlayer.on(flvjs.Events.ERROR, (errorType, errorDetail) => {
        console.error('[视频会议] FLV 播放器错误:', errorType, errorDetail);
        flvPlayer.destroy();
        document.body.removeChild(video);
        reject(new Error('FLV 播放失败'));
      });

      const onVideoReady = () => {
        video.removeEventListener('loadedmetadata', onVideoReady);
        video.removeEventListener('playing', onVideoReady);

        const canvas = document.createElement('canvas');
        canvas.width = video.videoWidth || 1920;
        canvas.height = video.videoHeight || 1080;
        canvas.style.position = 'fixed';
        canvas.style.left = '-99999px';
        canvas.style.top = '0';
        document.body.appendChild(canvas);

        const ctx = canvas.getContext('2d');
        const captureInterval = setInterval(() => {
          if (video.readyState >= 2) {
            ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
          }
        }, 33);

        const videoTrack = canvas.captureStream(30).getVideoTracks()[0];
        videoTrack.addEventListener('ended', () => {
          clearInterval(captureInterval);
          flvPlayer.destroy();
          document.body.removeChild(video);
          document.body.removeChild(canvas);
        });

        const stream = new MediaStream([videoTrack]);
        resolve(stream);
      };

      video.addEventListener('loadedmetadata', onVideoReady);
      video.addEventListener('playing', onVideoReady);

      setTimeout(() => {
        if (video.readyState < 2) {
          flvPlayer.destroy();
          document.body.removeChild(video);
          reject(new Error('FLV 加载超时'));
        }
      }, 10000);
    }).catch(error => {
      reject(error);
    });
  });
};

// 回退方案：使用 getDisplayMedia 让用户选择窗口
const createVirtualCameraStreamFallback = async () => {
  console.log('[视频会议] 使用回退方案：getDisplayMedia');

  const displayStream = await navigator.mediaDevices.getDisplayMedia({
    video: {
      displaySurface: 'window',
      width: { ideal: 1920, max: 1920 },
      height: { ideal: 1080, max: 1080 },
      frameRate: { ideal: 30, max: 30 }
    },
    audio: false
  });

  let audioStream = null;
  try {
    audioStream = await navigator.mediaDevices.getUserMedia({
      audio: {
        echoCancellation: true,
        noiseSuppression: true,
        sampleRate: 44100
      }
    });
  } catch (error) {
    console.warn('[视频会议] 获取麦克风失败:', error);
  }

  const tracks = [...displayStream.getVideoTracks()];
  if (audioStream) {
    tracks.push(...audioStream.getAudioTracks());
  }

  const virtualStream = new MediaStream(tracks);

  const videoTrack = displayStream.getVideoTracks()[0];
  if (videoTrack) {
    videoTrack.addEventListener('ended', () => {
      console.log('[视频会议] 显示源已结束');
      if (cameraMode.value === 'virtual') {
        ElMessage.warning('显示源已结束，请重新选择');
        cameraMode.value = 'physical';
      }
    });
  }

  return virtualStream;
};

// 停止虚拟摄像头（getDisplayMedia 方式无需手动停止轨道，用户停止共享会自动触发 ended 事件）
const stopVirtualCamera = () => {
  // 兼容旧的 canvas 清理逻辑（保留以防回滚）
  if (virtualStreamInterval) {
    clearInterval(virtualStreamInterval);
    virtualStreamInterval = null;
  }
  if (virtualCanvasRef.value && virtualCanvasRef.value.parentNode) {
    virtualCanvasRef.value.parentNode.removeChild(virtualCanvasRef.value);
    virtualCanvasRef.value = null;
  }
};

// 切换远程控制
const toggleRemoteControl = async () => {
  if (isRemoteControlActive.value) {
    // 停止远程控制
    isRemoteControlActive.value = false;
    ElMessage.info('远程控制已停止');
  } else {
    // 发起远程控制
    try {
      // 发送远程控制请求到所有参会者
      webrtcService.broadcastData({
        type: 'remote-control-request',
        from: webrtcService.participantId,
        timestamp: new Date().toISOString()
      });

      isRemoteControlActive.value = true;
      ElMessage.success('已发起远程控制请求');

      // 记录统计
      meetingStatsService.logRemoteControl(true);
    } catch (error) {
      console.error('[视频会议] 远程控制失败:', error);
      ElMessage.error('发起远程控制失败');
    }
  }
};

// 静音/取消静音（关联到"音频"面板的设置）
const toggleMute = (participant) => {
  participant.muted = !participant.muted;
  console.log(`[视频会议] ${participant.name} 静音状态: ${participant.muted}`);

  // 🎯 关联到"音频"选项：控制音频轨道的启用/禁用
  if (participant.stream) {
    const audioTracks = participant.stream.getAudioTracks();
    audioTracks.forEach(track => {
      track.enabled = !participant.muted;
      console.log(`[视频会议] ${participant.name} 音频轨道${participant.muted ? '已禁用' : '已启用'}`);
    });
  }

  // 🎯 同步到 TeacherWindow 的音频设置
  if (window.teacherWindowAudioSettings) {
    window.teacherWindowAudioSettings.participantMuted = {
      participantId: participant.id,
      muted: participant.muted
    };

    // 发送事件到 TeacherWindow
    window.dispatchEvent(new CustomEvent('video-meeting-audio-state', {
      detail: {
        participantId: participant.id,
        muted: participant.muted
      }
    }));

    console.log('[视频会议] 音频状态已同步到 TeacherWindow');
  }

  // 通过 WebRTC 发送静音状态变化
  if (webrtcService.connected) {
    webrtcService.broadcastData({
      type: 'audio-state-change',
      participantId: participant.id,
      muted: participant.muted
    });
  }

  ElMessage.success(`${participant.name} 已${participant.muted ? '静音' : '取消静音'}`);
};

// 获取状态文本
const getStatusText = (status) => {
  const statusMap = {
    online: '在线',
    offline: '离线',
    connecting: '连接中'
  };
  return statusMap[status] || '未知';
};

// 获取会议状态文本
const getMeetingStatusText = (status) => {
  const statusMap = {
    upcoming: '即将开始',
    ongoing: '进行中',
    ended: '已结束',
    cancelled: '已取消'
  };
  return statusMap[status] || '未知';
};

// 格式化日期
const formatDate = (dateStr) => {
  const date = new Date(dateStr);
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
};

// 设置 WebRTC 回调
const setupWebRTCCallbacks = () => {
  // 更新信令地址显示
  if (webrtcService.socketUrl) {
    signalingUrl.value = webrtcService.socketUrl;
  }

  // 参会者加入回调
  webrtcService.on('participant-join', (participant) => {
    console.log('[视频会议] 参会者加入:', participant);

    // 记录统计
    meetingStatsService.logParticipantJoin(participant);

    // 添加到远程参会者列表
    const newParticipant = {
      id: participant.id,
      name: participant.name || `参会者-${participant.id.slice(-4)}`,
      status: 'online',
      muted: false,
      speaking: false,
      videoEnabled: true
    };

    // 检查是否已存在
    const exists = remoteParticipants.value.find(p => p.id === participant.id);
    if (!exists) {
      remoteParticipants.value.push(newParticipant);
    }

    // 自动识别为远程教师（如果当前未连接远程教师）
    if (!isRemoteTeacherConnected.value) {
      remoteTeacherPeerId.value = participant.id;
      remoteTeacherName.value = newParticipant.name;
      isRemoteTeacherConnected.value = true;
      ElMessage.success(`远程教师 ${newParticipant.name} 已加入`);
    }
  });

  // 参会者离开回调
  webrtcService.on('participant-leave', (participantId) => {
    console.log('[视频会议] 参会者离开:', participantId);

    // 记录统计
    meetingStatsService.logParticipantLeave(participantId);

    // 从远程参会者列表中移除
    const index = remoteParticipants.value.findIndex(p => p.id === participantId);
    if (index !== -1) {
      const participant = remoteParticipants.value[index];
      remoteParticipants.value.splice(index, 1);
      ElMessage.info(`${participant.name} 已离开会议`);
    }
  });

  // 远程流回调
  webrtcService.on('remote-stream', (peerId, stream) => {
    console.log('[视频会议] 收到远程流:', peerId);

    // 找到对应的参会者并关联流
    const participant = remoteParticipants.value.find(p => p.id === peerId);
    if (participant) {
      participant.stream = stream;

      // 🎯 关联到视频显示区域
      nextTick(() => {
        const videoElement = remoteVideoElements.value.find((el, index) =>
          remoteParticipants.value[index]?.id === peerId
        );
        if (videoElement) {
          videoElement.srcObject = stream;
          console.log(`[视频会议] ${participant.name} 的流已关联到视频元素`);
        }
      });
    }
  });
};

// 加载保存的会议信息
const loadSavedMeetingInfo = () => {
  const lastMeetingId = localStorage.getItem('lastMeetingId');
  if (lastMeetingId) {
    joinMeetingId.value = lastMeetingId;
  }
};

// 📝 会议记录相关方法

// 切换会议记录状态
const toggleMeetingNotesRecording = () => {
  if (isRecordingNotes.value) {
    stopMeetingNotesRecording();
  } else {
    startMeetingNotesRecording();
  }
};

// 开始会议记录
const startMeetingNotesRecording = () => {
  if (!('webkitSpeechRecognition' in window || 'SpeechRecognition' in window)) {
    ElMessage.warning('您的浏览器不支持语音识别功能');
    return;
  }

  const SpeechRecognition = window.SpeechRecognition || window.webkitSpeechRecognition;
  speechRecognition = new SpeechRecognition();
  speechRecognition.lang = 'zh-CN';
  speechRecognition.continuous = true;
  speechRecognition.interimResults = false;

  speechRecognition.onresult = (event) => {
    const transcript = event.results[event.results.length - 1][0].transcript;
    if (transcript.trim()) {
      addMeetingNote(transcript.trim());
    }
  };

  speechRecognition.onerror = (event) => {
    console.error('[会议记录] 语音识别错误:', event.error);
    if (event.error === 'not-allowed') {
      ElMessage.error('未授权使用麦克风，请检查浏览器权限设置');
      stopMeetingNotesRecording();
    }
  };

  speechRecognition.onend = () => {
    // 如果仍在记录状态且识别器仍存在，自动重启
    if (isRecordingNotes.value && speechRecognition) {
      try {
        speechRecognition.start();
      } catch (e) {
        console.warn('[会议记录] 重启识别失败:', e);
      }
    }
  };

  try {
    speechRecognition.start();
    isRecordingNotes.value = true;
    ElMessage.success('会议记录已开始');
  } catch (e) {
    console.error('[会议记录] 启动失败:', e);
    ElMessage.error('启动会议记录失败');
  }
};

// 停止会议记录
const stopMeetingNotesRecording = () => {
  isRecordingNotes.value = false;
  if (speechRecognition) {
    speechRecognition.stop();
    speechRecognition = null;
  }
  ElMessage.info('会议记录已停止');
};

// 添加会议记录
const addMeetingNote = (content) => {
  const note = {
    timestamp: Date.now(),
    content: content,
    speaker: '教师'
  };
  meetingNotes.value.push(note);
  console.log('[会议记录] 新增记录:', note);
};

// 格式化记录时间
const formatNoteTime = (timestamp) => {
  const date = new Date(timestamp);
  const hours = String(date.getHours()).padStart(2, '0');
  const minutes = String(date.getMinutes()).padStart(2, '0');
  const seconds = String(date.getSeconds()).padStart(2, '0');
  return `${hours}:${minutes}:${seconds}`;
};

// 导出会议记录
const exportMeetingNotes = (format) => {
  if (meetingNotes.value.length === 0) {
    ElMessage.warning('暂无会议记录可导出');
    return;
  }

  let content = '';
  let filename = '';
  let mimeType = '';

  if (format === 'txt') {
    content = meetingNotes.value.map(note =>
      `[${formatNoteTime(note.timestamp)}] ${note.speaker}: ${note.content}`
    ).join('\n\n');
    filename = `会议纪要_${new Date().toISOString().slice(0, 10)}.txt`;
    mimeType = 'text/plain;charset=utf-8';
  } else if (format === 'json') {
    content = JSON.stringify(meetingNotes.value, null, 2);
    filename = `会议纪要_${new Date().toISOString().slice(0, 10)}.json`;
    mimeType = 'application/json;charset=utf-8';
  }

  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);

  ElMessage.success(`会议记录已导出为${format.toUpperCase()}格式`);
};

// 初始化
loadSavedMeetingInfo();

// 组件卸载时清理
onUnmounted(() => {
  if (isWebRTCConnected.value) {
    webrtcService.closeAll();
  }
  // 清理屏幕共享流
  if (screenShareStream.value) {
    screenShareStream.value.getTracks().forEach(track => track.stop());
    screenShareStream.value = null;
  }
  // 清理虚拟摄像头定时器
  if (virtualStreamInterval) {
    clearInterval(virtualStreamInterval);
    virtualStreamInterval = null;
  }
  // 清理会议记录
  if (isRecordingNotes.value) {
    stopMeetingNotesRecording();
  }
});
</script>

<style lang="scss" scoped>
.video-meeting-window {
  position: fixed;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: 95vw;
  height: 95vh;
  max-width: 1600px;
  max-height: 1000px;
  min-width: 800px;
  min-height: 600px;
  display: flex;
  flex-direction: column;
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
  border-radius: 12px;
  box-shadow: 0 8px 32px rgba(0, 0, 0, 0.5);
  border: 1px solid var(--oem-border, #1B2432);
  z-index: 9999;
  overflow: hidden;

  &.maximized {
    top: 0;
    left: 0;
    transform: none;
    width: 100vw;
    height: 100vh;
    max-width: none;
    max-height: none;
    border-radius: 0;
    border: none;
  }

  /* 超大屏幕优化 */
  @media (min-width: 1920px) {
    max-width: 1800px;
    max-height: 1100px;
  }

  /* 响应式设计 */
  @media (max-width: 1024px) {
    width: 98vw;
    height: 98vh;
    min-width: 600px;
    min-height: 500px;
  }

  @media (max-width: 768px) {
    width: 100vw;
    height: 100vh;
    min-width: auto;
    min-height: auto;
    border-radius: 0;
    top: 0;
    left: 0;
    transform: none;
  }
}

/* 标题栏 */
.title-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 32px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-bottom: 1px solid var(--oem-border, #1B2432);
  flex-shrink: 0;
  -webkit-app-region: drag;
  padding: 0 16px;

  /* 响应式调整 */
  @media (max-width: 768px) {
    height: 40px;
    padding: 0 12px;
  }

  .window-title {
    font-size: 13px;
    font-weight: 500;
    flex: 1;
    text-align: center;

    /* 响应式调整 */
    @media (max-width: 768px) {
      font-size: 14px;
    }
  }

  .window-spacer {
    width: 32px;
    flex-shrink: 0;

    /* 响应式调整 */
    @media (max-width: 768px) {
      width: 24px;
    }
  }

  .window-controls {
    display: flex;
    -webkit-app-region: no-drag;
    flex-shrink: 0;

    .window-btn {
      width: 32px;
      height: 32px;
      display: flex;
      align-items: center;
      justify-content: center;
      background: transparent;
      border: none;
      color: var(--oem-text, #D6DFE9);
      cursor: pointer;
      transition: background 0.2s;
      border-radius: 6px;

      &:hover {
        background: rgba(255, 82, 82, 0.2);
        color: #FF5252;
      }

      &:active {
        background: rgba(255, 82, 82, 0.4);
      }

      /* 响应式调整 */
      @media (max-width: 768px) {
        width: 36px;
        height: 36px;
      }

      .el-icon {
        font-size: 14px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          font-size: 16px;
        }
      }

      &.close {
        &:hover {
          background: #FF5252;
          color: white;
        }
      }
    }
  }
}

/* 主内容区 */
.main-content {
  flex: 1;
  display: flex;
  overflow: hidden;

  /* 响应式：小屏幕时改变布局 */
  @media (max-width: 768px) {
    flex-direction: column;
  }
}

/* 会议入口 */
.meeting-entry {
  flex: 1;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding: 24px 40px;
  overflow: hidden;
  -webkit-overflow-scrolling: touch;

  /* 响应式调整 */
  @media (max-width: 768px) {
    padding: 16px 20px;
  }

  .entry-container {
    width: 100%;
    max-width: 500px;
    background: var(--oem-panel-bg-2, #0E1522);
    border-radius: 12px;
    padding: 24px;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.3);
    margin: auto 0;

    /* 响应式调整 */
    @media (max-width: 768px) {
      max-width: 100%;
      padding: 16px;
      margin: 0;
    }
  }

    .entry-tabs {
      display: grid;
      grid-template-columns: 1fr 1fr 1fr;
      gap: 8px;
      margin-bottom: 20px;

      /* 响应式调整 */
      @media (max-width: 768px) {
        gap: 6px;
        margin-bottom: 16px;
      }

      .entry-tab {
        padding: 12px;
        background: var(--oem-app-bg, #05070C);
        border: 1px solid var(--oem-hover, #16202E);
        border-radius: 6px;
        color: var(--oem-text, #D6DFE9);
        cursor: pointer;
        transition: all 0.2s;
        font-family: inherit;
        font-size: 13px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          padding: 10px 8px;
          font-size: 12px;
        }

      &:hover {
        background: var(--oem-hover, #16202E);
      }

      &.active {
        background: var(--oem-primary, #3B82F6);
        color: var(--oem-app-bg, #05070C);
        border-color: var(--oem-primary, #3B82F6);
        font-weight: 600;
      }
    }
  }

  .entry-form {
    .form-group {
      margin-bottom: 16px;

      /* 响应式调整 */
      @media (max-width: 768px) {
        margin-bottom: 12px;
      }

      &:last-child {
        margin-bottom: 0;
      }

      label {
        display: block;
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 13px;
        margin-bottom: 6px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          font-size: 12px;
          margin-bottom: 4px;
        }
      }

      input[type="text"],
      input[type="password"],
      input[type="date"],
      input[type="time"] {
        width: 100%;
        padding: 12px;
        background: var(--oem-app-bg, #05070C);
        border: 1px solid var(--oem-hover, #16202E);
        border-radius: 6px;
        color: var(--oem-text, #D6DFE9);
        font-size: 14px;
        font-family: inherit;

        /* 响应式调整 */
        @media (max-width: 768px) {
          padding: 10px;
          font-size: 13px;
        }

        &::placeholder {
          color: var(--oem-text-dim, #7D8DA1);
        }

        &:focus {
          outline: none;
          border-color: var(--oem-primary, #3B82F6);
        }
      }

      &.checkbox {
        display: flex;
        align-items: center;
        gap: 8px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          gap: 6px;
        }

        input[type="checkbox"] {
          width: 16px;
          height: 16px;
          cursor: pointer;

          /* 响应式调整 */
          @media (max-width: 768px) {
            width: 14px;
            height: 14px;
          }
        }

        label {
          margin-bottom: 0;
          cursor: pointer;
        }
      }
    }

    .submit-btn {
      width: 100%;
      padding: 14px;
      background: var(--oem-primary, #3B82F6);
      border: none;
      border-radius: 6px;
      color: var(--oem-app-bg, #05070C);
      font-size: 15px;
      font-weight: 600;
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;
      margin-top: 8px;

      /* 响应式调整 */
      @media (max-width: 768px) {
        padding: 12px;
        font-size: 14px;
        margin-top: 6px;
      }

      &:hover {
        background: #38B6FF;
      }
    }
  }

  .scheduled-list {
    margin-top: 20px;

    .section-header {
      margin-bottom: 12px;

      .section-title {
        color: var(--oem-text, #D6DFE9);
        font-size: 14px;
        font-weight: 500;
      }
    }

    .empty-state {
      color: var(--oem-text-dim, #7D8DA1);
      text-align: center;
      padding: 30px;
      font-size: 13px;
    }

    .meeting-list {
      display: flex;
      flex-direction: column;
      gap: 8px;
    }

    .meeting-item {
      background: var(--oem-app-bg, #05070C);
      border-radius: 8px;
      padding: 12px;
      border: 1px solid var(--oem-border, #1B2432);

      .meeting-info {
        margin-bottom: 8px;

        .meeting-name {
          color: var(--oem-text, #D6DFE9);
          font-size: 13px;
          font-weight: 500;
          margin-bottom: 4px;
        }

        .meeting-time {
          color: var(--oem-text-dim, #7D8DA1);
          font-size: 11px;
        }
      }

      .meeting-status {
        margin-bottom: 8px;

        .status-badge {
          padding: 3px 8px;
          border-radius: 10px;
          font-size: 11px;

          &.upcoming {
            background: rgba(247, 184, 1, 0.2);
            color: #F7B801;
          }

          &.ongoing {
            background: rgba(59, 130, 246, 0.2);
            color: var(--oem-primary, #3B82F6);
          }

          &.ended {
            background: rgba(119, 141, 169, 0.2);
            color: var(--oem-text-dim, #7D8DA1);
          }

          &.cancelled {
            background: rgba(255, 82, 82, 0.2);
            color: #FF5252;
          }
        }
      }

      .meeting-actions {
        display: flex;
        gap: 8px;

        .action-btn {
          flex: 1;
          padding: 8px;
          border: none;
          border-radius: 4px;
          font-size: 11px;
          cursor: pointer;
          transition: all 0.2s;
          font-family: inherit;

          &.primary {
            background: var(--oem-primary, #3B82F6);
            color: var(--oem-app-bg, #05070C);

            &:hover {
              background: #38B6FF;
            }
          }

          &.danger {
            background: #FF5252;
            color: var(--oem-text, #D6DFE9);

            &:hover {
              background: #E53935;
            }
          }
        }
      }
    }
  }
}

/* 会议进行中 */
.meeting-active {
  flex: 1;
  display: flex;
  overflow: hidden;
}

/* 视频网格 */
.video-grid-container {
  flex: 1;
  padding: 16px;
  overflow: auto;

  /* 响应式调整 */
  @media (max-width: 768px) {
    padding: 8px;
    flex: 1;
    order: 1;
  }

  .video-grid {
    display: grid;
    gap: 12px;
    height: 100%;

    /* 响应式：自动调整网格列数 */
    @media (max-width: 1024px) {
      gap: 8px;
    }

    @media (max-width: 768px) {
      gap: 6px;
    }

    &.grid-1 {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr;
    }

    &.grid-2 {
      grid-template-columns: repeat(2, 1fr);
      grid-template-rows: repeat(2, 1fr);
    }

    &.grid-3 {
      grid-template-columns: repeat(3, 1fr);
      grid-template-rows: repeat(3, 1fr);
    }

    &.grid-4 {
      grid-template-columns: repeat(4, 1fr);
      grid-template-rows: repeat(4, 1fr);
    }

    &.grid-5 {
      grid-template-columns: repeat(5, 1fr);
      grid-template-rows: repeat(5, 1fr);
    }

    &.grid-6 {
      grid-template-columns: repeat(6, 1fr);
      grid-template-rows: repeat(6, 1fr);
    }

    &.grid-7 {
      grid-template-columns: repeat(7, 1fr);
      grid-template-rows: repeat(7, 1fr);
    }

    .video-item {
      background: var(--oem-panel-bg-2, #0E1522);
      border-radius: 8px;
      border: 2px solid var(--oem-border, #1B2432);
      display: flex;
      align-items: center;
      justify-content: center;
      position: relative;
      overflow: hidden;
      transition: all 0.2s;

      /* 响应式调整 */
      @media (max-width: 768px) {
        border-width: 1px;
        border-radius: 6px;
      }

      /* 视频元素 */
      video {
        width: 100%;
        height: 100%;
        object-fit: cover;
        position: absolute;
        top: 0;
        left: 0;
        background: #000;
      }

      .video-placeholder {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        color: var(--oem-text-dim, #7D8DA1);
        position: relative;
        z-index: 1;

        .el-icon {
          font-size: 48px;
        }

        span {
          font-size: 14px;
        }

        /* 响应式调整 */
        @media (max-width: 768px) {
          .el-icon {
            font-size: 32px;
          }

          span {
            font-size: 12px;
          }
        }
      }

      &.speaking {
        border-color: var(--oem-primary, #3B82F6);
      }

      &.muted {
        opacity: 0.8;
      }

      /* 视频禁用状态 */
      &.video-disabled {
        background: var(--oem-app-bg, #05070C);

        .video-placeholder {
          opacity: 0.5;
        }

        video {
          display: none;
        }
      }

      .video-placeholder {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        color: var(--oem-text-dim, #7D8DA1);

        .el-icon {
          font-size: 48px;
        }

        span {
          font-size: 14px;
        }
      }

      .video-status-badge {
        position: absolute;
        top: 8px;
        left: 8px;
        padding: 3px 8px;
        border-radius: 10px;
        font-size: 11px;
        z-index: 2;

        &.online {
          background: rgba(59, 130, 246, 0.2);
          color: var(--oem-primary, #3B82F6);
        }

        &.offline {
          background: rgba(119, 141, 169, 0.2);
          color: var(--oem-text-dim, #7D8DA1);
        }

        &.connecting {
          background: rgba(247, 184, 1, 0.2);
          color: #F7B801;
        }
      }

      .mute-indicator {
        position: absolute;
        bottom: 8px;
        right: 8px;
        background: rgba(0, 0, 0, 0.7);
        border-radius: 50%;
        width: 32px;
        height: 32px;
        display: flex;
        align-items: center;
        justify-content: center;
        z-index: 2;

        .el-icon {
          font-size: 16px;
        }
      }

      /* 视频禁用指示器 */
      .video-disabled-indicator {
        position: absolute;
        bottom: 8px;
        left: 8px;
        background: rgba(255, 82, 82, 0.7);
        border-radius: 50%;
        width: 32px;
        height: 32px;
        display: flex;
        align-items: center;
        justify-content: center;
        z-index: 2;

        .el-icon {
          font-size: 16px;
        }
      }

      &.local {
        background: var(--oem-app-bg, #05070C);

        /* 本地摄像头预览 - 镜像翻转 */
        .local-video-mirror {
          transform: scaleX(-1);
        }

        /* 本地视频标签 */
        .local-video-label {
          position: absolute;
          bottom: 8px;
          left: 50%;
          transform: translateX(-50%);
          background: rgba(0, 0, 0, 0.6);
          color: #fff;
          padding: 2px 10px;
          border-radius: 10px;
          font-size: 12px;
          z-index: 3;
          white-space: nowrap;
        }
      }
    }
  }
}

/* 侧边栏 */
.side-panel {
  width: 320px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-left: 1px solid var(--oem-border, #1B2432);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  flex-shrink: 0;

  /* 响应式调整 */
  @media (max-width: 1024px) {
    width: 280px;
  }

  @media (max-width: 768px) {
    width: 100%;
    height: 35%;
    border-left: none;
    border-top: 1px solid var(--oem-border, #1B2432);
    order: 2;
  }

  .panel-section {
    padding: 16px;
    border-bottom: 1px solid var(--oem-border, #1B2432);

    /* 响应式调整 */
    @media (max-width: 768px) {
      padding: 12px 8px;
    }

    &:last-child {
      border-bottom: none;
    }

    .panel-title {
      color: var(--oem-text, #D6DFE9);
      font-size: 14px;
      font-weight: 500;
      margin-bottom: 12px;
      display: flex;
      align-items: center;
      justify-content: space-between;

      /* 响应式调整 */
      @media (max-width: 768px) {
        font-size: 13px;
        margin-bottom: 8px;
      }

      .count {
        background: var(--oem-hover, #16202E);
        padding: 2px 8px;
        border-radius: 10px;
        font-size: 11px;
      }
    }
  }

  .meeting-info-card {
    background: var(--oem-app-bg, #05070C);
    border-radius: 8px;
    padding: 12px;

    .info-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      margin-bottom: 8px;

      &:last-child {
        margin-bottom: 0;
      }

      .info-label {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 12px;
      }

      .info-value {
        color: var(--oem-text, #D6DFE9);
        font-size: 12px;
        font-weight: 500;

        &.meeting-id {
          font-family: monospace;
          color: var(--oem-primary, #3B82F6);
        }
      }

      .copy-btn {
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 4px;
        background: var(--oem-hover, #16202E);
        border: none;
        border-radius: 4px;
        color: var(--oem-text, #D6DFE9);
        cursor: pointer;
        transition: all 0.2s;

        &:hover {
          background: var(--oem-primary, #3B82F6);
          color: var(--oem-app-bg, #05070C);
        }

        .el-icon {
          font-size: 14px;
        }
      }
    }
  }

  .mode-buttons {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;

    /* 响应式调整 */
    @media (max-width: 768px) {
      gap: 6px;
    }

    .mode-btn {
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 6px;
      padding: 12px;
      background: var(--oem-app-bg, #05070C);
      border: 1px solid var(--oem-border, #1B2432);
      border-radius: 6px;
      color: var(--oem-text, #D6DFE9);
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      /* 响应式调整 */
      @media (max-width: 768px) {
        padding: 8px;
        gap: 4px;
      }

      &:hover {
        background: var(--oem-hover, #16202E);
      }

      &.active {
        background: var(--oem-primary, #3B82F6);
        color: var(--oem-app-bg, #05070C);
        border-color: var(--oem-primary, #3B82F6);
      }

      .el-icon {
        font-size: 24px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          font-size: 20px;
        }
      }

      span {
        font-size: 11px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          font-size: 10px;
        }
      }
    }
  }

  .remote-control-btn {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px;
    background: var(--oem-hover, #16202E);
    border: none;
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover:not(:disabled) {
      background: var(--oem-text-dim, #7D8DA1);
    }

    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }
  }

  .multi-site-section {
    .connected-badge {
      color: var(--oem-primary, #3B82F6);
      font-size: 11px;
    }

    .multi-site-register,
    .multi-site-discovery,
    .multi-site-groups {
      margin-bottom: 10px;
    }

    .ms-input {
      width: 100%;
      padding: 8px;
      background: var(--oem-app-bg, #05070C);
      border: 1px solid var(--oem-hover, #16202E);
      border-radius: 4px;
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
      font-family: inherit;
      margin-bottom: 4px;

      &::placeholder {
        color: var(--oem-text-dim, #7D8DA1);
      }

      &:focus {
        outline: none;
        border-color: var(--oem-primary, #3B82F6);
      }
    }

    .ms-btn {
      padding: 6px 12px;
      background: var(--oem-hover, #16202E);
      border: none;
      border-radius: 4px;
      color: var(--oem-text, #D6DFE9);
      font-size: 12px;
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      &:hover {
        background: var(--oem-text-dim, #7D8DA1);
      }

      &.primary {
        background: var(--oem-primary, #3B82F6);
        color: var(--oem-app-bg, #05070C);

        &:hover {
          background: #38B6FF;
        }
      }

      &.active {
        background: #FF5252;
        color: #fff;
      }
    }

    .ms-btn-small {
      padding: 3px 8px;
      background: var(--oem-primary, #3B82F6);
      border: none;
      border-radius: 3px;
      color: var(--oem-app-bg, #05070C);
      font-size: 11px;
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      &:hover {
        background: #38B6FF;
      }

      &:disabled {
        opacity: 0.4;
        cursor: not-allowed;
        background: var(--oem-hover, #16202E);
        color: var(--oem-text-dim, #7D8DA1);
      }

      &.danger {
        background: #FF5252;
        color: #fff;

        &:hover {
          background: #E53935;
        }
      }
    }

    .ms-group-create {
      display: flex;
      gap: 4px;
      align-items: center;

      .ms-input {
        flex: 1;
        margin-bottom: 0;
      }
    }

    .discovered-classrooms {
      margin-top: 6px;
      max-height: 120px;
      overflow: hidden;
    }

    .discovered-classroom-item {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 4px 8px;
      background: var(--oem-app-bg, #05070C);
      border-radius: 4px;
      margin-bottom: 4px;

      .classroom-name {
        font-size: 12px;
        color: var(--oem-text, #D6DFE9);
      }
    }

    .current-group-info {
      padding: 8px;
      background: rgba(59, 130, 246, 0.1);
      border: 1px solid rgba(59, 130, 246, 0.3);
      border-radius: 4px;
      margin-top: 6px;

      .current-group-header {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 4px;
        font-size: 12px;
        color: var(--oem-text, #D6DFE9);
      }

      .group-capacity {
        font-size: 11px;
        color: var(--oem-primary, #3B82F6);
      }
    }

    .group-list {
      margin-top: 6px;
      max-height: 120px;
      overflow: hidden;
    }

    .group-list-item {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 4px 8px;
      background: var(--oem-app-bg, #05070C);
      border-radius: 4px;
      margin-bottom: 4px;
      font-size: 12px;

      .group-name {
        color: var(--oem-text, #D6DFE9);
      }

      .group-capacity {
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
      }
    }

    .active-sessions {
      margin-top: 8px;
      padding-top: 8px;
      border-top: 1px solid var(--oem-border, #1B2432);

      .sessions-title {
        font-size: 12px;
        color: var(--oem-text-dim, #7D8DA1);
        margin-bottom: 4px;
      }

      .session-item {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 4px 8px;
        background: rgba(59, 130, 246, 0.08);
        border-radius: 4px;
        margin-bottom: 4px;
        font-size: 12px;

        .session-status {
          font-size: 10px;

          &.connected {
            color: var(--oem-primary, #3B82F6);
          }

          &.connecting {
            color: #F7B801;
          }
        }
      }
    }
  }

  .test-controls {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;

    .test-btn {
      width: 100%;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      padding: 8px 12px;
      background: var(--oem-primary, #3B82F6);
      border: none;
      border-radius: 4px;
      color: var(--oem-app-bg, #05070C);
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;
      font-size: 11px;

      &:hover {
        background: #38B6FF;
      }

      .el-icon {
        font-size: 14px;
      }
    }
  }

  .participants-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 300px;
    overflow: hidden;

    /* 响应式调整 */
    @media (max-width: 768px) {
      max-height: 150px;
      gap: 6px;
    }

    .participant-item {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 10px;
      background: var(--oem-app-bg, #05070C);
      border-radius: 6px;
      border: 1px solid var(--oem-border, #1B2432);

      /* 响应式调整 */
      @media (max-width: 768px) {
        padding: 8px;
        gap: 8px;
      }

      .participant-avatar {
        width: 32px;
        height: 32px;
        border-radius: 50%;
        background: var(--oem-hover, #16202E);
        display: flex;
        align-items: center;
        justify-content: center;

        /* 响应式调整 */
        @media (max-width: 768px) {
          width: 28px;
          height: 28px;
        }

        .el-icon {
          font-size: 16px;
          color: var(--oem-text, #D6DFE9);

          /* 响应式调整 */
          @media (max-width: 768px) {
            font-size: 14px;
          }
        }
      }

      .participant-info {
        flex: 1;

        .participant-name {
          color: var(--oem-text, #D6DFE9);
          font-size: 12px;
          margin-bottom: 2px;

          /* 响应式调整 */
          @media (max-width: 768px) {
            font-size: 11px;
          }
        }

        .participant-status {
          font-size: 10px;

          /* 响应式调整 */
          @media (max-width: 768px) {
            font-size: 9px;
          }

          &.online {
            color: var(--oem-primary, #3B82F6);
          }

          &.offline {
            color: var(--oem-text-dim, #7D8DA1);
          }

          &.connecting {
            color: #F7B801;
          }
        }
      }

      .participant-actions {
        display: flex;
        gap: 6px;

        .action-btn-small {
          display: flex;
          align-items: center;
          justify-content: center;
          width: 24px;
          height: 24px;
          background: transparent;
          border: 1px solid var(--oem-hover, #16202E);
          border-radius: 50%;
          color: var(--oem-text, #D6DFE9);
          cursor: pointer;
          transition: all 0.2s;

          &:hover:not(.danger) {
            background: var(--oem-hover, #16202E);
          }

          &.danger {
            border-color: #FF5252;
            color: #FF5252;

            &:hover {
              background: rgba(255, 82, 82, 0.2);
            }
          }

          .el-icon {
            font-size: 12px;
          }
        }
      }
    }
  }

  /* 📝 会议纪要样式 */
  .meeting-notes-section {
    .meeting-notes-controls {
      margin-bottom: 12px;

      .notes-control-btn {
        width: 100%;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 8px;
        padding: 10px;
        background: var(--oem-hover, #16202E);
        border: none;
        border-radius: 6px;
        color: var(--oem-text, #D6DFE9);
        font-size: 13px;
        cursor: pointer;
        transition: all 0.2s;

        &:hover:not(:disabled) {
          background: #5a7a9a;
        }

        &:disabled {
          opacity: 0.5;
          cursor: not-allowed;
        }

        &.active {
          background: #FF5252;

          &:hover {
            background: #ff6b6b;
          }
        }

        .el-icon {
          font-size: 16px;
        }
      }
    }

    .meeting-notes-list {
      max-height: 250px;
      overflow: hidden;
      margin-bottom: 12px;

      .note-item {
        padding: 10px;
        background: var(--oem-app-bg, #05070C);
        border-radius: 6px;
        border: 1px solid var(--oem-border, #1B2432);
        margin-bottom: 8px;

        .note-header {
          display: flex;
          justify-content: space-between;
          align-items: center;
          margin-bottom: 6px;

          .note-time {
            font-size: 11px;
            color: var(--oem-text-dim, #7D8DA1);
            font-family: 'Courier New', monospace;
          }

          .note-speaker {
            font-size: 11px;
            color: var(--oem-primary, #3B82F6);
            font-weight: 500;
          }
        }

        .note-content {
          font-size: 13px;
          color: var(--oem-text, #D6DFE9);
          line-height: 1.5;
          word-wrap: break-word;
        }
      }
    }

    .empty-notes {
      padding: 20px 0;
    }

    .meeting-notes-actions {
      display: flex;
      gap: 8px;

      .export-btn {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 6px;
        padding: 8px;
        background: var(--oem-panel-bg, #0A0F18);
        border: 1px solid var(--oem-hover, #16202E);
        border-radius: 6px;
        color: var(--oem-text, #D6DFE9);
        font-size: 12px;
        cursor: pointer;
        transition: all 0.2s;

        &:hover {
          background: var(--oem-hover, #16202E);
        }

        .el-icon {
          font-size: 14px;
        }
      }
    }
  }

  .invite-btn {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px;
    background: var(--oem-hover, #16202E);
    border: none;
    border-radius: 6px;
    color: var(--oem-text, #D6DFE9);
    cursor: pointer;
    transition: all 0.2s;
    font-family: inherit;

    &:hover {
      background: var(--oem-text-dim, #7D8DA1);
    }

    .el-icon {
      font-size: 18px;
    }

    span {
      font-size: 13px;
    }
  }

  .panel-section.controls {
    .control-row {
      margin-bottom: 8px;

      /* 响应式调整 */
      @media (max-width: 768px) {
        margin-bottom: 6px;
      }
    }

    .control-btn {
      width: 100%;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 8px;
      padding: 12px;
      background: var(--oem-app-bg, #05070C);
      border: 1px solid var(--oem-hover, #16202E);
      border-radius: 6px;
      color: var(--oem-text, #D6DFE9);
      cursor: pointer;
      transition: all 0.2s;
      font-family: inherit;

      /* 响应式调整 */
      @media (max-width: 768px) {
        padding: 10px 8px;
        gap: 6px;
      }

      &:hover:not(:disabled) {
        background: var(--oem-hover, #16202E);
      }

      &:disabled {
        opacity: 0.5;
        cursor: not-allowed;
      }

      &.recording {
        background: #F7B801;
        border-color: #F7B801;
        animation: pulse 1.5s ease-in-out infinite;
      }

      &.end-meeting {
        background: #FF5252;
        border-color: #FF5252;

        &:hover {
          background: #E53935;
        }
      }

      .el-icon {
        font-size: 20px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          font-size: 18px;
        }
      }

      span {
        font-size: 13px;

        /* 响应式调整 */
        @media (max-width: 768px) {
          font-size: 12px;
        }
      }
    }
  }
}

@keyframes pulse {
  0%, 100% {
    opacity: 1;
  }
  50% {
    opacity: 0.7;
  }
}

/* 📹 摄像头选择对话框样式 */
.camera-dialog-content {
  padding: 8px 0;

  .camera-mode-section,
  .camera-select-section,
  .virtual-camera-section {
    margin-bottom: 20px;

    &:last-child {
      margin-bottom: 0;
    }
  }

  .section-title {
    font-size: 14px;
    font-weight: 500;
    color: var(--oem-text, #D6DFE9);
    margin-bottom: 12px;
  }

  .mode-radio-group {
    display: flex;
    flex-direction: column;
    gap: 12px;

    .el-radio {
      display: flex;
      align-items: flex-start;
      gap: 10px;
      padding: 12px 14px;
      background: var(--oem-app-bg, #05070C);
      border-radius: 8px;
      border: 1px solid var(--oem-border, #1B2432);
      transition: all 0.2s;
      margin-right: 0;

      &:hover {
        border-color: var(--oem-primary, #3B82F6);
      }

      &.is-checked {
        background: rgba(59, 130, 246, 0.1);
        border-color: var(--oem-primary, #3B82F6);
      }

      .el-radio__label {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding-left: 0;
      }

      .radio-icon {
        font-size: 22px;
      }

      .radio-desc {
        font-size: 12px;
        color: var(--oem-text-dim, #7D8DA1);
      }
    }

    .is-checked .radio-desc {
      color: var(--oem-primary, #3B82F6);
    }
  }

  .empty-tip {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 20px;
    background: var(--oem-app-bg, #05070C);
    border-radius: 6px;
    margin-top: 12px;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 13px;

    .empty-icon {
      font-size: 24px;
    }
  }

  .virtual-info {
    background: var(--oem-app-bg, #05070C);
    border-radius: 6px;
    padding: 16px;

    .info-item {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 8px 0;
      font-size: 13px;
      color: var(--oem-text, #D6DFE9);

      .info-icon {
        font-size: 16px;
        flex-shrink: 0;
      }
    }
  }
}

.remote-connect-dialog-content {
  .remote-connect-section {
    margin-bottom: 16px;

    .section-title {
      font-size: 14px;
      font-weight: 600;
      color: var(--oem-text, #D6DFE9);
      margin-bottom: 12px;
    }

    .info-row {
      display: flex;
      align-items: center;
      gap: 8px;
      margin-bottom: 8px;

      .info-label {
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 13px;
        white-space: nowrap;
      }

      .info-value {
        color: var(--oem-text, #D6DFE9);
        font-size: 13px;
        flex: 1;
        word-break: break-all;
      }

      .copy-btn {
        background: none;
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 4px;
        padding: 4px 8px;
        cursor: pointer;
        color: var(--oem-text-dim, #7D8DA1);
        transition: all 0.2s;

        &:hover {
          border-color: var(--oem-primary, #3B82F6);
          color: var(--oem-primary, #3B82F6);
        }
      }
    }

    .info-tip {
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
      margin-top: 8px;
      line-height: 1.5;
    }

    .peer-input-row {
      display: flex;
      gap: 8px;

      .peer-id-input {
        flex: 1;
        padding: 8px 12px;
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 6px;
        background: var(--oem-app-bg, #05070C);
        color: var(--oem-text, #D6DFE9);
        font-size: 13px;
        outline: none;

        &:focus {
          border-color: var(--oem-primary, #3B82F6);
        }
      }
    }
  }

  .remote-connect-divider {
    text-align: center;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 12px;
    margin: 16px 0;
    position: relative;

    &::before,
    &::after {
      content: '';
      position: absolute;
      top: 50%;
      width: 40%;
      height: 1px;
      background: var(--oem-border, #1B2432);
    }

    &::before { left: 0; }
    &::after { right: 0; }
  }
}
</style>
