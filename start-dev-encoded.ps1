$script = @'
Write-Host "🔍 正在清理占用端口的进程..." -ForegroundColor Cyan

try {
    taskkill /F /IM node.exe 2>$null
    Write-Host "✅ 已终止所有 Node.js 进程" -ForegroundColor Green
} catch {
    Write-Host "ℹ️ 没有 Node.js 进程需要终止" -ForegroundColor Blue
}

Write-Host "`n🔍 正在清理指定端口..." -ForegroundColor Cyan
$ports = @(5181, 5182, 8080, 801, 1935, 554)
foreach ($port in $ports) {
    try {
        $output = netstat -ano | findstr ":$port"
        if ($output) {
            $lines = $output -split "`n" | Where-Object { $_.Trim() }
            foreach ($line in $lines) {
                $parts = $line.Trim() -split "\s+"
                $pid = $parts[-1]
                if ($pid -match "^\d+$") {
                    try {
                        taskkill /F /PID $pid 2>$null
                        Write-Host "✅ 已释放端口 $port (PID: $pid)" -ForegroundColor Green
                    } catch {
                        Write-Host "⚠️ 无法终止进程 $pid" -ForegroundColor Yellow
                    }
                }
            }
        } else {
            Write-Host "ℹ️ 端口 $port 未被占用" -ForegroundColor Blue
        }
    } catch {
        Write-Host "ℹ️ 端口 $port 未被占用" -ForegroundColor Blue
    }
}

Write-Host "`n🚀 正在启动开发服务器..." -ForegroundColor Cyan
Set-Location "f:\20260227\tauri-app"
npm run tauri:dev
'@

$encodedScript = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script))
Start-Process powershell.exe -ArgumentList "-EncodedCommand", $encodedScript -NoNewWindow -Wait
