# 重建 GStreamer DLL 目录
Write-Host "=== 重建 GStreamer DLL 目录 ===" -ForegroundColor Cyan

$gstreamerDir = "C:\Program Files\gstreamer\1.0\msvc_x86_64"
$targetDir = "F:\20260227\tauri-app\src-tauri\gstreamer_dlls"

# 1. 创建目录结构
Write-Host "1. 创建目录结构..." -ForegroundColor Yellow
New-Item -ItemType Directory -Path "$targetDir\bin" -Force | Out-Null
New-Item -ItemType Directory -Path "$targetDir\lib\gstreamer-1.0" -Force | Out-Null

# 2. 复制核心 DLL（精简版）
Write-Host "2. 复制核心 DLL..." -ForegroundColor Yellow
$dlls = @(
    "glib-2.0-0.dll",
    "gobject-2.0-0.dll",
    "gmodule-2.0-0.dll",
    "gthread-2.0-0.dll",
    "gio-2.0-0.dll",
    "intl-8.dll",
    "iconv-2.dll",
    "pcre2-8-0.dll",
    "z-1.dll",
    "gstreamer-1.0-0.dll",
    "gstbase-1.0-0.dll",
    "gstapp-1.0-0.dll",
    "gstaudio-1.0-0.dll",
    "gstvideo-1.0-0.dll",
    "gstpbutils-1.0-0.dll",
    "gsttag-1.0-0.dll",
    "avcodec-61.dll",
    "avfilter-10.dll",
    "avformat-61.dll",
    "avutil-59.dll",
    "swresample-5.dll",
    "swscale-8.dll",
    "libssl-3-x64.dll",
    "libcrypto-3-x64.dll",
    "orc-0.4-0.dll",
    "libexpat.dll",
    "png16.dll",
    "jpeg8.dll",
    "turbojpeg.dll",
    "pixman-1-0.dll",
    "cairo-2.dll",
    "cairo-gobject-2.dll",
    "harfbuzz.dll",
    "pango-1.0-0.dll",
    "pangocairo-1.0-0.dll",
    "freetype-6.dll",
    "fontconfig-1.dll",
    "graphene-1.0-0.dll",
    "fribidi-0.dll",
    "libgcc_s_seh-1.dll",
    "libstdc++-6.dll",
    "libwinpthread-1.dll",
    "opus-0.dll",
    "ogg-0.dll",
    "vorbis-0.dll",
    "vorbisenc-2.dll",
    "vorbisfile-3.dll",
    "FLAC-8.dll",
    "mp3lame-0.dll",
    "libmpg123-1.dll"
)

foreach ($dll in $dlls) {
    $source = "$gstreamerDir\bin\$dll"
    $dest = "$targetDir\bin\$dll"
    if (Test-Path $source) {
        Copy-Item -Path $source -Destination $dest -Force
        Write-Host "   复制: $dll" -ForegroundColor Green
    } else {
        Write-Host "   跳过: $dll (不存在)" -ForegroundColor Yellow
    }
}

# 3. 复制核心插件
Write-Host "3. 复制核心插件..." -ForegroundColor Yellow
$plugins = @(
    "gstcoreelements.dll",
    "gstapp.dll",
    "gstmatroska.dll",
    "gstqtdemux.dll",
    "gstisomp4.dll",
    "gstavi.dll",
    "gstlibav.dll",
    "gstvideoconvertscale.dll",
    "gstvideofilter.dll",
    "gstvideocrop.dll",
    "gstaudioconvert.dll",
    "gstaudioresample.dll",
    "gstaudiomixer.dll",
    "gstvolume.dll",
    "gsttypefindfunctions.dll",
    "gstplayback.dll",
    "gstencoding.dll",
    "gstproxy.dll",
    "gstsubparse.dll"
)

foreach ($plugin in $plugins) {
    $source = "$gstreamerDir\lib\gstreamer-1.0\$plugin"
    $dest = "$targetDir\lib\gstreamer-1.0\$plugin"
    if (Test-Path $source) {
        Copy-Item -Path $source -Destination $dest -Force
        Write-Host "   复制: $plugin" -ForegroundColor Green
    } else {
        Write-Host "   跳过: $plugin (不存在)" -ForegroundColor Yellow
    }
}

Write-Host "`n=== 重建完成 ===" -ForegroundColor Green
Write-Host "输出目录: $targetDir" -ForegroundColor Cyan
