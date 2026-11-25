# 查找并清理占用 GStreamer DLL 的进程
Write-Host "=== 查找占用 GStreamer DLL 的进程 ===" -ForegroundColor Cyan

$targetDlls = @("avcodec-61.dll", "avutil-59.dll", "avformat-61.dll", "avfilter-10.dll", "swresample-5.dll", "swscale-8.dll")
$targetDir = "F:\20260227\tauri-app\target\release"

# 1. 查找占用进程
$lockedFiles = @()
foreach ($dll in $targetDlls) {
    $dllPath = Join-Path $targetDir $dll
    if (Test-Path $dllPath) {
        try {
            # 尝试打开文件检查是否被占用
            $fs = [System.IO.File]::Open($dllPath, 'Open', 'None', 'None')
            $fs.Close()
            Write-Host "   $dll - 未被占用" -ForegroundColor Green
        } catch {
            Write-Host "   $dll - 被占用: $($_.Exception.Message)" -ForegroundColor Red
            $lockedFiles += $dllPath
        }
    }
}

# 2. 尝试用 handle.exe 查找（如果有）
if ($lockedFiles.Count -gt 0) {
    Write-Host "`n尝试查找占用进程..." -ForegroundColor Yellow
    
    # 尝试用 PowerShell 方式查找
    Get-Process | ForEach-Object {
        $proc = $_
        try {
            if ($proc.Modules) {
                foreach ($module in $proc.Modules) {
                    foreach ($dll in $targetDlls) {
                        if ($module.ModuleName -like "*$dll*") {
                            Write-Host "   进程 $($proc.ProcessName) (PID: $($proc.Id)) 占用 $dll" -ForegroundColor Red
                        }
                    }
                }
            }
        } catch {
            # 忽略无权限访问的进程
        }
    }
}

# 3. 强制删除
Write-Host "`n尝试强制删除..." -ForegroundColor Yellow
foreach ($dllPath in $lockedFiles) {
    try {
        # 尝试重命名文件
        $newName = $dllPath + ".old"
        Rename-Item -Path $dllPath -NewName $newName -Force -ErrorAction Stop
        Write-host "   已重命名: $dllPath" -ForegroundColor Green
        # 删除重命名后的文件
        Remove-Item -Path $newName -Force -ErrorAction SilentlyContinue
    } catch {
        Write-Host "   删除失败: $dllPath - $($_.Exception.Message)" -ForegroundColor Red
    }
}

Write-Host "`n=== 清理完成 ===" -ForegroundColor Green
Write-Host "如果仍有文件被占用，请重启系统后重试。" -ForegroundColor Yellow
