# FFmpeg 和 GStreamer 开发库安装指南

## Windows 平台

### 1. 安装 FFmpeg 开发库

#### 方法一：使用 vcpkg（推荐）

```powershell
# 安装 vcpkg（如果尚未安装）
git clone https://github.com/microsoft/vcpkg.git
cd vcpkg
.ootstrap-vcpkg.bat

# 安装 FFmpeg（支持硬件加速）
.\vcpkg install ffmpeg[full-features]:x64-windows

# 设置环境变量
$env:VCPKG_ROOT = "$(Get-Location)"
$env:Path += ";$env:VCPKG_ROOT\installed\x64-windows\bin"
```

#### 方法二：手动下载预编译库

1. 从 [FFmpeg 官方网站](https://ffmpeg.org/download.html#build-windows) 下载 Windows 开发版本
2. 解压到 `C:\ffmpeg`
3. 添加环境变量：

   ```powershell
   $env:FFMPEG_DIR = "C:\ffmpeg"
   $env:Path += ";$env:FFMPEG_DIR\bin"
   ```

### 2. 安装 GStreamer 开发库

1. 从 [GStreamer 官方网站](https://gstreamer.freedesktop.org/download/#windows) 下载：
   - **Runtime Installer**（gstreamer-1.0-msvc-x86_64-*.msi）
   - **Development Installer**（gstreamer-1.0-devel-msvc-x86_64-*.msi）
2. 安装时选择完整安装
3. 添加环境变量：

   ```powershell
   $env:GSTREAMER_DIR = "C:\gstreamer\1.0\msvc_x86_64"
   $env:Path += ";$env:GSTREAMER_DIR\bin"
   ```

## Linux 平台（Ubuntu/Debian）

### 1. 安装 FFmpeg 开发库

```bash
sudo apt update
sudo apt install -y libavcodec-dev libavformat-dev libavutil-dev libswscale-dev libavdevice-dev
```

### 2. 安装 GStreamer 开发库

```bash
sudo apt update
sudo apt install -y libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev libgstreamer-plugins-bad1.0-dev gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav gstreamer1.0-tools gstreamer1.0-x gstreamer1.0-alsa gstreamer1.0-gl gstreamer1.0-gtk3 gstreamer1.0-qt5 gstreamer1.0-pulseaudio
```

## macOS 平台

### 1. 安装 FFmpeg 开发库（使用 Homebrew）

```bash
brew install ffmpeg
```

### 2. 安装 GStreamer 开发库（使用 Homebrew）

```bash
brew install gstreamer
brew install gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav
```

## 验证安装

### 验证 FFmpeg

```powershell
# Windows
ffmpeg -version

# Linux/macOS
ffmpeg -version
```

### 验证 GStreamer

```powershell
# Windows
gst-inspect-1.0 --version

# Linux/macOS
gst-inspect-1.0 --version
```

## 编译项目

### 启用 FFmpeg 解码器

```powershell
# Windows
cargo build --features ffmpeg-decoder

# Linux/macOS
cargo build --features ffmpeg-decoder
```

### 启用 GStreamer 解码器

```powershell
# Windows
cargo build --features gstreamer-decoder

# Linux/macOS
cargo build --features gstreamer-decoder
```

### 启用所有解码器

```powershell
# Windows
cargo build --features ffmpeg-decoder,gstreamer-decoder

# Linux/macOS
cargo build --features ffmpeg-decoder,gstreamer-decoder
```

## 常见问题

### 1. Windows 下编译 FFmpeg 失败

- 确保已安装 Visual Studio 2022 或更高版本
- 确保已安装 Windows SDK
- 确保使用 PowerShell 或 Visual Studio 命令提示符

### 2. Linux 下找不到 GStreamer 库

- 运行 `sudo ldconfig` 更新库缓存
- 确保已安装所有必要的 GStreamer 插件

### 3. macOS 下编译失败

- 确保已安装 Xcode Command Line Tools：`xcode-select --install`
- 确保 Homebrew 已正确配置：`brew doctor`

## 硬件加速支持

### FFmpeg 硬件加速

- **Windows**：自动支持 D3D11VA、DXVA2
- **Linux**：自动支持 VAAPI、VDPAU
- **macOS**：自动支持 VideoToolbox

### GStreamer 硬件加速

- **Windows**：自动使用 d3d11h264dec、dxva2dec
- **Linux**：自动使用 vaapih264dec
- **macOS**：自动使用 vtdec

所有硬件加速功能会在启用 `enable_hw_accel=true` 时自动激活。
