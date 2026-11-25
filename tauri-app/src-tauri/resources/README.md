# Tauri 资源文件

此目录用于存放需要在 Tauri 桌面应用中打包的静态资源文件。

## 模型文件

### YOLOX 目标检测模型（Apache 2.0, Megvii）

1. **下载模型**：
   ```bash
   # 在 tauri-app 目录下执行
   mkdir -p src-tauri/resources/models
   # 从 OpenCV Zoo 下载 YOLOX-s ONNX 模型
   curl -L -o src-tauri/resources/models/yolox_s.onnx \
     "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_s.onnx"
   ```

2. **Windows 下载方式**：
   ```powershell
   cd tauri-app
   mkdir src-tauri\resources\models
   Invoke-WebRequest -Uri "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_s.onnx" -OutFile "src-tauri\resources\models\yolox_s.onnx"
   ```

3. **手动下载**：
   - 访问 https://github.com/Megvii-BaseDetection/YOLOX/releases
   - 下载 `yolox_s.onnx` 文件
   - 放到 `src-tauri/resources/models/` 目录

### NLLB-200 字幕翻译模型（15 种语言，CPU 可运行）

教师端实时字幕翻译使用 `nllb_translate_service.py`（由 `qa_engine.rs` 内嵌并在运行时写到 app_data_dir）。

**首次使用步骤：**

```powershell
# 1. 安装 Python 依赖（转换模型需要 torch，约 2GB；若只需运行可省略 torch）
python -m pip install ctranslate2 transformers sentencepiece torch huggingface_hub

# 2. 下载模型并转换为 CT2 int8（约 450MB，首次需联网）
python src-tauri/resources/nllb_translate_service.py download

# 3. 检查状态
python src-tauri/resources/nllb_translate_service.py status
```

- 模型存放位置：`~/.cache/training-system/nllb-200-distilled-600M-ct2-int8`
- 可用环境变量 `NLLB_MODEL_DIR` 覆盖模型目录、`NLLB_SOURCE_MODEL` 覆盖源模型
- 前端通过 `qa_translate_status` / `qa_translate_download_model` Tauri 命令检查与下载

### TinyLlama GGUF 问答推理（教师端本地，纯 CPU）

问答助手使用 `models/TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf`（约 607MB，已随项目提供），
由 `tinyllama_service.py` 长驻子进程提供同步/流式推理。

**安装依赖（一次性）：**

Windows 长路径限制下普通 `pip install llama-cpp-python` 会失败（源码包 ui 目录路径过长）。
使用预编译 wheel 仓库安装（实测可用）：

```powershell
python -m pip install --extra-index-url https://abetlen.github.io/llama-cpp-python/whl/cpu "llama-cpp-python==0.3.8"
```

**验证：**

```powershell
python src-tauri/resources/tinyllama_service.py status
```

- 模型搜索顺序：`src-tauri/models/` → `app_data_dir/models/`
- 流式输出：Rust 发 `query_stream` → Python 逐 token emit → Tauri `qa-stream-token` / `qa-stream-done` 事件 → 前端打字机效果
- 兼容协议：llama.cpp C++ 层会向 stdout 打印非 UTF-8 日志，Rust 侧已做逐行容错跳过

## 构建说明

打包后，模型文件将位于：
- Windows: `%APPDATA%\实训教学系统 - 教师端\resources\models\`
- macOS: `~/Library/Application Support/com.training.teaching.teacher/resources/models/`
- Linux: `~/.config/com.training.teaching.teacher/resources/models/`

## 访问路径

在 WebView 中访问：
```javascript
// Tauri 环境
'resource:///models/yolox_s.onnx'

// 开发环境
'/models/yolox_s.onnx'
```
