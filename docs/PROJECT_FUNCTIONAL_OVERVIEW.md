# 实训教学系统 — 功能文档

> 版本：2.0.0 | 更新日期：2026-09-28 | 技术栈：Tauri 2.11 + Vue 3 + Rust

---

## 一、项目概览

多角色实训教学实践系统，基于 Tauri 2.11 + Vue 3 + Rust 构建。通过 6 个互斥 role feature 编译出教师端、学生端、服务端、接收端、授权端、VMS 端六种产物，共用同一份 Rust 源码（68 个 .rs 模块）和 Vue 源码。

**安装包体积**：约 908MB（含 4 个 AI 模型 + GStreamer DLL + DirectML.dll）

**多端生态**：
- 桌面端（Tauri 多角色）
- 安卓接收端（Vue 3 + Capacitor 6.x）
- 安卓移动操控端（原生 Android Gradle）
- Python 手机投屏工具
- Node.js 后端服务
- ZLMediaKit 流媒体服务器

---

## 二、目录结构

```
F:\20260227\
├── tauri-app/                    # 主项目（Tauri 多角色）
│   ├── src/                      # Vue 3 前端源码
│   │   ├── components/           # 40+ Vue 组件
│   │   │   └── teacher-window/   # 96 个教师端组件（panels/dialogs/canvas/layout/video/toolbar/overlays/common）
│   │   ├── composables/          # 41 个组合式函数
│   │   ├── stores/               # 21 个 Pinia 状态仓库
│   │   ├── services/             # 24 个业务服务
│   │   ├── utils/                # 40+ 工具函数
│   │   ├── views/                # 21 个路由页面
│   │   ├── render/               # 渲染引擎
│   │   ├── workers/              # Web Worker（whisper-worker.js）
│   │   └── router/               # 多角色路由
│   ├── src-tauri/                # Rust 后端源码
│   │   ├── src/                  # 68 个 .rs 模块
│   │   │   ├── main.rs           # 入口 + 命令注册（约 320 个 Tauri 命令）
│   │   │   ├── ai_tracker.rs     # AI 目标跟踪（YOLOX-S）
│   │   │   ├── whisper_wrapper.rs# Whisper 语音识别封装
│   │   │   ├── speech_recognition.rs # 语音识别状态管理 + VAD
│   │   │   ├── tts_service.rs    # TTS 语音播报（Windows SAPI）
│   │   │   ├── audio_capture.rs  # 音频采集（cpal）
│   │   │   ├── vision_service.rs # 视觉分析服务
│   │   │   ├── background_segmentation.rs # 背景分割（ISNet + ReID）
│   │   │   ├── fire_detection.rs # 火焰/烟雾检测
│   │   │   ├── live_streaming.rs # 直播推流
│   │   │   ├── recording_manager.rs # 录制管理
│   │   │   └── ...               # 其余 58 个模块
│   │   ├── Cargo.toml            # Rust 依赖 + 6 角色 feature
│   │   └── tauri.conf.json       # Tauri 配置（4 套：teacher/student/server/receiver）
│   ├── models/                   # AI 模型文件（见第四节）
│   └── package.json              # 前端依赖
├── android-receiver/             # 安卓接收端（Vue 3 + Capacitor 6.x）
├── android-remote-control/       # 安卓移动操控端（原生 Android）
├── ZLMediaKit-master/            # ZLMediaKit 流媒体服务器源码（C++）
├── ZLMediaKit-webrtc/            # ZLMediaKit Windows 预编译包
├── server/                       # Node.js 后端服务
│   ├── server.js                 # 主服务
│   ├── license-final-server.js   # 授权服务（端口 8083）
│   └── webrtc-signaling-server.js# WebRTC 信令
├── video-management-system/      # 视频管理系统（VMS）
├── installer-custom.iss          # Inno Setup 安装脚本（教师端）
├── installer-receiver.iss        # 接收端安装脚本
├── installer-student.iss         # 学生端安装脚本
└── installer-license.iss         # 授权端安装脚本
```

---

## 三、技术栈与依赖

### 3.1 前端（package.json）

| 依赖 | 版本 | 用途 |
|---|---|---|
| vue | ^3.3.11 | Vue 3 框架 |
| vue-router | ^4.2.5 | 路由 |
| pinia | ^2.1.7 | 状态管理 |
| element-plus | ^2.4.4 | UI 组件库 |
| tailwindcss | ^3.4.1 | CSS 框架 |
| @tauri-apps/api | ^2.11.0 | Tauri JS API |
| @tauri-apps/plugin-* | 2.x | 对话框/文件系统/Shell/自动更新 |
| onnxruntime-web | ^1.17.3 | ONNX Runtime Web（前端 AI 推理） |
| @xenova/transformers | ^2.17.1 | Transformers.js 模型推理 |
| @mediapipe/hands | ^0.4.x | 手势识别 |
| flv.js / hls.js | ^1.6.x | FLV/HLS 播放器 |
| pdfjs-dist | ^4.0.379 | PDF 渲染 |
| mammoth / docx-preview | - | Word 文档解析/预览 |
| pptx-parser | ^1.1.7-beta | PPTX 解析 |
| xlsx | ^0.18.5 | Excel 解析 |
| mind-elixir | ^5.11.0 | 思维导图 |
| qrcode | ^1.5.4 | 二维码生成 |
| vite | ^5.0.8 | 构建工具 |

### 3.2 Rust 后端（Cargo.toml）

| 依赖 | 版本 | 用途 |
|---|---|---|
| tauri | 2.11 | Tauri 核心（protocol-asset, tray-icon） |
| tokio | 1 (full) | 异步运行时 |
| serde / serde_json | 1.x | 序列化 |
| reqwest | 0.12 | HTTP 客户端 |
| **ort** | 2.0.0-rc.12 | **ONNX Runtime GPU 加速（DirectML）** |
| **whisper-rs** | 0.16 | **Whisper 语音识别** |
| cpal | 0.15 | 音频采集 |
| gstreamer-* | 0.22 | GStreamer 流媒体 |
| rusqlite | 0.31 (bundled) | SQLite 数据库 |
| ed25519-dalek | 2.1 | Ed25519 离线授权验签 |
| bcrypt | 0.15 | 密码哈希 |
| image | 0.25 | 图像处理 |
| roxmltree | 0.19 | ONVIF XML 解析 |
| mdns-sd | 0.11 | AirPlay mDNS |
| tokio-tungstenite | 0.21 | WebSocket 移动操控 |
| winapi / windows | 0.3 / 0.52 | Windows API（Direct2D/Dxgi 等） |

### 3.3 角色 Feature（互斥编译）

```
role-teacher  = ptz + ptz-ai-track + recording + streaming-server + streaming-receive
                + ai-vision + capture-device + virtual-camera + fire-detection + webrtc
                + airplay + mobile-screen + camera-db + server-manage + speech + tts
                + subtitle + power-ctrl + toolbar + udp-broadcast
                + gstreamer-decoder + whisper-feature + dep:tokio-tungstenite

role-student  = streaming-receive + low-latency-player + power-receiver + udp-listen
                + speech + whisper-feature

role-server   = streaming-server + streaming-receive + camera-db + server-manage
                + ptz + capture-device + ai-vision + gstreamer-decoder

role-receiver = streaming-receive + low-latency-player + power-receiver + receiver-ui
                + udp-listen + speech + whisper-feature + recording + toolbar

role-license  = license-only
role-vms      = vms-only
```

---

## 四、AI 模型

所有模型随安装包分发，**离线运行，无需下载**。全部开源免费可商用。

| 模型文件 | 大小 | 格式 | 内置 | 用途 | 许可证 | 调用点 |
|---|---|---|---|---|---|---|
| **ggml-small.bin** | 465 MB | ggml | ✅ | Whisper 语音识别（实时字幕、语音助手、QA语音输入、视频转字幕） | MIT | `whisper_wrapper.rs`、`speech_recognition.rs` |
| **yolox_s.onnx** | 34 MB | ONNX | ✅ | YOLOX-S 目标检测（PTZ AI 跟踪、视觉分析） | Apache 2.0 | `ai_tracker.rs`、`ptz_commands.rs`、`visionStore.js` |
| **isnet_rmbg.onnx** | 168 MB | ONNX | ✅ | IS-Net 人像分割/抠像（虚拟背景、AI 抠像） | Apache 2.0 | `background_segmentation.rs`、`backgroundSegmentation*.js` |
| **person_reid_youtu_2021nov.onnx** | 102 MB | ONNX | ✅ | 行人重识别（目标人锁定） | Apache 2.0 | `background_segmentation.rs`、`models.rs` |

**GPU 加速**：ort 启用 `directml` feature，DirectML.dll（18.5MB）随包发布，Intel/NVIDIA 机器开箱即用。CUDA 不捆绑，按需拷贝。

---

## 五、功能模块

### 5.1 Rust 后端模块（68 个 .rs 文件）

#### AI 与推理
| 模块 | 功能 | 关键命令 |
|---|---|---|
| `ai_tracker.rs` | YOLOX-S 目标检测 + AI 跟踪 | `ai_load_model`, `ai_start_tracking`, `ai_lock_target` |
| `vision_service.rs` | 视觉分析（对接 Python 推理） | `analyze_image`, `start_batch_test` |
| `background_segmentation.rs` | ISNet 背景分割 + ReID 目标锁定 | `segment_image`, `lock_segmentation_target` |
| `fire_detection.rs` | 火焰/烟雾颜色特征检测 | `detect_fire_smoke` |
| `python_inference_manager.rs` | Python 推理进程管理 | `start_python_inference` |
| `gpu_detector.rs` / `gpu_semaphore.rs` | GPU 类型检测 + 并发信号量 | `get_gpu_info`, `acquire_gpu_semaphore` |
| `ollama.rs` / `ollama_client.rs` | Ollama 本地大模型 QA | `qa_load_model`, `qa_query_stream` |

#### 语音
| 模块 | 功能 | 关键命令 |
|---|---|---|
| `whisper_wrapper.rs` | Whisper 封装（initial_prompt 简体中文 + 繁简转换 + 幻觉过滤） | `init_whisper`, `recognize_audio` |
| `speech_recognition.rs` | 语音识别状态 + VAD（RMS+ZCR+静音比） | `start_speech_recognition`, `process_audio_data` |
| `audio_capture.rs` | cpal 音频采集（48kHz→16kHz 降采样 + 多通道混合） | `start_audio_capture` |
| `tts_service.rs` | Windows SAPI TTS 语音播报 | `tts_speak`, `tts_stop` |

#### 音视频
| 模块 | 功能 | 关键命令 |
|---|---|---|
| `live_streaming.rs` | 直播推流（RTMP/RTSP） | `start_canvas_live_streaming` |
| `tcp_streaming.rs` | TCP 直播推流 | `start_tcp_live_streaming` |
| `h264_tcp_client.rs` | H.264 TCP 客户端（接收端） | `start_h264_tcp_client` |
| `recording_manager.rs` | 录制管理 | `stop_recording`, `pause_recording` |
| `frame_recording.rs` | 帧录制 | `start_frame_recording` |
| `recording_markers.rs` | 录制打点标记 | `add_recording_marker` |
| `stream_proxy.rs` / `zlmediakit_manager.rs` | 流媒体代理 + ZLMediaKit | `add_rtsp_proxy`, `start_zlmediakit` |
| `rtsp_stream.rs` / `rtsp_validator.rs` | RTSP 流/校验 | `start_rtsp_stream`, `validate_rtsp_address` |

#### PTZ 摄像机
| 模块 | 功能 | 关键命令 |
|---|---|---|
| `ptz/` | PTZ 控制（ONVIF） | `ptz_move_absolute`, `ptz_goto_preset` |
| `ptz_commands.rs` | PTZ 命令 + AI 跟踪 | `ptz_start_ai_tracking` |
| `onvif_discovery.rs` | ONVIF 设备发现 | `detect_onvif_services` |
| `camera_discovery.rs` | 摄像机网络扫描 | `scan_network_cameras`, `get_local_ip` |
| `camera_database.rs` | 摄像机 SQLite 数据库 | `save_camera_config`, `get_all_cameras` |

#### 其他
| 模块 | 功能 | 关键命令 |
|---|---|---|
| `license.rs` | Ed25519 离线授权验签 | `activate_registration`, `verify_license_offline` |
| `mobile_control.rs` | 安卓远程操控 | `start_mobile_control` |
| `mobile_screen.rs` | 手机投屏 | `proxy_mobile_screen` |
| `airplay_service.rs` | AirPlay 投屏 | `start_airplay_service` |
| `power_management.rs` | 电源管理（WoL/关机/重启） | `wol_send_magic_packet`, `remote_power_off` |
| `virtual_camera.rs` | 虚拟摄像头 | — |
| `video_subtitle.rs` | 字幕处理 | — |
| `server_manager.rs` | Node.js 服务管理 | `start_backend_server` |

### 5.2 前端功能模块

#### 核心组件（components/teacher-window/）
- **panels/**（27 个）：字幕、QA助手、移动操控、接收端、服务器、布局、训练、任务、学生、状态、屏幕共享、媒体文件、日志、文档、音频、分析、AI手势、辅助工具等
- **dialogs/**（19 个）：视频转字幕、设置、VR录制、虚拟背景、字幕管理/导入/编辑、屏幕共享、录制管理、回放、多机位、媒体编解码、抠像等
- **canvas/**（21 个）：自由画布、图层、工具栏、素材项、右键菜单、素材属性、抠像图层 + 21 种素材内容组件（摄像头/图片/Excel/Word/PPT/PDF/网页/视频/文本/思维导图等）
- **layout/**（5 个）：素材预览栏、视频区域、多视图管理
- **video/**（4 个）：视频网格、PTZ叠加、全局字幕、批注画布
- **overlays/**（5 个）：计时器、聚光灯、Logo、倒计时、投屏二维码

#### 组合式函数（composables/，41 个）
语音助手、实时字幕、TTS播报、直播推流、录制、PTZ控制、视觉分析、QA引擎、布局管理、网络监控、音频管理、投屏发送、低延迟播放、RTSP播放器、素材拖拽等

#### 状态仓库（stores/，21 个）
TTS、视觉、字幕、直播、学生、投屏、画布、音频、素材、接收端、批注、AI跟踪、训练、班级、任务、辅助工具、媒体、设置等

---

## 六、语音功能

### 6.1 Whisper 语音识别

**模型**：ggml-small.bin（Whisper small，MIT，465MB）

**识别路径**：

| 路径 | 场景 | VAD | 幻觉过滤 | 说明 |
|---|---|---|---|---|
| `start_speech_recognition` | 实时字幕/语音助手 | ✅ 三维度 | ✅ | 后台循环每 3 秒取音频识别 |
| `recognize_audio` | QA助手语音输入 | ✅ 三维度 | ✅ | 用户手动录完后一次性识别 |
| `process_audio_data` | 视频转字幕 | ❌ | ✅ | 视频音频全量识别 |

**VAD 三维度检测**（`speech_recognition.rs`）：
- **RMS > 0.02**：能量足够（语音 > 0.02，环境噪声 0.005~0.02）
- **ZCR < 0.25**：零交叉率（语音 ≈ 0.05~0.15，噪声 ≈ 0.3~0.5）
- **静音比例 < 0.95**：非全静音

**幻觉过滤**（`whisper_wrapper.rs` `filter_hallucination`）：
- 完全匹配幻觉短语（"谢谢"、"字幕由"、"嗯"等）→ 过滤
- 单字符输出 → 过滤
- 重复模式（如"谢谢谢谢谢谢"）→ 过滤
- "字幕"开头的幻觉 → 过滤

**音频采集**（`audio_capture.rs`）：
- cpal 捕获 48kHz 麦克风音频
- 多通道混合为单声道
- 48kHz → 16kHz 降采样（Whisper 要求 16kHz）
- Stream 存入 state 防 drop
- `audio_data` 事件限频 ~10fps 发送 `{ level: rms }` 电平值

**initial_prompt**：引导简体中文输出 + 特定词汇识别（"小何小何"、录制/直播命令）

**繁简转换**：`traditional_to_simplified` 覆盖常见繁体字

### 6.2 TTS 语音播报

**后端**：`tts_service.rs`（Windows SAPI，后台执行可中断）

**前端**：`ttsStore.js` → `ttsService.js` → `useTTS.js`

**播报场景**：

| 场景 | 文件 | 状态 | 说明 |
|---|---|---|---|
| 语音助手反馈 | `useVoiceAssistant.js` | ✅ 保留 | 唤醒后"我在，请说命令"、命令执行反馈 |
| QA回答播报 | `QaAssistantPanel.vue` | ✅ 保留 | 手动播放 + 自动播报开关 + 语音输入直接播报 |
| 视觉检测结果播报 | `VisionAnalysisWindow.vue` | ✅ 保留 | 检测到物体时播报 + 播报开关按钮 |
| 直播/录制状态播报 | `TeacherWindow.vue` | ❌ 已删除 | 直播开始/停止、录制开始/暂停/恢复/停止 |

---

## 七、视觉检测

### 7.1 目标检测（YOLOX-S）

**模型**：yolox_s.onnx（Apache 2.0，34MB）

**后端**：`ai_tracker.rs`
- ONNX Runtime 加载模型，640×640 letterbox 预处理
- 85 维输出解析（4 bbox + 1 objectness + 80 类别分数）
- sigmoid + IoU NMS + 坐标逆映射
- 输出节点名兼容 "output0" 和 "output"

**前端**：`visionStore.js`
- ONNX Runtime Web 推理（85 维 YOLOX 格式）
- letterbox 逆映射
- 检测模式：online（后端）/ local（前端 ONNX）/ fallback

**调用点**：
- PTZ AI 自动跟踪（`ptz_commands.rs`）
- 视觉分析窗口（`VisionAnalysisWindow.vue`）

### 7.2 背景分割（ISNet + ReID）

**模型**：isnet_rmbg.onnx（168MB）+ person_reid_youtu_2021nov.onnx（102MB）

**功能**：虚拟背景、AI 抠像、目标人锁定

**调用点**：`background_segmentation.rs`、`backgroundSegmentation.js`、`backgroundSegmentationNative.js`

### 7.3 火焰/烟雾检测

**实现**：`fire_detection.rs`（基于颜色特征，无需模型）
- 火焰：高红 + 中绿 + 低蓝
- 烟雾：高亮度 + 低饱和

### 7.4 姿态分析

- MediaPipe Hands 手势识别（前端 `@mediapipe/hands`）
- 姿态规则评估（`pose-rules.js`）
- 偏差计算（`deviationCalculator.js`）
- 专家对比（`useExpertComparison.js`）
- 专注度分析（`visionStore.js`）

---

## 八、直播与录制

### 8.1 直播

| 类型 | 后端模块 | 说明 |
|---|---|---|
| RTMP 推流 | `live_streaming.rs` | 画布裁剪坐标 + DPI/多显示器适配 |
| TCP 直播 | `tcp_streaming.rs` | H.264 TCP 推流，安卓接收端兼容 |
| RTSP 流 | `rtsp_stream.rs` | RTSP 摄像头流代理 |
| 流代理 | `stream_proxy.rs` + `zlmediakit_manager.rs` | ZLMediaKit 流媒体代理 |
| WebRTC | Node.js `webrtc-signaling-server.js` | 已废弃 Rust WebRTC，改用 Node.js |

### 8.2 录制

| 类型 | 后端模块 | 说明 |
|---|---|---|
| 画布录制 | `recording_manager.rs` | 画布内容录制 |
| 多机位录制 | — | 多路摄像头同步录制 |
| VR 录制 | — | VR 模式录制 |
| 帧录制 | `frame_recording.rs` | 逐帧录制 |
| 打点标记 | `recording_markers.rs` | 录制中添加标记点 |
| 录制模板 | — | 保存/加载录制配置模板 |

---

## 九、PTZ 摄像机控制

- **ONVIF 发现**：`onvif_discovery.rs` — 网络扫描、服务探测
- **PTZ 控制**：`ptz/` — 绝对/相对移动、变焦、预置位、巡航、聚焦
- **AI 跟踪**：`ai_tracker.rs` — YOLOX-S 检测目标 + PTZ 自动跟踪
- **FOV 标定**：`ptz_commands.rs` — 视场角标定与校准
- **摄像机数据库**：`camera_database.rs` — SQLite 存储，在线/离线状态监控
- **RTSP 解析**：`rtsp_resolver.rs` — 多模板自动尝试

---

## 十、多端协同

### 10.1 安卓接收端（android-receiver/）

**技术栈**：Vue 3 + Capacitor 6.x + ExoPlayer(Media3) + CameraX

**功能**：
- 接收教师端直播流（MJPEG/H.264 TCP）
- 前端界面渲染日志面板（右上角小按钮入口）
- HttpURLConnection 逐帧解析 MJPEG（安卓 WebView 不支持 `<img>` 加载 http 流）
- androidScheme 设为 http 避免 mixed content

### 10.2 安卓移动操控端（android-remote-control/）

**技术栈**：原生 Android (Kotlin/Java) + Gradle

**功能**：
- 扫码连接教师端（默认端口 19281）
- 实时查看教师端桌面
- 反向操控（移动/左键/右键/滚轮/键盘）
- 摄像直播/桌面投屏到教师端

### 10.3 其他端

| 端 | 技术 | 说明 |
|---|---|---|
| 学生端 | Tauri (role-student) | 接收直播 + 低延迟播放 + 电源控制 |
| 服务端 | Tauri (role-server) | 流媒体服务器 + 摄像机管理 |
| 授权端 | Tauri (role-license) | Ed25519 离线授权 |
| VMS端 | Tauri (role-vms) | 视频管理系统 |

---

## 十一、构建与部署

### 11.1 构建

```bash
# 前端构建
cd tauri-app && npm run build

# Rust 编译（教师端）
cd src-tauri && cargo build --release --features role-teacher

# Tauri 打包
npm run tauri:build:teacher    # 教师端
npm run tauri:build:student    # 学生端
npm run tauri:build:server     # 服务端
npm run tauri:build:receiver   # 接收端

# Inno Setup 安装包
npm run innosetup:build

# 安卓 APK
cd android-receiver && ./build-apk.bat
```

### 11.2 模型文件要求

`tauri build` 前 `models/` 目录必须包含（内置打包）：
- `ggml-small.bin`（465MB）
- `yolox_s.onnx`（34MB）
- `isnet_rmbg.onnx`（168MB）
- `person_reid_youtu_2021nov.onnx`（102MB）

否则打包硬失败。

### 11.3 安装包

- **打包工具**：Inno Setup 6（NSIS）
- **安装模式**：perMachine（全机器安装）
- **语言**：简体中文 + English
- **WebView2**：内嵌 Bootstrapper 静默安装
- **体积**：约 908MB（含模型 + GStreamer DLL + DirectML.dll）
- **自动更新**：GitHub releases + pubkey 验签

---

## 十二、端口约定

| 服务 | 端口 | 说明 |
|---|---|---|
| 教师端 | 8080 | 主服务端口 |
| WebSocket 信令 | 8082 | base+2 自动推导 |
| 授权服务 | 8083 | license-final-server.js 独立 |
| 移动操控 | 19281 | 安卓远程操控默认端口 |
| Python 推理 | 8000 | vision_service 对接 |
| Tauri dev | 5182 | 开发服务器 |

---

## 十三、GPU 加速策略

**路线决策**：路线一（务实，不追 CUDA）

| 加速方式 | 状态 | 说明 |
|---|---|---|
| **DirectML** | ✅ 已落地 | `Cargo.toml` 启用 `features = ["directml"]`，DirectML.dll（18.5MB）随包发布，Intel/NVIDIA 机器开箱即用 |
| **CUDA** | ❌ 不捆绑 | 按需临时拷贝到目标机（避免 +400MB 体积与 cudnn 版本匹配运维负担） |
| **CPU 回退** | ✅ 自动 | DirectML 注册失败自动回退 CPU |

**技术细节**：
- ort 2.0.0-rc.12 静态链接模式，onnxruntime 静态库已内置 DirectML EP
- `directml` feature 仅添加 `cargo:rustc-link-lib=DirectML` 链接系统 DLL
- 不存在 `onnxruntime_providers_directml.dll`（静态链接已内置）
- CUDA 红利按需追加：提供拷贝脚本 + 应用内开关，仅在需要时复制 CUDA 组件

**安装包体积**：约 1010MB（4 模型 769MB + DirectML.dll 18.5MB + GStreamer DLL + 其他）

---

## 十四、授权体系

**技术**：Ed25519 离线授权验签

| 组件 | 说明 |
|---|---|
| `license.rs` | Ed25519 公钥验签，支持机器码绑定、试用期限制、设备数限制 |
| `license-final-server.js` | 独立授权服务（端口 8083），不混入服务端、不进入客户产物 |
| `keygen-tool` | 独立密钥生成 bin，空 feature + LTO 死代码消除隔离密钥生成逻辑 |
| `ed25519-dalek` | Rust Ed25519 实现（pkcs8 feature） |

**授权类型**：trial（试用）、bound（绑定机器码）、unbound（不绑定）、vms（VMS 专用）

**预留**：`license.rs` 第 246 行 — 上线部署后需替换为公网授权服务器地址（当前默认 localhost:8083）

---

## 十五、未完成与待完善功能

### 15.1 Rust 后端骨架/未实现

| 模块 | 状态 | 说明 |
|---|---|---|
| `pipe_server.rs` | 🔴 骨架 | NamedPipe 服务端未实现（方案A 骨架），`start`/`send_command` 返回错误提示 |
| `capture_device.rs` | 🟡 部分实现 | 高拍仪拍照/配置需接入厂商 SDK，当前版本暂不支持 |
| `mobile_screen.rs` | 🟡 部分实现 | Camera 模式仍为屏幕录制，真实摄像头采集需 Android 端应用支持 |
| `receiver_commands.rs` | 🟡 预留 | `send_key` 系统级按键模拟未实现，仅打印日志 |
| `license.rs` | 🟡 预留 | 授权服务器地址默认 localhost:8083，上线需替换公网地址 |

### 15.2 前端占位/空实现

| 文件 | 状态 | 说明 |
|---|---|---|
| `LogsPanel.vue` | 🔴 空壳 | 硬编码 5 条假日志，`onMounted` 为空，未接入真实日志事件（`views/Logs.vue` 已完整实现但未接入面板） |
| `RenderEngineWrapper.vue` | 🟡 空函数 | 5 个触摸/鼠标事件处理函数为空（`handleMouseMove`/`handleMouseUp`/`handleTouchStart`/`handleTouchMove`/`handleTouchEnd`） |
| `AutoUpdater.vue` | 🟡 TODO | `getDownloadSize()` 返回 '~未知大小'，待从 updateManifest 获取实际大小 |
| `VideoPreview.vue` | 🟡 待完善 | 文档类型预览"暂时不处理，可以后续添加" |
| `TeacherWindow.vue` / `WebFeatures.vue` | 🟡 占位 | 部分功能点击提示"功能暂未实现" |

### 15.3 功能缺失/未实现

| 功能 | 状态 | 说明 |
|---|---|---|
| 学生 WebRTC 信令连接 | 🔴 未实现 | `Student.vue` 仅有 WebSocket 信令接收流地址广播，无 `RTCPeerConnection` P2P 连接 |
| 测试覆盖 | 🟡 严重不足 | 全项目约 31 个测试（Rust 22 + JS 6 + 集成 3），500 文件/47 万行覆盖严重不足 |
| 视觉分析步骤自动切换 | ✅ 已实现 | `VisionAnalysisWindow.vue` 考试模式 YOLO+姿态规则自动切换 + `useExpertComparison.js` 专家比对得分阈值自动推进 |

### 15.4 已删除功能（2026-09-28）

| 功能 | 原因 | 涉及文件 |
|---|---|---|
| 厂商默认设备注册 | 🔴 合规问题：预置海康/大华/宇视默认凭据（admin/admin12345 等）有安全风险 | `ptz/manager.rs`（`VendorDefault` 结构体、`register_vendor_defaults`/`get_vendor_defaults` 方法）、`tests/ptz_manager_test.rs`（2 个测试） |
| 移动投屏 USB 模式 | 🔴 移动端不需要 USB：后端仅支持 WiFi，前端 USB 选项为死代码 | `MobileScreenPanel.vue`（设备列表、`startDeviceCapture`/`stopDeviceCapture`/`loadDevices` 函数、USB 图标、ADB 导入） |
| 直播/录制状态语音播报 | 语音识别误判导致错误播报 | `TeacherWindow.vue`（8 处 `tts.xxx()` 调用） |

### 15.5 废弃功能（保留兼容）

| 功能 | 替代方案 | 说明 |
|---|---|---|
| Rust WebRTC | Node.js `ws://8080/webrtc` | `webrtc_service.rs` 已废弃 |
| 简易 MJPEG HTTP 推流 | TCP 直播 | `low_latency_player.rs` 中保留兼容 |
| `useVideoStore` | `useVideoSync` composable | 已移至 ARCHIVE 目录 |
| `handRaiseNotification` | `handRaiseNotifications` 数组 | TeacherWindow 中已替换 |
| `skipFrames`（背景分割） | 上一帧推理完成自动控制 | `backgroundSegmentationNative.js` 已废弃 |

### 15.6 降级机制（设计内容错）

| 场景 | 降级方案 |
|---|---|
| QA 引擎 Ollama 不可用 | 本地知识库（12 个硬编码问答对 + 字符相似度匹配） |
| YOLO 模型加载失败 | 降级模式（`detectionMode = 'fallback'`），返回空检测结果 |
| `detect_fire_smoke` 后端不可用 | 前端颜色检测（高红中绿低蓝判火焰） |
| TensorFlow.js 离线不可用 | 返回 null，使用降级检测器 |
| Whisper Rust 后端不可用 | Web Worker 离线方案（`offlineSpeechRecognition.js`） |

---

## 十六、已知限制与注意事项

### 16.1 开发环境

| 限制 | 说明 |
|---|---|
| 沙箱 git restore 报错 | 恢复已删文件改用 `git show HEAD:path > path` |
| 沙箱网络受限 | `tauri dev` 需网络访问会失败，改用 `tauri build --debug` |
| esbuild.exe 被 Defender 拦截 | `vite build` 可能失败，`cargo check` 不受影响 |
| PowerShell 后台编译报 Sandbox Error | 改用 bash 内联环境变量直接跑 gradle |
| 防火墙规则添加需提权 | 沙箱无提权能力，生成 .bat 交用户手动运行 |

### 16.2 运行时

| 限制 | 说明 |
|---|---|
| Windows 防火墙默认阻止入站 | 服务端口需显式添加入站规则（netsh/PowerShell） |
| 热启动不重启 Node.js | `server.js` 由 `server_manager.rs` 启动，热启动只刷前端，改 server.js 需完全重开应用 |
| 接收端未配置时信令 IP 默认 127.0.0.1 | 未保存配置时连平板自己致信令静默失败，需先在设置显式配教师端 IP |
| 安卓 WebView 不支持 `<img>` 加载 http MJPEG | 改用 HttpURLConnection 逐帧解析 + Capacitor 事件桥接 |
| Capacitor androidScheme 须为 http | https 会拦截 mixed content |
| 全新非开发机启动卡顿 | 需懒加载 + Defender 排除 + GPU 驱动更新 |

### 16.3 接收端已取消功能

以下功能已从接收端设置页移除，勿建议加回：
- 远程桌面
- 显示摄像头
- 硬件编码

### 16.4 构建注意

| 事项 | 说明 |
|---|---|
| 主包拆包 | 主包只含教师端+服务端，学生端与接收端各自单独打包发布 |
| 安装包沙箱超时 | 沙箱超时可能导致安装包写入不完整，打包后需校验产物完整性 |
| GStreamer DLL | 需随包发布 gstreamer_dlls/ 目录 |
| WebView2 | 内嵌 Bootstrapper 静默安装 |
| Inno Setup 6 | Pascal Script 有 `and` 表达式、`LoadStringsFromFile` 签名受限 |

---

## 十七、TTS 语音播报现状

| 场景 | 文件 | 状态 | 说明 |
|---|---|---|---|
| 语音助手反馈 | `useVoiceAssistant.js` | ✅ 保留 | 唤醒后"我在，请说命令"、命令执行反馈 |
| QA回答播报 | `QaAssistantPanel.vue` | ✅ 保留 | 手动播放 + 自动播报开关 + 语音输入直接播报 |
| 视觉检测结果播报 | `VisionAnalysisWindow.vue` | ✅ 保留 | 检测到物体时播报 + 播报开关按钮 |
| 直播/录制状态播报 | `TeacherWindow.vue` | ❌ 已删除 | 直播开始/停止、录制开始/暂停/恢复/停止（2026-09-28 删除） |

---

*本文档由项目代码自动探索生成，最后更新：2026-09-28*
