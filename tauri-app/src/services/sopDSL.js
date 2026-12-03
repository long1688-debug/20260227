/**
 * SOP DSL (Domain Specific Language) - 标准操作程序领域特定语言
 *
 * 功能：
 * 1. 定义SOP的原子步骤和动作
 * 2. 定义每个动作的可观测信号（事件）
 * 3. 定义约束（顺序、依赖、禁忌、参数、超时）
 * 4. 定义评分规则（权重、扣分、一票否决、容差）
 * 5. 序列化和反序列化（支持导入导出）
 * 6. 支持节点类型（强制/可选）、条件分支、循环、锁控
 * 7. 支持四维度评分配置（教师主观/过程评价/数据结果/扣分项）
 */

// ============================================================
// 数据结构类型定义
// ============================================================

/**
 * ConditionExpression - 条件表达式定义
 * @typedef {Object} ConditionExpression
 * @property {string} id - 条件ID
 * @property {'data_condition'|'status_condition'|'composite_condition'} type - 条件类型
 * @property {string} expression - 条件表达式（如 "${step_3.result.voltage} > 220"）
 * @property {string} description - 条件描述
 */

/**
 * BranchDefinition - 分支跳转定义
 * @typedef {Object} BranchDefinition
 * @property {string} id - 分支ID
 * @property {string} conditionId - 关联的条件表达式ID
 * @property {'skip'|'goto'|'if-else'} action - 分支动作类型
 * @property {string} [targetStepId] - goto/if-else 的目标步骤ID
 * @property {string} [elseStepId] - if-else 的 else 分支目标步骤ID
 * @property {string} description - 分支描述
 */

/**
 * LoopDefinition - 循环控制定义
 * @typedef {Object} LoopDefinition
 * @property {'count_loop'|'condition_loop'} type - 循环类型
 * @property {number} [maxIterations] - count_loop 的最大迭代次数
 * @property {string} [exitCondition] - condition_loop 的退出条件表达式
 * @property {number} [currentIteration] - 当前迭代次数（运行时状态）
 * @property {string} description - 循环描述
 */

/**
 * LockControl - 锁控配置
 * @typedef {Object} LockControl
 * @property {boolean} isLocked - 是否锁定
 * @property {string[]} unlockConditions - 解锁条件表达式数组
 * @property {boolean} allowRollback - 是否允许回溯
 */

/**
 * DeductionItem - 扣分项定义
 * @typedef {Object} DeductionItem
 * @property {string} id - 扣分项ID
 * @property {'SAFETY_VIOLATION'|'OPERATION_IMPROPER'|'SEQUENCE_ERROR'} category - 扣分类别
 * @property {string} description - 扣分描述
 * @property {number} deductionValue - 扣分值
 * @property {string} [relatedStepId] - 关联步骤ID
 */

/**
 * ScoringConfig - 四维度评分配置
 * @typedef {Object} ScoringConfig
 * @property {string[]} dimensions - 评分维度列表
 * @property {{teacherWeight: number, processWeight: number, dataWeight: number}} weights - 权重配置（总和=100）
 * @property {DeductionItem[]} deductionItems - 扣分项列表
 */

// ============================================================
// SOP DSL Schema 验证器
// ============================================================

export class SOPDSLValidator {
  static validate(sopDefinition) {
    const errors = []

    if (!sopDefinition.id) {errors.push('缺少SOP ID')}
    if (!sopDefinition.name) {errors.push('缺少SOP名称')}
    if (!sopDefinition.version) {errors.push('缺少版本号')}
    if (!sopDefinition.steps || !Array.isArray(sopDefinition.steps)) {
      errors.push('缺少步骤定义或步骤不是数组')
      return { valid: false, errors }
    }

    const stepIds = new Set(sopDefinition.steps.map(s => s.id))

    sopDefinition.steps.forEach((step, index) => {
      if (!step.id) {errors.push(`步骤${index + 1}缺少ID`)}
      if (!step.name) {errors.push(`步骤${index + 1}缺少名称`)}
      if (!step.events || !Array.isArray(step.events)) {
        errors.push(`步骤${index + 1}缺少事件定义`)
      }

      if (step.constraints) {
        this.validateConstraints(step.constraints, index, errors)
      }

      if (step.scoring) {
        this.validateScoring(step.scoring, index, errors)
      }

      if (step.nodeType !== undefined) {
        this.validateNodeType(step.nodeType, index, errors)
      }

      if (step.conditions) {
        this.validateConditions(step.conditions, index, errors)
      }

      if (step.branches) {
        this.validateBranches(step.branches, index, errors, stepIds)
      }

      if (step.loop) {
        this.validateLoop(step.loop, index, errors)
      }

      if (step.lockControl) {
        this.validateLockControl(step.lockControl, index, errors)
      }
    })

    if (sopDefinition.scoringConfig) {
      this.validateScoringConfig(sopDefinition.scoringConfig, errors)
    }

    return {
      valid: errors.length === 0,
      errors
    }
  }

  static validateConstraints(constraints, stepIndex, errors) {
    if (constraints.sequence && !Array.isArray(constraints.sequence)) {
      errors.push(`步骤${stepIndex + 1}的sequence约束必须是数组`)
    }
    if (constraints.dependencies && !Array.isArray(constraints.dependencies)) {
      errors.push(`步骤${stepIndex + 1}的dependencies约束必须是数组`)
    }
    if (constraints.forbidden && !Array.isArray(constraints.forbidden)) {
      errors.push(`步骤${stepIndex + 1}的forbidden约束必须是数组`)
    }
    if (constraints.timeout && (typeof constraints.timeout !== 'number' || constraints.timeout <= 0)) {
      errors.push(`步骤${stepIndex + 1}的timeout必须是正数`)
    }
  }

  static validateScoring(scoring, stepIndex, errors) {
    if (scoring.weight !== undefined && (typeof scoring.weight !== 'number' || scoring.weight < 0 || scoring.weight > 100)) {
      errors.push(`步骤${stepIndex + 1}的weight必须在0-100之间`)
    }
    if (scoring.veto !== undefined && typeof scoring.veto !== 'boolean') {
      errors.push(`步骤${stepIndex + 1}的veto必须是布尔值`)
    }
    if (scoring.tolerance !== undefined && typeof scoring.tolerance !== 'number') {
      errors.push(`步骤${stepIndex + 1}的tolerance必须是数字`)
    }
  }

  static validateNodeType(nodeType, stepIndex, errors) {
    if (!['required', 'optional'].includes(nodeType)) {
      errors.push(`步骤${stepIndex + 1}的nodeType必须是 "required" 或 "optional"`)
    }
  }

  static validateConditions(conditions, stepIndex, errors) {
    if (!Array.isArray(conditions)) {
      errors.push(`步骤${stepIndex + 1}的conditions必须是数组`)
      return
    }
    conditions.forEach((cond, ci) => {
      if (!cond.id) {errors.push(`步骤${stepIndex + 1}条件${ci + 1}缺少ID`)}
      if (!['data_condition', 'status_condition', 'composite_condition'].includes(cond.type)) {
        errors.push(`步骤${stepIndex + 1}条件${ci + 1}的type必须是 data_condition/status_condition/composite_condition`)
      }
      if (!cond.expression || typeof cond.expression !== 'string') {
        errors.push(`步骤${stepIndex + 1}条件${ci + 1}缺少expression或expression不是字符串`)
      }
    })
  }

  static validateBranches(branches, stepIndex, errors, stepIds) {
    if (!Array.isArray(branches)) {
      errors.push(`步骤${stepIndex + 1}的branches必须是数组`)
      return
    }
    branches.forEach((branch, bi) => {
      if (!branch.id) {errors.push(`步骤${stepIndex + 1}分支${bi + 1}缺少ID`)}
      if (!branch.conditionId) {errors.push(`步骤${stepIndex + 1}分支${bi + 1}缺少conditionId`)}
      if (!['skip', 'goto', 'if-else'].includes(branch.action)) {
        errors.push(`步骤${stepIndex + 1}分支${bi + 1}的action必须是 skip/goto/if-else`)
      }
      if (branch.action === 'goto' && !branch.targetStepId) {
        errors.push(`步骤${stepIndex + 1}分支${bi + 1}的goto动作需要targetStepId`)
      }
      if (branch.action === 'if-else' && (!branch.targetStepId || !branch.elseStepId)) {
        errors.push(`步骤${stepIndex + 1}分支${bi + 1}的if-else动作需要targetStepId和elseStepId`)
      }
      if (branch.targetStepId && !stepIds.has(branch.targetStepId)) {
        errors.push(`步骤${stepIndex + 1}分支${bi + 1}的targetStepId "${branch.targetStepId}" 不存在`)
      }
      if (branch.elseStepId && !stepIds.has(branch.elseStepId)) {
        errors.push(`步骤${stepIndex + 1}分支${bi + 1}的elseStepId "${branch.elseStepId}" 不存在`)
      }
    })
  }

  static validateLoop(loop, stepIndex, errors) {
    if (!['count_loop', 'condition_loop'].includes(loop.type)) {
      errors.push(`步骤${stepIndex + 1}的loop.type必须是 count_loop/condition_loop`)
    }
    if (loop.type === 'count_loop') {
      if (typeof loop.maxIterations !== 'number' || loop.maxIterations <= 0) {
        errors.push(`步骤${stepIndex + 1}的count_loop需要正数maxIterations`)
      }
    }
    if (loop.type === 'condition_loop') {
      if (!loop.exitCondition || typeof loop.exitCondition !== 'string') {
        errors.push(`步骤${stepIndex + 1}的condition_loop需要exitCondition字符串`)
      }
    }
  }

  static validateLockControl(lockControl, stepIndex, errors) {
    if (typeof lockControl.isLocked !== 'boolean') {
      errors.push(`步骤${stepIndex + 1}的lockControl.isLocked必须是布尔值`)
    }
    if (!Array.isArray(lockControl.unlockConditions)) {
      errors.push(`步骤${stepIndex + 1}的lockControl.unlockConditions必须是数组`)
    }
    if (typeof lockControl.allowRollback !== 'boolean') {
      errors.push(`步骤${stepIndex + 1}的lockControl.allowRollback必须是布尔值`)
    }
  }

  static validateScoringConfig(scoringConfig, errors) {
    if (!scoringConfig.dimensions || !Array.isArray(scoringConfig.dimensions)) {
      errors.push('scoringConfig.dimensions必须是数组')
    }
    if (scoringConfig.weights) {
      const { teacherWeight, processWeight, dataWeight } = scoringConfig.weights
      if (typeof teacherWeight !== 'number' || typeof processWeight !== 'number' || typeof dataWeight !== 'number') {
        errors.push('scoringConfig.weights的三个权重必须是数字')
      }
      const total = (teacherWeight || 0) + (processWeight || 0) + (dataWeight || 0)
      if (total !== 100) {
        errors.push(`scoringConfig.weights总和必须为100，当前为${total}`)
      }
      if (teacherWeight < 0 || processWeight < 0 || dataWeight < 0) {
        errors.push('scoringConfig.weights的权重不能为负数')
      }
    }
    if (scoringConfig.deductionItems && !Array.isArray(scoringConfig.deductionItems)) {
      errors.push('scoringConfig.deductionItems必须是数组')
    }
    if (scoringConfig.deductionItems) {
      scoringConfig.deductionItems.forEach((item, di) => {
        if (!item.id) {errors.push(`扣分项${di + 1}缺少ID`)}
        if (!['SAFETY_VIOLATION', 'OPERATION_IMPROPER', 'SEQUENCE_ERROR'].includes(item.category)) {
          errors.push(`扣分项${di + 1}的category必须是 SAFETY_VIOLATION/OPERATION_IMPROPER/SEQUENCE_ERROR`)
        }
        if (typeof item.deductionValue !== 'number' || item.deductionValue <= 0) {
          errors.push(`扣分项${di + 1}的deductionValue必须是正数`)
        }
      })
    }
  }
}

// ============================================================
// SOP DSL 构建器 - 流式API
// ============================================================

export class SOPDSLBuilder {
  constructor(name, description = '') {
    this.sop = {
      id: `sop_${Date.now()}`,
      name,
      description,
      version: '1.0.0',
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      steps: [],
      scoringConfig: {
        dimensions: ['teacher', 'process', 'data', 'deduction'],
        weights: {
          teacherWeight: 20,
          processWeight: 40,
          dataWeight: 40
        },
        deductionItems: []
      },
      metadata: {
        author: '',
        category: '',
        tags: [],
        difficulty: 'medium'
      }
    }
    this._currentStep = null
  }

  setMetadata(metadata) {
    this.sop.metadata = { ...this.sop.metadata, ...metadata }
    return this
  }

  addStep(stepConfig) {
    const step = {
      id: stepConfig.id || `step_${this.sop.steps.length + 1}`,
      name: stepConfig.name,
      description: stepConfig.description || '',
      order: this.sop.steps.length + 1,
      nodeType: stepConfig.nodeType || 'required',
      events: stepConfig.events || [],
      constraints: stepConfig.constraints || {},
      scoring: stepConfig.scoring || {
        weight: 10,
        deduction: 0,
        veto: false,
        tolerance: 0
      },
      conditions: stepConfig.conditions || [],
      branches: stepConfig.branches || [],
      loop: stepConfig.loop || null,
      lockControl: stepConfig.lockControl || null,
      parameters: stepConfig.parameters || {},
      expertNotes: stepConfig.expertNotes || ''
    }

    this.sop.steps.push(step)
    this._currentStep = step
    return this
  }

  withNodeType(nodeType) {
    if (this._currentStep) {
      this._currentStep.nodeType = nodeType
    }
    return this
  }

  withConditions(conditions) {
    if (this._currentStep) {
      this._currentStep.conditions = conditions
    }
    return this
  }

  withBranches(branches) {
    if (this._currentStep) {
      this._currentStep.branches = branches
    }
    return this
  }

  withLoop(loop) {
    if (this._currentStep) {
      this._currentStep.loop = loop
    }
    return this
  }

  withLockControl(lockControl) {
    if (this._currentStep) {
      this._currentStep.lockControl = lockControl
    }
    return this
  }

  withScoringConfig(scoringConfig) {
    this.sop.scoringConfig = scoringConfig
    return this
  }

  build() {
    const validation = SOPDSLValidator.validate(this.sop)
    if (!validation.valid) {
      throw new Error(`SOP DSL 验证失败: ${validation.errors.join(', ')}`)
    }
    return JSON.parse(JSON.stringify(this.sop))
  }

  toJSON() {
    return JSON.stringify(this.build(), null, 2)
  }

  static fromJSON(jsonString) {
    const sop = JSON.parse(jsonString)
    const adapted = SOPCompatAdapter.adapt(sop)
    const validation = SOPDSLValidator.validate(adapted)
    if (!validation.valid) {
      throw new Error(`SOP DSL 反序列化失败: ${validation.errors.join(', ')}`)
    }
    return adapted
  }
}

// ============================================================
// SOP 事件定义工具
// ============================================================

export class SOPEventDefinition {
  static createObservableEvent(config) {
    return {
      id: config.id || `event_${Date.now()}`,
      type: config.type,
      signal: config.signal,
      detector: config.detector,
      confidence: config.confidence || 0.8,
      duration: config.duration || 0,
      parameters: config.parameters || {},
      description: config.description || ''
    }
  }

  static createObjectDetectionEvent(objectClass, confidence = 0.8) {
    return this.createObservableEvent({
      type: 'object_detection',
      signal: `检测到物体: ${objectClass}`,
      detector: 'yolo',
      confidence,
      parameters: { objectClass }
    })
  }

  static createPoseDetectionEvent(poseName, confidence = 0.8) {
    return this.createObservableEvent({
      type: 'pose_detection',
      signal: `检测到姿态: ${poseName}`,
      detector: 'pose',
      confidence,
      parameters: { poseName }
    })
  }

  static createGestureEvent(gestureName, confidence = 0.8) {
    return this.createObservableEvent({
      type: 'gesture',
      signal: `检测到手势: ${gestureName}`,
      detector: 'gesture',
      confidence,
      parameters: { gestureName }
    })
  }

  static createToolUsageEvent(toolName, confidence = 0.8) {
    return this.createObservableEvent({
      type: 'tool_usage',
      signal: `使用工具: ${toolName}`,
      detector: 'yolo',
      confidence,
      parameters: { toolName }
    })
  }

  static createVoiceEvent(keyword, confidence = 0.8) {
    return this.createObservableEvent({
      type: 'voice',
      signal: `语音识别: ${keyword}`,
      detector: 'whisper',
      confidence,
      parameters: { keyword }
    })
  }

  static createTimerEvent(duration) {
    return this.createObservableEvent({
      type: 'timer',
      signal: `计时器: ${duration}ms`,
      detector: 'timer',
      duration,
      parameters: { duration }
    })
  }

  static createCompositeEvent(subEvents, logic = 'AND', confidence = 0.8) {
    return this.createObservableEvent({
      type: 'composite',
      signal: `复合事件: ${subEvents.map(e => e.signal).join(` ${logic} `)}`,
      detector: 'composite',
      confidence,
      parameters: { subEvents, logic }
    })
  }
}

// ============================================================
// SOP 约束定义工具
// ============================================================

export class SOPConstraintDefinition {
  static createSequenceConstraint(stepIds) {
    return {
      type: 'sequence',
      sequence: stepIds,
      description: `必须按顺序执行: ${stepIds.join(' → ')}`
    }
  }

  static createDependencyConstraint(dependencies) {
    return {
      type: 'dependency',
      dependencies,
      description: `依赖步骤: ${dependencies.join(', ')}`
    }
  }

  static createForbiddenConstraint(forbiddenActions) {
    return {
      type: 'forbidden',
      forbidden: forbiddenActions,
      description: `禁止行为: ${forbiddenActions.join(', ')}`
    }
  }

  static createTimeoutConstraint(timeoutMs) {
    return {
      type: 'timeout',
      timeout: timeoutMs,
      description: `超时时间: ${timeoutMs}ms`
    }
  }

  static createParameterConstraint(paramName, allowedValues) {
    return {
      type: 'parameter',
      parameter: paramName,
      allowedValues,
      description: `参数${paramName}必须在允许范围内: ${allowedValues.join(', ')}`
    }
  }
}

// ============================================================
// SOP 评分规则定义工具
// ============================================================

export class SOPScoringDefinition {
  static createStandardScoring(weight = 10, deduction = 0) {
    return {
      weight,
      deduction,
      veto: false,
      tolerance: 0,
      description: `权重: ${weight}%, 扣分: ${deduction}分`
    }
  }

  static createVetoScoring() {
    return {
      weight: 0,
      deduction: 0,
      veto: true,
      tolerance: 0,
      description: '一票否决项'
    }
  }

  static createToleranceScoring(weight = 10, tolerance = 5) {
    return {
      weight,
      deduction: 0,
      veto: false,
      tolerance,
      description: `权重: ${weight}%, 容差: ±${tolerance}%`
    }
  }

  static createDeductionScoring(weight = 10, deduction = 5) {
    return {
      weight,
      deduction,
      veto: false,
      tolerance: 0,
      description: `权重: ${weight}%, 违规扣${deduction}分`
    }
  }
}

// ============================================================
// 条件表达式定义工具
// ============================================================

export class ConditionDefinition {
  static createDataCondition(id, expression, description = '') {
    return {
      id,
      type: 'data_condition',
      expression,
      description: description || `数据条件: ${expression}`
    }
  }

  static createStatusCondition(id, expression, description = '') {
    return {
      id,
      type: 'status_condition',
      expression,
      description: description || `状态条件: ${expression}`
    }
  }

  static createCompositeCondition(id, expression, description = '') {
    return {
      id,
      type: 'composite_condition',
      expression,
      description: description || `组合条件: ${expression}`
    }
  }
}

// ============================================================
// 分支定义工具
// ============================================================

export class BranchDefinition {
  static createSkipBranch(id, conditionId, description = '') {
    return {
      id,
      conditionId,
      action: 'skip',
      description: description || '满足条件时跳过当前节点'
    }
  }

  static createGotoBranch(id, conditionId, targetStepId, description = '') {
    return {
      id,
      conditionId,
      action: 'goto',
      targetStepId,
      description: description || `满足条件时跳转到 ${targetStepId}`
    }
  }

  static createIfElseBranch(id, conditionId, targetStepId, elseStepId, description = '') {
    return {
      id,
      conditionId,
      action: 'if-else',
      targetStepId,
      elseStepId,
      description: description || `条件成立→${targetStepId}, 否则→${elseStepId}`
    }
  }
}

// ============================================================
// 循环定义工具
// ============================================================

export class LoopDefinition {
  static createCountLoop(maxIterations, description = '') {
    return {
      type: 'count_loop',
      maxIterations,
      currentIteration: 0,
      description: description || `循环 ${maxIterations} 次`
    }
  }

  static createConditionLoop(exitCondition, maxIterations = 100, description = '') {
    return {
      type: 'condition_loop',
      exitCondition,
      maxIterations,
      currentIteration: 0,
      description: description || `循环直到: ${exitCondition}`
    }
  }
}

// ============================================================
// 锁控定义工具
// ============================================================

export class LockControlDefinition {
  static createStrictLock(unlockConditions, description = '') {
    return {
      isLocked: true,
      unlockConditions,
      allowRollback: false,
      description: description || '强制锁控，需满足条件才能解锁'
    }
  }

  static createRollbackLock(unlockConditions, description = '') {
    return {
      isLocked: true,
      unlockConditions,
      allowRollback: true,
      description: description || '锁控但允许回溯'
    }
  }

  static createNoLock() {
    return {
      isLocked: false,
      unlockConditions: [],
      allowRollback: true,
      description: '无锁控'
    }
  }
}

// ============================================================
// 评分配置定义工具
// ============================================================

export class ScoringConfigDefinition {
  static createDefaultConfig() {
    return {
      dimensions: ['teacher', 'process', 'data', 'deduction'],
      weights: {
        teacherWeight: 20,
        processWeight: 40,
        dataWeight: 40
      },
      deductionItems: []
    }
  }

  static createCustomConfig(teacherWeight, processWeight, dataWeight, deductionItems = []) {
    const total = teacherWeight + processWeight + dataWeight
    if (total !== 100) {
      throw new Error(`权重总和必须为100，当前为${total}`)
    }
    return {
      dimensions: ['teacher', 'process', 'data', 'deduction'],
      weights: { teacherWeight, processWeight, dataWeight },
      deductionItems
    }
  }

  static createDeductionItem(id, category, description, deductionValue, relatedStepId = null) {
    return {
      id,
      category,
      description,
      deductionValue,
      relatedStepId
    }
  }
}

// ============================================================
// SOP 兼容适配器 - 旧版SOP自动兼容
// ============================================================

export class SOPCompatAdapter {
  static adapt(oldSop) {
    if (!oldSop || !oldSop.steps) {
      return oldSop
    }

    const adapted = JSON.parse(JSON.stringify(oldSop))

    if (!adapted.scoringConfig) {
      adapted.scoringConfig = ScoringConfigDefinition.createDefaultConfig()
    }

    adapted.steps.forEach(step => {
      if (step.nodeType === undefined) {
        step.nodeType = 'required'
      }
      if (step.conditions === undefined) {
        step.conditions = []
      }
      if (step.branches === undefined) {
        step.branches = []
      }
      if (step.loop === undefined) {
        step.loop = null
      }
      if (step.lockControl === undefined) {
        step.lockControl = null
      }
    })

    return adapted
  }

  static isAdapted(sop) {
    if (!sop.scoringConfig) {return false}
    return sop.steps.every(step =>
      step.nodeType !== undefined &&
      step.conditions !== undefined &&
      step.branches !== undefined &&
      step.loop !== undefined &&
      step.lockControl !== undefined
    )
  }

  static getCompatibilityVersion(sop) {
    if (this.isAdapted(sop)) {
      return '2.0'
    }
    return '1.0'
  }
}

// ============================================================
// SOP 示例工厂
// ============================================================

export class SOPExampleFactory {
  static createChemistryExperimentSOP() {
    const builder = new SOPDSLBuilder('化学实验标准操作程序', '基础化学实验SOP')

    builder.setMetadata({
      author: '专家教师',
      category: '化学实验',
      tags: ['化学', '实验', '基础'],
      difficulty: 'medium'
    })

    builder.addStep({
      id: 'step_1',
      name: '穿戴防护装备',
      description: '穿戴实验服、护目镜、手套',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createObjectDetectionEvent('lab_coat', 0.9),
        SOPEventDefinition.createObjectDetectionEvent('safety_glasses', 0.9),
        SOPEventDefinition.createObjectDetectionEvent('gloves', 0.8)
      ],
      constraints: {
        sequence: ['step_1'],
        timeout: 60000
      },
      scoring: SOPScoringDefinition.createVetoScoring(),
      lockControl: LockControlDefinition.createStrictLock(
        ['${step_1.status} == "completed"'],
        '安全防护必须完成才能进入下一步'
      ),
      expertNotes: '安全防护是第一步，必须严格执行'
    })

    builder.addStep({
      id: 'step_2',
      name: '准备实验器材',
      description: '取出烧杯、试管、滴管等器材',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createToolUsageEvent('beaker', 0.85),
        SOPEventDefinition.createToolUsageEvent('test_tube', 0.85),
        SOPEventDefinition.createToolUsageEvent('dropper', 0.8)
      ],
      constraints: {
        dependencies: ['step_1'],
        timeout: 120000
      },
      scoring: SOPScoringDefinition.createStandardScoring(15, 5),
      expertNotes: '器材摆放要整齐，按使用顺序排列'
    })

    builder.addStep({
      id: 'step_3',
      name: '量取试剂',
      description: '使用量筒准确量取所需试剂',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createToolUsageEvent('graduated_cylinder', 0.85),
        SOPEventDefinition.createPoseDetectionEvent('pouring_liquid', 0.8)
      ],
      constraints: {
        dependencies: ['step_2'],
        timeout: 180000,
        forbidden: ['direct_pouring', 'no_measurement']
      },
      scoring: SOPScoringDefinition.createToleranceScoring(20, 5),
      conditions: [
        ConditionDefinition.createDataCondition(
          'cond_volume_check',
          '${step_3.result.volume} >= 45 AND ${step_3.result.volume} <= 55'
        )
      ],
      branches: [
        BranchDefinition.createIfElseBranch(
          'branch_volume',
          'cond_volume_check',
          'step_4',
          'step_3'
        )
      ],
      expertNotes: '量取时视线要与液面平齐，读数要准确'
    })

    builder.addStep({
      id: 'step_4',
      name: '混合试剂',
      description: '将试剂按正确顺序混合',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('mixing', 0.85),
        SOPEventDefinition.createVoiceEvent('混合完成', 0.75)
      ],
      constraints: {
        dependencies: ['step_3'],
        timeout: 300000,
        forbidden: ['wrong_order', 'fast_mixing']
      },
      scoring: SOPScoringDefinition.createStandardScoring(25, 10),
      expertNotes: '混合顺序很重要，酸入水，慢慢倒，不断搅'
    })

    builder.addStep({
      id: 'step_5',
      name: '观察记录',
      description: '观察实验现象并记录数据',
      nodeType: 'optional',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('observing', 0.8),
        SOPEventDefinition.createGestureEvent('writing', 0.75)
      ],
      constraints: {
        dependencies: ['step_4'],
        timeout: 240000
      },
      scoring: SOPScoringDefinition.createStandardScoring(20, 5),
      conditions: [
        ConditionDefinition.createStatusCondition(
          'cond_has_observation',
          '${step_4.status} == "completed"'
        )
      ],
      branches: [
        BranchDefinition.createSkipBranch(
          'branch_skip_observation',
          'cond_has_observation',
          '若已完成混合则可跳过观察步骤'
        )
      ],
      expertNotes: '要客观记录所有现象，包括颜色变化、气泡产生等'
    })

    builder.addStep({
      id: 'step_6',
      name: '清理实验台',
      description: '清洗器材，整理实验台',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('cleaning', 0.8),
        SOPEventDefinition.createToolUsageEvent('brush', 0.75)
      ],
      constraints: {
        dependencies: ['step_5'],
        timeout: 180000
      },
      scoring: SOPScoringDefinition.createDeductionScoring(20, 10),
      lockControl: LockControlDefinition.createRollbackLock(
        ['${step_5.status} == "completed" OR ${step_5.status} == "skipped"'],
        '允许在观察步骤跳过后回溯调整'
      ),
      expertNotes: '废液要倒入指定容器，器材要清洗干净'
    })

    builder.withScoringConfig(
      ScoringConfigDefinition.createCustomConfig(20, 40, 40, [
        ScoringConfigDefinition.createDeductionItem(
          'deduct_safety_1',
          'SAFETY_VIOLATION',
          '未穿戴防护装备',
          30,
          'step_1'
        ),
        ScoringConfigDefinition.createDeductionItem(
          'deduct_seq_1',
          'SEQUENCE_ERROR',
          '混合顺序错误',
          15,
          'step_4'
        ),
        ScoringConfigDefinition.createDeductionItem(
          'deduct_op_1',
          'OPERATION_IMPROPER',
          '直接倾倒未量取',
          10,
          'step_3'
        )
      ])
    )

    return builder.build()
  }

  static createElectricalExperimentSOP() {
    const builder = new SOPDSLBuilder('电工实验标准操作程序', '基础电工实验SOP')

    builder.setMetadata({
      author: '专家教师',
      category: '电工实验',
      tags: ['电工', '实验', '安全'],
      difficulty: 'hard'
    })

    builder.addStep({
      id: 'step_1',
      name: '安全检查',
      description: '检查电源是否关闭，工具是否绝缘',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('checking_power', 0.85),
        SOPEventDefinition.createObjectDetectionEvent('insulated_tools', 0.9)
      ],
      constraints: {
        sequence: ['step_1'],
        timeout: 60000
      },
      scoring: SOPScoringDefinition.createVetoScoring(),
      lockControl: LockControlDefinition.createStrictLock(
        ['${step_1.status} == "completed"'],
        '安全检查必须通过'
      ),
      expertNotes: '安全第一，必须确认电源已关闭'
    })

    builder.addStep({
      id: 'step_2',
      name: '连接电路',
      description: '按电路图正确连接各元件',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createToolUsageEvent('wire', 0.85),
        SOPEventDefinition.createPoseDetectionEvent('connecting', 0.8)
      ],
      constraints: {
        dependencies: ['step_1'],
        timeout: 600000,
        forbidden: ['live_connection', 'wrong_polarity']
      },
      scoring: SOPScoringDefinition.createStandardScoring(30, 10),
      loop: LoopDefinition.createConditionLoop(
        '${step_2.result.circuit_complete} == true',
        5,
        '重复连接直到电路完整'
      ),
      expertNotes: '接线要牢固，注意正负极'
    })

    builder.addStep({
      id: 'step_3',
      name: '检查电路',
      description: '使用万用表检查电路连接是否正确',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createToolUsageEvent('multimeter', 0.9),
        SOPEventDefinition.createPoseDetectionEvent('measuring', 0.85)
      ],
      constraints: {
        dependencies: ['step_2'],
        timeout: 180000
      },
      scoring: SOPScoringDefinition.createStandardScoring(20, 5),
      conditions: [
        ConditionDefinition.createDataCondition(
          'cond_resistance',
          '${step_3.result.resistance} < 10'
        )
      ],
      branches: [
        BranchDefinition.createIfElseBranch(
          'branch_resistance',
          'cond_resistance',
          'step_4',
          'step_2'
        )
      ],
      expertNotes: '通电前必须检查，避免短路'
    })

    builder.addStep({
      id: 'step_4',
      name: '通电测试',
      description: '确认无误后通电测试',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('power_on', 0.9),
        SOPEventDefinition.createTimerEvent(5000)
      ],
      constraints: {
        dependencies: ['step_3'],
        timeout: 300000,
        forbidden: ['no_check_power_on']
      },
      scoring: SOPScoringDefinition.createVetoScoring(),
      expertNotes: '通电时要站在安全距离外观察'
    })

    builder.addStep({
      id: 'step_5',
      name: '记录数据',
      description: '记录电压、电流等测试数据',
      nodeType: 'optional',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('reading_meter', 0.8),
        SOPEventDefinition.createGestureEvent('writing', 0.75)
      ],
      constraints: {
        dependencies: ['step_4'],
        timeout: 180000
      },
      scoring: SOPScoringDefinition.createStandardScoring(20, 5),
      expertNotes: '数据要准确记录，注意单位'
    })

    builder.addStep({
      id: 'step_6',
      name: '断电清理',
      description: '测试完成后断电并整理器材',
      nodeType: 'required',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('power_off', 0.9),
        SOPEventDefinition.createPoseDetectionEvent('cleaning', 0.8)
      ],
      constraints: {
        dependencies: ['step_5'],
        timeout: 120000
      },
      scoring: SOPScoringDefinition.createDeductionScoring(10, 10),
      expertNotes: '必须先断电再拆线'
    })

    builder.withScoringConfig(
      ScoringConfigDefinition.createCustomConfig(20, 40, 40, [
        ScoringConfigDefinition.createDeductionItem(
          'deduct_safety_2',
          'SAFETY_VIOLATION',
          '未检查电源直接操作',
          40,
          'step_1'
        ),
        ScoringConfigDefinition.createDeductionItem(
          'deduct_safety_3',
          'SAFETY_VIOLATION',
          '带电连接电路',
          50,
          'step_2'
        ),
        ScoringConfigDefinition.createDeductionItem(
          'deduct_seq_2',
          'SEQUENCE_ERROR',
          '未检查直接通电',
          20,
          'step_4'
        )
      ])
    )

    return builder.build()
  }
}

export default {
  SOPDSLValidator,
  SOPDSLBuilder,
  SOPEventDefinition,
  SOPConstraintDefinition,
  SOPScoringDefinition,
  ConditionDefinition,
  BranchDefinition,
  LoopDefinition,
  LockControlDefinition,
  ScoringConfigDefinition,
  SOPCompatAdapter,
  SOPExampleFactory
}
