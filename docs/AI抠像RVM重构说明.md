# AI 抠像重构说明：切换到 RVM（RobustVideoMatting）

> **商用分发注意**：本文描述的 RVM 原生路径为 **本地开发实验用途**，不进入商用安装包。
> 商用构建只使用内置 MediaPipe Selfie Segmentation（Apache-2.0）。
> 详见 [第三方许可证声明](第三方许可证声明.md)。

## 1. 本次改动摘要

针对审查意见，对 `tauri-app/src-tauri/src/background_segmentation.rs` 与前端
`backgroundSegmentationNative.js` 做了如下重构：

| 项目 | 旧实现 | 新实现 |
| --- | --- | --- |
| 主模型 | BRIA RMBG-1.4 (IS-Net, 1024×1024) | RVM MobileNetV3 ONNX，长边 512 |
| 时序 | 单帧 + 手写 EMA | RVM 原生 ConvGRU 循环状态 `r1i~r4i` 逐帧回灌 |
| 掩码 | sigmoid + min-max 拉伸 + 阈值二值化 | `pha` soft alpha 直接映射 0~255，不二值化 |
| 目标跟踪 | 颜色直方图 + 空间 IoU（ReID） | 连通域分析 + bbox IoU，无颜色直方图 |
| 兼容 | 无 | 找不到 RVM 时自动回退 IS-Net（仅作过渡） |

## 2. ⚠️ 许可证事实核查（重要修正）

审查意见称「RVM 是 MIT 协议，免费商用」——**这一说法不准确**：

- 官方仓库 <https://github.com/PeterL1n/RobustVideoMatting> 的 `LICENSE` 文件为
  **GNU GPL-3.0**（35KB 全文），README News 也写明 "Code is re-released under GPL-3.0 license"。
- GPL-3.0 是强 copyleft 许可。若把 RVM 模型/推理代码并入闭源桌面软件或 SaaS 分发，
  需要注意源码提供、同一许可等义务；这与 RMBG-1.4 的「禁止商用」风险性质不同，但并未消失。
- 结论：本次替换解决了「单帧闪烁 / 推理慢 / 边缘生硬」等工程问题，**不等于消除了法务风险**。
  若该产品必须闭源商用，建议改选 Apache-2.0 / MIT 许可的替代方案（如 MediaPipe
  Selfie Segmentation，Apache-2.0），或向法务确认 GPL-3.0 合规路径。

## 3. RVM ONNX 接口（已按官方 inference 文档核对）

输入：
- `src`: `[1,3,H,W]`，RGB 归一化到 `[0,1]`（不做 ImageNet 均值方差）
- `r1i` / `r2i` / `r3i` / `r4i`: 循环状态；首帧传零张量 `[1,1,1,1]`
- `downsample_ratio`: `[1]`，FP32；输入长边 ≤512 时取 `1.0`

输出：
- `pha`: `[1,1,H,W]` soft alpha（前景概率，0~1）
- `fgr`: 前景 RGB（本实现未使用）
- `r1o` ~ `r4o`: 新的循环状态，作为下一帧的 `r1i`~`r4i`

参考：<https://github.com/PeterL1n/RobustVideoMatting/blob/master/documentation/inference.md#onnx>

## 4. 模型预装

仓库当前**不含** RVM 模型文件。在本机执行：

```powershell
powershell -ExecutionPolicy Bypass -File tauri-app/scripts/download_rvm_model.ps1
```

脚本会把 `rvm_mobilenetv3_fp32.onnx` 下载到 `tauri-app/models/`。
`init_segmentation_model` 的默认（auto）解析顺序为：

1. `rvm_mobilenetv3_fp32.onnx`（项目 `models/` 向上 8 层 → app_data_dir）
2. `isnet_rmbg.onnx`（回退）

打包分发时也要把该文件放进安装包解压后的 `models/` 目录。

## 5. 运行时状态与失效场景

- `SegmentationState.recurrent_states` 保存 4 个循环状态；每次 `init/release` 会清空。
- 输入分辨率变化（例如切换摄像头）会自动清空循环状态——ConvGRU 状态带空间维度，跨分辨率复用会出错。
- 前端不再做 EMA / 阈值 / 腐蚀；仅保留可选高斯羽化与边缘去溢色，用于视觉平滑而非时序记忆。

## 6. 验证建议

1. 预装模型后启动应用，开启虚拟背景/抠像，控制台应出现
   `[BackgroundSegmentation] 加载模型: ... (RVM)` 与实际生效 EP。
2. 观察 `pha` 输出诊断：mask 均值应处于合理区间，人物边缘应呈灰阶渐变而非黑白硬边。
3. 快速转头/挥手时观察边缘抖动：应由 RVM 循环状态抑制，而非前端 EMA。
4. 若控制台显示 `IS-Net (回退)`，说明未找到 RVM 模型，请检查第 4 节路径。

## 7. 已知取舍

- 512 长边推理在普通轻薄核显上仍可能达不到 60FPS；`downsample_ratio` 与输入长边可按
  `RVM_INPUT_MAX_SIDE` / `RVM_DOWNSAMPLE_RATIO` 两个常量继续调小。
- 输出软掩码需要前端合成链路支持 alpha（当前 `destination-in` 方案已支持）。
- 连通域跟踪假设「固定机位、单人出镜」；多人近距交互场景仍建议保留显式目标锁定。
