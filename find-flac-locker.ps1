# 查找占用 FLAC-8.dll 的进程
Write-Host "=== 查找占用进程 ===" -ForegroundColor Cyan

$targetFile = "F:\20260227\tauri-app\target\release\FLAC-8.dll"

# 1. 尝试用 handle.exe（如果有）
Write-Host "`n1. 尝试用 handle.exe..." -ForegroundColor Yellow
$handleOutput = handle.exe $targetFile 2>$null
if ($handleOutput) {
    Write-Host "   handle.exe 输出:" -ForegroundColor Green
    Write-Host $handleOutput
} else {
    Write-Host "   handle.exe 未找到或无输出" -ForegroundColor Yellow
}

# 2. 尝试用 PowerShell 查找
Write-Host "`n2. 尝试用 PowerShell 查找..." -ForegroundColor Yellow
$processes = Get-Process
foreach ($proc in $processes) {
    try {
        $modules = $proc.Modules
        foreach ($module in $modules) {
            if ($module.FileName -like "*FLAC*") {
                Write-Host "   找到占用进程: $($proc.ProcessName) (PID: $($proc.Id))" -ForegroundColor Red
                Write-Host "   模块: $($module.FileName)" -ForegroundColor Yellow
            }
        }
    } catch {
        # 忽略无权限访问的进程
    }
}

# 3. 杀掉所有可能的进程
Write-Host "`n3. 杀掉所有可能的进程..." -ForegroundColor Yellow
$possibleProcesses = @("node", "npx", "tauri", "training-teaching-system", "TrainingTeachingSystem-Server")
foreach ($procName in $possibleProcesses) {
    $procs = Get-Process -Name $procName -ErrorAction SilentlyContinue
    foreach ($proc in $procs) {
        Write-Host "   杀掉: $($proc.ProcessName) (PID: $($proc.Id))" -ForegroundColor Red
        Stop-Process -Force -ErrorAction SilentlyContinue
    }
}

# 4. 等待
Write-Host "`n4. 等待..." -ForegroundColor Yellow
Start-Sleep -Seconds 5

# 5. 再次尝试删除
Write-Host "`n5. 再次尝试删除..." -ForegroundColor Yellow
try {
    Remove-Item -Path $targetFile -Force -ErrorAction Stop
    Write-Host "   ✅ FLAC-8.dll 已删除" -ForegroundColor Green
} catch {
    Write-Host "   ❌ 删除失败: $($_.Exception.Message)" -ForegroundColor Red
}
