# Tauri 集成指南

## 项目结构

```
teacher-qa-assistant-tauri/
├── src-tauri/                    # Tauri 后端
│   ├── src/
│   │   └── main.rs              # Rust 主程序
│   ├── Cargo.toml               # Rust 依赖配置
│   ├── build.rs                 # 构建脚本
│   └── tauri.conf.json          # Tauri 配置
├── src/                         # 前端源代码
│   ├── index.js                 # 主入口
│   ├── qa-model-engine.js       # AI 推理引擎
│   ├── knowledge-base.js        # 本地知识库
│   ├── ui-manager.js            # UI 管理器
│   ├── voice-manager.js         # 语音管理器
│   └── model-manager.js         # 模型管理器
├── styles/
│   └── main.css                 # 样式文件
├── models/                      # 模型文件目录
│   └── qa-model/
│       └── .gitkeep
├── scripts/
│   └── download-model.js        # 模型下载脚本
├── index.html                   # HTML 入口
├── package.json                 # Node.js 配置
└── vite.config.js               # Vite 配置
```

## 快速开始

### 1. 安装依赖

```bash
# 安装 Node.js 依赖
npm install

# 安装 Rust（如果未安装）
# 访问 https://www.rust-lang.org/tools/install
```

### 2. 下载 AI 模型（可选）

```bash
# 下载轻量级中文模型
npm run download-model:0.5b

# 或下载中等模型
npm run download-model:1.5b
```

### 3. 运行开发模式

```bash
npm run dev
```

这将启动 Tauri 开发模式，自动打开桌面应用窗口。

### 4. 构建生产版本

```bash
npm run build
```

构建完成后，可执行文件位于 `src-tauri/target/release/bundle/` 目录。

## Tauri 特性

### 1. 文件系统访问

Tauri 提供了安全的文件系统 API：

```javascript
import { readTextFile, writeTextFile } from '@tauri-apps/api/fs';
import { appDataDir } from '@tauri-apps/api/path';

// 读取文件
const content = await readTextFile('path/to/file.txt');

// 写入文件
await writeTextFile('path/to/file.txt', 'content');

// 获取应用数据目录
const appDir = await appDataDir();
```

### 2. 模型存储

在 Tauri 中，模型文件可以存储在：

- **资源目录**：打包时包含的只读文件
- **应用数据目录**：用户可写的持久化存储

推荐方案：
```javascript
import { appDataDir, resourceDir } from '@tauri-apps/api/path';

// 获取模型路径
async function getModelPath() {
  const appDir = await appDataDir();
  return `${appDir}/models/qa-model/model.onnx`;
}
```

### 3. 模型下载

使用 Tauri 的 HTTP 客户端下载模型：

```javascript
import { fetch } from '@tauri-apps/api/http';

async function downloadModel(url, destPath) {
  const response = await fetch(url);
  // 保存到 destPath
}
```

### 4. 系统通知

```javascript
import { sendNotification } from '@tauri-apps/api/notification';

sendNotification({ title: '模型下载完成', body: 'AI 模型已就绪' });
```

## 与 Web 版本的区别

| 特性 | Web 版本 | Tauri 版本 |
|------|---------|-----------|
| 运行环境 | 浏览器 | 桌面应用 |
| 文件系统 | 受限 | 完整访问 |
| 模型存储 | 浏览器缓存 | 本地文件系统 |
| 语音识别 | Web Speech API | 系统 API |
| 打包大小 | 小 | 较大（含 WebView） |
| 离线能力 | 依赖浏览器 | 完全离线 |

## 模型管理

### 模型存储位置

```
# Windows
%APPDATA%/com.teacher.qa.assistant/models/qa-model/

# macOS
~/Library/Application Support/com.teacher.qa.assistant/models/qa-model/

# Linux
~/.local/share/com.teacher.qa.assistant/models/qa-model/
```

### 模型下载流程

1. 检查应用数据目录
2. 下载模型文件到该目录
3. 更新模型管理器状态
4. 重新加载模型

### 模型更新

```javascript
import { removeFile } from '@tauri-apps/api/fs';

async function updateModel() {
  // 删除旧模型
  await removeFile(modelPath);

  // 下载新模型
  await downloadModel(newModelUrl, modelPath);
}
```

## 构建配置

### tauri.conf.json 关键配置

```json
{
  "build": {
    "devPath": "../",
    "distDir": "../",
    "withGlobalTauri": true
  },
  "tauri": {
    "allowlist": {
      "fs": {
        "all": true,
        "scope": ["$APPDATA/**", "$RESOURCE/**"]
      }
    },
    "bundle": {
      "resources": [
        "../models/**"
      ]
    }
  }
}
```

### 资源打包

将模型文件打包到应用中：

```json
{
  "tauri": {
    "bundle": {
      "resources": [
        "models/**"
      ]
    }
  }
}
```

**注意**：模型文件较大（300MB-1.5GB），建议首次运行时下载，而不是打包到应用中。

## 开发调试

### 打开开发者工具

在开发模式下，按 `F12` 或右键点击"检查元素"打开开发者工具。

### 查看日志

```bash
# Windows
# 日志位于应用启动控制台

# macOS/Linux
# 查看系统日志
```

### 调试 Rust 代码

```bash
# 在 src-tauri 目录运行 Rust 测试
cd src-tauri
cargo test
```

## 发布流程

### 1. 准备发布

```bash
# 更新版本号
# 编辑 package.json 和 src-tauri/tauri.conf.json
```

### 2. 构建安装包

```bash
# Windows: 生成 .exe 和 .msi
npm run build

# macOS: 生成 .app 和 .dmg
npm run build

# Linux: 生成 .deb 和 .AppImage
npm run build
```

### 3. 签名（可选）

Windows 代码签名：
```json
{
  "tauri": {
    "bundle": {
      "windows": {
        "certificateThumbprint": "YOUR_THUMBPRINT"
      }
    }
  }
}
```

### 4. 分发

安装包位于：
```
src-tauri/target/release/bundle/
├── msi/          # Windows 安装包
├── nsis/         # Windows NSIS 安装包
├── dmg/          # macOS 安装包
└── deb/          # Linux deb 包
```

## 常见问题

### Q: 模型文件太大，如何优化？

A: 使用量化模型（INT4/FP16），或首次运行时下载。

### Q: 如何在 Tauri 中使用语音功能？

A: Tauri 使用系统 WebView，语音功能可能需要额外配置。

### Q: 应用启动慢怎么办？

A: 优化模型加载逻辑，使用懒加载。

### Q: 如何更新应用？

A: 使用 Tauri Updater 或手动下载新版本。

## 技术支持

- [Tauri 官方文档](https://tauri.app/v1/guides/)
- [Tauri GitHub](https://github.com/tauri-apps/tauri)
- [ONNX Runtime Web](https://onnxruntime.ai/docs/tutorials/web/)
