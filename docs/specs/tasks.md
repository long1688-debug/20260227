# 智能实训教学系统 - 编码任务规划

## 任务总览

- **总计**：15个任务组，52个子任务
- **阶段划分**：阶段一（核心基础重构）→ 阶段二（关键功能开发）→ 阶段三（增强功能开发）
- **需求覆盖**：8项功能需求全部映射到具体任务
- **技术栈**：Tauri 2.11 (Rust) + Vue 3 + ONNX Runtime

---

## 阶段一：核心基础重构（P0）

> 本阶段是整个系统升级的基础，重点解决需求6（条件化流程逻辑）的核心架构挑战。所有后续功能均依赖本阶段成果。

### 1. SOP DSL扩展 — 数据结构升级

**涉及文件**：`src/services/sopDSL.js`
**预估工作量**：5天
**优先级**：P0
**依赖**：无
**覆盖需求**：需求5（节点类型）、需求6（条件/分支/循环）、需求7（评分维度配置）

- [ ] 扩展StepNode数据结构，增加`nodeType`字段（"required" | "optional"），默认值为"required"，确保旧版SOP向后兼容
- [ ] 扩展StepNode数据结构，增加`conditions`字段（ConditionExpression[]），定义条件表达式数组，支持data_condition/status_condition/composite_condition三种类型
- [ ] 扩展StepNode数据结构，增加`branches`字段（BranchDefinition[]），定义分支跳转目标，支持skip/goto/if-else三种动作
- [ ] 扩展StepNode数据结构，增加`loop`字段（LoopDefinition），定义循环控制参数，支持count_loop/condition_loop两种循环类型及退出条件
- [ ] 扩展StepNode数据结构，增加`lockControl`字段（LockControl），定义锁控配置，包含isLocked、unlockConditions、allowRollback
- [ ] 扩展SopDefinition数据结构，增加`scoringConfig`字段（ScoringConfig），包含dimensions、weights、deductionItems，用于四维度评分配置
- [ ] 扩展SOPDSLValidator验证器，增加新字段的验证规则：nodeType枚举校验、conditions表达式语法校验、branches目标stepId存在性校验、loop退出条件校验、weights总和=100%校验
- [ ] 扩展SOPDSLBuilder流式构建器，增加`withNodeType()`、`withConditions()`、`withBranches()`、`withLoop()`、`withLockControl()`、`withScoringConfig()`方法
- [ ] 实现旧版SOP自动兼容适配器：导入旧版线性SOP时自动填充默认值（nodeType=required, conditions=[], branches=[], loop=null, lockControl=null, scoringConfig=默认20/40/40）

### 2. 条件判断引擎 — 表达式解析与求值

**涉及文件**：`src/services/conditionEngine.js`（新增）
**预估工作量**：4天
**优先级**：P0
**依赖**：任务1（SOP DSL扩展）
**覆盖需求**：需求6（条件化流程逻辑）
**并行可能**：任务1完成后可与任务3的图数据结构定义部分并行

- [ ] 定义条件表达式AST数据结构：ConditionAST节点类型（DataConditionNode、StatusConditionNode、CompositeConditionNode、BinaryOpNode、ValueNode），支持序列化/反序列化
- [ ] 实现条件表达式词法分析器（Lexer）：解析`${stepId.result.field}`变量引用、`> < >= <= == !=`操作符、`AND OR NOT`逻辑关键字、数字和字符串字面量
- [ ] 实现条件表达式语法分析器（Parser）：将词法单元流解析为AST，支持括号分组优先级、AND/OR/NOT逻辑组合、嵌套组合条件
- [ ] 实现条件表达式求值器（Evaluator）：遍历AST执行求值，从ExecutionState中提取变量值（stepId.result.field、stepId.status），执行比较和逻辑运算，返回boolean结果
- [ ] 实现条件表达式预编译和缓存机制：首次解析后缓存AST，相同表达式直接复用AST求值，设置10ms求值超时阈值，超时降级为默认路径（false）

### 3. 图状状态机 — 核心架构重构

**涉及文件**：`src/services/graphStateMachine.js`（新增）、`src/services/sopStateMachine.js`（兼容适配）
**预估工作量**：7天
**优先级**：P0
**依赖**：任务1（SOP DSL扩展）、任务2（条件判断引擎）
**覆盖需求**：需求6（条件化流程逻辑）、需求5（节点管控基础）
**风险**：最高风险任务，需保持旧版API完全兼容

- [ ] 定义ExecutionGraph数据结构：GraphNode（stepId, nodeType, isBranchPoint）、GraphEdge（fromStepId, toStepId, conditionId, edgeType: SEQUENTIAL|CONDITIONAL|LOOP_BACK），支持序列化
- [ ] 实现图构建器GraphBuilder：从SopDefinition的steps数组构建ExecutionGraph，无分支/循环的线性SOP自动构建为线性图（无CONDITIONAL/LOOP_BACK边），有条件的步骤生成CONDITIONAL边
- [ ] 实现图遍历引擎核心循环：节点求值（检查当前节点条件）→条件判断（调用ConditionEngine求值）→分支选择（根据求值结果选择边）→节点执行（激活目标节点）→完成验证（检查完成条件）→下一节点
- [ ] 实现条件跳转逻辑：skip动作（满足条件→跳过当前节点，标记为skipped，前进到下一节点）、goto动作（满足条件→跳转到指定stepId的节点），记录跳转历史
- [ ] 实现if-else分支流程控制：根据条件求值结果选择不同分支边，支持多路分支（switch-case语义），未匹配任何分支时走默认顺序边
- [ ] 实现loop循环流程控制：count_loop（执行指定次数后退出）、condition_loop（每次循环前求值退出条件），支持maxIterations上限保护和exitCondition表达式
- [ ] 实现状态导出/导入：exportState导出ExecutionState（含ExecutionGraph、nodeStates、currentNodeId），fromExportedState恢复状态，兼容旧版SOPStateMachine的exportState/importState格式
- [ ] 实现事件监听机制：on(event, callback)支持注册stepActivated/stepCompleted/stepSkipped/branchTaken/loopIteration/violationDetected事件，兼容旧版SOPStateMachine的事件API
- [ ] 实现SOPStateMachine兼容适配层：旧版API（start/pause/resume/stop/getCurrentStep等）委托到GraphStateMachine，线性SOP通过适配器无缝运行

---

## 阶段二：关键功能开发（P1）

> 本阶段在P0基础上开发核心业务功能，包括评分升级、实时纠错、节点管控增强等。

### 4. 多维评分引擎 — 四维度权重评分

**涉及文件**：`src/services/multiDimScoringEngine.js`（新增）、`src/services/sopScoringEngine.js`（兼容层）
**预估工作量**：6天
**优先级**：P1
**依赖**：任务1（SOP DSL扩展-scoringConfig）、任务3（图状状态机-执行状态）
**覆盖需求**：需求7（评分构成及权重配置）
**并行可能**：可与任务5、6、7并行开发

- [ ] 定义评分数据结构：ScoringConfig（dimensions, weights, deductionItems）、ScoreWeights（teacherWeight, processWeight, dataWeight, totalConstraint=100）、DimensionScore（dimension, rawScore, weightedScore, weight, details）
- [ ] 实现TeacherScoreCalculator维度计算器：接收教师主观评分输入（submitTeacherScore接口），计算教师维度原始分（0-100），支持评语注释
- [ ] 实现ProcessScoreCalculator维度计算器：内部调用SOPScoringEngine的步骤评分逻辑，将步骤完成状态+姿态偏差+事件匹配结果汇总为过程维度原始分（0-100）
- [ ] 实现DataResultScoreCalculator维度计算器：基于参数化数据评分规则（step.parameters中的dataScoringRules），从步骤执行结果中提取数据值，按规则计算数据维度原始分（0-100）
- [ ] 实现DeductionCalculator维度计算器：分类管理扣分项（SAFETY_VIOLATION/OPERATION_IMPROPER/SEQUENCE_ERROR），支持独立扣分值配置，扣分项关联到具体stepId
- [ ] 实现权重校验逻辑：前端UI实时校验teacherWeight+processWeight+dataWeight==100，后端API增加权重校验拦截，不合法配置返回错误
- [ ] 实现四维度加权汇总计算：totalScore = (teacherScore × teacherWeight% + processScore × processWeight% + dataScore × dataWeight%) - deductionTotal，vetoTriggered时totalScore=0
- [ ] 实现评分报告生成：ScoreReport包含dimensions[]（四维度明细）、totalScore、violations[]（含分类）、vetoTriggered、feedback、videoSegmentRefs[]，同时保留旧版字段（stepScores）确保兼容

### 5. 节点管控扩展 — 强制节点与回溯机制

**涉及文件**：`src/services/graphStateMachine.js`（扩展）、`src/services/sopStateMachine.js`（扩展）
**预估工作量**：4天
**优先级**：P1
**依赖**：任务3（图状状态机）
**覆盖需求**：需求5（智能节点管控与步骤约束）
**并行可能**：可与任务4、6、7并行开发

- [ ] 实现强制/可选节点类型逻辑：required节点必须完成才能推进，optional节点可跳过，nodeType字段驱动行为差异，UI展示区分标识
- [ ] 实现强制节点顺序锁控（硬约束）：required节点处于LOCKED状态时不可激活，必须满足unlockConditions（前置步骤完成+事件验证+评分阈值）才解锁，_validateDependencies扩展为多重验证
- [ ] 实现步骤回溯机制：rollbackToStep(executionId, stepId)支持暂停→回溯→恢复，回溯时重置目标节点及后续节点的状态为pending，保留回溯前的状态快照用于审计
- [ ] 实现设备故障检测和处理流程：检测摄像头断连（RealDetectionService心跳超时）、推理服务异常（ONNX Runtime错误），故障时自动暂停状态机并发出alert事件，故障恢复后支持resume继续执行

### 6. 实时推送模块 — WebSocket与Tauri Event双通道

**涉及文件**：`src-tauri/src/ws_server.rs`（新增）、`src/services/pushClient.js`（新增）
**预估工作量**：5天
**优先级**：P1
**依赖**：任务3（图状状态机-事件订阅）
**覆盖需求**：需求4（实时交互式指导与纠错反馈）
**并行可能**：可与任务4、5、7并行开发

- [ ] 定义推送数据结构：CorrectionFeedback（id, type: safety_alert|critical_error|minor_warning|correction_hint, stepId, severity: safety|critical|minor, message, correction, imageUrl, timestamp）、SafetyAlert（独立安全告警结构）
- [ ] 实现Rust后端WebSocket Server基础架构：`src-tauri/src/ws_server.rs`，支持多客户端连接管理、消息广播、按studentId定向推送、连接心跳保活
- [ ] 实现Tauri Event System推送适配层：单机模式下使用Tauri `emit`/`listen`实现跨窗口事件推送，定义事件名规范（sop:correction-feedback、sop:safety-alert），零额外依赖
- [ ] 实现PushClient前端推送客户端：抽象推送接口（connect/disconnect/onMessage/send），底层适配Tauri Event和WebSocket两种实现，自动检测运行模式选择最优通道
- [ ] 实现错误分级判定逻辑：根据SOP约束类型和评分规则自动判定错误级别——veto触发→safety、deduction触发→critical、deviation超限→minor，分级结果驱动推送通道和UI展示策略
- [ ] 实现推送消息ACK确认和重试机制：消息携带序号字段，接收端返回ACK，未收到ACK时重试3次（间隔200ms），仍失败则记录日志待恢复后补发，安全告警优先级最高不受速率限制

### 7. 纠错反馈UI — 三级反馈展示组件

**涉及文件**：`src/components/CorrectionFeedbackPanel.vue`（新增）
**预估工作量**：4天
**优先级**：P1
**依赖**：任务6（实时推送模块）
**覆盖需求**：需求4（实时交互式指导与纠错反馈）
**并行可能**：任务6完成后可与任务8、9并行开发

- [ ] 实现安全告警弹窗组件（SAFETY级别）：红色全屏弹窗，包含错误描述+纠错指引+关联步骤标识，支持语音播报（Web Speech API），弹窗不可关闭直到确认
- [ ] 实现严重错误警告横幅组件（CRITICAL级别）：橙色顶部横幅，包含错误类型说明+图文纠错指引，横幅可手动关闭，关闭后转为侧边栏提示卡片
- [ ] 实现一般提示卡片组件（MINOR级别）：黄色侧边提示卡片，包含文字说明+建议操作，卡片自动消失（10秒）或手动关闭，不打断操作流程
- [ ] 实现场景自适应反馈引擎：根据错误严重程度、当前步骤上下文、历史错误频率动态调整反馈方式——首次一般错误仅卡片提示，重复同类错误升级为横幅，安全错误始终弹窗
- [ ] 实现纠错指引内容库：为常见错误类型预设纠错指引文本和示意图（如"试管持握角度过大→请调整至45°倾斜"），支持SOP DSL中自定义纠错指引（step.expertNotes扩展），教师可编辑补充

### 8. 权重配置UI — 教师后台评分权重管理

**涉及文件**：`src/components/WeightConfigPanel.vue`（新增）
**预估工作量**：2天
**优先级**：P1
**依赖**：任务4（多维评分引擎-权重数据结构）
**覆盖需求**：需求7（评分构成及权重配置）
**并行可能**：可与任务7、9并行开发

- [ ] 实现权重配置管理界面：三个滑块控件（教师主观/过程评价/数据结果），实时显示当前占比和总和，总和≠100%时禁用保存按钮并红色提示，提供"恢复默认"按钮一键重置为20/40/40
- [ ] 实现扣分项管理界面：支持添加/编辑/删除扣分项，每项包含类别（安全违规/操作不当/顺序错乱）、描述、扣分值、关联步骤，扣分项列表可排序和筛选

### 9. 检测服务扩展 — 复合事件与时序轨迹

**涉及文件**：`src/services/eventRecognizer.js`（扩展）、`src/services/pose-rules.js`（扩展）、`src/services/expertLibrary.js`（扩展）
**预估工作量**：4天
**优先级**：P1
**依赖**：任务3（图状状态机-事件注入）
**覆盖需求**：需求1（AI视觉识别增强）、需求3（多维度操作行为分析）
**并行可能**：可与任务7、8并行开发

- [ ] 扩展EventRecognizer增加复合事件判断逻辑：支持"设备出现+操作姿势"的组合判断（如YOLO检测到试管+MediaPipe检测到手部握持→判定"使用试管"），复合事件定义在SOP DSL的events数组中通过compositeEvent字段配置
- [ ] 扩展EventRecognizer增加时序轨迹记录：为每个步骤维护动作轨迹时间序列（关键点位置序列+检测结果序列），支持轨迹回放和轨迹比对，轨迹数据存储在NodeState.detectedEvents中
- [ ] 扩展pose-rules.js增加握持姿势规则模板：为常见实训器材（试管、烧杯、滴管、万用表等）定义握持姿势规则集，规则包含手指关键点角度约束、手部与器材位置关系约束
- [ ] 创建仪器操作规则模板库：为每种仪器操作定义标准动作规则集（如"滴定操作"包含持滴管姿势+滴定速度+读数姿势），规则模板存储为JSON配置文件，支持教师自定义扩展

### 10. 模型管理扩展 — 热加载与边缘推理

**涉及文件**：`src-tauri/src/model_registry.rs`（扩展）、`src-tauri/src/ai_tracker.rs`（扩展）、`src-tauri/src/fire_detection.rs`（扩展）、`src-tauri/src/python_inference_manager.rs`（扩展）
**预估工作量**：4天
**优先级**：P1
**依赖**：无（可独立开发）
**覆盖需求**：需求1（AI模型库模块化）、需求2（边缘计算节点）
**并行可能**：可与阶段二所有任务并行开发

- [ ] 扩展model_registry.rs增加版本管理和在线更新：模型元数据增加version字段和updateUrl字段，支持检查更新→下载增量包→验证完整性→安装的完整流程，下载失败自动回退
- [ ] 扩展ai_tracker.rs增加模型热加载能力：采用双缓冲策略（新模型在独立线程加载，加载完成后原子切换，旧模型保持可用直到切换完成），loadModel/unloadModel命令支持运行时调用，加载失败自动回退到旧模型
- [ ] 扩展fire_detection.rs增加更多实训现象检测规则：增加溶液颜色变化检测（比色法）、沉淀生成检测（浊度变化）、气体产生检测（气泡检测），规则配置化支持教师自定义
- [ ] 扩展python_inference_manager.rs为独立边缘推理服务：支持远程TCP连接接收视频帧、返回推理结果，支持多模型并行推理（YOLOX+MediaPipe），提供健康检查和负载上报接口

---

## 阶段三：增强功能开发（P2）

> 本阶段在P1基础上开发增强功能，包括小组评分、评分报告展示、视频追溯等。

### 11. 小组评分聚合 — 个人到小组的成绩汇总

**涉及文件**：`src/services/groupScoreAggregator.js`（新增）
**预估工作量**：3天
**优先级**：P2
**依赖**：任务4（多维评分引擎）
**覆盖需求**：需求8（小组成绩与个人成绩关联）
**并行可能**：可与任务12、13、14并行开发

- [ ] 定义小组评分数据结构：GroupScoreReport（groupId, sopId, memberScores[], groupTotalScore, groupRank）、MemberScoreContribution（studentId, studentName, personalScore, contributionWeight, contributionScore）
- [ ] 实现小组评分聚合计算：从多个学生的ScoreReport中提取personalScore，按分摊策略计算每个成员的contributionScore，汇总为groupTotalScore，生成小组排名
- [ ] 实现多种分摊策略：均分策略（groupTotalScore = avg(personalScores)）、按权重策略（contributionWeight = personalScore / sum(personalScores)）、按贡献度策略（教师手动设定contributionWeight），默认采用按权重策略，教师可在后台切换
- [ ] 实现小组成绩报告生成：GroupScoreReport包含小组总分、成员贡献明细、小组排名、扣分项汇总，支持JSON和CSV导出

### 12. 评分报告UI — 四维度评分报告展示

**涉及文件**：`src/components/ScoreReportPanel.vue`（新增）
**预估工作量**：4天
**优先级**：P2
**依赖**：任务4（多维评分引擎）、任务11（小组评分聚合）
**覆盖需求**：需求8（评分结果展示与追溯）
**并行可能**：可与任务13、14并行开发

- [ ] 实现四维度评分报告展示组件（教师端）：展示四个维度的原始分/加权分/权重，扣分项明细及扣分原因分类展示，总分和排名，支持按学生/小组切换视图，支持导出PDF/CSV
- [ ] 实现四维度评分报告展示组件（学生端）：展示个人四维度得分、扣分项明细、总分，与小组成绩的关联展示（个人得分对小组的贡献分摊），支持查看评分依据
- [ ] 实现扣分项明细和分类展示：扣分项按SAFETY_VIOLATION/OPERATION_IMPROPER/SEQUENCE_ERROR三类分组展示，每项显示扣分原因、扣分值、关联步骤、时间戳，支持展开查看详细上下文
- [ ] 实现评分依据查看界面：教师和学生可点击具体评分项查看依据——关联步骤的执行状态、事件检测结果、姿态偏差数据、AI识别置信度，确保评分客观可追溯

### 13. 视频片段关联 — 评分事件与视频回放

**涉及文件**：`src-tauri/src/recording_markers.rs`（新增/扩展）、`src/services/videoSegmentLinker.js`（新增）
**预估工作量**：3天
**优先级**：P2
**依赖**：任务6（实时推送模块-事件时间戳）
**覆盖需求**：需求8（关联操作视频片段）
**并行可能**：可与任务12、14并行开发

- [ ] 扩展recording_markers.rs增加评分事件时间戳标记：在录制过程中实时写入标记（stepId、timestamp、eventType、scoreEvent），标记为JSON sidecar文件存储在`recording_path/segments/`目录，毫秒级精度与检测帧率对齐（10fps）
- [ ] 实现VideoSegmentLinker：评分事件→视频片段关联，从ScoreReport的videoSegmentRefs获取关联的segmentId，查询对应的VideoSegment（startTime, endTime, annotations），支持按stepId筛选片段，关联时增加±500ms缓冲确保关键操作不被截断
- [ ] 实现视频片段查询接口：getVideoSegments(executionId, stepId?)返回关联的视频片段列表，支持时间范围筛选和标注类型筛选，片段数据包含Annotation[]（目标检测框/姿态关键点/手势/偏差标记）

### 14. AI标注回放 — 标注可视化回放播放器

**涉及文件**：`src/components/AnnotationReplayPlayer.vue`（新增）
**预估工作量**：4天
**优先级**：P2
**依赖**：任务13（视频片段关联）
**覆盖需求**：需求8（AI识别标注回放）
**并行可能**：可与任务12、13前期并行，后期依赖任务13

- [ ] 实现AnnotationReplayPlayer回放播放器基础架构：视频播放器组件（基于canvas绘制），支持播放/暂停/拖拽进度条/倍速播放，从VideoSegment加载视频片段和标注数据，按时间戳同步叠加标注
- [ ] 实现目标检测标注叠加回放：在视频帧上实时绘制YOLO检测框（bbox + class label + confidence），框颜色按类别区分，置信度低于阈值时框为虚线，支持开关标注显示
- [ ] 实现姿态关键点标注叠加回放：在视频帧上实时绘制MediaPipe 33关键点骨架连线，关键点颜色按置信度区分（高置信度绿色/低置信度红色），支持显示偏差标记（与标准姿势的差异角度）
- [ ] 实现偏差标记可视化展示：在视频帧上叠加偏差比对结果——用箭头指示正确姿势方向、用颜色渐变表示偏差程度（绿色→黄色→红色），偏差数据从expertLibrary.js的deviationCalculator获取

### 15. 集成测试与验证 — 全链路质量保障

**涉及文件**：测试目录（`tests/`）
**预估工作量**：5天
**优先级**：P2
**依赖**：所有前置任务完成
**覆盖需求**：全部8项需求
**并行可能**：各测试子任务可并行编写

- [ ] 编写图状状态机回归测试：覆盖所有现有SOP执行场景（线性SOP执行、步骤跳转检测、依赖验证、禁忌约束、超时处理），确保GraphStateMachine完全兼容旧版SOPStateMachine行为
- [ ] 编写条件判断引擎单元测试：覆盖所有条件类型（data/status/composite）、所有操作符（> < >= <= == !=）、逻辑组合（AND/OR/NOT）、嵌套表达式、边界值、异常输入
- [ ] 编写多维评分引擎单元测试：覆盖四维度独立计算、权重校验（总和=100%）、加权汇总、veto触发、扣分项分类、旧版评分报告兼容性
- [ ] 编写实时推送模块集成测试：覆盖Tauri Event推送、WebSocket推送、ACK确认机制、重试逻辑、安全告警优先级、多学生并发推送
- [ ] 编写端到端SOP执行流程测试：从SOP创建→执行→条件分支→循环→评分→报告生成的完整链路，覆盖条件化流程、节点管控、实时纠错、四维度评分、小组评分、视频关联
- [ ] 编写旧版SOP兼容性验证测试：导入旧版线性SOP定义→自动适配→执行→评分→报告，确保旧版数据无缝迁移，所有旧版API行为不变

---

## 任务依赖关系总览

```
阶段一（P0）：
  任务1（SOP DSL扩展） ──→ 任务2（条件判断引擎） ──→ 任务3（图状状态机）
                                                    │
                                                    ↓
阶段二（P1）：
  任务3 ──→ 任务4（多维评分引擎） ──→ 任务8（权重配置UI）
  任务3 ──→ 任务5（节点管控扩展）
  任务3 ──→ 任务6（实时推送模块） ──→ 任务7（纠错反馈UI）
  任务3 ──→ 任务9（检测服务扩展）
  任务10（模型管理扩展）【独立并行】

阶段三（P2）：
  任务4 ──→ 任务11（小组评分聚合） ──→ 任务12（评分报告UI）
  任务6 ──→ 任务13（视频片段关联） ──→ 任务14（AI标注回放）
  全部 ──→ 任务15（集成测试与验证）
```

## 并行开发建议

| 并行批次 | 可并行任务 | 前置条件 |
|---------|-----------|---------|
| 批次A | 任务1（SOP DSL扩展） | 无 |
| 批次B | 任务2（条件引擎）+ 任务10（模型管理） | 任务1完成 |
| 批次C | 任务3（图状状态机） | 任务2完成 |
| 批次D | 任务4+5+6+9（并行） | 任务3完成 |
| 批次E | 任务7+8（并行） | 任务4、6完成 |
| 批次F | 任务11+12+13+14（并行） | 任务4、6完成 |
| 批次G | 任务15（集成测试） | 全部完成 |

## 需求覆盖映射

| 需求 | 覆盖任务 | 覆盖程度 |
|------|---------|---------|
| 需求1：兼容性与AI视觉识别 | 任务9（检测扩展）+ 任务10（模型管理） | 完全覆盖 |
| 需求2：智能感知与数据采集 | 任务10（边缘推理服务） | 完全覆盖 |
| 需求3：多维度操作行为分析 | 任务9（复合事件+时序轨迹+规则模板） | 完全覆盖 |
| 需求4：实时交互式指导与纠错 | 任务6（推送模块）+ 任务7（纠错UI） | 完全覆盖 |
| 需求5：智能节点管控与步骤约束 | 任务1（nodeType/lockControl）+ 任务5（管控扩展） | 完全覆盖 |
| 需求6：条件化流程逻辑与动态路径 | 任务1（conditions/branches/loop）+ 任务2（条件引擎）+ 任务3（图状状态机） | 完全覆盖 |
| 需求7：评分构成及权重配置 | 任务1（scoringConfig）+ 任务4（多维评分）+ 任务8（权重UI） | 完全覆盖 |
| 需求8：评分结果展示与追溯 | 任务11（小组聚合）+ 任务12（报告UI）+ 任务13（视频关联）+ 任务14（标注回放） | 完全覆盖 |
