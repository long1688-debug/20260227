@echo off
chcp 65001 >nul
echo ========================================
echo   实训教学系统 - 安装验证工具
echo ========================================
echo.

set "ERRORS=0"
set "WARNINGS=0"

:: 检查 VC++ Redist
echo [1/6] 检查 VC++ Redistributable...
reg query "HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64" /v Installed >nul 2>&1
if %errorlevel% equ 0 (
    echo       ✅ VC++ Redistributable 已安装
) else (
    echo       ❌ VC++ Redistributable 未安装！
    set /a ERRORS+=1
)

:: 检查 GStreamer
echo [2/6] 检查 GStreamer 运行时...
if exist "%~dp0..\gstreamer_dlls\.gstreamer_bundled" (
    echo       ✅ 内嵌 GStreamer 存在
    if exist "%~dp0..\gstreamer_dlls\bin\gstreamer-1.0-0.dll" (
        echo       ✅ GStreamer 核心库完整
    ) else (
        if exist "%~dp0..\gstreamer-1.0-0.dll" (
            echo       ✅ GStreamer 核心库完整（扁平结构）
        ) else (
            echo       ❌ GStreamer 核心库缺失！
            set /a ERRORS+=1
        )
    )
) else (
    echo       ⚠️ 未检测到内嵌 GStreamer
    set /a WARNINGS+=1
)

:: 检查 Server
echo [3/6] 检查后端服务器程序...
if exist "%~dp0..\server\dist\TrainingTeachingSystem-Server.exe" (
    echo       ✅ 后端服务器程序存在
) else (
    if exist "%~dp0..\TrainingTeachingSystem-Server.exe" (
        echo       ✅ 后端服务器程序存在（根目录）
    ) else (
        echo       ❌ 后端服务器程序未找到！
        set /a ERRORS+=1
    )
)

:: 检查 FFmpeg
echo [4/6] 检查 FFmpeg...
if exist "%~dp0..\bin\ffmpeg.exe" (
    echo       ✅ FFmpeg 可用
) else (
    echo       ⚠️ FFmpeg 未找到（手机投屏功能可能受限）
    set /a WARNINGS+=1
)

:: 检查模型文件
echo [5/6] 检查 AI 模型文件...
set "MODELS_OK=0"
for %%m in (yolov8n.onnx isnet_rmbg.onnx ggml-base.bin) do (
    if exist "%~dp0..\models\%%m" (
        echo       ✅ %%m 存在
        set /a MODELS_OK+=1
    ) else (
        echo       ❌ %%m 缺失！
        set /a ERRORS+=1
    )
)

:: 端口检查
echo [6/6] 检查端口占用...
netstat -ano | findstr ":8080 " >nul 2>&1
if %errorlevel% equ 0 (
    echo       ⚠️ 端口 8080 可能被占用
    set /a WARNINGS+=1
) else (
    echo       ✅ 端口 8080 可用
)

netstat -ano | findstr ":8081 " >nul 2>&1
if %errorlevel% equ 0 (
    echo       ⚠️ 端口 8081 可能被占用
    set /a WARNINGS+=1
) else (
    echo       ✅ 端口 8081 可用
)

:: 系统信息
echo.
echo ========================================
echo   📊 系统信息
echo ========================================
echo   计算机名: %COMPUTERNAME%
echo   操作系统: %OS%
echo   架构:     %PROCESSOR_ARCHITECTURE%

:: 结果汇总
echo.
echo ========================================
if %ERRORS% gtr 0 (
    echo   ❌ 发现 %ERRORS% 个错误，%WARNINGS% 个警告
    echo   请解决错误后再运行程序！
) else if %WARNINGS% gtr 0 (
    echo   ⚠️ 发现 %WARNINGS% 个警告，可以运行但部分功能可能受限
) else (
    echo   🎉 所有检查通过，可以正常运行！
)
echo ========================================

pause
