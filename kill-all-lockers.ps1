# 杀掉所有占用 GStreamer DLL 的进程
Write-Host "=== 杀掉占用进程 ===" -ForegroundColor Cyan

# 1. 杀掉所有 tauri 相关进程
Write-Host "1. 杀掉 tauri 相关进程..." -ForegroundColor Yellow
Get-Process | Where-Object { $_.ProcessName -like "*tauri*" -or $_.ProcessName -like "*training-teaching*" } | ForEach-Object {
    Write-Host "   杀掉: $($_.ProcessName) (PID: $($_.Id))" -ForegroundColor Red
    Stop-Process -Force -ErrorAction SilentlyContinue
}

# 2. 杀掉 npx 进程
Write-Host "2. 杀掉 npx 进程..." -ForegroundColor Yellow
Get-Process -Name "npx" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "   杀掉: npx (PID: $($_.Id))" -ForegroundColor Red
    Stop-Process -Force -ErrorAction SilentlyContinue
}

# 3. 杀掉 node 进程（可能占用 DLL）
Write-Host "3. 杀掉 node 进程..." -ForegroundColor Yellow
Get-Process -Name "node" -ErrorAction SilentlyContinue | ForEach-Object {
    Write-Host "   杀掉: node (PID: $($_.Id))" -ForegroundColor Red
    Stop-Process -Force -ErrorAction SilentlyContinue
}

# 4. 等待
Write-Host "4. 等待进程退出..." -ForegroundColor Yellow
Start-Sleep -Seconds 3

Write-Host "`n=== 完成 ===" -ForegroundColor Green
