/**
 * Node Control Extension - 节点管控扩展
 *
 * 功能：
 * 1. 强制/可选节点类型逻辑（required节点必须完成才能推进，optional节点可跳过）
 * 2. 强制节点顺序锁控（硬约束：unlockConditions满足才能解锁）
 * 3. 步骤回溯机制（rollbackToStep：暂停→回溯→恢复，保留快照）
 * 4. 设备故障检测和处理流程（摄像头断连、推理服务异常→自动暂停→告警→恢复）
 */

import { ConditionEngine } from './conditionEngine.js'

export class NodeControlManager {
  constructor(graphStateMachine) {
    this.gsm = graphStateMachine
    this.conditionEngine = new ConditionEngine()
    this.snapshots = new Map()
    this.faultHandlers = new Map()
    this._heartbeatTimer = null
    this._heartbeatInterval = 5000
    this._lastHeartbeat = Date.now()
  }

  /**
   * 检查节点是否可以激活（考虑锁控）
   */
  canActivateNode(nodeId) {
    const step = this.gsm.sop.steps.find(s => s.id === nodeId)
    if (!step) {return false}

    if (step.nodeType === 'optional') {
      return true
    }

    if (!step.lockControl || !step.lockControl.isLocked) {
      return true
    }

    const ctx = this.gsm._buildExecutionContext()
    return step.lockControl.unlockConditions.every(expr =>
      this.conditionEngine.evaluate(expr, ctx)
    )
  }

  /**
   * 验证强制节点是否满足解锁条件
   */
  validateUnlockConditions(nodeId) {
    const step = this.gsm.sop.steps.find(s => s.id === nodeId)
    if (!step || !step.lockControl || !step.lockControl.isLocked) {
      return { unlocked: true, failedConditions: [] }
    }

    const ctx = this.gsm._buildExecutionContext()
    const failedConditions = []

    step.lockControl.unlockConditions.forEach(expr => {
      if (!this.conditionEngine.evaluate(expr, ctx)) {
        failedConditions.push(expr)
      }
    })

    return {
      unlocked: failedConditions.length === 0,
      failedConditions
    }
  }

  /**
   * 步骤回溯机制：暂停→回溯→恢复
   */
  rollbackToStep(stepId) {
    if (this.gsm.currentState !== 'running' && this.gsm.currentState !== 'paused') {
      throw new Error(`当前状态${this.gsm.currentState}不支持回溯`)
    }

    const targetStep = this.gsm.sop.steps.find(s => s.id === stepId)
    if (!targetStep) {
      throw new Error(`步骤${stepId}不存在`)
    }

    if (targetStep.lockControl && !targetStep.lockControl.allowRollback) {
      throw new Error(`步骤${stepId}不允许回溯（锁控配置禁止回溯）`)
    }

    const snapshot = this._takeSnapshot()
    this.snapshots.set(`rollback_${Date.now()}`, snapshot)

    const wasRunning = this.gsm.currentState === 'running'
    if (wasRunning) {
      this.gsm.pause()
    }

    const targetIndex = this.gsm.sop.steps.findIndex(s => s.id === stepId)
    for (let i = targetIndex; i < this.gsm.sop.steps.length; i++) {
      const step = this.gsm.sop.steps[i]
      const nodeState = this.gsm.nodeStates.get(step.id)
      if (nodeState) {
        nodeState.status = 'pending'
        nodeState.startTime = null
        nodeState.endTime = null
        nodeState.detectedEvents = []
        nodeState.score = 0
        nodeState.violations = []
        nodeState.result = null
        nodeState.loopIteration = 0
        nodeState.branchHistory = []
      }
    }

    this.gsm.currentNodeId = stepId
    this.gsm._activateNode(stepId)

    if (wasRunning) {
      this.gsm.resume()
    }

    this.gsm._emit('rollback', {
      targetStep: stepId,
      timestamp: Date.now(),
      snapshotKey: `rollback_${Date.now()}`
    })

    return this.gsm.getState()
  }

  /**
   * 获取回溯快照
   */
  getSnapshot(key) {
    return this.snapshots.get(key)
  }

  /**
   * 恢复到回溯前的状态
   */
  restoreFromSnapshot(key) {
    const snapshot = this.snapshots.get(key)
    if (!snapshot) {
      throw new Error(`快照${key}不存在`)
    }

    this.gsm.currentState = snapshot.currentState
    this.gsm.currentNodeId = snapshot.currentNodeId
    this.gsm.nodeStates = new Map(Object.entries(snapshot.stepStates))
    this.gsm.violations = snapshot.violations
    this.gsm.executionPath = snapshot.executionPath

    this.gsm._emit('restore', { snapshotKey: key, timestamp: Date.now() })

    return this.gsm.getState()
  }

  _takeSnapshot() {
    return {
      currentState: this.gsm.currentState,
      currentNodeId: this.gsm.currentNodeId,
      stepStates: Object.fromEntries(this.gsm.nodeStates),
      violations: [...this.gsm.violations],
      executionPath: [...this.gsm.executionPath],
      timestamp: Date.now()
    }
  }

  /**
   * 设备故障检测：注册故障处理器
   */
  registerFaultHandler(faultType, handler) {
    this.faultHandlers.set(faultType, handler)
  }

  /**
   * 检测设备故障
   */
  detectFault(faultType, faultData = {}) {
    const handler = this.faultHandlers.get(faultType)
    if (handler) {
      handler(faultData)
    }

    if (this.gsm.currentState === 'running') {
      this.gsm.pause()
    }

    this.gsm._emit('faultDetected', {
      faultType,
      faultData,
      timestamp: Date.now()
    })

    this._takeSnapshot()
    this.snapshots.set(`fault_${Date.now()}`, this._takeSnapshot())
  }

  /**
   * 故障恢复
   */
  recoverFromFault() {
    if (this.gsm.currentState === 'paused') {
      this.gsm.resume()
      this.gsm._emit('faultRecovered', { timestamp: Date.now() })
    }
  }

  /**
   * 心跳检测：监控摄像头和推理服务连接状态
   */
  startHeartbeat(checkFn) {
    this._heartbeatTimer = setInterval(() => {
      const isHealthy = checkFn()
      if (!isHealthy) {
        this.detectFault('connection_lost', { lastHeartbeat: this._lastHeartbeat })
      }
      this._lastHeartbeat = Date.now()
    }, this._heartbeatInterval)
  }

  stopHeartbeat() {
    if (this._heartbeatTimer) {
      clearInterval(this._heartbeatTimer)
      this._heartbeatTimer = null
    }
  }

  /**
   * 获取节点管控状态摘要
   */
  getNodeControlStatus() {
    const status = {
      currentNodeId: this.gsm.currentNodeId,
      lockStatus: {},
      rollbackAvailable: [],
      faultStatus: 'normal'
    }

    this.gsm.sop.steps.forEach(step => {
      if (step.lockControl && step.lockControl.isLocked) {
        const validation = this.validateUnlockConditions(step.id)
        status.lockStatus[step.id] = {
          isLocked: !validation.unlocked,
          failedConditions: validation.failedConditions,
          allowRollback: step.lockControl.allowRollback
        }
      }
      if (!step.lockControl || step.lockControl.allowRollback) {
        status.rollbackAvailable.push(step.id)
      }
    })

    if (this.gsm.currentState === 'paused') {
      status.faultStatus = 'paused'
    }

    return status
  }
}

export default {
  NodeControlManager
}
