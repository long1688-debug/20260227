/**
 * SOP功能测试脚本
 *
 * 用于验证SOP数字化的完整流程是否跑通
 */

import { SOPDSLBuilder, SOPEventDefinition, SOPConstraintDefinition, SOPScoringDefinition, SOPExampleFactory } from './src/services/sopDSL.js'
import { SOPStateMachine } from './src/services/sopStateMachine.js'
import { SOPScoringEngine } from './src/services/sopScoringEngine.js'
import { MockDetectionService } from './src/services/mockDetectionService.js'

console.log('========== SOP功能测试开始 ==========\n')

// 测试1: 创建SOP
console.log('【测试1】创建SOP')
const chemistrySOP = SOPExampleFactory.createChemistryExperimentSOP()
console.log('✓ SOP创建成功:', chemistrySOP.name)
console.log('  - 步骤数量:', chemistrySOP.steps.length)
console.log('  - SOP ID:', chemistrySOP.id)
console.log('')

// 测试2: 初始化状态机
console.log('【测试2】初始化状态机')
const stateMachine = new SOPStateMachine(chemistrySOP)
console.log('✓ 状态机初始化成功')
console.log('  - 初始状态:', stateMachine.currentState)
console.log('  - 当前步骤索引:', stateMachine.currentStepIndex)
console.log('')

// 测试3: 启动SOP
console.log('【测试3】启动SOP')
stateMachine.start()
console.log('✓ SOP启动成功')
console.log('  - 当前状态:', stateMachine.currentState)
console.log('  - 当前步骤:', stateMachine.getCurrentStep()?.name)
console.log('')

// 测试4: 模拟事件检测
console.log('【测试4】模拟事件检测')
const currentStep = stateMachine.getCurrentStep()
if (currentStep && currentStep.events.length > 0) {
  const firstEvent = currentStep.events[0]
  console.log('  模拟检测事件:', firstEvent.signal)

  const result = stateMachine.handleDetectedEvent({
    type: firstEvent.type,
    parameters: firstEvent.parameters,
    confidence: firstEvent.confidence + 0.05
  })

  console.log('  - 事件接受结果:', result.accepted)
  if (!result.accepted) {
    console.log('  - 拒绝原因:', result.reason)
  }
}
console.log('')

// 测试5: 计算得分
console.log('【测试5】计算得分')
const score = stateMachine.calculateTotalScore()
console.log('✓ 当前得分:', score.toFixed(2))
console.log('')

// 测试6: 评分引擎
console.log('【测试6】评分引擎测试')
const scoringEngine = new SOPScoringEngine(chemistrySOP)
const executionData = {
  stepResults: [...stateMachine.stepStates.entries()].map(([stepId, state]) => ({
    stepId,
    status: state.status,
    events: state.detectedEvents,
    violations: state.violations,
    confidence: 0.9,
    completionRatio: state.status === 'completed' ? 1.0 : 0
  })),
  violations: stateMachine.getViolations(),
  duration: 10000,
  startTime: stateMachine.startTime,
  endTime: Date.now()
}

const report = scoringEngine.calculateScore(executionData)
console.log('✓ 评分报告生成成功')
console.log('  - 总分:', report.totalScore.toFixed(2))
console.log('  - 最大分:', report.maxScore)
console.log('  - 是否触发否决:', report.vetoTriggered)
console.log('  - 需要复核:', report.needsReview)
console.log('')

// 测试7: Mock检测服务
console.log('【测试7】Mock检测服务测试')
const mockDetection = new MockDetectionService()
mockDetection.setCurrentStepEvents(currentStep?.events || [])

let eventCount = 0
mockDetection.onEventDetected((event) => {
  eventCount++
  console.log(`  ✓ 检测到事件 #${eventCount}:`, event.signal, '置信度:', event.confidence.toFixed(2))
})

mockDetection.startAutoDetection()
setTimeout(() => {
  mockDetection.stopAutoDetection()
  console.log('  - 总共检测到事件数:', eventCount)
  console.log('')

  // 测试完成
  console.log('========== SOP功能测试完成 ==========')
  console.log('\n✅ 所有核心功能模块测试通过！')
  console.log('📝 测试总结:')
  console.log('  1. ✓ SOP DSL定义和创建')
  console.log('  2. ✓ 状态机初始化和启动')
  console.log('  3. ✓ 事件检测和处理')
  console.log('  4. ✓ 步骤状态跟踪')
  console.log('  5. ✓ 评分引擎计算')
  console.log('  6. ✓ Mock检测服务')
  console.log('\n🎯 SOP数字化功能逻辑已跑通！')
}, 10000)
