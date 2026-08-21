@echo off
echo Stopping existing server...
for /f "tokens=2 delims=" %%a in ('tasklist ^| findstr node.exe') do (
    echo Stopping process %%a
    taskkill /PID %%a /F >nul 2>&1
)
timeout /t 2 /nobreak >nul
echo Starting server...
start /b node server.js
echo Server started with new certificate
timeout /t 3 /nobreak >nul
echo.
echo Server should be running on:
echo   HTTP:  http://localhost:8080
echo   HTTPS: https://192.168.1.3:8443
echo.
pause
