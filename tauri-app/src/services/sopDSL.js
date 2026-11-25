/**
 * SOP DSL (Domain Specific Language) - 标准操作程序领域特定语言
 *
 * 功能：
 * 1. 定义SOP的原子步骤和动作
 * 2. 定义每个动作的可观测信号（事件）
 * 3. 定义约束（顺序、依赖、禁忌、参数、超时）
 * 4. 定义评分规则（权重、扣分、一票否决、容差）
 * 5. 序列化和反序列化（支持导入导出）
 */

// SOP DSL Schema 验证器
export class SOPDSLValidator {
  static validate(sopDefinition) {
    const errors = []

    // 验证必需字段
    if (!sopDefinition.id) {errors.push('缺少SOP ID')}
    if (!sopDefinition.name) {errors.push('缺少SOP名称')}
    if (!sopDefinition.version) {errors.push('缺少版本号')}
    if (!sopDefinition.steps || !Array.isArray(sopDefinition.steps)) {
      errors.push('缺少步骤定义或步骤不是数组')
      return { valid: false, errors }
    }

    // 验证每个步骤
    sopDefinition.steps.forEach((step, index) => {
      if (!step.id) {errors.push(`步骤${index + 1}缺少ID`)}
      if (!step.name) {errors.push(`步骤${index + 1}缺少名称`)}
      if (!step.events || !Array.isArray(step.events)) {
        errors.push(`步骤${index + 1}缺少事件定义`)
      }

      // 验证约束
      if (step.constraints) {
        this.validateConstraints(step.constraints, index, errors)
      }

      // 验证评分规则
      if (step.scoring) {
        this.validateScoring(step.scoring, index, errors)
      }
    })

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
}

// SOP DSL 构建器 - 流式API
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
      metadata: {
        author: '',
        category: '',
        tags: [],
        difficulty: 'medium'
      }
    }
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
      events: stepConfig.events || [],
      constraints: stepConfig.constraints || {},
      scoring: stepConfig.scoring || {
        weight: 10,
        deduction: 0,
        veto: false,
        tolerance: 0
      },
      parameters: stepConfig.parameters || {},
      expertNotes: stepConfig.expertNotes || ''
    }

    this.sop.steps.push(step)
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
    const validation = SOPDSLValidator.validate(sop)
    if (!validation.valid) {
      throw new Error(`SOP DSL 反序列化失败: ${validation.errors.join(', ')}`)
    }
    return sop
  }
}

// SOP 事件定义工具
export class SOPEventDefinition {
  static createObservableEvent(config) {
    return {
      id: config.id || `event_${Date.now()}`,
      type: config.type, // 'object_detection' | 'pose_detection' | 'gesture' | 'tool_usage' | 'voice' | 'timer'
      signal: config.signal, // 可观测信号的具体描述
      detector: config.detector, // 检测器类型（yolo/pose/custom）
      confidence: config.confidence || 0.8,
      duration: config.duration || 0, // 持续时间（毫秒）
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
}

// SOP 约束定义工具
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

// SOP 评分规则定义工具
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

// SOP 示例工厂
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
      expertNotes: '安全防护是第一步，必须严格执行'
    })

    builder.addStep({
      id: 'step_2',
      name: '准备实验器材',
      description: '取出烧杯、试管、滴管等器材',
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
      expertNotes: '量取时视线要与液面平齐，读数要准确'
    })

    builder.addStep({
      id: 'step_4',
      name: '混合试剂',
      description: '将试剂按正确顺序混合',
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
      events: [
        SOPEventDefinition.createPoseDetectionEvent('observing', 0.8),
        SOPEventDefinition.createGestureEvent('writing', 0.75)
      ],
      constraints: {
        dependencies: ['step_4'],
        timeout: 240000
      },
      scoring: SOPScoringDefinition.createStandardScoring(20, 5),
      expertNotes: '要客观记录所有现象，包括颜色变化、气泡产生等'
    })

    builder.addStep({
      id: 'step_6',
      name: '清理实验台',
      description: '清洗器材，整理实验台',
      events: [
        SOPEventDefinition.createPoseDetectionEvent('cleaning', 0.8),
        SOPEventDefinition.createToolUsageEvent('brush', 0.75)
      ],
      constraints: {
        dependencies: ['step_5'],
        timeout: 180000
      },
      scoring: SOPScoringDefinition.createDeductionScoring(20, 10),
      expertNotes: '废液要倒入指定容器，器材要清洗干净'
    })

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
      events: [
        SOPEventDefinition.createPoseDetectionEvent('checking_power', 0.85),
        SOPEventDefinition.createObjectDetectionEvent('insulated_tools', 0.9)
      ],
      constraints: {
        sequence: ['step_1'],
        timeout: 60000
      },
      scoring: SOPScoringDefinition.createVetoScoring(),
      expertNotes: '安全第一，必须确认电源已关闭'
    })

    builder.addStep({
      id: 'step_2',
      name: '连接电路',
      description: '按电路图正确连接各元件',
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
      expertNotes: '接线要牢固，注意正负极'
    })

    builder.addStep({
      id: 'step_3',
      name: '检查电路',
      description: '使用万用表检查电路连接是否正确',
      events: [
        SOPEventDefinition.createToolUsageEvent('multimeter', 0.9),
        SOPEventDefinition.createPoseDetectionEvent('measuring', 0.85)
      ],
      constraints: {
        dependencies: ['step_2'],
        timeout: 180000
      },
      scoring: SOPScoringDefinition.createStandardScoring(20, 5),
      expertNotes: '通电前必须检查，避免短路'
    })

    builder.addStep({
      id: 'step_4',
      name: '通电测试',
      description: '确认无误后通电测试',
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

    return builder.build()
  }
}

export default {
  SOPDSLValidator,
  SOPDSLBuilder,
  SOPEventDefinition,
  SOPConstraintDefinition,
  SOPScoringDefinition,
  SOPExampleFactory
}
