# AI动作识别+专家库比对+实时修正提示 - 实施文档

## 📋 功能概述

本功能实现了基于YOLO姿态检测的实时动作比对系统，能够：
1. 存储专家标准动作库（支持多场景、多步骤）
2. 实时比对学生当前姿态与专家标准动作
3. 毫秒级偏差计算（角度、距离、位置）
4. 智能修正提示生成
5. 可视化骨骼对比叠加
6. 自动评分与报告生成

## 🏗️ 架构设计

### 核心模块

```
src/
├── services/
│   ├── expertLibrary.js          # 专家动作库服务
│   ├── deviationCalculator.js    # 偏差计算引擎
│   └── pose-rules.js             # 姿态规则引擎（已有）
├── composables/
│   └── useExpertComparison.js    # 专家比对composable
├── components/
│   ├── ExpertLibraryPanel.vue    # 专家库管理面板
│   ├── DeviationDisplay.vue      # 偏差显示组件
│   └── SkeletonComparisonOverlay.vue  # 骨骼对比叠加层
└── stores/
    └── visionStore.js            # 视觉分析store（已有）
```

## 📊 数据流

```
摄像头视频流
    ↓
YOLOv8-pose检测（Rust后端）
    ↓
visionStore.currentKeypoints (17个关键点)
    ↓
useExpertComparison.composable
    ↓
DeviationCalculator.calculateDeviation()
    ↓
偏差结果 {
    overallScore: 0-100,
    deviationDetails: [...],
    correctionHints: [...],
    isWithinTolerance: boolean
}
    ↓
UI显示（DeviationDisplay + SkeletonComparisonOverlay）
```

## 🔧 使用方式

### 1. 创建专家场景

```javascript
import { getExpertLibrary } from '@/services/expertLibrary'

const library = getExpertLibrary()

// 添加新场景
library.addScenario({
  id: 'my-scenario',
  name: '我的场景',
  category: '实验操作',
  description: '场景描述',
  steps: [
    {
      id: 'step-1',
      name: '步骤1',
      description: '步骤描述',
      duration: 3000, // 毫秒
      standardPose: {
        keypoints: [...], // 17个标准关键点
        tolerance: {
          angle: 10,      // 角度容差（度）
          distance: 0.15, // 距离容差（归一化）
          position: 20    // 位置容差（像素）
        }
      },
      evaluation: {
        criticalPoints: ['right_wrist', 'right_elbow'],
        expectedAngles: {
          'right_elbow': { min: 60, max: 120 }
        }
      }
    }
  ],
  scoring: {
    weights: { 'step-1': 1.0 },
    passThreshold: 75
  }
})
```

### 2. 启动专家比对

```javascript
import { useExpertComparison } from '@/composables/useExpertComparison'

const expertComparison = useExpertComparison()

// 设置激活场景
expertLibrary.setActiveScenario('my-scenario')

// 开始比对
expertComparison.startComparison()

// 停止比对
expertComparison.stopComparison()
```

### 3. 获取比对结果

```javascript
// 当前偏差
const deviation = expertComparison.currentDeviation

// 比对统计
const stats = expertComparison.getComparisonStats()

// 最终报告
const report = expertComparison.getFinalReport()
```

## 🎯 偏差计算说明

### 偏差类型

1. **角度偏差**：关节角度差异
   - 计算三点夹角（如肩-肘-腕）
   - 容差：默认10度

2. **距离偏差**：关键点间相对距离
   - 归一化到肩宽
   - 容差：默认0.15（15%肩宽）

3. **位置偏差**：关键点绝对位置
   - X/Y轴像素偏差
   - 容差：默认20像素

### 严重程度分级

- **critical**：偏差 > 2倍容差
- **high**：偏差 > 1.5倍容差
- **medium**：偏差 > 1倍容差
- **low**：偏差 <= 容差

### 评分算法

```
score = 100 - (deviation/tolerance - 1) * 50
```

- 100分：完美匹配
- 85-99分：良好
- 70-84分：合格
- <70分：需要改进

## 📱 UI组件说明

### ExpertLibraryPanel
- 专家场景列表管理
- 创建/编辑/删除场景
- 导入/导出JSON
- 激活场景选择

### DeviationDisplay
- 圆形进度条显示总体得分
- 当前步骤信息
- 修正提示列表（按严重程度排序）
- 关键偏差详情

### SkeletonComparisonOverlay
- Canvas叠加层
- 显示标准骨骼（半透明青色）
- 显示当前骨骼（高亮红色）
- 偏差连线（黄色虚线）
- 偏差数值标注

## 🚀 性能优化

1. **比对频率**：200ms一次（可调整）
2. **GPU加速**：利用ONNX Runtime的CUDA/DirectML
3. **关键点缓存**：visionStore自动缓存最新关键点
4. **历史记录限制**：最多保留100条比对记录

## 🔮 未来扩展

1. **语音实时指导**：结合TTS服务播报修正提示
2. **3D骨骼可视化**：使用Three.js实现3D对比
3. **多人同时比对**：支持多学生同时比对
4. **AI自动学习**：从优秀学生数据中自动学习标准动作
5. **Rust后端优化**：将偏差计算移至Rust端提升性能

## 📝 预置场景

系统已预置3个专家场景：

1. **化学滴定操作**（lab-titration）
   - 握瓶姿势
   - 滴定速度控制
   - 摇瓶动作

2. **移液管操作**（lab-pipette）
   - 吸液姿势

3. **篮球投篮姿势**（sport-basketball-shoot）
   - 准备姿势
   - 投篮出手

## ⚠️ 注意事项

1. 需要启用姿态检测（poseConfig.enabled = true）
2. 摄像头需要能清晰捕捉全身或上半身
3. 关键点置信度需>0.3才参与计算
4. 专家场景必须先激活才能开始比对
