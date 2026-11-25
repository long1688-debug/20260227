# SOP数字化考试功能 - 完整实现文档

## 📋 功能概述

本功能实现了**标准操作程序（SOP）的数字化**，将专家隐性经验转化为可执行、可观测、可评分的数字化流程。

### 核心特性

1. **专家访谈 + 视频分析**：把专家隐性经验挖出来
2. **任务分解**：拆成原子步骤和动作
3. **定义事件**：每个动作对应什么可观测信号
4. **定义约束**：顺序、依赖、禁忌、参数、超时
5. **定义评分**：权重、扣分、一票否决、容差
6. **建模**：写成DSL、知识图谱、状态机
7. **验证迭代**：用专家样本校准，低置信度人工复核，回流优化

---

## 🏗️ 架构设计

### 核心模块

```
sopDSL.js              # SOP领域特定语言定义
sopStateMachine.js     # SOP状态机引擎
sopScoringEngine.js    # SOP评分引擎
SOPManagement.vue      # SOP管理界面
SOPExecutionPanel.vue  # SOP执行监控面板
```

### 数据流

```
专家经验 → SOP DSL定义 → 状态机执行 → 事件检测 → 评分引擎 → 评分报告
                                    ↓
                              低置信度 → 人工复核 → 回流优化
```

---

## 📖 使用指南

### 1. 创建SOP

#### 方法一：使用示例SOP

```javascript
import { SOPExampleFactory } from '@/services/sopDSL'

// 加载化学实验SOP示例
const chemistrySOP = SOPExampleFactory.createChemistryExperimentSOP()

// 加载电工实验SOP示例
const electricalSOP = SOPExampleFactory.createElectricalExperimentSOP()
```

#### 方法二：使用DSL Builder创建

```javascript
import { SOPDSLBuilder, SOPEventDefinition, SOPConstraintDefinition, SOPScoringDefinition } from '@/services/sopDSL'

const builder = new SOPDSLBuilder('我的实验SOP', '实验描述')

builder.setMetadata({
  author: '专家姓名',
  category: '实验分类',
  tags: ['标签1', '标签2'],
  difficulty: 'medium' // easy | medium | hard
})

builder.addStep({
  id: 'step_1',
  name: '步骤名称',
  description: '步骤描述',
  events: [
    SOPEventDefinition.createObjectDetectionEvent('object_class', 0.9),
    SOPEventDefinition.createPoseDetectionEvent('pose_name', 0.85),
    SOPEventDefinition.createToolUsageEvent('tool_name', 0.8),
    SOPEventDefinition.createGestureEvent('gesture_name', 0.75),
    SOPEventDefinition.createVoiceEvent('keyword', 0.7),
    SOPEventDefinition.createTimerEvent(5000)
  ],
  constraints: {
    sequence: ['step_1'],
    dependencies: [],
    forbidden: ['forbidden_action_1', 'forbidden_action_2'],
    timeout: 60000
  },
  scoring: SOPScoringDefinition.createStandardScoring(20, 5),
  expertNotes: '专家经验提示'
})

const sop = builder.build()
```

#### 方法三：通过界面创建

1. 打开智能分析窗口
2. 切换到"考试管理"模式
3. 选择"SOP数字化"标签页
4. 点击"新建SOP"按钮
5. 填写SOP信息并添加步骤
6. 保存SOP

### 2. 执行SOP

1. 在SOP管理中选择要使用的SOP
2. 点击"使用"按钮，自动切换到执行面板
3. 点击"开始执行"按钮
4. 系统会自动检测事件并推进步骤
5. 实时查看当前状态、得分、违规记录

### 3. 查看评分结果

1. 执行完成后自动显示评分结果
2. 查看总分、各步骤得分、违规记录
3. 查看是否需要人工复核
4. 导出评分结果

---

## 🔧 技术细节

### SOP DSL 结构

```json
{
  "id": "sop_xxx",
  "name": "SOP名称",
  "description": "SOP描述",
  "version": "1.0.0",
  "createdAt": "2026-10-09T00:00:00.000Z",
  "updatedAt": "2026-10-09T00:00:00.000Z",
  "metadata": {
    "author": "专家姓名",
    "category": "分类",
    "tags": ["标签"],
    "difficulty": "medium"
  },
  "steps": [
    {
      "id": "step_1",
      "name": "步骤名称",
      "description": "步骤描述",
      "order": 1,
      "events": [
        {
          "id": "event_1",
          "type": "object_detection",
          "signal": "检测到物体: object_class",
          "detector": "yolo",
          "confidence": 0.9,
          "parameters": { "objectClass": "object_class" }
        }
      ],
      "constraints": {
        "sequence": ["step_1"],
        "dependencies": [],
        "forbidden": [],
        "timeout": 60000
      },
      "scoring": {
        "weight": 20,
        "deduction": 5,
        "veto": false,
        "tolerance": 0
      },
      "expertNotes": "专家提示"
    }
  ]
}
```

### 事件类型

| 类型 | 说明 | 检测器 |
|------|------|--------|
| object_detection | 物体检测 | YOLO |
| pose_detection | 姿态检测 | MediaPipe Pose |
| gesture | 手势识别 | MediaPipe Hands |
| tool_usage | 工具使用 | YOLO |
| voice | 语音识别 | Whisper |
| timer | 计时器 | 系统计时 |

### 约束类型

| 类型 | 说明 | 示例 |
|------|------|------|
| sequence | 顺序约束 | 必须按步骤1→2→3执行 |
| dependencies | 依赖约束 | 步骤3依赖步骤1和2 |
| forbidden | 禁忌约束 | 禁止某些行为 |
| timeout | 超时约束 | 步骤必须在60秒内完成 |
| parameter | 参数约束 | 参数必须在允许范围内 |

### 评分规则

| 规则 | 说明 | 示例 |
|------|------|------|
| weight | 权重 | 该步骤占总分的20% |
| deduction | 扣分 | 违规扣5分 |
| veto | 一票否决 | 该步骤失败则总分为0 |
| tolerance | 容差 | 允许±5%的偏差 |

### 状态机状态

```
idle → running → paused → running → completed
                ↓
              failed
```

### 步骤状态

- `pending`: 待执行
- `active`: 执行中
- `completed`: 已完成
- `failed`: 失败
- `skipped`: 已跳过

---

## 📊 评分机制

### 总分计算

```
总分 = Σ(步骤得分 × 步骤权重) / Σ(步骤权重) × 100
```

### 评分等级

| 分数 | 等级 | 说明 |
|------|------|------|
| 90-100 | 优秀 | 操作规范，表现优异 |
| 80-89 | 良好 | 操作基本规范，有少量改进空间 |
| 70-79 | 中等 | 操作一般，需要加强练习 |
| 60-69 | 及格 | 勉强及格，需要大量练习 |
| 0-59 | 不及格 | 需要重新学习SOP |

### 一票否决

如果任何标记为"一票否决"的步骤失败，则总分为0。

### 人工复核

当检测置信度低于70%时，系统会自动标记为"需要人工复核"，并加入复核队列。

---

## 🔄 验证迭代

### 回流优化

系统会根据历史评分数据自动优化SOP定义：

1. **通过率分析**：如果某步骤通过率低于50%，建议调整事件定义或增加容差
2. **置信度分析**：如果某步骤平均置信度低于70%，建议优化检测模型
3. **评分分布**：分析评分分布，识别SOP难度是否合理

### 人工复核流程

1. 系统检测到低置信度结果
2. 自动加入复核队列
3. 专家查看检测结果和视频回放
4. 确认或修改评分
5. 系统记录复核结果，用于后续优化

---

## 📝 示例SOP

### 化学实验SOP

包含6个步骤：
1. 穿戴防护装备（一票否决）
2. 准备实验器材（权重15%）
3. 量取试剂（权重20%，容差±5%）
4. 混合试剂（权重25%）
5. 观察记录（权重20%）
6. 清理实验台（权重20%，扣分10分）

### 电工实验SOP

包含6个步骤：
1. 安全检查（一票否决）
2. 连接电路（权重30%）
3. 检查电路（权重20%）
4. 通电测试（一票否决）
5. 记录数据（权重20%）
6. 断电清理（权重10%，扣分10分）

---

## 🎯 最佳实践

### 1. 专家访谈

- 录制专家操作视频
- 访谈专家每个步骤的关键点
- 识别常见错误和安全隐患
- 提取评分标准和容差范围

### 2. 任务分解

- 拆分为原子步骤（不可再分）
- 每个步骤有明确的开始和结束条件
- 定义步骤间的依赖关系
- 设置合理的超时时间

### 3. 事件定义

- 选择可观测的信号（物体、姿态、手势、语音等）
- 设置合理的置信度阈值（通常0.8-0.9）
- 避免过于严格或过于宽松
- 考虑多种检测方式的组合

### 4. 约束定义

- 顺序约束：确保步骤按正确顺序执行
- 依赖约束：确保前置步骤已完成
- 禁忌约束：禁止危险或错误操作
- 超时约束：防止步骤执行时间过长

### 5. 评分定义

- 安全相关步骤设置为一票否决
- 重要步骤设置较高权重
- 设置合理的扣分和容差
- 提供专家提示帮助改进

### 6. 验证迭代

- 用专家样本校准SOP定义
- 收集至少10条历史记录后进行优化
- 定期查看统计分析，识别问题
- 持续优化事件定义和评分规则

---

## 🚀 未来扩展

- [ ] 知识图谱可视化
- [ ] SOP模板市场
- [ ] 多人协作编辑SOP
- [ ] AI辅助SOP生成
- [ ] 更丰富的检测器支持
- [ ] 移动端SOP执行
- [ ] 离线SOP执行支持
- [ ] SOP版本管理和对比

---

## 📞 技术支持

如有问题或建议，请联系开发团队。
