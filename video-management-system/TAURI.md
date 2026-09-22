# 视频管理系统 - Tauri 桌面应用

## 概述
全媒体视频管理系统现已支持 Tauri 桌面应用模式，可以打包成独立的 `.exe` 安装程序。

## 目录结构
```
video-management-system/
├── client/                 # 前端 Vue 应用
│   ├── src-tauri/         # Tauri 配置和 Rust 代码
│   │   ├── src/
│   │   │   └── main.rs    # Rust 入口
│   │   ├── capabilities/  # 权限配置
│   │   ├── icons/         # 应用图标
│   │   ├── Cargo.toml     # Rust 依赖
│   │   ├── build.rs       # 构建脚本
│   │   └── tauri.conf.json # Tauri 配置
│   └── package.json
└── server/                 # 后端 Express 服务
```

## 开发模式

### 方式 1：独立启动视频管理系统
```bash
cd video-management-system/client
npm run tauri:dev:with-server
```
这会同时启动：
- 后端服务器 (port 3001)
- Tauri 开发模式

### 方式 2：通过主开发脚本启动
```bash
cd tauri-app
npm run tauri:dev:with-server
```
在交互式菜单中选择 `6. 视频管理系统 (VideoMgmt)`

## 构建 exe 安装包

### 构建 Windows 安装包
```bash
cd video-management-system/client
npm run tauri:build
```
或
```bash
npm run build:exe
```

### 构建产物位置
```
video-management-system/client/src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/
├── 全媒体视频管理系统_1.0.0_x64-setup.exe    # NSIS 安装程序
```

## 端口配置
- 后端服务器：3001
- 前端 Vite：5174
- Tauri dev URL：http://localhost:5174

## 注意事项
1. 首次构建需要较长时间（10-30 分钟），因为需要编译 Rust 依赖
2. 确保已安装 Rust 工具链和 Windows MSVC 构建工具
3. 构建产物在 `src-tauri/target` 目录下
