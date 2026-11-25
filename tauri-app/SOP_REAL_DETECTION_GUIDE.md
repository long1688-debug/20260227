# SOP真实检测 - 快速测试指南

## ✅ 已完成的实施

### 新增的服务组件

1. **VideoStreamProcessor** ([videoStreamProcessor.js](file:///f:/20260227/tauri-app/src/services/videoStreamProcessor.js))
   - 从video元素提取视频帧
   - 支持可配置帧率（默认10fps）
   - 事件驱动的帧处理机制

2. **EventRecognizer** ([eventRecognizer.js](file:///f:/20260227/tauri-app/src/services/eventRecognizer.js))
   - 集成已有的YOLO检测器
   - 将视频帧检测结果转换为SOP事件
   - 支持目标检测（姿态和手势预留）

3. **RealDetectionService** ([realDetectionService.js](file:///f:/20260227/tauri-app/src/services/realDetectionService.js))
   - 替代MockDetectionService
   - 从真实摄像头视频流检测事件
   - 自动匹配SOP步骤和事件

4. **测试SOP定义** ([testSOPs.js](file:///f:/20260227/tauri-app/src/services/testSOPs.js))
   - 简单目标检测测试SOP（5个步骤）
   - 办公室场景测试SOP（5个步骤）
   - 仅使用目标检测，无需姿态识别

### 修改的组件

1. **SOPExecutionPanel.vue**
   - ✅ 添加检测模式切换（模拟模式/真实摄像头）
   - ✅ 添加摄像头预览界面
   - ✅ 集成RealDetectionService
   - ✅ 支持自动回退到模拟模式

2. **ExamManagementPanel.vue**
   - ✅ 导入测试SOP
   - ✅ 添加loadTestSOPs函数

---

## 🚀 快速测试步骤

### 步骤1：启动应用

```bash
cd f:\20260227\tauri-app
npm run dev
```

### 步骤2：打开智能分析窗口

1. 在应用中找到"智能分析窗口"
2. 选择"考试管理"模式
3. 切换到"📋 SOP数字化"标签页

### 步骤3：选择测试SOP

有两种方式：

**方式A：使用测试SOP（推荐）**
- 直接在控制台执行：
  ```javascript
  // 在浏览器控制台
  import { simpleTestSOP } from '@/services/testSOPs'
  // 然后通过事件传递到SOPExecutionPanel
  ```

**方式B：手动创建简单SOP**
- 在SOP管理中创建一个新的SOP
- 添加1-2个简单的目标检测步骤

### 步骤4：切换到真实摄像头模式

1. 在SOP执行面板中
2. 找到检测模式切换按钮
3. 选择"真实摄像头"（默认是"模拟模式"）
4. 浏览器会请求摄像头权限，点击"允许"

### 步骤5：开始执行

1. 点击"▶️ 开始执行"
2. 系统会：
   - 启动摄像头（如果未启动）
   - 初始化RealDetectionService
   - 开始处理视频流（10fps）
   - 运行YOLO检测器

### 步骤6：测试目标检测

**简单目标检测测试SOP的步骤：**

1. **步骤1：检测人员**
   - 确保你完整出现在摄像头画面中
   - YOLO应该检测到"person"
   - 成功后自动进入下一步

2. **步骤2：检测手机**
   - 举起你的手机，确保清晰可见
   - YOLO应该检测到"cell phone"
   - 成功后自动进入下一步

3. **步骤3：检测水瓶**
   - 举起水瓶或杯子
   - YOLO应该检测到"bottle"或"cup"
   - 成功后自动进入下一步

4. **步骤4：检测多个物体**
   - 一手拿手机，确保人员也在画面中
   - YOLO应该同时检测到"person"和"cell phone"
   - 成功后自动进入下一步

5. **步骤5：检测笔记本电脑**
   - 打开笔记本电脑，确保屏幕可见
   - YOLO应该检测到"laptop"
   - 完成后显示评分结果

### 步骤7：查看结果

- 所有步骤完成后，自动显示评分结果
- 可以查看每个步骤的得分
- 可以导出评分结果

---

## 🔍 调试技巧

### 查看控制台日志

打开浏览器开发者工具（F12），查看Console标签：

```
[VideoStreamProcessor] 开始处理视频流，帧率: 10
[EventRecognizer] 初始化YOLO检测器...
[RealDetectionService] 开始检测
[RealDetectionService] ✓ 检测到事件: 检测到人员 (置信度: 0.85)
[SOPExecutionPanel] 更新真实检测步骤索引: 1
```

### 常见问题

**Q1: 摄像头无法启动**
- 检查浏览器权限设置
- 确保没有其他应用占用摄像头
- 尝试刷新页面重新授权

**Q2: YOLO检测器加载失败**
- 检查`public/models/yolox_s.onnx`是否存在
- 查看控制台错误信息
- 系统会自动回退到模拟模式

**Q3: 检测不到目标**
- 确保目标清晰可见
- 调整光线条件
- 尝试更大的目标
- 降低置信度阈值（在testSOPs.js中修改）

**Q4: 步骤不推进**
- 检查事件是否被检测到（查看控制台）
- 确认置信度是否达到阈值
- 检查依赖步骤是否完成

---

## 📊 性能监控

### 帧率监控

在控制台执行：
```javascript
// 查看视频流处理器状态
realDetection.value.getStats()
```

### YOLO性能

YOLO检测器会自动选择最佳执行提供者：
- NVIDIA GPU → CUDA
- Intel集显 → WebGPU
- 其他 → CPU (WASM)

### 建议配置

- **帧率**: 10fps（已优化）
- **分辨率**: 640x480
- **置信度阈值**: 0.4-0.6
- **GPU加速**: 强烈推荐（NVIDIA或Intel）

---

## 🎯 验证清单

完成以下检查，确认真实检测功能正常：

- [ ] 摄像头能正常启动并显示预览
- [ ] YOLO检测器加载成功（查看控制台）
- [ ] 能检测到"person"（步骤1）
- [ ] 能检测到"cell phone"（步骤2）
- [ ] 步骤能自动推进
- [ ] 评分结果正常生成
- [ ] 能切换回模拟模式

---

## 📝 下一步

### 立即可做

1. **优化检测体验**
   - 添加检测框可视化
   - 显示实时检测目标列表
   - 添加检测声音提示

2. **改进错误处理**
   - 更友好的错误提示
   - 自动重试机制
   - 降级策略优化

### 短期计划（1-2周）

1. **姿态识别**
   - 集成MediaPipe Pose
   - 实现姿态事件识别
   - 支持化学实验SOP

2. **手势识别**
   - 集成MediaPipe Hands
   - 实现手势事件识别
   - 支持更复杂的SOP

### 中期计划（2-3周）

1. **多学生支持**
   - MultiStudentSOPManager
   - 教师端监控面板
   - WebSocket事件推送

---

## 💡 技术架构

```
用户操作
  ↓
SOPExecutionPanel
  ├─ 检测模式: mock / real
  │
  └─ Real模式:
     ├─ 摄像头 (getUserMedia)
     │    ↓
     ├─ VideoStreamProcessor (10fps)
     │    ↓ 帧事件
     ├─ EventRecognizer
     │    ├─ YOLO检测器 (已有)
     │    └─ 目标匹配
     │    ↓ 检测结果
     └─ RealDetectionService
          ↓ 事件触发
     SOPStateMachine
          ↓ 步骤推进
     SOPScoringEngine
          ↓ 评分报告
     用户界面
```

---

## 🎉 开始测试吧！

现在你可以：
1. 启动应用
2. 选择测试SOP
3. 切换到"真实摄像头"模式
4. 开始执行并观察检测过程
5. 验证步骤能否自动推进

**祝你测试顺利！** 🚀
