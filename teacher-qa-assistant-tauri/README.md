# 教师端离线问答小助手 - Tauri 桌面应用

基于 Tauri 框架的原生桌面应用，支持离线 AI 问答和语音交互。

## ✨ 特性

- ✅ **完全离线运行** - 无需网络连接，所有推理在本地完成
- ✅ **AI 模型推理** - 基于 ONNX Runtime 的本地 AI 推理
- ✅ **语音交互** - 支持语音输入和语音朗读
- ✅ **本地知识库** - 内置教学领域问答对
- ✅ **原生桌面体验** - 基于 Tauri 框架，性能优异
- ✅ **跨平台支持** - Windows / macOS / Linux

## 🚀 快速开始

### 1. 安装依赖

```bash
npm install
```

### 2. 下载 AI 模型（可选但推荐）

```bash
# 下载轻量级中文模型（300MB，推荐）
npm run download-model:0.5b

# 或下载中等模型（900MB）
npm run download-model:1.5b
```

### 3. 运行开发模式

```bash
npm run dev
```

### 4. 构建生产版本

```bash
npm run build
```

构建完成后，安装包位于 `src-tauri/target/release/bundle/` 目录。

## 📦 可用命令

```bash
# 开发
npm run dev              # 启动 Tauri 开发模式

# 构建
npm run build            # 构建生产版本

# 模型下载
npm run download-model:0.5b    # 下载 0.5B 模型
npm run download-model:1.5b    # 下载 1.5B 模型
npm run download-model <id>    # 下载指定模型
```

## 🏗️ 项目结构

```
teacher-qa-assistant-tauri/
├── src-tauri/                    # Tauri 后端（Rust）
│   ├── src/main.rs              # Rust 主程序
│   ├── Cargo.toml               # Rust 依赖
│   └── tauri.conf.json          # Tauri 配置
├── src/                         # 前端源代码
│   ├── index.js                 # 主入口
│   ├── qa-model-engine.js       # AI 推理引擎
│   ├── knowledge-base.js        # 本地知识库
│   ├── ui-manager.js            # UI 管理器
│   ├── voice-manager.js         # 语音管理器
│   └── model-manager.js         # 模型管理器
├── styles/main.css              # 样式文件
├── models/qa-model/             # 模型文件目录
├── index.html                   # HTML 入口
└── package.json                 # 项目配置
```

## 🤖 AI 模型

### 推荐模型

| 模型 | 大小 | 质量 | 命令 |
|------|------|------|------|
| Qwen2.5-0.5B | 300MB | 中等 | `npm run download-model:0.5b` |
| Qwen2.5-1.5B | 900MB | 良好 | `npm run download-model:1.5b` |
| Phi-3-Mini | 1.5GB | 优秀 | 手动下载 |

### 模型存储位置

```
# Windows
%APPDATA%/com.teacher.qa.assistant/models/qa-model/

# macOS
~/Library/Application Support/com.teacher.qa.assistant/models/qa-model/

# Linux
~/.local/share/com.teacher.qa.assistant/models/qa-model/
```

## 🎯 使用指南

### 基本使用

1. 启动应用后，点击右下角的"问答小助手"按钮
2. 在输入框中输入问题，点击"发送"或按 Enter 键
3. 等待 AI 回答

### 语音功能

- 🎤 **语音输入** - 点击麦克风按钮，说话即可输入问题
- 🔊 **语音朗读** - 启用自动朗读后，AI 会朗读每个回答
- ⏹️ **停止朗读** - 点击"停止"按钮可中断朗读

### 快捷键

- `Enter` - 发送问题
- `Shift + Enter` - 换行

## 📚 文档

- [TAURI_GUIDE.md](TAURI_GUIDE.md) - Tauri 集成详细指南
- [MODEL_GUIDE.md](MODEL_GUIDE.md) - 模型使用指南（来自 Web 版本）
- [VOICE_GUIDE.md](VOICE_GUIDE.md) - 语音功能指南（来自 Web 版本）

## 🔧 技术栈

- **Tauri** - 桌面应用框架
- **Rust** - 后端语言
- **ONNX Runtime Web** - AI 推理引擎
- **Web Speech API** - 语音交互
- **Vite** - 构建工具

## 📊 性能指标

| 模型 | 推理速度 | 内存占用 | 磁盘空间 |
|------|---------|---------|---------|
| 0.5B | 1-2 秒 | 1-2GB | 300MB |
| 1.5B | 3-5 秒 | 2-4GB | 900MB |

## 🐛 故障排除

### 问题 1：应用无法启动

**解决方案**：
```bash
# 清理缓存
rm -rf src-tauri/target

# 重新构建
npm run build
```

### 问题 2：模型加载失败

**解决方案**：
1. 检查模型文件是否存在
2. 重新下载模型
3. 查看控制台错误信息

### 问题 3：语音功能不可用

**解决方案**：
1. 检查系统麦克风权限
2. 检查系统语音功能设置
3. 查看浏览器控制台错误

## 📝 开发指南

### 调试模式

```bash
# 启动开发模式（带开发者工具）
npm run dev
```

按 `F12` 打开开发者工具。

### 修改 Rust 代码

编辑 `src-tauri/src/main.rs` 后，应用会自动重启。

### 修改前端代码

编辑 `src/` 或 `styles/` 目录下的文件后，应用会自动热重载。

## 🎓 自定义知识库

编辑 `src/knowledge-base.js` 文件，添加自定义问答对：

```javascript
this.qaPairs = new Map([
  ['你的问题', '你的答案'],
  // 添加更多问答对...
]);
```

## 📄 许可证

MIT License

## 🤝 贡献

欢迎提交 Issue 和 Pull Request！

## 📞 联系方式

如有问题，请提交 Issue 或联系开发者。
