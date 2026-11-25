// GStreamer 录制专用最小运行时 DLL 清单
//
// 用途：仅支持课堂录制功能（MP4/MKV），去掉直播相关 DLL
// 相比完整清单（~350 个 DLL），精简到 ~80 个 DLL
//
// 功能范围：
// - 屏幕录制 → MP4/MKV
// - 硬件编码（NVENC/QSV/AMF）
// - 音频录制 + 同步
// - 多机位录制
//
// 去掉的功能：
// - RTSP 流处理（改用 ZLMediaKit）
// - 直播推流（改用区域流方案）
// - AirPlay 投屏（非核心功能）

pub const RECORDING_DLLS: &[&str] = &[
    // ===== GLib 基础运行时 =====
    "glib-2.0-0.dll",
    "gobject-2.0-0.dll",
    "gmodule-2.0-0.dll",
    "gthread-2.0-0.dll",
    "gio-2.0-0.dll",
    "intl-8.dll",
    "iconv-2.dll",
    "ffi-7.dll",
    "pcre2-8-0.dll",
    "z-1.dll",

    // ===== GStreamer 核心库 =====
    "gstreamer-1.0-0.dll",
    "gstbase-1.0-0.dll",
    "gstapp-1.0-0.dll",
    "gstaudio-1.0-0.dll",
    "gstvideo-1.0-0.dll",
    "gstpbutils-1.0-0.dll",
    "gsttag-1.0-0.dll",
    "gstriff-1.0-0.dll",
    "gstcontroller-1.0-0.dll",
    "gstallocators-1.0-0.dll",

    // ===== FFmpeg 库（gstlibav 所需） =====
    "avcodec-61.dll",
    "avfilter-10.dll",
    "avformat-61.dll",
    "avutil-59.dll",
    "swresample-5.dll",
    "swscale-8.dll",

    // ===== 常用第三方库 =====
    "libssl-3-x64.dll",
    "libcrypto-3-x64.dll",
    "orc-0.4-0.dll",
    "orc-test-0.4-0.dll",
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
    "pangoft2-1.0-0.dll",
    "pangowin32-1.0-0.dll",
    "freetype-6.dll",
    "fontconfig-1.dll",
    "epoxy-0.dll",
    "graphene-1.0-0.dll",
    "fribidi-0.dll",
    "libgcc_s_seh-1.dll",
    "libstdc++-6.dll",
    "libwinpthread-1.dll",

    // ===== 音视频编解码器 =====
    "openh264-7.dll",
    "x264-164.dll",
    "x265.dll",
    "opus-0.dll",
    "ogg-0.dll",
    "vorbis-0.dll",
    "vorbisenc-2.dll",
    "vorbisfile-3.dll",
    "FLAC-8.dll",
    "mp3lame-0.dll",
    "libmpg123-1.dll",
    "tag.dll",

    // ===== 额外运行时 =====
    "girepository-1.0-1.dll",
    "gstgl-1.0-0.dll",
    "gstinsertbin-1.0-0.dll",
    "gstcodecs-1.0-0.dll",
];

// 录制必需的 GStreamer 插件（按功能分组）
// 这些插件位于 lib/gstreamer-1.0/ 目录下
pub const RECORDING_PLUGINS: &[&str] = &[
    // ===== 核心与基础 =====
    "gstcoreelements.dll",  // filesrc, filesink, fakesrc, fakesink, identity, queue, tee, typefind
    "gstapp.dll",           // appsrc, appsink

    // ===== 容器/封装 =====
    "gstmatroska.dll",      // matroskamux, matroskademux (mkv)
    "gstqtdemux.dll",       // qtdemux (mp4/mov 解封装)
    "gstisomp4.dll",        // mp4mux (mp4 封装)
    "gstavi.dll",           // avimux, avidemux

    // ===== 视频编解码 =====
    "gstlibav.dll",             // avdec_h264, avdec_h265, avenc_xxx (FFmpeg 桥接)
    "gstopenh264.dll",          // openh264enc, openh264dec
    "gstx264.dll",              // x264enc
    "gstvideoparsersbad.dll",   // h264parse, h265parse
    "gstvideoconvertscale.dll", // videoconvert, videoscale
    "gstvideofilter.dll",       // videobalance, gamma
    "gstvideocrop.dll",         // videocrop
    "gstvideobox.dll",          // videobox
    "gstvideorate.dll",         // videorate

    // ===== 音频编解码 =====
    "gstaudioconvert.dll",      // audioconvert
    "gstaudioresample.dll",     // audioresample
    "gstaudioparsers.dll",      // 音频解析
    "gstwavenc.dll",            // wavenc
    "gstwavparse.dll",          // wavparse
    "gstvorbis.dll",            // vorbisenc, vorbisdec
    "gstogg.dll",               // oggdemux, oggmux
    "gstflac.dll",              // flacenc, flacdec
    "gstmpg123.dll",            // mp3 解码
    "gstlamemp3enc.dll",        // mp3 编码

    // ===== 音频输出 =====
    "gstwasapi.dll",            // Windows 音频输出
    "gstautoaudiosink.dll",     // 自动音频输出

    // ===== 系统音频捕获 =====
    "gstwasapi2.dll",           // Windows 音频捕获

    // ===== 视频输出 =====
    "gstvideoconvertscale.dll", // videoconvert
    "gstd3d11.dll",             // D3D11 渲染
    "gstgl.dll",                // OpenGL 渲染

    // ===== 格式检测 =====
    "gsttypefindfunctions.dll", // 自动格式检测

    // ===== 元素测试 =====
    "gstdebug.dll",             // 调试元素（可选）
];

// 录制功能检查清单
pub fn check_recording_dependencies() -> Vec<String> {
    let mut missing = Vec::new();

    // 检查核心 DLL
    for dll in RECORDING_DLLS {
        if !dll_exists(dll) {
            missing.push(format!("缺少 DLL: {}", dll));
        }
    }

    // 检查插件
    for plugin in RECORDING_PLUGINS {
        if !plugin_exists(plugin) {
            missing.push(format!("缺少插件: {}", plugin));
        }
    }

    missing
}

fn dll_exists(name: &str) -> bool {
    // 检查 exe 同级目录
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default();

    exe_dir.join(name).exists()
}

fn plugin_exists(name: &str) -> bool {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default();

    exe_dir.join("lib").join("gstreamer-1.0").join(name).exists()
}
