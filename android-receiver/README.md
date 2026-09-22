# 实训教学接收端 - Android 版

## 概述

本项目是「实训教学实践系统」的安卓版本接收端，功能与桌面接收端（Tauri 2.11 + Vue 3）保持一致，通过 Capacitor 6.x 将 Vue 3 前端打包为 Android APK。

## 技术栈

- **前端**: Vue 3.3 (Composition API) + Pinia 2.1 + Vue Router 4.2 + Element Plus 2.4
- **打包**: Capacitor 6.x
- **播放器**: ExoPlayer (Media3) + MediaCodec 硬解
- **摄像头**: CameraX / Camera2
- **屏幕采集**: MediaProjection
- **音频采集**: AudioRecord
- **存储**: SharedPreferences
- **后台保活**: Foreground Service + 通知栏

## 目录结构

```
android-receiver/
├── package.json              # 前端依赖与构建脚本
├── capacitor.config.ts       # Capacitor 配置
├── vite.config.ts            # Vite 构建配置
├── index.html                # HTML 入口
├── src/                      # Vue 前端源码
│   ├── main.ts               # 入口
│   ├── App.vue
│   ├── router/               # 路由
│   ├── views/                # 视图（ReceiverView, ReceiverSettings）
│   ├── components/           # 组件（ForcedLivePlayer, FloatToolbar）
│   ├── composables/          # 组合式函数（useReceiverSignaling 等）
│   ├── stores/               # Pinia Store
│   ├── types/                # TypeScript 类型定义
│   ├── plugins/              # Capacitor 插件注册
│   └── styles/               # 全局样式
└── android/                  # Android 原生工程
    ├── app/
    │   ├── build.gradle       # Gradle 构建配置
    │   ├── proguard-rules.pro # ProGuard 规则
    │   └── src/main/
    │       ├── AndroidManifest.xml
    │       ├── java/com/training/teaching/receiver/
    │       │   ├── MainActivity.kt
    │       │   ├── ReceiverForegroundService.kt
    │       │   ├── BootCompletedReceiver.kt
    │       │   ├── Logger.kt
    │       │   ├── PerformanceOptimizer.kt
    │       │   ├── ScreenAdapter.kt
    │       │   ├── ExitConfirmDialog.kt
    │       │   ├── ToolbarView.kt
    │       │   ├── LifecycleHelper.kt
    │       │   ├── SpeechRecognizerService.kt
    │       │   ├── RecordingService.kt
    │       │   └── plugins/    # Capacitor 原生插件
    │       └── res/             # Android 资源
    ├── build.gradle
    ├── settings.gradle
    └── gradle.properties
```

## 构建与部署

### 环境要求

- Node.js 18+
- Android SDK (API 26-34)
- Android NDK (arm64-v8a, armeabi-v7a)
- JDK 17

### 构建步骤

```bash
# 1. 安装依赖
npm install

# 2. 同步 Capacitor
npx cap sync android

# 3. 构建 Debug APK
npm run build:android:debug

# 4. 构建 Release APK（需配置 keystore.properties）
npm run build:android
```

### 签名配置

在 `android/` 目录下创建 `keystore.properties`:

```properties
storeFile=your-keystore.jks
storePassword=your-store-password
keyAlias=your-key-alias
keyPassword=your-key-password
```

### 安装

```bash
adb install android/app/build/outputs/apk/release/app-release.apk
```

## 功能列表

与桌面接收端对齐的 17 项核心能力：

1. 全屏直播接收（ExoPlayer 硬解）
2. 多协议播放（FLV / WS-FLV / WebRTC / MJPEG / TCP）
3. 自动发现教师端（UDP 广播 + mDNS，10 秒超时回退）
4. 手动服务器配置
5. WebSocket 信令连接
6. 举手互动
7. 远程桌面 / 摄像头 / 音频开关
8. 全屏切换（沉浸式）
9. 自动重连（最多 10 次，5 秒间隔）
10. 电源管理（三级降级）
11. 标注模式（Canvas 绘制）
12. 工具栏控制
13. 配置持久化（SharedPreferences）
14. 系统通知（Foreground Service）
15. 开机自启动
16. 语音识别（可选）
17. 录制（可选）

## 与桌面端的兼容性

- 信令协议：13 种消息格式字节级一致
- 配置字段：11 个字段与桌面端 `receiver_commands.rs` 完全对应
- 能力上报：camera / remoteDesktop / audio / handRaise 四字段一致

## 版本

- v1.0.0 (2026-09-22): 初始版本，功能对齐桌面接收端
