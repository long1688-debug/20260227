$PORTS = @(5181, 5182, 8080, 801, 1935, 554)

function Kill-ProcessOnPort {
    param([int]$Port)
    try {
        $output = netstat -ano | findstr ":$Port"
        if ($output) {
            $lines = $output -split "`n" | Where-Object { $_.Trim() }
            foreach ($line in $lines) {
                $parts = $line.Trim() -split "\s+"
                $pid = $parts[-1]
                if ($pid -match "^\d+$") {
                    try {
                        taskkill /PID $pid /F | Out-Null
                        Write-Host "✅ 已释放端口 $Port (PID: $pid)"
                    } catch {
                        Write-Host "⚠️ 无法终止进程 $pid: $_"
                    }
                }
            }
        } else {
            Write-Host "ℹ️ 端口 $Port 未被占用"
        }
    } catch {
        Write-Host "ℹ️ 端口 $Port 未被占用"
    }
}

function Kill-NodeProcesses {
    try {
        $output = tasklist /FI "IMAGENAME eq node.exe" /FO CSV
        if ($output) {
            $lines = $output -split "`n" | Select-Object -Skip 1 | Where-Object { $_.Trim() }
            foreach ($line in $lines) {
                $parts = $line -split ","
                $pid = $parts[1] -replace '"', ''
                if ($pid -match "^\d+$") {
                    try {
                        taskkill /PID $pid /F | Out-Null
                        Write-Host "✅ 已终止 Node.js 进程 (PID: $pid)"
                    } catch {
                        Write-Host "⚠️ 无法终止进程 $pid: $_"
                    }
                }
            }
        } else {
            Write-Host "ℹ️ 没有找到 Node.js 进程"
        }
    } catch {
        Write-Host "ℹ️ 没有找到 Node.js 进程"
    }
}

Write-Host "🔍 正在清理占用端口的进程...`n"

Kill-NodeProcesses
Write-Host ""

foreach ($port in $PORTS) {
    Kill-ProcessOnPort -Port $port
}

Write-Host "`n✅ 端口清理完成"
