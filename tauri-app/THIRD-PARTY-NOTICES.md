# 第三方依赖许可证声明

本项目使用以下开源组件和库，特此声明其许可证信息。

---

## 核心框架

### Tauri
- **许可证**: MIT / Apache-2.0（双许可）
- **用途**: 桌面应用框架
- **商用**: ✅ 允许

### Vue 3
- **许可证**: MIT
- **用途**: 前端 UI 框架
- **商用**: ✅ 允许

### Element Plus
- **许可证**: MIT
- **用途**: UI 组件库
- **商用**: ✅ 允许

---

## AI/机器学习

### MediaPipe Hands
- **许可证**: Apache-2.0
- **作者**: Google LLC
- **用途**: 手部关键点检测
- **商用**: ✅ 允许

### @xenova/transformers
- **许可证**: Apache-2.0
- **用途**: Hugging Face Transformers.js
- **商用**: ✅ 允许

### ONNX Runtime Web
- **许可证**: MIT
- **作者**: Microsoft
- **用途**: ONNX 模型推理
- **商用**: ✅ 允许

### Whisper (ggml-small.bin)
- **许可证**: MIT
- **作者**: OpenAI
- **用途**: 语音识别
- **商用**: ✅ 允许

### YOLOX (yolox_s.onnx)
- **许可证**: Apache-2.0
- **作者**: Megvii (旷视)
- **用途**: 目标检测
- **商用**: ✅ 允许

### ISNet (isnet_rmbg.onnx)
- **许可证**: MIT
- **用途**: 人像分割
- **商用**: ✅ 允许

---

## 流媒体

### GStreamer
- **许可证**: LGPL-2.1+
- **用途**: 音视频流处理框架
- **商用**: ✅ 允许（动态链接）
- **注意**:
  - 本项目采用动态链接方式，符合 LGPL 要求
  - 未修改 GStreamer 源码
  - 用户可自由替换 GStreamer 版本

### FFmpeg (GPL 版本)
- **许可证**: GPL-2.0+（含 --enable-gpl 组件）
- **用途**: 音视频转码/录制
- **版本信息**: ffmpeg N-126303-g9f35e220ff-20260827
- **商用**: ⚠️ 需遵守 GPL
- **合规措施**:
  - 仅作为外部进程调用，非静态链接
  - 提供 GPL 组件源码获取说明（见下方"源码获取"章节）
  - 包含的 GPL 组件: x264, x265, libvmaf, libass, libfreetype 等
- **可选替代**: 如需避免 GPL 约束，可替换为 [FFmpeg LGPL 版本](https://ffmpeg.org/download.html#build-windows)

### GStreamer 编码器插件
- **x264enc (gstx264.dll)**: GPL-2.0+
  - 动态链接，用户可替换 GStreamer 版本
  - 如需避免 GPL 约束，可使用 openh264enc（BSD 许可证）替代
- **openh264enc (gstopenh264.dll)**: BSD-2-Clause
  - 无使用限制，可自由商用

### ZLMediaKit
- **许可证**: AGPL-3.0（需确认）
- **用途**: 流媒体服务器
- **商用**: ⚠️ 需要注意
- **注意**:
  - 本项目仅调用外部 ZLMediaKit 服务，未分发其二进制文件
  - 用户需自行编译/下载 ZLMediaKit
  - 如修改 ZLMediaKit 源码，需开源修改部分

---

## 其他依赖

### Rust 标准库及生态
- **tokio**: MIT
- **serde**: MIT / Apache-2.0
- **image**: MIT
- **ed25519-dalek**: BSD-3-Clause
- **rusqlite**: MIT
- 其他依赖均为 MIT / Apache-2.0 / BSD 等宽松许可证

### 前端依赖
- **pinia**: MIT
- **vue-router**: MIT
- **flv.js**: MIT
- **hls.js**: Apache-2.0
- **pdfjs-dist**: Apache-2.0
- **xlsx**: Apache-2.0
- **ws**: MIT
- **uuid**: MIT
- **jszip**: MIT
- **qrcode**: MIT
- **@element-plus/icons-vue**: MIT
- **@dnd-kit/core**: MIT
- **@dnd-kit/utilities**: MIT
- **mind-elixir**: MIT
- **docx-preview**: MIT
- **mammoth**: MIT
- **pptx-parser**: MIT
- **clsx**: MIT
- **tailwind-merge**: MIT
- **构建工具**:
  - vite: MIT
  - @vitejs/plugin-vue: MIT
  - typescript: Apache-2.0
  - tailwindcss: MIT
  - postcss: MIT
  - autoprefixer: MIT
  - vue-tsc: MIT
  - vite-plugin-top-level-await: MIT
- 其他依赖均为 MIT / Apache-2.0 等宽松许可证

---

## 已移除的依赖

### person_reid_youtu_2021nov.onnx
- **原许可证**: 不明（腾讯优图）
- **移除原因**: 许可证不明确，无法确认商用权限
- **替代方案**: 传统颜色直方图算法（零依赖）

---

## 许可证合规说明

本项目所有依赖均符合以下原则：

1. **免费**: 所有依赖均可免费获取
2. **开源**: 所有依赖均公开源代码
3. **可商用**: 所有依赖均允许商业使用

### LGPL 组件合规措施
- GStreamer 采用动态链接
- 未修改 GStreamer 源码
- 提供 GStreamer 许可证副本

### GPL 组件合规措施
- FFmpeg 作为外部进程调用，非静态链接
- 在本文件中声明 GPL 组件及源码获取方式
- 用户可替换 FFmpeg 版本（GPL 或 LGPL 均可）

### AGPL 组件合规措施
- ZLMediaKit 仅作为外部服务调用
- 未分发 ZLMediaKit 二进制文件
- 用户需自行获取 ZLMediaKit

---

## GPL 组件源码获取

根据 GPL 许可证要求，提供本项目使用的 GPL 组件源码获取方式：

### FFmpeg 源码
- **下载地址**: https://ffmpeg.org/download.html
- **Git 仓库**: https://github.com/FFmpeg/FFmpeg
- **版本匹配**: 使用与打包版本 (N-126303-g9f35e220ff-20260827) 对应的标签或提交

### GStreamer 插件源码
- **gst-plugins-good/ugly**: https://gstreamer.freedesktop.org/src/
- **x264**: https://code.videolan.org/videolan/x264
- **x265**: https://bitbucket.org/multicoreware/x265_git

### 商业授权替代方案
如需避免开源许可证约束，可考虑：
1. 使用 FFmpeg LGPL 版本（不含 GPL 编码器）
2. 使用openh264（BSD 许可证）替代 x264
3. 购买 FFmpeg 商业授权（来自 FFmpeg 官方合作伙伴）

---

## 联系方式

如对许可证合规有任何疑问，请联系项目维护者。

**最后更新**: 2026-11-16
