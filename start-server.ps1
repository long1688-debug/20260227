# 启动后端服务器
$env:SAFE_RM_ALLOWED_PATH = $null
$env:SAFE_RM_DENIED_PATH = $null
$env:SAFE_RM_PROTECTION_FLAG = $null
$env:SAFE_RM_AUTO_ADD_TEMP = $null

Set-Location "f:\20260227\server"
node server.js
