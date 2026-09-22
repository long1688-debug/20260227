# 实训教学系统 GStreamer DLL 缺失排查脚本
# 在目标机上运行，检测是否缺少必要的 GStreamer 运行时文件

param(
    [string]$AppDir = $null  # 应用安装目录，留空则自动检测
)

# 颜色输出
function Write-ColorOutput($ForegroundColor) {
    $fc = $host.UI.RawUI.ForegroundColor
    $host.UI.RawUI.ForegroundColor = $ForegroundColor
    if ($args) {
        Write-Output $args
    }
    $host.UI.RawUI.ForegroundColor = $fc
}

# 自动检测安装目录
if (-not $AppDir) {
    $possiblePaths = @(
        "${env:ProgramFiles}\实训教学系统 - 教师端",
        "${env:ProgramFiles}\training-teaching-system",
        "${env:LOCALAPPDATA}\training-teaching-system",
        "C:\实训教学系统"
    )
    foreach ($path in $possiblePaths) {
        if (Test-Path "$path\training-teaching-system.exe") {
            $AppDir = $path
            break
        }
    }
}

if (-not $AppDir -or -not (Test-Path $AppDir)) {
    Write-ColorOutput Red "错误：未找到应用安装目录"
    Write-Output "请手动指定路径，例如："
    Write-Output "  .\check-gstreamer-on-target.ps1 -AppDir 'C:\\Program Files\\实训教学系统 - 教师端'"
    exit 1
}

Write-Output "检查目录: $AppDir"
Write-Output ""

# 核心 DLL 清单（必须存在于 exe 同级目录或 gstreamer_dlls/bin/）
$coreDlls = @(
    "glib-2.0-0.dll",
    "gobject-2.0-0.dll",
    "gmodule-2.0-0.dll",
    "gthread-2.0-0.dll",
    "gio-2.0-0.dll",
    "gstreamer-1.0-0.dll",
    "gstbase-1.0-0.dll",
    "gstapp-1.0-0.dll",
    "gstaudio-1.0-0.dll",
    "gstvideo-1.0-0.dll",
    "gstpbutils-1.0-0.dll",
    "gstrtp-1.0-0.dll",
    "gstrtsp-1.0-0.dll",
    "gstsdp-1.0-0.dll",
    "gstnet-1.0-0.dll",
    "gstcontroller-1.0-0.dll",
    "gstfft-1.0-0.dll",
    "gstallocators-1.0-0.dll",
    "intl-8.dll",
    "iconv-2.dll",
    "ffi-7.dll",
    "z-1.dll"
)

# 检查内嵌 GStreamer 目录结构
$gstreamerDllsDir = Join-Path $AppDir "gstreamer_dlls"
$gstreamerBinDir = Join-Path $gstreamerDllsDir "bin"
$gstreamerPluginsDir = Join-Path $gstreamerDllsDir "lib\gstreamer-1.0"
$markerFile = Join-Path $gstreamerDllsDir ".gstreamer_bundled"

Write-Output "=== 1. 检查内嵌 GStreamer 目录结构 ==="
$hasBundled = $false

if (Test-Path $markerFile) {
    $mode = Get-Content $markerFile -Raw
    Write-ColorOutput Green "找到内嵌 GStreamer 标记文件 (模式: $mode)"
    $hasBundled = $true
} else {
    Write-ColorOutput Yellow "未找到内嵌 GStreamer 标记文件，可能使用系统安装"
}

if (Test-Path $gstreamerBinDir) {
    $binCount = (Get-ChildItem $gstreamerBinDir -Filter "*.dll" | Measure-Object).Count
    Write-Output "  bin 目录: $binCount 个 DLL"
} else {
    Write-ColorOutput Yellow "  bin 目录不存在"
}

if (Test-Path $gstreamerPluginsDir) {
    $pluginCount = (Get-ChildItem $gstreamerPluginsDir -Filter "*.dll" | Measure-Object).Count
    Write-Output "  插件目录: $pluginCount 个插件"
} else {
    Write-ColorOutput Yellow "  插件目录不存在"
}

Write-Output ""

# 检查核心 DLL
Write-Output "=== 2. 检查核心 DLL ==="
$missingCore = @()
$foundCore = @()

foreach ($dll in $coreDlls) {
    # 检查两个可能的位置
    $path1 = Join-Path $AppDir $dll
    $path2 = Join-Path $gstreamerBinDir $dll
    
    if (Test-Path $path1) {
        $foundCore += $dll
    } elseif (Test-Path $path2) {
        $foundCore += $dll
    } else {
        $missingCore += $dll
        Write-ColorOutput Red "  缺失: $dll"
    }
}

if ($missingCore.Count -eq 0) {
    Write-ColorOutput Green "所有核心 DLL 已找到 ($($foundCore.Count)/$($coreDlls.Count))"
} else {
    Write-ColorOutput Red "缺失 $($missingCore.Count)/$($coreDlls.Count) 个核心 DLL"
}

Write-Output ""

# 检查关键插件
Write-Output "=== 3. 检查关键插件 ==="
$keyPlugins = @(
    "gstcoreelements.dll",
    "gstapp.dll",
    "gstrtsp.dll",
    "gstrtp.dll",
    "gstlibav.dll",
    "gstplayback.dll",
    "gstdecodebin.dll",
    "gstaudioconvert.dll",
    "gstaudioresample.dll",
    "gstvideoconvertscale.dll",
    "gstmatroska.dll",
    "gstqtdemux.dll",
    "gstisomp4.dll",
    "gstmultipart.dll",
    "gstjpeg.dll",
    "gstpng.dll",
    "gstsoup.dll",
    "gsttcp.dll",
    "gstudp.dll"
)

$missingPlugins = @()
$foundPlugins = @()

foreach ($plugin in $keyPlugins) {
    $pluginPath = Join-Path $gstreamerPluginsDir $plugin
    
    if (Test-Path $pluginPath) {
        $foundPlugins += $plugin
    } else {
        $missingPlugins += $plugin
        Write-ColorOutput Red "  缺失: $plugin"
    }
}

if ($missingPlugins.Count -eq 0) {
    Write-ColorOutput Green "所有关键插件已找到 ($($foundPlugins.Count)/$($keyPlugins.Count))"
} else {
    Write-ColorOutput Red "缺失 $($missingPlugins.Count)/$($keyPlugins.Count) 个关键插件"
}

Write-Output ""

# 检查环境变量
Write-Output "=== 4. 检查环境变量 ==="
$gstPath = [Environment]::GetEnvironmentVariable("GST_PLUGIN_SYSTEM_PATH_1_0")
if ($gstPath) {
    Write-Output "GST_PLUGIN_SYSTEM_PATH_1_0 = $gstPath"
    if (Test-Path $gstPath) {
        Write-ColorOutput Green "  路径有效"
    } else {
        Write-ColorOutput Red "  路径不存在"
    }
} else {
    Write-ColorOutput Yellow "GST_PLUGIN_SYSTEM_PATH_1_0 未设置"
}

# 检查系统 GStreamer
$systemGstPaths = @(
    "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll",
    "C:\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll"
)
$hasSystemGst = $false
foreach ($path in $systemGstPaths) {
    if (Test-Path $path) {
        Write-ColorOutput Green "系统 GStreamer 安装: $path"
        $hasSystemGst = $true
        break
    }
}
if (-not $hasSystemGst) {
    Write-ColorOutput Yellow "未检测到系统 GStreamer 安装"
}

Write-Output ""

# 总结
Write-Output "=== 5. 诊断总结 ==="
$totalMissing = $missingCore.Count + $missingPlugins.Count

if ($totalMissing -eq 0) {
    Write-ColorOutput Green "诊断结果: 所有 GStreamer 依赖已就绪"
    Write-Output ""
    Write-Output "如果应用仍然无法启动，可能原因："
    Write-Output "  1. 其他非 GStreamer 的 DLL 缺失"
    Write-Output "  2. 运行时库（VC++ Redistributable）未安装"
    Write-Output "  3. 应用其他配置问题"
} else {
    Write-ColorOutput Red "诊断结果: 缺少 $totalMissing 个文件"
    Write-Output ""
    
    if (-not $hasBundled -and -not $hasSystemGst) {
        Write-ColorOutput Red "严重：既无内嵌 GStreamer，也无系统安装"
        Write-Output ""
        Write-Output "解决方案："
        Write-Output "  方案 A: 重新打包应用，确保 build.rs 正确复制了 GStreamer DLL"
        Write-Output "  方案 B: 在目标机安装 GStreamer (https://gstreamer.freedesktop.org/download/)"
        Write-Output "  方案 C: 手动从开发机复制 DLL 到应用目录"
    } elseif ($hasBundled) {
        Write-Output "内嵌 GStreamer 存在但部分文件缺失，可能原因："
        Write-Output "  1. 打包时使用了 minimal 模式但缺少必要插件"
        Write-Output "  2. build.rs 中的清单不完整"
        Write-Output ""
        Write-Output "建议："
        Write-Output "  使用 full 模式重新打包: `$env:GSTREAMER_BUNDLE_MODE='full'; npm run tauri build`"
    }
}

Write-Output ""
Write-Output "按任意键退出..."
$null = $Host.UI.RawUI.ReadKey("NoEcho,IncludeKeyDown")
