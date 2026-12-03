<template>
  <div class="exam-management-panel">
    <div class="panel-header">
      <el-button
        type="primary"
        size="small"
        @click="showCreateExamDialog = true"
      >
        新建考试
      </el-button>
    </div>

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
        </div>
      </el-tab-pane>

      <!-- 学生管理 -->
      <el-tab-pane
        label=" 学生管理"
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
            class="students-table"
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
        label=" 视频管理"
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
              @click="openFilePicker"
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
                <span class="upload-meta">
                  {{ video.student }} | {{ video.uploadTime }}
                  <template v-if="video.size"> | {{ video.size }}</template>
                </span>
                <el-progress
                  v-if="video.status === '上传中'"
                  :percentage="video.progress || 0"
                  :stroke-width="4"
                  :show-text="false"
                />
                <span
                  v-if="video.status === '上传失败' && video.errorMessage"
                  class="upload-error"
                >
                  {{ video.errorMessage }}
                </span>
              </div>
              <div class="upload-status">
                <el-tag
                  size="small"
                  :type="getUploadStatusType(video.status)"
                >
                  {{ video.status }}
                </el-tag>
                <span
                  v-if="video.status === '已完成' && video.score !== undefined"
                  class="upload-score"
                >
                  {{ video.score }} 分
                </span>
                <button
                  class="small-btn"
                  :disabled="video.status === '上传中' || video.status === '上传失败'"
                  @click="evaluateVideo(video)"
                >
                  {{ video.status === '已完成' ? '重判' : '评判' }}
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
        <el-tabs
          v-model="sopTab"
          class="sop-tabs"
        >
          <!-- 考试管理（共享考试会话：登录开关/导入名单/开考收卷/实时统计） -->
          <el-tab-pane
            label="🎯 考试管理"
            name="exam-control"
          >
            <div class="exam-control-panel">
              <!-- 考试状态条 -->
              <div class="exam-control-status">
                <div class="exam-control-status-left">
                  <span class="exam-control-title">考试会话</span>
                  <el-tag
                    size="small"
                    :type="examManage && examManage.running ? 'success' : 'info'"
                  >
                    {{ examManage && examManage.running ? '进行中' : (examManage && examManage.loginAllowed ? '已放开登录' : '未开考') }}
                  </el-tag>
                  <span class="exam-control-sub">
                    {{ examManage && examManage.title ? examManage.title : '尚未创建考试' }}
                    <template v-if="examManage && examManage.subject">（{{ examManage.subject }}）</template>
                  </span>
                </div>
                <div class="exam-control-status-right">
                  <span class="exam-control-label">允许学生登录</span>
                  <el-switch
                    v-model="loginAllowedSwitch"
                    :disabled="!examManage || examManage.running"
                    :loading="settingsSaving"
                    @change="onLoginAllowedChange"
                  />
                  <el-button
                    v-if="examManage && examManage.running"
                    type="danger"
                    size="small"
                    :loading="stopLoading"
                    @click="stopExam"
                  >
                    收卷
                  </el-button>
                  <el-button
                    v-else
                    type="success"
                    size="small"
                    :disabled="!selectedSOP"
                    @click="openStartExamConfirm"
                  >
                    开考
                  </el-button>
                </div>
              </div>

              <!-- 考试设置 -->
              <div class="exam-control-section">
                <div class="section-header">
                  <span>考试设置</span>
                  <el-button
                    size="small"
                    :loading="settingsSaving"
                    @click="saveExamSettings"
                  >
                    保存设置
                  </el-button>
                </div>
                <div class="exam-settings-grid">
                  <el-form
                    label-width="80px"
                    size="small"
                    class="exam-settings-form"
                  >
                    <el-form-item label="考试名称">
                      <el-input
                        v-model="examSettingsForm.title"
                        placeholder="如：姿态识别期中考试"
                      />
                    </el-form-item>
                    <el-form-item label="考试科目">
                      <el-input
                        v-model="examSettingsForm.subject"
                        placeholder="如：体育实训"
                      />
                    </el-form-item>
                    <el-form-item label="时长(分钟)">
                      <el-input-number
                        v-model="examSettingsForm.durationMinutes"
                        :min="0"
                        :max="300"
                      />
                    </el-form-item>
                    <el-form-item label="人数上限">
                      <el-input-number
                        v-model="examSettingsForm.maxParticipants"
                        :min="0"
                        :max="200"
                      />
                      <span class="form-hint">0 = 不限</span>
                    </el-form-item>
                  </el-form>
                  <div class="exam-sop-block">
                    <span class="exam-control-label">下发 SOP</span>
                    <div
                      class="exam-sop-selected"
                      :class="{ empty: !selectedSOP }"
                    >
                      <template v-if="selectedSOP">
                        <span class="sop-name">{{ selectedSOP.name || selectedSOP.title || '未命名SOP' }}</span>
                        <span class="sop-steps">{{ (selectedSOP.steps || selectedSOP.events || []).length }} 个步骤</span>
                      </template>
                      <template v-else>
                        请先在「SOP管理」中选择要下发的 SOP
                      </template>
                    </div>
                  </div>
                </div>
              </div>

              <!-- 学生名单 -->
              <div class="exam-control-section">
                <div class="section-header">
                  <span>学生名单（{{ examManage ? examManage.enrolledCount : 0 }} 人）</span>
                  <span class="section-actions">
                    <el-button
                      size="small"
                      @click="openImportDialog"
                    >
                      批量导入
                    </el-button>
                    <el-button
                      v-if="examManage && examManage.enrolledCount > 0"
                      size="small"
                      type="danger"
                      plain
                      @click="clearEnrolledStudents"
                    >
                      清空
                    </el-button>
                  </span>
                </div>
                <el-table
                  :data="enrolledTable"
                  size="small"
                  class="students-table"
                  empty-text="尚未导入学生名单"
                >
                  <el-table-column
                    prop="studentNo"
                    label="学号"
                    width="100"
                  />
                  <el-table-column
                    prop="name"
                    label="姓名"
                    width="90"
                  />
                  <el-table-column
                    prop="gender"
                    label="性别"
                    width="60"
                  />
                  <el-table-column
                    prop="className"
                    label="班级"
                    width="100"
                  />
                  <el-table-column
                    prop="idCard"
                    label="身份证号"
                    min-width="170"
                  />
                </el-table>
              </div>

              <!-- 实时参与统计 -->
              <div class="exam-control-section">
                <div class="section-header">
                  <span>参与统计</span>
                  <el-button
                    size="small"
                    @click="loadExamManage"
                  >
                    刷新
                  </el-button>
                </div>
                <div class="results-stats exam-stats">
                  <div class="stat-card">
                    <span class="stat-value">{{ examStats ? examStats.loggedInCount : 0 }}</span>
                    <span class="stat-label">已登录</span>
                  </div>
                  <div class="stat-card">
                    <span class="stat-value">{{ examStats ? examStats.submittedCount : 0 }}</span>
                    <span class="stat-label">已提交</span>
                  </div>
                  <div class="stat-card">
                    <span class="stat-value">{{ examStats && examStats.maxParticipants > 0 ? examStats.maxParticipants : '不限' }}</span>
                    <span class="stat-label">人数上限</span>
                  </div>
                </div>
                <el-table
                  :data="participantsTable"
                  size="small"
                  class="students-table"
                  empty-text="暂无学生登录"
                >
                  <el-table-column
                    prop="studentNo"
                    label="学号"
                    width="100"
                  />
                  <el-table-column
                    prop="name"
                    label="姓名"
                    width="90"
                  />
                  <el-table-column
                    prop="className"
                    label="班级"
                    width="100"
                  />
                  <el-table-column
                    label="登录时间"
                    min-width="150"
                  >
                    <template #default="{ row }">
                      {{ formatTime(row.loggedInAt) }}
                    </template>
                  </el-table-column>
                  <el-table-column
                    label="状态"
                    width="90"
                  >
                    <template #default="{ row }">
                      <el-tag
                        size="small"
                        :type="row.submitted ? 'success' : 'warning'"
                      >
                        {{ row.submitted ? (row.score != null ? `已提交 ${row.score}分` : '已提交') : '考试中' }}
                      </el-tag>
                    </template>
                  </el-table-column>
                </el-table>
              </div>
            </div>

            <!-- 批量导入对话框 -->
            <el-dialog
              v-model="showImportDialog"
              title="批量导入学生名单"
              width="620px"
            >
              <p class="import-tip">
                支持两种方式：① 粘贴文本，每行一个学生（格式：学号，身份证号，姓名，性别，班级）；② 上传 CSV/TXT 文件（首行可为表头）。
              </p>
              <el-input
                v-model="importText"
                type="textarea"
                :rows="6"
                placeholder="例：&#10;2024001,110101200001010011,张三,男,实训1班&#10;2024002,110101200002020022,李四,女,实训1班"
              />
              <div class="import-actions">
                <input
                  ref="importFileInput"
                  type="file"
                  accept=".csv,.txt"
                  hidden
                  @change="handleImportFile"
                >
                <el-button
                  size="small"
                  @click="$refs.importFileInput.click()"
                >
                  选择文件
                </el-button>
                <el-button
                  type="primary"
                  size="small"
                  :disabled="!importText.trim()"
                  :loading="importSaving"
                  @click="submitImport"
                >
                  导入
                </el-button>
              </div>
            </el-dialog>
          </el-tab-pane>

          <!-- SOP管理 -->
          <el-tab-pane
            label="📋 SOP管理"
            name="management"
          >
            <SOPManagement @use-sop="handleUseSOP" />
          </el-tab-pane>

          <!-- SOP执行 -->
          <el-tab-pane
            label="▶️ SOP执行"
            name="execution"
          >
            <SOPExecutionPanel
              v-if="selectedSOP"
              :sop="selectedSOP"
              :detection-service="mockDetectionService"
              @complete="handleSOPComplete"
              @violation="handleSOPViolation"
            />
            <div
              v-else
              class="empty-sop-state"
            >
              <p>请先在"SOP管理"中选择要执行的SOP</p>
            </div>
          </el-tab-pane>

          <!-- 教师监控 -->
          <el-tab-pane
            label="🔍 教师监控"
            name="teacher"
          >
            <TeacherSOPMonitor
              v-if="selectedSOP"
              :sop="selectedSOP"
            />
            <div
              v-else
              class="empty-sop-state"
            >
              <p>请先在"SOP管理"中选择要执行的SOP</p>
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
                />
                <el-table-column
                  label="操作"
                  width="100"
                >
                  <template #default="{ row }">
                    <button
                      class="small-btn"
                      @click="viewResult(row)"
                    >
                      查看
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
      </el-tab-pane>
    </el-tabs>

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
            :max="300"
          />
        </el-form-item>
        <el-form-item label="总分">
          <el-input-number
            v-model="newExam.totalScore"
            :min="10"
            :max="1000"
          />
        </el-form-item>
        <el-form-item label="截止日期">
          <el-date-picker
            v-model="newExam.deadline"
            type="datetime"
            placeholder="选择截止日期"
          />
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

    <!-- 添加学生对话框 -->
    <el-dialog
      v-model="showAddStudentDialog"
      title="添加学生"
      width="500px"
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

    <!-- 视频评判对话框 -->
    <el-dialog
      v-model="showEvaluateDialog"
      title="视频评判"
      width="760px"
      destroy-on-close
    >
      <div
        v-if="evaluateTarget"
        class="evaluate-body"
      >
        <div class="evaluate-video">
          <video
            v-if="evaluateTarget.videoUrl"
            :src="evaluateTarget.videoUrl"
            controls
            preload="metadata"
          />
          <p
            v-else
            class="evaluate-video-empty"
          >
            视频地址不可用
          </p>
        </div>
        <div class="evaluate-meta">
          <span>学生：{{ evaluateTarget.student }}</span>
          <span>文件：{{ evaluateTarget.name }}</span>
          <span v-if="evaluateTarget.size">大小：{{ evaluateTarget.size }}</span>
        </div>
        <el-form
          label-width="96px"
          class="evaluate-form"
        >
          <el-form-item
            v-for="item in evaluateForm.items"
            :key="item.key"
            :label="item.name"
          >
            <el-input-number
              v-model="item.score"
              :min="0"
              :max="item.maxScore"
              size="small"
            />
            <span class="evaluate-max">/ {{ item.maxScore }}</span>
          </el-form-item>
          <el-form-item label="评语">
            <el-input
              v-model="evaluateForm.comment"
              type="textarea"
              :rows="3"
              placeholder="填写评判说明（可选）"
            />
          </el-form-item>
          <el-form-item label="总分">
            <span class="evaluate-total">{{ evaluateTotal }} 分</span>
            <el-tag
              size="small"
              :type="evaluateTotal >= 60 ? 'success' : 'danger'"
            >
              {{ evaluateTotal >= 60 ? '合格' : '不合格' }}
            </el-tag>
          </el-form-item>
        </el-form>
      </div>
      <template #footer>
        <el-button @click="showEvaluateDialog = false">
          取消
        </el-button>
        <el-button
          type="primary"
          :loading="evaluating"
          @click="submitEvaluation"
        >
          提交评判
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup>
import { ref, reactive, computed, onMounted, onUnmounted } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import SOPManagement from './SOPManagement.vue'
import SOPExecutionPanel from './SOPExecutionPanel.vue'
import TeacherSOPMonitor from './TeacherSOPMonitor.vue'
import { testSOPs } from '@/services/testSOPs'
import examSessionService, { EXAM_EVENTS, parseStudentText } from '../services/examSessionService'
import { uploadBlob, listUploadedVideos, getVideoFileUrl } from '../services/videoUploadService'

// 考试标签页
const examTab = ref('list')
const sopTab = ref('management')

// SOP相关状态
const selectedSOP = ref(null)
const mockDetectionService = {
  getRecentEvents: () => {
    // 模拟检测服务 - 实际项目中应该接入真实的AI检测服务
    return []
  }
}

// 处理SOP使用事件
const handleUseSOP = (sop) => {
  selectedSOP.value = sop
  sopTab.value = 'execution'
  ElMessage.success(`已选择SOP: ${sop.name}，切换到执行面板`)
}

// 加载测试SOP
const loadTestSOPs = () => {
  if (testSOPs && testSOPs.length > 0) {
    ElMessage.success(`已加载 ${testSOPs.length} 个测试SOP，请在SOP管理中查看`)
    // 这里可以通过事件或直接更新SOPManagement的sops列表
    // 由于SOPManagement内部管理自己的sops，我们需要通过其他方式传递
    // 最简单的方式是直接选择第一个测试SOP
    selectedSOP.value = testSOPs[0]
    sopTab.value = 'execution'
    ElMessage.success(`已选择测试SOP: ${testSOPs[0].name}`)
  }
}

// 处理SOP完成事件
const handleSOPComplete = (data) => {
  console.log('[ExamManagementPanel] SOP执行完成:', data)
  examResults.value.push({
    student: '当前学生',
    exam: selectedSOP.value?.name || 'SOP考试',
    submitTime: new Date().toLocaleString(),
    score: data.score
  })
}

// 处理SOP违规事件
const handleSOPViolation = (data) => {
  console.warn('[ExamManagementPanel] SOP违规:', data)
}

// ==================== 考试会话管理（与 server.js / 学生端共享） ====================
const examManage = ref(null)          // 教师端管理快照（含完整导入名单）
const examStats = ref(null)           // 参与统计
const examSettingsForm = reactive({ title: '', subject: '', durationMinutes: 0, maxParticipants: 0 })
const loginAllowedSwitch = ref(false)
const settingsSaving = ref(false)
const stopLoading = ref(false)
const importSaving = ref(false)
const showImportDialog = ref(false)
const importText = ref('')

const enrolledTable = computed(() => (examManage.value?.enrolledStudents || []).map(s => ({ ...s })))
const participantsTable = computed(() => (examManage.value?.participants) || (examStats.value?.participants) || [])

const loadExamManage = async () => {
  try {
    const data = await examSessionService.getManage()
    examManage.value = data
    examSettingsForm.title = data.title || ''
    examSettingsForm.subject = data.subject || ''
    examSettingsForm.durationMinutes = data.durationMinutes || 0
    examSettingsForm.maxParticipants = data.maxParticipants || 0
    loginAllowedSwitch.value = !!data.loginAllowed
  } catch (e) {
    console.warn('[考试管理] 加载考试会话失败:', e?.message)
  }
}

const loadExamStats = async () => {
  try {
    examStats.value = await examSessionService.getParticipants()
  } catch (e) {
    console.warn('[考试管理] 加载参与统计失败:', e?.message)
  }
}

const saveExamSettings = async () => {
  settingsSaving.value = true
  try {
    const data = await examSessionService.saveSettings({ ...examSettingsForm })
    examManage.value = data
    loginAllowedSwitch.value = !!data.loginAllowed
    ElMessage.success('考试设置已保存')
  } catch (e) {
    ElMessage.error(e?.message || '保存失败')
  } finally {
    settingsSaving.value = false
  }
}

const onLoginAllowedChange = async (val) => {
  try {
    const data = await examSessionService.saveSettings({ loginAllowed: val })
    examManage.value = data
    ElMessage.success(val ? '已放开学生登录权限' : '已关闭学生登录权限')
  } catch (e) {
    loginAllowedSwitch.value = !val
    ElMessage.error(e?.message || '操作失败')
  }
}

// ===== 批量导入学生名单 =====
const openImportDialog = () => {
  importText.value = ''
  showImportDialog.value = true
}

const submitImport = async () => {
  const students = parseStudentText(importText.value)
  if (!students.length) {
    ElMessage.warning('未解析到有效学生数据，请检查格式')
    return
  }
  importSaving.value = true
  try {
    const data = await examSessionService.enroll(students)
    examManage.value = data
    showImportDialog.value = false
    ElMessage.success(data?.message || `已导入 ${students.length} 人`)
  } catch (e) {
    ElMessage.error(e?.message || '导入失败')
  } finally {
    importSaving.value = false
  }
}

const handleImportFile = async (e) => {
  const file = e.target.files?.[0]
  if (!file) {return}
  try {
    importText.value = await file.text()
    ElMessage.success(`已读取文件 ${file.name}`)
  } catch (err) {
    ElMessage.error('读取文件失败')
  } finally {
    e.target.value = ''
  }
}

const clearEnrolledStudents = async () => {
  try {
    await ElMessageBox.confirm('确定清空学生名单与参与记录？此操作不可恢复。', '确认清空', { type: 'warning' })
  } catch {
    return
  }
  try {
    const data = await examSessionService.clear()
    examManage.value = data
    ElMessage.success('学生名单已清空')
  } catch (e) {
    ElMessage.error(e?.message || '清空失败')
  }
}

// ===== 开考 / 收卷 =====
const openStartExamConfirm = async () => {
  if (!selectedSOP.value) {
    ElMessage.warning('请先在「SOP管理」中选择要下发的 SOP')
    return
  }
  try {
    await ElMessageBox.confirm(
      `确定开考？将向学生端广播考试开始（SOP：${selectedSOP.value.name || selectedSOP.value.title}），并放开登录权限（学号+身份证号校验）。`,
      '确认开考',
      { type: 'warning', confirmButtonText: '开考', cancelButtonText: '取消' }
    )
  } catch {
    return
  }
  await startExam()
}

const startExam = async () => {
  if (!selectedSOP.value) {return}
  settingsSaving.value = true
  try {
    const data = await examSessionService.startExam(selectedSOP.value, { ...examSettingsForm })
    examManage.value = data
    loginAllowedSwitch.value = true
    ElMessage.success('考试已开始，学生端可以登录')
    loadExamStats()
  } catch (e) {
    ElMessage.error(e?.message || '开考失败')
  } finally {
    settingsSaving.value = false
  }
}

const stopExam = async () => {
  try {
    await ElMessageBox.confirm('确定收卷？收卷后学生端将无法继续登录，并返回直播模式。', '确认收卷', { type: 'warning', confirmButtonText: '收卷', cancelButtonText: '取消' })
  } catch {
    return
  }
  stopLoading.value = true
  try {
    const data = await examSessionService.stopExam()
    examManage.value = data
    loginAllowedSwitch.value = false
    ElMessage.success('考试已结束')
    loadExamStats()
  } catch (e) {
    ElMessage.error(e?.message || '收卷失败')
  } finally {
    stopLoading.value = false
  }
}

const formatTime = (iso) => {
  if (!iso) {return '-'}
  try {
    return new Date(iso).toLocaleString()
  } catch {
    return iso
  }
}

// ===== 考试事件实时同步（专用 WS 连接，仅监听考试广播，不影响教师端主连接） =====
let examWs = null

const connectExamEvents = async () => {
  try {
    const { getServiceUrl } = await import('../utils/networkConfig.js')
    let wsBase = 'ws://127.0.0.1:8082'
    try {
      const url = await getServiceUrl('websocket')
      if (url) {wsBase = url}
    } catch (e) {
      console.warn('[考试管理] 读取WebSocket配置失败，使用默认地址:', e?.message)
    }
    examWs = new WebSocket(`${wsBase}/ws`)
    examWs.onopen = () => {
      examWs.send(JSON.stringify({
        type: 'register',
        clientId: `exam-mgr-${Date.now()}`,
        clientName: '考试管理',
        clientType: 'teacher'
      }))
    }
    examWs.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data)
        if (data.type === EXAM_EVENTS.STUDENT_LOGGED_IN || data.type === EXAM_EVENTS.SUBMITTED) {
          // 学生登录/提交：刷新名单与统计
          loadExamManage()
          loadExamStats()
        } else if (data.type === EXAM_EVENTS.SETTINGS_UPDATED || data.type === EXAM_EVENTS.STUDENTS_UPDATED) {
          loadExamManage()
        }
      } catch (e) {
        console.warn('[考试管理] 考试事件解析失败:', e?.message)
      }
    }
  } catch (e) {
    console.warn('[考试管理] 考试事件连接失败:', e?.message)
  }
}

onMounted(() => {
  loadExamManage()
  loadExamStats()
  connectExamEvents()
})

onUnmounted(() => {
  if (examWs) {
    examWs.close()
    examWs = null
  }
})

// 对话框状态
const showCreateExamDialog = ref(false)
const showAddStudentDialog = ref(false)
const showCreateTaskDialog = ref(false)
const showCreateTrainingDialog = ref(false)

// 考试数据
const examList = ref([
  {
    id: 1,
    title: '化学实验操作考试',
    subject: '化学',
    duration: 60,
    totalScore: 100,
    deadline: '2024-12-31',
    status: '进行中'
  },
  {
    id: 2,
    title: '电工基础实操考试',
    subject: '电工',
    duration: 90,
    totalScore: 100,
    deadline: '2025-01-15',
    status: '未开始'
  }
])

const newExam = ref({
  title: '',
  subject: '',
  duration: 60,
  totalScore: 100,
  deadline: null
})

// 学生数据
const studentSearch = ref('')
const students = ref([
  { id: '2024001', name: '张三', status: 'online', examStatus: '考试中' },
  { id: '2024002', name: '李四', status: 'offline', examStatus: '未开始' },
  { id: '2024003', name: '王五', status: 'online', examStatus: '已完成' }
])

const newStudent = ref({
  name: '',
  id: ''
})

const filteredStudents = computed(() => {
  if (!studentSearch.value) {return students.value}
  return students.value.filter(s =>
    s.name.includes(studentSearch.value) || s.id.includes(studentSearch.value)
  )
})

// 视频上传数据
const uploadedVideos = ref([])

// 评分结果数据
const examResults = ref([
  {
    student: '张三',
    exam: '化学实验操作考试',
    submitTime: '2024-12-20 11:30',
    score: 85
  }
])

const gradedCount = computed(() => examResults.value.length)
const pendingCount = computed(() => uploadedVideos.value.filter(v => v.status === '待评判').length)
const averageScore = computed(() => {
  if (examResults.value.length === 0) {return 0}
  return Math.round(examResults.value.reduce((sum, r) => sum + r.score, 0) / examResults.value.length)
})

// 任务数据
const taskList = ref([
  {
    id: 1,
    name: '化学实验预习任务',
    description: '完成化学实验安全规范学习',
    type: '预习',
    deadline: '2024-12-25',
    status: '进行中'
  }
])

// 实训数据
const trainingList = ref([
  {
    id: 1,
    name: '化学实验基础实训',
    status: '进行中',
    studentCount: 30,
    progress: 65
  }
])

// 方法
const getExamStatusType = (status) => {
  const map = { '进行中': 'success', '未开始': 'info', '已结束': 'warning' }
  return map[status] || 'info'
}

const getExamStatusTagType = (status) => {
  const map = { '考试中': 'success', '未开始': 'info', '已完成': 'warning' }
  return map[status] || 'info'
}

const getUploadStatusType = (status) => {
  const map = { '待评判': 'warning', '评判中': 'info', '已完成': 'success', '上传中': 'info', '上传失败': 'danger' }
  return map[status] || 'info'
}

const getTaskStatusType = (status) => {
  const map = { '进行中': 'success', '未开始': 'info', '已完成': 'warning' }
  return map[status] || 'info'
}

const getTrainingStatusType = (status) => {
  const map = { '进行中': 'success', '未开始': 'info', '已完成': 'warning' }
  return map[status] || 'info'
}

const getProgressStatus = (progress) => {
  if (progress >= 80) {return 'success'}
  if (progress >= 50) {return 'warning'}
  return 'exception'
}

const viewExamDetails = (exam) => {
  console.log('查看考试详情:', exam)
}

const startExamEvaluation = (exam) => {
  console.log('开始评判考试:', exam)
}

const createExam = () => {
  console.log('创建考试:', newExam.value)
  showCreateExamDialog.value = false
}

const addStudent = () => {
  console.log('添加学生:', newStudent.value)
  showAddStudentDialog.value = false
}

const viewStudentExam = (student) => {
  console.log('查看学生考试:', student)
}

const fileInput = ref(null)

const VIDEO_EXT_RE = /\.(mp4|mov|avi|mkv|webm|flv|m4v|mpeg|mpg|ts)$/i
const VIDEO_MAX_BYTES = 4 * 1024 * 1024 * 1024

const openFilePicker = () => {
  fileInput.value?.click()
}

const isVideoFile = (file) => {
  if (!file) {return false}
  if (file.type && file.type.startsWith('video/')) {return true}
  return VIDEO_EXT_RE.test(file.name || '')
}

const formatFileSize = (bytes) => {
  if (!bytes) {return '-'}
  const units = ['B', 'KB', 'MB', 'GB']
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit += 1
  }
  return `${value >= 10 || unit === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`
}

const formatUploadTime = () => {
  const now = new Date()
  const pad = (n) => String(n).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ${pad(now.getHours())}:${pad(now.getMinutes())}`
}

const resolveStudent = (filename) => {
  const base = (filename || '').replace(/[.][^.]+$/, '')
  const parts = base.split(/[_\-—\s]+/).filter(Boolean)
  const guess = parts.length > 1 ? parts[parts.length - 1] : ''
  const enrolled = enrolledTable.value.find(s => s.name && guess && s.name === guess)
  if (enrolled) {return { student: enrolled.name, studentNo: enrolled.studentNo }}
  const safeNo = base.replace(/[\\/:*?"<>|]/g, '_') || 'unknown'
  return { student: guess || base || '未识别', studentNo: safeNo }
}

const mergeServerVideos = async (studentNo) => {
  try {
    const list = await listUploadedVideos(studentNo)
    for (const v of (list || [])) {
      const exists = uploadedVideos.value.find((x) => x.studentNo === studentNo && x.name === v.filename)
      if (exists) {
        if (v.size) { exists.size = formatFileSize(v.size) }
        continue
      }
      const resolved = resolveStudent(v.filename)
      uploadedVideos.value.push({
        id: `${studentNo}-${v.filename}`,
        studentNo,
        name: v.filename,
        student: resolved.student,
        uploadTime: new Date(v.uploadedAt).toLocaleString(),
        size: formatFileSize(v.size),
        status: '待评判',
        progress: 100
      })
    }
  } catch (e) {
    console.warn('[视频管理] 拉取服务端视频列表失败:', e?.message)
  }
}

const uploadVideoFile = async (file) => {
  if (file.size > VIDEO_MAX_BYTES) {
    ElMessage.error(`${file.name} 超过 4GB，无法上传`)
    return
  }
  const { student, studentNo } = resolveStudent(file.name)
  uploadedVideos.value.push({
    id: `${Date.now()}-${Math.random().toString(16).slice(2)}`,
    studentNo,
    name: file.name,
    student,
    localUrl: URL.createObjectURL(file),
    uploadTime: formatUploadTime(),
    size: formatFileSize(file.size),
    status: '上传中',
    progress: 0
  })
  const entry = uploadedVideos.value[uploadedVideos.value.length - 1]
  try {
    await uploadBlob(studentNo, file.name, file, {
      onProgress: (uploaded, total) => {
        entry.progress = total > 0 ? Math.floor((uploaded / total) * 100) : 0
      }
    })
    entry.progress = 100
    entry.status = '待评判'
    ElMessage.success(`${file.name} 上传完成`)
    await mergeServerVideos(studentNo)
  } catch (e) {
    entry.status = '上传失败'
    entry.errorMessage = e?.message || '未知错误'
    ElMessage.error(`${file.name} 上传失败：${entry.errorMessage}`)
  }
}

const handleFiles = (files) => {
  const list = Array.from(files || [])
  const videos = list.filter(isVideoFile)
  if (!videos.length) {
    ElMessage.warning('请选择视频文件（mp4 / mov / avi / mkv / webm 等）')
    return
  }
  videos.forEach((file) => { uploadVideoFile(file) })
}

const handleFileDrop = (e) => {
  handleFiles(e.dataTransfer?.files)
}

const handleFileSelect = (e) => {
  handleFiles(e.target?.files)
  if (e.target) {e.target.value = ''}
}

const showEvaluateDialog = ref(false)
const evaluating = ref(false)
const evaluateTarget = ref(null)
const evaluateForm = reactive({
  items: [
    { key: 'norm', name: '操作规范', maxScore: 40, score: 40 },
    { key: 'flow', name: '流程完整性', maxScore: 35, score: 35 },
    { key: 'safety', name: '安全防护', maxScore: 25, score: 25 }
  ],
  comment: ''
})
const evaluateTotal = computed(() => Math.round(evaluateForm.items.reduce((sum, it) => sum + (Number(it.score) || 0), 0)))

const evaluateVideo = async (video) => {
  if (video.status === '上传中') {
    ElMessage.warning('视频还在上传中，请稍后再评判')
    return
  }
  if (video.status === '上传失败') {
    ElMessage.warning('视频上传失败，无法评判')
    return
  }
  if (!video.studentNo) {
    ElMessage.warning('无法识别该视频所属学生，无法评判')
    return
  }
  evaluateTarget.value = video
  evaluateForm.items.forEach((it) => { it.score = it.maxScore })
  evaluateForm.comment = ''
  if (!video.videoUrl) {
    video.videoUrl = video.localUrl || ''
  }
  showEvaluateDialog.value = true
  if (!video.videoUrl) {
    try {
      video.videoUrl = await getVideoFileUrl(video.studentNo, video.name)
    } catch (e) {
      console.warn('[视频评判] 获取视频地址失败:', e?.message)
    }
  }
}

const submitEvaluation = async () => {
  const video = evaluateTarget.value
  if (!video) { return }
  evaluating.value = true
  try {
    await examSessionService.evaluateVideo({
      studentNo: video.studentNo,
      studentName: video.student,
      filename: video.name,
      score: evaluateTotal.value,
      items: evaluateForm.items.map((it) => ({
        key: it.key,
        name: it.name,
        score: Number(it.score) || 0,
        maxScore: it.maxScore
      })),
      comment: evaluateForm.comment,
      evaluator: '教师'
    })
    video.status = '已完成'
    video.score = evaluateTotal.value
    const examName = `视频评判：${video.name}`
    if (!examResults.value.find((r) => r.student === video.student && r.exam === examName)) {
      examResults.value.push({
        student: video.student,
        exam: examName,
        submitTime: new Date().toLocaleString(),
        score: evaluateTotal.value
      })
    }
    ElMessage.success(`${video.name} 评判完成：${evaluateTotal.value} 分`)
    showEvaluateDialog.value = false
  } catch (e) {
    ElMessage.error(`评判保存失败：${e?.message || '未知错误'}`)
  } finally {
    evaluating.value = false
  }
}

const viewResult = (result) => {
  console.log('查看结果:', result)
}

const exportResult = (result) => {
  console.log('导出结果:', result)
}

const editTask = (task) => {
  console.log('编辑任务:', task)
}

const publishTask = (task) => {
  console.log('发布任务:', task)
}

const deleteTask = (task) => {
  console.log('删除任务:', task)
}

const viewTraining = (training) => {
  console.log('查看实训:', training)
}

const startTraining = (training) => {
  console.log('开始实训:', training)
}
</script>

<style scoped>
.exam-management-panel {
  --el-color-primary: var(--oem-primary, #3B82F6);
  --el-color-primary-light-3: var(--oem-text-dim, #7D8DA1);
  --el-color-primary-light-5: #9aabc0;
  --el-color-primary-light-7: #bdc8d6;
  --el-color-primary-light-9: #e8edf2;
  --el-color-primary-dark-2: #31465f;
  color: var(--oem-text, #D6DFE9);
  width: 100%;
  min-width: 0;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.panel-header {
  display: flex;
  justify-content: flex-end;
  align-items: center;
  padding: 0 0 12px;
}

.exam-tabs {
  flex: 1;
  width: 100%;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.exam-tabs :deep(.el-tabs__header) {
  margin: 0 0 8px 0;
}

.exam-tabs :deep(.el-tabs__item) {
  padding: 0 12px;
  height: 32px;
  line-height: 32px;
}

.exam-tabs :deep(.el-tabs__content) {
  flex: 1;
  width: 100%;
  min-width: 0;
  min-height: 0;
  overflow-y: auto;
  padding: 8px 8px;
}

.empty-sop-state {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 300px;
  color: #9baec2;
  font-size: 14px;
  text-align: center;
  padding: 40px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
}

.exam-tabs :deep(.el-tab-pane) {
  width: 100%;
  min-width: 0;
  min-height: 100%;
}

.exam-tabs :deep(.el-tabs__item) {
  color: #9baec2;
}

.exam-tabs :deep(.el-tabs__item:hover),
.exam-tabs :deep(.el-tabs__item.is-active) {
  color: var(--oem-primary, #3B82F6);
}

.exam-tabs :deep(.el-tabs__active-bar) {
  background-color: var(--oem-primary, #3B82F6);
}

.exam-tabs :deep(.el-tabs__nav-wrap::after) {
  background-color: var(--oem-border, #1B2432);
}

.exam-list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 440px), 1fr));
  align-content: start;
  gap: 12px;
  width: 100%;
}

.exam-item {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 12px;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 14px;
  min-width: 0;
}

.exam-info h4 {
  margin: 0 0 4px 0;
  font-size: 14px;
  color: #fff;
}

.exam-info p {
  margin: 0;
  font-size: 12px;
  color: #9baec2;
}

.exam-deadline {
  color: #f56c6c !important;
}

.exam-actions {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}

.exam-btn {
  padding: 4px 12px;
  border: 1px solid var(--oem-hover, #16202E);
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
  border-radius: 4px;
  cursor: pointer;
  font-size: 12px;
}

.exam-btn.primary {
  background: var(--oem-hover, #16202E);
  border-color: var(--oem-text-dim, #7D8DA1);
}

.exam-btn:hover {
  background: #31465f;
  border-color: var(--oem-text-dim, #7D8DA1);
}

.add-exam-btn {
  padding: 12px;
  border: 1px dashed var(--oem-hover, #16202E);
  background: transparent;
  color: #9baec2;
  border-radius: 6px;
  cursor: pointer;
  font-size: 14px;
}

.add-exam-btn:hover {
  border-color: var(--oem-primary, #3B82F6);
  color: var(--oem-primary, #3B82F6);
}

.students-panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: 100%;
  min-width: 0;
}

.panel-toolbar {
  display: flex;
  gap: 8px;
  width: 100%;
  align-items: center;
}

.panel-toolbar :deep(.el-input) {
  flex: 1;
  max-width: 520px;
}

.students-table {
  width: 100%;
}

.uploads-panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
  width: 100%;
  min-width: 0;
}

.upload-dropzone {
  border: 1px dashed var(--oem-hover, #16202E);
  border-radius: 6px;
  min-height: 190px;
  padding: 24px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  cursor: pointer;
}

.upload-dropzone:hover {
  border-color: var(--oem-primary, #3B82F6);
}

.upload-icon {
  font-size: 32px;
}

.upload-dropzone p {
  margin: 8px 0;
  color: #9baec2;
}

.upload-hint {
  font-size: 12px;
}

.upload-list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 360px), 1fr));
  gap: 12px;
  width: 100%;
}

.upload-item {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 12px;
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.upload-info {
  display: flex;
  flex-direction: column;
  gap: 4px;
  flex: 1;
  min-width: 0;
}

.upload-name {
  color: #fff;
  font-size: 14px;
}

.upload-meta {
  color: #9baec2;
  font-size: 12px;
}

.upload-error {
  color: var(--el-color-danger, #F56C6C);
  font-size: 12px;
  word-break: break-all;
}

.upload-status {
  display: flex;
  gap: 8px;
  align-items: center;
}

.sop-tabs {
  display: flex;
  flex-direction: column;
  width: 100%;
  min-width: 0;
  min-height: 0;
}

.sop-tabs :deep(.el-tabs__header) {
  margin: 0 0 8px 0;
}

.sop-tabs :deep(.el-tabs__item) {
  padding: 0 12px;
  height: 32px;
  line-height: 32px;
}

.sop-tabs :deep(.el-tabs__content) {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 8px 0;
}

.sop-tabs :deep(.el-tab-pane) {
  width: 100%;
  min-width: 0;
}

.results-panel {
  display: flex;
  flex-direction: column;
  gap: 16px;
  width: 100%;
  min-width: 0;
}

/* ===== 考试管理 ===== */
.exam-control-panel {
  display: flex;
  flex-direction: column;
  gap: 16px;
  width: 100%;
  min-width: 0;
}

.exam-control-status {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 12px 16px;
  flex-wrap: wrap;
}

.exam-control-status-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.exam-control-title {
  font-size: 14px;
  font-weight: bold;
  color: #fff;
}

.exam-control-sub {
  font-size: 13px;
  color: #9baec2;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 320px;
}

.exam-control-status-right {
  display: flex;
  align-items: center;
  gap: 10px;
}

.exam-control-label {
  font-size: 12px;
  color: #9baec2;
}

.exam-control-section {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 12px 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 100%;
  min-width: 0;
}

.section-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 13px;
  font-weight: bold;
  color: var(--oem-text, #D6DFE9);
}

.section-actions {
  display: flex;
  gap: 8px;
}

.exam-settings-grid {
  display: grid;
  grid-template-columns: 1fr minmax(240px, 40%);
  gap: 16px;
  align-items: start;
}

.exam-settings-form :deep(.el-form-item) {
  margin-bottom: 10px;
}

.exam-settings-form :deep(.el-form-item__label) {
  color: #9baec2;
}

.exam-sop-block {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.exam-sop-selected {
  border: 1px dashed var(--oem-hover, #16202E);
  border-radius: 6px;
  padding: 12px;
  min-height: 64px;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 4px;
  color: #9baec2;
  font-size: 13px;
}

.exam-sop-selected.empty {
  color: #6b7a93;
}

.exam-sop-selected .sop-name {
  color: var(--oem-primary, #3B82F6);
  font-weight: bold;
}

.exam-sop-selected .sop-steps {
  color: #9baec2;
  font-size: 12px;
}

.form-hint {
  margin-left: 8px;
  font-size: 12px;
  color: #9baec2;
}

.import-tip {
  margin: 0 0 12px 0;
  font-size: 12px;
  color: #9baec2;
  line-height: 1.6;
}

.import-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 12px;
}

.exam-stats {
  max-width: 520px;
}

@media (max-width: 900px) {
  .exam-settings-grid {
    grid-template-columns: 1fr;
  }
}

.results-stats {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
}

.stat-card {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 16px;
  text-align: center;
}

.stat-value {
  display: block;
  font-size: 24px;
  font-weight: bold;
  color: var(--oem-primary, #3B82F6);
}

.stat-label {
  display: block;
  font-size: 12px;
  color: #9baec2;
  margin-top: 4px;
}

.task-list,
.training-list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 360px), 1fr));
  align-content: start;
  gap: 12px;
}

.task-card,
.training-card {
  background: var(--oem-panel-bg-2, #0E1522);
  border: 1px solid var(--oem-border, #1B2432);
  border-radius: 6px;
  padding: 12px;
}

.task-header,
.training-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}

.task-header h4,
.training-header h4 {
  margin: 0;
  font-size: 14px;
  color: #fff;
}

.task-desc {
  margin: 0 0 8px 0;
  font-size: 12px;
  color: #9baec2;
}

.task-meta {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  color: #9baec2;
  margin-bottom: 8px;
}

.task-actions,
.training-actions {
  display: flex;
  gap: 8px;
}

.training-stats {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  color: #9baec2;
  margin-bottom: 8px;
}

.small-btn {
  padding: 4px 12px;
  border: 1px solid var(--oem-hover, #16202E);
  background: var(--oem-app-bg, #05070C);
  color: var(--oem-text, #D6DFE9);
  border-radius: 4px;
  cursor: pointer;
  font-size: 12px;
}

.small-btn.primary {
  background: var(--oem-hover, #16202E);
  border-color: var(--oem-text-dim, #7D8DA1);
}

.small-btn.danger {
  background: #7f3037;
  border-color: #a6424b;
}

@media (max-width: 720px) {
  .exam-list,
  .upload-list,
  .task-list,
  .training-list {
    grid-template-columns: 1fr;
  }

  .panel-toolbar {
    align-items: stretch;
    flex-direction: column;
  }

  .panel-toolbar :deep(.el-input) {
    max-width: none;
  }
}
.evaluate-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.evaluate-video {
  background: #000;
  border-radius: 6px;
  overflow: hidden;
}

.evaluate-video video {
  display: block;
  width: 100%;
  max-height: 320px;
  background: #000;
}

.evaluate-video-empty {
  margin: 0;
  padding: 32px 0;
  text-align: center;
  color: var(--oem-text-dim, #7D8DA1);
}

.evaluate-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 16px;
  font-size: 13px;
  color: var(--oem-text-dim, #7D8DA1);
}

.evaluate-max {
  margin-left: 8px;
  color: var(--oem-text-dim, #7D8DA1);
}

.evaluate-total {
  margin-right: 8px;
  font-size: 18px;
  font-weight: 700;
  color: var(--oem-primary, #3B82F6);
}

.upload-score {
  margin-right: 6px;
  font-weight: 600;
  color: var(--oem-primary, #3B82F6);
}
</style>
