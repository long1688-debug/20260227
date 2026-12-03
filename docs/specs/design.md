# 智能实训教学系统 - 技术设计文档

## 一、需求与存量功能关系分析

### 1.1 需求功能与存量功能对比

#### 1.1.1 已实现功能

| 需求功能 | 存量功能 | 代码位置 | 匹配度 |
|---------|---------|---------|--------|
| 模块化配置适配实训流程差异 | SOP DSL完整支持步骤/事件/约束/评分的模块化定义 | `src/services/sopDSL.js:1-545` | 100% |
| 标准化接口协议 | Tauri命令体系(320+命令) + REST API | `src-tauri/src/commands.rs:1-487` | 100% |
| 视频采集与预处理 | VideoStreamProcessor帧提取 + YOLO letterbox预处理(640×640) | `src/services/videoStreamProcessor.js`; `src-tauri/src/ai_tracker.rs:14-38` | 100% |
| 操作顺序特征识别 | SOP状态机严格步骤顺序 + 依赖约束 | `src/services/sopStateMachine.js:229-239` | 100% |
| 自动识别操作流程顺序错乱 | SOP状态机依赖约束 + forbidden约束 | `src/services/sopStateMachine.js:242-248` | 100% |
| 单设备1台摄像头并发处理 | 当前架构支持单摄像头并发处理 | `src/services/realDetectionService.js:1-261` | 100% |
| 识别延迟≤500ms | YOLO推理<100ms(GPU)，事件延迟<500ms | `src-tauri/src/ai_tracker.rs:1-1576` | 100% |
| 过程评价系统自动打分 | SOP评分引擎已有步骤级权重评分 | `src/services/sopScoringEngine.js:1-366` | 75% |
| 扣分项(不安全因素及违规) | 评分引擎有deduction和veto机制 | `src/services/sopScoringEngine.js:152-168`; `src/services/sopDSL.js:280-288` | 75% |
| 动作判定与评分逻辑 | SOP状态机 + 评分引擎(权重/扣分/否决/容差) | `src/services/sopStateMachine.js:250-282`; `src/services/sopScoringEngine.js:124-175` | 75% |
| 有效信息提取与特征分析 | pose-rules.js支持角度/距离/可见性特征提取 | `src/services/pose-rules.js:1-527` | 75% |
| 个人综合成绩报告 | SOPScoringEngine.calculateScore生成报告 | `src/services/sopScoringEngine.js:20-122` | 50% |
| 扣分项明细及扣分原因 | 报告含violations数组 | `src/services/sopScoringEngine.js:100` | 50% |
| 模型持续优化 | sopScoringEngine.js已有optimizeSOPBasedOnHistory方法 | `src/services/sopScoringEngine.js:270-299` | 50% |

#### 1.1.2 需要扩展的功能

| 需求功能 | 存量功能 | 差异说明 | 扩展方向 |
|---------|---------|---------|---------|
| 关键操作步骤识别准确率≥80% | YOLOX-S检测COCO 80类，通用模型对实训专用器材识别率有限 | 通用模型无法识别烧杯、试管、万用表等实训专用器材；火焰颜色变化等特定现象准确率不稳定 | 需针对实训场景微调或训练专用YOLO模型；扩展fire_detection.rs的颜色特征检测能力 |
| AI模型库模块化架构 | models.rs支持下载/删除/缓存 | 缺少在线更新和本地部署升级的完整流程；模型内置打包 | 扩展model_registry.rs和models.rs，增加版本管理、在线更新、增量下载能力 |
| 智能实训标准操作指导 | SOP执行面板 + 专家提示(expertNotes) + 图文资源管理 | 需扩展校本化资源管理，支持教师自定义教学资源 | 扩展SOP DSL的metadata字段，增加resourceManagement模块 |
| AI视觉识别准确率≥80% | fire_detection.rs已有颜色特征检测 | 特定现象（火焰颜色变化）准确率不稳定，需定制检测逻辑 | 扩展fire_detection.rs，增加更多实训现象的颜色/形状特征检测规则 |
| 关键部件检测 | YOLO检测通用物体 | 实训专用部件需定制检测模型 | 补充实训器材检测模型，支持模型热加载 |
| 逐帧解析与时序建模 | VideoStreamProcessor 10fps帧提取 + EventRecognizer逐帧识别 | 时序建模(动作轨迹时间序列)需扩展，当前缺乏轨迹记录和回放 | 扩展EventRecognizer，增加时序轨迹记录、存储和回放功能 |
| 动作轨迹特征提取 | pose-rules.js支持角度/距离计算 + expertLibrary.js骨架数据比对 | 轨迹记录和回放功能需完善，当前为瞬时比对而非轨迹比对 | 扩展expertLibrary.js和deviationCalculator.js，增加轨迹序列比对 |
| 器材持握姿势 | MediaPipe Hands已集成 + 姿态规则引擎 | 需配置具体握持姿势规则，当前规则库为空 | 为每种器材定义握持姿势规则集，扩展pose-rules.js规则模板 |
| 仪器操作手法 | 姿态规则引擎支持自定义规则 | 需为每种仪器操作定义规则集 | 创建仪器操作规则模板库 |
| 自动识别仪器设备使用不当 | YOLO可检测设备出现 | "使用不当"需复合判断（设备出现+操作姿势+位置关系） | 扩展EventRecognizer，增加复合事件判断逻辑 |
| 视频流实时接入边缘计算 | python_inference_manager.rs已有基础 | 边缘计算节点架构需搭建，当前为本地推理 | 扩展python_inference_manager.rs为独立边缘推理服务，支持远程调用 |
| 强制节点/可选节点设置 | SOP DSL有constraints但没有区分强制/可选 | 需在DSL中增加required/optional字段 | 扩展sopDSL.js的step结构，增加nodeType字段 |
| 强制节点顺序锁控 | SOP状态机有依赖约束 + 顺序约束 | 需强化为"必须完成才能解锁"的硬约束，当前依赖验证较宽松 | 扩展_validateDependencies方法，增加硬锁控逻辑 |
| 系统验证通过后方可解锁 | _validateDependencies方法已实现 | 需扩展为更严格的锁控逻辑，包括事件验证、评分阈值验证 | 扩展状态机的步骤解锁条件，增加多重验证 |
| 防止步骤跳跃与顺序错乱 | 状态机线性推进 + forbidden约束 | 当前线性推进已防止跳跃，但缺乏回溯能力 | 增加步骤回溯和跳跃检测的审计日志 |
| 评分构成四部分 | 当前评分引擎为单维度(步骤权重) | 需重构为四维度评分模型（教师主观/过程自动/数据结果/扣分项） | 重构sopScoringEngine.js为多维评分引擎 |
| 实训数据与结果自动打分 | 部分支持(步骤完成状态) | 需扩展数据维度评分，当前仅基于步骤完成状态 | 增加数据结果评分维度，支持参数化数据评分 |
| 扣分项独立管理 | 评分引擎有deduction和veto | 需扩展为独立扣分项管理，支持分类和分级 | 扩展扣分项为独立维度，支持安全/违规/操作不当分类 |
| 默认比例(20%/40%/40%) | 未实现 | 需增加权重配置和总和100%约束校验 | 增加权重配置模型和校验逻辑 |
| 教师自定义调整占比 | 未实现 | 需开发管理后台权重配置UI | 开发权重配置管理界面 |
| 个人综合成绩报告 | SOPScoringEngine.calculateScore生成报告 | 需扩展报告维度，从单维度到四维度 | 重构评分报告结构 |
| 各项分值展示 | 报告含stepScores数组 | 需扩展为四维度展示 | 扩展报告数据结构 |
| 扣分项明细及扣分原因 | 报告含violations数组 | 需扩展扣分项分类（安全/严重/一般） | 扩展扣分项数据结构 |
| 关联操作视频片段 | 录制功能完善(recording_manager.rs) | 需实现评分→视频片段关联（时间戳标记→视频回放） | 增加评分事件与视频时间戳的关联机制 |
| AI识别标注 | 检测结果有置信度和bbox | 需实现标注可视化回放 | 开发AI标注回放播放器 |
| 数据比对结果 | expertLibrary.js有偏差计算 | 需实现比对结果展示UI | 开发偏差比对可视化展示组件 |

#### 1.1.3 需要新增的功能或接口

**实时交互纠错模块（需求4）**
- 实时事件推送通道：基于Tauri Event System或WebSocket的跨窗口/跨进程事件推送
- 纠错反馈UI组件：图文提示、错误类型说明、纠错指引的动态展示组件
- 错误分级机制：安全/严重/一般三级错误分类与对应提醒策略
- 场景自适应反馈引擎：根据错误严重程度和上下文动态调整反馈方式
- 安全行为实时告警：基于veto机制扩展的独立安全告警通道

**条件化流程逻辑模块（需求6）**
- 图状状态机引擎：重构线性状态机为有向图结构，支持条件跳转
- 条件判断引擎：支持基于数据结果和操作状态的条件表达式求值
- 分支流程结构：if-else条件分支，支持多路分支
- 循环流程结构：loop/while循环控制，支持条件退出
- goto/jump机制：支持跳转到指定节点
- SOP DSL条件表达式扩展：在DSL中增加conditions、branches、loops定义

**突发情况处理模块（需求5）**
- 步骤回溯机制：支持暂停→回溯→恢复的操作流程
- 设备故障检测：摄像头断连、推理服务异常等故障检测
- 故障处理流程：故障告警→自动暂停→故障恢复→继续执行

**小组评分模块（需求7-8）**
- 小组评分聚合模型：个人成绩→小组成绩的聚合计算
- 权重分摊计算：个人得分对小组成绩的影响分摊
- 小组成绩报告：小组综合成绩报告生成
- 评分详情查看界面：教师端+学生端评分依据查看
- 视频片段关联回放：评分事件→视频时间戳→片段回放
- AI标注可视化回放：检测结果标注的回放播放器

### 1.2 存量功能详细分析

#### 1.2.1 SOP DSL框架 (`sopDSL.js`)

**接口契约**：
- 入参：SOP定义对象（包含id、name、version、steps数组、metadata）
- 出参：验证结果 `{ valid: boolean, errors: string[] }` 或构建后的SOP对象
- 核心类：`SOPDSLValidator`（验证器）、`SOPDSLBuilder`（流式构建器）、`SOPEventDefinition`（事件定义工具）、`SOPConstraintDefinition`（约束定义工具）、`SOPScoringDefinition`（评分定义工具）

**业务规则**：
- 步骤结构：每个step包含id、name、description、order、events、constraints、scoring、parameters、expertNotes
- 事件类型：object_detection、pose_detection、gesture、tool_usage、voice、timer
- 约束类型：sequence（顺序）、dependency（依赖）、forbidden（禁忌）、timeout（超时）、parameter（参数）
- 评分规则：weight（权重0-100）、deduction（扣分）、veto（一票否决）、tolerance（容差）

**扩展点**：
- step结构可通过parameters字段自由扩展
- events数组支持自定义事件类型
- constraints支持自定义约束类型
- metadata支持自定义标签和分类

**约束**：
- 步骤必须按order字段线性排列，不支持条件跳转
- 事件匹配逻辑为精确匹配（type + parameters），不支持模糊匹配
- 约束验证为静态验证，不支持运行时动态约束

#### 1.2.2 SOP状态机 (`sopStateMachine.js`)

**接口契约**：
- 入参：SOP定义对象
- 出参：状态对象 `{ currentState, currentStepIndex, currentStep, stepStates, violations, startTime, endTime, duration, totalScore, history }`
- 状态枚举：idle | running | paused | completed | failed
- 步骤状态枚举：pending | active | completed | failed | skipped

**业务规则**：
- 线性推进：currentStepIndex递增推进，完成当前步骤后自动激活下一步
- 依赖验证：`_validateDependencies`检查前置步骤是否已完成
- 禁忌验证：`_validateForbiddenConstraints`检查禁忌事件
- 步骤完成条件：所有必需事件被检测到（`_checkStepCompletion`）
- 超时处理：`_startTimeoutTimer`为步骤设置超时计时器

**扩展点**：
- 事件监听机制：`on(event, callback)`支持注册自定义事件监听
- 状态导出/导入：`exportState`/`fromExportedState`支持状态持久化
- SOPExecutor整合状态机与检测服务的检测循环

**约束**：
- **严格线性推进**：currentStepIndex只能递增，不支持回溯或跳转
- **单步骤激活**：同一时间只有一个步骤处于active状态
- **事件匹配局限**：事件匹配为精确匹配，不支持组合事件或条件事件
- **无条件分支**：不支持基于数据结果的条件判断和流程分支

#### 1.2.3 SOP评分引擎 (`sopScoringEngine.js`)

**接口契约**：
- 入参：SOP定义对象
- 核心方法：`calculateScore(executionData)` → 评分报告对象
- 出参：评分报告 `{ sopId, sopName, timestamp, duration, stepScores[], totalScore, maxScore, weightedScore, violations[], vetoTriggered, confidence, needsReview, reviewReasons[], feedback }`

**业务规则**：
- 步骤评分：根据stepResult.status（completed/failed/partial）计算rawScore
- 权重计算：totalScore = (totalWeightedScore / totalWeight) × 100
- 一票否决：vetoTriggered时totalScore = 0
- 扣分机制：violations数量 × deduction
- 容差机制：deviation超出tolerance时按比例扣分
- 人工复核：confidence < 0.7时标记needsReview

**扩展点**：
- 回流优化：`optimizeSOPBasedOnHistory`根据历史数据优化SOP定义
- 人工复核：`processReview`支持复核决策和分数修改
- 导出格式：支持JSON和CSV导出

**约束**：
- **单维度评分**：仅基于步骤权重，不支持多维度评分
- **无权重配置**：权重在SOP定义中固定，不支持运行时调整
- **无小组评分**：仅支持个人评分，不支持小组聚合
- **无视频关联**：评分结果不关联视频片段

#### 1.2.4 姿态规则引擎 (`pose-rules.js`)

**接口契约**：
- 核心函数：`evaluateAllRules(poseData, rules)` → 规则评估结果
- 规则类型：angle（三点夹角）、distance（两点距离）、visibility（关键点置信度）
- 比较操作符：>、<、>=、<=、==
- 逻辑关系：all（AND）、any（OR）

**业务规则**：
- COCO 17关键点定义，支持MediaPipe 33点→COCO 17点映射
- 角度计算：三点夹角，points[1]为顶点
- 距离计算：归一化距离，支持shoulder/torso/none归一化参考
- 规则评估：逐条评估规则，按logic字段确定组合逻辑

**扩展点**：
- 规则JSON格式配置，新增场景只需配置JSON规则
- 预置规则模板（getPresetRules）

**约束**：
- 仅支持瞬时姿态判断，不支持时序轨迹比对
- 规则评估为独立评估，不支持组合规则（如"先A后B"）
- 归一化参考仅支持shoulder/torso/none三种

#### 1.2.5 事件识别器 (`eventRecognizer.js`)

**接口契约**：
- 入参：视频帧 `{ canvas, video, timestamp }` + SOP事件定义
- 出参：识别结果 `{ detected: boolean, confidence: number, data: Object }`
- 支持事件类型：object_detection、pose_detection、gesture、tool_usage、voice

**业务规则**：
- YOLO目标检测：通过visionStore获取YOLO检测器，输出bbox + class + confidence
- 姿态估计：通过PoseEstimator获取MediaPipe Pose数据，映射到COCO 17点
- 缓存机制：100ms缓存避免重复推理

**约束**：
- 检测结果为瞬时检测，不支持时序累积判断
- 事件匹配为精确匹配，不支持模糊或组合匹配
- 缺乏复合事件判断（如"设备出现+操作姿势"的组合判断）

#### 1.2.6 多学生SOP管理器 (`multiStudentSOPManager.js`)

**接口契约**：
- 为每个学生创建独立的SOPStateMachine + SOPScoringEngine + RealDetectionService实例
- 支持学生管理（addStudent/removeStudent）、独立控制（start/pause/resume/stop）、批量控制

**业务规则**：
- 每个学生拥有独立的状态机实例，互不干扰
- 事件转发机制：状态机事件携带studentId向上转发
- 实时状态查询：getStudentStatus返回学生当前执行状态

**约束**：
- 所有学生共享同一SOP定义，不支持个性化SOP
- 检测服务为本地检测，不支持远程/边缘检测
- 缺乏跨学生的事件推送机制

#### 1.2.7 AI跟踪器 (`ai_tracker.rs`)

**接口契约**：
- Rust后端YOLOX-S ONNX推理，DirectML GPU加速
- 输入：原始图像帧 → letterbox 640×640预处理
- 输出：Detection列表 `{ xmin, ymin, xmax, ymax, confidence, class_id }`
- NMS去重：IoU阈值过滤重叠检测框

**业务规则**：
- Letterbox预处理：保持长宽比的缩放+padding
- 坐标逆映射：letterbox空间→原始图像空间的精确映射
- IoU计算和NMS去重

**约束**：
- 模型为COCO 80类通用模型，不支持实训专用器材
- 推理为同步阻塞调用，不支持异步流水线
- 缺乏模型热加载能力，更换模型需重启

#### 1.2.8 录制管理器 (`recording_manager.rs`)

**接口契约**：
- Rust后端视频录制，支持canvas捕获和帧编码两种模式
- 输出：视频文件（MP4/AVI）+ 录制元数据

**约束**：
- 录制为完整视频文件，不支持片段标记和关联
- 缺乏评分事件→视频时间戳的关联机制
- 不支持AI标注叠加回放

---

## 二、增量设计方案

### 2.1 实现模型

#### 2.1.1 上下文视图

```plantuml
@startuml ContextView
!theme plain
title 智能实训教学系统 - 上下文视图

actor "教师" as teacher
actor "学生" as student

rectangle "智能实训教学系统" {
  rectangle "教师端应用\n(Tauri Teacher Build)" as teacherApp {
    portout "SOP管理" as sopMgmt
    portout "评分配置" as scoreConfig
    portout "实时监控" as monitor
    portout "成绩查看" as gradeView
  }

  rectangle "学生端应用\n(Tauri Student Build)" as studentApp {
    portin "SOP执行" as sopExec
    portin "实时纠错反馈" as feedback
    portin "成绩查看" as studentGrade
  }

  rectangle "服务端\n(Tauri Server Build)" as server {
    portin "WebSocket推送" as wsPush
    portin "评分聚合" as scoreAgg
    portin "小组管理" as groupMgmt
  }

  rectangle "AI推理引擎\n(ONNX Runtime + DirectML)" as aiEngine {
    portout "YOLOX目标检测" as yolo
    portout "MediaPipe姿态估计" as pose
    portout "Whisper语音识别" as whisper
  }

  rectangle "边缘计算节点\n(Python Inference)" as edgeNode {
    portin "RTSP视频流" as rtsp
    portout "推理结果" as inferResult
  }
}

camera "AI视觉摄像头\n(RTSP/ONVIF)" as camera
database "模型仓库\n(ONNX模型存储)" as modelRepo

teacher --> teacherApp : 操作
student --> studentApp : 操作

teacherApp --> server : WebSocket/HTTP
studentApp --> server : WebSocket/HTTP
server --> studentApp : 事件推送

studentApp --> aiEngine : 本地推理请求
aiEngine --> studentApp : 检测结果

camera --> edgeNode : RTSP视频流
edgeNode --> server : 推理结果
edgeNode --> aiEngine : 模型加载

modelRepo --> aiEngine : 模型下载
modelRepo --> edgeNode : 模型下载

@enduml
```

**上下文关系说明**：
- 教师端通过WebSocket/HTTP与服务端通信，进行SOP管理、评分配置和实时监控
- 学生端接收服务端的实时纠错推送，同时进行本地AI推理
- AI推理引擎为本地ONNX Runtime，支持GPU加速
- 边缘计算节点为可选部署，通过RTSP接入摄像头视频流，将推理结果回传服务端
- 模型仓库支持在线更新和本地部署升级

#### 2.1.2 服务/组件总体架构

```plantuml
@startuml ComponentArchitecture
!theme plain
title 智能实训教学系统 - 组件架构

package "前端 (Vue 3)" {
  component [SOP执行面板\nSOPExecutionPanel.vue] as execPanel
  component [纠错反馈UI\nCorrectionFeedbackPanel] as feedbackUI
  component [评分报告UI\nScoreReportPanel] as scoreReportUI
  component [权重配置UI\nWeightConfigPanel] as weightConfigUI
  component [姿态规则编辑器\nPoseRuleEditor.vue] as poseRuleEditor
  component [专家动作库面板\nExpertLibraryPanel.vue] as expertPanel
  component [偏差展示\nDeviationDisplay.vue] as deviationDisplay
  component [视频标注回放\nAnnotationReplayPlayer] as replayPlayer
}

package "前端服务层 (JS)" {
  component [SOP DSL\nsopDSL.js] as dsl
  component [图状状态机\nGraphStateMachine] as graphSM
  component [条件判断引擎\nConditionEngine] as condEngine
  component [多维评分引擎\nMultiDimScoringEngine] as multiScore
  component [事件识别器\neventRecognizer.js] as eventRec
  component [实时推送客户端\nPushClient] as pushClient
  component [多学生管理器\nmultiStudentSOPManager.js] as multiMgr
  component [小组评分聚合\nGroupScoreAggregator] as groupScore
  component [视频片段关联\nVideoSegmentLinker] as videoLinker
}

package "Rust后端 (Tauri)" {
  component [AI跟踪器\nai_tracker.rs] as aiTracker
  component [录制管理器\nrecording_manager.rs] as recorder
  component [模型注册\nmodel_registry.rs] as modelReg
  component [录制标记\nrecording_markers.rs] as recMarkers
  component [火焰检测\nfire_detection.rs] as fireDetect
  component [姿态估计\npose_estimator.rs] as poseEst
  component [语音识别\nwhisper_wrapper.rs] as whisper
  component [WebSocket服务\nws_server] as wsServer
}

package "AI推理层" {
  component [YOLOX-S\n目标检测] as yolox
  component [MediaPipe Pose\n姿态估计] as mediapipe
  component [Whisper\n语音识别] as whisperModel
}

' 前端组件依赖
execPanel --> dsl : SOP定义
execPanel --> graphSM : 状态控制
execPanel --> eventRec : 事件检测
feedbackUI --> pushClient : 接收推送
scoreReportUI --> multiScore : 评分数据
weightConfigUI --> multiScore : 权重配置
poseRuleEditor --> dsl : 规则定义
expertPanel --> dsl : 动作库
deviationDisplay --> multiScore : 偏差数据
replayPlayer --> videoLinker : 视频片段

' 服务层依赖
graphSM --> dsl : SOP定义
graphSM --> condEngine : 条件求值
multiScore --> dsl : 评分规则
multiScore --> groupScore : 小组聚合
eventRec --> yolox : 目标检测
eventRec --> mediapipe : 姿态数据
pushClient --> wsServer : WebSocket连接
videoLinker --> recMarkers : 时间戳标记

' Rust后端依赖
aiTracker --> yolox : ONNX推理
poseEst --> mediapipe : 姿态推理
whisper --> whisperModel : 语音推理
recorder --> recMarkers : 标记写入
modelReg --> yolox : 模型加载

@enduml
```

**模块职责说明**：

| 模块 | 职责 | 新增/扩展 |
|------|------|-----------|
| GraphStateMachine | 图状状态机，支持条件分支/循环/跳转 | 新增（替代SOPStateMachine的线性推进） |
| ConditionEngine | 条件表达式求值引擎 | 新增 |
| MultiDimScoringEngine | 四维度权重评分引擎 | 新增（替代SOPScoringEngine的单维度评分） |
| PushClient | 实时推送客户端，接收纠错反馈 | 新增 |
| CorrectionFeedbackPanel | 纠错反馈UI组件 | 新增 |
| GroupScoreAggregator | 小组评分聚合计算 | 新增 |
| VideoSegmentLinker | 评分事件→视频片段关联 | 新增 |
| AnnotationReplayPlayer | AI标注可视化回放播放器 | 新增 |
| WeightConfigPanel | 权重配置管理界面 | 新增 |
| ScoreReportPanel | 四维度评分报告展示 | 新增 |
| ws_server | Rust后端WebSocket推送服务 | 新增 |
| recording_markers | 录制时间戳标记（扩展） | 扩展 |
| sopDSL.js | SOP DSL增加条件/分支/循环/节点类型定义 | 扩展 |
| eventRecognizer.js | 增加复合事件判断和时序轨迹 | 扩展 |
| ai_tracker.rs | 增加模型热加载和实训专用模型支持 | 扩展 |

#### 2.1.3 实现设计文档

**核心流程：图状状态机设计（需求6 - 最大挑战）**

```plantuml
@startuml GraphStateMachine
!theme plain
title 图状状态机 - 条件化流程逻辑

state "idle" as idle
state "running" as running
state "paused" as paused
state "completed" as completed
state "failed" as failed

idle --> running : start()
running --> paused : pause()
paused --> running : resume()
running --> completed : 所有节点完成
running --> failed : 致命错误

state running {
  state "节点求值" as evalNode
  state "条件判断" as condCheck
  state "分支选择" as branchSelect
  state "节点执行" as nodeExec
  state "完成验证" as completeCheck

  evalNode --> condCheck : 检查节点条件
  condCheck --> branchSelect : 条件满足→选择分支
  condCheck --> evalNode : 条件不满足→跳过节点
  branchSelect --> nodeExec : 执行目标节点
  nodeExec --> completeCheck : 验证完成条件
  completeCheck --> evalNode : 完成→下一节点
  completeCheck --> nodeExec : 未完成→继续执行
}

note right of condCheck
  条件表达式类型：
  1. data_condition: 基于数据结果
     例: "${step_3.result.temperature} > 80"
  2. status_condition: 基于操作状态
     例: "${step_2.status} == 'completed'"
  3. composite_condition: 组合条件
     例: "${step_1.status} == 'completed' AND ${step_2.result.score} > 60"
end note

note right of branchSelect
  分支类型：
  1. skip: 满足条件→跳过当前节点
  2. goto: 满足条件→跳转指定节点
  3. if-else: 条件A→分支A，条件B→分支B
  4. loop: 循环执行直到条件退出
end note

@enduml
```

**核心流程：实时纠错反馈设计（需求4）**

```plantuml
@startuml CorrectionFeedback
!theme plain
title 实时纠错反馈 - 事件推送流程

|检测端|
start
:AI推理检测操作行为;
:事件识别器匹配SOP事件;

if (检测到错误?) then (是)
  :生成纠错事件\n{type, severity, stepId, message, correction};
  :分级判定;
  if (severity == safety?) then (安全)
    |推送通道|
    :WebSocket推送\nsafety_alert事件;
    |学生端|
    :红色告警弹窗\n+语音播报;
  elseif (severity == critical?) then (严重)
    |推送通道|
    :WebSocket推送\ncritical_error事件;
    |学生端|
    :橙色警告横幅\n+图文纠错指引;
  else (一般)
    |推送通道|
    :WebSocket推送\nminor_warning事件;
    |学生端|
    :黄色提示卡片\n+文字说明;
  endif
else (否)
  :正常事件处理;
endif
:继续检测循环;

stop
@enduml
```

**核心流程：四维度评分设计（需求7-8）**

```plantuml
@startuml MultiDimScoring
!theme plain
title 四维度权重评分 - 计算流程

start

:获取评分配置\n{teacherWeight, processWeight, dataWeight, deductionItems};

:验证权重总和\n(teacherWeight + processWeight + dataWeight) == 100%;

if (权重校验通过?) then (是)
  :计算维度1: 教师主观打分\n(从教师评分UI获取);
  :计算维度2: 过程评价自动打分\n(基于SOP步骤完成状态+姿态偏差);
  :计算维度3: 实训数据与结果自动打分\n(基于参数化数据评分规则);
  :计算维度4: 扣分项\n(安全违规+操作不当+顺序错乱);

  :维度1得分 × teacherWeight%;
  :维度2得分 × processWeight%;
  :维度3得分 × dataWeight%;

  :三项加权得分之和;
  :减去扣分项总分;

  :生成最终成绩报告;

  if (小组评分?) then (是)
    :聚合小组成员成绩;
    :计算个人对小组贡献分摊;
    :生成小组成绩报告;
  endif
else (否)
  :返回权重配置错误;
endif

stop
@enduml
```

**扩展点设计：SOP DSL条件表达式扩展**

SOP DSL需要扩展以支持条件化流程逻辑。新增字段设计：

- `step.nodeType`: "required" | "optional" — 节点类型（需求5）
- `step.conditions`: 条件表达式数组 — 条件判断（需求6）
- `step.branches`: 分支定义数组 — 分支跳转（需求6）
- `step.loop`: 循环定义 — 循环控制（需求6）
- `step.lockControl`: 锁控配置 — 强制节点锁控（需求5）
- `sop.scoringDimensions`: 四维度评分配置 — 评分升级（需求7）

条件表达式语法设计：
- 数据条件：`${stepId.result.fieldName} operator value`
- 状态条件：`${stepId.status} operator value`
- 组合条件：`condition1 AND/OR condition2`
- 分支动作：`skip`（跳过）、`goto:stepId`（跳转）、`loop:stepId`（循环）

### 2.2 接口设计

#### 2.2.1 总体设计

接口分为以下几类：

| 接口分类 | 接口数量 | 稳定性 | 说明 |
|---------|---------|--------|------|
| SOP管理接口 | 8 | 稳定 | SOP CRUD、导入导出、验证 |
| 状态机控制接口 | 6 | 稳定 | 启动/暂停/恢复/停止/回溯/跳转 |
| 条件流程接口 | 4 | 实验 | 条件求值、分支选择、循环控制 |
| 评分接口 | 7 | 稳定 | 四维度评分、权重配置、小组聚合 |
| 实时推送接口 | 5 | 实验 | WebSocket连接、纠错推送、告警推送 |
| 检测服务接口 | 4 | 稳定 | 模型加载、推理请求、结果查询 |
| 视频关联接口 | 3 | 实验 | 片段标记、关联查询、标注回放 |

接口命名遵循kebab-case规范（API端点和服务名称），Tauri command侧使用snake_case命名，JS侧使用camelCase命名。

#### 2.2.2 接口清单

**SOP管理接口**

```
// 创建SOP定义（扩展版，支持条件/分支/循环/节点类型）
createSopDefinition(sop: SopDefinition): Result<SopId>

// 更新SOP定义
updateSopDefinition(sopId: string, sop: SopDefinition): Result<boolean>

// 验证SOP DSL（扩展验证规则，包括条件表达式验证）
validateSopDsl(sop: SopDefinition): ValidationResult

// 导入SOP（支持JSON格式，兼容旧版线性SOP）
importSop(jsonString: string): Result<SopDefinition>

// 导出SOP
exportSop(sopId: string): Result<string>

// 获取SOP列表
getSopList(filter?: SopFilter): Result<SopDefinition[]>

// 删除SOP
deleteSop(sopId: string): Result<boolean>
```

**状态机控制接口**

```
// 启动SOP执行
startSopExecution(sopId: string, studentId: string): Result<ExecutionState>

// 暂停执行
pauseSopExecution(executionId: string): Result<ExecutionState>

// 恢复执行
resumeSopExecution(executionId: string): Result<ExecutionState>

// 停止执行
stopSopExecution(executionId: string): Result<ExecutionState>

// 回溯到指定步骤（需求5突发情况处理）
rollbackToStep(executionId: string, stepId: string): Result<ExecutionState>

// 条件跳转到指定步骤（需求6动态路径）
jumpToStep(executionId: string, stepId: string, condition?: string): Result<ExecutionState>
```

**条件流程接口**

```
// 求值条件表达式
evaluateCondition(executionId: string, condition: string): Result<boolean>

// 获取当前可执行分支
getAvailableBranches(executionId: string, stepId: string): Result<Branch[]>

// 设置循环控制参数
setLoopControl(executionId: string, stepId: string, loopConfig: LoopConfig): Result<boolean>

// 获取流程执行图（可视化用）
getExecutionGraph(executionId: string): Result<ExecutionGraph>
```

**评分接口**

```
// 计算四维度评分
calculateMultiDimScore(executionId: string): Result<ScoreReport>

// 配置评分权重
configureScoreWeights(sopId: string, weights: ScoreWeights): Result<boolean>
  // ScoreWeights: { teacherWeight: number, processWeight: number, dataWeight: number }
  // 约束: teacherWeight + processWeight + dataWeight == 100

// 获取评分权重配置
getScoreWeights(sopId: string): Result<ScoreWeights>

// 教师主观评分提交
submitTeacherScore(executionId: string, score: number, comments?: string): Result<boolean>

// 获取评分详情（含四维度明细）
getScoreDetail(executionId: string): Result<ScoreDetail>

// 计算小组评分
calculateGroupScore(groupId: string, sopId: string): Result<GroupScoreReport>

// 获取小组评分详情
getGroupScoreDetail(groupId: string): Result<GroupScoreDetail>
```

**实时推送接口**

```
// 建立WebSocket连接
connectPushChannel(studentId: string): Result<ConnectionId>

// 断开连接
disconnectPushChannel(connectionId: string): Result<boolean>

// 推送纠错反馈（服务端→学生端）
pushCorrectionFeedback(connectionId: string, feedback: CorrectionFeedback): Result<boolean>
  // CorrectionFeedback: { type: 'safety'|'critical'|'minor', stepId, message, correction, severity }

// 推送安全告警（独立通道，最高优先级）
pushSafetyAlert(connectionId: string, alert: SafetyAlert): Result<boolean>

// 订阅事件类型
subscribeEvents(connectionId: string, eventTypes: string[]): Result<boolean>
```

**检测服务接口**

```
// 加载AI模型（支持热加载）
loadModel(modelId: string, modelPath: string): Result<boolean>

// 卸载模型
unloadModel(modelId: string): Result<boolean>

// 执行推理
runInference(modelId: string, input: InferenceInput): Result<InferenceResult>

// 获取模型列表（含版本信息）
getModelList(): Result<ModelInfo[]>
```

**视频关联接口**

```
// 标记视频片段（评分事件→时间戳）
markVideoSegment(executionId: string, stepId: string, timestamp: number, duration: number): Result<SegmentId>

// 查询关联视频片段
getVideoSegments(executionId: string, stepId?: string): Result<VideoSegment[]>

// 获取AI标注回放数据
getAnnotationReplay(segmentId: string): Result<AnnotationData[]>
```

### 2.3 数据模型

#### 2.3.1 设计目标

数据模型需要支持以下业务场景：
1. **条件化流程**：SOP定义从线性步骤列表升级为有向图结构，支持条件分支和循环
2. **四维度评分**：评分模型从单维度步骤权重升级为四维度权重评分
3. **实时纠错**：支持纠错事件的实时推送和分级管理
4. **小组评分**：支持个人成绩到小组成绩的聚合和分摊
5. **视频追溯**：支持评分事件与视频片段的关联和AI标注回放

性能目标：
- 状态机条件求值延迟 < 10ms
- 纠错推送延迟 < 500ms（从检测到推送）
- 评分计算延迟 < 100ms
- 视频片段查询延迟 < 200ms

与存量数据兼容策略：
- 旧版线性SOP定义自动兼容新版图状结构（无分支/循环的退化为线性图）
- 旧版评分结果保留原始字段，新增四维度字段为可选
- 旧版SOP定义的step结构保持向后兼容，新增字段为可选

#### 2.3.2 模型实现

**核心领域对象类图**

```plantuml
@startuml DataModel
!theme plain
title 智能实训教学系统 - 核心数据模型

class SopDefinition {
  id: string
  name: string
  version: string
  description: string
  steps: StepNode[]
  scoringConfig: ScoringConfig
  metadata: SopMetadata
}

class StepNode {
  id: string
  name: string
  description: string
  order: number
  nodeType: NodeType
  events: ObservableEvent[]
  constraints: StepConstraint
  scoring: StepScoring
  conditions: ConditionExpression[]
  branches: BranchDefinition[]
  loop: LoopDefinition
  lockControl: LockControl
  expertNotes: string
  parameters: Record<string, any>
}

class NodeType {
  REQUIRED
  OPTIONAL
}

class ConditionExpression {
  id: string
  type: ConditionType
  expression: string
  action: ConditionAction
  targetStepId: string
}

class ConditionType {
  DATA_CONDITION
  STATUS_CONDITION
  COMPOSITE_CONDITION
}

class ConditionAction {
  SKIP
  GOTO
  IF_ELSE
  LOOP
}

class BranchDefinition {
  id: string
  conditionId: string
  targetStepId: string
  label: string
}

class LoopDefinition {
  loopType: LoopType
  maxIterations: number
  exitCondition: string
}

class LoopType {
  COUNT_LOOP
  CONDITION_LOOP
}

class LockControl {
  isLocked: boolean
  unlockConditions: UnlockCondition[]
  allowRollback: boolean
}

class UnlockCondition {
  type: UnlockType
  stepId: string
  minScore: number
  requiredEvents: string[]
}

class ScoringConfig {
  dimensions: ScoringDimension[]
  weights: ScoreWeights
  deductionItems: DeductionItem[]
}

class ScoreWeights {
  teacherWeight: number
  processWeight: number
  dataWeight: number
  totalConstraint: number
}

class ScoringDimension {
  TEACHER_SUBJECTIVE
  PROCESS_AUTO
  DATA_RESULT_AUTO
  DEDUCTION
}

class DeductionItem {
  id: string
  category: DeductionCategory
  description: string
  deductionValue: number
  relatedStepId: string
}

class DeductionCategory {
  SAFETY_VIOLATION
  OPERATION_IMPROPER
  SEQUENCE_ERROR
}

class ExecutionState {
  executionId: string
  sopId: string
  studentId: string
  currentState: ExecutionStatus
  currentNodeId: string
  nodeStates: Record<string, NodeState>
  executionGraph: ExecutionGraph
  violations: Violation[]
  startTime: number
  endTime: number
}

class ExecutionStatus {
  IDLE
  RUNNING
  PAUSED
  COMPLETED
  FAILED
}

class NodeState {
  status: NodeStatus
  startTime: number
  endTime: number
  detectedEvents: DetectedEvent[]
  score: number
  violations: Violation[]
  loopCount: number
}

class NodeStatus {
  PENDING
  ACTIVE
  COMPLETED
  FAILED
  SKIPPED
  LOCKED
}

class ExecutionGraph {
  nodes: GraphNode[]
  edges: GraphEdge[]
  currentNodeId: string
}

class GraphNode {
  stepId: string
  nodeType: NodeType
  isBranchPoint: boolean
}

class GraphEdge {
  fromStepId: string
  toStepId: string
  conditionId: string
  edgeType: EdgeType
}

class EdgeType {
  SEQUENTIAL
  CONDITIONAL
  LOOP_BACK
}

class ScoreReport {
  executionId: string
  sopId: string
  studentId: string
  timestamp: string
  dimensions: DimensionScore[]
  totalScore: number
  violations: Violation[]
  vetoTriggered: boolean
  feedback: string
  videoSegments: VideoSegmentRef[]
}

class DimensionScore {
  dimension: ScoringDimension
  rawScore: number
  weightedScore: number
  weight: number
  details: ScoreDetail[]
}

class ScoreDetail {
  stepId: string
  stepName: string
  score: number
  reason: string
  confidence: number
}

class GroupScoreReport {
  groupId: string
  sopId: string
  memberScores: MemberScoreContribution[]
  groupTotalScore: number
  groupRank: number
}

class MemberScoreContribution {
  studentId: string
  studentName: string
  personalScore: number
  contributionWeight: number
  contributionScore: number
}

class CorrectionFeedback {
  id: string
  type: FeedbackType
  stepId: string
  severity: Severity
  message: string
  correction: string
  imageUrl: string
  timestamp: number
}

class FeedbackType {
  SAFETY_ALERT
  CRITICAL_ERROR
  MINOR_WARNING
  CORRECTION_HINT
}

class Severity {
  SAFETY
  CRITICAL
  MINOR
}

class VideoSegment {
  segmentId: string
  executionId: string
  stepId: string
  startTime: number
  endTime: number
  annotations: Annotation[]
}

class Annotation {
  type: AnnotationType
  bbox: BoundingBox
  confidence: number
  label: string
  timestamp: number
}

class AnnotationType {
  OBJECT_DETECTION
  POSE_KEYPOINT
  HAND_GESTURE
  DEVIATION_MARKER
}

SopDefinition "1" *-- "many" StepNode
SopDefinition "1" *-- "1" ScoringConfig
StepNode "1" *-- "many" ConditionExpression
StepNode "1" *-- "many" BranchDefinition
StepNode "1" *-- "0..1" LoopDefinition
StepNode "1" *-- "0..1" LockControl
ScoringConfig "1" *-- "1" ScoreWeights
ScoringConfig "1" *-- "many" DeductionItem
ExecutionState "1" *-- "1" ExecutionGraph
ExecutionGraph "1" *-- "many" GraphNode
ExecutionGraph "1" *-- "many" GraphEdge
ScoreReport "1" *-- "many" DimensionScore
GroupScoreReport "1" *-- "many" MemberScoreContribution
VideoSegment "1" *-- "many" Annotation

@enduml
```

**对象关系说明**：

1. **SopDefinition → StepNode**：组合关系，一个SOP定义包含多个步骤节点。StepNode新增了nodeType、conditions、branches、loop、lockControl字段，用于支持条件化流程和节点管控。

2. **ExecutionState → ExecutionGraph**：组合关系，执行状态包含执行图。ExecutionGraph为有向图结构，GraphNode为节点，GraphEdge为边（支持顺序边、条件边、回环边）。

3. **ScoreReport → DimensionScore**：组合关系，评分报告包含四个维度的得分。每个DimensionScore包含该维度的原始分、加权分和权重。

4. **GroupScoreReport → MemberScoreContribution**：组合关系，小组评分报告包含每个成员的贡献分摊。

5. **VideoSegment → Annotation**：组合关系，视频片段包含多个AI标注（目标检测框、姿态关键点、手势、偏差标记）。

**对象生命周期**：

- **SopDefinition**：由教师创建，经过验证后持久化存储。可被多次执行，每次执行创建独立的ExecutionState。
- **ExecutionState**：由SopDefinition实例化，经历idle→running→paused→completed/failed的生命周期。支持exportState/importState持久化。
- **ScoreReport**：由ExecutionState完成后生成，包含四维度评分明细。持久化存储，支持后续查询和追溯。
- **CorrectionFeedback**：由检测端实时生成，通过推送通道发送到学生端，为瞬态对象，推送后可持久化为审计日志。
- **VideoSegment**：由录制标记器在录制过程中实时生成，与ScoreReport关联后持久化存储。

**持久化策略**：

- SopDefinition：JSON文件存储（`app_data_dir/sop_definitions/`），支持导入导出
- ExecutionState：内存为主，定期快照到JSON文件（`app_data_dir/execution_states/`）
- ScoreReport：JSON文件存储（`app_data_dir/score_reports/`），支持CSV导出
- VideoSegment：录制文件 + 标记元数据（`recording_path/segments/`），标记为JSON侧car文件
- CorrectionFeedback：内存为主，审计日志持久化（`app_data_dir/feedback_logs/`）

---

### 2.4 模块划分与依赖关系

#### 2.4.1 模块划分

| 模块 | 包含组件 | 职责 | 优先级 |
|------|---------|------|--------|
| SOP DSL扩展模块 | sopDSL.js（扩展） | 扩展DSL支持条件/分支/循环/节点类型/评分维度 | P0 |
| 图状状态机模块 | GraphStateMachine（新增） | 替代线性状态机，支持条件跳转/分支/循环 | P0 |
| 条件判断引擎 | ConditionEngine（新增） | 条件表达式解析和求值 | P0 |
| 多维评分引擎 | MultiDimScoringEngine（新增） | 四维度权重评分计算 | P1 |
| 小组评分聚合 | GroupScoreAggregator（新增） | 小组成绩聚合和分摊计算 | P2 |
| 实时推送模块 | PushClient + ws_server（新增） | WebSocket事件推送通道 | P1 |
| 纠错反馈UI | CorrectionFeedbackPanel（新增） | 纠错反馈展示组件 | P1 |
| 评分报告UI | ScoreReportPanel（新增） | 四维度评分报告展示 | P2 |
| 权重配置UI | WeightConfigPanel（新增） | 评分权重配置管理界面 | P1 |
| 视频片段关联 | VideoSegmentLinker（新增） | 评分事件→视频片段关联 | P2 |
| AI标注回放 | AnnotationReplayPlayer（新增） | AI标注可视化回放播放器 | P2 |
| 节点管控扩展 | sopStateMachine.js（扩展） | 强制/可选节点、锁控、回溯 | P1 |
| 检测服务扩展 | eventRecognizer.js（扩展） | 复合事件判断、时序轨迹 | P1 |
| 模型管理扩展 | model_registry.rs + models.rs（扩展） | 模型热加载、在线更新 | P1 |

#### 2.4.2 依赖关系图

```plantuml
@startuml ModuleDependencies
!theme plain
title 模块依赖关系

package "P0 - 核心基础" {
  [SOP DSL扩展] as dslExt
  [图状状态机] as graphSM
  [条件判断引擎] as condEngine
}

package "P1 - 关键功能" {
  [多维评分引擎] as multiScore
  [实时推送模块] as pushModule
  [纠错反馈UI] as feedbackUI
  [权重配置UI] as weightUI
  [节点管控扩展] as lockExt
  [检测服务扩展] as detectExt
  [模型管理扩展] as modelExt
}

package "P2 - 增强功能" {
  [小组评分聚合] as groupScore
  [评分报告UI] as reportUI
  [视频片段关联] as videoLink
  [AI标注回放] as replayUI
}

' P0内部依赖
graphSM --> dslExt : 读取扩展DSL定义
graphSM --> condEngine : 条件求值
condEngine --> dslExt : 解析条件表达式

' P1依赖P0
multiScore --> dslExt : 读取评分配置
multiScore --> graphSM : 获取执行状态
pushModule --> graphSM : 订阅状态机事件
feedbackUI --> pushModule : 接收推送事件
weightUI --> multiScore : 配置权重
lockExt --> graphSM : 锁控逻辑
detectExt --> graphSM : 事件注入
modelExt --> detectExt : 模型加载

' P2依赖P1
groupScore --> multiScore : 聚合个人评分
reportUI --> multiScore : 展示评分数据
reportUI --> groupScore : 展示小组评分
videoLink --> pushModule : 关联事件时间戳
replayUI --> videoLink : 回放标注数据

@enduml
```

### 2.5 实施路径与优先级排序

#### 2.5.1 实施阶段划分

**阶段一：核心基础重构（P0）— 预计3-4周**

| 任务 | 工作量 | 依赖 | 说明 |
|------|--------|------|------|
| SOP DSL扩展：增加nodeType、conditions、branches、loop、lockControl字段 | 1周 | 无 | 向后兼容设计，旧版SOP自动适配 |
| 条件判断引擎：实现条件表达式解析和求值 | 1周 | SOP DSL扩展 | 支持数据条件、状态条件、组合条件 |
| 图状状态机：重构线性状态机为图状结构 | 1.5周 | 条件判断引擎 | 核心挑战，需保持旧版API兼容 |

**阶段二：关键功能开发（P1）— 预计5-6周**

| 任务 | 工作量 | 依赖 | 说明 |
|------|--------|------|------|
| 多维评分引擎：四维度权重评分 | 1.5周 | 图状状态机 | 替代SOPScoringEngine，保持旧版兼容 |
| 节点管控扩展：强制/可选节点、锁控、回溯 | 1周 | 图状状态机 | 扩展状态机的节点管控能力 |
| 实时推送模块：WebSocket推送通道 | 1周 | 图状状态机 | Rust后端WebSocket服务 + 前端PushClient |
| 纠错反馈UI：纠错反馈展示组件 | 1周 | 实时推送模块 | 安全/严重/一般三级反馈UI |
| 权重配置UI：管理后台权重配置 | 0.5周 | 多维评分引擎 | 教师自定义权重配置界面 |
| 检测服务扩展：复合事件判断 | 0.5周 | 图状状态机 | 扩展EventRecognizer的复合判断能力 |
| 模型管理扩展：模型热加载 | 0.5周 | 无 | 扩展model_registry.rs |

**阶段三：增强功能开发（P2）— 预计4-5周**

| 任务 | 工作量 | 依赖 | 说明 |
|------|--------|------|------|
| 小组评分聚合：小组成绩聚合和分摊 | 1周 | 多维评分引擎 | 个人→小组的评分聚合模型 |
| 评分报告UI：四维度评分报告展示 | 1周 | 多维评分引擎 + 小组评分聚合 | 教师端+学生端报告界面 |
| 视频片段关联：评分事件→视频片段 | 1周 | 实时推送模块 | 扩展recording_markers.rs |
| AI标注回放：标注可视化回放播放器 | 1周 | 视频片段关联 | 检测结果标注叠加回放 |

#### 2.5.2 优先级排序逻辑

优先级排序遵循以下原则：
1. **P0优先**：条件化流程逻辑（需求6）是最大挑战且是其他功能的基础，必须先完成
2. **P1次之**：评分升级（需求7）和实时纠错（需求4）是核心业务价值，依赖P0完成
3. **P2最后**：评分展示（需求8）和小组评分是增强功能，依赖P1完成

需求覆盖映射：
- 需求1（兼容性与AI视觉）：P1检测服务扩展 + P1模型管理扩展
- 需求2（智能感知与数据采集）：P1模型管理扩展（边缘计算节点）
- 需求3（多维度操作行为分析）：P1检测服务扩展
- 需求4（实时交互纠错）：P1实时推送模块 + P1纠错反馈UI
- 需求5（智能节点管控）：P0图状状态机 + P1节点管控扩展
- 需求6（条件化流程逻辑）：P0全部三个任务
- 需求7（评分构成及权重）：P1多维评分引擎 + P1权重配置UI
- 需求8（评分结果展示）：P2全部四个任务

### 2.6 风险评估与应对措施

| 风险项 | 风险等级 | 影响范围 | 应对措施 |
|--------|---------|---------|---------|
| 图状状态机重构导致现有功能回归 | **高** | 所有SOP执行功能 | 1. 保持旧版SOPStateMachine API兼容，GraphStateMachine作为超集；2. 编写回归测试覆盖所有现有SOP执行场景；3. 采用适配器模式，旧版线性SOP自动转换为线性图 |
| 条件表达式引擎性能瓶颈 | **中** | 条件化流程执行延迟 | 1. 条件表达式预编译为AST，避免每次求值重新解析；2. 条件求值结果缓存，相同条件不重复求值；3. 设置求值超时阈值（10ms），超时降级为默认路径 |
| WebSocket推送在弱网环境下不可靠 | **中** | 实时纠错反馈延迟 | 1. 推送消息增加序号和ACK确认机制；2. 弱网降级为本地检测+本地纠错（学生端自带检测能力）；3. 推送失败后重试3次，仍失败则记录日志待恢复后补发 |
| 四维度评分权重配置错误（总和≠100%） | **低** | 评分结果不正确 | 1. 前端UI实时校验权重总和，不允许保存不等于100%的配置；2. 后端API增加权重校验拦截；3. 数据库层增加约束检查 |
| 实训专用YOLO模型训练数据不足 | **高** | AI视觉识别准确率<80% | 1. 先使用通用YOLOX-S模型+颜色特征检测（fire_detection.rs）覆盖基础场景；2. 逐步采集实训场景数据，使用迁移学习微调模型；3. 设置模型准确率监控，低于阈值时降级为规则匹配 |
| 评分→视频片段关联的时间戳精度不足 | **中** | 视频追溯不准确 | 1. 使用毫秒级时间戳标记，录制帧率与检测帧率对齐（10fps）；2. 关联时增加前后缓冲（±500ms），确保关键操作不被截断；3. 支持手动调整片段边界 |
| 小组评分聚合的分摊算法争议 | **低** | 小组评分公平性 | 1. 提供多种分摊策略（均分/按权重/按贡献度），教师可选择；2. 默认采用按权重分摊，权重=个人得分/小组总分；3. 分摊结果支持教师手动调整 |
| 模型热加载导致推理服务中断 | **中** | 检测服务短暂不可用 | 1. 采用双缓冲策略，新模型加载完成后再切换，旧模型保持可用；2. 模型加载在独立线程执行，不阻塞推理线程；3. 加载失败自动回退到旧模型 |
| 旧版SOP定义导入后条件字段缺失 | **低** | 条件化流程功能不可用 | 1. 旧版SOP导入时自动填充默认值（nodeType=required, conditions=[], branches=[]）；2. 验证器对旧版SOP跳过条件字段验证；3. UI提示教师补充条件配置 |
| 多学生并发推送导致服务端负载过高 | **中** | 推送延迟增大 | 1. 推送消息批量发送（100ms窗口聚合）；2. 按严重程度优先级排序，安全告警优先推送；3. 设置推送速率限制，超过阈值时降级为仅推送安全告警 |

---

### 2.7 关键技术决策

#### 2.7.1 图状状态机 vs 线性状态机（需求6）

**决策**：重构为图状状态机，保留线性状态机作为特例

**理由**：
- 条件分支和循环是需求6的硬性要求，线性状态机无法支持
- 图状状态机是线性状态机的超集，线性SOP可表示为无分支的线性图
- 采用适配器模式，旧版SOPStateMachine的API保持兼容

**实现策略**：
- ExecutionGraph为有向图结构，GraphNode对应StepNode，GraphEdge对应步骤间的转移关系
- 边的类型：SEQUENTIAL（顺序边，默认）、CONDITIONAL（条件边，带条件表达式）、LOOP_BACK（回环边，循环回到前序节点）
- 状态机遍历图时，先求值当前节点的条件表达式，根据求值结果选择边，确定下一节点

#### 2.7.2 WebSocket vs Tauri Event System（需求4）

**决策**：优先使用Tauri Event System，WebSocket作为跨设备场景的补充

**理由**：
- Tauri Event System为框架内置能力，无需额外依赖，性能最优
- 单机场景（教师端+学生端在同一设备）使用Tauri Event System即可
- 跨设备场景（边缘计算节点→服务端→学生端）使用WebSocket

**实现策略**：
- PushClient抽象推送接口，底层适配Tauri Event和WebSocket两种实现
- 单机模式：Tauri `emit`/`listen` 实现跨窗口事件推送
- 跨设备模式：Rust后端WebSocket Server + 前端WebSocket Client

#### 2.7.3 评分引擎重构策略（需求7-8）

**决策**：新建MultiDimScoringEngine，保留SOPScoringEngine作为兼容层

**理由**：
- 四维度评分模型与单维度评分模型的数据结构差异较大，直接修改SOPScoringEngine风险高
- 新建引擎可独立开发和测试，不影响现有评分功能
- 通过适配器模式，MultiDimScoringEngine可调用SOPScoringEngine的步骤评分逻辑作为过程评价维度的一部分

**实现策略**：
- MultiDimScoringEngine包含四个维度计算器：TeacherScoreCalculator、ProcessScoreCalculator、DataResultScoreCalculator、DeductionCalculator
- ProcessScoreCalculator内部调用SOPScoringEngine的步骤评分逻辑
- 评分报告结构扩展，同时包含旧版字段（stepScores）和新版字段（dimensions）

#### 2.7.4 条件表达式语法选择（需求6）

**决策**：自定义轻量级表达式语法，不引入第三方表达式引擎

**理由**：
- 条件表达式需求相对简单（数据比较、状态判断、逻辑组合），不需要完整的脚本引擎
- 自定义语法可精确控制安全边界，避免注入风险
- 轻量级实现减少依赖，降低打包体积

**实现策略**：
- 语法格式：`${stepId.result.field} operator value` 和 `${stepId.status} operator value`
- 支持操作符：>、<、>=、<=、==、!=
- 支持逻辑组合：AND、OR、NOT
- 解析为AST后求值，支持预编译和缓存
