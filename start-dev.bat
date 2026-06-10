@echo off
echo 🔍 正在清理占用端口的进程...

taskkill /F /IM node.exe 2>nul
echo ✅ 已终止所有 Node.js 进程

echo.
echo 🔍 正在清理指定端口...
for %%p in (5181 5182 8080 801 1935 554) do (
    for /f "tokens=5" %%i in ('netstat -ano ^| findstr :%%p') do (
        taskkill /F /PID %%i 2>nul
        echo ✅ 已释放端口 %%p (PID: %%i)
    )
)

echo.
echo 🚀 正在启动开发服务器...
cd /d f:\20260227\tauri-app
npm run tauri:dev
