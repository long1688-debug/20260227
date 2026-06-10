# 清理环境变量
$env:PATH = $env:PATH -replace 'SAFE_RM_[^;]*;?', ''
$env:PATH = $env:PATH.TrimEnd(';')

# 移除所有SAFE_RM_开头的环境变量
Get-ChildItem Env: | Where-Object { $_.Name -like 'SAFE_RM_*' } | Remove-Item -Path "Env:\$($_.Name)"

# 执行Git命令
git update-index --remove nul
Write-Host "已成功从Git索引中移除nul文件" -ForegroundColor Green
git status
