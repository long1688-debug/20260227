# 下载 RobustVideoMatting (RVM) 官方 ONNX 模型
# 许可证提醒：官方仓库 LICENSE 为 GPL-3.0（不是 MIT），闭源商用分发前请自行评估合规义务。
# 官方发布页: https://github.com/PeterL1n/RobustVideoMatting/releases/tag/v1.0.0

$ErrorActionPreference = 'Stop'

$ModelFile = 'rvm_mobilenetv3_fp32.onnx'
$Url = 'https://github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp32.onnx'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ModelsDir = Join-Path $ProjectRoot 'models'
$Target = Join-Path $ModelsDir $ModelFile

if (-not (Test-Path $ModelsDir)) {
    New-Item -ItemType Directory -Path $ModelsDir -Force | Out-Null
}

if (Test-Path $Target) {
    $size = (Get-Item $Target).Length
    if ($size -gt 1MB) {
        Write-Host "[RVM] 模型已存在: $Target ($size bytes)，跳过下载。"
        exit 0
    }
}

Write-Host "[RVM] 正在下载 $ModelFile ..."
Write-Host "[RVM] 来源: $Url"
Invoke-WebRequest -Uri $Url -OutFile $Target -UseBasicParsing

$size = (Get-Item $Target).Length
if ($size -le 1MB) {
    Remove-Item $Target -Force
    throw "[RVM] 下载结果异常（$size bytes），请手动下载并放入 $ModelsDir"
}

Write-Host "[RVM] 下载完成: $Target ($size bytes)"
Write-Host "[RVM] 提示：打包分发时需把该文件放入安装包解压后的 models/ 目录（与 isnet_rmbg.onnx 同级）。"
