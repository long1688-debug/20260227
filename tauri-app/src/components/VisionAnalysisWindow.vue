/**
 * 教师端 - 智能视觉分析窗口
 *
 * 功能整合：
 * 1. 🔬 检测模式：YOLO物体检测、人脸检测、专注度分析
 * 2. 🔥 火焰检测：火焰/烟雾实时检测报警
 * 3. 🎯 考试管理：考试任务、学生管理、视频上传、智能评判
 * 4. 🎯 考试管理：考试任务、学生管理、视频上传、智能评判、任务管理、实训管理
 */

<template>
  <div class="vision-analysis-window">
    <!-- 🔥 火焰/烟雾报警弹窗 -->
    <el-dialog
      v-model="showFireAlarmDialog"
      title="⚠️ 危险警报"
      width="500px"
      :close-on-click-modal="false"
      :show-close="false"
      class="alarm-dialog"
    >
      <div class="alarm-content">
        <div class="alarm-icon">
          <span v-if="fireAlarmType === 'fire'">🔥</span>
          <span v-else>💨</span>
        </div>
        <div class="alarm-info">
          <h2>{{ fireAlarmType === 'fire' ? '检测到火焰！' : '检测到烟雾！' }}</h2>
          <p>{{ fireAlarmType === 'fire' ? '请立即检查现场，确认是否有火灾风险' : '请检查是否有烟雾产生，确认安全' }}</p>
          <p class="alarm-time">
            检测时间: {{ fireAlarmTime }}
          </p>
        </div>
        <el-alert
          :title="fireAlarmType === 'fire' ? '火灾风险警告' : '烟雾警告'"
          :type="fireAlarmType === 'fire' ? 'error' : 'warning'"
          :closable="false"
          show-icon
        />
      </div>
      <template #footer>
        <el-button
          type="danger"
          @click="showFireAlarmDialog = false"
        >
          我已知悉，继续监控
        </el-button>
      </template>
    </el-dialog>

    <!-- 顶部栏 -->
    <div class="top-bar">
      <div class="title-section">
        <h1 class="main-title">
          🤖 智能视觉分析
        </h1>
      </div>

      <div class="mode-tabs">
        <button
          v-for="mode in modes"
          :key="mode.key"
          :class="['mode-tab', { active: currentMode === mode.key }]"
          @click="currentMode = mode.key"
        >
          <span class="mode-icon">{{ mode.icon }}</span>
          <span class="mode-label">{{ mode.label }}</span>
        </button>
      </div>

      <div class="top-actions">
        <button
          class="action-btn"
          title="最小化"
          @click="handleMinimize"
        >
          <span>─</span>
        </button>
        <button
          class="action-btn close-btn"
          title="关闭"
          @click="handleClose"
        >
          <span>✕</span>
        </button>
      </div>
    </div>

    <!-- 主内容区 -->
    <div class="main-content">
      <!-- 左侧：视频预览 -->
      <div class="video-section">
        <div
          ref="videoContainer"
          class="video-container"
          @dragover.prevent
          @drop.prevent="handleCameraDrop"
        >
          <!-- 图片显示（带 canvas 回退） -->
          <img
            v-show="sourceType === 'image' && sourceUrl && !imageCanvasActive"
            ref="sourceImage"
            :src="sourceUrl"
            class="source-image"
            @load="onImageLoaded"
            @error="onImageError"
          >
          <!-- 图片 canvas（当 <img> 在 WebView2 下不渲染时使用） -->
          <canvas
            v-show="sourceType === 'image' && imageCanvasActive"
            ref="imageCanvas"
            class="image-canvas"
          />
          <!-- canvas 渲染层：用于摄像头和视频文件（绕过 WebView2 渲染 bug） -->
          <canvas
            v-show="(sourceType === 'camera' || sourceType === 'video') && cameraCanvasActive"
            ref="cameraCanvas"
            class="camera-canvas"
          />
          <!-- 视频元素：摄像头和视频文件模式均显示 -->
          <!-- WebView2 修复：filter:brightness(1) 强制软件渲染，绕过 GPU 合成 bug -->
          <video
            v-show="sourceType === 'camera' || sourceType === 'video'"
            ref="sourceVideo"
            class="source-video"
            autoplay
            playsinline
            muted
            @loadedmetadata="onVideoLoaded"
            @canplay="onVideoCanPlay"
            @play="onVideoPlay"
            @pause="onVideoPause"
            @error="onVideoError"
          />

          <!-- 占位（仅在无源时显示） -->
          <div
            v-if="!hasActiveSource"
            class="video-placeholder"
          >
            <div class="placeholder-content">
              <span class="placeholder-icon">📹</span>
              <p>{{ placeholderText }}</p>
            </div>
          </div>

          <!-- 检测结果画布 -->
          <canvas
            ref="canvasOverlay"
            class="detection-overlay"
          />

          <!-- 检测通知横幅（检测到新物体时显示） -->
          <transition name="notification-fade">
            <div
              v-if="detectionNotification"
              class="detection-notification"
            >
              <span class="notification-icon">🔍</span>
              <span class="notification-text">{{ detectionNotification }}</span>
            </div>
          </transition>

          <!-- 专注度指示器 -->
          <div
            v-if="showFocusIndicator && focusScore !== null"
            class="focus-indicator"
          >
            <div class="focus-label">
              专注度
            </div>
            <div class="focus-bar">
              <div
                class="focus-fill"
                :style="{ width: focusScore + '%', background: getFocusColor(focusScore) }"
              />
            </div>
            <div
              class="focus-value"
              :style="{ color: getFocusColor(focusScore) }"
            >
              {{ focusScore }}%
            </div>
          </div>

          <!-- 考试评判标注 -->
          <div
            v-if="currentMode === 'exam'"
            class="exam-overlay"
          >
            <div
              v-if="isExamRunning"
              class="exam-timer"
            >
              <span class="timer-icon">⏱️</span>
              <span>{{ formatTime(examTime) }}</span>
            </div>

            <div
              v-if="currentExamStep"
              class="exam-step-info"
            >
              <div class="step-name">
                {{ currentExamStep.name }}
              </div>
              <div class="step-score">
                +{{ currentExamStep.score }}分
              </div>
            </div>
          </div>

          <!-- 🧍 姿态骨架叠加层 -->
          <div
            v-if="currentMode === 'poseAnalysis' && poseConfig.showSkeleton && visionStore.currentKeypoints"
            class="pose-skeleton-container"
          >
            <PoseSkeletonOverlay
              :keypoints="visionStore.currentKeypoints"
              :width="videoDimensions.width"
              :height="videoDimensions.height"
              :show-labels="poseConfig.showLabels"
            />
          </div>
        </div>

        <!-- 视频控制栏 -->
        <div class="video-controls">
          <div class="source-selector">
            <button
              :class="['source-btn', { active: sourceType === 'camera' }]"
              @click="selectSource('camera')"
            >
              📷 摄像头
            </button>
            <button
              :class="['source-btn', { active: sourceType === 'video' }]"
              @click="selectSource('video')"
            >
              🎬 视频
            </button>
            <button
              :class="['source-btn', { active: sourceType === 'image' }]"
              @click="selectSource('image')"
            >
              🖼️ 图片
            </button>
          </div>

          <div class="control-actions">
            <!-- YOLO 模型状态指示器 -->
            <span
              v-if="currentMode === 'detection'"
              class="model-status"
              :class="yoloStatus"
            >
              <span
                v-if="yoloStatus === 'loading'"
                class="status-dot loading"
              />
              <span
                v-else-if="yoloStatus === 'ready'"
                class="status-dot ready"
              />
              <span
                v-else-if="yoloStatus === 'error'"
                class="status-dot error"
              />
              <span
                v-else
                class="status-dot idle"
              />
              {{ yoloStatus === 'loading' ? '模型加载中...' : yoloStatus === 'ready' ? (detectionMode === 'online' ? '在线模型' : detectionMode === 'local' ? '本地模型' : '降级模式') : yoloStatus === 'error' ? '模型错误' : '模型未加载' }}
            </span>

            <button
              v-if="(currentMode === 'detection' || currentMode === 'fireDetection' || currentMode === 'poseAnalysis') && isDetecting"
              class="control-btn danger"
              @click="stopDetection"
            >
              ⏹️ 停止检测
            </button>
            <button
              v-else-if="(sourceUrl || cameraStream) && (currentMode === 'detection' || currentMode === 'fireDetection' || currentMode === 'poseAnalysis')"
              class="control-btn primary"
              @click="startDetection"
            >
              <template v-if="currentMode === 'fireDetection'">
                🔥 开始火焰检测
              </template>
              <template v-else-if="currentMode === 'poseAnalysis'">
                🧍 开始姿态分析
              </template>
              <template v-else>
                🔍 开始检测
              </template>
            </button>

            <button
              v-if="currentMode === 'exam' && (sourceUrl || cameraStream)"
              :class="['control-btn', examStartBtnClass]"
              @click="toggleExam"
            >
              {{ examStartBtnText }}
            </button>

            <button
              v-if="currentMode === 'detection' && isDetecting"
              :class="['control-btn', isAnnotating ? 'danger' : 'primary']"
              @click="toggleAnnotation"
            >
              {{ isAnnotating ? '✗ 退出标注' : '✎ 标注反馈' }}
            </button>
          </div>
        </div>
      </div>

      <FeedbackToolbar
        v-if="isAnnotating && currentMode === 'detection'"
        :visible="isAnnotating"
        :detections="detections"
        :image-data="currentImageData"
        :mode="currentMode"
        :model-version="visionStore.detectionMode || 'local'"
        :selected-index="selectedDetectionIndex"
        @start-select="() => {}"
      />

      <!-- 右侧：控制面板 -->
      <div class="control-panel">
        <!-- 🔬 检测模式 -->
        <div
          v-if="currentMode === 'detection'"
          class="panel-section"
        >
          <div class="section-header">
            <h3>🔬 YOLO检测配置</h3>
          </div>

          <!-- 检测类型 -->
          <div class="config-group">
            <label class="config-label">检测类型</label>
            <div class="checkbox-group">
              <label class="checkbox-item">
                <input
                  v-model="detectionConfig.detectObjects"
                  type="checkbox"
                >
                <span>物体检测</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="detectionConfig.detectFaces"
                  type="checkbox"
                >
                <span>人脸检测</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="detectionConfig.analyzeFocus"
                  type="checkbox"
                >
                <span>专注度分析</span>
              </label>
            </div>
          </div>

          <!-- 置信度阈值 -->
          <div class="config-group">
            <label class="config-label">置信度阈值: {{ detectionConfig.confidenceThreshold }}</label>
            <input
              v-model.number="detectionConfig.confidenceThreshold"
              type="range"
              min="0.1"
              max="1"
              step="0.05"
              class="slider"
            >
          </div>

          <!-- 实时检测结果 -->
          <div class="section-header">
            <h3>📊 实时检测结果</h3>
            <div class="detection-toggles">
              <button
                :class="['toggle-btn', { active: voicePromptEnabled }]"
                :title="voicePromptEnabled ? '语音播报已开启' : '语音播报已关闭'"
                @click="voicePromptEnabled = !voicePromptEnabled"
              >
                🔊
              </button>
            </div>
          </div>

          <div
            v-if="detections.length > 0"
            class="detection-results"
          >
            <div
              v-for="(det, index) in detections.slice(0, 10)"
              :key="index"
              class="detection-item"
            >
              <span class="det-class">{{ det.class }}</span>
              <span class="det-confidence">{{ (det.confidence * 100).toFixed(1) }}%</span>
            </div>
          </div>
          <div
            v-else
            class="empty-results"
          >
            <p>暂无检测结果</p>
          </div>

          <!-- 检测记录 -->
          <div
            v-if="detectionLog.length > 0"
            class="detection-log-section"
          >
            <div class="section-header">
              <h3>📝 检测记录</h3>
              <button
                class="clear-log-btn"
                @click="detectionLog = []"
              >
                清空
              </button>
            </div>
            <div class="detection-log">
              <div
                v-for="(entry, index) in detectionLog.slice(0, 20)"
                :key="index"
                class="log-item"
              >
                <span class="log-time">{{ entry.time }}</span>
                <span class="log-objects">{{ entry.text }}</span>
              </div>
            </div>
          </div>

          <!-- 专注度分析 -->
          <div
            v-if="detectionConfig.analyzeFocus && focusHistory.length > 0"
            class="focus-analysis"
          >
            <div class="section-header">
              <h3>📈 专注度趋势</h3>
            </div>
            <div class="focus-chart">
              <div
                v-for="(score, index) in focusHistory.slice(-20)"
                :key="index"
                :class="['focus-bar-item', { low: score < 50 }]"
                :style="{ height: score + '%' }"
              />
            </div>
            <div class="focus-summary">
              <span>平均: {{ averageFocus.toFixed(1) }}%</span>
              <span>最低: {{ Math.min(...focusHistory).toFixed(1) }}%</span>
            </div>
          </div>

          <TrainingPanel />
        </div>

        <!-- 🧍 姿态分析模式 -->
        <div
          v-if="currentMode === 'poseAnalysis'"
          class="panel-section"
        >
          <div class="section-header">
            <h3>🧍 姿态分析配置</h3>
          </div>

          <!-- 姿态检测开关 -->
          <div class="config-group">
            <label class="config-label">检测选项</label>
            <div class="checkbox-group">
              <label class="checkbox-item">
                <input
                  v-model="poseConfig.enabled"
                  type="checkbox"
                >
                <span>启用姿态检测</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="poseConfig.showSkeleton"
                  type="checkbox"
                >
                <span>显示骨架</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="poseConfig.showLabels"
                  type="checkbox"
                >
                <span>显示关键点标签</span>
              </label>
            </div>
          </div>

          <!-- 实时姿态状态 -->
          <div
            v-if="poseConfig.enabled"
            class="config-group"
          >
            <label class="config-label">实时姿态状态</label>
            <div class="pose-status-grid">
              <div class="pose-status-item">
                <span class="status-label">检测到人体</span>
                <span class="status-value">{{ visionStore.poses.length }}</span>
              </div>
              <div class="pose-status-item">
                <span class="status-label">关键点数</span>
                <span class="status-value">{{ visionStore.currentKeypoints?.length || 0 }}/17</span>
              </div>
              <div class="pose-status-item">
                <span class="status-label">眼睛开合度</span>
                <span
                  class="status-value"
                  :class="{ low: visionStore.eyeOpenness < 0.3 }"
                >
                  {{ (visionStore.eyeOpenness * 100).toFixed(0) }}%
                </span>
              </div>
              <div class="pose-status-item">
                <span class="status-label">头部偏航</span>
                <span
                  class="status-value"
                  :class="{ warn: Math.abs(visionStore.headYaw) > 35 }"
                >
                  {{ visionStore.headYaw.toFixed(1) }}°
                </span>
              </div>
              <div class="pose-status-item">
                <span class="status-label">身体朝向</span>
                <span class="status-value">{{ bodyFacingText }}</span>
              </div>
            </div>
          </div>

          <!-- 规则评估结果 -->
          <div
            v-if="poseConfig.enabled && visionStore.poseRuleResults.length > 0"
            class="config-group"
          >
            <div class="section-header">
              <h3>📋 规则评估结果</h3>
            </div>
            <div class="pose-rule-results">
              <div
                v-for="result in visionStore.poseRuleResults"
                :key="result.id"
                :class="['rule-result-item', { matched: result.matched, disabled: result.disabled }]"
              >
                <span class="rule-result-icon">
                  {{ result.disabled ? '○' : (result.matched ? '✓' : '✗') }}
                </span>
                <span class="rule-result-name">{{ result.name }}</span>
                <span class="rule-result-score">{{ result.score.toFixed(0) }}%</span>
              </div>
            </div>
          </div>

          <!-- 匹配告警 -->
          <div
            v-if="visionStore.matchedRules.length > 0"
            class="pose-alert"
          >
            <span class="alert-icon">⚠️</span>
            <span class="alert-text">
              触发: {{ visionStore.matchedRules.map(r => r.name).join(', ') }}
            </span>
          </div>

          <!-- 姿态规则编辑器 -->
          <div class="config-group">
            <div class="section-header">
              <h3>⚙️ 姿态规则配置</h3>
            </div>
            <p class="config-hint">
              新增场景：取名字 → 选关节 → 拖滑块，无需改代码或重训模型
            </p>
            <PoseRuleEditor
              :keypoints="visionStore.currentKeypoints || []"
              @update:rules="onPoseRulesUpdate"
            />
          </div>
        </div>

        <!-- 🔥 火焰/烟雾检测模式 -->
        <div
          v-if="currentMode === 'fireDetection'"
          class="panel-section"
        >
          <div class="section-header">
            <h3>🔥 火焰/烟雾检测配置</h3>
          </div>

          <!-- 检测开关 -->
          <div class="config-group">
            <label class="config-label">检测选项</label>
            <div class="checkbox-group">
              <label class="checkbox-item">
                <input
                  v-model="fireDetectionConfig.enableFire"
                  type="checkbox"
                >
                <span>🔥 火焰检测</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="fireDetectionConfig.enableSmoke"
                  type="checkbox"
                >
                <span>💨 烟雾检测</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="fireDetectionConfig.enableAlarmSound"
                  type="checkbox"
                >
                <span>🔔 报警声音</span>
              </label>
              <label class="checkbox-item">
                <input
                  v-model="fireDetectionConfig.aiEnhance"
                  type="checkbox"
                >
                <span>🤖 AI增强</span>
              </label>
            </div>
          </div>

          <!-- 检测间隔 -->
          <div class="config-group">
            <label class="config-label">检测间隔: {{ fireDetectionConfig.detectionInterval }}ms</label>
            <input
              v-model.number="fireDetectionConfig.detectionInterval"
              type="range"
              min="200"
              max="2000"
              step="100"
              class="slider"
            >
          </div>

          <!-- 检测结果 -->
          <div class="section-header">
            <h3>📊 实时检测结果</h3>
          </div>

          <div
            v-if="fireDetections.length > 0"
            class="detection-results"
          >
            <div
              v-for="(det, index) in fireDetections.slice(0, 10)"
              :key="index"
              class="detection-item"
            >
              <span class="det-class">{{ det.category }}</span>
              <span class="det-confidence">{{ (det.confidence * 100).toFixed(0) }}%</span>
              <el-tag
                :type="det.source === 'ai' ? 'warning' : 'info'"
                size="small"
              >
                {{ det.source === 'ai' ? 'AI' : '颜色' }}
              </el-tag>
            </div>
          </div>
          <div
            v-else
            class="empty-results"
          >
            <p>暂无火焰/烟雾检测结果</p>
          </div>

          <!-- 报警历史 -->
          <div
            class="section-header"
            style="margin-top: 10px"
          >
            <h3>⚠️ 报警历史</h3>
          </div>
          <div class="alarm-history">
            <div
              v-if="alarmHistory.length === 0"
              class="empty-results"
            >
              暂无报警记录
            </div>
            <div
              v-for="(alarm, index) in alarmHistory"
              :key="index"
              class="alarm-item"
            >
              <span class="alarm-icon">{{ alarm.type === 'fire' ? '🔥' : '💨' }}</span>
              <span class="alarm-type">{{ alarm.type === 'fire' ? '火焰' : '烟雾' }}</span>
              <span class="alarm-time">{{ alarm.time }}</span>
            </div>
          </div>
        </div>

        <!-- 🎯 考试管理模式 -->
        <div
          v-if="currentMode === 'exam'"
          class="panel-section"
        >
          <!-- 考试标签页 -->
          <el-tabs
            v-model="examTab"
            class="exam-tabs"
          >
            <!-- 考试列表 -->
            <el-tab-pane
              label="📝 考试列表"
              name="list"
            >
              <div class="exam-list">
                <div
                  v-for="exam in examList"
                  :key="exam.id"
                  class="exam-item"
                >
                  <div class="exam-info">
                    <h4>{{ exam.title }}</h4>
                    <p>{{ exam.subject }} | {{ exam.duration }}分钟 | {{ exam.totalScore }}分</p>
                    <p class="exam-deadline">
                      截止: {{ exam.deadline }}
                    </p>
                  </div>
                  <div class="exam-actions">
                    <el-tag :type="getExamStatusType(exam.status)">
                      {{ exam.status }}
                    </el-tag>
                    <button
                      class="exam-btn"
                      @click="viewExamDetails(exam)"
                    >
                      详情
                    </button>
                    <button
                      class="exam-btn primary"
                      @click="startExamEvaluation(exam)"
                    >
                      开始评判
                    </button>
                  </div>
                </div>

                <button
                  class="add-exam-btn"
                  @click="showCreateExamDialog = true"
                >
                  ➕ 创建新考试
                </button>
              </div>
            </el-tab-pane>

            <!-- 学生管理 -->
            <el-tab-pane
              label="👥 学生管理"
              name="students"
            >
              <div class="students-panel">
                <div class="panel-toolbar">
                  <el-input
                    v-model="studentSearch"
                    placeholder="搜索学生"
                    prefix-icon="Search"
                    clearable
                  />
                  <el-button
                    type="primary"
                    @click="showAddStudentDialog = true"
                  >
                    添加学生
                  </el-button>
                </div>

                <el-table
                  :data="filteredStudents"
                  size="small"
                >
                  <el-table-column
                    prop="name"
                    label="姓名"
                    width="100"
                  />
                  <el-table-column
                    prop="id"
                    label="学号"
                    width="100"
                  />
                  <el-table-column
                    prop="status"
                    label="状态"
                    width="80"
                  >
                    <template #default="{ row }">
                      <el-tag
                        size="small"
                        :type="row.status === 'online' ? 'success' : 'info'"
                      >
                        {{ row.status === 'online' ? '在线' : '离线' }}
                      </el-tag>
                    </template>
                  </el-table-column>
                  <el-table-column
                    prop="examStatus"
                    label="考试状态"
                    width="100"
                  >
                    <template #default="{ row }">
                      <el-tag
                        size="small"
                        :type="getExamStatusTagType(row.examStatus)"
                      >
                        {{ row.examStatus }}
                      </el-tag>
                    </template>
                  </el-table-column>
                  <el-table-column
                    label="操作"
                    width="100"
                  >
                    <template #default="{ row }">
                      <button
                        class="small-btn"
                        @click="viewStudentExam(row)"
                      >
                        查看
                      </button>
                    </template>
                  </el-table-column>
                </el-table>
              </div>
            </el-tab-pane>

            <!-- 视频上传 -->
            <el-tab-pane
              label="📤 视频管理"
              name="uploads"
            >
              <div class="uploads-panel">
                <div
                  class="upload-dropzone"
                  @dragover.prevent
                  @drop.prevent="handleFileDrop"
                >
                  <span class="upload-icon">📁</span>
                  <p>拖拽视频文件到此处上传</p>
                  <p class="upload-hint">
                    或点击选择文件
                  </p>
                  <input
                    ref="fileInput"
                    type="file"
                    accept="video/*"
                    hidden
                    @change="handleFileSelect"
                  >
                  <el-button
                    type="primary"
                    @click="$refs.fileInput.click()"
                  >
                    选择视频
                  </el-button>
                </div>

                <div
                  v-if="uploadedVideos.length > 0"
                  class="upload-list"
                >
                  <div
                    v-for="video in uploadedVideos"
                    :key="video.id"
                    class="upload-item"
                  >
                    <div class="upload-info">
                      <span class="upload-name">{{ video.name }}</span>
                      <span class="upload-meta">{{ video.student }} | {{ video.uploadTime }}</span>
                    </div>
                    <div class="upload-status">
                      <el-tag
                        size="small"
                        :type="getUploadStatusType(video.status)"
                      >
                        {{ video.status }}
                      </el-tag>
                      <button
                        class="small-btn"
                        @click="evaluateVideo(video)"
                      >
                        评判
                      </button>
                      <button
                        class="small-btn"
                        @click="handlePreviewVideo(video)"
                      >
                        预览
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            </el-tab-pane>

            <!-- SOP数字化 -->
            <el-tab-pane
              label="📋 SOP数字化"
              name="sop"
            >
              <div class="sop-panel">
                <el-alert
                  title="SOP标准操作程序数字化"
                  type="info"
                  :closable="false"
                  show-icon
                  style="margin-bottom: 15px"
                >
                  <template #default>
                    <p>通过专家访谈+视频分析挖掘隐性经验，拆分为原子步骤，定义可观测信号、约束条件和评分规则</p>
                  </template>
                </el-alert>

                <!-- SOP子标签页 -->
                <el-tabs v-model="sopSubTab">
                  <el-tab-pane
                    label="📋 SOP管理"
                    name="management"
                  >
                    <SOPManagement @use-sop="handleUseSOP" />
                  </el-tab-pane>

                  <el-tab-pane
                    label="▶️ SOP执行"
                    name="execution"
                  >
                    <div
                      v-if="!selectedSOPForExam"
                      class="empty-sop-state"
                    >
                      <p>请先在SOP管理中选择一个SOP</p>
                    </div>
                    <SOPExecutionPanel
                      v-else
                      :sop="selectedSOPForExam"
                      :detection-service="detectionService"
                      @complete="handleSOPComplete"
                      @violation="handleSOPViolation"
                    />
                  </el-tab-pane>

                  <el-tab-pane
                    label="📊 评分结果"
                    name="sop-results"
                  >
                    <div class="sop-results-panel">
                      <div
                        v-if="sopResults.length === 0"
                        class="empty-results"
                      >
                        <p>暂无SOP评分结果</p>
                      </div>
                      <el-table
                        v-else
                        :data="sopResults"
                        size="small"
                      >
                        <el-table-column
                          prop="sopName"
                          label="SOP名称"
                          width="200"
                        />
                        <el-table-column
                          prop="timestamp"
                          label="时间"
                          width="180"
                        />
                        <el-table-column
                          prop="totalScore"
                          label="总分"
                          width="100"
                        >
                          <template #default="{ row }">
                            <span :class="['score-value', { high: row.totalScore >= 90, mid: row.totalScore >= 60 && row.totalScore < 90, low: row.totalScore < 60 }]">
                              {{ row.totalScore.toFixed(1) }}分
                            </span>
                          </template>
                        </el-table-column>
                        <el-table-column
                          prop="vetoTriggered"
                          label="否决"
                          width="80"
                        >
                          <template #default="{ row }">
                            <el-tag
                              :type="row.vetoTriggered ? 'danger' : 'success'"
                              size="small"
                            >
                              {{ row.vetoTriggered ? '是' : '否' }}
                            </el-tag>
                          </template>
                        </el-table-column>
                        <el-table-column
                          prop="needsReview"
                          label="需复核"
                          width="80"
                        >
                          <template #default="{ row }">
                            <el-tag
                              :type="row.needsReview ? 'warning' : 'success'"
                              size="small"
                            >
                              {{ row.needsReview ? '是' : '否' }}
                            </el-tag>
                          </template>
                        </el-table-column>
                        <el-table-column
                          label="操作"
                          width="150"
                        >
                          <template #default="{ row }">
                            <button
                              class="small-btn"
                              @click="viewSOPResultDetail(row)"
                            >
                              详情
                            </button>
                            <button
                              class="small-btn"
                              @click="exportSOPResult(row)"
                            >
                              导出
                            </button>
                          </template>
                        </el-table-column>
                      </el-table>
                    </div>
                  </el-tab-pane>
                </el-tabs>
              </div>
            </el-tab-pane>

            <!-- 评分结果 -->
            <el-tab-pane
              label="📊 评分结果"
              name="results"
            >
              <div class="results-panel">
                <div class="results-stats">
                  <div class="stat-card">
                    <span class="stat-value">{{ gradedCount }}</span>
                    <span class="stat-label">已评分</span>
                  </div>
                  <div class="stat-card">
                    <span class="stat-value">{{ pendingCount }}</span>
                    <span class="stat-label">待评分</span>
                  </div>
                  <div class="stat-card">
                    <span class="stat-value">{{ averageScore }}分</span>
                    <span class="stat-label">平均分</span>
                  </div>
                </div>

                <el-table
                  :data="examResults"
                  size="small"
                >
                  <el-table-column
                    prop="student"
                    label="学生"
                    width="100"
                  />
                  <el-table-column
                    prop="exam"
                    label="考试"
                    width="150"
                  />
                  <el-table-column
                    prop="submitTime"
                    label="提交时间"
                    width="150"
                  />
                  <el-table-column
                    prop="score"
                    label="得分"
                    width="80"
                  >
                    <template #default="{ row }">
                      <span :class="['score-value', { high: row.score >= 90, mid: row.score >= 60 && row.score < 90, low: row.score < 60 }]">
                        {{ row.score }}分
                      </span>
                    </template>
                  </el-table-column>
                  <el-table-column
                    label="操作"
                    width="150"
                  >
                    <template #default="{ row }">
                      <button
                        class="small-btn"
                        @click="viewResultDetail(row)"
                      >
                        详情
                      </button>
                      <button
                        class="small-btn"
                        @click="exportResult(row)"
                      >
                        导出
                      </button>
                    </template>
                  </el-table-column>
                </el-table>
              </div>
            </el-tab-pane>

            <!-- 任务管理 -->
            <el-tab-pane
              label="📋 任务管理"
              name="tasks"
            >
              <div class="task-list">
                <div
                  v-for="task in taskList"
                  :key="task.id"
                  class="task-card"
                >
                  <div class="task-header">
                    <h4>{{ task.name }}</h4>
                    <el-tag
                      size="small"
                      :type="getTaskStatusType(task.status)"
                    >
                      {{ task.status }}
                    </el-tag>
                  </div>
                  <p class="task-desc">
                    {{ task.description }}
                  </p>
                  <div class="task-meta">
                    <span>类型: {{ task.type }}</span>
                    <span>截止: {{ task.deadline }}</span>
                  </div>
                  <div class="task-actions">
                    <button
                      class="small-btn"
                      @click="editTask(task)"
                    >
                      编辑
                    </button>
                    <button
                      class="small-btn primary"
                      @click="publishTask(task)"
                    >
                      发布
                    </button>
                    <button
                      class="small-btn danger"
                      @click="deleteTask(task)"
                    >
                      删除
                    </button>
                  </div>
                </div>
                <button
                  class="add-exam-btn"
                  @click="showCreateTaskDialog = true"
                >
                  ➕ 新建任务
                </button>
              </div>
            </el-tab-pane>

            <!-- 实训管理 -->
            <el-tab-pane
              label="🔧 实训管理"
              name="training"
            >
              <div class="training-list">
                <div
                  v-for="training in trainingList"
                  :key="training.id"
                  class="training-card"
                >
                  <div class="training-header">
                    <h4>{{ training.name }}</h4>
                    <el-tag
                      size="small"
                      :type="getTrainingStatusType(training.status)"
                    >
                      {{ training.status }}
                    </el-tag>
                  </div>
                  <div class="training-stats">
                    <span>参与学生: {{ training.studentCount }}</span>
                    <span>进度: {{ training.progress }}%</span>
                  </div>
                  <el-progress
                    :percentage="training.progress"
                    :status="getProgressStatus(training.progress)"
                  />
                  <div class="training-actions">
                    <button
                      class="small-btn"
                      @click="viewTraining(training)"
                    >
                      查看
                    </button>
                    <button
                      class="small-btn primary"
                      @click="startTraining(training)"
                    >
                      开始
                    </button>
                  </div>
                </div>
                <button
                  class="add-exam-btn"
                  @click="showCreateTrainingDialog = true"
                >
                  ➕ 新建实训
                </button>
              </div>
            </el-tab-pane>
          </el-tabs>
        </div>
      </div>
    </div>

    <!-- 创建考试对话框 -->
    <el-dialog
      v-model="showCreateExamDialog"
      title="创建考试"
      width="600px"
    >
      <el-form
        :model="newExam"
        label-width="100px"
      >
        <el-form-item label="考试名称">
          <el-input
            v-model="newExam.title"
            placeholder="请输入考试名称"
          />
        </el-form-item>
        <el-form-item label="考试科目">
          <el-input
            v-model="newExam.subject"
            placeholder="请输入考试科目"
          />
        </el-form-item>
        <el-form-item label="时长(分钟)">
          <el-input-number
            v-model="newExam.duration"
            :min="5"
            :max="120"
          />
        </el-form-item>
        <el-form-item label="总分">
          <el-input-number
            v-model="newExam.totalScore"
            :min="10"
            :max="200"
            :step="10"
          />
        </el-form-item>
        <el-form-item label="截止时间">
          <el-date-picker
            v-model="newExam.deadline"
            type="datetime"
            placeholder="选择截止时间"
          />
        </el-form-item>
        <el-form-item label="考试步骤">
          <div class="steps-editor">
            <div
              v-for="(step, index) in newExam.steps"
              :key="index"
              class="step-row"
            >
              <el-input-number
                v-model="step.score"
                :min="0"
                :max="100"
                size="small"
              />
              <el-input
                v-model="step.name"
                placeholder="步骤名称"
                size="small"
              />
              <el-input
                v-model="step.tool"
                placeholder="工具(可选)"
                size="small"
              />
              <el-button
                size="small"
                type="danger"
                @click="removeStep(index)"
              >
                删除
              </el-button>
            </div>
            <el-button
              size="small"
              type="primary"
              @click="addStep"
            >
              添加步骤
            </el-button>
          </div>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showCreateExamDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="createExam"
        >
          创建
        </el-button>
      </template>
    </el-dialog>

    <!-- 新建任务对话框 -->
    <el-dialog
      v-model="showCreateTaskDialog"
      title="新建任务"
      width="520px"
    >
      <el-form
        :model="newTask"
        label-width="90px"
      >
        <el-form-item label="任务名称">
          <el-input
            v-model="newTask.name"
            placeholder="请输入任务名称"
          />
        </el-form-item>
        <el-form-item label="描述">
          <el-input
            v-model="newTask.description"
            type="textarea"
            :rows="3"
            placeholder="任务要求与说明"
          />
        </el-form-item>
        <el-form-item label="类型">
          <el-select
            v-model="newTask.type"
            placeholder="请选择"
          >
            <el-option
              v-for="t in ['实操', '理论', '考核']"
              :key="t"
              :label="t"
              :value="t"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="截止日期">
          <el-input
            v-model="newTask.deadline"
            placeholder="如 2026-12-31"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showCreateTaskDialog = false">取消</el-button>
        <el-button
          type="primary"
          @click="createTask"
        >创建</el-button>
      </template>
    </el-dialog>

    <!-- 新建实训对话框 -->
    <el-dialog
      v-model="showCreateTrainingDialog"
      title="新建实训"
      width="520px"
    >
      <el-form
        :model="newTraining"
        label-width="90px"
      >
        <el-form-item label="实训名称">
          <el-input
            v-model="newTraining.name"
            placeholder="请输入实训名称"
          />
        </el-form-item>
        <el-form-item label="关联任务">
          <el-select
            v-model="newTraining.taskId"
            placeholder="请选择任务（可选）"
            clearable
          >
            <el-option
              v-for="task in taskList"
              :key="task.id"
              :label="task.name"
              :value="task.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="参与学生">
          <el-input-number
            v-model="newTraining.studentCount"
            :min="0"
            :max="200"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showCreateTrainingDialog = false">取消</el-button>
        <el-button
          type="primary"
          @click="createTraining"
        >创建</el-button>
      </template>
    </el-dialog>

    <!-- 视频预览对话框 -->
    <el-dialog
      v-model="showVideoPreviewDialog"
      title="视频预览"
      width="800px"
    >
      <video
        ref="previewVideo"
        class="preview-video"
        controls
        playsinline
      />
    </el-dialog>

    <!-- 评分详情对话框 -->
    <el-dialog
      v-model="showResultDetailDialog"
      title="评分详情"
      width="700px"
    >
      <div
        v-if="selectedResult"
        class="result-detail"
      >
        <div class="result-header">
          <h3>{{ selectedResult.student }} - {{ selectedResult.exam }}</h3>
          <div class="result-score">
            <span class="score-num">{{ selectedResult.score }}</span>
            <span class="score-total">/ {{ selectedResult.totalScore }}分</span>
          </div>
        </div>
        <el-divider />
        <div class="step-results">
          <h4>步骤评分</h4>
          <div
            v-for="(step, index) in selectedResult.stepResults"
            :key="index"
            class="step-result"
          >
            <span class="step-num">{{ index + 1 }}</span>
            <span class="step-name">{{ step.name }}</span>
            <span class="step-score">{{ step.score }}分</span>
            <el-icon
              v-if="step.passed"
              color="#67C23A"
            >
              <SuccessFilled />
            </el-icon>
            <el-icon
              v-else
              color="#F56C6C"
            >
              <CircleCloseFilled />
            </el-icon>
          </div>
        </div>
        <div class="result-feedback">
          <h4>评语</h4>
          <p>{{ selectedResult.feedback || '暂无评语' }}</p>
        </div>
      </div>
    </el-dialog>

    <!-- 添加学生对话框 -->
    <el-dialog
      v-model="showAddStudentDialog"
      title="添加学生"
      width="400px"
    >
      <el-form
        :model="newStudent"
        label-width="80px"
      >
        <el-form-item label="姓名">
          <el-input
            v-model="newStudent.name"
            placeholder="请输入学生姓名"
          />
        </el-form-item>
        <el-form-item label="学号">
          <el-input
            v-model="newStudent.id"
            placeholder="请输入学号"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="showAddStudentDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          @click="addStudent"
        >
          添加
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted, watch, nextTick } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { SuccessFilled, CircleCloseFilled } from '@element-plus/icons-vue'
import { useVisionStore } from '@/stores/visionStore'
import { useTTS } from '@/composables/useTTS'
import apiService from '@/services/apiService'
import PoseSkeletonOverlay from '@/components/PoseSkeletonOverlay.vue'
import PoseRuleEditor from '@/components/PoseRuleEditor.vue'
import SOPManagement from '@/components/SOPManagement.vue'
import SOPExecutionPanel from '@/components/SOPExecutionPanel.vue'
import { SOPStateMachine } from '@/services/sopStateMachine'
import { SOPScoringEngine } from '@/services/sopScoringEngine'
import FeedbackToolbar from '@/components/FeedbackToolbar.vue'
import TrainingPanel from '@/components/TrainingPanel.vue'
import { useFeedbackStore } from '@/stores/feedbackStore'

const props = defineProps({
  // 外部传入的摄像头流（来自主界面信号源）
  externalCameraStream: {
    type: Object,
    default: null
  },
  // 外部传入的摄像头源信息
  externalCameraSource: {
    type: Object,
    default: null
  }
})

const emit = defineEmits(['close'])

// 视觉分析 Store（YOLO 模型）
const visionStore = useVisionStore()
const yoloStatus = computed(() => visionStore.yoloStatus) // idle | loading | ready | error
const detectionMode = computed(() => visionStore.detectionMode) // online | local | fallback

// TTS 语音播报系统（浏览器 Speech API + Rust SAPI 后备）
const tts = useTTS()

// COCO 数据集自动初始化（完全通过 Rust 后端）
const initCocoDataset = async () => {
  const cocoPath = 'F:\\coco'
  visionStore.setCocoDatasetPath(cocoPath)
  visionStore.setUseCocoDataset(true)
  try {
    const images = await visionStore.loadCocoDatasetImages(true)
    console.log(`[VisionAnalysis] COCO 数据集已自动加载: ${images.length} 张图片（Rust 后端）`)
  } catch (e) {
    console.warn('[VisionAnalysis] COCO 加载失败:', e.message || e)
  }
}

// 模式切换
const modes = [
  { key: 'detection', icon: '', label: 'YOLO检测' },
  { key: 'poseAnalysis', icon: '', label: '姿态分析' },
  { key: 'fireDetection', icon: '🔥', label: '火焰检测' },
]
const currentMode = ref('detection')

// 视频源
const sourceType = ref('camera')
const sourceUrl = ref('')
const videoContainer = ref(null)
const sourceVideo = ref(null)
const sourceImage = ref(null)
const cameraStream = ref(null)
const canvasOverlay = ref(null)
const cameraCanvas = ref(null)
const cameraCanvasActive = ref(false)
const imageCanvas = ref(null)
const imageCanvasActive = ref(false)
let ctx = null
let animationId = null
let cameraRenderLoopId = null
// 标记是否使用了外部摄像头流
const usingExternalCamera = ref(false)

// 窗口大小变化处理函数
const handleResize = () => {
  nextTick(() => {
    initCanvas()
    // 同步更新摄像头 canvas 尺寸
    if (cameraCanvasActive.value && cameraCanvas.value && videoContainer.value) {
      cameraCanvas.value.width = videoContainer.value.clientWidth
      cameraCanvas.value.height = videoContainer.value.clientHeight
    }
  })
};

// 检测配置（YOLO 模型状态通过 visionStore 获取）
const isDetecting = ref(false)
const detections = ref([])

const feedbackStore = useFeedbackStore()
const isAnnotating = ref(false)
const currentImageData = ref(null)
const selectedDetectionIndex = ref(-1)

function captureCurrentFrame() {
  const videoEl = sourceVideo.value
  if (!videoEl || videoEl.videoWidth === 0) {return null}
  const canvas = document.createElement('canvas')
  canvas.width = videoEl.videoWidth
  canvas.height = videoEl.videoHeight
  canvas.getContext('2d').drawImage(videoEl, 0, 0)
  return {
    base64: canvas.toDataURL('image/jpeg', 0.8),
    width: canvas.width,
    height: canvas.height,
  }
}

function toggleAnnotation() {
  isAnnotating.value = !isAnnotating.value
  if (isAnnotating.value) {
    feedbackStore.loadFromLocalStorage()
  }
}

function onDetectionClick(index) {
  selectedDetectionIndex.value = index
}

const detectionConfig = reactive({
  detectObjects: true,
  detectFaces: true,
  analyzeFocus: true,
  confidenceThreshold: 0.5
})

// 🔥 火焰/烟雾检测配置
const fireDetectionConfig = reactive({
  enableFire: true,        // 火焰检测开关
  enableSmoke: true,        // 烟雾检测开关
  enableAlarmSound: true,   // 报警声音
  aiEnhance: true,          // AI增强
  detectionInterval: 500    // 检测间隔(ms)
})
const fireDetections = ref([])  // 火焰/烟雾检测结果
const showFireAlarmDialog = ref(false)
const fireAlarmType = ref('fire')  // 'fire' or 'smoke'
const fireAlarmTime = ref('')
const alarmHistory = ref([])  // 报警历史
let lastFireAlarmTime = 0
const FIRE_ALARM_COOLDOWN = 30000 // 30秒冷却
let tauriBackendAvailable = false  // Tauri后端是否可用
let fireDetectionTimer = null
const fireAiModelLoaded = ref(false)

// 🧍 姿态分析配置
const poseConfig = reactive({
  enabled: true,
  showSkeleton: true,
  showLabels: false
})
let poseDetectionTimer = null
const POSE_DETECTION_INTERVAL = 300 // 姿态推理间隔(ms)

// 视频实际尺寸（用于骨架叠加层 canvas 大小）
const videoDimensions = reactive({ width: 640, height: 480 })

// 身体朝向文案映射
const bodyFacingText = computed(() => {
  const map = {
    front: '正面',
    front_side: '侧前方',
    side: '侧面',
    back_side: '侧后方',
    back: '背面',
    unknown: '未知'
  }
  return map[visionStore.bodyFacing] || '未知'
})

// 姿态规则更新回调
const onPoseRulesUpdate = (rules) => {
  visionStore.poseRules = rules
  visionStore.savePoseRules()
}

// 专注度
const showFocusIndicator = ref(true)
const focusScore = ref(null)
const focusHistory = ref([])
const averageFocus = computed(() => {
  if (focusHistory.value.length === 0) {return 0}
  return focusHistory.value.reduce((a, b) => a + b, 0) / focusHistory.value.length
})

// 考试相关
const examTab = ref('list')
const sopSubTab = ref('management')
const examList = ref([])
const currentExam = ref(null)
const isExamRunning = ref(false)
const examTime = ref(0)
const currentExamStep = ref(null)
let examTimer = null

// SOP相关
const selectedSOPForExam = ref(null)
const sopResults = ref([])
const sopStateMachine = ref(null)
const sopScoringEngine = ref(null)
const detectionService = reactive({
  getRecentEvents: () => {
    const events = []
    if (visionStore.objects && visionStore.objects.length > 0) {
      visionStore.objects.forEach(obj => {
        events.push({
          type: 'object_detection',
          parameters: { objectClass: obj.label || obj.class },
          confidence: obj.confidence || 0.8,
          timestamp: Date.now()
        })
      })
    }
    if (visionStore.poses && visionStore.poses.length > 0) {
      events.push({
        type: 'pose_detection',
        parameters: { poseName: 'detected' },
        confidence: 0.85,
        timestamp: Date.now()
      })
    }
    return events
  }
})

const handleUseSOP = (sop) => {
  selectedSOPForExam.value = sop
  sopSubTab.value = 'execution'
  ElMessage.success(`已选择SOP: ${sop.name}，切换到执行面板`)
}

const handleSOPComplete = (result) => {
  console.log('[VisionAnalysis] SOP执行完成:', result)
  ElMessage.success(`SOP执行完成，得分: ${result.score.toFixed(1)}%`)
}

const handleSOPViolation = (violation) => {
  console.warn('[VisionAnalysis] SOP违规:', violation)
  ElMessage.warning(`SOP违规: ${violation.reason}`)
}

const viewSOPResultDetail = (result) => {
  ElMessage.info('查看SOP评分详情: ' + result.sopName)
}

const exportSOPResult = (result) => {
  const json = JSON.stringify(result, null, 2)
  const blob = new Blob([json], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `sop_result_${result.sopName}_${Date.now()}.json`
  a.click()
  URL.revokeObjectURL(url)
  ElMessage.success('SOP评分结果已导出')
}

const examStartBtnText = computed(() => {
  if (!sourceUrl.value && !cameraStream.value) {return '选择视频源'}
  if (isExamRunning.value) {return '⏹️ 停止评判'}
  return '▶️ 开始评判'
})

const examStartBtnClass = computed(() => {
  if (isExamRunning.value) {return 'danger'}
  return 'primary'
})

// 学生管理
const studentSearch = ref('')
const students = ref([])
const filteredStudents = computed(() => {
  if (!studentSearch.value) {return students.value}
  return students.value.filter(s =>
    s.name.includes(studentSearch.value) || s.id.includes(studentSearch.value)
  )
})

// 任务管理
const taskList = ref([])

// 实训管理
const trainingList = ref([])

// 视频上传
const uploadedVideos = ref([])
const fileInput = ref(null)

// 评分结果
const examResults = ref([])
const gradedCount = computed(() => examResults.value.filter(r => r.status === 'graded').length)
const pendingCount = computed(() => examResults.value.filter(r => r.status === 'pending').length)
const averageScore = computed(() => {
  const graded = examResults.value.filter(r => r.score !== null)
  if (graded.length === 0) {return 0}
  return (graded.reduce((a, b) => a + b.score, 0) / graded.length).toFixed(1)
})

// 对话框
const showCreateExamDialog = ref(false)
const showVideoPreviewDialog = ref(false)
const showResultDetailDialog = ref(false)
const showAddStudentDialog = ref(false)
const showCreateTaskDialog = ref(false)
const showCreateTrainingDialog = ref(false)
const previewVideo = ref(null)
const selectedResult = ref(null)

// 新建表单
const newExam = reactive({
  title: '',
  subject: '',
  duration: 15,
  totalScore: 100,
  deadline: '',
  steps: [
    { name: '', tool: '', score: 10 }
  ]
})

const newStudent = reactive({
  name: '',
  id: ''
})

const newTask = reactive({
  name: '',
  description: '',
  type: '实操',
  deadline: ''
})

const newTraining = reactive({
  name: '',
  taskId: null,
  studentCount: 0
})

// 占位文本
const placeholderText = computed(() => {
  if (sourceType.value === 'camera') {return '摄像头未连接，请点击下方"摄像头"按钮重新连接'}
  if (sourceType.value === 'video') {return '请点击下方"视频"按钮选择视频文件'}
  if (sourceType.value === 'image') {return '请点击下方"图片"按钮选择图片文件'}
  return '请选择输入源'
})

// 是否有活跃的源（控制占位文字显示）
const hasActiveSource = computed(() => {
  if (sourceType.value === 'camera') {return !!cameraStream.value || cameraCanvasActive.value}
  if (sourceType.value === 'video') {return !!sourceUrl.value}
  if (sourceType.value === 'image') {return !!sourceUrl.value || imageCanvasActive.value}
  return false
})

// 视频调试信息（保留用于控制台日志）
const showVideoDebug = ref(false)
const videoDebugInfo = ref('')
let debugTimer = null

// ========== 检测通知与语音播报 ==========
const detectionNotification = ref('') // 通知横幅文本
let notificationTimer = null          // 通知自动隐藏定时器
const voicePromptEnabled = ref(true)  // 语音播报开关
const detectionLog = ref([])          // 检测记录
let lastAnnouncedObjects = ''         // 上次播报的物体（防止重复播报）
let lastAnnounceTime = 0              // 上次播报时间
const ANNOUNCE_COOLDOWN = 3000        // 播报冷却时间 (ms)

// 物体名称中英文映射（完整 COCO 80 类 + 常用别名）
const objectNameMap = {
  person: '人', bicycle: '自行车', car: '汽车', motorcycle: '摩托车',
  airplane: '飞机', bus: '公交车', train: '火车', truck: '卡车', boat: '船',
  'traffic light': '红绿灯', 'fire hydrant': '消防栓', 'stop sign': '停止标志',
  'parking meter': '停车计时器', bench: '长椅', bird: '鸟', cat: '猫',
  dog: '狗', horse: '马', sheep: '羊', cow: '牛', elephant: '大象',
  bear: '熊', zebra: '斑马', giraffe: '长颈鹿', backpack: '背包',
  umbrella: '雨伞', handbag: '手提包', tie: '领带', suitcase: '行李箱',
  frisbee: '飞盘', skis: '滑雪板', snowboard: '单板滑雪板',
  'sports ball': '运动球', kite: '风筝', 'baseball bat': '棒球棒',
  'baseball glove': '棒球手套', skateboard: '滑板', surfboard: '冲浪板',
  'tennis racket': '网球拍', bottle: '瓶子', 'wine glass': '酒杯',
  cup: '杯子', fork: '叉子', knife: '刀', spoon: '勺子', bowl: '碗',
  banana: '香蕉', apple: '苹果', sandwich: '三明治', orange: '橙子',
  broccoli: '西兰花', carrot: '胡萝卜', 'hot dog': '热狗', pizza: '披萨',
  donut: '甜甜圈', cake: '蛋糕', chair: '椅子', couch: '沙发',
  'potted plant': '盆栽', bed: '床', 'dining table': '餐桌', toilet: '马桶',
  tv: '电视', laptop: '笔记本', mouse: '鼠标', remote: '遥控器',
  keyboard: '键盘', 'cell phone': '手机', microwave: '微波炉', oven: '烤箱',
  toaster: '烤面包机', sink: '水槽', refrigerator: '冰箱', book: '书',
  clock: '时钟', vase: '花瓶', scissors: '剪刀', 'teddy bear': '泰迪熊',
  'hair drier': '吹风机', toothbrush: '牙刷',
  // 常用别名
  computer: '电脑', phone: '手机', 'cellphone': '手机',
  'mobile phone': '手机', object: '物体', hand: '手',
  tvmonitor: '显示器', 'laptop computer': '笔记本'
}

// 获取物体的中文名
const getObjectName = (label) => {
  const lower = label.toLowerCase()
  return objectNameMap[lower] || label
}

// 处理检测结果的通知和播报（按类别统计数量）
const handleDetectionNotification = (objects) => {
  if (!objects || objects.length === 0) {return}

  // 按类别统计数量
  const categoryMap = {}
  objects.forEach(obj => {
    const label = obj.label || obj.class
    const name = getObjectName(label)
    categoryMap[name] = (categoryMap[name] || 0) + 1
  })

  // 转为数组并按数量降序排列
  const categorySummary = Object.entries(categoryMap)
    .map(([name, count]) => ({ name, count }))
    .sort((a, b) => b.count - a.count)

  const totalClasses = categorySummary.length
  const totalObjects = objects.length

  // 构建通知文本
  const names = categorySummary.map(item =>
    item.count > 1 ? `${item.name}×${item.count}` : item.name
  )
  const currentText = names.join('、')

  // 更新通知横幅
  detectionNotification.value = `检测到 ${totalObjects} 个物体（${totalClasses}类）：${currentText}`
  if (notificationTimer) {clearTimeout(notificationTimer)}
  notificationTimer = setTimeout(() => {
    detectionNotification.value = ''
  }, 3000)

  // 添加检测记录
  const now = new Date()
  const timeStr = `${now.getHours().toString().padStart(2, '0')}:${now.getMinutes().toString().padStart(2, '0')}:${now.getSeconds().toString().padStart(2, '0')}`
  detectionLog.value.unshift({
    time: timeStr,
    text: `检测到 ${totalObjects} 个物体：${currentText}`
  })
  if (detectionLog.value.length > 50) {detectionLog.value.pop()}

  // 语音播报（有冷却时间且物体有变化时才播报）
  const nowMs = Date.now()
  if (voicePromptEnabled.value && currentText !== lastAnnouncedObjects && (nowMs - lastAnnounceTime) >= ANNOUNCE_COOLDOWN) {
    lastAnnouncedObjects = currentText
    lastAnnounceTime = nowMs
    speakDetectionResult(categorySummary)
  }
}

// 语音播报检测结果（使用 TTS 系统：浏览器 Speech API → Rust SAPI 后备）
const speakDetectionResult = (categorySummary) => {
  // 使用 TTS Store 的 speak 方法（自动选择可用后端）
  // categorySummary 格式: [{name: '人', count: 2}, {name: '手机', count: 1}]
  if (!categorySummary || categorySummary.length === 0) {return}

  // 构建自然语言播报文本
  let text
  if (categorySummary.length === 1) {
    const item = categorySummary[0]
    text = item.count > 1
      ? `检测到${item.count}个${item.name}`
      : `检测到${item.name}`
  } else if (categorySummary.length <= 3) {
    const parts = categorySummary.map(item =>
      item.count > 1 ? `${item.count}个${item.name}` : item.name
    )
    text = `检测到${parts.slice(0, -1).join('、')}和${parts[parts.length - 1]}`
  } else {
    const total = categorySummary.reduce((sum, item) => sum + item.count, 0)
    const mainCategories = categorySummary.slice(0, 3)
    const parts = mainCategories.map(item =>
      item.count > 1 ? `${item.count}个${item.name}` : item.name
    )
    const others = total - mainCategories.reduce((sum, item) => sum + item.count, 0)
    text = others > 0
      ? `检测到${parts.join('、')}等${total}个物体`
      : `检测到${parts.join('、')}共${total}个物体`
  }

  // 通过 TTS 系统播报（自动选择可用后端）
  tts.speak(text, { voiceType: 'announcement' })
  console.log('[VisionAnalysis] 语音播报:', text)
}

// 更新视频调试信息
const updateVideoDebug = () => {
  const el = sourceVideo.value
  if (!el) {return}
  const tracks = cameraStream.value?.getVideoTracks() || []
  const trackInfo = tracks.map(t => `${t.label}(${t.readyState})`).join(', ')
  const info = [
    `paused=${el.paused} readyState=${el.readyState}`,
    `videoWidth=${el.videoWidth} videoHeight=${el.videoHeight}`,
    `currentTime=${el.currentTime?.toFixed(1)}s`,
    `srcObject=${el.srcObject ? '有' : '无'} src=${el.src || '无'}`,
    `display=${getComputedStyle(el).display}`,
    `tracks: ${trackInfo || '无'}`,
    `error=${el.error?.message || '无'}`
  ].join('\n')
  videoDebugInfo.value = info
  console.log('[VisionAnalysis][debug]', info.replace(/\n/g, ' | '))
}

// 启动调试定时器
const startDebugTimer = () => {
  if (debugTimer) {clearInterval(debugTimer)}
  debugTimer = setInterval(updateVideoDebug, 1000)
  setTimeout(() => {
    if (debugTimer) { clearInterval(debugTimer); debugTimer = null }
  }, 10000)
}

// 图片加载错误
const onImageError = (e) => {
  const failedSrc = e.target?.src
  // 静默处理无效 URL（如 dev server 根路径），不显示错误日志
  if (!sourceUrl.value || /^https?:\/\/[^/]+\/?$/.test(sourceUrl.value)) {
    sourceUrl.value = ''
    return
  }

  console.error('[VisionAnalysis] 图片加载失败:', failedSrc)

  // 如果 <img> 加载失败，尝试 canvas 回退
  if (sourceUrl.value) {
    console.log('[VisionAnalysis] 尝试 canvas 回退显示图片...')
    renderImageToCanvas(sourceUrl.value).catch(() => {
      console.warn('[VisionAnalysis] canvas 回退也失败，清空图片')
      sourceUrl.value = ''
      ElMessage.error('图片加载失败，请检查文件格式')
    })
  } else {
    ElMessage.error('图片加载失败，请检查文件格式')
  }
}

// 图片加载成功 - 验证是否可见，否则使用 canvas 回退
const onImageLoaded = () => {
  const img = sourceImage.value
  if (!img || img.naturalWidth === 0) {return}
  console.log('[VisionAnalysis] 图片加载成功:', img.naturalWidth, 'x', img.naturalHeight)

  // 确保 <img> 元素可见（filter:brightness(1) 强制软件渲染管线）
  img.style.filter = 'brightness(1)'
  img.style.webkitFilter = 'brightness(1)'

  // 延迟 1.5 秒后做像素验证（给 WebView2 足够的时间完成渲染）
  setTimeout(() => {
    if (!sourceImage.value || sourceType.value !== 'image') {return}
    try {
      const testCanvas = document.createElement('canvas')
      testCanvas.width = 8
      testCanvas.height = 8
      const testCtx = testCanvas.getContext('2d')
      testCtx.drawImage(sourceImage.value, 0, 0, 8, 8)
      const pixels = testCtx.getImageData(0, 0, 8, 8).data
      let nonTransparent = 0
      for (let i = 3; i < pixels.length; i += 4) {
        if (pixels[i] > 10) {nonTransparent++}
      }
      const totalPixels = 64
      console.log(`[VisionAnalysis] <img> 像素验证: ${nonTransparent}/${totalPixels} 非透明像素`)

      if (nonTransparent === 0) {
        console.warn('[VisionAnalysis] <img> 像素验证失败（全部透明），启用 canvas 回退')
        renderImageToCanvas(sourceUrl.value)
      } else {
        console.log('[VisionAnalysis] <img> 像素验证通过，使用 <img> 直接显示')
      }
    } catch (e) {
      // 像素验证异常（如 tainted canvas）——保守处理，保留 <img> 显示
      console.warn('[VisionAnalysis] 图片像素验证异常，保留 <img> 显示:', e?.message || e)
    }
  }, 1500)
}

// 将图片渲染到 canvas（WebView2 <img> 不渲染时的回退方案）
const renderImageToCanvas = async (url) => {
  const canvas = imageCanvas.value
  if (!canvas) {
    console.error('[VisionAnalysis] renderImageToCanvas: canvas 元素不存在')
    return
  }

  const container = videoContainer.value
  if (!container) {return}

  const cw = container.clientWidth
  const ch = container.clientHeight
  canvas.width = cw
  canvas.height = ch
  const ctxImg = canvas.getContext('2d')

  // 重要：不要设置 crossOrigin = 'anonymous'
  // blob URL 在 WebView2 下设置 crossOrigin 会导致 CORS 校验失败，Image 加载失败
  const img = new Image()

  try {
    await new Promise((resolve, reject) => {
      img.onload = resolve
      img.onerror = (e) => reject(new Error('Image 对象加载失败'))
      img.src = url
    })
  } catch (err) {
    console.error('[VisionAnalysis] 图片加载到 Image 对象失败:', err)
    // 加载失败：保持 <img> 元素可见作为降级
    console.log('[VisionAnalysis] 回退到 <img> 元素直接显示')
    return
  }

  if (!img.naturalWidth) {
    console.warn('[VisionAnalysis] Image 对象 naturalWidth=0，回退到 <img> 元素')
    return
  }

  const iw = img.naturalWidth
  const ih = img.naturalHeight
  const scale = Math.min(cw / iw, ch / ih)
  const dw = iw * scale
  const dh = ih * scale
  const dx = (cw - dw) / 2
  const dy = (ch - dh) / 2

  ctxImg.clearRect(0, 0, cw, ch)
  ctxImg.drawImage(img, dx, dy, dw, dh)
  console.log(`[VisionAnalysis] canvas 绘制完成: 图片 ${iw}x${ih} → canvas ${cw}x${ch}, 绘制区域 ${Math.round(dw)}x${Math.round(dh)}`)

  // 验证 canvas 是否真正渲染了像素
  try {
    // 检查多个采样点（中心 + 四角附近），避免单点采样误判
    const samplePoints = [
      [Math.floor(cw / 2), Math.floor(ch / 2)],
      [Math.floor(dx + dw * 0.25), Math.floor(dy + dh * 0.25)],
      [Math.floor(dx + dw * 0.75), Math.floor(dy + dh * 0.75)]
    ]
    let hasPixels = false
    for (const [sx, sy] of samplePoints) {
      if (sx >= 0 && sx < cw && sy >= 0 && sy < ch) {
        const pixels = ctxImg.getImageData(sx, sy, 1, 1).data
        if (pixels[3] > 0) {
          hasPixels = true
          break
        }
      }
    }

    if (hasPixels) {
      imageCanvasActive.value = true
      console.log('[VisionAnalysis] ✅ 图片 canvas 渲染验证成功')
      ElMessage.success('图片已通过 canvas 显示')
    } else {
      console.warn('[VisionAnalysis] canvas 所有采样点均为空像素，强制启用 canvas 显示')
      // 即使验证失败也激活 canvas（canvas 内容可能因 WebView2 合成延迟稍后才可见）
      imageCanvasActive.value = true
    }
  } catch (e) {
    // tainted canvas 等异常：强制激活 canvas 作为降级
    console.warn('[VisionAnalysis] canvas 像素验证异常，强制启用 canvas:', e?.message || e)
    imageCanvasActive.value = true
  }
}

// 获取专注度颜色
const getFocusColor = (score) => {
  if (score >= 80) {return '#67C23A'}
  if (score >= 60) {return '#E6A23C'}
  return '#F56C6C'
}

// 格式化时间
const formatTime = (seconds) => {
  const mins = Math.floor(seconds / 60)
  const secs = seconds % 60
  return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`
}

// 判断是否在 Tauri 环境中运行
const isTauri = () => typeof window !== 'undefined' && !!window.__TAURI__

// 使用 Tauri 原生对话框选择文件（Tauri 环境）或 Web file input（降级）
const pickFile = async (accept, filters) => {
  // 优先使用 Tauri dialog + readFile
  if (isTauri()) {
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      console.log('[VisionAnalysis] 打开 Tauri 文件对话框...')
      const filePath = await open({
        multiple: false,
        filters: filters
      })
      console.log('[VisionAnalysis] Tauri 对话框返回路径:', filePath)

      if (filePath) {
        // 使用 readFile 读取文件内容，创建 blob URL
        try {
          const { readFile } = await import('@tauri-apps/plugin-fs')
          const ext = filePath.split('.').pop()?.toLowerCase() || ''
          let mimeType = 'application/octet-stream'
          if (['mp4', 'webm', 'mkv', 'avi', 'mov', 'wmv', 'flv'].includes(ext)) {
            mimeType = `video/${ext === 'mov' ? 'quicktime' : ext === 'avi' ? 'x-msvideo' : ext}`
          } else if (['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp'].includes(ext)) {
            mimeType = `image/${ext === 'jpg' ? 'jpeg' : ext}`
          }

          console.log('[VisionAnalysis] 读取文件:', filePath, 'MIME:', mimeType)
          const fileData = await readFile(filePath)
          console.log('[VisionAnalysis] readFile 返回数据类型:', fileData?.constructor?.name, '长度:', fileData?.length)

          const blob = new Blob([fileData], { type: mimeType })
          const url = URL.createObjectURL(blob)
          const name = filePath.split(/[\\/]/).pop()
          console.log('[VisionAnalysis] Blob URL 已创建:', url, '大小:', blob.size)
          return { url, name }
        } catch (readErr) {
          console.error('[VisionAnalysis] readFile 失败:', readErr)
          // readFile 失败后，尝试 convertFileSrc 作为最后手段
          try {
            const { convertFileSrc } = await import('@tauri-apps/api/core')
            const url = convertFileSrc(filePath)
            const name = filePath.split(/[\\/]/).pop()
            console.log('[VisionAnalysis] convertFileSrc URL:', url)
            // convertFileSrc 在 dev 模式下返回 http://127.0.0.1:5181/asset/...，
            // 在生产模式下返回 asset://...，两者都通过 Tauri asset 协议有效。
            // 仅过滤明显无效的空 URL 或根路径 URL。
            if (url && url.length > 1 && !/^https?:\/\/[^/]+\/?$/.test(url)) {
              return { url, name }
            }
            console.warn('[VisionAnalysis] convertFileSrc 返回了无效 URL，跳过:', url)
          } catch (convertErr) {
            console.warn('[VisionAnalysis] convertFileSrc 也失败:', convertErr)
          }
          // 都失败则降级到 Web file input
          console.log('[VisionAnalysis] Tauri 文件读取全部失败，降级到 Web file input')
        }
      }
      // 用户取消选择
      if (!filePath) {return null}
    } catch (e) {
      console.warn('[VisionAnalysis] Tauri dialog 失败，降级为 Web file input:', e)
    }
  }

  // Web 降级方案：使用 HTML file input
  return new Promise((resolve) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = accept
    input.onchange = (e) => {
      const file = e.target.files[0]
      if (file) {
        console.log('[VisionAnalysis] Web file input 选择文件:', file.name, '大小:', file.size)
        resolve({ url: URL.createObjectURL(file), name: file.name })
      } else {
        resolve(null)
      }
    }
    input.oncancel = () => resolve(null)
    input.click()
  })
}

// 选择视频源
const selectSource = async (type) => {
  console.log('[VisionAnalysis] ===== selectSource 开始 =====', type)
  sourceType.value = type

  // 先清除旧源
  const videoEl = sourceVideo.value
  if (videoEl) {
    videoEl.pause()
    videoEl.srcObject = null
    videoEl.removeAttribute('src')
    videoEl.load() // 重置视频元素
  }

  // 清除 canvas 渲染状态
  stopCameraCanvasRender()
  imageCanvasActive.value = false
  if (imageCanvas.value) {
    const ctxImg = imageCanvas.value.getContext('2d')
    ctxImg.clearRect(0, 0, imageCanvas.value.width, imageCanvas.value.height)
  }

  if (type === 'camera') {
    sourceUrl.value = ''

    // 如果有外部传入的摄像头流，优先使用
    if (props.externalCameraStream) {
      cameraStream.value = props.externalCameraStream
      usingExternalCamera.value = true
      console.log('[VisionAnalysis] 使用外部摄像头流')
      ElMessage.success('已连接到主界面摄像头')
      await bindCameraStream(cameraStream.value)
      return
    }

    // 没有外部流时，打开新摄像头
    try {
      usingExternalCamera.value = false

      // 检查 getUserMedia 是否可用
      if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
        throw new Error('当前环境不支持摄像头 API (getUserMedia)')
      }

      // 先尝试枚举设备
      let constraints = { video: true, audio: false }
      try {
        const devices = await navigator.mediaDevices.enumerateDevices()
        const videoDevices = devices.filter(d => d.kind === 'videoinput')
        console.log('[VisionAnalysis] 摄像头设备:', videoDevices.length, '个')
        videoDevices.forEach((d, i) => console.log(`  [${i}]`, d.label || '(未命名)', d.deviceId))

        if (videoDevices.length === 0) {
          throw new Error('未检测到摄像头设备')
        }

        if (videoDevices[0].deviceId) {
          constraints = {
            video: {
              deviceId: { ideal: videoDevices[0].deviceId },
              width: { ideal: 1280 },
              height: { ideal: 720 }
            },
            audio: false
          }
        }
      } catch (enumErr) {
        console.warn('[VisionAnalysis] 设备枚举失败:', enumErr)
      }

      console.log('[VisionAnalysis] 请求摄像头, constraints:', JSON.stringify(constraints))
      const stream = await navigator.mediaDevices.getUserMedia(constraints)

      // 详细检查流
      const tracks = stream.getTracks()
      const videoTracks = stream.getVideoTracks()
      console.log('[VisionAnalysis] 流信息: 总轨道=', tracks.length, '视频轨道=', videoTracks.length)
      videoTracks.forEach((t, i) => {
        const settings = t.getSettings()
        console.log(`  视频轨道[${i}]:`, t.label, 'readyState=', t.readyState,
          '分辨率=', settings.width, 'x', settings.height, 'fps=', settings.frameRate)
      })

      if (!stream || videoTracks.length === 0) {
        throw new Error('摄像头返回的视频流无效')
      }

      cameraStream.value = stream
      ElMessage.success('摄像头已连接')

      // 程序化绑定到 video 元素
      await bindCameraStream(stream)
    } catch (err) {
      console.error('[VisionAnalysis] 摄像头访问失败:', err)
      const errMsg = err?.message || String(err)
      if (errMsg.includes('不支持') || errMsg.includes('getUserMedia')) {
        ElMessage.error('当前环境不支持摄像头访问')
      } else if (errMsg.includes('未检测到') || errMsg.includes('NotFound')) {
        ElMessage.error('未检测到摄像头设备')
      } else if (errMsg.includes('NotAllowed') || errMsg.includes('Permission')) {
        ElMessage.error('摄像头权限被拒绝，请在系统设置中允许')
      } else {
        ElMessage.error(`摄像头访问失败: ${errMsg}`)
      }
      cameraStream.value = null
    }
  } else {
    // 切换到其他来源时，清除摄像头流
    cameraStream.value = null

    if (type === 'video') {
      const result = await pickFile('video/*', [
        { name: '视频文件', extensions: ['mp4', 'avi', 'mkv', 'mov', 'wmv', 'flv', 'webm'] }
      ])
      if (result) {
        sourceUrl.value = result.url
        console.log('[VisionAnalysis] 视频 URL:', result.url, '文件:', result.name)
        ElMessage.success('视频文件已加载: ' + result.name)
        await bindVideoUrl(result.url)
      } else {
        sourceUrl.value = ''
        console.log('[VisionAnalysis] 用户取消了视频选择')
      }
    } else if (type === 'image') {
      const result = await pickFile('image/*', [
        { name: '图片文件', extensions: ['jpg', 'jpeg', 'png', 'bmp', 'gif', 'webp'] }
      ])
      if (result) {
        sourceUrl.value = result.url
        console.log('[VisionAnalysis] 图片 URL:', result.url, '文件:', result.name)
        ElMessage.success('图片已加载: ' + result.name)
        nextTick(() => drawImageOverlay())
      } else {
        sourceUrl.value = ''
        console.log('[VisionAnalysis] 用户取消了图片选择')
      }
    }
  }

  console.log('[VisionAnalysis] ===== selectSource 完成 =====')
}

// 程序化绑定摄像头流到 video 元素，并通过 canvas 渲染（绕过 WebView2 video 渲染 bug）
const bindCameraStream = async (stream) => {
  console.log('[VisionAnalysis] bindCameraStream 开始...')
  startDebugTimer()

  // 等待 video 元素就绪
  await nextTick()
  await nextTick()

  const videoEl = sourceVideo.value
  if (!videoEl) {
    console.error('[VisionAnalysis] bindCameraStream: video 元素不存在!')
    return
  }

  // 清除旧的 src（防止冲突）
  videoEl.removeAttribute('src')
  // 设置 srcObject
  videoEl.srcObject = stream

  // 确保 WebView2 修复 CSS 生效
  videoEl.style.filter = 'brightness(1)'
  videoEl.style.webkitFilter = 'brightness(1)'

  // 等待元数据加载
  await new Promise((resolve) => {
    if (videoEl.readyState >= 1) {
      resolve()
    } else {
      videoEl.addEventListener('loadedmetadata', resolve, { once: true })
      setTimeout(resolve, 3000)
    }
  })

  console.log('[VisionAnalysis] 元数据已加载, readyState=', videoEl.readyState,
    'videoWidth=', videoEl.videoWidth, 'videoHeight=', videoEl.videoHeight)

  // 尝试播放
  try {
    videoEl.muted = true
    const playPromise = videoEl.play()
    if (playPromise) {await playPromise}
    console.log('[VisionAnalysis] 摄像头视频播放成功! paused=', videoEl.paused,
      'currentTime=', videoEl.currentTime)
  } catch (err) {
    console.error('[VisionAnalysis] 摄像头播放失败:', err)
    try {
      await new Promise(r => setTimeout(r, 100))
      await videoEl.play()
      console.log('[VisionAnalysis] 摄像头重试播放成功')
    } catch (retryErr) {
      console.error('[VisionAnalysis] 摄像头重试也失败:', retryErr)
      ElMessage.error('摄像头画面无法渲染，请查看控制台日志')
      return
    }
  }

  // 通过 canvas 渲染摄像头画面（WebView2 下 <video> 可能不渲染 MediaStream 像素）
  await startCanvasRenderForSource('摄像头')
}

// 通用 canvas 渲染：从 video 元素逐帧绘制到 canvas（绕过 WebView2 渲染 bug）
const startCanvasRenderForSource = async (label = '摄像头') => {
  const canvas = cameraCanvas.value
  const videoEl = sourceVideo.value
  if (!canvas || !videoEl) {
    console.error('[VisionAnalysis] startCameraCanvasRender: canvas 或 video 元素缺失')
    return
  }

  // 停止旧的渲染循环
  stopCameraCanvasRender()

  const container = videoContainer.value
  if (!container) {return}

  // 设置 canvas 尺寸匹配容器
  canvas.width = container.clientWidth
  canvas.height = container.clientHeight
  const ctxCam = canvas.getContext('2d')

  // 等待视频帧就绪（videoWidth/videoHeight > 0）
  let attempts = 0
  while (videoEl.videoWidth === 0 && attempts < 30) {
    await new Promise(r => setTimeout(r, 100))
    attempts++
  }

  const vw = videoEl.videoWidth || 1280
  const vh = videoEl.videoHeight || 720
  console.log('[VisionAnalysis] 开始 canvas 渲染循环, 视频尺寸:', vw, 'x', vh,
    'canvas 尺寸:', canvas.width, 'x', canvas.height)

  // 先激活 canvas，但 z-index 在 video 之下（初始状态）
  // canvas 初始 z-index: 0（低于 video 的 z-index: 1）
  // 如果 canvas 像素验证成功，提升到 z-index: 3（覆盖 video）
  cameraCanvasActive.value = true

  let frameCount = 0
  let canvasValidated = false
  let validationAttempts = 0

  // 使用 requestVideoFrameCallback（更可靠）或 requestAnimationFrame（回退）
  const useVideoFrameCallback = typeof videoEl.requestVideoFrameCallback === 'function'
  console.log('[VisionAnalysis] 使用', useVideoFrameCallback ? 'requestVideoFrameCallback' : 'requestAnimationFrame', '进行帧渲染')

  const drawFrame = () => {
    if (!cameraCanvasActive.value) {return}
    if (videoEl.readyState >= 2) {
      const cw = canvas.width
      const ch = canvas.height
      const scale = Math.min(cw / vw, ch / vh)
      const dw = vw * scale
      const dh = vh * scale
      const dx = (cw - dw) / 2
      const dy = (ch - dh) / 2

      ctxCam.clearRect(0, 0, cw, ch)
      ctxCam.drawImage(videoEl, dx, dy, dw, dh)

      frameCount++

      // 像素验证：检查 drawImage 是否真正写入了非透明像素
      if (!canvasValidated && frameCount >= 5 && validationAttempts < 10) {
        validationAttempts++
        try {
          // 从 canvas 中心取 4x4 像素块检查
          const sx = Math.max(0, Math.floor(cw / 2) - 2)
          const sy = Math.max(0, Math.floor(ch / 2) - 2)
          const pixelData = ctxCam.getImageData(sx, sy, 4, 4).data
          let nonTransparent = 0
          let totalBrightness = 0
          for (let i = 0; i < pixelData.length; i += 4) {
            if (pixelData[i + 3] > 10) {
              nonTransparent++
              totalBrightness += pixelData[i] + pixelData[i + 1] + pixelData[i + 2]
            }
          }
          console.log(`[VisionAnalysis] 像素验证 #${validationAttempts}: 非透明像素 ${nonTransparent}/16, 亮度=${totalBrightness}`)

          if (nonTransparent > 4 && totalBrightness > 100) {
            canvasValidated = true
            console.log('[VisionAnalysis] ✅ canvas 帧有效，提升 z-index 覆盖 video 元素')
            ElMessage.success('摄像头画面已通过 canvas 显示')
            // 提升 canvas z-index 到 3，覆盖 video 元素
            canvas.style.zIndex = '3'
          } else if (validationAttempts >= 5) {
            // 多次验证失败：drawImage 产生空帧
            console.warn('[VisionAnalysis] ⚠️ canvas drawImage 产生空帧（非透明像素:', nonTransparent,
              '，亮度:', totalBrightness, '），依赖 video 元素直接显示')
            console.warn('[VisionAnalysis] → 如果 video 元素也看不到，请在 tauri.conf.json 中添加 additionalBrowserArgs')
            // 保持 canvas z-index 在 0（不覆盖 video），让 video 元素直接可见
          }
        } catch (e) {
          console.warn('[VisionAnalysis] 像素验证异常（可能是 tainted canvas）:', e?.message || e)
          // 无法验证，保守策略：不提升 canvas z-index
        }
      }
    }

    // 调度下一帧
    if (useVideoFrameCallback) {
      try {
        cameraRenderLoopId = videoEl.requestVideoFrameCallback(() => {
          drawFrame()
        })
      } catch (e) {
        // 如果 requestVideoFrameCallback 失败，回退到 requestAnimationFrame
        cameraRenderLoopId = requestAnimationFrame(drawFrame)
      }
    } else {
      cameraRenderLoopId = requestAnimationFrame(drawFrame)
    }
  }

  // 启动渲染循环
  if (useVideoFrameCallback) {
    try {
      cameraRenderLoopId = videoEl.requestVideoFrameCallback(() => {
        drawFrame()
      })
    } catch (e) {
      cameraRenderLoopId = requestAnimationFrame(drawFrame)
    }
  } else {
    cameraRenderLoopId = requestAnimationFrame(drawFrame)
  }
  console.log('[VisionAnalysis] 摄像头 canvas 渲染循环已启动（含像素验证）')
}

// 停止摄像头 canvas 渲染
const stopCameraCanvasRender = () => {
  if (cameraRenderLoopId !== null) {
    // 尝试取消 requestVideoFrameCallback
    const videoEl = sourceVideo.value
    if (videoEl && typeof videoEl.cancelVideoFrameCallback === 'function') {
      try { videoEl.cancelVideoFrameCallback(cameraRenderLoopId) } catch (e) { /* ignore */ }
    }
    // 同时取消 requestAnimationFrame（兼容两种调度方式）
    try { cancelAnimationFrame(cameraRenderLoopId) } catch (e) { /* ignore */ }
    cameraRenderLoopId = null
  }
  cameraCanvasActive.value = false

  // 清除 canvas 内容和 z-index
  if (cameraCanvas.value) {
    const ctx = cameraCanvas.value.getContext('2d')
    ctx.clearRect(0, 0, cameraCanvas.value.width, cameraCanvas.value.height)
    cameraCanvas.value.style.zIndex = '0'
  }
}

// 程序化绑定视频文件 URL 到 video 元素
const bindVideoUrl = async (url) => {
  console.log('[VisionAnalysis] bindVideoUrl 开始...')
  startDebugTimer()

  // 停止旧的 canvas 渲染
  stopCameraCanvasRender()

  await nextTick()
  await nextTick()

  const videoEl = sourceVideo.value
  if (!videoEl) {
    console.error('[VisionAnalysis] bindVideoUrl: video 元素不存在!')
    return
  }

  // 清除旧的 srcObject
  videoEl.srcObject = null
  videoEl.src = url
  videoEl.load()

  // 添加 WebView2 渲染修复 CSS（通过 JS 确保属性生效）
  videoEl.style.filter = 'brightness(1)'
  videoEl.style.webkitFilter = 'brightness(1)'
  videoEl.style.backfaceVisibility = 'hidden'

  // 等待元数据加载
  await new Promise((resolve) => {
    if (videoEl.readyState >= 1) {
      resolve()
    } else {
      videoEl.addEventListener('loadedmetadata', resolve, { once: true })
      setTimeout(resolve, 5000)
    }
  })

  console.log('[VisionAnalysis] 视频元数据:', videoEl.videoWidth, 'x', videoEl.videoHeight,
    'duration=', videoEl.duration)

  try {
    videoEl.muted = false
    await videoEl.play()
    console.log('[VisionAnalysis] 视频播放成功')
  } catch (err) {
    console.warn('[VisionAnalysis] 视频自动播放失败（可能需要用户交互）:', err)
    ElMessage.warning('视频自动播放失败，请点击视频区域手动播放')
  }

  // 启动 canvas 渲染（视频文件也可能需要 canvas 来绕过 WebView2 渲染问题）
  await startCanvasRenderForSource('视频文件')
}

// 处理摄像头拖拽
const handleCameraDrop = async (e) => {
  const files = e.dataTransfer.files
  if (files.length > 0) {
    const file = files[0]
    if (file.type.startsWith('video/')) {
      sourceType.value = 'video'
      sourceUrl.value = URL.createObjectURL(file)
      ElMessage.success('视频文件已拖拽到画布')
      await bindVideoUrl(sourceUrl.value)
    } else if (file.type.startsWith('image/')) {
      sourceType.value = 'image'
      sourceUrl.value = URL.createObjectURL(file)
      nextTick(() => {
        drawImageOverlay()
      })
      ElMessage.success('图片文件已拖拽到画布')
    } else {
      ElMessage.warning('不支持的文件类型')
    }
  } else {
    // 检查是否有摄像头流数据
    const data = e.dataTransfer.getData('application/json')
    if (data) {
      try {
        const dragData = JSON.parse(data)
        if (dragData.type === 'camera' && dragData.stream) {
          sourceType.value = 'camera'
          cameraStream.value = dragData.stream
          usingExternalCamera.value = true
          ElMessage.success('摄像头已拖拽到画布')
          await bindCameraStream(dragData.stream)
        }
      } catch (err) {
        console.error('[VisionAnalysis] 拖拽数据解析失败:', err)
      }
    }
  }
}

// 视频加载完成
const onVideoLoaded = () => {
  if (sourceVideo.value) {
    console.log('[VisionAnalysis] 视频已加载，元数据:', {
      videoWidth: sourceVideo.value.videoWidth,
      videoHeight: sourceVideo.value.videoHeight
    })
    // 确保视频播放
    if (sourceVideo.value.paused) {
      sourceVideo.value.play().catch(err => {
        console.warn('[VisionAnalysis] 自动播放失败:', err)
      })
    }

    // 视频加载完成后重新初始化画布，确保尺寸正确
    nextTick(() => {
      initCanvas()
    })
  }
}

// 视频可以播放
const onVideoCanPlay = () => {
  console.log('[VisionAnalysis] 视频可以播放')
  if (sourceVideo.value) {
    // 确保视频处于播放状态
    if (sourceVideo.value.paused) {
      sourceVideo.value.play().catch(err => {
        console.warn('[VisionAnalysis] 播放失败:', err)
      })
    }

    // 重新初始化画布
    nextTick(() => {
      initCanvas()
    })
  }
}

// 视频开始播放
const onVideoPlay = () => {
  console.log('[VisionAnalysis] 视频开始播放')
  // 视频恢复播放后，如有检测结果则继续显示
  if (detections.value.length > 0) {
    console.log('[VisionAnalysis] 恢复检测显示，当前检测数:', detections.value.length)
  }
}

// 视频暂停
const onVideoPause = () => {
  console.log('[VisionAnalysis] 视频暂停')
  // 视频暂停时暂停检测
  isDetecting.value = false
}

// 视频错误
const onVideoError = () => {
  console.error('[VisionAnalysis] 视频播放错误')
  if (sourceVideo.value) {
    console.error('[VisionAnalysis] 视频错误详细:', sourceVideo.value.error)
  }
}

// 初始化画布
const initCanvas = () => {
  if (!videoContainer.value || !canvasOverlay.value) {return}

  const container = videoContainer.value
  canvasOverlay.value.width = container.clientWidth
  canvasOverlay.value.height = container.clientHeight
  ctx = canvasOverlay.value.getContext('2d')
}

// 绘制检测结果
const drawDetections = () => {
  if (!ctx || !canvasOverlay.value) {return}

  const overlayW = canvasOverlay.value.width
  const overlayH = canvasOverlay.value.height
  ctx.clearRect(0, 0, overlayW, overlayH)

  // 获取视频源的实际尺寸，用于坐标缩放
  const videoEl = sourceVideo.value
  let srcW = 640, srcH = 480
  if (sourceType.value === 'image' && sourceImage.value) {
    srcW = sourceImage.value.naturalWidth || overlayW
    srcH = sourceImage.value.naturalHeight || overlayH
  } else if (videoEl && videoEl.videoWidth > 0) {
    srcW = videoEl.videoWidth
    srcH = videoEl.videoHeight
  }

  const scaleX = overlayW / srcW
  const scaleY = overlayH / srcH

  detections.value.forEach(det => {
    const [x1, y1, x2, y2] = det.bbox
    const rx = x1 * scaleX
    const ry = y1 * scaleY
    const rw = (x2 - x1) * scaleX
    const rh = (y2 - y1) * scaleY

    ctx.strokeStyle = '#06B6D4'
    ctx.lineWidth = 2
    ctx.strokeRect(rx, ry, rw, rh)

    const labelText = `${det.class} ${(det.confidence * 100).toFixed(0)}%`
    const labelW = ctx.measureText(labelText).width + 10

    ctx.fillStyle = 'rgba(6, 182, 212, 0.8)'
    ctx.fillRect(rx, ry - 22, labelW, 22)

    ctx.fillStyle = '#FFFFFF'
    ctx.font = 'bold 12px sans-serif'
    ctx.fillText(labelText, rx + 5, ry - 6)
  })
}

// 绘制图片标注
const drawImageOverlay = () => {
  if (!ctx || sourceType.value !== 'image') {return}

  initCanvas()
  drawDetections()
}

// 开始检测
const startDetection = async () => {
  if (!sourceUrl.value && !cameraStream.value) {
    ElMessage.warning('请先选择视频源（摄像头、视频或图片）')
    return
  }

  // 确保 YOLO 模型已加载
  if (visionStore.yoloStatus !== 'ready') {
    ElMessage.info('正在加载 YOLO 检测模型，请稍候...')
    try {
      const loaded = await visionStore.preloadYoloModel()
      if (!loaded) {
        ElMessage.warning('模型加载失败，将使用降级模式（模拟检测）')
      } else {
        ElMessage.success(`模型加载完成（${visionStore.detectionMode === 'online' ? '在线' : visionStore.detectionMode === 'local' ? '本地' : '降级'}模式）`)
      }
    } catch (e) {
      console.error('[VisionAnalysis] 模型加载异常:', e)
      ElMessage.warning('模型加载异常，将使用降级模式')
    }
  }

  isDetecting.value = true
  initCanvas()

  // 火焰检测模式
  if (currentMode.value === 'fireDetection') {
    await startFireDetection()
    return
  }

  // 🧍 姿态分析模式 - 使用 YOLOv8-pose 模型推理
  if (currentMode.value === 'poseAnalysis') {
    if (!poseConfig.enabled) {
      ElMessage.warning('请先勾选"启用姿态检测"')
      isDetecting.value = false
      return
    }

    // 加载已有规则
    visionStore.loadPoseRules()

    let lastPoseTime = 0

    const detectPoseFrame = async () => {
      if (!isDetecting.value) {return}

      const now = Date.now()
      const videoEl = sourceVideo.value

      if (videoEl && videoEl.readyState >= 2 && (now - lastPoseTime) >= POSE_DETECTION_INTERVAL) {
        lastPoseTime = now

        try {
          const vw = videoEl.videoWidth || 640
          const vh = videoEl.videoHeight || 480
          videoDimensions.width = vw
          videoDimensions.height = vh

          const frameCanvas = document.createElement('canvas')
          frameCanvas.width = vw
          frameCanvas.height = vh
          const frameCtx = frameCanvas.getContext('2d')
          frameCtx.drawImage(videoEl, 0, 0, vw, vh)

          const imageData = frameCtx.getImageData(0, 0, vw, vh)
          await visionStore.detectPose(imageData)

          // 规则评估在 detectPose 内部已自动调用
        } catch (err) {
          console.warn('[VisionAnalysis] 姿态推理失败:', err)
        }
      }

      if (isDetecting.value) {
        animationId = requestAnimationFrame(detectPoseFrame)
      }
    }

    detectPoseFrame()
    ElMessage.success('姿态分析已开始')
    return
  }

  // YOLO 检测模式 - 使用真实模型推理
  let lastInferenceTime = 0
  const MIN_INFERENCE_INTERVAL = 200 // 最小推理间隔 (ms)，防止过度排队

  const detectFrame = async () => {
    if (!isDetecting.value) {return}

    const now = Date.now()
    const videoEl = sourceVideo.value

    // 从视频元素捕获帧并执行推理
    if (videoEl && videoEl.readyState >= 2 && (now - lastInferenceTime) >= MIN_INFERENCE_INTERVAL) {
      lastInferenceTime = now

      try {
        // 捕获当前帧到临时 canvas
        const frameCanvas = document.createElement('canvas')
        const vw = videoEl.videoWidth || 640
        const vh = videoEl.videoHeight || 480
        frameCanvas.width = vw
        frameCanvas.height = vh
        const frameCtx = frameCanvas.getContext('2d')
        frameCtx.drawImage(videoEl, 0, 0, vw, vh)

        // 调用 visionStore 的 detectObjects 进行真实推理
        const imageData = frameCtx.getImageData(0, 0, vw, vh)
        const objects = await visionStore.detectObjects(imageData)

        if (isDetecting.value && objects && objects.length > 0) {
          // 将 store 的检测结果转换为 drawDetections 需要的格式
          detections.value = objects.map(obj => ({
            class: obj.label,
            confidence: obj.confidence,
            bbox: [
              obj.bbox.x,
              obj.bbox.y,
              obj.bbox.x + obj.bbox.width,
              obj.bbox.y + obj.bbox.height
            ]
          }))
          // 触发文字通知和语音播报
          handleDetectionNotification(objects)
        } else if (isDetecting.value) {
          detections.value = []
        }
      } catch (err) {
        console.warn('[VisionAnalysis] 帧推理失败:', err)
      }
    }

    // 绘制检测结果到 overlay canvas
    drawDetections()

    // 标注模式：捕获当前帧供 FeedbackToolbar 使用
    if (isAnnotating.value) {
      currentImageData.value = captureCurrentFrame()
    }

    // 调度下一帧
    if (isDetecting.value) {
      animationId = requestAnimationFrame(detectFrame)
    }
  }

  // 专注度分析（从 visionStore.attentionScore 获取真实专注度，不再随机生成）
  if (detectionConfig.analyzeFocus) {
    const updateFocus = () => {
      if (!isDetecting.value) {return}
      // 直接使用视觉 Store 计算出的专注度分数
      focusScore.value = visionStore.attentionScore || 0
      focusHistory.value.push(focusScore.value)
      if (focusHistory.value.length > 100) {focusHistory.value.shift()}
      setTimeout(updateFocus, 1000)
    }
    updateFocus()
  }

  detectFrame()
  ElMessage.success('检测已开始（使用 YOLO 模型）')
}

// 🔥 火焰/烟雾检测核心逻辑
const startFireDetection = async () => {
  if (!sourceVideo.value) {
    ElMessage.warning('请先选择摄像头')
    return
  }

  fireDetections.value = []

  // 尝试初始化Tauri后端
  const isTauri = !!window.__TAURI__
  if (isTauri && fireDetectionConfig.aiEnhance) {
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      await invoke('detect_fire_smoke', { base64Image: '' })
      tauriBackendAvailable = true
      ElMessage.success('Tauri AI 火焰检测后端已就绪')
    } catch (e) {
      tauriBackendAvailable = false
      console.debug('[VisionAnalysis] detect_fire_smoke 不可用，使用前端颜色检测')
    }
  }

  // 开始定时检测
  fireDetectionTimer = setInterval(() => {
    fireDetectFrame()
  }, fireDetectionConfig.detectionInterval)

  ElMessage.success('火焰/烟雾检测已启动')
}

// 火焰检测帧
const fireDetectFrame = () => {
  if (!sourceVideo.value || !canvasOverlay.value) {return}
  if (sourceVideo.value.readyState < 2) {return}

  const video = sourceVideo.value
  const canvas = canvasOverlay.value

  // 设置画布尺寸
  canvas.width = video.videoWidth || 640
  canvas.height = video.videoHeight || 480
  const ctx = canvas.getContext('2d')
  ctx.clearRect(0, 0, canvas.width, canvas.height)

  fireDetections.value = []

  // 火焰颜色检测
  if (fireDetectionConfig.enableFire) {
    const fireResults = detectFireByColor(video, ctx)
    fireDetections.value.push(...fireResults)
  }

  // 烟雾灰度检测
  if (fireDetectionConfig.enableSmoke) {
    const smokeResults = detectSmokeByColor(video, ctx)
    fireDetections.value.push(...smokeResults)
  }

  // 绘制检测框
  fireDetections.value.forEach(obj => {
    const color = obj.source === 'ai' ? '#FFD700' : (obj.category.includes('火焰') ? '#FF4500' : '#808080')
    drawFireDetectionBox(ctx, obj, color)
  })
}

// 火焰颜色检测
const detectFireByColor = (video, ctx) => {
  const detections = []
  const tempCanvas = document.createElement('canvas')
  const tempCtx = tempCanvas.getContext('2d')

  tempCanvas.width = 64
  tempCanvas.height = 48

  tempCtx.drawImage(video, 0, 0, tempCanvas.width, tempCanvas.height)
  const imageData = tempCtx.getImageData(0, 0, tempCanvas.width, tempCanvas.height)
  const data = imageData.data

  let firePixels = 0
  let minX = tempCanvas.width, maxX = 0, minY = tempCanvas.height, maxY = 0

  for (let y = 0; y < tempCanvas.height; y++) {
    for (let x = 0; x < tempCanvas.width; x++) {
      const i = (y * tempCanvas.width + x) * 4
      const r = data[i]
      const g = data[i + 1]
      const b = data[i + 2]

      // 火焰颜色特征：红色/橙色高亮度
      if (r > 150 && r > g * 1.5 && r > b * 2 && r > 200) {
        firePixels++
        minX = Math.min(minX, x)
        maxX = Math.max(maxX, x)
        minY = Math.min(minY, y)
        maxY = Math.max(maxY, y)
      }
    }
  }

  const threshold = (tempCanvas.width * tempCanvas.height) * 0.02
  if (firePixels > threshold) {
    const scaleX = (video.videoWidth || 640) / tempCanvas.width
    const scaleY = (video.videoHeight || 480) / tempCanvas.height

    detections.push({
      category: '🔥 火焰',
      confidence: Math.min(firePixels / (tempCanvas.width * tempCanvas.height * 0.1), 1),
      x: minX * scaleX,
      y: minY * scaleY,
      width: (maxX - minX) * scaleX,
      height: (maxY - minY) * scaleY,
      source: 'color'
    })

    triggerFireAlarm('fire')
  }

  return detections
}

// 烟雾灰度检测
const detectSmokeByColor = (video, ctx) => {
  const detections = []
  const tempCanvas = document.createElement('canvas')
  const tempCtx = tempCanvas.getContext('2d')

  tempCanvas.width = 64
  tempCanvas.height = 48

  tempCtx.drawImage(video, 0, 0, tempCanvas.width, tempCanvas.height)
  const imageData = tempCtx.getImageData(0, 0, tempCanvas.width, tempCanvas.height)
  const data = imageData.data

  let smokePixels = 0
  let minX = tempCanvas.width, maxX = 0, minY = tempCanvas.height, maxY = 0

  for (let y = 0; y < tempCanvas.height; y++) {
    for (let x = 0; x < tempCanvas.width; x++) {
      const i = (y * tempCanvas.width + x) * 4
      const r = data[i]
      const g = data[i + 1]
      const b = data[i + 2]

      const brightness = (r + g + b) / 3
      const saturation = Math.max(r, g, b) - Math.min(r, g, b)

      if (brightness > 150 && brightness < 240 && saturation < 50) {
        smokePixels++
        minX = Math.min(minX, x)
        maxX = Math.max(maxX, x)
        minY = Math.min(minY, y)
        maxY = Math.max(maxY, y)
      }
    }
  }

  const threshold = (tempCanvas.width * tempCanvas.height) * 0.03
  if (smokePixels > threshold) {
    const scaleX = (video.videoWidth || 640) / tempCanvas.width
    const scaleY = (video.videoHeight || 480) / tempCanvas.height

    detections.push({
      category: '💨 烟雾',
      confidence: Math.min(smokePixels / (tempCanvas.width * tempCanvas.height * 0.1), 1),
      x: minX * scaleX,
      y: minY * scaleY,
      width: (maxX - minX) * scaleX,
      height: (maxY - minY) * scaleY,
      source: 'color'
    })

    triggerFireAlarm('smoke')
  }

  return detections
}

// 绘制火焰检测框
const drawFireDetectionBox = (ctx, obj, color) => {
  ctx.strokeStyle = color
  ctx.lineWidth = 3
  ctx.strokeRect(obj.x, obj.y, obj.width, obj.height)

  ctx.fillStyle = color
  ctx.fillRect(obj.x, obj.y - 25, 100, 25)

  ctx.fillStyle = '#FFFFFF'
  ctx.font = 'bold 12px sans-serif'
  ctx.fillText(`${obj.category} ${(obj.confidence * 100).toFixed(0)}%`, obj.x + 5, obj.y - 8)
}

// 触发火焰报警
const triggerFireAlarm = (type) => {
  const now = Date.now()
  if (now - lastFireAlarmTime < FIRE_ALARM_COOLDOWN) {return}

  lastFireAlarmTime = now
  fireAlarmType.value = type
  fireAlarmTime.value = new Date().toLocaleString('zh-CN')

  // 添加到报警历史
  alarmHistory.value.unshift({
    type,
    time: fireAlarmTime.value
  })
  if (alarmHistory.value.length > 10) {alarmHistory.value.pop()}

  showFireAlarmDialog.value = true

  // 播放报警声音
  if (fireDetectionConfig.enableAlarmSound) {
    playFireAlarmSound()
  }
}

// 播放报警声音
const playFireAlarmSound = () => {
  // @ts-ignore - Web Audio API 类型兼容
  const win = window
  const AudioContextClass = win.AudioContext || win.webkitAudioContext
  if (!AudioContextClass) {return}

  const audioContext = new AudioContextClass()
  const oscillator = audioContext.createOscillator()
  const gainNode = audioContext.createGain()

  oscillator.connect(gainNode)
  gainNode.connect(audioContext.destination)

  oscillator.frequency.value = 800
  oscillator.type = 'sine'
  gainNode.gain.value = 0.3

  oscillator.start()

  let beepCount = 0
  const beepInterval = setInterval(() => {
    beepCount++
    if (beepCount % 2 === 0) {
      oscillator.frequency.value = 800
      gainNode.gain.value = 0.3
    } else {
      oscillator.frequency.value = 600
      gainNode.gain.value = 0.2
    }

    if (beepCount >= 6) {
      clearInterval(beepInterval)
      oscillator.stop()
      audioContext.close()
    }
  }, 200)
}

// 停止检测
const stopDetection = () => {
  isDetecting.value = false

  // 停止火焰检测定时器
  if (fireDetectionTimer) {
    clearInterval(fireDetectionTimer)
    fireDetectionTimer = null
  }

  // 停止姿态检测定时器
  if (poseDetectionTimer) {
    clearInterval(poseDetectionTimer)
    poseDetectionTimer = null
  }

  if (animationId) {
    cancelAnimationFrame(animationId)
  }
  detections.value = []
  fireDetections.value = []
  if (ctx && canvasOverlay.value) {
    ctx.clearRect(0, 0, canvasOverlay.value.width, canvasOverlay.value.height)
  }

  // 清除姿态检测状态
  if (currentMode.value === 'poseAnalysis') {
    visionStore.clearPoses()
  }

  // 清除检测通知
  if (notificationTimer) {
    clearTimeout(notificationTimer)
    notificationTimer = null
  }
  detectionNotification.value = ''

  // 停止语音播报（TTS 系统）
  tts.stop()
}

// 考试评判
const toggleExam = () => {
  if (isExamRunning.value) {
    stopExam()
  } else {
    startExam()
  }
}

const startExam = () => {
  if (!currentExam.value) {
    ElMessage.warning('请先选择考试任务')
    return
  }

  isExamRunning.value = true
  examTime.value = 0
  currentExamStep.value = currentExam.value.steps[0]

  examTimer = setInterval(() => {
    examTime.value++

    // 🎯 基于真实检测结果自动切换考试步骤
    if (currentExam.value && currentExamStep.value) {
      const steps = currentExam.value.steps
      const currentIdx = steps.findIndex(s => s === currentExamStep.value)
      if (currentIdx >= 0 && currentIdx < steps.length - 1) {
        const stepName = (currentExamStep.value.name || '').toLowerCase()
        const stepTool = (currentExamStep.value.tool || '').toLowerCase()

        // 检查 YOLO 检测对象是否匹配当前步骤
        const detectedLabels = visionStore.objects.map(o => (o.label || '').toLowerCase())
        const objectMatched = detectedLabels.some(label =>
          label.includes(stepName) || label.includes(stepTool) || stepName.includes(label)
        )

        // 检查姿态规则是否匹配当前步骤
        const ruleMatched = visionStore.matchedRules.some(r =>
          (r.name || '').toLowerCase().includes(stepName) || stepName.includes((r.name || '').toLowerCase())
        )

        // 检查姿态检测是否匹配（如"举手"、"站立"等）
        const poseMatched = visionStore.poses.length > 0 && stepName.includes('姿态')

        if (objectMatched || ruleMatched || poseMatched) {
          currentExamStep.value = steps[currentIdx + 1]
          ElMessage.success(`步骤完成: ${steps[currentIdx].name}，进入: ${currentExamStep.value.name}`)
        }
      }
    }
  }, 1000)

  startDetection()
  ElMessage.success('开始考试评判')
}

const stopExam = () => {
  isExamRunning.value = false
  if (examTimer) {
    clearInterval(examTimer)
  }
  stopDetection()
  ElMessage.success('考试评判结束')
}

// 考试列表方法
const getExamStatusType = (status) => {
  const map = { pending: 'info', active: 'success', ended: 'warning' }
  return map[status] || 'info'
}

const getExamStatusTagType = (status) => {
  const map = { '未开始': 'info', '进行中': 'success', '已完成': 'warning', '待评分': 'warning' }
  return map[status] || 'info'
}

const viewExamDetails = (exam) => {
  ElMessage.info('查看考试详情: ' + exam.title)
}

const startExamEvaluation = (exam) => {
  currentExam.value = exam
  currentMode.value = 'exam'
  examTab.value = 'uploads'
  ElMessage.success('已选择考试: ' + exam.title)
}

const createExam = () => {
  if (!newExam.title) {
    ElMessage.warning('请输入考试名称')
    return
  }

  examList.value.push({
    id: Date.now(),
    ...JSON.parse(JSON.stringify(newExam)),
    status: 'pending'
  })

  showCreateExamDialog.value = false
  ElMessage.success('考试创建成功')
}

const addStep = () => {
  newExam.steps.push({ name: '', tool: '', score: 10 })
}

const removeStep = (index) => {
  newExam.steps.splice(index, 1)
}

// 学生管理方法
const addStudent = () => {
  if (!newStudent.name || !newStudent.id) {
    ElMessage.warning('请输入学生信息')
    return
  }

  students.value.push({
    ...JSON.parse(JSON.stringify(newStudent)),
    status: 'offline',
    examStatus: '未开始'
  })

  showAddStudentDialog.value = false
  newStudent.name = ''
  newStudent.id = ''
  ElMessage.success('学生添加成功')
}

const viewStudentExam = (student) => {
  currentExam.value = examList.value[0]
  currentMode.value = 'exam'
  examTab.value = 'uploads'
  ElMessage.info('查看学生: ' + student.name + ' 的考试')
}

const viewStudentDetail = (student) => {
  ElMessage.info('查看学生详情: ' + student.name)
}

// 任务管理方法
const getTaskStatusType = (status) => {
  const map = { draft: 'info', published: 'success', closed: 'danger' }
  return map[status] || 'info'
}

const editTask = async (task) => {
  try {
    const { value } = await ElMessageBox.prompt('请输入任务名称', '编辑任务', {
      inputValue: task.name,
      confirmButtonText: '保存',
      cancelButtonText: '取消'
    })
    if (!value || !value.trim()) { ElMessage.warning('任务名称不能为空'); return }
    const res = await apiService.put(`/api/tasks/${task.id}`, { name: value.trim() })
    const data = res?.data || res || {}
    Object.assign(task, data)
    ElMessage.success('任务已更新')
  } catch (e) {
    if (e === 'cancel' || e?.action === 'cancel') {return}
    console.error('[VisionAnalysis] 编辑任务失败:', e)
    ElMessage.error('编辑任务失败')
  }
}

const publishTask = async (task) => {
  try {
    const res = await apiService.put(`/api/tasks/${task.id}`, { status: 'published' })
    const data = res?.data || res || {}
    Object.assign(task, data)
    ElMessage.success('任务已发布')
  } catch (e) {
    console.error('[VisionAnalysis] 发布任务失败:', e)
    ElMessage.error('发布任务失败')
  }
}

const deleteTask = async (task) => {
  try {
    await ElMessageBox.confirm(`确定删除任务 "${task.name}" 吗？`, '提示', {
      type: 'warning',
      confirmButtonText: '删除',
      cancelButtonText: '取消'
    })
  } catch (e) {
    return
  }
  try {
    await apiService.delete(`/api/tasks/${task.id}`)
    const idx = taskList.value.findIndex(t => t.id === task.id)
    if (idx >= 0) {taskList.value.splice(idx, 1)}
    ElMessage.success('任务已删除')
  } catch (e) {
    console.error('[VisionAnalysis] 删除任务失败:', e)
    ElMessage.error('删除任务失败')
  }
}

const createTask = async () => {
  if (!newTask.name.trim()) {ElMessage.warning('任务名称不能为空'); return}
  try {
    const res = await apiService.post('/api/tasks', {
      name: newTask.name.trim(),
      description: newTask.description.trim(),
      type: newTask.type,
      deadline: newTask.deadline,
      status: 'draft'
    })
    const task = res?.data || res
    if (task && task.id) {taskList.value.unshift(task)}
    showCreateTaskDialog.value = false
    Object.assign(newTask, { name: '', description: '', type: '实操', deadline: '' })
    ElMessage.success('任务已创建')
  } catch (e) {
    console.error('[VisionAnalysis] 创建任务失败:', e)
    ElMessage.error('创建任务失败')
  }
}

const createTraining = async () => {
  if (!newTraining.name.trim()) {ElMessage.warning('实训名称不能为空'); return}
  try {
    const res = await apiService.post('/api/trainings', {
      name: newTraining.name.trim(),
      taskId: newTraining.taskId || null,
      studentCount: newTraining.studentCount,
      progress: 0
    })
    const training = res?.data || res
    if (training && training.id) {trainingList.value.unshift(training)}
    showCreateTrainingDialog.value = false
    Object.assign(newTraining, { name: '', taskId: null, studentCount: 0 })
    ElMessage.success('实训已创建')
  } catch (e) {
    console.error('[VisionAnalysis] 创建实训失败:', e)
    ElMessage.error('创建实训失败')
  }
}

// 实训管理方法
const getTrainingStatusType = (status) => {
  const map = { pending: 'info', ongoing: 'success', completed: 'danger' }
  return map[status] || 'info'
}

const getProgressStatus = (progress) => {
  if (progress >= 100) {return 'success'}
  if (progress > 50) {return 'warning'}
  return undefined
}

const viewTraining = (training) => {
  const info = [
    `名称：${training.name}`,
    `状态：${training.status}`,
    `进度：${training.progress ?? 0}%`,
    training.studentName ? `学生：${training.studentName}` : '',
    training.createdAt ? `创建时间：${training.createdAt}` : ''
  ].filter(Boolean).join('\n')
  ElMessageBox.alert(info, '实训详情', { confirmButtonText: '关闭' })
}

const startTraining = async (training) => {
  try {
    const res = await apiService.put(`/api/trainings/${training.id}`, { status: 'ongoing' })
    const data = res?.data || res || {}
    Object.assign(training, data)
    ElMessage.success('实训已开始')
  } catch (e) {
    console.error('[VisionAnalysis] 开始实训失败:', e)
    ElMessage.error('开始实训失败')
  }
}

// 视频上传方法
const handleFileDrop = (e) => {
  const file = e.dataTransfer.files[0]
  if (file && file.type.startsWith('video/')) {
    uploadVideo(file)
  }
}

const handleFileSelect = (e) => {
  const file = e.target.files[0]
  if (file) {
    uploadVideo(file)
  }
}

const uploadVideo = (file) => {
  const video = {
    id: Date.now(),
    name: file.name,
    url: URL.createObjectURL(file),
    student: '待分配',
    uploadTime: new Date().toLocaleString(),
    status: '待评判'
  }
  uploadedVideos.value.unshift(video)
  ElMessage.success('视频上传成功')
}

const getUploadStatusType = (status) => {
  const map = { '待评判': 'warning', '已评分': 'success' }
  return map[status] || 'info'
}

const evaluateVideo = async (video) => {
  ElMessage.info('开始评判视频: ' + video.name)
  const prevStatus = video.status
  // 标记为评判中
  video.status = '评判中'
  try {
    const res = await apiService.post('/api/exams/evaluate', {
      videoId: video.id,
      videoName: video.name,
      student: video.student,
      exam: currentExam.value?.title || '考试',
      examId: currentExam.value?.id,
      totalScore: 100
    })

    const data = res?.data || res || {}
    const score = typeof data.score === 'number' ? data.score : null
    if (score === null) {
      throw new Error('未返回有效分数')
    }

    video.status = '已评分'
    examResults.value.unshift({
      student: video.student,
      exam: currentExam.value?.title || '考试',
      submitTime: video.uploadTime,
      score,
      totalScore: data.totalScore || 100,
      status: 'graded',
      feedback: data.feedback || '',
      stepResults: Array.isArray(data.stepResults) ? data.stepResults : []
    })
    ElMessage.success('评判完成，得分: ' + score + '分')
  } catch (e) {
    // AI 评分服务不可用，恢复原状态
    video.status = prevStatus
    console.error('[VisionAnalysis] AI 评分失败:', e)
    ElMessage.error('AI 评分服务不可用')
  }
}

const handlePreviewVideo = (video) => {
  showVideoPreviewDialog.value = true
  nextTick(() => {
    if (previewVideo.value) {
      previewVideo.value.src = video.url
    }
  })
}

// 评分结果方法
const viewResultDetail = (result) => {
  // 优先使用后端返回的实际步骤评分结果；后端未返回时按总分比例折算（不再随机生成）
  let stepResults = Array.isArray(result.stepResults) && result.stepResults.length > 0
    ? result.stepResults
    : null

  if (!stepResults) {
    const ratio = result.totalScore ? (result.score / result.totalScore) : 0
    stepResults = currentExam.value?.steps.map(s => ({
      name: s.name,
      score: Math.floor(s.score * ratio),
      passed: s.score * ratio >= s.score * 0.6
    })) || []
  }

  selectedResult.value = {
    ...result,
    stepResults
  }
  showResultDetailDialog.value = true
}

const exportResult = async (result) => {
  try {
    // 构造评分报告内容
    const lines = []
    lines.push('考试评分报告')
    lines.push('==============================')
    lines.push(`学生: ${result.student || '-'}`)
    lines.push(`考试: ${result.exam || '-'}`)
    lines.push(`提交时间: ${result.submitTime || '-'}`)
    lines.push(`得分: ${result.score ?? '-'} / ${result.totalScore ?? 100}`)
    lines.push(`状态: ${result.status || '-'}`)
    if (result.feedback) {
      lines.push(`评语: ${result.feedback}`)
    }
    if (Array.isArray(result.stepResults) && result.stepResults.length > 0) {
      lines.push('')
      lines.push('步骤评分:')
      result.stepResults.forEach((s, i) => {
        lines.push(`  ${i + 1}. ${s.name || '-'}: ${s.score ?? '-'}分 (${s.passed ? '通过' : '未通过'})`)
      })
    }
    const content = lines.join('\n')
    const fileName = `评分报告_${result.student || 'student'}.txt`

    const isTauri = !!window.__TAURI__
    if (isTauri) {
      // Tauri 环境：使用原生保存对话框 + writeTextFile 实现实际文件导出
      const { save } = await import('@tauri-apps/plugin-dialog')
      const { writeTextFile } = await import('@tauri-apps/plugin-fs')
      const filePath = await save({
        title: '导出评分报告',
        defaultPath: fileName,
        filters: [{ name: '文本文件', extensions: ['txt'] }]
      })
      if (!filePath) {return}
      await writeTextFile(filePath, content)
      ElMessage.success('评分报告已导出')
    } else {
      // Web 环境：通过浏览器下载实现文件导出
      const blob = new Blob([content], { type: 'text/plain;charset=utf-8' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = fileName
      a.click()
      URL.revokeObjectURL(url)
      ElMessage.success('评分报告已导出')
    }
  } catch (e) {
    console.error('[VisionAnalysis] 导出评分报告失败:', e)
    ElMessage.error('导出失败: ' + (e?.message || e))
  }
}

// 窗口控制
const handleMinimize = () => {
  emit('close')
}

const handleClose = () => {
  if (isDetecting.value || isExamRunning.value) {
    ElMessageBox.confirm('检测正在进行中，确定要关闭吗？', '提示', {
      confirmButtonText: '确定',
      cancelButtonText: '取消',
      type: 'warning'
    }).then(() => {
      stopDetection()
      emit('close')
    })
  } else {
    emit('close')
  }
}

// 监听外部摄像头流变化
watch(() => props.externalCameraStream, async (newStream) => {
  if (newStream && sourceType.value === 'camera') {
    cameraStream.value = newStream
    usingExternalCamera.value = true
    console.log('[VisionAnalysis] 外部摄像头流已更新')
    await bindCameraStream(newStream)
  }
})

// 组件挂载时，如果有外部流，自动使用
onMounted(async () => {
  // 初始化画布
  nextTick(() => {
    initCanvas()
  })

  window.addEventListener('resize', handleResize);

  // 加载姿态规则
  visionStore.loadPoseRules()

  // 预加载 YOLO 模型（后台静默加载）
  visionStore.preloadYoloModel().then(loaded => {
    if (loaded) {
      console.log('[VisionAnalysis] YOLO 模型预加载完成:', visionStore.detectionMode)
    } else {
      console.warn('[VisionAnalysis] YOLO 模型预加载失败，将在检测时使用降级模式')
    }
  }).catch(err => {
    console.warn('[VisionAnalysis] YOLO 模型预加载异常:', err)
  })

  // 自动初始化 COCO 数据集
  initCocoDataset().catch(e => {
    console.warn('[VisionAnalysis] COCO 自动初始化失败:', e.message || e)
  })

  // 如果有外部传入的摄像头，自动使用它
  if (props.externalCameraStream) {
    await nextTick()
    try {
      await selectSource('camera')
    } catch (e) {
      console.warn('[VisionAnalysis] 自动连接外部摄像头失败:', e)
    }
  }
  // 注意：不再在 onMounted 中自动调用 selectSource('camera')
  // 让用户手动点击按钮选择输入源，避免静默失败导致困惑

  // 从后端加载教学数据（考试/学生/任务/实训/成绩），失败时保留空列表
  await loadTeachingData()
})

/**
 * 从后端加载考试、学生、任务、实训、成绩数据
 * 后端不可用时各列表保持为空，不注入任何模拟数据
 */
async function loadTeachingData() {
  const tasks = [
    { url: '/api/exams', target: examList },
    { url: '/api/students', target: students },
    { url: '/api/tasks', target: taskList, optional: true },
    { url: '/api/trainings', target: trainingList },
    { url: '/api/exam-results', target: examResults }
  ]

  await Promise.all(tasks.map(async ({ url, target, optional }) => {
    try {
      const data = await apiService.get(url)
      if (Array.isArray(data)) {
        target.value = data
      }
    } catch (e) {
      if (!optional) {
        console.debug(`[VisionAnalysis] 加载 ${url} 失败，列表保持为空`)
      }
    }
  }))
}

onUnmounted(() => {
  stopDetection()
  stopCameraCanvasRender()
  imageCanvasActive.value = false

  if (examTimer) {
    clearInterval(examTimer)
  }
  if (debugTimer) {
    clearInterval(debugTimer)
    debugTimer = null
  }

  // 停止摄像头流
  if (cameraStream.value) {
    cameraStream.value.getTracks().forEach(t => t.stop())
  }

  // 移除窗口大小变化监听器
  window.removeEventListener('resize', handleResize);
})
</script>

<style lang="scss" scoped>
.vision-analysis-window {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: var(--oem-app-bg, #05070C);
  z-index: 1000;
  display: flex;
  flex-direction: column;
}

// 顶部栏
.top-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 15px 20px;
  background: var(--oem-border, #1B2432);
  border-bottom: 1px solid var(--oem-border, #1B2432);

  .title-section {
    .main-title {
      font-size: 20px;
      font-weight: 600;
      color: #FFFFFF;
      margin: 0;
    }

    .subtitle {
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }

  .mode-tabs {
    display: flex;
    gap: 5px;

    .mode-tab {
      display: flex;
      align-items: center;
      gap: 6px;
      padding: 8px 16px;
      background: transparent;
      border: 1px solid transparent;
      border-radius: 20px;
      color: var(--oem-text-dim, #7D8DA1);
      cursor: pointer;
      transition: all 0.3s;

      &:hover {
        background: rgba(6, 182, 212, 0.1);
        color: #06B6D4;
      }

      &.active {
        background: rgba(6, 182, 212, 0.2);
        border-color: #06B6D4;
        color: #06B6D4;
      }

      .mode-icon {
        font-size: 16px;
      }

      .mode-label {
        font-size: 14px;
      }
    }
  }

  .top-actions {
    display: flex;
    gap: 10px;

    .action-btn {
      width: 32px;
      height: 32px;
      display: flex;
      align-items: center;
      justify-content: center;
      background: transparent;
      border: 1px solid var(--oem-border, #1B2432);
      border-radius: 6px;
      color: var(--oem-text-dim, #7D8DA1);
      cursor: pointer;
      transition: all 0.3s;

      &:hover {
        background: rgba(255, 255, 255, 0.1);
        color: #FFFFFF;
      }

      &.close-btn:hover {
        background: #F56C6C;
        border-color: #F56C6C;
        color: #FFFFFF;
      }
    }
  }
}

// 主内容
.main-content {
  flex: 1;
  display: flex;
  overflow: hidden;
}

// 视频区
.video-section {
  flex: 1;
  display: flex;
  flex-direction: column;
  padding: 20px;

  .video-container {
    flex: 1;
    position: relative;
    background: #000;
    border-radius: 12px;
    overflow: hidden;
    min-height: 400px;
    display: flex;
    align-items: center;
    justify-content: center;

    .source-image {
      width: 100% !important;
      height: 100% !important;
      object-fit: contain;
      z-index: 1;
      position: relative;
      background: transparent;
      filter: brightness(1); // WebView2 渲染修复
      -webkit-filter: brightness(1);
    }

    .source-video {
      width: 100% !important;
      height: 100% !important;
      object-fit: contain;
      z-index: 1;
      position: relative;
      background: transparent;
    }

    // 摄像头/视频 canvas 渲染层（初始 z-index 低于 video，验证成功后提升）
    .camera-canvas {
      width: 100% !important;
      height: 100% !important;
      object-fit: contain;
      z-index: 0; // 初始在 video 之下，验证成功后通过 JS 提升到 3
      position: absolute;
      top: 0;
      left: 0;
      background: transparent;
      filter: brightness(1); // 强制软件渲染
    }

    // 图片 canvas 渲染层
    .image-canvas {
      width: 100% !important;
      height: 100% !important;
      z-index: 1;
      position: absolute;
      top: 0;
      left: 0;
      background: transparent;
      filter: brightness(1);
    }

    // WebView2 关键修复：filter:brightness(1) 强制浏览器使用软件渲染管线
    // 而不是 GPU 合成，从而绕过 MediaStream 视频不渲染的 bug
    // 注意：不要同时使用 transform:translateZ(0)，会创建 GPU 层与 filter 冲突
    .source-video {
      min-width: 320px;
      min-height: 240px;
      flex-shrink: 0;
      filter: brightness(1);
      -webkit-filter: brightness(1);
      backface-visibility: hidden;
      -webkit-backface-visibility: hidden;
    }

    .detection-overlay {
      position: absolute;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      pointer-events: none;
      z-index: 2;
    }

    .video-placeholder {
      width: 100%;
      height: 100%;
      display: flex;
      align-items: center;
      justify-content: center;

      .placeholder-content {
        text-align: center;
        color: var(--oem-text-dim, #7D8DA1);

        .placeholder-icon {
          font-size: 64px;
          display: block;
          margin-bottom: 20px;
        }

        p {
          font-size: 16px;
        }
      }
    }

    .focus-indicator {
      position: absolute;
      top: 20px;
      left: 20px;
      background: rgba(0, 0, 0, 0.7);
      padding: 10px 15px;
      border-radius: 8px;

      .focus-label {
        font-size: 12px;
        color: var(--oem-text-dim, #7D8DA1);
        margin-bottom: 5px;
      }

      .focus-bar {
        width: 100px;
        height: 6px;
        background: var(--oem-border, #1B2432);
        border-radius: 3px;
        overflow: hidden;

        .focus-fill {
          height: 100%;
          transition: width 0.3s, background 0.3s;
        }
      }

      .focus-value {
        font-size: 14px;
        font-weight: 600;
        margin-top: 5px;
      }
    }

    .exam-overlay {
      position: absolute;
      top: 20px;
      right: 20px;

      .exam-timer {
        display: flex;
        align-items: center;
        gap: 8px;
        background: rgba(0, 0, 0, 0.7);
        padding: 10px 15px;
        border-radius: 8px;
        color: #FFFFFF;
        font-weight: 600;
        font-size: 18px;
      }

      .exam-step-info {
        margin-top: 10px;
        background: rgba(6, 182, 212, 0.9);
        padding: 10px 15px;
        border-radius: 8px;
        text-align: center;

        .step-name {
          font-size: 14px;
          color: #FFFFFF;
        }

        .step-score {
          font-size: 20px;
          font-weight: 700;
          color: #FFFFFF;
        }
      }
    }
  }

  .video-controls {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 15px;
    padding: 15px;
    background: var(--oem-border, #1B2432);
    border-radius: 12px;

    .source-selector {
      display: flex;
      gap: 10px;

      .source-btn {
        padding: 8px 16px;
        background: transparent;
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 20px;
        color: var(--oem-text-dim, #7D8DA1);
        cursor: pointer;
        transition: all 0.3s;

        &:hover {
          border-color: #06B6D4;
          color: #06B6D4;
        }

        &.active {
          background: rgba(6, 182, 212, 0.2);
          border-color: #06B6D4;
          color: #06B6D4;
        }
      }
    }

    .control-actions {
      display: flex;
      gap: 10px;
      align-items: center;

      .model-status {
        display: flex;
        align-items: center;
        gap: 6px;
        font-size: 11px;
        color: var(--oem-text-dim, #7D8DA1);
        padding: 4px 10px;
        border-radius: 12px;
        background: rgba(255,255,255,0.05);

        &.ready { color: #67C23A; }
        &.loading { color: #E6A23C; }
        &.error { color: #F56C6C; }

        .status-dot {
          width: 8px;
          height: 8px;
          border-radius: 50%;
          display: inline-block;

          &.ready { background: #67C23A; }
          &.loading { background: #E6A23C; animation: pulse 1s infinite; }
          &.error { background: #F56C6C; }
          &.idle { background: var(--oem-text-dim, #7D8DA1); }
        }
      }

      .control-btn {
        padding: 8px 20px;
        border-radius: 20px;
        border: none;
        font-size: 14px;
        cursor: pointer;
        transition: all 0.3s;

        &.primary {
          background: #06B6D4;
          color: #FFFFFF;

          &:hover {
            background: #0891B2;
          }
        }

        &.danger {
          background: #F56C6C;
          color: #FFFFFF;

          &:hover {
            background: #E64545;
          }
        }
      }
    }
  }
}

// 控制面板
.control-panel {
  width: 450px;
  background: var(--oem-panel-bg-2, #0E1522);
  border-left: 1px solid var(--oem-border, #1B2432);
  overflow-y: auto;

  .panel-section {
    padding: 20px;
  }

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 15px;

    h3 {
      font-size: 14px;
      font-weight: 600;
      color: var(--oem-text, #D6DFE9);
      margin: 0;
    }
  }
}

// 配置组
.config-group {
  margin-bottom: 20px;

  .config-label {
    display: block;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
    margin-bottom: 8px;
  }

  .checkbox-group {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;

    .checkbox-item {
      display: flex;
      align-items: center;
      gap: 6px;
      font-size: 13px;
      color: var(--oem-text, #D6DFE9);
      cursor: pointer;

      input {
        accent-color: #06B6D4;
      }
    }
  }

  .slider {
    width: 100%;
    accent-color: #06B6D4;
  }
}

// 检测结果
.detection-results {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;

  .detection-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    background: rgba(6, 182, 212, 0.1);
    border-radius: 15px;
    font-size: 12px;

    .det-class {
      color: #06B6D4;
    }

    .det-confidence {
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

.empty-results {
  padding: 30px;
  text-align: center;
  color: var(--oem-text-dim, #7D8DA1);
}

// 专注度分析
.focus-analysis {
  margin-top: 20px;

  .focus-chart {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    height: 60px;
    margin-bottom: 10px;

    .focus-bar-item {
      flex: 1;
      background: #67C23A;
      border-radius: 2px;
      transition: height 0.3s;

      &.low {
        background: #F56C6C;
      }
    }
  }

  .focus-summary {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--oem-text-dim, #7D8DA1);
  }
}

// 考试标签页
.exam-tabs {
  height: 100%;

  :deep(.el-tabs__header) {
    margin-bottom: 10px;
  }

  :deep(.el-tabs__nav-wrap) {
    padding: 0 10px;
  }

  :deep(.el-tabs__nav) {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
  }

  :deep(.el-tabs__item) {
    padding: 0 8px !important;
    font-size: 11px !important;
    height: 28px !important;
    line-height: 28px !important;
    min-width: auto !important;
  }

  :deep(.el-tabs__content) {
    overflow: auto;
    max-height: calc(100vh - 250px);
  }
}

// 考试列表
.exam-list {
  .exam-item {
    padding: 15px;
    background: rgba(255, 255, 255, 0.05);
    border-radius: 8px;
    margin-bottom: 10px;

    .exam-info {
      h4 {
        margin: 0 0 8px;
        color: #FFFFFF;
      }

      p {
        margin: 4px 0;
        font-size: 11px;
        line-height: 1.35;
        color: var(--oem-text-dim, #7D8DA1);
      }

      .exam-deadline {
        color: #E6A23C;
      }
    }

    .exam-actions {
      display: flex;
      align-items: center;
      gap: 10px;
      margin-top: 10px;

      .exam-btn {
        padding: 5px 12px;
        background: transparent;
        border: 1px solid var(--oem-border, #1B2432);
        border-radius: 4px;
        color: var(--oem-text-dim, #7D8DA1);
        font-size: 12px;
        cursor: pointer;

        &:hover {
          border-color: #06B6D4;
          color: #06B6D4;
        }

        &.primary {
          background: #06B6D4;
          border-color: #06B6D4;
          color: #FFFFFF;

          &:hover {
            background: #0891B2;
          }
        }
      }
    }
  }

  .add-exam-btn {
    width: 100%;
    padding: 12px;
    background: transparent;
    border: 1px dashed var(--oem-border, #1B2432);
    border-radius: 8px;
    color: var(--oem-text-dim, #7D8DA1);
    cursor: pointer;

    &:hover {
      border-color: #06B6D4;
      color: #06B6D4;
    }
  }
}

// 学生面板
.students-panel,
.uploads-panel,
.results-panel {
  .panel-toolbar {
    display: flex;
    gap: 10px;
    margin-bottom: 15px;
  }
}

.student-list,
.task-list,
.training-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.student-card,
.task-card,
.training-card {
  padding: 12px;
  background: rgba(255, 255, 255, 0.05);
  border-radius: 8px;

  .student-avatar {
    width: 40px;
    height: 40px;
    background: #06B6D4;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: #FFFFFF;
    font-weight: 600;
  }

  .student-info,
  .task-header,
  .training-header {
    h4 {
      margin: 0 0 5px;
      color: #FFFFFF;
    }

    p {
      margin: 4px 0;
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }

  .student-actions,
  .task-actions,
  .training-actions {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
}

.task-desc {
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  margin: 8px 0;
}

.task-meta,
.training-stats {
  display: flex;
  gap: 15px;
  font-size: 12px;
  color: var(--oem-text-dim, #7D8DA1);
  margin-bottom: 10px;
}

// 视频上传
.upload-dropzone {
  padding: 30px;
  border: 2px dashed var(--oem-border, #1B2432);
  border-radius: 12px;
  text-align: center;
  margin-bottom: 20px;

  .upload-icon {
    font-size: 48px;
    display: block;
    margin-bottom: 10px;
  }

  p {
    margin: 5px 0;
    color: var(--oem-text-dim, #7D8DA1);
  }

  .upload-hint {
    font-size: 12px;
  }
}

.upload-list {
  .upload-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px;
    background: rgba(255, 255, 255, 0.05);
    border-radius: 8px;
    margin-bottom: 8px;

    .upload-name {
      color: #FFFFFF;
      font-size: 12px;
      line-height: 1.3;
    }

    .upload-meta {
      display: block;
      font-size: 10px;
      line-height: 1.3;
    }
  }
}

// 评分结果
.results-stats {
  display: flex;
  gap: 15px;
  margin-bottom: 20px;

  .stat-card {
    flex: 1;
    padding: 15px;
    background: rgba(255, 255, 255, 0.05);
    border-radius: 8px;
    text-align: center;

    .stat-value {
      display: block;
      font-size: 24px;
      font-weight: 600;
      color: #06B6D4;
    }

    .stat-label {
      font-size: 12px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

.score-value {
  font-weight: 600;

  &.high { color: #67C23A; }
  &.mid { color: #E6A23C; }
  &.low { color: #F56C6C; }
}

// 通用按钮
.small-btn {
  padding: 4px 10px;
  background: transparent;
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 4px;
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 11px;
  cursor: pointer;

  &:hover {
    border-color: #06B6D4;
    color: #06B6D4;
  }
}

::v-deep(.el-table th),
::v-deep(.el-table td) {
  font-size: 12px;
  line-height: 1.3;
}

::v-deep(.el-table .cell) {
  font-size: 12px;
  line-height: 1.3;
}

::v-deep(.el-tabs__item) {
  font-size: 12px;
}

// 评分详情
.result-detail {
  .result-header {
    display: flex;
    justify-content: space-between;
    align-items: center;

    h3 {
      margin: 0;
      color: #FFFFFF;
    }

    .result-score {
      .score-num {
        font-size: 32px;
        font-weight: 700;
        color: #67C23A;
      }

      .score-total {
        font-size: 16px;
        color: var(--oem-text-dim, #7D8DA1);
      }
    }
  }

  .step-results {
    margin-top: 20px;

    h4 {
      margin-bottom: 10px;
      color: var(--oem-text, #D6DFE9);
    }

    .step-result {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 10px;
      background: rgba(255, 255, 255, 0.05);
      border-radius: 6px;
      margin-bottom: 8px;

      .step-num {
        width: 24px;
        height: 24px;
        background: rgba(6, 182, 212, 0.2);
        border-radius: 50%;
        display: flex;
        align-items: center;
        justify-content: center;
        font-size: 12px;
        color: #06B6D4;
      }

      .step-name {
        flex: 1;
        color: var(--oem-text, #D6DFE9);
      }

      .step-score {
        color: #06B6D4;
        font-weight: 600;
      }
    }
  }

  .result-feedback {
    margin-top: 20px;

    h4 {
      margin-bottom: 10px;
      color: var(--oem-text, #D6DFE9);
    }

    p {
      padding: 12px;
      background: rgba(255, 255, 255, 0.05);
      border-radius: 6px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

// 步骤编辑
.steps-editor {
  .step-row {
    display: flex;
    gap: 10px;
    margin-bottom: 10px;
    align-items: center;
  }
}

// Element Plus 覆盖
::v-deep(.el-tabs__header) {
  margin: 0;
}

::v-deep(.el-tabs__nav-wrap::after) {
  background: var(--oem-border, #1B2432);
}

::v-deep(.el-tabs__item) {
  color: var(--oem-text-dim, #7D8DA1);
  font-size: 13px;

  &.is-active {
    color: #06B6D4;
  }
}

::v-deep(.el-tabs__active-bar) {
  background: #06B6D4;
}

::v-deep(.el-table) {
  --el-table-bg-color: transparent;
  --el-table-tr-bg-color: transparent;
  --el-table-header-bg-color: var(--oem-border, #1B2432);
  --el-table-border-color: var(--oem-border, #1B2432);
  --el-table-text-color: var(--oem-text, #D6DFE9);
}

::v-deep(.el-dialog) {
  --el-dialog-bg-color: var(--oem-border, #1B2432);
}

::v-deep(.el-input__wrapper) {
  background: var(--oem-app-bg, #05070C);
}

.preview-video {
  width: 100%;
  border-radius: 8px;
}

// 🔥 火焰检测报警样式
.alarm-content {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  padding: 20px;

  .alarm-icon {
    font-size: 64px;
    margin-bottom: 16px;
  }

  .alarm-info {
    margin-bottom: 16px;

    h2 {
      margin: 0 0 8px;
      color: #F56C6C;
    }

    p {
      margin: 4px 0;
      color: var(--oem-text-dim, #7D8DA1);
    }

    .alarm-time {
      font-size: 12px;
      color: #A0AEC0;
    }
  }
}

.alarm-history {
  max-height: 150px;
  overflow-y: auto;

  .alarm-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    background: var(--oem-panel-bg-2, #0E1522);
    border-radius: 4px;
    margin-bottom: 4px;

    .alarm-icon {
      font-size: 16px;
    }

    .alarm-type {
      flex: 1;
      font-size: 12px;
      color: var(--oem-text, #D6DFE9);
    }

    .alarm-time {
      font-size: 11px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

// 检测通知横幅
.detection-notification {
  position: absolute;
  top: 20px;
  left: 50%;
  transform: translateX(-50%);
  background: rgba(6, 182, 212, 0.9);
  color: #FFFFFF;
  padding: 10px 24px;
  border-radius: 24px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 14px;
  font-weight: 500;
  z-index: 10;
  box-shadow: 0 4px 16px rgba(6, 182, 212, 0.4);
  white-space: nowrap;
  max-width: 90%;
  overflow: hidden;
  text-overflow: ellipsis;

  .notification-icon {
    font-size: 16px;
    flex-shrink: 0;
  }

  .notification-text {
    overflow: hidden;
    text-overflow: ellipsis;
  }
}

// 通知横幅过渡动画
.notification-fade-enter-active {
  transition: all 0.3s ease-out;
}
.notification-fade-leave-active {
  transition: all 0.4s ease-in;
}
.notification-fade-enter-from {
  opacity: 0;
  transform: translateX(-50%) translateY(-20px);
}
.notification-fade-leave-to {
  opacity: 0;
  transform: translateX(-50%) translateY(-10px);
}

// 检测记录区域
.detection-log-section {
  margin-top: 16px;

  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 10px;
  }

  .clear-log-btn {
    padding: 2px 10px;
    background: transparent;
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 10px;
    color: var(--oem-text-dim, #7D8DA1);
    font-size: 11px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      border-color: #F56C6C;
      color: #F56C6C;
    }
  }

  .detection-log {
    max-height: 200px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;

    .log-item {
      display: flex;
      align-items: center;
      gap: 8px;
      padding: 6px 10px;
      background: rgba(255, 255, 255, 0.03);
      border-radius: 6px;
      font-size: 12px;

      .log-time {
        color: var(--oem-text-dim, #7D8DA1);
        font-family: monospace;
        font-size: 11px;
        flex-shrink: 0;
      }

      .log-objects {
        color: var(--oem-text, #D6DFE9);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }
    }
  }
}

// 语音播报开关按钮
.detection-toggles {
  display: flex;
  gap: 6px;

  .toggle-btn {
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--oem-border, #1B2432);
    border-radius: 8px;
    font-size: 16px;
    cursor: pointer;
    transition: all 0.2s;

    &:hover {
      background: rgba(6, 182, 212, 0.1);
      border-color: #06B6D4;
    }

    &.active {
      background: rgba(6, 182, 212, 0.2);
      border-color: #06B6D4;
    }

    &:not(.active) {
      opacity: 0.5;
    }
  }
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.3; }
}

/* 🧍 姿态分析样式 */
.pose-skeleton-container {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  z-index: 5;
}

.pose-skeleton-container canvas {
  width: 100%;
  height: 100%;
  display: block;
}

.pose-status-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  margin-top: 8px;
}

.pose-status-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px 10px;
  background: rgba(6, 182, 212, 0.08);
  border: 1px solid rgba(6, 182, 212, 0.2);
  border-radius: 6px;
}

.pose-status-item .status-label {
  font-size: 11px;
  color: #94a3b8;
}

.pose-status-item .status-value {
  font-size: 18px;
  font-weight: 700;
  color: #06B6D4;
}

.pose-status-item .status-value.low {
  color: #ef4444;
}

.pose-status-item .status-value.warn {
  color: #f59e0b;
}

.pose-rule-results {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 8px;
}

.rule-result-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 6px;
  background: rgba(100, 116, 139, 0.1);
  border: 1px solid rgba(100, 116, 139, 0.2);
  transition: all 0.2s;
}

.rule-result-item.matched {
  background: rgba(34, 197, 94, 0.15);
  border-color: rgba(34, 197, 94, 0.4);
}

.rule-result-item.disabled {
  opacity: 0.4;
}

.rule-result-icon {
  font-size: 16px;
  font-weight: 700;
  width: 20px;
  text-align: center;
}

.rule-result-item.matched .rule-result-icon {
  color: #22c55e;
}

.rule-result-name {
  flex: 1;
  font-size: 13px;
  color: #e2e8f0;
}

.rule-result-score {
  font-size: 13px;
  font-weight: 600;
  color: #94a3b8;
  min-width: 40px;
  text-align: right;
}

.rule-result-item.matched .rule-result-score {
  color: #22c55e;
}

.pose-alert {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 14px;
  margin-top: 10px;
  background: linear-gradient(135deg, rgba(239, 68, 68, 0.15), rgba(245, 158, 11, 0.1));
  border: 1px solid rgba(239, 68, 68, 0.4);
  border-radius: 8px;
  animation: pulse 2s ease-in-out infinite;
}

.pose-alert .alert-icon {
  font-size: 18px;
}

.pose-alert .alert-text {
  font-size: 13px;
  font-weight: 600;
  color: #fca5a5;
}

.config-hint {
  font-size: 12px;
  color: #64748b;
  margin: 4px 0 8px;
  line-height: 1.5;
}

// SOP面板样式
.sop-panel {
  padding: 10px;

  .sop-sub-tabs {
    margin-top: 15px;
  }

  .empty-sop-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 60px 20px;
    color: var(--oem-text-dim, #7D8DA1);
    text-align: center;

    p {
      margin-bottom: 15px;
      font-size: 14px;
    }
  }

  .sop-results-panel {
    padding: 10px;

    .empty-results {
      text-align: center;
      padding: 40px;
      color: var(--oem-text-dim, #7D8DA1);
    }
  }
}

:deep(.sop-management) {
  padding: 0;
}

:deep(.sop-execution-panel) {
  box-shadow: none;
  padding: 10px;
}
</style>
