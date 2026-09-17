@echo off
echo ========================================
echo 全媒体视频管理系统 - 启动脚本
echo ========================================
echo.

echo [1/3] 检查Node.js环境...
node --version >nul 2>&1
if %errorlevel% neq 0 (
    echo 错误: 未检测到Node.js，请先安装Node.js
    pause
    exit /b 1
)
echo ✓ Node.js已安装

echo.
echo [2/3] 安装后端依赖...
cd server
if not exist node_modules (
    echo 正在安装后端依赖...
    call npm install
) else (
    echo ✓ 后端依赖已安装
)
cd ..

echo.
echo [3/3] 安装前端依赖...
cd client
if not exist node_modules (
    echo 正在安装前端依赖...
    call npm install
) else (
    echo ✓ 前端依赖已安装
)
cd ..

echo.
echo ========================================
echo 启动服务...
echo ========================================
echo.
echo 后端服务: http://localhost:3000
echo 前端界面: http://localhost:5174
echo 默认账号: admin / admin123
echo.
echo 按 Ctrl+C 停止服务
echo.

start "视频管理系统-后端" cmd /k "cd server && npm run dev"
timeout /t 3 /nobreak >nul
start "视频管理系统-前端" cmd /k "cd client && npm run dev"

echo.
echo ✓ 服务已启动，请在浏览器中访问: http://localhost:5174
echo.
pause
