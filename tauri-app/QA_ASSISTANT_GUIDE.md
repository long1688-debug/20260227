# 问答助手使用指南

## 功能概述

问答助手已集成到教师端主界面，提供 AI 驱动的教学问答功能。问答引擎由本地 Ollama sidecar 提供大模型推理（HTTP 流式输出），无需联网。

## 使用方式

### 1. 打开问答助手

1. 启动教师端应用
2. 在右侧边栏找到 **🔍 问答助手** 按钮
3. 点击打开问答面板

### 2. 功能特性

- ✅ **快捷问题**：预设教学相关常见问题
- ✅ **自由提问**：输入任何教学相关问题
- ✅ **本地知识库**：内置 8 个教学问答对（兜底）
- ✅ **AI 模型支持**：本地 Ollama 大模型流式推理（可选）
- ✅ **对话历史**：保存当前会话的所有问答

### 3. 当前模式

#### Ollama 模型模式（默认，需已拉取模型）

应用启动后自动拉起 `src-tauri/bin/ollama.exe`（port 11434，若已存在 Ollama 服务则复用），
并通过 `/api/tags` 自动选择模型（优先 `qwen` 系列）。模型未就绪时面板会提示：

```
Ollama 中暂无模型，请先在终端执行: ollama pull qwen2.5:7b
```

#### 本地知识库模式（兜底）

Ollama 不可用时，自动回退到内置知识库回答预设问题。

**支持的问答示例：**
- 如何提高学生课堂参与度？
- 什么是形成性评价？
- 如何设计有效的课堂提问？
- 有哪些好的课堂管理技巧？
- 如何激发学生学习兴趣？
- 什么是差异化教学？
- 如何进行有效的课堂评价？
- 如何培养学生的批判性思维？

### 4. 部署 AI 模型（可选）

安装 Ollama 并拉取模型后即可获得更强的推理能力：

```bash
# 安装模型（需本机可访问 ollama，离线环境见 src-tauri/bin/README.md）
ollama pull qwen2.5:7b
```

模型体积较大（7B 约 4.7GB），可按需选择更小型号（如 `qwen2.5:3b` / `qwen2.5:0.5b`）。

## 技术架构

### 文件结构

```
tauri-app/
├── src/
│   ├── components/
│   │   └── teacher-window/
│   │       ├── SidePanel.vue          # 侧边栏（包含问答助手入口）
│   │       └── panels/
│   │           └── QaAssistantPanel.vue  # 问答助手面板
│   └── composables/
│       └── useQaEngine.js              # 问答推理引擎（调用 Tauri 命令）
├── src-tauri/
│   ├── src/
│   │   ├── qa_model.rs                 # QA 引擎状态与 6 个 Tauri 命令
│   │   ├── ollama.rs                   # Ollama sidecar 进程生命周期管理
│   │   └── ollama_client.rs            # /api/tags、/api/chat NDJSON 流式客户端
│   └── bin/
│       ├── ollama.exe                  # Ollama 运行时（含 CPU runner）
│       └── README.md                   # 二进制来源/升级/离线模型分发说明
```

### 核心组件

1. **QaAssistantPanel.vue** - 用户界面组件
   - 欢迎界面
   - 对话列表
   - 输入框
   - 状态指示（模型就绪/流式输出中）

2. **useQaEngine.js** - 推理引擎
   - 通过 6 个 Tauri 命令（qa_load_model / qa_query_stream / qa_set_system_prompt / qa_clear_history / qa_get_history / qa_get_status）驱动
   - 订阅 `qa-stream-token` / `qa-stream-done` 事件实现流式输出
   - 模型加载失败时回退本地知识库

## 扩展知识库

要添加更多问答对，编辑 `src/composables/useQaEngine.js` 中的 `QA_PAIRS` Map：

```javascript
const QA_PAIRS = new Map([
  ['您的问题', '您的回答'],
  // 添加更多...
])
```

## 故障排除

### 问题：看不到问答助手按钮

**解决：** 检查 SidePanel.vue 是否正确导入了 QaAssistantPanel 组件

### 问题：回答不准确

**解决：**
- 若为知识库兜底回答，说明 Ollama 未就绪或未拉取模型
- 执行 `ollama pull qwen2.5:7b` 后重开问答助手面板
- 可用 `ollama list` 确认模型列表

### 问题：提示"Ollama 中暂无模型"

**解决：**
- 确认 `src-tauri/bin/ollama.exe` 存在（打包内已内置）
- 执行 `ollama pull <模型名>` 拉取模型
- 离线环境：将已安装模型的 `%USERPROFILE%\.ollama\models` 目录随程序分发（详见 src-tauri/bin/README.md）

## 后续优化

- [ ] 集成语音输入/输出
- [ ] 扩展本地知识库
- [ ] 添加问答历史记录持久化
- [ ] 支持导出问答内容