# 实现全部未完成功能计划

## Summary

本项目有 5 大类未实现功能，用户选择优先实现其中的 3 类（不含后端 Rust 硬件 API）：
1. **录制相关**：水印、RTMP 推流、VR 录制 —— 后端 GStreamer 管道已就绪，前端配置未传入
2. **AI/语音类**：字幕生成、语音识别、翻译 —— `whisper-worker.js` 缺失，TeacherWindow 中字幕服务未接入
3. **文档渲染类**：PDF、Excel、Word 在画布中的解析与渲染 —— 依赖库已安装，组件中只有模拟数据

## Current State Analysis

### 录制相关

| 功能 | 后端状态 | 前端状态 | 缺口 |
|------|---------|---------|------|
| 水印 | `recording_manager.rs` 已支持 `textoverlay` | `useRecording.js` 有完整配置；`useGlobalRecording.js` 硬编码 `watermark: null` | 全局录制未传入水印配置 |
| RTMP 推流 | `recording_manager.rs` 有 `start_rtmp_streaming`，`gst_utils.rs` 有 `build_h264_rtmp_pipeline` | `useRecording.js` 有 `startRtmpStream`/`stopRtmpStream`；`TeacherWindow.vue` 的 `startLive`/`stopLive` 只打开设置对话框 | 直播按钮未真正触发推流/停止 |
| VR 录制 | `recording_manager.rs` 有 `start_vr_recording`，使用 `camera_source_pipeline` | `VrRecordingDialog.vue` 配置 UI 完整；`TeacherWindow.vue` 的 `handleVrStart` 只有 `console.log` + TODO | 对话框关闭后未调用 `startVrRecording` |

### AI/语音类

| 功能 | 现状 | 缺口 |
|------|------|------|
| 语音识别 (Whisper) | `offlineSpeechRecognition.js` 封装完整，但引用的 `@/workers/whisper-worker.js` 文件**不存在** | 需要新建 Worker |
| 实时字幕 | `subtitleService.js` 依赖浏览器 `webkitSpeechRecognition`，Chrome 外不可用；`TeacherWindow.vue` 的 `toggleVideoSubtitle` 被完全注释掉 | 需要接入 Whisper Worker 替代浏览器原生 API |
| 翻译 | 无实现 | 可在 Worker 中增加 `task: 'translate'` 或加载 `m2m100` 模型 |
| 后端字幕 | `video_subtitle.rs` 的 `recognize_video_audio` 被注释为"暂时跳过实际识别" | 可选补充 |

### 文档渲染类

| 功能 | 依赖状态 | 组件现状 | 缺口 |
|------|---------|---------|------|
| PDF | `pdfjs-dist@4.0.379` 已安装 | `PdfContent.vue` 有翻页/缩放 UI，`loadPdf` 中只有 4 页模拟数据；`RenderBox.js` 有 TODO | 集成 `pdfjs-dist` 真实加载与渲染 |
| Excel | `xlsx@0.18.5` 已安装 | `ExcelContent.vue` 有表格/工作表标签 UI，`loadExcel` 只有硬编码占位数据 | 使用 `xlsx` 解析真实文件 |
| Word | `mammoth@1.12.0`、`docx-preview@0.3.7` 已安装 | `WordContent.vue` 有翻页/缩放 UI，`loadWord` 只有模拟 HTML | 使用 `mammoth` 或 `docx-preview` 解析真实文件 |

## Proposed Changes

### 模块一：录制水印

**文件 1**：`f:\20260227\tauri-app\src\composables\useGlobalRecording.js`
- **What**：修改 `buildRecordingConfig`，增加 `watermarkConfig` 参数，根据传入的配置构造 `{ text, position, font_size, color }` 对象
- **Why**：当前硬编码 `watermark: null`，导致录制时水印完全丢失
- **How**：
  1. 将 `buildRecordingConfig(source, canvasSize = null)` 改为 `buildRecordingConfig(source, canvasSize = null, watermarkConfig = null)`
  2. 当 `watermarkConfig` 存在时，返回 `{ text: watermarkConfig.text, position: watermarkConfig.position, font_size: watermarkConfig.fontSize, color: watermarkConfig.color }`；否则 `null`
  3. 在 `startRecording` 中接收外部传入的 `options`，将 `options.watermark` 传给 `buildRecordingConfig`

**文件 2**：`f:\20260227\tauri-app\src\components\TeacherWindow.vue`
- **What**：调用 `useGlobalRecording().startRecording()` 时传入当前 `recordingConfig` 中的水印配置
- **Why**：将用户配置的水印参数传递到全局录制
- **How**：找到 `startRecording` 调用点，传入 `{ watermark: recordingConfig.enableWatermark ? { text: recordingConfig.watermarkText, position: recordingConfig.watermarkPosition, fontSize: recordingConfig.watermarkFontSize, color: recordingConfig.watermarkColor } : null }`

**文件 3**：`f:\20260227\tauri-app\src-tauri\src\recording_manager.rs`
- **What**：将前端传入的 CSS 颜色格式 `#RRGGBB` 转换为 GStreamer `textoverlay` 接受的 `0xRRGGBB` 格式
- **Why**：`textoverlay` 的 `color` 参数不接受 `#` 前缀
- **How**：在构造 `textoverlay` 前，检查 `color` 是否以 `#` 开头，若是则替换为 `0x`

### 模块二：RTMP 推流

**文件 1**：`f:\20260227\tauri-app\src\components\TeacherWindow.vue`
- **What**：重写 `startLive` 和 `stopLive`，真正触发 RTMP 推流/停止
- **Why**：当前只打开设置对话框，没有调用推流 API
- **How**：
  1. 从 `useRecording` 引入 `startRtmpStream`、`stopRtmpStream`、`rtmpStreamingState`
  2. `startLive`：若 `recordingConfig.enableRtmp` 为 true 且 `rtmpUrl` 非空，直接调用 `startRtmpStream(videoAreaElement, { rtmp_url: recordingConfig.rtmpUrl, stream_key: recordingConfig.streamKey, bitrate: recordingConfig.rtmpBitrate })`；否则打开设置对话框
  3. `stopLive`：调用 `stopRtmpStream()`，根据 `rtmpStreamingState.isStreaming` 更新 `isLive`
  4. 监听 `rtmpStreamingState` 变化，更新 UI 状态指示器

**文件 2**：`f:\20260227\tauri-app\src\composables\useRecording.js`
- **What**：确保 `startRtmpStream` 传递的配置符合后端 `RtmpStreamConfig` 契约
- **Why**：当前 `recordingConfig` 是扁平结构，后端需要嵌套对象
- **How**：在 `startRtmpStream` 中组装 `config`：
  ```js
  {
    output_format: 'mp4',
    encoder: recordingConfig.encoder,
    resolution: recordingConfig.resolution,
    frame_rate: recordingConfig.frameRate,
    rtmp_stream: {
      enabled: true,
      rtmp_url: recordingConfig.rtmpUrl,
      stream_key: recordingConfig.streamKey,
      bitrate: recordingConfig.rtmpBitrate
    }
  }
  ```

### 模块三：VR 录制

**文件 1**：`f:\20260227\tauri-app\src\components\TeacherWindow.vue`
- **What**：实现 `handleVrStart`，真正调用 `startVrRecording`
- **Why**：当前只有 `console.log` + TODO
- **How**：
  1. 引入 `useRecording` 的 `startVrRecording`、`stopVrRecording`、`vrRecordingState`
  2. `handleVrStart(config)`：调用 `startVrRecording(config.cameraDevice || 'default', config)`，成功后 `ElMessage.success('VR/360° 录制已启动')`，更新本地状态
  3. 确认 `handleVrStop` 已正确调用 `stopVrRecording()`

**文件 2**：`f:\20260227\tauri-app\src\components\teacher-window\dialogs\VrRecordingDialog.vue`
- **What**：增加摄像头设备选择下拉框
- **Why**：`startVrRecording` 需要 `cameraDevice` 参数
- **How**：在对话框中增加 `<el-select>`，调用 `navigator.mediaDevices.enumerateDevices()` 获取 `videoinput` 列表，将选中 `deviceId` 加入 `config` 对象

**文件 3**：`f:\20260227\tauri-app\src\composables\useRecording.js`
- **What**：确保 `startVrRecording` 传递的 `config` 包含后端期望的 `vr_config` 嵌套对象
- **Why**：后端 `VrConfig` 需要 `enabled`、`input_type`、`projection`、`fov`、`stereo_mode` 字段
- **How**：在调用 `tauriStartVr` 前，构造：
  ```js
  {
    output_format: 'mp4',
    resolution: config.resolution,
    frame_rate: config.frameRate,
    vr_config: {
      enabled: true,
      input_type: config.inputType,
      projection: config.projection,
      fov: config.fov,
      stereo_mode: config.stereoMode
    }
  }
  ```

### 模块四：字幕/语音识别/翻译

**文件 1（新建）**：`f:\20260227\tauri-app\src\workers\whisper-worker.js`
- **What**：创建离线语音识别 Web Worker，基于 `@xenova/transformers`
- **Why**：前端离线字幕的核心依赖，当前文件缺失
- **How**：
  1. `import { pipeline } from '@xenova/transformers'`
  2. 监听 `message` 事件，支持命令：`init`（加载模型）、`transcribe`（识别音频）、`set_language`（切换语言）、`translate`（翻译模式）
  3. `init`：调用 `pipeline('automatic-speech-recognition', 'Xenova/whisper-base', { quantized: false })`
  4. `transcribe`：接收 `Float32Array` + `sample_rate`，调用 `transcriber(audio, { return_timestamps: true, language: currentLang })`，回传 `segments`
  5. `translate`：在 transcribe 时增加 `task: 'translate'`，将非英语翻译为英语
  6. 通过 `postMessage` 回传 `ready`、`progress`、`result`、`error`、`end` 事件

**文件 2**：`f:\20260227\tauri-app\src\components\TeacherWindow.vue`
- **What**：取消注释 `toggleVideoSubtitle`，接入 `OfflineStreamRecognitionService`
- **Why**：当前方法被完全注释掉，未接入任何字幕服务
- **How**：
  1. 引入 `OfflineStreamRecognitionService`（从 `offlineSpeechRecognition.js`）
  2. `toggleVideoSubtitle`：
     - 若未运行：创建 `OfflineStreamRecognitionService` 实例，设置 `onResult` 回调将识别结果追加到 `videoSubtitleText`，调用 `startStream()` 开始识别麦克风
     - 若已运行：调用 `stopStream()` 并销毁实例
  3. 在视频区域底部增加半透明字幕显示条

**文件 3**：`f:\20260227\tauri-app\src\services\offlineSpeechRecognition.js`
- **What**：确保 `OfflineStreamRecognitionService` 正确引用新建的 `whisper-worker.js`
- **Why**：当前引用的 `@/workers/whisper-worker.js` 不存在
- **How**：确认 `new Worker(new URL('@/workers/whisper-worker.js', import.meta.url))` 的导入路径正确；若 Vite 的 Worker 导入方式有变，使用 `?worker` 语法

**文件 4（可选）**：`f:\20260227\tauri-app\src-tauri\src\video_subtitle.rs`
- **What**：完善 `recognize_video_audio`，从视频文件提取音频并送入 Whisper
- **Why**：后端批量生成字幕的能力当前被注释跳过
- **How**：使用 GStreamer 从视频文件提取音频为 WAV，调用 `whisper_wrapper.rs` 的识别器，生成 SRT 字幕文件

### 模块五：文档渲染（PDF / Excel / Word）

**文件 1**：`f:\20260227\tauri-app\src\components\teacher-window\canvas\contents\PdfContent.vue`
- **What**：集成 `pdfjs-dist` 真实加载 PDF
- **Why**：当前只有 4 页模拟数据
- **How**：
  1. `import * as pdfjsLib from 'pdfjs-dist'`
  2. 设置 `pdfjsLib.GlobalWorkerOptions.workerSrc = new URL('pdfjs-dist/build/pdf.worker.min.js', import.meta.url).href`
  3. `loadPdf`：调用 `pdfjsLib.getDocument(props.source.url).promise`
  4. 遍历所有页面，每页调用 `page.render({ canvasContext: ctx, viewport })`，将结果存储到 `pdfPages` 数组供模板使用

**文件 2**：`f:\20260227\tauri-app\src\components\teacher-window\canvas\contents\ExcelContent.vue`
- **What**：使用 `xlsx` 解析真实 Excel 文件
- **Why**：当前只有硬编码占位数据
- **How**：
  1. `import * as XLSX from 'xlsx'`
  2. `loadExcel`：通过 `fetch(props.source.url)` 获取文件为 ArrayBuffer
  3. `XLSX.read(arrayBuffer, { type: 'array' })` 解析工作簿
  4. 遍历 `workbook.SheetNames`，用 `XLSX.utils.sheet_to_json(sheet, { header: 1 })` 转为二维数组，赋值给 `sheets.value`

**文件 3**：`f:\20260227\tauri-app\src\components\teacher-window\canvas\contents\WordContent.vue`
- **What**：使用 `mammoth` 将 docx 转为 HTML
- **Why**：当前只有模拟 HTML 内容
- **How**：
  1. `import mammoth from 'mammoth'`
  2. `loadWord`：通过 `fetch(props.source.url)` 获取文件为 ArrayBuffer
  3. `mammoth.convertToHtml({ arrayBuffer })`，将结果 HTML 插入到 `v-html` 绑定的容器中
  4. 处理 mammoth 不支持的老格式 `.doc`：给出降级提示

**文件 4**：`f:\20260227\tauri-app\src\render\elements\RenderBox.js`
- **What**：在 `_loadPdfAsDocument` 中集成 `pdfjs-dist`
- **Why**：画布上直接渲染 PDF 作为信号源时当前是占位符
- **How**：
  1. 引入 `pdfjs-dist`
  2. 异步加载 PDF 并渲染第一页到 `this._documentCanvas`
  3. 若需要翻页，暴露 `nextPage`/`prevPage` 方法，页码变更后触发 `requestRedraw`

## Assumptions & Decisions

1. **后端 Rust 管道已就绪**：假设 `recording_manager.rs` 中的水印/RTMP/VR 管道实现正确且可运行，不需要修改 GStreamer 管道逻辑（仅需颜色格式转换）
2. **Whisper 模型下载**：`@xenova/transformers` 会自动从 HuggingFace 缓存模型，首次使用需下载约 150MB，不额外提供离线包
3. **文档文件路径**：假设文档源通过 `props.source.url` 提供可访问的 URL（本地文件通过 Tauri 的 `convertFileSrc` 转换）
4. **翻译仅支持非英语→英语**：使用 Whisper 内置的 `task: 'translate'`，不额外加载翻译模型
5. **高拍仪/采集卡排除**：用户明确不需要 Rust 后端硬件 API 开发
6. **Tauri 命令已注册**：假设 `start_rtmp_streaming`、`stop_rtmp_streaming`、`start_vr_recording` 等命令已在 `main.rs` 中注册

## Verification Steps

1. **水印**：全局录制开始后，检查输出视频中是否出现配置的文字水印，位置/颜色/字号正确
2. **RTMP 推流**：配置 RTMP URL 后点击直播按钮，检查 `rtmpStreamingState.isStreaming` 为 true，后端 GStreamer 进程正常，OBS/服务器能接收到推流
3. **VR 录制**：打开 VR 录制对话框，选择摄像头后点击开始，检查 `vrRecordingState.isRecording` 为 true，输出文件包含 VR 元数据
4. **字幕**：点击字幕按钮，麦克风输入语音，检查视频底部是否实时显示识别文本，中文识别准确
5. **翻译**：在 Worker 中设置 `task: 'translate'`，输入非英语语音，检查输出是否为英语
6. **PDF**：拖拽 PDF 到画布，检查是否显示真实 PDF 内容，翻页/缩放正常
7. **Excel**：拖拽 Excel 到画布，检查是否显示真实表格数据，工作表切换正常
8. **Word**：拖拽 Word 到画布，检查是否显示真实文档内容，翻页正常
