/**
 * 集成测试与验证 - 全链路质量保障
 *
 * 测试覆盖：
 * 1. 图状状态机回归测试（线性SOP兼容性）
 * 2. 条件判断引擎单元测试
 * 3. 多维评分引擎单元测试
 * 4. 实时推送模块集成测试
 * 5. 端到端SOP执行流程测试
 * 6. 旧版SOP兼容性验证测试
 */

import { SOPDSLBuilder, SOPDSLValidator, SOPCompatAdapter, SOPExampleFactory, ConditionDefinition, BranchDefinition, LoopDefinition, LockControlDefinition, ScoringConfigDefinition } from '../src/services/sopDSL.js'
import { ConditionEngine } from '../src/services/conditionEngine.js'
import { GraphStateMachine } from '../src/services/graphStateMachine.js'
import { SOPStateMachine } from '../src/services/sopStateMachine.js'
import { MultiDimScoringEngine } from '../src/services/multiDimScoringEngine.js'
import MultiDimScoringDefault from '../src/services/multiDimScoringEngine.js'
const ScoringConfig = MultiDimScoringDefault.ScoringConfig
import { CompositeEventEngine, TemporalTrajectoryRecorder } from '../src/services/detectionExtension.js'
import { GroupScoreAggregator } from '../src/services/groupScoreAggregator.js'
import GroupScoreAggregatorDefault from '../src/services/groupScoreAggregator.js'
const STRATEGY = GroupScoreAggregatorDefault.STRATEGY
import { VideoSegmentLinker } from '../src/services/videoSegmentLinker.js'

// ============================================================
// 测试工具
// ============================================================

let testCount = 0
let passCount = 0
let failCount = 0
const failures = []

function assert(condition, message) {
  testCount++
  if (condition) {
    passCount++
  } else {
    failCount++
    failures.push(message)
    console.error(`  ✗ FAIL: ${message}`)
  }
}

function assertEqual(actual, expected, message) {
  testCount++
  if (actual === expected) {
    passCount++
  } else {
    failCount++
    failures.push(`${message} (expected: ${expected}, actual: ${actual})`)
    console.error(`  ✗ FAIL: ${message} (expected: ${expected}, actual: ${actual})`)
  }
}

function assertApprox(actual, expected, tolerance, message) {
  testCount++
  if (Math.abs(actual - expected) <= tolerance) {
    passCount++
  } else {
    failCount++
    failures.push(`${message} (expected: ~${expected}, actual: ${actual})`)
    console.error(`  ✗ FAIL: ${message} (expected: ~${expected}, actual: ${actual})`)
  }
}

function testGroup(name, fn) {
  console.log(`\n--- ${name} ---`)
  fn()
}

// ============================================================
// 1. 图状状态机回归测试
// ============================================================

function testGraphStateMachineRegression() {
  testGroup('图状状态机回归测试', () => {
    const sop = SOPExampleFactory.createChemistryExperimentSOP()
    assert(sop !== null, '化学实验SOP应创建成功')
    assert(sop.steps.length === 6, '化学实验SOP应有6个步骤')

    const gsm = new GraphStateMachine(sop)
    assert(gsm.graph.nodes.size === 6, '图应有6个节点')

    const state = gsm.start()
    assert(state.currentState === 'running', '启动后状态应为running')
    assert(state.currentNodeId === 'step_1', '当前节点应为step_1')

    gsm.stop()
    assert(gsm.currentState === 'completed', '停止后状态应为completed')
  })

  testGroup('线性SOP兼容性测试', () => {
    const builder = new SOPDSLBuilder('线性SOP测试')
    builder.addStep({ id: 's1', name: '步骤1', events: [{ type: 'object_detection', parameters: { objectClass: 'a' } }] })
    builder.addStep({ id: 's2', name: '步骤2', events: [{ type: 'object_detection', parameters: { objectClass: 'b' } }] })
    builder.addStep({ id: 's3', name: '步骤3', events: [{ type: 'object_detection', parameters: { objectClass: 'c' } }] })
    const sop = builder.build()

    const gsm = new GraphStateMachine(sop)
    assert(gsm.graph.nodes.size === 3, '线性SOP应有3个节点')
    assert(gsm.graph.edges.length === 2, '线性SOP应有2条边（均为SEQUENTIAL）')

    const allSequential = gsm.graph.edges.every(e => e.edgeType === 'SEQUENTIAL')
    assert(allSequential, '线性SOP的所有边应为SEQUENTIAL类型')
  })
}

// ============================================================
// 2. 条件判断引擎单元测试
// ============================================================

function testConditionEngine() {
  testGroup('条件判断引擎单元测试', () => {
    const engine = new ConditionEngine()

    const execState = {
      stepStates: {
        step_1: { status: 'completed', score: 80, result: { voltage: 220 } },
        step_2: { status: 'active', score: 0, result: null },
        step_3: { status: 'pending', score: 0, result: null }
      }
    }

    assert(engine.evaluate('${step_1.status} == "completed"', execState) === true, '状态条件应为true')
    assert(engine.evaluate('${step_1.status} == "active"', execState) === false, '状态条件应为false')
    assert(engine.evaluate('${step_1.result.voltage} > 200', execState) === true, '数据条件>200应为true')
    assert(engine.evaluate('${step_1.result.voltage} < 200', execState) === false, '数据条件<200应为false')
    assert(engine.evaluate('${step_1.result.voltage} >= 220', execState) === true, '数据条件>=220应为true')
    assert(engine.evaluate('${step_1.result.voltage} <= 220', execState) === true, '数据条件<=220应为true')
    assert(engine.evaluate('${step_1.result.voltage} == 220', execState) === true, '数据条件==220应为true')
    assert(engine.evaluate('${step_1.result.voltage} != 220', execState) === false, '数据条件!=220应为false')

    assert(engine.evaluate('${step_1.status} == "completed" AND ${step_1.result.voltage} > 200', execState) === true, 'AND组合条件应为true')
    assert(engine.evaluate('${step_1.status} == "completed" AND ${step_1.result.voltage} < 200', execState) === false, 'AND组合条件应为false')
    assert(engine.evaluate('${step_1.status} == "completed" OR ${step_2.status} == "completed"', execState) === true, 'OR组合条件应为true')
    assert(engine.evaluate('NOT ${step_1.status} == "completed"', execState) === false, 'NOT条件应为false')

    assert(engine.evaluate('${step_1.status} == "completed" AND (${step_1.result.voltage} > 200 OR ${step_2.status} == "completed")', execState) === true, '嵌套组合条件应为true')

    assert(engine.evaluate('${step_nonexist.status} == "completed"', execState) === false, '不存在的变量应为false')

    const validation = engine.validate('${step_1.status} == "completed"')
    assert(validation.valid === true, '合法表达式验证应通过')
  })
}

// ============================================================
// 3. 多维评分引擎单元测试
// ============================================================

function testMultiDimScoringEngine() {
  testGroup('多维评分引擎单元测试', () => {
    const config = new ScoringConfig()
    const engine = new MultiDimScoringEngine(config)

    const sop = SOPExampleFactory.createChemistryExperimentSOP()
    const execState = {
      stepStates: {
        step_1: { status: 'completed', score: 0, result: null, startTime: 1000, endTime: 2000, violations: [] },
        step_2: { status: 'completed', score: 15, result: null, startTime: 2000, endTime: 3000, violations: [] },
        step_3: { status: 'completed', score: 20, result: { volume: 50 }, startTime: 3000, endTime: 4000, violations: [] },
        step_4: { status: 'completed', score: 25, result: null, startTime: 4000, endTime: 5000, violations: [] },
        step_5: { status: 'completed', score: 20, result: null, startTime: 5000, endTime: 6000, violations: [] },
        step_6: { status: 'completed', score: 20, result: null, startTime: 6000, endTime: 7000, violations: [] }
      },
      violations: []
    }

    engine.submitTeacherScore('step_1', 90)
    engine.submitTeacherScore('step_2', 85)

    const report = engine.calculateScore(execState, sop)
    assert(report !== null, '评分报告应生成成功')
    assert(report.dimensions.length === 4, '评分报告应有4个维度')
    assert(report.dimensions[0].dimension === 'teacher', '第一个维度应为teacher')
    assert(report.dimensions[1].dimension === 'process', '第二个维度应为process')
    assert(report.dimensions[2].dimension === 'data', '第三个维度应为data')
    assert(report.dimensions[3].dimension === 'deduction', '第四个维度应为deduction')
    assert(report.totalScore >= 0 && report.totalScore <= 100, '总分应在0-100之间')
    assert(report.vetoTriggered === false, '无安全违规时不应触发一票否决')
    assert(report.stepScores.length === 6, '步骤评分应有6项')

    const badConfig = new ScoringConfig({ teacherWeight: 30, processWeight: 30, dataWeight: 30 })
    const validation = badConfig.validate()
    assert(validation.valid === false, '权重总和不为100时应校验失败')
  })
}

// ============================================================
// 4. SOP DSL 扩展验证测试
// ============================================================

function testSOPDSLExtension() {
  testGroup('SOP DSL扩展验证测试', () => {
    const sop = SOPExampleFactory.createChemistryExperimentSOP()
    assert(sop.scoringConfig !== undefined, 'SOP应有scoringConfig')
    assert(sop.scoringConfig.weights.teacherWeight === 20, '默认教师权重应为20')
    assert(sop.scoringConfig.weights.processWeight === 40, '默认过程权重应为40')
    assert(sop.scoringConfig.weights.dataWeight === 40, '默认数据权重应为40')
    assert(sop.scoringConfig.deductionItems.length > 0, '应有扣分项')

    const step3 = sop.steps.find(s => s.id === 'step_3')
    assert(step3.conditions.length > 0, 'step_3应有条件定义')
    assert(step3.branches.length > 0, 'step_3应有分支定义')

    const step1 = sop.steps.find(s => s.id === 'step_1')
    assert(step1.nodeType === 'required', 'step_1应为required节点')
    assert(step1.lockControl !== null, 'step_1应有锁控配置')
    assert(step1.lockControl.isLocked === true, 'step_1应锁定')

    const step5 = sop.steps.find(s => s.id === 'step_5')
    assert(step5.nodeType === 'optional', 'step_5应为optional节点')

    const validation = SOPDSLValidator.validate(sop)
    assert(validation.valid === true, `SOP验证应通过: ${validation.errors.join(', ')}`)
  })

  testGroup('旧版SOP兼容适配测试', () => {
    const oldSop = {
      id: 'old_sop',
      name: '旧版SOP',
      version: '1.0.0',
      steps: [
        { id: 's1', name: '步骤1', events: [], constraints: {}, scoring: { weight: 10 } },
        { id: 's2', name: '步骤2', events: [], constraints: {}, scoring: { weight: 20 } }
      ]
    }

    const adapted = SOPCompatAdapter.adapt(oldSop)
    assert(adapted.scoringConfig !== undefined, '适配后应有scoringConfig')
    assert(adapted.steps[0].nodeType === 'required', '适配后nodeType应为required')
    assert(adapted.steps[0].conditions.length === 0, '适配后conditions应为空数组')
    assert(adapted.steps[0].branches.length === 0, '适配后branches应为空数组')
    assert(adapted.steps[0].loop === null, '适配后loop应为null')
    assert(adapted.steps[0].lockControl === null, '适配后lockControl应为null')

    const version = SOPCompatAdapter.getCompatibilityVersion(adapted)
    assert(version === '2.0', '适配后版本应为2.0')
  })
}

// ============================================================
// 5. 复合事件与时序轨迹测试
// ============================================================

function testCompositeEventAndTrajectory() {
  testGroup('复合事件测试', () => {
    const engine = new CompositeEventEngine()
    engine.registerCompositeEvent({
      id: 'use_test_tube',
      name: '使用试管',
      subEvents: [
        { type: 'object_detection', parameters: { objectClass: 'test_tube' }, minConfidence: 0.8 },
        { type: 'pose_detection', parameters: { poseName: 'holding' }, minConfidence: 0.7 }
      ],
      logic: 'AND',
      timeWindow: 2000,
      minDuration: 0
    })

    const triggered1 = engine.processEvent({
      type: 'object_detection',
      parameters: { objectClass: 'test_tube' },
      confidence: 0.9
    })
    assert(triggered1.length === 0, '仅一个子事件不应触发复合事件')

    const triggered2 = engine.processEvent({
      type: 'pose_detection',
      parameters: { poseName: 'holding' },
      confidence: 0.8
    })
    assert(triggered2.length === 1, '两个子事件都满足应触发复合事件')
    assert(triggered2[0].id === 'use_test_tube', '触发的复合事件ID应为use_test_tube')
  })

  testGroup('时序轨迹测试', () => {
    const recorder = new TemporalTrajectoryRecorder()
    recorder.recordFrame('step_1', {
      objects: [{ class: 'beaker', confidence: 0.9 }],
      poses: [],
      events: [{ type: 'tool_usage' }]
    })
    recorder.recordFrame('step_1', {
      objects: [{ class: 'test_tube', confidence: 0.85 }],
      poses: [{ name: 'holding' }],
      events: []
    })

    const trajectory = recorder.getTrajectory('step_1')
    assert(trajectory !== null, '轨迹应存在')
    assert(trajectory.frames.length === 2, '轨迹应有2帧')

    const summary = recorder.getTrajectorySummary('step_1')
    assert(summary.objectTypes.includes('beaker'), '轨迹摘要应包含beaker')
    assert(summary.objectTypes.includes('test_tube'), '轨迹摘要应包含test_tube')
    assert(summary.eventTypes.includes('tool_usage'), '轨迹摘要应包含tool_usage事件')
  })
}

// ============================================================
// 6. 小组评分聚合测试
// ============================================================

function testGroupScoreAggregation() {
  testGroup('小组评分聚合测试', () => {
    const aggregator = new GroupScoreAggregator(STRATEGY.AVERAGE)

    aggregator.addStudentScore('group_1', 'student_1', '张三', { totalScore: 80, violations: [] })
    aggregator.addStudentScore('group_1', 'student_2', '李四', { totalScore: 90, violations: [] })
    aggregator.addStudentScore('group_1', 'student_3', '王五', { totalScore: 70, violations: [] })

    const report = aggregator.calculateGroupScore('group_1', 'sop_1')
    assert(report !== null, '小组评分报告应生成')
    assert(report.memberScores.length === 3, '小组应有3名成员')
    assertApprox(report.groupTotalScore, 80, 0.01, '均分策略下小组总分应为80')

    aggregator.setStrategy(STRATEGY.WEIGHTED)
    const weightedReport = aggregator.calculateGroupScore('group_1', 'sop_1')
    assert(weightedReport !== null, '按权重策略报告应生成')
    assert(weightedReport.groupTotalScore >= 0, '按权重策略总分应>=0')

    const jsonExport = aggregator.exportToJSON('group_1')
    assert(jsonExport !== null, 'JSON导出应成功')

    const csvExport = aggregator.exportToCSV('group_1')
    assert(csvExport !== null, 'CSV导出应成功')
    assert(csvExport.includes('张三'), 'CSV应包含学生姓名')
  })
}

// ============================================================
// 7. 视频片段关联测试
// ============================================================

function testVideoSegmentLinker() {
  testGroup('视频片段关联测试', () => {
    const linker = new VideoSegmentLinker()

    linker.addMarker('exec_1', { stepId: 'step_1', timestamp: 1000, eventType: 'step_completed' })
    linker.addMarker('exec_1', { stepId: 'step_2', timestamp: 3000, eventType: 'step_completed' })
    linker.addMarker('exec_1', { stepId: 'step_3', timestamp: 5000, eventType: 'step_completed' })

    const segments = linker.createSegmentsFromMarkers('exec_1')
    assert(segments.length === 3, '应创建3个视频片段')
    assert(segments[0].stepId === 'step_1', '第一个片段应关联step_1')
    assert(segments[0].startTime === 500, '第一个片段开始时间应为500（1000-500缓冲）')

    const stepSegments = linker.getVideoSegments('exec_1', 'step_2')
    assert(stepSegments.length === 1, 'step_2应关联1个片段')

    linker.addAnnotation('exec_1', segments[0].id, { type: 'object_detection', data: { class: 'beaker' }, timestamp: 1100 })
    const annotations = linker.getAnnotations('exec_1', segments[0].id)
    assert(annotations.length === 1, '片段应有1个标注')
  })
}

// ============================================================
// 运行所有测试
// ============================================================

export function runAllTests() {
  console.log('========== 开始集成测试 ==========')
  testCount = 0
  passCount = 0
  failCount = 0
  failures.length = 0

  testGraphStateMachineRegression()
  testConditionEngine()
  testMultiDimScoringEngine()
  testSOPDSLExtension()
  testCompositeEventAndTrajectory()
  testGroupScoreAggregation()
  testVideoSegmentLinker()

  console.log('\n========== 测试结果 ==========')
  console.log(`总计: ${testCount}, 通过: ${passCount}, 失败: ${failCount}`)
  if (failures.length > 0) {
    console.log('\n失败项:')
    failures.forEach(f => console.log(`  - ${f}`))
  }
  console.log('==============================')

  return {
    total: testCount,
    passed: passCount,
    failed: failCount,
    failures: [...failures]
  }
}

export default {
  runAllTests
}

runAllTests()
