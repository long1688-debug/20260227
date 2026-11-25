/**
 * 多学生SOP管理器
 *
 * 为每个学生创建独立的 SOP 执行实例：
 *   SOPStateMachine（步骤状态机） + RealDetectionService（真实检测） + SOPScoringEngine（评分）
 *
 * 支持：
 *  - 学生管理（添加/移除）
 *  - 独立控制（开始/暂停/恢复/停止）
 *  - 批量控制（全部开始/全部停止）
 *  - 实时状态查询与事件推送
 */

import { SOPStateMachine } from './sopStateMachine'
import { SOPScoringEngine } from './sopScoringEngine'
import { RealDetectionService } from './realDetectionService'

export class MultiStudentSOPManager {
  constructor(sopDefinition, options = {}) {
    this.sop = sopDefinition
    this.options = options
    this.students = new Map() // studentId -> student instance
    this.listeners = new Map() // eventName -> Set<callback>
    this.studentSeq = 0
  }

  /**
   * 添加学生
   * @param {string} studentId - 学生标识
   * @param {HTMLVideoElement|null} videoElement - 摄像头视频元素（可共享同一流）
   * @param {Object} meta - 额外信息 { name, ... }
   */
  addStudent(studentId, videoElement = null, meta = {}) {
    if (this.students.has(studentId)) {
      return this.students.get(studentId)
    }

    const stateMachine = new SOPStateMachine(this.sop)
    const scoringEngine = new SOPScoringEngine(this.sop)

    const student = {
      id: studentId,
      name: meta.name || `学生${++this.studentSeq}`,
      video: videoElement || null,
      stateMachine,
      scoringEngine,
      detectionService: null,
      isRunning: false,
      isPaused: false,
      reports: [],
      lastEvent: null,
    }

    // 转发状态机事件，携带 studentId
    const forward = (eventName) => (data) => {
      student.lastEvent = { event: eventName, ...data, timestamp: Date.now() }
      this._emit(eventName, { studentId, ...data })
    }
    student.stateMachine.on('event_detected', forward('event_detected'))
    student.stateMachine.on('step_completed', forward('step_completed'))
    student.stateMachine.on('step_failed', forward('step_failed'))
    student.stateMachine.on('stop', forward('stopped'))

    this.students.set(studentId, student)

    this._emit('student_added', { studentId, status: this.getStudentStatus(studentId) })
    return student
  }

  /**
   * 移除学生（自动停止并清理）
   */
  async removeStudent(studentId) {
    const student = this.students.get(studentId)
    if (!student) {return}

    await this.stopStudentSOP(studentId)

    if (student.detectionService) {
      student.detectionService.destroy()
      student.detectionService = null
    }

    this.students.delete(studentId)
    this._emit('student_removed', { studentId })
  }

  /**
   * 启动单个学生的 SOP
   */
  async startStudentSOP(studentId) {
    const student = this.students.get(studentId)
    if (!student) {
      throw new Error(`学生不存在: ${studentId}`)
    }
    if (student.isRunning) {
      return this.getStudentStatus(studentId)
    }

    try {
      student.stateMachine.start()
      student.isRunning = true
      student.isPaused = false
    } catch (error) {
      console.error(`[MultiStudentSOPManager] 学生 ${studentId} 启动失败:`, error)
      throw error
    }

    // 有视频流时创建真实检测服务（摄像头流可被多个学生共享）
    if (student.video) {
      student.detectionService = new RealDetectionService(student.video, this.sop)
      await student.detectionService.initialize()
      student.detectionService.onEventDetected((event) => {
        try {
          student.stateMachine.handleDetectedEvent(event)
        } catch (error) {
          console.warn(`[MultiStudentSOPManager] 学生 ${studentId} 处理事件失败:`, error)
        }
      })
      await student.detectionService.start()
    }

    this._emit('student_started', { studentId, status: this.getStudentStatus(studentId) })
    return this.getStudentStatus(studentId)
  }

  /**
   * 暂停单个学生的 SOP
   */
  pauseStudentSOP(studentId) {
    const student = this.students.get(studentId)
    if (!student) {
      throw new Error(`学生不存在: ${studentId}`)
    }

    student.stateMachine.pause()
    if (student.detectionService) {
      student.detectionService.stop()
    }
    student.isPaused = true

    this._emit('student_paused', { studentId, status: this.getStudentStatus(studentId) })
    return this.getStudentStatus(studentId)
  }

  /**
   * 恢复单个学生的 SOP
   */
  async resumeStudentSOP(studentId) {
    const student = this.students.get(studentId)
    if (!student) {
      throw new Error(`学生不存在: ${studentId}`)
    }

    student.stateMachine.resume()
    if (student.detectionService) {
      await student.detectionService.start()
    }
    student.isPaused = false

    this._emit('student_resumed', { studentId, status: this.getStudentStatus(studentId) })
    return this.getStudentStatus(studentId)
  }

  /**
   * 停止单个学生的 SOP 并生成评分报告
   */
  async stopStudentSOP(studentId) {
    const student = this.students.get(studentId)
    if (!student) {return null}

    const wasRunning = student.isRunning || student.isPaused
    student.isRunning = false
    student.isPaused = false

    if (student.detectionService) {
      student.detectionService.stop()
    }

    if (wasRunning) {
      // 生成评分报告
      const report = this._generateReport(student)
      if (report) {
        student.reports.push(report)
      }
    }

    this._emit('student_stopped', {
      studentId,
      status: this.getStudentStatus(studentId)
    })
    return this.getStudentStatus(studentId)
  }

  /**
   * 生成单个学生的评分报告
   */
  _generateReport(student) {
    try {
      const sm = student.stateMachine
      const executionData = {
        stepResults: [...sm.stepStates.entries()].map(([stepId, state]) => ({
          stepId,
          status: state.status,
          events: state.detectedEvents,
          violations: state.violations,
          confidence: this._calculateStepConfidence(state),
          completionRatio: state.status === 'completed'
            ? 1.0
            : (state.status === 'partial' ? 0.5 : 0)
        })),
        violations: sm.getViolations(),
        duration: sm.startTime ? (sm.endTime || Date.now()) - sm.startTime : 0,
        startTime: sm.startTime,
        endTime: sm.endTime
      }
      const report = student.scoringEngine.calculateScore(executionData)
      return {
        studentId: student.id,
        studentName: student.name,
        generatedAt: Date.now(),
        ...report,
      }
    } catch (error) {
      console.error(`[MultiStudentSOPManager] 学生 ${student.id} 评分失败:`, error)
      return null
    }
  }

  _calculateStepConfidence(stepState) {
    if (!stepState.detectedEvents || stepState.detectedEvents.length === 0) {
      return 1.0
    }
    return stepState.detectedEvents.reduce((sum, e) => sum + (e.confidence || 1.0), 0)
      / stepState.detectedEvents.length
  }

  /**
   * 批量启动全部学生
   */
  async startAllStudents() {
    const results = []
    for (const studentId of this.students.keys()) {
      try {
        results.push(await this.startStudentSOP(studentId))
      } catch (error) {
        console.error(`[MultiStudentSOPManager] 批量启动学生 ${studentId} 失败:`, error)
      }
    }
    return results
  }

  /**
   * 批量停止全部学生
   */
  async stopAllStudents() {
    const results = []
    for (const studentId of this.students.keys()) {
      results.push(await this.stopStudentSOP(studentId))
    }
    return results
  }

  /**
   * 获取单个学生状态
   */
  getStudentStatus(studentId) {
    const student = this.students.get(studentId)
    if (!student) {return null}

    const sm = student.stateMachine
    const currentStep = sm.sop.steps[sm.currentStepIndex] || null

    return {
      id: student.id,
      name: student.name,
      state: sm.currentState, // idle | running | paused | completed | failed
      isRunning: student.isRunning,
      isPaused: student.isPaused,
      currentStepIndex: sm.currentStepIndex,
      currentStep: currentStep ? {
        id: currentStep.id,
        name: currentStep.name,
        description: currentStep.description
      } : null,
      stepStates: [...sm.stepStates.entries()].map(([stepId, st]) => ({
        stepId,
        status: st.status,
        detectedEvents: st.detectedEvents.length,
        violations: st.violations
      })),
      violationsCount: sm.getViolations().length,
      score: sm.calculateTotalScore(),
      reports: student.reports.length,
      lastEvent: student.lastEvent,
    }
  }

  /**
   * 获取全部学生状态
   */
  getAllStudentsStatus() {
    const list = []
    for (const studentId of this.students.keys()) {
      list.push(this.getStudentStatus(studentId))
    }
    return list
  }

  /**
   * 获取统计信息
   */
  getStats() {
    let running = 0
    let paused = 0
    let completed = 0
    let totalScore = 0
    let scored = 0

    for (const student of this.students.values()) {
      const sm = student.stateMachine
      if (sm.currentState === 'running') {running++}
      else if (sm.currentState === 'paused') {paused++}
      else if (sm.currentState === 'completed') {completed++}

      if (student.reports.length > 0) {
        const latest = student.reports[student.reports.length - 1]
        if (typeof latest.totalScore === 'number') {
          totalScore += latest.totalScore
          scored++
        }
      }
    }

    return {
      totalStudents: this.students.size,
      runningStudents: running,
      pausedStudents: paused,
      completedStudents: completed,
      averageScore: scored > 0 ? totalScore / scored : 0,
      scoredCount: scored,
    }
  }

  /**
   * 订阅管理器事件
   * 事件名：student_added / student_removed / student_started / student_paused /
   *         student_resumed / student_stopped / event_detected / step_completed /
   *         step_failed / stopped
   */
  on(eventName, callback) {
    if (!this.listeners.has(eventName)) {
      this.listeners.set(eventName, new Set())
    }
    this.listeners.get(eventName).add(callback)
    return () => this.off(eventName, callback)
  }

  off(eventName, callback) {
    const set = this.listeners.get(eventName)
    if (set) {
      set.delete(callback)
    }
  }

  _emit(eventName, data) {
    const set = this.listeners.get(eventName)
    if (!set) {return}
    for (const callback of set) {
      try {
        callback(data)
      } catch (error) {
        console.error(`[MultiStudentSOPManager] 事件回调失败 (${eventName}):`, error)
      }
    }
  }

  /**
   * 清理全部资源
   */
  async destroy() {
    for (const studentId of [...this.students.keys()]) {
      const student = this.students.get(studentId)
      if (student.detectionService) {
        student.detectionService.destroy()
        student.detectionService = null
      }
    }
    this.students.clear()
    this.listeners.clear()
  }
}

export default MultiStudentSOPManager