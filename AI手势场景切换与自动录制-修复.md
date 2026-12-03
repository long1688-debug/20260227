# AI手势场景切换与自动录制修复

## 任务要求

### 用户原始 QUERY
> 没有实现以下功能////////打开 AI手势弹窗 → 开「AI手势场景切换」→ 应看到摄像头画面
> 开「AI手势感知自动录制」→ 手入镜，提示"检测到手部，自动开始录制"
> 手移开 3 秒 → "已自动暂停"
> 手回来 → "自动恢复录制"
> 持续离开 60 秒 → "长时间无有效动作，已自动停止录制并保存"

### 明确调整
无

### 需求清单
- r1（must, content_quality）：打开 AI 手势弹窗，开启「AI手势场景切换」后能看到摄像头预览画面（摄像头成功打开、video 有画面）。
- r2（must, content_quality）：开启「AI手势感知自动录制」且手入镜时，出现提示"检测到手部，自动开始录制"并实际启动录制。
- r3（must, content_quality）：手移开约 3 秒后出现提示"已自动暂停"。
- r4（must, content_quality）：手重新入镜后出现"自动恢复录制"提示并恢复录制。
- r5（must, content_quality）：持续离开约 60 秒后出现"长时间无有效动作，已自动停止录制并保存"提示并停止、保存录制文件。
- r6（must, delivery）：上述链路在 Tauri 教师端项目中可运行（构建通过、可实际验收）。

## 环境理解
- 项目：`F:\20260227\tauri-app`（Tauri + Rust + Vue3，教师端 `TeacherWindow`）。
- 实际弹窗组件：`src/components/teacher-window/dialogs/AiGestureDialog.vue`，由 `SidePanel.vue:285` 挂载、`SidePanel.vue:576` 打开。
- `src/components/teacher-window/panels/AiGesturePanel.vue` 全仓库无任何 import/挂载点（仅 TeacherWindow 注释提及），确认为死代码，本次不改动。
- 录制事件链：弹窗 `emitRecordCommand` 派发 `voice-start-recording` / `voice-pause-recording` / `voice-stop-recording`（detail.source='ai-gesture'）→ `TeacherWindow.vue:6019-6032` 转成 `handleStart/Pause/StopAllCanvasRecording('gesture')` → `useGlobalRecording.startRecording({source:'gesture'})`。
- 状态回读：`useGlobalRecording.js` 的 `broadcastState()` 写入 `window.__canvasRecordingState` 并派发 `canvas-recording-state`，弹窗 `handleCanvasRecordingState` 接管/同步状态机。
- MediaPipe Hands 资源：`public/mediapipe/hands/*`、`public/mediapipe/camera_utils.js`、`drawing_utils.js` 均存在；dev 有 `serve-mediapipe` 中间件，build 复制 MediaPipe 文件到 dist。

## 规划及进度

### 当前计划
- [x] 通读 `AiGestureDialog.vue` 的模板与脚本，定位场景切换、自动录制的实际实现与断点
- [x] 与 r1–r5 逐条比对，确认哪些链路缺失或失效
- [x] 修复缺陷并保持既有交互（重复开关区块等 UI 问题顺带整理）
- [x] 构建/静态验证并给出可执行的验收步骤

### 未解决项与下一步
- 需要在真实 Tauri 窗口按下方步骤人工验收；摄像头权限需在系统/WebView2 弹窗中允许。

## 关键证据及证据分析
- `AiGestureDialog.vue` 已包含全部提示语：`检测到手部，自动开始录制`、`手部回到画面，自动恢复录制`、`手部离开画面，已自动暂停录制`、`长时间无有效动作，已自动停止录制并保存`。
- 原模板有两段「AI手势感知自动录制」开关区块（第 54-74 行与第 195-260 行）重复渲染，已删除顶部重复块，保留含参数与归属提示的 `auto-record-section`。
- 状态机本身已完整实现，真正导致「看不到画面/录制不触发」的是三个运行时缺陷：
  1. `pickCameraDeviceId` 在 WebView2 下设备 label 为空时会选到"实训教学系统/VCAM"等无画面虚拟摄像头，`getUserMedia` 虽成功但 `videoWidth` 恒为 0，上层抛错后 `isSceneSwitchEnabled` 被复位、`v-show` 隐藏预览 → 表现为"看不到摄像头画面"。
  2. `setInterval(200ms)` 直接并发调用 MediaPipe `send()`，前一帧未处理完又发下一帧，回调丢失 → `onHandResults` 不触发 → 自动录制状态机收不到手部事件。
  3. `lastHandResultAt` 在重新开始检测时未重置，旧时间戳会被兜底定时器当成"结果过期"，刚入镜的手被误判为离开。

## 已实施的修复（均在 `dialogs/AiGestureDialog.vue`）
1. **摄像头打开鲁棒化**
   - 删除 `pickCameraDeviceId`，改为 `pickCameraCandidates()`：候选顺序为「系统默认('') → 弹窗选中摄像头 → 枚举到的物理摄像头」，虚拟摄像头排到最后。
   - 新增 `waitForVideoFrame()`：逐个候选设备校验是否真的输出首帧（videoWidth>0），无画面则停止该流并尝试下一个设备。
   - `openLocalCamera()` 遍历候选，任一设备成功即返回；全部失败才抛错并显示 `handDetectorError`。
2. **检测循环防并发**
   - 新增 `sendingFrame` 守卫，`performGestureDetection()` 在上一次 `send()` 未完成时跳过本次；并校验 `readyState/videoWidth` 后才送帧。
3. **检测启动状态重置**
   - `startGestureDetection()` 中重置 `lastHandResultAt / lastHandPresent / lastHandPresentAt / sendingFrame`，避免历史状态污染。
4. **兜底判定放宽**
   - 定时器"结果过期"阈值由 2s 改为 5s，避免 MediaPipe 处理较慢时误判手已离开。
5. **UI 去重**
   - 删除顶部重复的「AI手势感知自动录制」开关块。

## 验收步骤（Tauri 教师端）
1. 启动教师端，点击右侧面板「AI手势」打开弹窗（弹窗为全屏）。
2. 打开「AI手势场景切换」开关 → 等待约 1-3 秒 → 预览区应出现本地摄像头实时画面（镜像）。若失败，顶部会显示红色 `gesture-error-tip` 说明原因（如权限拒绝/设备占用）。
3. 打开「AI手势感知自动录制」开关 → 状态徽章显示"等待手部出现"。
4. 将手伸入摄像头画面 → 出现 `检测到手部，自动开始录制` 提示，徽章变"自动录制中"，工具栏录制计时开始。
5. 手移出画面 → 约 3 秒后出现 `手部离开画面，已自动暂停录制`（含"已自动暂停"），徽章变"已自动暂停"。
6. 手再次入镜 → 出现 `手部回到画面，自动恢复录制`（含"自动恢复录制"），恢复录制。
7. 手持续离开约 60 秒 → 出现 `长时间无有效动作，已自动停止录制并保存`，录制文件保存到录制管理。

## 构建与验证结果
- `node -e ... @vue/compiler-sfc parse+compileScript+compileTemplate` 通过。
- `npm run build`（vite build）成功，输出 `dist/teacher/assets/main-BoeIhT10.js`；`dist/teacher/mediapipe/` 含 hands/camera_utils.js/drawing_utils.js 等资源；产物中可检索到 `检测到手部` 等提示语。

## 工具使用与问题反馈
- `read` 对 1700+ 行大文件返回被截断，需分段读取。
- PowerShell 下 `&&` 不可用，改用 `;` 分隔命令。

## 中间产物与文档
- 本文件：状态与证据记录。
- 修改源码：`tauri-app/src/components/teacher-window/dialogs/AiGestureDialog.vue`
- 构建产物：`tauri-app/dist/teacher/`
