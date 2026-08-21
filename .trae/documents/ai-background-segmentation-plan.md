# AI 抠像 + 虚拟背景功能完整化计划

## 概要

实现"不依赖蓝绿背景的AI抠像 + 虚拟背景替换（视频/图片/模糊/纯色）"功能，覆盖**本地摄像头**和**网络摄像头**（含MJPEG低延迟模式）。

核心后端（Rust + IS-Net + DirectML）和前端 `createSegmentedStreamWithBackground` 已实现，主要工作是**打通事件链路、补齐网络摄像头背景合成、统一MJPEG模式背景支持、启用完整的设置对话框**。

## 当前状态分析

### 已实现部分

| 模块 | 文件 | 状态 |
|---|---|---|
| Rust 推理后端 | [background_segmentation.rs](file:///f:/20260227/tauri-app/src-tauri/src/background_segmentation.rs) | ✅ IS-Net + DirectML，已修复 logits→sigmoid 问题 |
| 前端JS适配层 | [backgroundSegmentation.js](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentation.js) | ✅ Tauri/Web 自动路由 |
| 原生后端封装 | [backgroundSegmentationNative.js](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentationNative.js) | ✅ `createSegmentedStreamWithBackground` 已支持 image/video/blur/color/none |
| 本地摄像头集成 | [LocalCameraContent.vue](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/LocalCameraContent.vue) | ✅ AI模式已支持虚拟背景（`buildBackgroundConfig` + `createSegmentedStreamWithBackground`） |
| 完整设置对话框 | [VirtualBackgroundDialog.vue](file:///f:/20260227/tauri-app/src/components/teacher-window/dialogs/VirtualBackgroundDialog.vue) | ⚠️ 已存在但**未在 TeacherWindow.vue 中引入** |

### 关键缺口

1. **网络摄像头AI模式无背景合成**：[NetworkCameraContent.vue:590](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/NetworkCameraContent.vue#L590) 调用 `createSegmentedStream`（无背景），而非 `createSegmentedStreamWithBackground`
2. **MJPEG模式无背景合成**：[NetworkCameraContent.vue:654](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/NetworkCameraContent.vue#L654) 和 [VideoPreview.vue:810](file:///f:/20260227/tauri-app/src/components/VideoPreview.vue#L810) 的 `createSegmentedStreamFromImg` 仅输出透明alpha，无 `setBackground` 方法
3. **事件参数丢失**：三个组件（LocalCameraContent/NetworkCameraContent/VideoPreview）的 `aiKeyingToggleEvent` watcher 只透传 `{ fps }`，丢弃背景参数
4. **对话框未启用**：`VirtualBackgroundDialog.vue` 完整但未引入；当前 `ChromakeyDialog.vue` 在AI模式下不显示背景选择UI
5. **视频背景字段映射错误**：`VirtualBackgroundDialog` 对image和video都把路径放入 `background_image` 字段，但 `buildBackgroundConfig` 的video分支只查 `background_video`

## 实施变更

### 变更1：启用 VirtualBackgroundDialog 对话框

**文件**：[TeacherWindow.vue](file:///f:/20260227/tauri-app/src/components/TeacherWindow.vue)

**What**：
- 导入 `VirtualBackgroundDialog.vue`（已存在于 `./teacher-window/dialogs/`）
- 添加 `showVirtualBackgroundDialog` 响应式状态
- 在模板中注册对话框，监听 `@apply` 事件
- 工具栏 `chromakey` 命令改为打开 `VirtualBackgroundDialog`（或并存：保留 `ChromakeyDialog` 用于快速开关，新增 `virtualBackground` 命令打开完整对话框）
- `@apply` 事件处理：调用 `sourceStore.triggerAiKeyingToggle` 或 `triggerChromakeyToggle`（VirtualBackgroundDialog 已内置此逻辑，但事件仍需父组件接收以关闭对话框/记录配置）

**Why**：复用已有的完整UI，避免重复造轮子。该对话框已包含AI/绿幕模式切换、背景类型选择（none/blur/color/image/video）、模型下载、录制功能。

**How**：
```vue
<!-- 模板中添加 -->
<VirtualBackgroundDialog
  v-model="showVirtualBackgroundDialog"
  @apply="handleVirtualBackgroundApply"
/>

// script 中
import VirtualBackgroundDialog from './teacher-window/dialogs/VirtualBackgroundDialog.vue'
const showVirtualBackgroundDialog = ref(false)

const handleVirtualBackgroundApply = (config) => {
  // VirtualBackgroundDialog 内部已通过 sourceStore.triggerAiKeyingToggle/triggerChromakeyToggle 通知
  // 此处仅做日志记录和状态保存
  console.log('[TeacherWindow] 虚拟背景配置已应用:', config)
}
```

工具栏命令处理（[TeacherWindow.vue:1435](file:///f:/20260227/tauri-app/src/components/TeacherWindow.vue#L1435)）：
```javascript
} else if (command === 'chromakey') {
  showVirtualBackgroundDialog.value = true  // 改为打开 VirtualBackgroundDialog
}
```

### 变更2：修复 VirtualBackgroundDialog 视频背景字段映射

**文件**：[VirtualBackgroundDialog.vue:589-619](file:///f:/20260227/tauri-app/src/components/teacher-window/dialogs/VirtualBackgroundDialog.vue#L589)

**What**：`handleApply` 中对 video 类型显式设置 `background_video` 字段，并传递 `loop` 参数。

**Why**：当前对 image 和 video 都把路径放入 `background_image`，导致 `buildBackgroundConfig` 的 video 分支无法识别。

**How**：
```javascript
// handleApply 中的 triggerAiKeyingToggle 调用改为：
sourceStore.triggerAiKeyingToggle({
  enabled: true,
  model: config.keying.model,
  fps: config.keying.fps,
  background_type: config.background.type,
  background_image: config.background.type === 'image' ? config.background.src : '',
  background_video: config.background.type === 'video' ? config.background.src : '',
  background_loop: config.background.loop !== false,
  blur_intensity: config.background.blurIntensity,
  background_color: config.background.color,
})
```

对 `triggerChromakeyToggle` 做相同修复。

### 变更3：修复三个组件的 aiKeyingToggleEvent watcher

**文件**：
- [LocalCameraContent.vue:550-558](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/LocalCameraContent.vue#L550)
- [NetworkCameraContent.vue:741-749](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/NetworkCameraContent.vue#L741)
- [VideoPreview.vue:1089-1099](file:///f:/20260227/tauri-app/src/components/VideoPreview.vue#L1089)

**What**：将 `toggleSegmentation('ai', { fps: newEvent.fps })` 改为透传所有背景参数。

**Why**：当前只传 fps，背景配置完全丢失，导致即便对话框发送了背景参数也不会生效。

**How**（三个组件统一）：
```javascript
watch(() => sourceStore.aiKeyingToggleEvent, (newEvent) => {
  if (!newEvent || !newEvent.timestamp) return
  if (newEvent.enabled && (!enableSegmentation.value || segmentationMode.value !== 'ai')) {
    toggleSegmentation('ai', {
      fps: newEvent.fps,
      background_type: newEvent.background_type,
      background_image: newEvent.background_image,
      background_video: newEvent.background_video,
      background_loop: newEvent.background_loop,
      blur_intensity: newEvent.blur_intensity,
      background_color: newEvent.background_color,
    })
  } else if (!newEvent.enabled && segmentationMode.value === 'ai') {
    toggleSegmentation()
  }
}, { deep: true })
```

### 变更4：网络摄像头AI模式支持虚拟背景

**文件**：[NetworkCameraContent.vue:531-648](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/NetworkCameraContent.vue#L531)

**What**：
1. 在 `toggleSegmentation` 中添加 `buildBackgroundConfig` 辅助函数（参考 LocalCameraContent）
2. AI模式且 `bgConfig.type !== 'none'` 时，改用 `createSegmentedStreamWithBackground`
3. 添加 `virtualBackground` 响应式状态和 `switchBackground`/`clearBackground` 方法
4. MJPEG模式（`createSegmentedStreamFromImg`）改用新的 `createSegmentedStreamFromImgWithBackground`（见变更5）

**Why**：网络摄像头AI模式当前完全无背景合成能力。

**How**（关键代码结构）：
```javascript
const virtualBackground = ref(null)

const buildBackgroundConfig = (options) => {
  const bgType = options.background_type || 'none'
  if (bgType === 'none') return null
  switch (bgType) {
    case 'image': return options.background_image ? { type: 'image', src: options.background_image } : null
    case 'video': return options.background_video ? { type: 'video', src: options.background_video, loop: options.background_loop !== false } : null
    case 'blur': return { type: 'blur', blurIntensity: options.blur_intensity || 15 }
    case 'color': return { type: 'color', color: options.background_color || '#000000' }
    default: return null
  }
}

// 在 toggleSegmentation 的 AI 分支中：
if (mode === 'ai') {
  const bgConfig = buildBackgroundConfig(options)
  if (useLowLatencyMode.value) {
    mediaEl = lowLatencyPlayerRef.value?.getImgElement?.()
    if (!mediaEl) throw new Error('低延迟模式图像元素未就绪')
    // 使用新的支持背景的版本
    segmentationController = bgConfig
      ? createSegmentedStreamFromImgWithBackground(mediaEl, { fps: options.fps || 15, background: bgConfig, onProgress, onError })
      : createSegmentedStreamFromImg(mediaEl, { fps: options.fps || 15, onProgress, onError })
    virtualBackground.value = bgConfig
  } else {
    mediaEl = videoRef.value
    if (!mediaEl) throw new Error('视频元素未就绪')
    segmentationController = bgConfig
      ? createSegmentedStreamWithBackground(mediaEl, { fps: options.fps || 15, background: bgConfig, onProgress, onError })
      : createSegmentedStream(mediaEl, { fps: options.fps || 15, onProgress, onError })
    virtualBackground.value = bgConfig
  }
}
```

添加 `switchBackground` 和 `clearBackground` 方法（参考 LocalCameraContent:428-447），并通过 `defineExpose` 暴露。

监听 `virtualBackgroundEvent`（参考 VideoPreview.vue:1124-1132）实现动态背景切换。

### 变更5：新增 createSegmentedStreamFromImgWithBackground 工具函数

**文件**：[backgroundSegmentationNative.js](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentationNative.js)

**What**：新增 `createSegmentedStreamFromImgWithBackground(imgElement, options)` 函数，结构参考 `createSegmentedStreamWithBackground`（[L585-924](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentationNative.js#L585)），但输入源从 `<video>` 改为 `<img>`，并导出该函数。

同时在 `backgroundSegmentation.js` 的 `createNativeStreamWrapper` 之外添加适配的导出（类似 `createSegmentedStreamWithBackground` 的路由模式）。

**Why**：MJPEG低延迟模式下画面在 `<img>` 元素中，现有 `createSegmentedStreamWithBackground` 只接受 `<video>`。网络摄像头常用MJPEG模式，必须支持。

**How**（核心实现，参考 `createSegmentedStreamWithBackground` L585-924 的结构）：
```javascript
/**
 * 从 <img> 元素创建带虚拟背景的AI抠像流（用于 MJPEG 低延迟模式）
 * @param {HTMLImageElement} imgElement - 图像元素
 * @param {Object} options - { fps, background, onProgress, onError }
 * @returns {Object} - { start, stop, getStream, canvas, setBackground }
 */
export function createSegmentedStreamFromImgWithBackground(imgElement, options = {}) {
  const { fps = 15, skipFrames = 2, onProgress, onError } = options

  const canvas = document.createElement('canvas')
  const ctx = canvas.getContext('2d', { willReadFrequently: true })
  const bgCanvas = document.createElement('canvas')
  const bgCtx = bgCanvas.getContext('2d')

  // ... 复用 createSegmentedStreamWithBackground 的背景管理逻辑（setBackground/drawBackground） ...

  const start = async () => {
    if (isRunning) return
    isRunning = true
    await initSegmentationModel()

    const processFrame = async (timestamp) => {
      if (!isRunning || !imgElement || !imgElement.complete || imgElement.naturalWidth === 0) {
        if (isRunning) requestAnimationFrame(processFrame)
        return
      }
      if (timestamp - lastFrameTime < 1000 / fps) {
        if (isRunning) requestAnimationFrame(processFrame)
        return
      }
      lastFrameTime = timestamp

      // 尺寸更新
      const vw = imgElement.naturalWidth || imgElement.clientWidth || 640
      const vh = imgElement.naturalHeight || imgElement.clientHeight || 480
      if (vw !== cachedWidth || vh !== cachedHeight) {
        canvas.width = vw; canvas.height = vh
        bgCanvas.width = vw; bgCanvas.height = vh
        cachedWidth = vw; cachedHeight = vh
        cachedOutputData = ctx.createImageData(vw, vh)
      }

      // 绘制 img 到主canvas
      ctx.drawImage(imgElement, 0, 0, cachedWidth, cachedHeight)

      // 获取帧数据用于推理
      let rawFrameData = null
      if (skipCounter % (skipFrames + 1) === 0 && !isInferring) {
        rawFrameData = ctx.getImageData(0, 0, cachedWidth, cachedHeight)
      }

      // 使用 lastMaskCache 合成画面（人物像素用原始帧，背景像素用虚拟背景）
      if (lastMaskCache) {
        // ... 复用 createSegmentedStreamWithBackground L819-870 的合成逻辑 ...
      }

      if (rawFrameData && !isInferring) {
        isInferring = true
        segmentPerson(rawFrameData)
          .then(() => onProgress?.())
          .catch((e) => onError?.(e))
          .finally(() => { isInferring = false })
      }
      skipCounter++
      if (isRunning) requestAnimationFrame(processFrame)
    }
    requestAnimationFrame(processFrame)
  }

  // stop / getStream / setBackground / 返回对象
  return { start, stop, getStream, canvas, setBackground, get bgType() { return bgType } }
}
```

**关键差异**（与 `createSegmentedStreamWithBackground` 对比）：
- 输入：`HTMLImageElement` 而非 `HTMLVideoElement`
- `readyState` 检查改为 `imgElement.complete && imgElement.naturalWidth > 0`
- 帧率控制用 `requestAnimationFrame` + 时间戳（img元素无 `requestVideoFrameCallback`）
- `drawBackground` 中的 blur 模式：用 `imgElement` 替代 `sourceVideo` 作为模糊源

在 [backgroundSegmentation.js](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentation.js) 中添加导出包装：
```javascript
export function createSegmentedStreamFromImgWithBackground(imgElement, options = {}) {
  if (isTauriEnvironment()) {
    // 直接调用 native 模块的实现
    return getNativeBackend().then(native =>
      native.createSegmentedStreamFromImgWithBackground(imgElement, options)
    )
  }
  // Web环境回退到普通抠像
  return _createSegmentedStreamWeb(imgElement, options)
}
```

### 变更6：VideoPreview MJPEG模式支持虚拟背景

**文件**：[VideoPreview.vue:810-879, 983-991](file:///f:/20260227/tauri-app/src/components/VideoPreview.vue#L810)

**What**：
1. 删除 VideoPreview 内部重复的 `createSegmentedStreamFromImg` 函数（L810-879），改用从 `backgroundSegmentation.js` 导入
2. MJPEG模式且有 `bgConfig` 时，调用 `createSegmentedStreamFromImgWithBackground`

**Why**：消除代码重复，统一MJPEG抠像逻辑，并支持背景。

**How**：
```javascript
// 导入
import {
  createSegmentedStreamFromImgWithBackground,
  // ...其他现有导入
} from '@/utils/backgroundSegmentation'

// toggleSegmentation 中的 MJPEG 分支：
if (isMjpegMode && imgElement) {
  const bgConfig = buildBackgroundConfig(options)
  if (bgConfig && bgConfig.type !== 'none') {
    segmentationController = createSegmentedStreamFromImgWithBackground(imgElement, {
      fps: options.fps || 15,
      background: bgConfig,
      onProgress: () => {},
      onError: (err) => console.error('[VideoPreview] MJPEG抠像+背景错误:', err)
    })
    virtualBackground.value = bgConfig
  } else {
    segmentationController = createSegmentedStreamFromImg(imgElement, {
      fps: options.fps || 15,
      onProgress: () => {},
      onError: (err) => console.error('[VideoPreview] MJPEG抠像错误:', err)
    })
  }
}
```

同时把 VideoPreview 内部的 `createSegmentedStreamFromImg` 函数（L810-879）替换为从 `backgroundSegmentation.js` 导入（参考 NetworkCameraContent.vue:112 的导入方式）。

## 前置条件

- ✅ Rust后端 logits→sigmoid 修复已完成（上一轮对话），需要 **重新编译 Tauri 应用** 后测试
- ✅ IS-Net 模型文件 `isnet_rmbg.onnx` 已存在于 [tauri-app/models/](file:///f:/20260227/tauri-app/models/)

## 验证步骤

### 1. 本地摄像头AI抠像+虚拟背景
1. 启动Tauri应用，拖入本地摄像头源到画布
2. 打开 VirtualBackgroundDialog，选择"AI人像分割"
3. 背景类型分别测试：无背景/模糊/纯色/图片/视频
4. 验证：人物保留、背景被替换、无绿幕依赖
5. 查看Rust控制台日志：应显示 `输出形状: [1, 1, 1024, 1024]... 类型: logits → 应用 sigmoid`，min为负、max大于1

### 2. 网络摄像头AI抠像+虚拟背景（标准video模式）
1. 拖入网络摄像头源（RTSP/FLV），等待视频播放
2. 打开 VirtualBackgroundDialog，配置AI+背景
3. 验证：背景替换生效（之前不生效）

### 3. 网络摄像头MJPEG低延迟模式AI抠像+虚拟背景
1. 网络摄像头切换到⚡低延迟模式
2. 打开 VirtualBackgroundDialog，配置AI+背景
3. 验证：MJPEG模式下背景替换生效（之前不支持）

### 4. 动态切换背景
1. 抠像开启后，再次打开对话框切换背景类型
2. 验证：通过 `setBackground` 动态切换，无需重启抠像

### 5. 预览区域（SourcePreviewBar）
1. 拖入摄像头源后，预览区域也应支持抠像
2. 验证 VideoPreview 路径的AI抠像+背景功能

### 6. 回归测试
1. 绿幕抠像模式仍正常工作
2. 关闭抠像后画面恢复正常
3. 模型加载/释放无内存泄漏

## 假设与决策

1. **对话框选择**：启用 `VirtualBackgroundDialog.vue`，替换 `ChromakeyDialog` 的入口（工具栏 `chromakey` 命令改为打开 VirtualBackgroundDialog）。`ChromakeyDialog` 文件保留不删除，仅是不再从工具栏入口触发。
2. **MJPEG背景支持**：新增 `createSegmentedStreamFromImgWithBackground`，与 `createSegmentedStreamWithBackground` 结构一致，但接受 `<img>` 元素。
3. **不修改Rust后端**：背景合成在前端Canvas完成，Rust仅返回mask。性能足够（GPU推理+Canvas合成）。
4. **不修改 onnxruntime-web Web回退路径**：仅增强Tauri原生路径，Web环境保持现有透明抠像（无虚拟背景）。
5. **录制功能**：VirtualBackgroundDialog 已内置录制UI，本次不改动录制逻辑，仅确保抠像canvas可用于录制。
6. **`skipFrames` 默认值**：保持现有的2帧跳帧，平衡性能与流畅度。
7. **字段命名兼容**：`buildBackgroundConfig` 同时检查 `background_video` 和 `background_image`（video类型），以兼容旧调用方。

## 文件变更清单

| 文件 | 变更类型 | 说明 |
|---|---|---|
| [TeacherWindow.vue](file:///f:/20260227/tauri-app/src/components/TeacherWindow.vue) | 修改 | 引入VirtualBackgroundDialog，工具栏命令改路由 |
| [VirtualBackgroundDialog.vue](file:///f:/20260227/tauri-app/src/components/teacher-window/dialogs/VirtualBackgroundDialog.vue) | 修改 | 修复handleApply中video背景字段映射 |
| [LocalCameraContent.vue](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/LocalCameraContent.vue) | 修改 | 修复aiKeyingToggleEvent watcher透传背景参数 |
| [NetworkCameraContent.vue](file:///f:/20260227/tauri-app/src/components/teacher-window/canvas/contents/NetworkCameraContent.vue) | 修改 | 添加buildBackgroundConfig、AI模式背景合成、MJPEG背景支持、virtualBackground状态、switchBackground方法、virtualBackgroundEvent监听 |
| [VideoPreview.vue](file:///f:/20260227/tauri-app/src/components/VideoPreview.vue) | 修改 | 修复aiKeyingToggleEvent watcher、MJPEG模式背景支持、删除重复的createSegmentedStreamFromImg改用导入 |
| [backgroundSegmentationNative.js](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentationNative.js) | 修改 | 新增createSegmentedStreamFromImgWithBackground函数并导出 |
| [backgroundSegmentation.js](file:///f:/20260227/tauri-app/src/utils/backgroundSegmentation.js) | 修改 | 添加createSegmentedStreamFromImgWithBackground导出路由 |

## 风险与回退

- **风险**：MJPEG模式 `requestAnimationFrame` 帧率可能与 `<img>` 的 `onload` 事件不同步，导致处理过期帧。**缓解**：用 `imgElement.complete && naturalWidth > 0` 守卫，并在内部维护 `lastFrameTime` 节流。
- **风险**：VirtualBackgroundDialog 的录制功能可能与现有 LocalCameraContent 的录制按钮冲突。**缓解**：本次不改录制逻辑，仅确保抠像canvas可用；如有冲突用户可禁用其中一个。
- **回退**：所有变更为前端JS/Vue层，不涉及Rust重编译（除已完成的sigmoid修复）。如出问题可单独回退前端文件。
