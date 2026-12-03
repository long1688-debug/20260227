/**
 * Graph State Machine - 图状状态机引擎
 *
 * 功能：
 * 1. 从SOP DSL定义构建ExecutionGraph（支持线性/分支/循环）
 * 2. 图遍历引擎：节点求值→条件判断→分支选择→节点执行→完成验证→下一节点
 * 3. 条件跳转（skip/goto）、if-else分支、loop循环
 * 4. 状态导出/导入，兼容旧版SOPStateMachine格式
 * 5. 事件监听机制（stepActivated/stepCompleted/stepSkipped/branchTaken/loopIteration/violationDetected）
 */

import { ConditionEngine } from './conditionEngine.js'

// ============================================================
// 图数据结构定义
// ============================================================

class GraphNode {
  constructor(stepId, nodeType, isBranchPoint = false) {
    this.stepId = stepId
    this.nodeType = nodeType
    this.isBranchPoint = isBranchPoint
  }
}

class GraphEdge {
  constructor(fromStepId, toStepId, edgeType = 'SEQUENTIAL', conditionId = null) {
    this.fromStepId = fromStepId
    this.toStepId = toStepId
    this.edgeType = edgeType
    this.conditionId = conditionId
  }
}

class ExecutionGraph {
  constructor() {
    this.nodes = new Map()
    this.edges = []
    this.startNodeId = null
    this.endNodeIds = []
  }

  addNode(node) {
    this.nodes.set(node.stepId, node)
    if (this.startNodeId === null) {
      this.startNodeId = node.stepId
    }
  }

  addEdge(edge) {
    this.edges.push(edge)
  }

  getOutgoingEdges(nodeId) {
    return this.edges.filter(e => e.fromStepId === nodeId)
  }

  getIncomingEdges(nodeId) {
    return this.edges.filter(e => e.toStepId === nodeId)
  }

  getNode(nodeId) {
    return this.nodes.get(nodeId)
  }

  hasNode(nodeId) {
    return this.nodes.has(nodeId)
  }

  getAllNodeIds() {
    return Array.from(this.nodes.keys())
  }

  serialize() {
    return {
      nodes: Array.from(this.nodes.entries()).map(([id, node]) => ({
        stepId: id,
        nodeType: node.nodeType,
        isBranchPoint: node.isBranchPoint
      })),
      edges: this.edges.map(e => ({
        fromStepId: e.fromStepId,
        toStepId: e.toStepId,
        edgeType: e.edgeType,
        conditionId: e.conditionId
      })),
      startNodeId: this.startNodeId,
      endNodeIds: this.endNodeIds
    }
  }

  static deserialize(data) {
    const graph = new ExecutionGraph()
    data.nodes.forEach(n => {
      graph.addNode(new GraphNode(n.stepId, n.nodeType, n.isBranchPoint))
    })
    data.edges.forEach(e => {
      graph.addEdge(new GraphEdge(e.fromStepId, e.toStepId, e.edgeType, e.conditionId))
    })
    graph.startNodeId = data.startNodeId
    graph.endNodeIds = data.endNodeIds || []
    return graph
  }
}

// ============================================================
// 图构建器 - 从SopDefinition构建ExecutionGraph
// ============================================================

class GraphBuilder {
  static build(sopDefinition) {
    const graph = new ExecutionGraph()
    const steps = sopDefinition.steps

    if (steps.length === 0) {
      return graph
    }

    steps.forEach(step => {
      const isBranchPoint = step.branches && step.branches.length > 0
      graph.addNode(new GraphNode(step.id, step.nodeType || 'required', isBranchPoint))
    })

    for (let i = 0; i < steps.length; i++) {
      const step = steps[i]
      const hasBranches = step.branches && step.branches.length > 0
      const hasLoop = step.loop !== null && step.loop !== undefined

      if (hasBranches) {
        step.branches.forEach(branch => {
          if (branch.action === 'skip') {
            if (i + 1 < steps.length) {
              graph.addEdge(new GraphEdge(step.id, steps[i + 1].id, 'CONDITIONAL', branch.conditionId))
            }
          } else if (branch.action === 'goto') {
            graph.addEdge(new GraphEdge(step.id, branch.targetStepId, 'CONDITIONAL', branch.conditionId))
          } else if (branch.action === 'if-else') {
            graph.addEdge(new GraphEdge(step.id, branch.targetStepId, 'CONDITIONAL', branch.conditionId))
            graph.addEdge(new GraphEdge(step.id, branch.elseStepId, 'CONDITIONAL', branch.conditionId + '_else'))
          }
        })
        if (i + 1 < steps.length) {
          graph.addEdge(new GraphEdge(step.id, steps[i + 1].id, 'SEQUENTIAL'))
        }
      } else if (hasLoop) {
        graph.addEdge(new GraphEdge(step.id, step.id, 'LOOP_BACK'))
        if (i + 1 < steps.length) {
          graph.addEdge(new GraphEdge(step.id, steps[i + 1].id, 'SEQUENTIAL'))
        }
      } else {
        if (i + 1 < steps.length) {
          graph.addEdge(new GraphEdge(step.id, steps[i + 1].id, 'SEQUENTIAL'))
        } else {
          graph.endNodeIds.push(step.id)
        }
      }
    }

    if (graph.endNodeIds.length === 0 && steps.length > 0) {
      const lastStep = steps[steps.length - 1]
      if (!graph.endNodeIds.includes(lastStep.id)) {
        graph.endNodeIds.push(lastStep.id)
      }
    }

    return graph
  }
}

// ============================================================
// 节点状态定义
// ============================================================

class NodeState {
  constructor(stepId) {
    this.stepId = stepId
    this.status = 'pending'
    this.startTime = null
    this.endTime = null
    this.events = []
    this.detectedEvents = []
    this.score = 0
    this.violations = []
    this.result = null
    this.loopIteration = 0
    this.branchHistory = []
  }
}

// ============================================================
// 图状状态机引擎
// ============================================================

export class GraphStateMachine {
  constructor(sopDefinition) {
    this.sop = sopDefinition
    this.graph = GraphBuilder.build(sopDefinition)
    this.conditionEngine = new ConditionEngine()
    this.currentState = 'idle'
    this.currentNodeId = null
    this.nodeStates = new Map()
    this.history = []
    this.violations = []
    this.startTime = null
    this.endTime = null
    this.timer = null
    this.eventListeners = new Map()
    this.executionPath = []
    this.snapshotStack = []

    this._initializeNodeStates()
  }

  _initializeNodeStates() {
    this.sop.steps.forEach(step => {
      this.nodeStates.set(step.id, new NodeState(step.id))
    })
  }

  start() {
    if (this.currentState !== 'idle') {
      throw new Error('状态机不在idle状态，无法启动')
    }

    this.currentState = 'running'
    this.startTime = Date.now()
    this.currentNodeId = this.graph.startNodeId

    const startNode = this.graph.getNode(this.currentNodeId)
    if (startNode && startNode.nodeType === 'required') {
      this._checkLockControl(this.currentNodeId)
    }

    this._activateNode(this.currentNodeId)
    this._emit('start', { sop: this.sop, timestamp: this.startTime })
    this._startTimeoutTimer()

    return this.getState()
  }

  pause() {
    if (this.currentState !== 'running') {
      throw new Error('状态机不在running状态，无法暂停')
    }
    this.currentState = 'paused'
    this._stopTimeoutTimer()
    this._emit('pause', { timestamp: Date.now() })
    return this.getState()
  }

  resume() {
    if (this.currentState !== 'paused') {
      throw new Error('状态机不在paused状态，无法恢复')
    }
    this.currentState = 'running'
    this._startTimeoutTimer()
    this._emit('resume', { timestamp: Date.now() })
    return this.getState()
  }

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

  handleDetectedEvent(event) {
    if (this.currentState !== 'running') {
      return { accepted: false, reason: '状态机不在运行状态' }
    }

    const currentStep = this._getCurrentStep()
    if (!currentStep) {
      return { accepted: false, reason: '没有当前步骤' }
    }

    const nodeState = this.nodeStates.get(this.currentNodeId)

    const matchedEvent = currentStep.events.find(e =>
      e.type === event.type &&
      (e.parameters?.objectClass === event.parameters?.objectClass ||
        e.parameters?.poseName === event.parameters?.poseName ||
        e.parameters?.toolName === event.parameters?.toolName ||
        e.parameters?.gestureName === event.parameters?.gestureName ||
        e.parameters?.keyword === event.parameters?.keyword)
    )

    if (!matchedEvent) {
      return { accepted: false, reason: '事件不匹配当前步骤' }
    }

    if (event.confidence < matchedEvent.confidence) {
      return { accepted: false, reason: `置信度不足: ${event.confidence} < ${matchedEvent.confidence}` }
    }

    nodeState.detectedEvents.push({
      ...event,
      detectedAt: Date.now(),
      matchedEvent: matchedEvent.id
    })

    if (this._checkStepCompletion(currentStep, nodeState)) {
      this._completeNode(this.currentNodeId)
    }

    this._emit('event_detected', {
      step: this.currentNodeId,
      event,
      timestamp: Date.now()
    })

    return { accepted: true, step: this.currentNodeId }
  }

  _checkStepCompletion(step, nodeState) {
    if (step.events && step.events.length > 0) {
      const detectedEventIds = new Set(nodeState.detectedEvents.map(e => e.matchedEvent))
      const requiredEventIds = new Set(step.events.map(e => e.id))
      return [...requiredEventIds].every(id => detectedEventIds.has(id))
    }
    return false
  }

  _completeNode(nodeId) {
    const nodeState = this.nodeStates.get(nodeId)
    nodeState.status = 'completed'
    nodeState.endTime = Date.now()
    nodeState.score = this._calculateStepScore(nodeId)

    this.executionPath.push(nodeId)

    this._emit('step_completed', {
      step: nodeId,
      score: nodeState.score,
      timestamp: Date.now()
    })

    this._advanceFromNode(nodeId)
  }

  _advanceFromNode(nodeId) {
    const step = this.sop.steps.find(s => s.id === nodeId)
    if (!step) {return}

    if (step.loop) {
      const shouldContinueLoop = this._checkLoopCondition(step, nodeId)
      if (shouldContinueLoop) {
        this._emit('loopIteration', {
          step: nodeId,
          iteration: this.nodeStates.get(nodeId).loopIteration,
          timestamp: Date.now()
        })
        this._activateNode(nodeId)
        return
      }
    }

    if (step.branches && step.branches.length > 0) {
      const nextNodeId = this._evaluateBranches(step, nodeId)
      if (nextNodeId) {
        this._emit('branchTaken', {
          from: nodeId,
          to: nextNodeId,
          timestamp: Date.now()
        })
        this.currentNodeId = nextNodeId
        this._activateNode(nextNodeId)
        return
      }
    }

    const outgoingEdges = this.graph.getOutgoingEdges(nodeId)
    const sequentialEdge = outgoingEdges.find(e => e.edgeType === 'SEQUENTIAL')
    if (sequentialEdge) {
      this.currentNodeId = sequentialEdge.toStepId
      this._activateNode(this.currentNodeId)
    } else {
      if (this.graph.endNodeIds.includes(nodeId)) {
        this.stop()
      } else {
        const anyEdge = outgoingEdges.find(e => e.edgeType !== 'LOOP_BACK')
        if (anyEdge) {
          this.currentNodeId = anyEdge.toStepId
          this._activateNode(this.currentNodeId)
        } else {
          this.stop()
        }
      }
    }
  }

  _checkLoopCondition(step, nodeId) {
    const nodeState = this.nodeStates.get(nodeId)
    nodeState.loopIteration++

    if (step.loop.type === 'count_loop') {
      if (nodeState.loopIteration >= step.loop.maxIterations) {
        return false
      }
      return true
    }

    if (step.loop.type === 'condition_loop') {
      if (nodeState.loopIteration >= (step.loop.maxIterations || 100)) {
        return false
      }
      const shouldExit = this.conditionEngine.evaluate(step.loop.exitCondition, this._buildExecutionContext())
      return !shouldExit
    }

    return false
  }

  _evaluateBranches(step, nodeId) {
    const executionContext = this._buildExecutionContext()

    for (const branch of step.branches) {
      const condition = step.conditions?.find(c => c.id === branch.conditionId)
      if (!condition) {continue}

      const result = this.conditionEngine.evaluate(condition.expression, executionContext)

      if (branch.action === 'skip' && result) {
        this._skipNode(nodeId)
        const outgoingEdges = this.graph.getOutgoingEdges(nodeId)
        const seqEdge = outgoingEdges.find(e => e.edgeType === 'SEQUENTIAL')
        return seqEdge ? seqEdge.toStepId : null
      }

      if (branch.action === 'goto' && result) {
        return branch.targetStepId
      }

      if (branch.action === 'if-else') {
        if (result) {
          return branch.targetStepId
        } else {
          return branch.elseStepId
        }
      }
    }

    const outgoingEdges = this.graph.getOutgoingEdges(nodeId)
    const seqEdge = outgoingEdges.find(e => e.edgeType === 'SEQUENTIAL')
    return seqEdge ? seqEdge.toStepId : null
  }

  _skipNode(nodeId) {
    const nodeState = this.nodeStates.get(nodeId)
    nodeState.status = 'skipped'
    nodeState.endTime = Date.now()
    this.executionPath.push(nodeId)
    this._emit('stepSkipped', { step: nodeId, timestamp: Date.now() })
  }

  _activateNode(nodeId) {
    const nodeState = this.nodeStates.get(nodeId)
    if (!nodeState) {return}

    const node = this.graph.getNode(nodeId)
    if (node && node.nodeType === 'required') {
      this._checkLockControl(nodeId)
    }

    if (nodeState.status === 'skipped') {
      this._advanceFromNode(nodeId)
      return
    }

    nodeState.status = 'active'
    nodeState.startTime = Date.now()

    this._startTimeoutTimer()

    this._emit('stepActivated', { step: nodeId, timestamp: Date.now() })
  }

  _checkLockControl(nodeId) {
    const step = this.sop.steps.find(s => s.id === nodeId)
    if (!step || !step.lockControl || !step.lockControl.isLocked) {return}

    const executionContext = this._buildExecutionContext()
    const allConditionsMet = step.lockControl.unlockConditions.every(expr =>
      this.conditionEngine.evaluate(expr, executionContext)
    )

    if (!allConditionsMet) {
      this._failNode(nodeId, '节点锁控未解锁')
    }
  }

  _failNode(nodeId, reason) {
    const nodeState = this.nodeStates.get(nodeId)
    nodeState.status = 'failed'
    nodeState.endTime = Date.now()
    nodeState.score = 0
    nodeState.violations.push({ reason, timestamp: Date.now() })

    this.violations.push({ step: nodeId, reason, timestamp: Date.now() })

    this._emit('violationDetected', { step: nodeId, reason, timestamp: Date.now() })
    this._emit('step_failed', { step: nodeId, reason, timestamp: Date.now() })
  }

  _buildExecutionContext() {
    const ctx = { stepStates: {} }
    this.nodeStates.forEach((state, stepId) => {
      ctx.stepStates[stepId] = {
        status: state.status,
        score: state.score,
        result: state.result,
        detectedEvents: state.detectedEvents
      }
    })
    return ctx
  }

  _getCurrentStep() {
    return this.sop.steps.find(s => s.id === this.currentNodeId)
  }

  _calculateStepScore(stepId) {
    const step = this.sop.steps.find(s => s.id === stepId)
    const nodeState = this.nodeStates.get(stepId)
    if (!step || !nodeState) {return 0}

    const scoring = step.scoring || { weight: 10, deduction: 0, veto: false, tolerance: 0 }

    if (scoring.veto && nodeState.status === 'failed') {
      return 0
    }

    let score = scoring.weight
    if (nodeState.violations.length > 0) {
      score -= scoring.deduction * nodeState.violations.length
    }
    if (scoring.tolerance > 0) {
      const timeTaken = nodeState.endTime - nodeState.startTime
      if (step.constraints?.timeout && timeTaken > step.constraints.timeout) {
        score -= scoring.tolerance
      }
    }

    return Math.max(0, score)
  }

  calculateTotalScore() {
    let totalScore = 0
    let maxScore = 0

    this.sop.steps.forEach(step => {
      const scoring = step.scoring || { weight: 10 }
      maxScore += scoring.weight
      const nodeState = this.nodeStates.get(step.id)
      if (nodeState && nodeState.status === 'completed') {
        totalScore += nodeState.score
      }
    })

    return maxScore > 0 ? (totalScore / maxScore) * 100 : 0
  }

  hasViolations() {
    return this.violations.length > 0
  }

  getViolations() {
    return [...this.violations]
  }

  getCurrentStep() {
    return this._getCurrentStep()
  }

  getStepState(stepId) {
    return this.nodeStates.get(stepId)
  }

  getState() {
    return {
      currentState: this.currentState,
      currentNodeId: this.currentNodeId,
      currentStep: this.getCurrentStep(),
      stepStates: Object.fromEntries(
        Array.from(this.nodeStates.entries()).map(([id, state]) => [id, {
          status: state.status,
          startTime: state.startTime,
          endTime: state.endTime,
          events: state.events,
          detectedEvents: state.detectedEvents,
          score: state.score,
          violations: state.violations,
          result: state.result,
          loopIteration: state.loopIteration,
          branchHistory: state.branchHistory
        }])
      ),
      violations: this.violations,
      startTime: this.startTime,
      endTime: this.endTime,
      duration: this.endTime ? this.endTime - this.startTime : (this.startTime ? Date.now() - this.startTime : 0),
      totalScore: this.calculateTotalScore(),
      history: this.history,
      executionPath: this.executionPath,
      graph: this.graph.serialize()
    }
  }

  _startTimeoutTimer() {
    this._stopTimeoutTimer()
    const currentStep = this.getCurrentStep()
    if (currentStep?.constraints?.timeout) {
      this.timer = setTimeout(() => {
        this._failNode(this.currentNodeId, '步骤超时')
      }, currentStep.constraints.timeout)
    }
  }

  _stopTimeoutTimer() {
    if (this.timer) {
      clearTimeout(this.timer)
      this.timer = null
    }
  }

  on(event, callback) {
    if (!this.eventListeners.has(event)) {
      this.eventListeners.set(event, [])
    }
    this.eventListeners.get(event).push(callback)
  }

  off(event, callback) {
    const listeners = this.eventListeners.get(event)
    if (listeners) {
      const idx = listeners.indexOf(callback)
      if (idx !== -1) {listeners.splice(idx, 1)}
    }
  }

  _emit(event, data) {
    this.history.push({ event, data, timestamp: Date.now() })
    const listeners = this.eventListeners.get(event)
    if (listeners) {
      listeners.forEach(callback => callback(data))
    }
  }

  reset() {
    this._stopTimeoutTimer()
    this.currentState = 'idle'
    this.currentNodeId = null
    this.nodeStates.clear()
    this.history = []
    this.violations = []
    this.startTime = null
    this.endTime = null
    this.executionPath = []
    this.snapshotStack = []
    this._initializeNodeStates()
  }

  exportState() {
    return {
      sop: this.sop,
      currentState: this.currentState,
      currentNodeId: this.currentNodeId,
      stepStates: Object.fromEntries(this.nodeStates),
      violations: this.violations,
      startTime: this.startTime,
      endTime: this.endTime,
      history: this.history,
      executionPath: this.executionPath,
      graph: this.graph.serialize()
    }
  }

  static fromExportedState(exportedState) {
    const machine = new GraphStateMachine(exportedState.sop)
    machine.currentState = exportedState.currentState
    machine.currentNodeId = exportedState.currentNodeId
    machine.nodeStates = new Map(Object.entries(exportedState.stepStates))
    machine.violations = exportedState.violations || []
    machine.startTime = exportedState.startTime
    machine.endTime = exportedState.endTime
    machine.history = exportedState.history || []
    machine.executionPath = exportedState.executionPath || []
    if (exportedState.graph) {
      machine.graph = ExecutionGraph.deserialize(exportedState.graph)
    }
    return machine
  }
}

// ============================================================
// SOPStateMachine 兼容适配层
// ============================================================

export class SOPStateMachineCompat {
  constructor(sopDefinition) {
    this.graphMachine = new GraphStateMachine(sopDefinition)
    this.sop = sopDefinition
    this._currentStepIndex = 0
  }

  get currentState() { return this.graphMachine.currentState }
  get currentStepIndex() {
    if (this.graphMachine.currentNodeId) {
      return this.sop.steps.findIndex(s => s.id === this.graphMachine.currentNodeId)
    }
    return this._currentStepIndex
  }
  get stepStates() { return this.graphMachine.nodeStates }
  get history() { return this.graphMachine.history }
  get violations() { return this.graphMachine.violations }
  get startTime() { return this.graphMachine.startTime }
  get endTime() { return this.graphMachine.endTime }
  get timer() { return this.graphMachine.timer }
  get eventListeners() { return this.graphMachine.eventListeners }

  start() { return this.graphMachine.start() }
  pause() { return this.graphMachine.pause() }
  resume() { return this.graphMachine.resume() }
  stop() { return this.graphMachine.stop() }
  handleDetectedEvent(event) { return this.graphMachine.handleDetectedEvent(event) }
  hasViolations() { return this.graphMachine.hasViolations() }
  getViolations() { return this.graphMachine.getViolations() }
  getCurrentStep() { return this.graphMachine.getCurrentStep() }
  getStepState(stepId) { return this.graphMachine.getStepState(stepId) }
  getState() { return this.graphMachine.getState() }
  calculateTotalScore() { return this.graphMachine.calculateTotalScore() }
  on(event, callback) { return this.graphMachine.on(event, callback) }
  reset() { return this.graphMachine.reset() }

  exportState() { return this.graphMachine.exportState() }

  static fromExportedState(exportedState) {
    const compat = new SOPStateMachineCompat(exportedState.sop)
    compat.graphMachine = GraphStateMachine.fromExportedState(exportedState)
    return compat
  }
}

export default {
  GraphStateMachine,
  GraphBuilder,
  ExecutionGraph,
  GraphNode,
  GraphEdge,
  NodeState,
  SOPStateMachineCompat
}
