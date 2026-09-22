# 移动操控（安卓端）

类似「向日葵远程协助」的轻量远程控制：

- **教师端**（Tauri 桌面程序）右侧面板 → 「移动操控」→ 启动生成二维码
- **安卓端**（本工程）扫码连接教师端后：
  - 手机上实时查看**教师端桌面**
  - 用手指**反向操控教师端**（移动 / 左键 / 右键 / 滚轮 / 键盘）
  - 「**摄像直播**」把安卓摄像头画面、「**桌面投屏**」把安卓桌面画面（含系统声音）
    **直接全屏显示在教师端电脑上**，再次点击即退出

## 构建

需要：JDK 17（可用 Android Studio 自带 JBR）、Android SDK（platform 34+）。

```powershell
cd android-remote-control
$env:JAVA_HOME = 'F:\Android\Android Studio\jbr'
$env:ANDROID_HOME = 'C:\Users\15719\AppData\Local\Android\Sdk'
.\gradlew.bat assembleDebug --no-daemon
# 产物：app\build\outputs\apk\debug\app-debug.apk
```

`local.properties` 里的 `sdk.dir` 必须转义反斜杠（`C:\\Users\\...`），否则 AGP 报 `Invalid file path`。

## 使用流程

1. 教师端右侧面板 → **移动操控** → **启动服务**（默认端口 `19281`）。
2. 多网卡时在面板上选择合适的本机 IP，二维码会随之重建。
3. 安卓端打开 App → 相机扫码（或「手动连接」输入 `IP:端口` + 令牌）。
4. 连接后进入操控页（全屏沉浸，无底部快捷键栏与输入框，物理键盘按键仍会转发）：
   - 单指拖动 = 移动鼠标并按住左键；点按 = 左键；长按 = 右键；双指点按 = 右键
   - 双指上下滑动 = 滚轮
   - 右侧竖排三按钮：**摄像直播**（长按切换前后摄像头）、**桌面投屏**（需系统录屏授权，含系统声音，需麦克风/录音权限）、**断开**
   - 打开按钮 → 教师端电脑全屏显示对应画面；再次点击 → 退出全屏并停止回传

## 通信协议

WebSocket，`ws://<教师端IP>:19281`。

| 方向 | 类型 | 内容 |
| --- | --- | --- |
| 安卓 → 教师 | 文本（首帧鉴权） | `{"role":"controller","token":"...","name":"..."}` |
| 教师 → 安卓 | 文本 | `{"type":"welcome",...}` / `{"type":"pong"}` / `{"type":"error",...}` |
| 教师 → 安卓 | 二进制 | `0x00` + 教师端桌面 JPEG |
| 安卓 → 教师 | 文本 | `{"type":"input","events":[{kind:move/down/up/wheel/key/text,...}]}` |
| 安卓 → 教师 | 文本 | `{"type":"media","camera":bool,"screen":bool}` |
| 安卓 → 教师 | 二进制 | `0x01`+JPEG（摄像头） / `0x02`+JPEG（安卓桌面） |
| 安卓 → 教师 | 二进制 | `0x03`+4 字节小端采样率+PCM16 单声道（安卓系统声音） |
| 安卓 → 教师 | 文本 | `{"type":"ping"}`（20s 心跳） |

令牌在教师端面板上显示，可「刷新令牌」；令牌不匹配时服务端会回 `error` 并关闭连接。

## 防火墙 / 网络提示

- 教师端监听 `0.0.0.0:19281`（被占用时自动向后探测 8 个端口）。
- Windows 首次启动会弹出防火墙提示，请选择**允许**（专用网络）。
  若被拒绝，可手动放行：
  ```powershell
  New-NetFirewallRule -DisplayName "Training Mobile Control" -Direction Inbound -Protocol TCP -LocalPort 19281 -Action Allow
  ```
- 手机与教师端需在**同一局域网**（或路由可达）；部分访客网络开启了 AP 隔离时会阻断连接。
- 连不上时改用面板上的「手动连接」，先确认地址与端口。

## 工程结构

```
app/src/main/java/com/training/mobilecontrol/
├── MainActivity.kt       扫码 / 手动连接 / 连接上次
├── ControlActivity.kt    桌面画面 + 触摸/按键注入 + 回传开关
├── TeacherClient.kt      WebSocket 封装（鉴权、输入、媒体、心跳）
├── KeyMap.kt             Android keycode → Windows VK
├── Events.kt             输入事件 JSON 构造
├── CameraStreamer.kt     CameraX → JPEG → 0x01 帧
├── ProjectionService.kt  MediaProjection 前台服务 → JPEG → 0x02 帧
├── Session.kt            连接与回传开关的全局状态
└── YuvUtil.kt            YUV_420_888 → NV21 / 旋转 / JPEG / RGBA→Bitmap
```

对应教师端实现：`tauri-app/src-tauri/src/mobile_control.rs`，
前端面板：`tauri-app/src/components/teacher-window/panels/MobileControlPanel.vue`。
