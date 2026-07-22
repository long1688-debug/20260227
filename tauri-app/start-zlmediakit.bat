@echo off
chcp 65001 >nul
echo ========================================
echo   启动 ZLMediaKit 流媒体服务
echo ========================================
echo.

set ZLM_DIR=%~dp0..\ZLMediaKit-master\release\windows\Debug
set ZLM_EXE=%ZLM_DIR%\MediaServer_new.exe
set ZLM_PORT=801
set ZLM_SECRET=8qNdNv8bykcWrRo9BAsFQiUZABZ9kWd3

REM 检查 ZLMediaKit 是否已在运行
curl -s http://127.0.0.1:%ZLM_PORT%/index/api/version?secret=%ZLM_SECRET% >nul 2>nul
if %errorlevel% equ 0 (
    echo [信息] ZLMediaKit 服务已在运行
    echo HTTP API: http://127.0.0.1:%ZLM_PORT%
    echo HTTP-FLV: http://127.0.0.1:%ZLM_PORT%/live/{streamId}.flv
    echo RTSP:     rtsp://127.0.0.1:554/live/{streamId}
    echo.
    pause
    exit /b 0
)

if not exist "%ZLM_EXE%" (
    echo [错误] MediaServer 未找到: %ZLM_EXE%
    pause
    exit /b 1
)

REM 检查 OpenSSL DLL 依赖
if not exist "%ZLM_DIR%\libcrypto-1_1-x64.dll" (
    echo [错误] 缺少 libcrypto-1_1-x64.dll，MediaServer 无法启动。
    echo [解决] 请安装 OpenSSL 1.1.x 或从系统已有的位置复制以下文件到 %ZLM_DIR%
    echo        - libcrypto-1_1-x64.dll
    echo        - libssl-1_1-x64.dll
    pause
    exit /b 1
)
if not exist "%ZLM_DIR%\libssl-1_1-x64.dll" (
    echo [错误] 缺少 libssl-1_1-x64.dll，MediaServer 无法启动。
    echo [解决] 请安装 OpenSSL 1.1.x 或从系统已有的位置复制该文件到 %ZLM_DIR%
    pause
    exit /b 1
)

echo [信息] 正在启动 ZLMediaKit...
echo [信息] 路径: %ZLM_DIR%
echo.

cd /d "%ZLM_DIR%"
start "ZLMediaKit" /min cmd /c "MediaServer_new.exe"

echo [信息] ZLMediaKit 已启动，等待就绪...
echo   HTTP API: http://127.0.0.1:%ZLM_PORT%/index/api/version?secret=%ZLM_SECRET%
echo   HTTP-FLV: http://127.0.0.1:%ZLM_PORT%/live/{streamId}.flv
echo   RTSP:     rtsp://127.0.0.1:554/live/{streamId}
echo   HLS:      http://127.0.0.1:%ZLM_PORT%/live/{streamId}/hls.m3u8
echo.
echo 请等待几秒后通过 HTTP API 确认服务已就绪。
echo.
pause
