# 实训教学实践系统 - 教师端 · 项目文档

> 版本：2.0.0 | 更新日期：2026-08-19 | 技术栈：Tauri 2.x + Vue 3 + React 18 + Rust

---

## 一、项目概述

### 1.1 项目简介

实训教学实践系统教师端是一款面向现代化智慧课堂的桌面应用，提供教学直播、录播、多画面布局、AI 辅助分析、资源管理等功能。系统支持多机位切换、虚拟抠像、VR 录制、AI 跟踪、实时字幕等前沿教学工具。

### 1.2 技术栈

| 层级 | 技术 | 说明 |
| ------ | ------ | ------ |
| 桌面框架 | Tauri 2.x | Rust 后端 + WebView 前端，无边框窗口 |
| 前端框架 | Vue 3 (Composition API) | 主框架，Element Plus UI |
| 前端框架 | React 18 | 视频布局渲染引擎（双框架共存） |
| 状态管理 | Pinia + Zustand | Vue/React 各自状态管理 |
| 路由 | Vue Router 4 | 哈希路由，15 条路由 |
| 样式 | Tailwind CSS 3 + SCSS | 原子化 CSS + 预处理器 |
| 视频处理 | flv.js + hls.js + ONNX Runtime | 流媒体播放 + AI 推理 |
| 文档处理 | pdfjs-dist + mammoth + pptx-parser + xlsx | PDF/Word/PPT/Excel 渲染 |
| 思维导图 | mind-elixir | 思维导图核心引擎 |
| AI 推理 | @xenova/transformers + onnxruntime-web | YOLO/ISNet/Whisper 前端推理 |
| 后端语言 | Rust | 244 个 Tauri 命令 |
| 流媒体服务 | ZLMediaKit | RTMP/FLV/HLS/WebRTC 流媒体 |

### 1.3 运行环境

- **开发端口**：`http://127.0.0.1:5181`
- **主窗口**：1920×1080（最小 768×480，最大 3840×2160）
- **打包目标**：msi (Windows)，支持 nsis/wix/deb/rpm
- **跨平台**：Windows (x86_64/arm)、Linux (x86_64/arm, 含 UOS/麒麟)、Android
- **内置模型**：yolox_s.onnx、isnet_rmbg.onnx、ggml-small.bin

---

## 二、目录结构

```
tauri-app/
├── src/                          # 前端源码
│   ├── components/               # Vue 组件（100+ 个）
│   │   ├── icons/                # 36 个 SVG 图标
│   │   ├── media/                # 媒体组件
│   │   ├── previews/             # 预览组件
│   │   ├── render/               # React 渲染引擎桥接
│   │   └── teacher-window/       # 教师端核心业务区
│   │       ├── canvas/           # 自由画布与图层管理
│   │       │   └── contents/     # 各类源内容渲染（22 个）
│   │       ├── common/           # 通用辅助组件
│   │       ├── dialogs/          # 对话框（16 个）
│   │       ├── layout/           # 布局相关
│   │       ├── overlays/         # 覆盖层（5 个）
│   │       ├── panels/           # 侧边面板（19 个）
│   │       ├── toolbar/          # 工具栏
│   │       └── video/            # 视频区组件
│   ├── composables/              # 组合式函数（38 个）
│   ├── constants/                # 常量定义
│   ├── render/                   # React 渲染引擎
│   ├── router/                   # 路由配置
│   ├── services/                 # 服务层（22 个）
│   ├── stores/                   # Pinia 状态仓库（20 个）
│   ├── styles/                   # 样式文件
│   ├── types/                    # 类型定义
│   ├── utils/                    # 工具函数（37 个）
│   ├── views/                    # 页面视图（16 个）
│   └── workers/                  # Web Worker（Whisper）
├── src-tauri/                    # Rust 后端
│   └── src/                      # Rust 源码（244 个 Tauri 命令）
├── models/                       # AI 模型文件
├── python-inference-service/     # Python 推理服务
├── docs/                         # 项目文档
└── scripts/                      # 构建脚本
```

---

## 三、路由与页面

| 路径 | 页面 | 状态 | 说明 |
| ------ | ------ | ------ | ------ |
| `/teacher` | 教师端主窗口 | ✅ 已实现 | 核心页面，整合所有教学功能 |
| `/student` | 学生端 | ✅ 已实现 | 强制直播层、标题栏、窗口控制 |
| `/receiver` | 接收端 | ✅ 已实现 | 全屏视频、举手、连接状态 |
| `/receiver-settings` | 接收端设置 | ✅ 已实现 | UDP 自动发现、表单配置 |
| `/server` | 服务端管理 | ✅ 已实现 | 侧边导航、内容区域 |
| `/license` | 授权管理 | ✅ 已实现 | 机器码、激活注册 |
| `/web` | Web 功能中心 | ✅ 已实现 | 视觉分析，功能最丰富 |
| `/students` | 学生实训管理 | ✅ 已实现 | 侧边栏、导航菜单 |
| `/logs` | 系统日志 | ⚠️ 空壳 | 仅有标题，无实质内容 |
| `/status` | 系统状态 | ✅ 已实现 | 概览卡片、服务状态 |
| `/test-recording` | 高级录制测试 | ✅ 已实现 | 多机位/RTMP/VR 录制测试 |
| `/media-mixer` | 音视频混流演示 | ✅ 已实现 | 多路混流 |
| `/media-codec` | 编解码测试 | ✅ 已实现 | 硬件加速检测 |
| `/mindmap` | 思维导图 | ⚠️ 简单包裹 | 仅包裹 MindMap 组件 |

---

## 四、功能清单与实现状态

### 4.1 核心教学功能

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| 多画面布局 | ✅ 已实现 | VideoGrid, FreeCanvas, MultiViewManager | video_layout.rs | 1~49 分屏 + 特殊布局 + 自由布局 |
| 信号源管理 | ✅ 已实现 | AddSourceDialog, SourcePreviewBar | - | 摄像头/视频/文档/屏幕等源的增删改查 |
| 画布拖拽布局 | ✅ 已实现 | CanvasSourceItem, useSourceDrag | - | 自由画布源拖拽、缩放、图层管理 |
| 思维导图 | ✅ 已实现 | MindmapCore, MindmapContent, MindMapEditor | - | 创建/编辑/预览，画布双击全屏，预览区双击编辑 |
| 文档课件 | ✅ 已实现 | PptContent, WordContent, ExcelContent, PdfContent | document_converter.rs | PPT/Word/Excel/PDF 渲染与翻页 |
| 批注工具 | ✅ 已实现 | AnnotationCanvas, AnnotationToolbar | - | Canvas API 绘制标注图形 |
| 聚光灯 | ✅ 已实现 | SpotlightOverlay | - | 聚光灯覆盖层 |
| 倒计时/计时器 | ✅ 已实现 | CountdownOverlay, TimerOverlay | - | 课堂计时工具 |

### 4.2 录制与直播

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| 画布录制 | ✅ 已实现 | useRecording | recording_manager.rs | start_canvas_recording |
| 预览录制 | ✅ 已实现 | useRecording | recording_manager.rs | start_preview_recording |
| 画中画录制 | ✅ 已实现 | useRecording | recording_manager.rs | start_pip_recording |
| 多机位录制 | ✅ 已实现 | MulticamDialog, useRecording | recording_manager.rs | start_multicam_recording + switch_active_camera |
| VR 录制 | ✅ 已实现 | VrRecordingDialog, useRecording | recording_manager.rs | start_vr_recording |
| RTMP 推流 | ✅ 已实现 | useRecording | recording_manager.rs | start/stop_rtmp_streaming |
| 直播推流 | ✅ 已实现 | useLiveStreaming | live_streaming.rs, tcp_streaming.rs | 对接 ZLMediaKit |
| 录制模板 | ✅ 已实现 | RecordingManagerDialog | recording_manager.rs | save/load/delete_template |
| 录制暂停/恢复 | ✅ 已实现 | useRecording | recording_manager.rs | pause/resume_recording |

### 4.3 AI 与智能分析

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| AI 目标跟踪 | ✅ 已实现 | AiTrackingPanel, AiTrackingWindow | ai_tracker.rs (67KB) | YOLO 检测 + 目标锁定 + PTZ 联动 |
| 虚拟抠像 | ✅ 已实现 | ChromakeyDialog, VirtualBackgroundDialog | background_segmentation.rs | ISNet 背景分割 |
| 背景分割 | ✅ 已实现 | LocalCameraContent | background_segmentation.rs | ONNX 推理 |
| 行人重识别 | ✅ 已实现 | - | background_segmentation.rs | ReID 模型 |
| 视觉分析 | ✅ 已实现 | VisionAnalysisWindow, VisionPanel | vision_service.rs | COCO 数据集 + 图像分析 + 考试评测 |
| 批量测试 | ✅ 已实现 | VisionAnalysisWindow | vision_service.rs | start_batch_test + analyze_exam_results |
| 火灾检测 | ✅ 已实现 | - | fire_detection.rs | detect_fire_smoke |
| 姿态识别 | ✅ 已实现 | PoseSkeletonOverlay, PoseRuleEditor | - | 人体骨架叠加 + 规则编辑 |

### 4.4 语音与字幕

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| 实时字幕 | ✅ 已实现 | RealtimeSubtitlePanel, useRealtimeSubtitle | speech_recognition.rs | 语音实时转写 |
| Whisper 语音识别 | ✅ 已实现 | WhisperVoiceInput, WhisperModelManager | whisper_wrapper.rs | 离线语音转文字 |
| 语音助手 | ✅ 已实现 | VoiceAssistant | tts_service.rs | 语音交互控制 |
| TTS 语音合成 | ✅ 已实现 | useTTS | tts_service.rs | Windows TTS |
| 字幕管理 | ✅ 已实现 | SubtitleManagerDialog, SubtitleEditDialog | - | SRT/VTT 导入导出、编辑 |
| 视频转字幕 | ✅ 已实现 | VideoToSubtitleDialog | videoToSubtitleService.js | 视频语音提取转字幕 |

### 4.5 通信与协作

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| 视频会议 | ✅ 已实现 | VideoMeetingWindow (88KB) | webrtc_service.rs | WebRTC 信令服务 |
| WebRTC | ✅ 已实现 | WebRTCPanel | webrtc_service.rs | join/leave/offer/answer/ICE |
| 屏幕共享 | ✅ 已实现 | ScreenShareDialog, ScreenSharePanel | - | getDisplayMedia API |
| 移动投屏 | ✅ 已实现 | MobileCastSender, MobileScreenPanel | mobile_screen.rs, airplay_service.rs | ADB + AirPlay + 二维码投屏 |
| 学生连接 | ⚠️ 部分实现 | StudentsPanel | udp_discovery.rs | UDP 发现已实现，WebRTC 信令未实现 |

### 4.6 设备控制

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| PTZ 云台控制 | ✅ 已实现 | PtzControlPanel, PtzVideoControl | ptz_commands.rs | 方位/变焦/预置位/巡航 |
| ONVIF 发现 | ✅ 已实现 | AddSourceDialog | onvif_discovery.rs | 局域网 ONVIF 设备发现 |
| ONVIF 诊断 | ✅ 已实现 | OnvifDiagnosis | - | ONVIF 连接诊断 |
| 网络摄像机扫描 | ✅ 已实现 | AddSourceDialog | camera_discovery.rs | 子网扫描 + RTSP 探测 |
| 摄像头数据库 | ✅ 已实现 | - | camera_database.rs | 设备配置持久化 |
| 音频设备管理 | ✅ 已实现 | AudioDeviceSelector, AudioSettings | audio_device.rs | 输入/输出设备选择 |
| 采集设备 | ⚠️ 部分实现 | - | capture_device.rs | 设备枚举已实现，流启动使用前端 API |

### 4.7 媒体处理

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| FLV 播放 | ✅ 已实现 | FlvPlayer | - | flv.js |
| HLS 播放 | ✅ 已实现 | - | - | hls.js |
| 低延迟播放 | ✅ 已实现 | LowLatencyPlayer, useLowLatencyPlayer | low_latency_player.rs | LLP 播放器 |
| RTSP 播放 | ✅ 已实现 | useRtspPlayer | rtsp_resolver.rs, stream_proxy.rs | RTSP 代理播放 |
| 流代理 | ✅ 已实现 | - | stream_proxy.rs | 本地视频/网络流/移动屏幕代理 |
| 媒体编解码 | ✅ 已实现 | MediaCodecDialog | media_codec.rs | 硬件加速检测 + 多路录制 |
| 音频混音 | ✅ 已实现 | AudioVisualizer, useAudioMixerControl | - | Web Audio API 多路混音 |
| 视频同步 | ✅ 已实现 | VideoSyncManager, useVideoSync (109KB) | - | 多路视频帧同步 |

### 4.8 系统功能

| 功能 | 状态 | 前端组件 | 后端支持 | 说明 |
| ------ | ------ | --------- | --------- | ------ |
| 授权管理 | ✅ 已实现 | LicenseGuard, License.vue | license.rs | 机器码 + 激活注册 |
| 系统设置 | ✅ 已实现 | SettingsDialog | commands.rs | 录制路径/视频参数/编码器 |
| 平台检测 | ✅ 已实现 | - | platform_detector.rs | Windows/Linux/UOS/麒麟/Android |
| ZLMediaKit 管理 | ✅ 已实现 | - | zlmediakit_manager.rs | 启停/清缓存 |
| Python 推理服务 | ✅ 已实现 | - | python_inference_manager.rs | 启停/重启 |
| 网络监测 | ✅ 已实现 | useNetworkMonitor | - | 带宽/延迟/质量 |
| 系统状态监控 | ✅ 已实现 | StatusPanel, Status.vue | - | CPU/内存/服务状态 |

---

## 五、未实现 / 待完善功能

### 5.1 空壳页面

| 页面 | 问题 | 建议 |
|------|------|------|
| `Logs.vue` (362B) | 仅有 `<h1>系统日志</h1>`，无实质内容 | 补充系统日志展示、过滤、导出功能 |
| `MindMap.vue` (243B) | 仅简单包裹 MindMap 组件 | 可独立增强或合并到教师端 |

### 5.2 未路由的已实现页面

| 页面 | 说明 | 建议 |
| ------ | ------ | ------ |
| `Home.vue` | 系统功能入口导航页 | 考虑注册路由或移除 |
| `LowLatencyDemo.vue` | 低延迟播放演示 | 测试页面，可保留不路由 |
| `NetworkDiagnostic.vue` | 网络摄像机诊断工具 | 考虑注册路由供调试使用 |

### 5.3 部分实现的功能

| 功能 | 已实现 | 未实现 | 位置 |
| ------ | -------- | -------- | ------ |
| 学生 WebRTC 连接 | UDP 自动发现 | WebRTC 信令连接 | `StudentsPanel.vue:322` |
| 学生摄像头连接 | - | 摄像头连接功能 | `StudentsPanel.vue:397` |
| 移动投屏 USB 模式 | WiFi 投屏 (ADB + AirPlay) | USB 模式流传输 | `stream_proxy.rs:1254` |
| 采集设备流 | 设备枚举 | 流启动（使用前端 getUserMedia 替代） | `capture_device.rs:123` |
| 厂商默认设备注册 | - | register_vendor_defaults 方法 | `main.rs:611` |

### 5.4 待优化项

| 项目 | 说明 | 位置 |
| ------ | ------ | ------ |
| 视觉分析步骤检测 | 应从真实检测结果判断，当前不自动切换 | `VisionAnalysisWindow.vue:2526` |
| 通知类型扩展 | 未来可添加更多通知类型 | `GlobalNotifications.vue:46` |
| 测试覆盖 | `src-tauri/tests/` 为空，缺少单元测试 | - |

---

## 六、后端 Rust 命令清单（244 个）

### 6.1 核心模块

| 模块文件 | 命令数 | 主要功能 |
| --------- | -------- | --------- |
| `commands.rs` | ~12 | 窗口控制、设置读写、文件操作、系统信息 |
| `recording_manager.rs` | ~18 | 画布/预览/画中画/多机位/VR 录制、RTMP 推流、模板管理 |
| `ai_tracker.rs` | ~20 | AI 模型加载、目标检测、目标锁定、追踪控制 |
| `ptz_commands.rs` | ~40 | PTZ 运动/变焦/预置位/巡航/AI 追踪联动 |
| `vision_service.rs` | ~16 | COCO 数据集、图像分析、批量测试、考试评测 |
| `background_segmentation.rs` | ~4 | 背景分割模型初始化、ReID 模型 |
| `webrtc_service.rs` | ~9 | WebRTC 信令（join/leave/offer/answer/ICE） |

### 6.2 设备与流媒体

| 模块文件 | 命令数 | 主要功能 |
| --------- | -------- | --------- |
| `onvif_discovery.rs` / `camera_discovery.rs` | ~15 | ONVIF 发现、网络扫描、RTSP 探测 |
| `stream_proxy.rs` | ~4 | 本地视频/网络流/移动屏幕代理 |
| `low_latency_player.rs` | ~6 | LLP 播放控制 |
| `live_streaming.rs` / `tcp_streaming.rs` | ~5 | 直播推流 |
| `media_codec.rs` | ~8 | 硬件加速检测、多路录制、编解码会话 |
| `mobile_screen.rs` | ~8 | ADB 设备管理、投屏会话 |
| `airplay_service.rs` | ~5 | AirPlay 服务 |
| `audio_device.rs` / `audio_capture.rs` | ~6 | 音频设备枚举与采集 |

### 6.3 AI 与语音

| 模块文件 | 命令数 | 主要功能 |
| --------- | -------- | --------- |
| `models.rs` | ~10 | 模型下载/删除/缓存、分割模型、ReID 模型 |
| `speech_recognition.rs` | ~3 | 语音识别启停 |
| `whisper_wrapper.rs` | ~3 | Whisper 模型管理 |
| `tts_service.rs` | ~3 | TTS 语音合成 |
| `fire_detection.rs` | ~2 | 火灾烟雾检测 |

### 6.4 其他

| 模块文件 | 命令数 | 主要功能 |
| --------- | -------- | --------- |
| `license.rs` | ~4 | 机器码、注册激活 |
| `video_layout.rs` | ~5 | 布局保存/加载/导入 |
| `video_subtitle.rs` | ~2 | 视频音频采集 |
| `video_policy.rs` | ~5 | 视频目录/清理策略 |
| `document_converter.rs` | ~1 | 文档转 PDF |
| `zlmediakit_manager.rs` | ~3 | ZLMediaKit 启停 |
| `python_inference_manager.rs` | ~3 | Python 推理服务管理 |

---

## 七、状态管理（Pinia Stores）

| Store | 管理状态 |
| ------- | --------- |
| `sourceStore` | 所有信号源列表（增删改查、去重、预览状态） |
| `canvasStore` | 画布源列表、图层、布局、选中源、自由画布坐标 |
| `recording` | 录制会话、类型、暂停状态、模板、预览帧 |
| `aiTrackingStore` | AI 追踪目标、模型加载、追踪区域、锁定状态 |
| `visionStore` | 视觉分析结果、COCO 数据集、考试配置、分析历史 |
| `subtitleStore` | 字幕列表、当前字幕、字幕样式、实时字幕 |
| `audioStore` | 输入/输出设备、音量、电平、混音配置 |
| `settings` | 全局设置（录制路径、视频参数、编码器等） |
| `liveStreamingStore` | 直播会话、流信息、推流状态 |
| `annotationStore` | 标注图形列表、工具、颜色、撤销重做栈 |
| `castStore` | 投屏会话、连接设备 |
| `studentStore` | 学生列表、在线状态、举手、连接信息 |
| `mediaStore` | 媒体源、播放状态 |
| `ttsStore` | 语音合成配置、可用语音、播放状态 |
| `aidToolsStore` | AI 工具开关、配置 |
| `classStore` | 班级信息、当前班级 |
| `evaluationStore` | 评价项、评分、评价结果 |
| `taskStore` | 教学任务列表 |
| `trainingStore` | 训练流程、步骤 |

---

## 八、组合式函数（Composables · 38 个）

| 类别 | Composable | 用途 |
| ------ | ----------- | ------ |
| **录制** | `useRecording` (58KB) | 多类型录制核心逻辑 |
| | `useGlobalRecording` | 全局录制管理 |
| | `useAudioRecorder` | 音频录制 |
| **视频** | `useVideoSync` (109KB) | 多路视频帧同步核心 |
| | `useRtspPlayer` (32KB) | RTSP 流播放 |
| | `useLowLatencyPlayer` | 低延迟播放器 |
| | `useSimplifiedVideoSync` | 简化视频同步 |
| **布局** | `useSourceDrag` (37KB) | 画布源拖拽布局 |
| | `useLayoutStates` | 布局响应式状态 |
| | `useLayoutManager` | 布局切换/保存/加载 |
| | `useLayoutStorage` | 布局持久化 |
| | `useLayoutConfig` | 布局模板/参数 |
| | `useAdaptiveLayout` | 自适应布局 |
| **音频** | `useAudioManager` | 设备枚举/切换/音量 |
| | `useAudioMixerControl` | 多路混音 |
| | `useAudioMonitor` | 电平监测/噪声检测 |
| | `useAudioSyncManager` | 多路音频同步 |
| | `useMicrophone` | 采集/静音/电平 |
| **AI** | `useVisionAnalysis` | AI 视觉识别 |
| | `useAnnotation` | 标注绘制/撤销/重做 |
| **语音** | `useRealtimeSubtitle` | 实时语音转写 |
| | `useSpeechToText` | 语音转文字 |
| | `useTTS` | 语音合成 |
| | `useVoiceControl` | 语音命令 |
| **设备** | `usePtzControl` | 云台方位/变焦/预置位 |
| | `useCastSender` | 移动设备投屏 |
| **网络** | `useLiveStreaming` | 直播推流 |
| | `useLiveStream` | 推流/拉流管理 |
| | `useNetworkMonitor` | 带宽/延迟/质量 |
| **其他** | `useSourceManager` | 源统一管理 |
| | `useMediaSource` | 媒体源管理 |
| | `useSettings` | 应用配置读写 |
| | `useStudent` | 学生连接/状态 |
| | `useTaskTraining` | 任务训练 |
| | `useSubtitle` / `useSubtitleManager` | 字幕基础/管理 |
| | `usePanelBroadcast` | 面板广播 |
| | `usePtzStore` | PTZ 状态 |

---

## 九、服务层（22 个）

| 服务 | 用途 |
| ------ | ------ |
| `aiTrackingService` | AI 追踪（对接 Rust ai_tracker） |
| `apiService` | 通用 HTTP 请求封装 |
| `cameraDatabaseApi` | 摄像头数据库 |
| `captureDeviceService` | 采集设备（扫描仪等） |
| `coco-dataset` | COCO 数据集（视觉训练） |
| `enhancedWebRTCService` | 增强 WebRTC |
| `mediaCodecService` | 媒体编解码 |
| `meetingStats` | 会议统计 |
| `mobileConnectionService` | 移动连接 |
| `mobileScreenService` | 移动屏幕（ADB/投屏） |
| `modelDownloader` | 模型下载器 |
| `offlineSpeechRecognition` | 离线语音识别 |
| `pose-rules` | 姿态规则 |
| `sdp-utils` | WebRTC SDP 处理 |
| `streamProxyService` | 流代理 |
| `subtitleService` | 字幕 |
| `tauriVisionService` | Tauri 视觉服务 |
| `tauriWebRTCService` | Tauri WebRTC |
| `ttsService` | TTS 语音合成 |
| `videoToSubtitleService` | 视频转字幕 |
| `webrtcService` | WebRTC（JS/TS 两版本） |

---

## 十、工具函数（37 个）

| 工具 | 用途 |
| ------ | ------ |
| `audioMixer` | Web Audio API 多路混音 |
| `backgroundSegmentation` / `backgroundSegmentationNative` | 背景分割（JS/Native） |
| `cpp-bridge` | C++ 原生模块通信 |
| `device` / `platformDetector` | 设备/平台检测 |
| `documentTypeDetector` | 文档类型检测 |
| `error-handler` | 统一错误处理 |
| `eventBus` | 跨组件通信 |
| `layoutEngine` | 布局算法 |
| `low-latency-player` / `llp-registry` | 低延迟播放器 |
| `mindmapConverter` | 思维导图格式转换 |
| `mseCastPlayer` | MSE 投屏播放器 |
| `playerFactory` | 播放器工厂 |
| `recording-api` | 录制 API |
| `rtsp-proxy-api` / `rtsp-resolver` | RTSP 代理/解析 |
| `sdp-sanitizer` / `sdp-validator` | SDP 净化/校验 |
| `sharedCameraStream` | 共享摄像头流 |
| `speakerSeparator` | 说话人分离 |
| `streamRegistry` | 流注册表 |
| `subtitleParser` | SRT/VTT 解析 |
| `tauri-api` / `tauri-events` | Tauri API/事件封装 |
| `unified-video-player` | 统一视频播放器 |
| `qrcodeGenerator` | 二维码生成 |
| `timeFormatter` / `fileFormatter` | 时间/文件格式化 |

---

## 十一、构建与运行

### 11.1 开发

```bash
# 安装依赖
npm install

# 启动开发服务器（前端 + Tauri）
npm run tauri:dev
# 或
start-tauri-dev.bat

# 启动 ZLMediaKit
start-zlmediakit.bat
```

### 11.2 构建

```bash
# 构建前端
npm run build

# 构建 Tauri 应用
npm run tauri:build

# 多目标构建
node scripts/build-all.js teacher  # 教师端
node scripts/build-all.js student  # 学生端
node scripts/build-all.js server-ui # 服务端 UI
```

### 11.3 代理配置（vite.config.js）

| 路径 | 目标 | 说明 |
| ------ | ------ | ------ |
| `/api` | `http://localhost:8080` | 后端 API |
| `/index/api`, `/live` | `http://127.0.0.1:801` | ZLMediaKit |
| `/webrtc`, `/remote` | WebSocket | WebRTC 信令 |

---

## 十二、总结

### 已实现功能（完整度高）

- ✅ 多画面布局（1~49 分屏 + 特殊布局 + 自由布局）
- ✅ 信号源管理与拖拽布局
- ✅ 思维导图（创建/编辑/预览/全屏）
- ✅ 文档课件（PPT/Word/Excel/PDF）
- ✅ 多类型录制（画布/预览/画中画/多机位/VR/RTMP）
- ✅ 直播推流（对接 ZLMediaKit）
- ✅ AI 目标跟踪（YOLO + PTZ 联动）
- ✅ 虚拟抠像与背景分割（ISNet）
- ✅ 视觉分析与考试评测（COCO 数据集）
- ✅ 实时字幕与语音识别（Whisper）
- ✅ 语音助手与 TTS
- ✅ 视频会议（WebRTC）
- ✅ 移动投屏（ADB + AirPlay + 二维码）
- ✅ PTZ 云台控制（ONVIF）
- ✅ 批注与聚光灯
- ✅ 授权管理
- ✅ 跨平台支持（Windows/Linux/UOS/麒麟）

### 未实现 / 待完善

- ⚠️ 系统日志页面（空壳）
- ⚠️ 学生 WebRTC 信令连接
- ⚠️ 移动投屏 USB 模式
- ⚠️ 厂商默认设备注册
- ⚠️ 测试覆盖（tests 目录为空）
- ⚠️ 视觉分析步骤自动切换
