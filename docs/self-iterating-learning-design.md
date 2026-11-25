# 视觉分析自我迭代学习 — 完整技术设计

> 版本：v1.0  日期：2026-10-28
> 范围：Tauri 2.11 + Vue 3 培训教学系统的"视觉分析"功能
> 目标：让视觉分析从"固定模型推理"进化为"可从使用数据中持续自我改进"的系统

---

## 1. 概述

### 1.1 问题陈述

当前视觉分析功能所有模型均为**预训练固定 ONNX**，运行时只做前向推理，权重永不更新。具体表现：

| 模型 | 文件 | 现状 |
|------|------|------|
| YOLOX 物体检测 | `yolox_s.onnx` / `yolox_nano.onnx` | 固定 COCO 80 类，阈值硬编码 0.5 |
| RTMPose 姿态 | `rtmpose-t.onnx` | 固定 17 关键点 |
| IS-Net 人像分割 | `isnet_rmbg.onnx` | 固定权重 |
| YOLOv8 AI 跟踪 | `yolov8n.onnx` | 固定权重 |
| 专注度计算 | 无模型（几何公式） | 眼睛开合度/偏航角阈值硬编码 |
| 情绪分析 | 无模型 | 基于专注度推断 / `rand` 随机 |
| 火焰检测 | 无模型 | 像素颜色阈值硬编码 |
| 姿态规则 | `pose-rules.js` | 用户手动配置 JSON 阈值 |

**痛点**：不同教室光照、不同学员体型、不同操作工位下，硬编码阈值导致误报/漏报；模型无法适应特定场景。

### 1.2 设计目标

构建**四层渐进式自我迭代学习体系**，每层独立可用、可单独部署：

| 层级 | 名称 | 改进对象 | 是否需训练框架 | 落地周期 |
|------|------|---------|--------------|---------|
| L1 | 规则层自迭代 | 阈值/基线参数 | 否（纯统计） | 1-2 天 |
| L2 | 反馈数据闭环 | 标注数据集 | 否（数据采集） | 3-5 天 |
| L3 | 离线微调 + 热更新 | 模型权重 | 是（外部 Python） | 1-2 周 |
| L4 | 在线增量学习 | 模型权重（实时） | 是（candle-burn / Python 服务） | 研究级 |

### 1.3 设计原则

1. **渐进增强**：L1 不依赖 L2-L4，L2 不依赖 L3-L4；每层独立交付价值
2. **不破坏现有推理**：学习在旁路进行，推理主路径零延迟影响
3. **数据安全**：反馈数据本地存储优先，上传需用户确认
4. **可回滚**：每次模型/规则更新保留版本快照，支持一键回滚
5. **约束遵从**：学生端不打包训练框架；接收端不含 CUDA/cuDNN

---

## 2. 现状架构分析

### 2.1 现有数据流

```
摄像头/视频帧 (video元素)
  ├─ YOLO检测 → visionStore.detectObjects → onnxruntime-web (前端WASM) → objects[]
  ├─ 姿态分析 → visionStore.detectPose → invoke('detect_pose') → Rust ort (YOLOX+RTMPose) → PoseDetection[]
  ├─ 火焰检测 → invoke('detect_fire_smoke') → Rust 像素阈值 → FireSmokeDetectionResult
  └─ AI跟踪 → LLP帧 → Rust ai_tracker → YOLO → PTZ云台控制
```

### 2.2 可复用基础设施

| 设施 | 位置 | 复用方式 |
|------|------|---------|
| COCO 数据集管理 | `vision_service.rs` | L2 标注数据导出为 COCO 格式 |
| ONNX Runtime 集成 | `pose_estimator.rs` / `ai_tracker.rs` | L3 热重载新模型 |
| 推理结果历史 | `VisionServiceState.analysis_history` | L1/L2 数据源 |
| 前端分析历史 | `visionStore.analysisHistory`（30s 窗口） | L1 统计窗口 |
| 姿态规则引擎 | `pose-rules.js` + `PoseRuleEditor.vue` | L1 自动阈值学习载体 |
| GPU 检测 + EP 回退 | `gpu_detector.rs` | L3/L4 训练 EP 选择 |
| 后台启动+轮询日志 | AutoUpdater 模式 | L3 触发 Python 训练 |
| 模型加载/切换 | `load_pose_models` / `load_model` | L3 热更新入口 |

### 2.3 缺失组件

- 无训练/微调代码（无反向传播、无优化器、无 loss）
- 无模型权重更新/版本管理机制
- 无反馈数据采集→标注→训练闭环
- 无在线学习数据管道
- ONNX Runtime 是推理专用，不支持训练

---

## 3. 总体架构

```
┌─────────────────────────────────────────────────────────┐
│                    视觉分析自我迭代学习体系                   │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  ┌───────── L4: 在线增量学习 (研究级) ─────────┐          │
│  │  candle-burn / Python 在线服务               │          │
│  │  每帧低置信样本 → 缓冲区 → 增量SGD → 权重更新  │          │
│  └──────────────────┬──────────────────────────┘          │
│                     │ 依赖                                │
│  ┌───────── L3: 离线微调 + 热更新 ────────────┐          │
│  │  Python 训练脚本 → 新 ONNX → 热重载         │          │
│  │  train_yolo.py / train_pose.py              │          │
│  └──────────────────┬──────────────────────────┘          │
│                     │ 依赖数据                            │
│  ┌───────── L2: 反馈数据闭环 ─────────────────┐          │
│  │  推理结果 → 用户标注 → feedback_dataset     │          │
│  │  → COCO 格式导出 → train2017 目录           │          │
│  └──────────────────┬──────────────────────────┘          │
│                     │ 依赖统计                            │
│  ┌───────── L1: 规则层自迭代 ─────────────────┐          │
│  │  检测统计 → μ±2σ → 自动阈值 → 持久化        │          │
│  │  pose-rules / 专注度基线 / 置信度阈值       │          │
│  └────────────────────────────────────────────┘          │
│                                                         │
└─────────────────────────────────────────────────────────┘
```

---

## 4. 第 1 层：规则层自迭代

### 4.1 目标

让**阈值/基线参数**从检测统计中自动学习，无需训练框架，无需用户手动调参。

### 4.2 学习对象

| 参数 | 当前位置 | 当前值 | 学习方式 |
|------|---------|--------|---------|
| 姿态规则阈值 | `pose-rules.js` 用户配置 | 手动 | 统计关键点角度/距离分布 → μ±2σ |
| 专注度基线 | `visionStore.analyzeAttention` | 硬编码 | 统计前 N 帧眼睛开合度/偏航角 → 个人基线 |
| YOLO 置信度阈值 | `visionStore.config.yoloThreshold` | 0.5 | 统计检测置信度分布 → 自适应阈值 |
| 火焰颜色阈值 | `fire_detection.rs` | 硬编码 | 统计火焰区域 RGB 分布 → 场景校准 |
| PTZ 跟踪置信度 | `ai_tracker.rs` CONF_THRESHOLD | 0.25 | 统计跟踪目标置信度分布 → 自适应 |

### 4.3 数据结构

```typescript
// 新增：tauri-app/src/stores/adaptiveParamsStore.js

interface AdaptiveParams {
  version: number           // 参数版本号，每次更新 +1
  updatedAt: string         // ISO 时间戳

  // 专注度基线（按用户/会话维度）
  attentionBaseline: {
    eyeOpennessMean: number   // 眼睛开合度均值
    eyeOpennessStd: number    // 标准差
    headYawMean: number       // 头部偏航角均值
    headYawStd: number
    sampleCount: number       // 采样数
    calibrated: boolean       // 是否已校准
  }

  // YOLO 自适应阈值
  yoloThreshold: {
    value: number             // 当前阈值
    confidenceDist: number[]  // 置信度直方图（10 桶 0.0-1.0）
    adaptiveEnabled: boolean
  }

  // 姿态规则自动阈值
  poseRuleThresholds: {
    [ruleId: string]: {
      mean: number
      std: number
      threshold: number       // = mean ± 2*std
      sampleCount: number
    }
  }

  // 火焰检测场景校准
  fireDetectionParams: {
    rMin: number              // 红色通道下限
    rOverG: number            // r/g 比值
    rOverB: number            // r/b 比值
    brightnessRange: [number, number]
    calibrated: boolean
  }
}
```

### 4.4 核心流程

```
检测循环（每帧）
  │
  ├─ 推理正常进行（零延迟）
  │
  └─ 旁路：统计采集（每 N 帧，N=10）
       │
       ├─ 采集关键点角度/距离 → 滑动窗口（1000 帧）
       ├─ 采集眼睛开合度/偏航角 → 专注度基线窗口
       ├─ 采集检测置信度 → 直方图
       └─ 每 100 帧触发校准
            │
            ├─ 计算 μ, σ
            ├─ 新阈值 = μ ± 2σ
            ├─ 与旧阈值对比，变化 > 10% 才更新（防抖）
            ├─ 更新 adaptiveParamsStore
            └─ 持久化到 localStorage + Rust 侧
```

### 4.5 新增/修改文件

| 文件 | 操作 | 说明 |
|------|------|------|
| `src/stores/adaptiveParamsStore.js` | 新增 | 自适应参数 Pinia store |
| `src/services/paramCalibrator.js` | 新增 | 统计校准服务（Welford 在线算法） |
| `src/stores/visionStore.js` | 修改 | `analyzeAttention` 读取自适应基线；`detectObjects` 读取自适应阈值 |
| `src/services/pose-rules.js` | 修改 | 规则评估时优先用自动阈值，回退手动阈值 |
| `src-tauri/src/fire_detection.rs` | 修改 | `detect_fire_smoke` 接受可选参数覆盖默认阈值 |
| `src-tauri/src/ai_tracker.rs` | 修改 | `CONF_THRESHOLD` 改为可配置，从 adaptiveParams 读取 |

### 4.6 关键函数签名

```javascript
// src/services/paramCalibrator.js

export class WelfordAccumulator {
  // 在线单遍均值+方差算法，无需存储全部样本
  add(value: number): void
  get mean(): number
  get std(): number
  get count(): number
  reset(): void
}

export class ParamCalibrator {
  // 专注度基线校准
  updateAttentionBaseline(keypoints: PoseKeypoint[]): void
  getAttentionScore(eyeOpenness: number, headYaw: number): number  // 基于个人基线打分

  // YOLO 阈值自适应
  updateConfidenceDist(confidences: number[]): void
  getAdaptiveThreshold(): number  // 取分布谷值或 P25

  // 姿态规则阈值学习
  learnRuleThreshold(ruleId: string, value: number): void
  getRuleThreshold(ruleId: string): number

  // 火焰场景校准
  calibrateFireParams(samples: { r: number, g: number, b: number }[]): void

  // 持久化
  save(): void   // → localStorage + invoke('save_adaptive_params')
  load(): void
}
```

```rust
// src-tauri/src/vision_service.rs 新增

#[derive(Serialize, Deserialize)]
pub struct AdaptiveParams { /* 镜像前端结构 */ }

#[tauri::command]
pub async fn save_adaptive_params(
    state: State<VisionServiceState>,
    params: AdaptiveParams
) -> Result<(), String>

#[tauri::command]
pub async fn load_adaptive_params(
    state: State<VisionServiceState>
) -> Result<AdaptiveParams, String>
```

### 4.7 数据流

```
video帧 → visionStore.detectPose → PoseDetection{eye_openness, head_yaw}
                                        │
                                        ├─ 正常展示（骨架叠加）
                                        │
                                        └─ paramCalibrator.updateAttentionBaseline(keypoints)
                                              │
                                              └─ 每 100 帧 → 校准 → adaptiveParamsStore
                                                    │
                                                    ├─ visionStore.analyzeAttention 读取新基线
                                                    └─ 持久化
```

---

## 5. 第 2 层：反馈数据闭环

### 5.1 目标

建立"推理 → 用户标注 → 数据集"闭环，为 L3 微调积累高质量标注数据。

### 5.2 标注类型

| 标注类型 | 用户操作 | 数据含义 |
|---------|---------|---------|
| 确认正确 | 点"✓" | 当前检测框正确，入正样本 |
| 修正框 | 拖拽调整 bbox | 修正后的框入正样本 |
| 漏检标注 | 框选未检测目标 | 新增标注入正样本 |
| 误报标记 | 点"✗" | 当前检测框为误报，入负样本 |
| 类别修正 | 下拉选正确类别 | 类别纠正样本 |

### 5.3 数据结构

```typescript
// 新增：src/stores/feedbackStore.js

interface FeedbackSample {
  id: string                 // UUID
  timestamp: string          // ISO

  // 图像数据
  imageBase64: string        // 标注帧的 JPEG base64
  imageWidth: number
  imageHeight: number

  // 原始推理结果
  originalDetections: DetectedObject[]

  // 标注信息
  annotationType: 'confirm' | 'modify' | 'missed' | 'false_positive' | 'relabel'
  correctedDetections: DetectedObject[]   // 修正后的检测框
  feedbackLabel?: string                  // 用户文字反馈

  // 上下文
  mode: 'detection' | 'poseAnalysis' | 'fireDetection'
  modelVersion: string                    // 当前模型版本
  adaptiveParamsVersion: number           // L1 参数版本
}

interface FeedbackDataset {
  samples: FeedbackSample[]
  stats: {
    total: number
    byType: Record<string, number>
    byClass: Record<string, number>
  }
  exportPath?: string                     // COCO 导出路径
}
```

### 5.4 核心流程

```
检测结果展示
  │
  ├─ 正常展示检测框
  │
  └─ 每帧检测框上显示标注工具栏（✓ / ✗ / 框选）
       │
       ├─ 用户点 ✓ → 采样当前帧 + 检测结果 → confirm 样本
       ├─ 用户点 ✗ → 采样当前帧 + 误报框 → false_positive 样本
       ├─ 用户拖拽修正 → 采样 + 修正框 → modify 样本
       └─ 用户框选漏检 → 采样 + 新框 → missed 样本
            │
            └─ feedbackStore.addSample(sample)
                 │
                 ├─ 内存累积
                 ├─ 每 10 样本持久化到本地 JSONL
                 └─ POST /api/feedback（异步，失败重试）
                      │
                      └─ server.js 存入 feedback/ 目录
                           │
                           └─ 用户点"导出训练集"
                                │
                                └─ 转换为 COCO 格式 → train2017 目录
                                     │
                                     └─ L3 训练脚本读取
```

### 5.5 COCO 格式导出

```javascript
// src/services/feedbackExporter.js

export class FeedbackExporter {
  // 将反馈样本转换为 COCO 标注格式
  toCocoAnnotation(samples: FeedbackSample[]): CocoAnnotation {
    return {
      images: samples.map(s => ({
        id: hash(s.id),
        file_name: `${s.id}.jpg`,
        width: s.imageWidth,
        height: s.imageHeight
      })),
      annotations: samples.flatMap(s =>
        s.correctedDetections.map((det, i) => ({
          id: hash(s.id + i),
          image_id: hash(s.id),
          category_id: cocoCategoryId(det.label),
          bbox: [det.bbox.x, det.bbox.y, det.bbox.width, det.bbox.height],
          area: det.bbox.width * det.bbox.height,
          iscrowd: 0
        }))
      ),
      categories: COCO_CATEGORIES  // 80 类
    }
  }

  // 导出到本地目录（通过 Tauri fs）
  async exportToDir(samples: FeedbackSample[], dir: string): Promise<string>
}
```

### 5.6 新增/修改文件

| 文件 | 操作 | 说明 |
|------|------|------|
| `src/stores/feedbackStore.js` | 新增 | 反馈数据 Pinia store |
| `src/services/feedbackExporter.js` | 新增 | COCO 格式导出 |
| `src/components/FeedbackToolbar.vue` | 新增 | 标注工具栏组件（✓/✗/框选） |
| `src/components/VisionAnalysisWindow.vue` | 修改 | 集成 FeedbackToolbar，检测框可标注 |
| `server/server.js` | 修改 | 新增 `/api/feedback` POST/GET 端点 |
| `server/feedback/` | 新增目录 | 反馈数据 JSONL 存储 |

### 5.7 服务端端点

```javascript
// server/server.js 新增

// POST /api/feedback — 提交标注样本
app.post('/api/feedback', (req, res) => {
  const sample = req.body
  dataStore.feedbackSamples.push(sample)
  // 持久化到 feedback/{date}.jsonl
  appendToJsonl(`feedback/${today()}.jsonl`, sample)
  res.json({ ok: true, id: sample.id })
})

// GET /api/feedback — 查询标注样本
app.get('/api/feedback', (req, res) => {
  const { type, mode, limit = 100 } = req.query
  res.json(filterFeedback(dataStore.feedbackSamples, { type, mode, limit }))
})

// POST /api/feedback/export-coco — 导出 COCO 格式
app.post('/api/feedback/export-coco', (req, res) => {
  const { outputDir } = req.body
  const coco = convertToCoco(dataStore.feedbackSamples)
  writeCocoDataset(outputDir, coco)
  res.json({ count: coco.images.length, path: outputDir })
})
```

---

## 6. 第 3 层：离线微调 + 模型热更新

### 6.1 目标

用 L2 积累的反馈数据，通过外部 Python 训练脚本微调模型，导出新 ONNX，热重载到运行中的 Tauri 应用。

### 6.2 训练目标

| 模型 | 训练框架 | 微调方式 | 输出 |
|------|---------|---------|------|
| YOLOX/YOLOv8 检测 | ultralytics (PyTorch) | 迁移学习（冻结 backbone，微调 head） | `yolox_s_v{N}.onnx` |
| RTMPose 姿态 | mmpose (PyTorch) | 全量微调（小 lr） | `rtmpose-t_v{N}.onnx` |
| IS-Net 分割 | PyTorch | LoRA 微调 | `isnet_rmbg_v{N}.onnx` |

### 6.3 模型版本管理

```rust
// 新增：src-tauri/src/model_registry.rs

pub struct ModelRegistry {
    models_dir: String,           // public/models/
    versions: Mutex<HashMap<String, ModelVersion>>,  // model_name → version info
}

pub struct ModelVersion {
    current: String,              // 当前生效文件名，如 "yolox_s_v3.onnx"
    versions: Vec<VersionEntry>,  // 所有版本
}

pub struct VersionEntry {
    filename: String,
    version: u32,
    created_at: String,
    metrics: ModelMetrics,        // 训练指标
    status: 'active' | 'archived' | 'rollback',
}

pub struct ModelMetrics {
    map: f32,            // mAP@0.5
    precision: f32,
    recall: f32,
    trainingSamples: u32,
    feedbackVersion: u32,  // 基于哪批反馈数据训练
}

impl ModelRegistry {
    pub fn register_new_model(&self, name: &str, filename: &str, metrics: ModelMetrics) -> Result<u32>
    pub fn rollback(&self, name: &str, to_version: u32) -> Result<()>
    pub fn get_active_path(&self, name: &str) -> String
    pub fn list_versions(&self, name: &str) -> Vec<VersionEntry>
}
```

### 6.4 核心流程

```
用户在 VisionAnalysisWindow 点"重新训练"
  │
  ├─ 检查反馈数据量 ≥ 阈值（如 100 样本）
  │
  ├─ 选择训练配置（模型/epoch/lr）
  │
  ├─ POST /api/training/start
  │    ├─ server.js 后台启动 Python 脚本
  │    │    python training/train_yolo.py \
  │    │      --feedback-dir feedback/ \
  │    │      --base-model yolox_s.onnx \
  │    │      --output yolox_s_v{N}.onnx \
  │    │      --epochs 50 --lr 0.001
  │    └─ 返回 training_id
  │
  ├─ 前端轮询 GET /api/training/{id}/status
  │    └─ 返回 { progress: 0-100, epoch, loss, map }
  │
  ├─ 训练完成 → Python 导出 ONNX → 写入 public/models/
  │
  ├─ POST /api/training/{id}/finalize
  │    ├─ 计算验证集指标
  │    ├─ invoke('register_model_version', { name, filename, metrics })
  │    └─ invoke('reload_model', { name, filename })  ← 热重载
  │
  └─ 模型热重载
       ├─ pose_estimator: self.det_session.lock() = Some(new_session)
       ├─ ai_tracker: self.session.lock() = Some(new_session)
       └─ visionStore: 重新创建 InferenceSession
            │
            └─ 推理无缝切换到新模型（下一帧生效）
```

### 6.5 Python 训练脚本

```python
# training/train_yolo.py

import argparse, json, os
from ultralytics import YOLO
from pathlib import Path

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--feedback-dir', required=True)
    parser.add_argument('--base-model', required=True)
    parser.add_argument('--output', required=True)
    parser.add_argument('--epochs', type=int, default=50)
    parser.add_argument('--lr', type=float, default=0.001)
    args = parser.parse_args()

    # 1. 加载反馈数据 → 构建 YOLO 训练集
    feedback = load_feedback_jsonl(args.feedback_dir)
    train_dir = build_yolo_dataset(feedback)  # images/ + labels/

    # 2. 加载基础模型
    model = YOLO(args.base_model)

    # 3. 微调（冻结 backbone）
    model.model.model[0:10].requires_grad_(False)  # 冻结前 10 层
    results = model.train(
        data=build_data_yaml(train_dir),
        epochs=args.epochs,
        lr0=args.lr,
        imgsz=640,
        project='runs/train',
        name=Path(args.output).stem,
    )

    # 4. 导出 ONNX
    model.export(format='onnx', dynamic=False, simplify=True)
    onnx_path = Path(args.output)
    shutil.copy(model.exported_onnx, onnx_path)

    # 5. 输出指标
    metrics = {
        'map': results.box.map,
        'precision': results.box.p,
        'recall': results.box.r,
    }
    print(json.dumps({'status': 'done', 'output': str(onnx_path), 'metrics': metrics}))

if __name__ == '__main__':
    main()
```

### 6.6 热重载实现

```rust
// src-tauri/src/pose_estimator.rs 新增

#[tauri::command]
pub async fn reload_pose_model(
    app_handle: AppHandle,
    model_dir: String,
    estimator: State<'_, PoseEstimator>,
    registry: State<'_, ModelRegistry>,
) -> Result<String, String> {
    // 1. 从 registry 获取最新模型路径
    let det_path = registry.get_active_path("yolox_nano");
    let pose_path = registry.get_active_path("rtmpose");

    // 2. 加载新模型（在临时变量中，避免加载失败影响当前模型）
    let new_det = load_onnx_session(&det_path, gpu_type)?;
    let new_pose = load_onnx_session(&pose_path, gpu_type)?;

    // 3. 原子替换（锁的粒度最小化）
    {
        let mut det = estimator.det_session.lock().await;
        *det = Some(new_det);
    }
    {
        let mut pose = estimator.pose_session.lock().await;
        *pose = Some(new_pose);
    }

    // 4. 通知前端
    app_handle.emit("model-reloaded", { "model": "pose", "version": new_version })?;

    Ok("reloaded".into())
}
```

```javascript
// src/stores/visionStore.js 修改

async reloadYoloModel() {
  const modelPath = await invoke('get_active_model_path', { name: 'yolox_s' })
  const ort = await import('onnxruntime-web')
  this.yoloModel = await ort.InferenceSession.create(modelPath, { executionProviders })
  this.yoloStatus = 'ready'
  // 下一帧推理自动使用新模型
}
```

### 6.7 新增/修改文件

| 文件 | 操作 | 说明 |
|------|------|------|
| `training/train_yolo.py` | 新增 | YOLO 微调脚本 |
| `training/train_pose.py` | 新增 | RTMPose 微调脚本 |
| `training/export_onnx.py` | 新增 | ONNX 导出工具 |
| `training/requirements.txt` | 新增 | Python 依赖 |
| `src-tauri/src/model_registry.rs` | 新增 | 模型版本管理 |
| `src-tauri/src/pose_estimator.rs` | 修改 | 新增 `reload_pose_model` 命令 |
| `src-tauri/src/ai_tracker.rs` | 修改 | 新增 `reload_tracker_model` 命令 |
| `src-tauri/src/main.rs` | 修改 | 注册新命令 |
| `src/stores/visionStore.js` | 修改 | `reloadYoloModel` 方法 |
| `src/components/VisionAnalysisWindow.vue` | 修改 | 训练面板 UI（进度/指标/回滚） |
| `server/server.js` | 修改 | `/api/training/*` 端点 |

---

## 7. 第 4 层：在线增量学习

### 7.1 目标

推理过程中实时识别"困难样本"（低置信度/边界样本），增量训练更新权重，无需离线训练周期。

### 7.2 架构选择

| 方案 | 优点 | 缺点 | 推荐 |
|------|------|------|------|
| A. Rust candle-burn | 纯 Rust，无外部依赖 | 生态不成熟，模型支持有限 | 否 |
| B. Python 在线服务 | 生态成熟，ultralytics/mmpose 原生支持 | 需常驻 Python 进程，IPC 开销 | **是** |
| C. ONNX 训练 API | 无额外框架 | ONNX 训练支持极有限 | 否 |

**选择方案 B**：Python FastAPI 在线学习服务，通过 HTTP/WebSocket 与 Tauri 通信。

### 7.3 在线学习策略

```
每帧推理
  │
  ├─ 正常推理 → 结果展示
  │
  └─ 困难样本识别（旁路）
       │
       ├─ 条件：置信度 ∈ [0.3, 0.7]（边界样本）
       │         或 检测结果与上一帧 IoU < 0.3（突变样本）
       │
       └─ 入 replay buffer（上限 1000 样本，FIFO）
            │
            └─ buffer 满 / 定时触发（每 5 分钟）
                 │
                 └─ POST /api/online-learning/train-step
                      │
                      ├─ Python 服务：从 replay buffer 采样 mini-batch
                      ├─ 增量 SGD 一步（lr=0.0001，小学习率防遗忘）
                      ├─ 保留 replay buffer（防灾难性遗忘）
                      ├─ 每 100 步在验证集评估
                      │    └─ 若 mAP 下降 > 2% → 回滚（停止在线学习）
                      └─ 导出增量 ONNX → 热重载（复用 L3 机制）
```

### 7.4 Python 在线学习服务

```python
# training/online_learning_server.py

from fastapi import FastAPI
from ultralytics import YOLO
from collections import deque
import torch, base64, io, numpy as np

app = FastAPI()
model = YOLO('yolox_s.onnx')
replay_buffer = deque(maxlen=1000)
optimizer = torch.optim.SGD(model.parameters(), lr=1e-4)
baseline_map = None  # 锚定基线

@app.post('/online-learning/add-sample')
async def add_sample(image_b64: str, detection: dict, confidence: float):
    if 0.3 < confidence < 0.7:  # 困难样本
        replay_buffer.append({
            'image': decode_image(image_b64),
            'detection': detection,
        })
    return {'buffer_size': len(replay_buffer)}

@app.post('/online-learning/train-step')
async def train_step():
    if len(replay_buffer) < 32:
        return {'status': 'insufficient_samples'}

    # 采样 mini-batch
    batch = random.sample(replay_buffer, 32)

    # 增量训练一步
    model.train()
    loss = model.compute_loss(batch)
    loss.backward()
    optimizer.step()
    optimizer.zero_grad()

    # 定期验证
    if step_count % 100 == 0:
        current_map = validate(model, val_set)
        if baseline_map and current_map < baseline_map - 0.02:
            rollback()  # mAP 下降超 2%，回滚
            return {'status': 'rolled_back', 'reason': 'map_degraded'}

    # 导出 ONNX
    onnx_bytes = model.export(format='onnx')
    return {'status': 'trained', 'onnx': base64.b64encode(onnx_bytes).decode()}
```

### 7.5 灾难性遗忘防护

| 策略 | 实现 |
|------|------|
| Replay Buffer | 保留 1000 历史样本，每次训练从中采样混合 |
| 小学习率 | lr=0.0001（比离线训练小 10 倍） |
| 定期锚定 | 每 100 步在验证集评估，mAP 下降 > 2% 则回滚 |
| 冻结 backbone | 只微调检测头，保护底层特征 |
| 人工确认 | 在线学习默认关闭，需用户在设置中开启 |

### 7.6 新增/修改文件

| 文件 | 操作 | 说明 |
|------|------|------|
| `training/online_learning_server.py` | 新增 | FastAPI 在线学习服务 |
| `src/services/onlineLearningClient.js` | 新增 | 前端在线学习客户端 |
| `src/stores/visionStore.js` | 修改 | 推理旁路：困难样本识别 + 上传 |
| `src-tauri/src/pose_estimator.rs` | 修改 | 推理旁路：低置信度样本上报 |
| `src/components/VisionAnalysisWindow.vue` | 修改 | 在线学习开关 + 状态展示 |

---

## 8. 分阶段实施计划

### 阶段 1：L1 规则层自迭代（1-2 天）

| 步骤 | 任务 | 产出 |
|------|------|------|
| 1.1 | 创建 `adaptiveParamsStore.js` + `paramCalibrator.js` | 自适应参数基础设施 |
| 1.2 | 实现 Welford 在线统计算法 | 均值/方差计算 |
| 1.3 | 专注度基线校准 | `analyzeAttention` 读取自适应基线 |
| 1.4 | YOLO 置信度阈值自适应 | `detectObjects` 读取自适应阈值 |
| 1.5 | 姿态规则阈值自动学习 | `pose-rules.js` 集成 |
| 1.6 | Rust 侧 `save/load_adaptive_params` 命令 | 持久化 |
| 1.7 | 验证：不同光照/体型下专注度评分稳定性 | 测试报告 |

### 阶段 2：L2 反馈数据闭环（3-5 天）

| 步骤 | 任务 | 产出 |
|------|------|------|
| 2.1 | 创建 `feedbackStore.js` + `FeedbackToolbar.vue` | 标注 UI |
| 2.2 | 集成到 VisionAnalysisWindow | 检测框可标注 |
| 2.3 | 服务端 `/api/feedback` 端点 | 数据持久化 |
| 2.4 | `feedbackExporter.js` COCO 格式导出 | 训练数据集 |
| 2.5 | 导出 UI（按钮 + 进度） | 用户可导出 |
| 2.6 | 验证：标注 → 导出 → COCO 格式校验 | 数据质量 |

### 阶段 3：L3 离线微调 + 热更新（1-2 周）

| 步骤 | 任务 | 产出 |
|------|------|------|
| 3.1 | 创建 `model_registry.rs` 版本管理 | 模型版本基础设施 |
| 3.2 | Python 训练脚本（train_yolo.py） | YOLO 微调 |
| 3.3 | Python 训练脚本（train_pose.py） | RTMPose 微调 |
| 3.4 | 服务端 `/api/training/*` 端点 | 训练任务管理 |
| 3.5 | 热重载实现（Rust + 前端） | 无缝切换新模型 |
| 3.6 | 训练面板 UI（配置/进度/指标/回滚） | 用户交互 |
| 3.7 | 验证：反馈数据 → 微调 → mAP 提升 → 热重载 | 端到端测试 |

### 阶段 4：L4 在线增量学习（研究级，按需）

| 步骤 | 任务 | 产出 |
|------|------|------|
| 4.1 | Python FastAPI 在线学习服务 | 在线训练后端 |
| 4.2 | 困难样本识别 + replay buffer | 样本采集 |
| 4.3 | 增量训练 + 遗忘防护 | 在线学习核心 |
| 4.4 | 前端在线学习客户端 + UI | 用户控制 |
| 4.5 | 验证：在线学习 vs 离线微调效果对比 | 评估报告 |

---

## 9. 风险与约束

### 9.1 技术风险

| 风险 | 影响 | 缓解 |
|------|------|------|
| L1 统计窗口样本不足 | 阈值不稳定 | 冷启动用默认值，样本 ≥ 100 才启用自适应 |
| L2 标注质量差 | 训练数据噪声 | 支持标注审核（多人交叉验证） |
| L3 微调过拟合 | 模型泛化下降 | 保留验证集，早停 + 正则化 |
| L4 灾难性遗忘 | 模型性能崩塌 | Replay buffer + 定期锚定 + mAP 下降回滚 |
| 热重载期间推理中断 | 短暂卡顿 | 双缓冲：新模型加载完成后再原子替换 |
| Python 环境不可用 | L3/L4 无法运行 | 检测 Python 可用性，降级提示用户安装 |

### 9.2 约束遵从

| 约束 | 影响 | 处理 |
|------|------|------|
| 学生端不打包 AI 模型 | L3 训练仅在教师端 | 训练面板仅教师端可见 |
| 接收端不含 CUDA/cuDNN | L4 在线学习不在接收端 | 在线学习服务部署在教师端/服务端 |
| 模型文件体积 | L3 新模型增加包体积 | 增量模型按需下载，不打包进安装包 |
| GPU 资源竞争 | 训练与推理争抢 GPU | 训练用 CPU 或限制 GPU 占用；推理优先级高 |

### 9.3 数据安全

- 反馈图像可能含学员人脸 → 本地存储优先，上传需用户确认
- 支持数据脱敏（模糊人脸后再上传）
- 反馈数据保留期限可配置，超期自动清理

---

## 10. 监控与可观测性

### 10.1 关键指标

| 指标 | 层级 | 采集方式 |
|------|------|---------|
| 自适应阈值变化率 | L1 | 每次校准记录新旧阈值 |
| 反馈样本数/类型分布 | L2 | feedbackStore.stats |
| 模型版本 mAP/precision/recall | L3 | ModelVersion.metrics |
| 在线学习步数/loss/mAP | L4 | onlineLearningClient |
| 热重载次数/耗时 | L3/L4 | model_registry 日志 |

### 10.2 仪表盘

在 VisionAnalysisWindow 新增"学习状态"面板：
- L1：当前自适应参数 + 校准状态
- L2：反馈样本统计 + 导出按钮
- L3：模型版本列表 + 训练历史 + 回滚
- L4：在线学习状态 + buffer 使用率 + loss 曲线

---

## 附录 A：现有文件索引

| 文件 | 行数 | 职责 |
|------|------|------|
| `src/components/VisionAnalysisWindow.vue` | 4971 | 视觉分析主窗口 |
| `src/stores/visionStore.js` | 1564 | 视觉分析 Pinia store |
| `src/services/pose-rules.js` | 524 | 姿态规则引擎 |
| `src-tauri/src/pose_estimator.rs` | 1084 | YOLOX + RTMPose 推理 |
| `src-tauri/src/vision_service.rs` | 772 | COCO 管理 + 考试评分 |
| `src-tauri/src/ai_tracker.rs` | 1526 | PTZ AI 跟踪 |
| `src-tauri/src/background_segmentation.rs` | 1116 | 人像分割 |
| `src-tauri/src/fire_detection.rs` | 207 | 火焰检测 |
| `server/server.js` | 3308 | 服务端 API |

## 附录 B：模型文件清单

| 模型 | 文件 | 输入 | 输出 | 加载位置 |
|------|------|------|------|---------|
| YOLOX | `yolox_s.onnx` | [1,3,640,640] | [1,8400,85] | 前端 onnxruntime-web |
| YOLOX nano | `yolox_nano.onnx` | [1,3,416,416] | [1,N,85] | Rust ort |
| RTMPose | `rtmpose-t.onnx` | [1,3,192,256] | SimCC | Rust ort |
| IS-Net | `isnet_rmbg.onnx` | [1,3,1024,1024] | [1,1,1024,1024] | Rust ort |
| YOLOv8 | `yolov8n.onnx` | [1,3,640,640] | [1,N,6] | Rust ort |
