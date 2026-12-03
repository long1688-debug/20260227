import { ref, computed } from 'vue'
import { ElMessage } from 'element-plus'

interface Student {
  id: string
  name: string
  online: boolean
  handRaised: boolean
  remoteDesktopEnabled?: boolean
  cameraEnabled?: boolean
  audioEnabled?: boolean
  responded?: boolean
}

interface Task {
  name?: string
  title?: string
  type?: string
  status?: string
  deadline?: string
}

interface Training {
  id: string
  name?: string
  title?: string
  status?: string
  description?: string
}

interface HandRaiseNotification {
  id: string
  studentId?: string
  studentName?: string
}

interface StudentStore {
  addStudent: (student: Student) => boolean
  removeStudent: (id: string) => void
  students: Student[]
}

interface TaskStore {
  addTask: (task: Task) => void
}

interface TrainingStore {
  updateTraining: (id: string, data: Record<string, unknown>) => void
}

export function useTeacherStudentTask(
  studentStore: StudentStore,
  taskStore: TaskStore,
  trainingStore: TrainingStore
) {
  const activeTab = ref<string>('students')
  const students = ref<Student[]>([])
  const tasks = ref<Task[]>([])
  const trainings = ref<Training[]>([])
  const analysisResults = ref<unknown[]>([])
  const handRaiseNotifications = ref<HandRaiseNotification[]>([])
  const handRaiseSound = ref<HTMLAudioElement | null>(null)

  const addStudent = async () => {
    try {
      const { ElMessageBox } = await import('element-plus')
      const { value: name } = await ElMessageBox.prompt('请输入学生姓名', '添加学生', {
        confirmButtonText: '确定',
        cancelButtonText: '取消',
        inputPattern: /.+/,
        inputErrorMessage: '姓名不能为空'
      })

      const studentId = `student_${Date.now()}`
      const success = studentStore.addStudent({
        id: studentId,
        name: name.trim(),
        online: true,
        handRaised: false,
        remoteDesktopEnabled: false,
        cameraEnabled: false,
        audioEnabled: false
      })

      if (success) {
        ElMessage.success(`已添加学生: ${name.trim()}`)
      } else {
        ElMessage.warning('添加学生失败：学生可能已存在')
      }
    } catch (error) {
      if (error !== 'cancel' && error?.toString() !== 'cancel') {
        console.error('[TeacherWindow] 添加学生失败:', error)
        ElMessage.error('添加学生失败')
      }
    }
  }

  const answerHand = (student: Student) => {
    student.handRaised = false
    ElMessage.success(`已回应 ${student.name} 的举手`)
  }

  const viewDetail = async (student: Student) => {
    try {
      const { ElMessageBox } = await import('element-plus')
      ElMessageBox.alert(
        `姓名: ${student.name}\nID: ${student.id}\n状态: ${student.online ? '在线' : '离线'}\n${student.handRaised ? '正在举手' : ''}`,
        '学生详情',
        { confirmButtonText: '关闭' }
      )
    } catch (error) {
      console.error('[TeacherWindow] 查看学生详情失败:', error)
    }
  }

  const kickStudent = async (student: Student) => {
    try {
      const { ElMessageBox } = await import('element-plus')
      await ElMessageBox.confirm(
        `确定要移除学生 ${student.name} 吗？`,
        '移除学生',
        { confirmButtonText: '确定', cancelButtonText: '取消', type: 'warning' }
      )
      studentStore.removeStudent(student.id)
      ElMessage.success(`已移除 ${student.name}`)
    } catch (error) {
      if (error !== 'cancel' && error?.toString() !== 'cancel') {
        console.error('[TeacherWindow] 移除学生失败:', error)
        ElMessage.error('移除学生失败')
      }
    }
  }

  const addTask = async () => {
    try {
      const { ElMessageBox } = await import('element-plus')
      const { value: taskName } = await ElMessageBox.prompt('请输入任务名称', '发布任务', {
        confirmButtonText: '发布',
        cancelButtonText: '取消',
        inputPattern: /.+/,
        inputErrorMessage: '任务名称不能为空'
      })

      taskStore.addTask({
        name: taskName.trim(),
        type: '练习',
        status: 'published'
      })

      ElMessage.success(`已发布任务: ${taskName.trim()}`)
    } catch (error) {
      if (error !== 'cancel' && error?.toString() !== 'cancel') {
        console.error('[TeacherWindow] 发布任务失败:', error)
        ElMessage.error('发布任务失败')
      }
    }
  }

  const viewTaskDetail = async (task: Task) => {
    try {
      const { ElMessageBox } = await import('element-plus')
      ElMessageBox.alert(
        `任务名称: ${task.name || task.title}\n类型: ${task.type || '未分类'}\n状态: ${task.status || '未知'}\n截止时间: ${task.deadline || '无'}`,
        '任务详情',
        { confirmButtonText: '关闭' }
      )
    } catch (error) {
      console.error('[TeacherWindow] 查看任务详情失败:', error)
    }
  }

  const startTraining = async () => {
    try {
      const { ElMessageBox } = await import('element-plus')
      await ElMessageBox.confirm(
        '确定要开始实训吗？开始后学生将收到实训通知。',
        '开始实训',
        {
          confirmButtonText: '开始实训',
          cancelButtonText: '取消',
          type: 'info'
        }
      )

      taskStore.addTask({
        name: `实训 ${new Date().toLocaleDateString()}`,
        type: '实训',
        status: 'published'
      })

      ElMessage.success('实训已开始，学生已收到通知')
    } catch (error) {
      if (error !== 'cancel' && error?.toString() !== 'cancel') {
        console.error('[TeacherWindow] 开始实训失败:', error)
        ElMessage.error('开始实训失败')
      }
    }
  }

  const viewTraining = async (training: Training) => {
    try {
      const { ElMessageBox } = await import('element-plus')
      ElMessageBox.alert(
        `实训名称: ${training.name || training.title}\n状态: ${training.status || '未知'}\n${training.description || ''}`,
        '实训详情',
        { confirmButtonText: '关闭' }
      )
    } catch (error) {
      console.error('[TeacherWindow] 查看实训详情失败:', error)
    }
  }

  const submitTraining = async (training: Training) => {
    try {
      const { ElMessageBox } = await import('element-plus')
      await ElMessageBox.confirm(
        `确定要提交实训 ${training.name || training.title} 吗？`,
        '提交实训',
        { confirmButtonText: '提交', cancelButtonText: '取消', type: 'info' }
      )
      trainingStore.updateTraining(training.id, { status: 'submitted', submittedAt: new Date().toISOString() })
      ElMessage.success(`已提交实训: ${training.name || training.title}`)
    } catch (error) {
      if (error !== 'cancel' && error?.toString() !== 'cancel') {
        console.error('[TeacherWindow] 提交实训失败:', error)
        ElMessage.error('提交实训失败')
      }
    }
  }

  const anyHandRaised = computed(() => {
    return students.value.some(s => s.handRaised)
  })

  const firstHandRaisedStudentName = computed(() => {
    const student = students.value.find(s => s.handRaised)
    return student ? student.name : ''
  })

  const handleHandRaiseAccept = (notification: HandRaiseNotification) => {
    console.log('[TeacherWindow] 接受举手:', notification?.studentName || notification?.id)
    try {
      const index = handRaiseNotifications.value.findIndex(n => n.id === notification?.id)
      if (index !== -1) {
        handRaiseNotifications.value.splice(index, 1)
      }
      if (notification?.studentId) {
        const student = studentStore.students.find(s => s.id === notification.studentId)
        if (student) {
          student.handRaised = false
          student.responded = true
        }
      }
      ElMessage.success(`已接受 ${notification?.studentName || '学生'} 的举手`)
    } catch (error) {
      console.error('[TeacherWindow] 处理举手接受失败:', error)
    }
  }

  const handleHandRaiseReject = (notification: HandRaiseNotification) => {
    console.log('[TeacherWindow] 拒绝举手:', notification?.studentName || notification?.id)
    try {
      const index = handRaiseNotifications.value.findIndex(n => n.id === notification?.id)
      if (index !== -1) {
        handRaiseNotifications.value.splice(index, 1)
      }
      if (notification?.studentId) {
        const student = studentStore.students.find(s => s.id === notification.studentId)
        if (student) {
          student.handRaised = false
        }
      }
      ElMessage.info(`已拒绝 ${notification?.studentName || '学生'} 的举手`)
    } catch (error) {
      console.error('[TeacherWindow] 处理举手拒绝失败:', error)
    }
  }

  const handleCloseNotification = (notificationId: string) => {
    console.log('关闭通知:', notificationId)
    const index = handRaiseNotifications.value.findIndex(n => n.id === notificationId)
    if (index !== -1) {
      handRaiseNotifications.value.splice(index, 1)
    }
  }

  return {
    activeTab,
    students,
    tasks,
    trainings,
    analysisResults,
    handRaiseNotifications,
    handRaiseSound,
    addStudent,
    answerHand,
    viewDetail,
    kickStudent,
    addTask,
    viewTaskDetail,
    startTraining,
    viewTraining,
    submitTraining,
    anyHandRaised,
    firstHandRaisedStudentName,
    handleHandRaiseAccept,
    handleHandRaiseReject,
    handleCloseNotification
  }
}
