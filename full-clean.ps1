# 完整清理脚本 - 杀掉占用进程并清理目录
Write-Host "=== 完整清理 ===" -ForegroundColor Cyan

# 1. 杀掉所有可能占用 DLL 的进程
Write-Host "`n1. 杀掉占用进程..." -ForegroundColor Yellow

# 杀掉 tauri 相关进程
$tauriProcesses = Get-Process | Where-Object { $_.ProcessName -like "*tauri*" -or $_.ProcessName -like "*training-teaching*" }
foreach ($proc in $tauriProcesses) {
    Write-Host "   杀掉: $($proc.ProcessName) (PID: $($proc.Id))" -ForegroundColor Red
    Stop-Process -Force -ErrorAction SilentlyContinue
}

# 杀掉 npx 和 node 进程
$npxProcesses = Get-Process -Name "npx" -ErrorAction SilentlyContinue
foreach ($proc in $npxProcesses) {
    Write-Host "   杀掉: npx (PID: $($proc.Id))" -ForegroundColor Red
    Stop-Process -Force -ErrorAction SilentlyContinue
}

$nodeProcesses = Get-Process -Name "node" -ErrorAction SilentlyContinue
foreach ($proc in $nodeProcesses) {
    Write-Host "   杀掉: node (PID: $($proc.Id))" -ForegroundColor Red
    Stop-Process -Force -ErrorAction SilentlyContinue
}

# 2. 清理 gstreamer_dlls 目录
Write-Host "`n2. 清理 gstreamer_dlls 目录..." -ForegroundColor Yellow
$gstreamerDir = "F:\20260227\tauri-app\src-tauri\gstreamer_dlls"
if (Test-Path $gstreamerDir) {
    Remove-Item -Path $gstreamerDir -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "   ✅ gstreamer_dlls 已删除" -ForegroundColor Green
} else {
    Write-Host "   ℹ️  gstreamer_dlls 不存在" -ForegroundColor Yellow
}

# 3. 清理 target/release 中的 GStreamer DLL
Write-Host "`n3. 清理 target/release 中的 GStreamer DLL..." -ForegroundColor Yellow
$targetDir = "F:\20260227\tauri-app\target\release"
if (Test-Path $targetDir) {
    $dlls = Get-ChildItem -Path $targetDir -Filter "*.dll" | Where-Object { $_.Name -match "avcodec|avutil|avformat|avfilter|swresample|swscale|FLAC" }
    foreach ($dll in $dlls) {
        try {
            Remove-Item -Path $dll.FullName -Force -ErrorAction Stop
            Write-Host "   ✅ 已删除: $($dll.Name)" -ForegroundColor Green
        } catch {
            Write-Host "   ❌ 删除失败: $($dll.Name) - $($_.Exception.Message)" -ForegroundColor Red
        }
    }
}

# 4. 等待进程退出
Write-Host "`n4. 等待进程退出..." -ForegroundColor Yellow
Start-Sleep -Seconds 3

# 5. 重建 gstreamer_dlls 目录
Write-Host "`n5. 重建 gstreamer_dlls 目录..." -ForegroundColor Yellow
$gstreamerSource = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
$targetGstreamerDir = "F:\20260227\tauri-app\src-tauri\gstreamer_dlls"

New-Item -ItemType Directory -Path "$targetGstreamerDir\bin" -Force | Out-Null
New-Item -ItemType Directory -Path "$targetGstreamerDir\lib\gstreamer-1.0" -Force | Out-Null

# 复制核心 DLL
$coreDlls = @(
    "glib-2.0-0.dll", "gobject-2.0-0.dll", "gmodule-2.0-0.dll", "gthread-2.0-0.dll",
    "gio-2.0-0.dll", "intl-8.dll", "iconv-2.dll", "pcre2-8-0.dll", "z-1.dll",
    "gstreamer-1.0-0.dll", "gstbase-1.0-0.dll", "gstapp-1.0-0.dll",
    "gstaudio-1.0-0.dll", "gstvideo-1.0-0.dll", "gstpbutils-1.0-0.dll", "gsttag-1.0-0.dll",
    "avcodec-61.dll", "avfilter-10.dll", "avformat-61.dll", "avutil-59.dll",
    "swresample-5.dll", "swscale-8.dll",
    "libssl-3-x64.dll", "libcrypto-3-x64.dll", "orc-0.4-0.dll",
    "libexpat.dll", "png16.dll", "jpeg8.dll", "turbojpeg.dll",
    "pixman-1-0.dll", "cairo-2.dll", "cairo-gobject-2.dll",
    "harfbuzz.dll", "pango-1.0-0.dll", "pangocairo-1.0-0.dll",
    "freetype-6.dll", "fontconfig-1.dll", "graphene-1.0-0.dll", "fribidi-0.dll",
    "libgcc_s_seh-1.dll", "libstdc++-6.dll", "libwinpthread-1.dll",
    "opus-0.dll", "ogg-0.dll", "vorbis-0.dll", "vorbisenc-2.dll", "vorbisfile-3.dll",
    "FLAC-8.dll", "mp3lame-0.dll", "libmpg123-1.dll"
)

foreach ($dll in $coreDlls) {
    $source = "$gstreamerSource\bin\$dll"
    $dest = "$targetGstreamerDir\bin\$dll"
    if (Test-Path $source) {
        Copy-Item -Path $source -Destination $dest -Force
    }
}

# 复制核心插件
$corePlugins = @(
    "gstcoreelements.dll", "gstapp.dll", "gstmatroska.dll",
    "gstisomp4.dll", "gstavi.dll", "gstlibav.dll",
    "gstvideoconvertscale.dll", "gstvideofilter.dll", "gstvideocrop.dll",
    "gstaudioconvert.dll", "gstaudioresample.dll", "gstaudiomixer.dll",
    "gstvolume.dll", "gsttypefindfunctions.dll", "gstplayback.dll",
    "gstencoding.dll", "gstproxy.dll", "gstsubparse.dll"
)

foreach ($plugin in $corePlugins) {
    $source = "$gstreamerSource\lib\gstreamer-1.0\$plugin"
    $dest = "$targetGstreamerDir\lib\gstreamer-1.0\$plugin"
    if (Test-Path $source) {
        Copy-Item -Path $source -Destination $dest -Force
    }
}

Write-Host "   ✅ gstreamer_dlls 已重建" -ForegroundColor Green

Write-Host "`n=== 清理完成 ===" -ForegroundColor Green
Write-Host "`n现在可以继续构建：" -ForegroundColor Cyan
Write-Host "  npm run build:server      # 服务端"
Write-Host "  npm run build:receiver    # 接收端"
Write-Host "  npm run build:teacher     # 教师端"
