/**
 * SOP State Machine Engine - SOP状态机引擎
 *
 * 功能：
 * 1. 根据SOP DSL定义创建状态机
 * 2. 跟踪当前步骤状态
 * 3. 验证约束条件（顺序、依赖、禁忌、超时）
 * 4. 触发事件检测和状态转换
 * 5. 提供状态查询和历史记录
 * 6. 兼容适配：内部委托到GraphStateMachine，支持条件分支/循环等高级流程
 */

import { GraphStateMachine } from './graphStateMachine.js'

export class SOPStateMachine {
  constructor(sopDefinition) {
    this.sop = sopDefinition
    this._useGraphEngine = this._shouldUseGraphEngine(sopDefinition)

    if (this._useGraphEngine) {
      this._graphMachine = new GraphStateMachine(sopDefinition)
      this.currentState = this._graphMachine.currentState
      this.currentStepIndex = 0
      this.stepStates = this._graphMachine.nodeStates
      this.history = this._graphMachine.history
      this.violations = this._graphMachine.violations
      this.startTime = this._graphMachine.startTime
      this.endTime = this._graphMachine.endTime
      this.timer = this._graphMachine.timer
      this.eventListeners = this._graphMachine.eventListeners
    } else {
      this.currentState = 'idle'
      this.currentStepIndex = 0
      this.stepStates = new Map()
      this.history = []
      this.violations = []
      this.startTime = null
      this.endTime = null
      this.timer = null
      this.eventListeners = new Map()
      this._initializeStepStates()
    }
  }

  _shouldUseGraphEngine(sopDefinition) {
    if (!sopDefinition.steps) {return false}
    return sopDefinition.steps.some(step =>
      (step.branches && step.branches.length > 0) ||
      step.loop ||
      (step.conditions && step.conditions.length > 0) ||
      step.lockControl
    )
  }

  _initializeStepStates() {
    this.sop.steps.forEach(step => {
      this.stepStates.set(step.id, {
        status: 'pending', // pending | active | completed | failed | skipped
        startTime: null,
        endTime: null,
        events: [],
        detectedEvents: [],
        score: 0,
        violations: []
      })
    })
  }

  // 启动SOP执行
  start() {
    if (this.currentState !== 'idle') {
      throw new Error('状态机不在idle状态，无法启动')
    }

    this.currentState = 'running'
    this.startTime = Date.now()
    this.currentStepIndex = 0

    const firstStep = this.sop.steps[0]
    this._activateStep(firstStep.id)

    this._emit('start', { sop: this.sop, timestamp: this.startTime })
    this._startTimeoutTimer()

    return this.getState()
  }

  // 暂停SOP执行
  pause() {
    if (this.currentState !== 'running') {
      throw new Error('状态机不在running状态，无法暂停')
    }

    this.currentState = 'paused'
    this._stopTimeoutTimer()
    this._emit('pause', { timestamp: Date.now() })

    return this.getState()
  }

  // 恢复SOP执行
  resume() {
    if (this.currentState !== 'paused') {
      throw new Error('状态机不在paused状态，无法恢复')
    }

    this.currentState = 'running'
    this._startTimeoutTimer()
    this._emit('resume', { timestamp: Date.now() })

    return this.getState()
  }

  // 停止SOP执行
  stop() {
    this.currentState = 'completed'
    this.endTime = Date.now()
    this._stopTimeoutTimer()
    this._emit('stop', {
      timestamp: this.endTime,
      duration: this.endTime - this.startTime,
      finalScore: this.calculateTotalScore()
    })

    return this.getState()
  }

  // 处理检测到的事件
  handleDetectedEvent(event) {
    if (this.currentState !== 'running') {
      return { accepted: false, reason: '状态机不在运行状态' }
    }

    const currentStep = this.sop.steps[this.currentStepIndex]
    if (!currentStep) {
      return { accepted: false, reason: '没有当前步骤' }
    }

    const stepState = this.stepStates.get(currentStep.id)

    // 检查事件是否匹配当前步骤
    const matchedEvent = currentStep.events.find(e =>
      e.type === event.type &&
      e.parameters?.objectClass === event.parameters?.objectClass ||
      e.parameters?.poseName === event.parameters?.poseName ||
      e.parameters?.toolName === event.parameters?.toolName ||
      e.parameters?.gestureName === event.parameters?.gestureName ||
      e.parameters?.keyword === event.parameters?.keyword
    )

    if (!matchedEvent) {
      return { accepted: false, reason: '事件不匹配当前步骤' }
    }

    // 检查置信度
    if (event.confidence < matchedEvent.confidence) {
      return {
        accepted: false,
        reason: `置信度不足: ${event.confidence} < ${matchedEvent.confidence}`
      }
    }

    // 记录事件
    stepState.detectedEvents.push({
      ...event,
      detectedAt: Date.now(),
      matchedEvent: matchedEvent.id
    })

    // 检查是否满足步骤完成条件
    if (this._checkStepCompletion(currentStep, stepState)) {
      this._completeStep(currentStep.id)
    }

    this._emit('event_detected', {
      step: currentStep.id,
      event,
      timestamp: Date.now()
    })

    return { accepted: true, step: currentStep.id }
  }

  // 检查步骤是否完成
  _checkStepCompletion(step, stepState) {
    // 如果步骤有事件定义，需要所有事件都被检测到
    if (step.events && step.events.length > 0) {
      const detectedEventIds = new Set(stepState.detectedEvents.map(e => e.matchedEvent))
      const requiredEventIds = new Set(step.events.map(e => e.id))

      // 所有必需事件都被检测到
      return [...requiredEventIds].every(id => detectedEventIds.has(id))
    }

    return false
  }

  // 完成当前步骤
  _completeStep(stepId) {
    const stepState = this.stepStates.get(stepId)
    stepState.status = 'completed'
    stepState.endTime = Date.now()

    // 计算步骤得分
    stepState.score = this._calculateStepScore(stepId)

    // 移动到下一步
    const nextStepIndex = this.currentStepIndex + 1
    if (nextStepIndex < this.sop.steps.length) {
      this.currentStepIndex = nextStepIndex
      const nextStep = this.sop.steps[nextStepIndex]

      // 验证依赖约束
      if (!this._validateDependencies(nextStep)) {
        this._failStep(nextStep.id, '依赖约束未满足')
        return
      }

      this._activateStep(nextStep.id)
      this._emit('step_completed', {
        step: stepId,
        nextStep: nextStep.id,
        score: stepState.score,
        timestamp: Date.now()
      })
    } else {
      // 所有步骤完成
      this.stop()
    }
  }

  // 激活步骤
  _activateStep(stepId) {
    const stepState = this.stepStates.get(stepId)
    stepState.status = 'active'
    stepState.startTime = Date.now()
  }

  // 失败步骤
  _failStep(stepId, reason) {
    const stepState = this.stepStates.get(stepId)
    stepState.status = 'failed'
    stepState.endTime = Date.now()
    stepState.score = 0
    stepState.violations.push({ reason, timestamp: Date.now() })

    this.violations.push({
      step: stepId,
      reason,
      timestamp: Date.now()
    })

    this._emit('step_failed', { step: stepId, reason, timestamp: Date.now() })
  }

  // 验证依赖约束
  _validateDependencies(step) {
    if (!step.constraints?.dependencies) {
      return true
    }

    return step.constraints.dependencies.every(depStepId => {
      const depState = this.stepStates.get(depStepId)
      return depState && depState.status === 'completed'
    })
  }

  // 验证禁忌约束
  _validateForbiddenConstraints(step, detectedEvent) {
    if (!step.constraints?.forbidden) {
      return true
    }

    return !step.constraints.forbidden.includes(detectedEvent.type)
  }

  // 计算步骤得分
  _calculateStepScore(stepId) {
    const step = this.sop.steps.find(s => s.id === stepId)
    const stepState = this.stepStates.get(stepId)

    if (!step || !stepState) {return 0}

    const scoring = step.scoring || { weight: 10, deduction: 0, veto: false, tolerance: 0 }

    // 一票否决
    if (scoring.veto && stepState.status === 'failed') {
      return 0
    }

    // 基础得分
    let score = scoring.weight

    // 扣分
    if (stepState.violations.length > 0) {
      score -= scoring.deduction * stepState.violations.length
    }

    // 容差检查
    if (scoring.tolerance > 0) {
      // 可以在这里添加更复杂的容差逻辑
      const timeTaken = stepState.endTime - stepState.startTime
      if (step.constraints?.timeout && timeTaken > step.constraints.timeout) {
        score -= scoring.tolerance
      }
    }

    return Math.max(0, score)
  }

  // 计算总分
  calculateTotalScore() {
    let totalScore = 0
    let maxScore = 0

    this.sop.steps.forEach(step => {
      const scoring = step.scoring || { weight: 10 }
      maxScore += scoring.weight

      const stepState = this.stepStates.get(step.id)
      if (stepState && stepState.status === 'completed') {
        totalScore += stepState.score
      }
    })

    return maxScore > 0 ? (totalScore / maxScore) * 100 : 0
  }

  // 检查是否有违规
  hasViolations() {
    return this.violations.length > 0
  }

  // 获取违规列表
  getViolations() {
    return [...this.violations]
  }

  // 获取当前步骤
  getCurrentStep() {
    if (this.currentStepIndex >= this.sop.steps.length) {
      return null
    }
    return this.sop.steps[this.currentStepIndex]
  }

  // 获取步骤状态
  getStepState(stepId) {
    return this.stepStates.get(stepId)
  }

  // 获取完整状态
  getState() {
    return {
      currentState: this.currentState,
      currentStepIndex: this.currentStepIndex,
      currentStep: this.getCurrentStep(),
      stepStates: Object.fromEntries(this.stepStates),
      violations: this.violations,
      startTime: this.startTime,
      endTime: this.endTime,
      duration: this.endTime ? this.endTime - this.startTime : (this.startTime ? Date.now() - this.startTime : 0),
      totalScore: this.calculateTotalScore(),
      history: this.history
    }
  }

  // 超时计时器
  _startTimeoutTimer() {
    this._stopTimeoutTimer()

    const currentStep = this.getCurrentStep()
    if (currentStep?.constraints?.timeout) {
      this.timer = setTimeout(() => {
        this._failStep(currentStep.id, '步骤超时')
      }, currentStep.constraints.timeout)
    }
  }

  _stopTimeoutTimer() {
    if (this.timer) {
      clearTimeout(this.timer)
      this.timer = null
    }
  }

  // 事件监听
  on(event, callback) {
    if (!this.eventListeners.has(event)) {
      this.eventListeners.set(event, [])
    }
    this.eventListeners.get(event).push(callback)
  }

  _emit(event, data) {
    this.history.push({ event, data, timestamp: Date.now() })

    const listeners = this.eventListeners.get(event)
    if (listeners) {
      listeners.forEach(callback => callback(data))
    }
  }

  // 重置状态机
  reset() {
    this._stopTimeoutTimer()
    this.currentState = 'idle'
    this.currentStepIndex = 0
    this.stepStates.clear()
    this.history = []
    this.violations = []
    this.startTime = null
    this.endTime = null
    this._initializeStepStates()
  }

  // 导出状态用于持久化
  exportState() {
    return {
      sop: this.sop,
      currentState: this.currentState,
      currentStepIndex: this.currentStepIndex,
      stepStates: Object.fromEntries(this.stepStates),
      violations: this.violations,
      startTime: this.startTime,
      endTime: this.endTime,
      history: this.history
    }
  }

  // 从导出状态恢复
  static fromExportedState(exportedState) {
    const machine = new SOPStateMachine(exportedState.sop)
    machine.currentState = exportedState.currentState
    machine.currentStepIndex = exportedState.currentStepIndex
    machine.stepStates = new Map(Object.entries(exportedState.stepStates))
    machine.violations = exportedState.violations
    machine.startTime = exportedState.startTime
    machine.endTime = exportedState.endTime
    machine.history = exportedState.history

    return machine
  }
}

// SOP 执行器 - 整合状态机和事件检测
export class SOPExecutor {
  constructor(sopDefinition, detectionService) {
    this.sop = sopDefinition
    this.detectionService = detectionService
    this.stateMachine = new SOPStateMachine(sopDefinition)
    this.isRunning = false
  }

  // 开始执行SOP
  async start() {
    this.isRunning = true
    this.stateMachine.start()

    // 注册事件监听
    this.stateMachine.on('step_completed', (data) => {
      console.log(`[SOPExecutor] 步骤完成: ${data.step}, 得分: ${data.score}`)
    })

    this.stateMachine.on('step_failed', (data) => {
      console.warn(`[SOPExecutor] 步骤失败: ${data.step}, 原因: ${data.reason}`)
    })

    this.stateMachine.on('event_detected', (data) => {
      console.log(`[SOPExecutor] 事件检测: ${data.step} -> ${data.event.type}`)
    })

    // 开始监听检测事件
    this._startDetectionLoop()

    return this.stateMachine.getState()
  }

  // 停止执行
  stop() {
    this.isRunning = false
    this.stateMachine.stop()
    return this.stateMachine.getState()
  }

  // 暂停执行
  pause() {
    this.stateMachine.pause()
  }

  // 恢复执行
  resume() {
    this.stateMachine.resume()
  }

  // 检测循环
  _startDetectionLoop() {
    const checkInterval = setInterval(() => {
      if (!this.isRunning) {
        clearInterval(checkInterval)
        return
      }

      // 从检测服务获取最新事件
      const events = this.detectionService.getRecentEvents()
      events.forEach(event => {
        this.stateMachine.handleDetectedEvent(event)
      })
    }, 500) // 每500ms检查一次
  }

  // 获取当前状态
  getState() {
    return this.stateMachine.getState()
  }

  // 获取总分
  getTotalScore() {
    return this.stateMachine.calculateTotalScore()
  }

  // 获取违规列表
  getViolations() {
    return this.stateMachine.getViolations()
  }
}

export default {
  SOPStateMachine,
  SOPExecutor
}
