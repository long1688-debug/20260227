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
