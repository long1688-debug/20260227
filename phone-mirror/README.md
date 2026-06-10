# 手机投屏工具 PhoneMirror

将手机摄像头和屏幕实时投屏到 Windows 电脑，支持 Android 和 iOS 设备。

## 功能

| 功能 | Android | iOS |
|------|---------|-----|
| 屏幕镜像 (USB) | scrcpy | - |
| 屏幕镜像 (WiFi) | scrcpy + ADB WiFi | AirPlay (UxPlay) |
| 摄像头投屏 | scrcpy camera 模式 | IP 摄像头 App + ffplay |

## 快速开始

### 1. 启动程序

```bash
python main.py
```

### 2. 安装依赖工具

首次使用时，切换到「工具管理」选项卡，点击对应工具的「下载安装」按钮：

- **scrcpy** — Android 投屏核心（必须）
- **adb** — Android 调试桥（必须，scrcpy 依赖）
- **uxplay** — iOS AirPlay 接收端（iOS 屏幕镜像需要）
- **ffmpeg** — 含 ffplay 播放器（iOS 摄像头需要）

也可以自行下载放到 `tools/` 目录。

### 3. Android 投屏

#### 屏幕镜像 (USB)
1. 手机开启「开发者选项」和「USB 调试」
2. USB 连接手机到电脑
3. 在 Android 选项卡中选中设备，点击「开始屏幕投屏」

#### 屏幕镜像 (WiFi)
1. 先 USB 连接手机
2. 选中设备后点击「切换 WiFi 模式」
3. 等待 WiFi 连接建立成功
4. 拔掉 USB 线，点击「开始屏幕投屏」

#### 摄像头投屏
1. 连接手机（USB 或 WiFi 均可）
2. 选择摄像头（后置/前置）和分辨率
3. 点击「开始摄像头投屏」

### 4. iOS 投屏

#### 屏幕镜像 (AirPlay)
1. 确保 iPhone 和电脑在同一 WiFi
2. 在 iOS 选项卡点击「启动 AirPlay 接收」
3. 在 iPhone 上：控制中心 → 屏幕镜像 → 选择「PhoneMirror」

#### 摄像头投屏
1. 在 iPhone 上安装 IP 摄像头 App（如 iCam、EpocCam）
2. 启动 App，获取视频流地址（如 `http://192.168.1.100:8080/video`）
3. 填入地址后点击「开始播放」

## Android 手机设置

1. 进入「设置」→「关于手机」→ 连续点击「版本号」7 次开启开发者选项
2. 进入「设置」→「系统」→「开发者选项」→ 开启「USB 调试」
3. 首次连接时手机上会弹出授权提示，点击「允许」

## 项目结构

```
phone-mirror/
├── main.py               # 主界面 (tkinter)
├── device_manager.py     # Android 设备管理 (ADB)
├── mirror_controller.py  # 投屏会话控制
├── dependency_manager.py # 工具依赖管理
├── tools/                # 外部工具目录 (scrcpy, adb 等)
└── README.md
```

## 技术栈

- **GUI**: tkinter (Python 内置)
- **Android 投屏**: [scrcpy](https://github.com/Genymobile/scrcpy) v2.7
- **iOS 屏幕镜像**: [UxPlay](https://github.com/antimof/UxPlay) (AirPlay 协议)
- **iOS 摄像头**: ffplay / VLC (HTTP 视频流)
- **设备通信**: ADB (Android Debug Bridge)
