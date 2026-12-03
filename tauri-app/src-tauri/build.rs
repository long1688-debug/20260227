use std::env;
use std::fs;
use std::path::PathBuf;

// 录制专用 GStreamer DLL 清单（精简版）
#[cfg(target_os = "windows")]
const RECORDING_DLLS: &[&str] = &[
    // GLib 基础运行时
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
    // GStreamer 核心库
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
    // FFmpeg 库
    "avcodec-61.dll",
    "avfilter-10.dll",
    "avformat-61.dll",
    "avutil-59.dll",
    "swresample-5.dll",
    "swscale-8.dll",
    // 第三方库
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
    // 编解码器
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
    // 额外运行时
    "girepository-1.0-1.dll",
    "gstgl-1.0-0.dll",
    "gstinsertbin-1.0-0.dll",
    "gstcodecs-1.0-0.dll",
];

// 录制专用 GStreamer 插件清单
#[cfg(target_os = "windows")]
const RECORDING_PLUGINS: &[&str] = &[
    // 核心与基础
    "gstcoreelements.dll",
    "gstapp.dll",
    // 容器/封装
    "gstmatroska.dll",
    "gstqtdemux.dll",
    "gstisomp4.dll",
    "gstavi.dll",
    // 视频编解码
    "gstlibav.dll",
    "gstopenh264.dll",
    "gstx264.dll",
    "gstvideoparsersbad.dll",
    "gstvideoconvertscale.dll",
    "gstvideofilter.dll",
    "gstvideocrop.dll",
    "gstvideobox.dll",
    "gstvideorate.dll",
    // 音频编解码
    "gstaudioconvert.dll",
    "gstaudioresample.dll",
    "gstaudioparsers.dll",
    "gstwavenc.dll",
    "gstwavparse.dll",
    "gstvorbis.dll",
    "gstogg.dll",
    "gstflac.dll",
    "gstmpg123.dll",
    "gstlamemp3enc.dll",
    // 音频输出
    "gstwasapi.dll",
    "gstautoaudiosink.dll",
    "gstwasapi2.dll",
    // 视频输出
    "gstd3d11.dll",
    "gstgl.dll",
    // 格式检测
    "gsttypefindfunctions.dll",
];

// ============================================================================
// GStreamer 运行时插件清单（唯一真源 / Single Source of Truth）
//
// 该清单由 scripts/verify-gst-manifest.cjs 校验：脚本会扫描全部 Rust 源码中的
// ElementFactory::make("...") 与 parse_launch("...") 元素名，用 gst-inspect-1.0
// 反查每个元素由哪个插件 DLL 提供，并断言该 DLL 已列入本清单。
//
// 因此：
//   - 新增/更换 GStreamer 元素后，必须同步在本清单补上对应插件；
//   - 提交前运行 `node scripts/verify-gst-manifest.cjs` 可提前发现缺失；
//   - 本清单同时被 copy_gstreamer_dlls_to_target() 用于裁剪 target 目录，
//     未列入的插件不会被复制，也不会留在安装包中。
//
// 注意：uridecodebin / decodebin / playbin / autovideosink / autoaudiosink /
// typefind 等属于动态元素，会按实际流格式临时拉起插件，无法静态反查，
// 其依赖插件（gstplayback / gsttypefindfunctions / gstlibav 等）已显式列入下方清单。
// ============================================================================
#[cfg(target_os = "windows")]
const GST_RUNTIME_PLUGIN_MANIFEST: &[&str] = &[
    // 核心与基础
    "gstcoreelements.dll",
    "gstapp.dll",
    "gsttypefindfunctions.dll",
    // 播放与动态解码
    "gstplayback.dll",
    "gstencoding.dll",
    "gstsubparse.dll",
    // 容器 / 封装
    "gstmatroska.dll",
    "gstisomp4.dll",
    "gstavi.dll",
    "gstflv.dll",
    "gstasf.dll",
    "gstmultipart.dll",
    // 视频编解码与处理
    "gstlibav.dll",
    "gstopenh264.dll",
    "gstx264.dll",
    "gstvideoparsersbad.dll",
    "gstvideoconvertscale.dll",
    "gstvideofilter.dll",
    "gstvideofiltersbad.dll",
    "gstvideocrop.dll",
    "gstvideobox.dll",
    "gstvideorate.dll",
    "gstvideosignal.dll",
    "gstvideomixer.dll",
    "gstcompositor.dll",
    "gstinterleave.dll",
    "gstjpeg.dll",
    "gstpng.dll",
    // 音频编解码与处理
    "gstaudioconvert.dll",
    "gstaudioresample.dll",
    "gstaudioparsers.dll",
    "gstaudiorate.dll",
    "gstaudiomixer.dll",
    "gstaudiotestsrc.dll",
    "gstaudiobuffersplit.dll",
    "gstaudiolatency.dll",
    "gstaudiofx.dll",
    "gstaudiofxbad.dll",
    "gstvolume.dll",
    "gstlevel.dll",
    "gstspectrum.dll",
    "gstwavenc.dll",
    "gstwavparse.dll",
    "gstvorbis.dll",
    "gstogg.dll",
    "gstflac.dll",
    "gstmpg123.dll",
    "gstlame.dll",
    "gstopus.dll",
    "gstvoaacenc.dll",
    "gstspeex.dll",
    // 输出设备（Windows）
    "gstwasapi.dll",
    "gstwasapi2.dll",
    "gstd3d11.dll",
    "gstd3d12.dll",
    "gstdirectsoundsrc.dll",
    // 协议 / 网络（RTSP / RTMP / RTP）
    "gstrtsp.dll",
    "gstrtp.dll",
    "gstrtpmanager.dll",
    "gstrtmp.dll",
    "gstsoup.dll",
    "gsttcp.dll",
    "gstudp.dll",
    // 屏幕采集
    "gstwinscreencap.dll",
    "gstwinks.dll",
    // 特效 / 文本叠加
    "gsteffectv.dll",
    "gstequalizer.dll",
    "gstassrender.dll",
    "gstpango.dll",
    "gstoverlaycomposition.dll",
    "gstsegmentclip.dll",
    "gstshapewipe.dll",
    "gstsmpte.dll",
    "gstdebug.dll",
];

fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-lib=legacy_stdio_definitions");
        println!("cargo:rustc-link-lib=dylib=msvcrt");

        println!("cargo:rerun-if-env-changed=FFMPEG_DIR");
        println!("cargo:rerun-if-env-changed=FFMPEG_BIN_DIR");
        println!("cargo:rerun-if-env-changed=GSTREAMER_1_0_ROOT_X86_64");
        println!("cargo:rerun-if-env-changed=GSTREAMER_DIR");
        println!("cargo:rerun-if-env-changed=GSTREAMER_BUNDLE_MODE");

        // 复制 GStreamer gstlibav.dll 所需的 FFmpeg DLL
        copy_gst_ffmpeg_dlls();

        // 复制额外的 FFmpeg 依赖（如 postproc）
        if let Some(exe_dir) = get_target_dir() {
            if let Err(e) = copy_ffmpeg_dependency_dlls(&exe_dir) {
                println!("cargo:warning=Failed to copy FFmpeg dependency DLLs: {}", e);
            }
        }

        // 复制 GStreamer 运行时 DLL 到 target 目录（开发运行）
        copy_gstreamer_dlls_to_target();

        // 复制 GStreamer 运行时 DLL 到 src-tauri/gstreamer_dlls/（打包进安装程序）
        copy_gstreamer_dlls_for_bundle();
    }

    tauri_build::build()
}

/// 获取构建输出目录（target/<profile>）
#[cfg(target_os = "windows")]
fn get_target_dir() -> Option<PathBuf> {
    let out_dir = env::var("OUT_DIR").ok().map(PathBuf::from)?;
    // OUT_DIR 格式为 target/<profile>/build/<pkg>/out，向上 3 层到 target/<profile>
    out_dir.ancestors().nth(3).map(|p| p.to_path_buf())
}

/// GStreamer gstlibav.dll 依赖的 FFmpeg DLL 名称
#[cfg(target_os = "windows")]
const GST_FFMPEG_DLL_NAMES: &[&str] = &[
    "avcodec-61.dll",
    "avutil-59.dll",
    "avformat-61.dll",
    "avfilter-10.dll",
    "swresample-5.dll",
    "swscale-8.dll",
];

/// 从 GStreamer 安装目录复制 FFmpeg DLL 到构建输出目录。
/// gstlibav.dll 需要 GStreamer 编译版本的 avcodec/avutil 等。
#[cfg(target_os = "windows")]
fn copy_gst_ffmpeg_dlls() {
    let gst_bin = PathBuf::from(r"C:\Program Files\gstreamer\1.0\msvc_x86_64\bin");
    if !gst_bin.is_dir() {
        println!("cargo:warning=GStreamer bin directory not found, skipping FFmpeg DLL copy");
        return;
    }

    let exe_dir = match get_target_dir() {
        Some(d) => d,
        None => {
            println!("cargo:warning=Cannot determine target directory");
            return;
        }
    };

    for name in GST_FFMPEG_DLL_NAMES {
        let src = gst_bin.join(name);
        if src.is_file() {
            match fs::copy(&src, exe_dir.join(name)) {
                Ok(_) => println!(
                    "cargo:warning=Copied GStreamer FFmpeg DLL: {} -> {}",
                    name,
                    exe_dir.display()
                ),
                Err(e) => println!(
                    "cargo:warning=Failed to copy GStreamer FFmpeg DLL {}: {}",
                    name, e
                ),
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn copy_ffmpeg_dependency_dlls(exe_dir: &std::path::Path) -> Result<(), String> {
    for dir in ffmpeg_dependency_dirs() {
        if !dir.is_dir() {
            continue;
        }

        let mut copied = 0;
        for name in ["postproc-58.dll"] {
            let src = dir.join(name);
            if src.is_file() {
                fs::copy(&src, exe_dir.join(name))
                    .map_err(|e| format!("Failed to copy {}: {}", src.display(), e))?;
                println!(
                    "cargo:warning=Copied FFmpeg dependency DLL: {} -> {}",
                    name,
                    exe_dir.display()
                );
                copied += 1;
            }
        }

        if copied > 0 {
            return Ok(());
        }
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn ffmpeg_dependency_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Ok(dir) = env::var("FFMPEG_BIN_DIR") {
        dirs.push(PathBuf::from(dir));
    }

    if let Ok(dir) = env::var("FFMPEG_DIR") {
        let path = PathBuf::from(dir);
        dirs.push(path.join("bin"));
        dirs.push(path);
    }

    dirs.push(PathBuf::from(r"C:\ffmpeg\ffmpeg-7.0.2-gyan.dev\bin"));
    dirs.push(PathBuf::from(r"C:\ffmpeg\bin"));

    dirs
}

/// 复制 toolbar_native.exe 到 exe 同目录（方案A 独立进程）
///
/// 对应 tasks.md 11.1。toolbar_native 作为独立 bin target 编译到 target/<profile>/，
/// 复制到主 exe 同目录供 spawn_toolbar_native 查找。
/// TODO: 11.2 签名（复用 tauri.conf.json certificateThumbprint + signtool.exe）
#[cfg(target_os = "windows")]
fn copy_toolbar_native_exe(exe_dir: &std::path::Path) {
    let src = exe_dir.join("toolbar_native.exe");
    if src.is_file() {
        println!(
            "cargo:warning=toolbar_native.exe found at {}",
            src.display()
        );
        // 已在 exe 同目录，无需复制
        // TODO: 若需要签名，在此调用 signtool.exe
    } else {
        println!(
            "cargo:warning=toolbar_native.exe not found at {} (may not be built yet)",
            src.display()
        );
    }
}

/// 动态探测 GStreamer 安装根目录
/// 优先顺序：环境变量 -> 注册表 -> 常见默认路径
#[cfg(target_os = "windows")]
fn find_gstreamer_base() -> Option<PathBuf> {
    // 1. 环境变量
    if let Ok(dir) = env::var("GSTREAMER_1_0_ROOT_X86_64") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(dir) = env::var("GSTREAMER_DIR") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Some(p);
        }
    }

    // 2. 注册表（HKLM\SOFTWARE\GStreamer\1.0）
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(output) = std::process::Command::new("powershell")
            .arg("-NoProfile")
            .arg("-Command")
            .arg("(Get-ItemProperty -Path 'HKLM:\\SOFTWARE\\GStreamer\\1.0' -ErrorAction SilentlyContinue).InstallationPath")
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .output()
        {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                let p = PathBuf::from(&path_str);
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }

    // 3. 常见默认路径
    let defaults = [
        r"C:\Program Files\gstreamer\1.0\msvc_x86_64",
        r"C:\gstreamer\1.0\msvc_x86_64",
        r"C:\Program Files (x86)\gstreamer\1.0\msvc_x86_64",
    ];
    for d in &defaults {
        let p = PathBuf::from(d);
        if p.is_dir() {
            return Some(p);
        }
    }

    None
}

/// 复制 GStreamer 运行时 DLL 和插件到构建输出目录（target/release 或 target/debug）。
/// 仅用于开发阶段运行，确保 cargo run 时能找到 DLL。
#[cfg(target_os = "windows")]
fn copy_gstreamer_dlls_to_target() {
    let gst_base = match find_gstreamer_base() {
        Some(p) => p,
        None => {
            println!(
                "cargo:warning=GStreamer installation not found, skipping runtime copy to target"
            );
            return;
        }
    };
    let gst_bin = gst_base.join("bin");
    let gst_plugins = gst_base.join("lib").join("gstreamer-1.0");

    let exe_dir = match get_target_dir() {
        Some(d) => d,
        None => {
            println!("cargo:warning=Cannot determine target directory for GStreamer DLL copy");
            return;
        }
    };

    // 1. 复制 bin 目录下的所有 DLL（核心库 + 第三方依赖）
    if gst_bin.is_dir() {
        copy_dlls_from_dir(&gst_bin, &exe_dir, "target-bin");
    }

    // 2. 复制插件到 lib/gstreamer-1.0/ 子目录
    // 按 GST_RUNTIME_PLUGIN_MANIFEST 裁剪：GStreamer 官方发行版含 271 个插件（约 120MB），
    // 本项目实际只需要其中 74 个（约 12MB），其余（aws / rswebrtc / burn / quinn 等
    // 第三方云服务与渲染插件）既不会被加载，也不应进入安装包。
    if gst_plugins.is_dir() {
        let plugins_dest = exe_dir.join("lib").join("gstreamer-1.0");
        if let Err(e) = fs::create_dir_all(&plugins_dest) {
            println!(
                "cargo:warning=Failed to create GStreamer plugins directory {}: {}",
                plugins_dest.display(),
                e
            );
            return;
        }
        copy_selected_dlls(
            &gst_plugins,
            &plugins_dest,
            GST_RUNTIME_PLUGIN_MANIFEST,
            "target-plugins",
        );
        prune_unlisted_plugins(&plugins_dest, GST_RUNTIME_PLUGIN_MANIFEST);
    }
}

/// 删除目标插件目录中不在清单内的插件 DLL。
///
/// 历史版本的 copy_gstreamer_dlls_to_target() 曾整目录复制全部 271 个插件，
/// 切换为清单裁剪后这些残留文件不会被覆盖或清理，导致安装包体积无法下降。
/// 此函数只清理清单外的 .dll，缺失时可从本机 GStreamer 安装目录重新生成。
#[cfg(target_os = "windows")]
fn prune_unlisted_plugins(dest_dir: &std::path::Path, allowed: &[&str]) {
    let allowed_set: std::collections::HashSet<&str> = allowed.iter().copied().collect();
    let mut removed = 0;
    let mut freed: u64 = 0;

    let entries = match fs::read_dir(dest_dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.extension().map_or(false, |ext| ext == "dll") {
            continue;
        }
        let file_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n,
            None => continue,
        };
        if allowed_set.contains(file_name) {
            continue;
        }
        if let Ok(meta) = fs::metadata(&path) {
            freed += meta.len();
        }
        match fs::remove_file(&path) {
            Ok(_) => removed += 1,
            Err(e) => println!(
                "cargo:warning=Failed to remove unlisted plugin {}: {}",
                path.display(),
                e
            ),
        }
    }

    if removed > 0 {
        println!(
            "cargo:warning=GStreamer target-plugins: 已清理清单外插件 {} 个，释放 {:.1} MB",
            removed,
            freed as f64 / 1024.0 / 1024.0
        );
    }
}

/// 复制 GStreamer 运行时 DLL 和插件到 src-tauri/gstreamer_dlls/，
/// 使 Tauri 打包时通过 resources 或 sidecar 自动包含进安装程序。
///
/// 模式选择（通过环境变量控制）：
/// - GSTREAMER_BUNDLE_MODE=full        : 复制所有 bin DLL + 所有插件（默认，约 4.8GB）
/// - GSTREAMER_BUNDLE_MODE=minimal     : 仅复制最小清单（约 200-400MB）
/// - GSTREAMER_BUNDLE_MODE=recording   : 仅复制录制必需 DLL（新增，约 80-150MB）
///
/// 注意：如果 gstreamer_dlls/ 目录已存在，则跳过复制，保留手动精简的文件。
#[cfg(target_os = "windows")]
fn copy_gstreamer_dlls_for_bundle() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR")
        .ok()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let bundle_dir = manifest_dir.join("gstreamer_dlls");

    let bundle_mode = env::var("GSTREAMER_BUNDLE_MODE").unwrap_or_else(|_| "full".to_string());
    let is_minimal = bundle_mode == "minimal";
    let is_recording = bundle_mode == "recording";

    // full 模式下若 gstreamer_dlls/ 已存在则跳过复制（保留手动精简的文件）；
    // minimal / recording 模式下必须按清单重新同步，否则历史版本遗留的旧清单
    // 会让随包分发的插件与 GST_RUNTIME_PLUGIN_MANIFEST 脱节（缺插件 → 运行时静默失败）。
    if bundle_dir.exists() && !is_minimal && !is_recording {
        println!("cargo:warning=GStreamer bundle directory already exists, skipping copy");
        return;
    }

    let gst_base = match find_gstreamer_base() {
        Some(p) => p,
        None => {
            println!("cargo:warning=GStreamer installation not found, skipping bundle copy");
            return;
        }
    };
    let gst_bin = gst_base.join("bin");
    let gst_plugins = gst_base.join("lib").join("gstreamer-1.0");

    let bin_dest = bundle_dir.join("bin");
    let plugins_dest = bundle_dir.join("lib").join("gstreamer-1.0");

    if is_recording {
        println!("cargo:warning=GStreamer bundle mode: RECORDING (仅录制必需 DLL，约 80-150MB)");
    } else if is_minimal {
        println!("cargo:warning=GStreamer bundle mode: MINIMAL (仅复制必要 DLL 和插件)");
    } else {
        println!("cargo:warning=GStreamer bundle mode: FULL (复制所有 DLL 和插件，体积较大)");
    }

    // 1. 复制 bin DLL
    if gst_bin.is_dir() {
        if let Err(e) = fs::create_dir_all(&bin_dest) {
            println!(
                "cargo:warning=Failed to create bundle bin directory {}: {}",
                bin_dest.display(),
                e
            );
            return;
        }
        if is_recording {
            // 使用录制专用清单
            copy_selected_dlls(&gst_bin, &bin_dest, &RECORDING_DLLS, "bundle-recording");
        } else if is_minimal {
            copy_selected_dlls(&gst_bin, &bin_dest, &GST_MINIMAL_DLLS, "bundle-bin-minimal");
        } else {
            copy_dlls_from_dir(&gst_bin, &bin_dest, "bundle-bin");
        }
    }

    // 2. 复制插件
    if gst_plugins.is_dir() {
        if let Err(e) = fs::create_dir_all(&plugins_dest) {
            println!(
                "cargo:warning=Failed to create bundle plugins directory {}: {}",
                plugins_dest.display(),
                e
            );
            return;
        }
        if is_recording {
            // 使用录制专用插件清单
            copy_selected_dlls(
                &gst_plugins,
                &plugins_dest,
                &RECORDING_PLUGINS,
                "bundle-recording-plugins",
            );
        } else if is_minimal {
            // 与 target 目录共用同一份唯一真源清单，避免两处清单不一致
            copy_selected_dlls(
                &gst_plugins,
                &plugins_dest,
                GST_RUNTIME_PLUGIN_MANIFEST,
                "bundle-plugins-minimal",
            );
            prune_unlisted_plugins(&plugins_dest, GST_RUNTIME_PLUGIN_MANIFEST);
        } else {
            copy_dlls_from_dir(&gst_plugins, &plugins_dest, "bundle-plugins");
        }
    }

    // 3. 【已移除】不再把 bin DLL 复制到 src-tauri/ 根目录。
    // GStreamer DLL 统一通过 gstreamer_dlls/ 目录随包分发，运行时由 main.rs 中
    // setup_bundled_gstreamer() 把 gstreamer_dlls/bin 加入 PATH，避免与根目录自定义 DLL 重复打包。
    // 根目录 (*.dll 资源) 只保留项目自定义 DLL（MRCamera.dll、VCAM 等），两者互不重叠。

    // 4. 创建 marker 文件，供运行时判断是否需要设置 GST_PLUGIN_PATH
    let marker = bundle_dir.join(".gstreamer_bundled");
    if let Err(e) = fs::write(&marker, if is_minimal { "minimal" } else { "full" }) {
        println!(
            "cargo:warning=Failed to write bundle marker {}: {}",
            marker.display(),
            e
        );
    }
}

/// 从源目录复制所有 .dll 文件到目标目录，跳过已存在且未更新的文件。
#[cfg(target_os = "windows")]
fn copy_dlls_from_dir(src_dir: &std::path::Path, dest_dir: &std::path::Path, label: &str) {
    let mut copied = 0;
    let mut skipped = 0;
    let mut failed = 0;

    let entries = match fs::read_dir(src_dir) {
        Ok(e) => e,
        Err(e) => {
            println!(
                "cargo:warning=Cannot read GStreamer {} directory {}: {}",
                label,
                src_dir.display(),
                e
            );
            return;
        }
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().map_or(false, |ext| ext == "dll") {
            let file_name = match path.file_name() {
                Some(n) => n,
                None => continue,
            };
            let dest = dest_dir.join(file_name);

            // 只有当目标不存在或源文件更新时才复制
            let should_copy = match (fs::metadata(&path), fs::metadata(&dest)) {
                (Ok(src_meta), Ok(dest_meta)) => {
                    match (src_meta.modified(), dest_meta.modified()) {
                        (Ok(src_time), Ok(dest_time)) => src_time > dest_time,
                        _ => true,
                    }
                }
                _ => true,
            };

            if should_copy {
                match fs::copy(&path, &dest) {
                    Ok(_) => copied += 1,
                    Err(e) => {
                        failed += 1;
                        println!(
                            "cargo:warning=Failed to copy {} to {}: {}",
                            path.display(),
                            dest.display(),
                            e
                        );
                    }
                }
            } else {
                skipped += 1;
            }
        }
    }

    println!(
        "cargo:warning=GStreamer {}: copied={}, skipped={}, failed={}",
        label, copied, skipped, failed
    );
}

/// 从清单中选择性复制 DLL/插件文件
#[cfg(target_os = "windows")]
fn copy_selected_dlls(
    src_dir: &std::path::Path,
    dest_dir: &std::path::Path,
    allowed: &[&str],
    label: &str,
) {
    let mut copied = 0;
    let mut skipped = 0;
    let mut failed = 0;
    let allowed_set: std::collections::HashSet<&str> = allowed.iter().copied().collect();

    let entries = match fs::read_dir(src_dir) {
        Ok(e) => e,
        Err(e) => {
            println!(
                "cargo:warning=Cannot read GStreamer {} directory {}: {}",
                label,
                src_dir.display(),
                e
            );
            return;
        }
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().map_or(false, |ext| ext == "dll") {
            let file_name = match path.file_name().and_then(|n| n.to_str()) {
                Some(n) => n,
                None => continue,
            };

            if !allowed_set.contains(file_name) {
                skipped += 1;
                continue;
            }

            let dest = dest_dir.join(file_name);
            let should_copy = match (fs::metadata(&path), fs::metadata(&dest)) {
                (Ok(src_meta), Ok(dest_meta)) => {
                    match (src_meta.modified(), dest_meta.modified()) {
                        (Ok(src_time), Ok(dest_time)) => src_time > dest_time,
                        _ => true,
                    }
                }
                _ => true,
            };

            if should_copy {
                match fs::copy(&path, &dest) {
                    Ok(_) => copied += 1,
                    Err(e) => {
                        failed += 1;
                        println!(
                            "cargo:warning=Failed to copy {} to {}: {}",
                            path.display(),
                            dest.display(),
                            e
                        );
                    }
                }
            } else {
                skipped += 1;
            }
        }
    }

    println!(
        "cargo:warning=GStreamer {}: copied={}, skipped={}, failed={}",
        label, copied, skipped, failed
    );
}

/// 最小化 GStreamer bin DLL 清单（用于无 GStreamer 的目标机）
#[cfg(target_os = "windows")]
const GST_MINIMAL_DLLS: &[&str] = &[
    // GLib 基础运行时
    "glib-2.0-0.dll",
    "gobject-2.0-0.dll",
    "gmodule-2.0-0.dll",
    "gthread-2.0-0.dll",
    "gio-2.0-0.dll",
    "intl-8.dll",
    "iconv-2.dll",
    "ffi-7.dll",
    "pcre2-8-0.dll",
    "proxy-1.dll",
    "psl-5.dll",
    "z-1.dll",
    // GStreamer 核心库
    "gstreamer-1.0-0.dll",
    "gstbase-1.0-0.dll",
    "gstapp-1.0-0.dll",
    "gstaudio-1.0-0.dll",
    "gstvideo-1.0-0.dll",
    "gstpbutils-1.0-0.dll",
    "gsttag-1.0-0.dll",
    "gstriff-1.0-0.dll",
    "gstrtp-1.0-0.dll",
    "gstrtsp-1.0-0.dll",
    "gstsdp-1.0-0.dll",
    "gstnet-1.0-0.dll",
    "gstcontroller-1.0-0.dll",
    "gstfft-1.0-0.dll",
    "gstallocators-1.0-0.dll",
    "gstmpegts-1.0-0.dll",
    "gstcodecparsers-1.0-0.dll",
    "gstadaptivedemux-1.0-0.dll",
    "gstdxva-1.0-0.dll",
    "gstmse-1.0-0.dll",
    "gstd3d11-1.0-0.dll",
    "gstd3d12-1.0-0.dll",
    "gstd3dshader-1.0-0.dll",
    "gstisoff-1.0-0.dll",
    // FFmpeg 库（gstlibav 所需）
    "avcodec-61.dll",
    "avfilter-10.dll",
    "avformat-61.dll",
    "avutil-59.dll",
    "swresample-5.dll",
    "swscale-8.dll",
    // 常用第三方库
    "libssl-3-x64.dll",
    "libcrypto-3-x64.dll",
    "libcurl.dll",
    "nghttp2.dll",
    "soup-3.0-0.dll",
    "xml2-16.dll",
    "sqlite3-0.dll",
    "json-glib-1.0-0.dll",
    "orc-0.4-0.dll",
    "libexpat.dll",
    "fontconfig-1.dll",
    "freetype-6.dll",
    "png16.dll",
    "jpeg8.dll",
    "turbojpeg.dll",
    "bz2.dll",
    "pixman-1-0.dll",
    "cairo-2.dll",
    "cairo-gobject-2.dll",
    "harfbuzz.dll",
    "pango-1.0-0.dll",
    "pangocairo-1.0-0.dll",
    "pangoft2-1.0-0.dll",
    "pangowin32-1.0-0.dll",
    "rsvg-2-2.dll",
    "gdk_pixbuf-2.0-0.dll",
    "epoxy-0.dll",
    "graphene-1.0-0.dll",
    "fmt.dll",
    "accesskit-c-0.17.dll",
    "fribidi-0.dll",
    "libgcc_s_seh-1.dll",
    "libstdc++-6.dll",
    "libwinpthread-1.dll",
    // 音视频编解码器
    "openh264-7.dll",
    "x264-164.dll",
    "x265.dll",
    "opus-0.dll",
    "ogg-0.dll",
    "vorbis-0.dll",
    "vorbisenc-2.dll",
    "vorbisfile-3.dll",
    "theora-0.dll",
    "theoradec-1.dll",
    "theoraenc-1.dll",
    "speex-1.dll",
    "FLAC-8.dll",
    "mp3lame-0.dll",
    "libmpg123-1.dll",
    "sbc-1.dll",
    "wavpack.dll",
    "tag.dll",
    "lcevc_dec_api.dll",
    "lcevc_dec_legacy.dll",
    "lcevc_dec_pipeline_cpu.dll",
    "lcevc_dec_pipeline_legacy.dll",
    "vvdec.dll",
    "SvtAv1Enc.dll",
    "SvtJpegxs.dll",
    "dav1d.dll",
    "dca-0.dll",
    "dv-4.dll",
    "dvdnav-4.dll",
    "dvdread-8.dll",
    "ass-9.dll",
    "ltc-11.dll",
    "spandsp-0.dll",
    "srt.dll",
    "srtp2-1.dll",
    "nice-10.dll",
    "rtmp-1.dll",
    "zbar-0.dll",
    "tiff-6.dll",
    "openjp2.dll",
    "opencore-amrnb-0.dll",
    "opencore-amrwb-0.dll",
    "vo-aacenc-0.dll",
    // 额外运行时
    "girepository-1.0-1.dll",
    "ges-1.0-0.dll",
    "gstcheck-1.0-0.dll",
    "gstcuda-1.0-0.dll",
    "gstgl-1.0-0.dll",
    "gstinsertbin-1.0-0.dll",
    "gstphotography-1.0-0.dll",
    "gstplay-1.0-0.dll",
    "gstplayer-1.0-0.dll",
    "gsttranscoder-1.0-0.dll",
    "gsturidownloader-1.0-0.dll",
    "gstvalidate-1.0-0.dll",
    "gstwebrtc-1.0-0.dll",
    "gstwebrtcnice-1.0-0.dll",
    "gstwinrt-1.0-0.dll",
    "gstrtspserver-1.0-0.dll",
    "gstsctp-1.0-0.dll",
    "gstanalytics-1.0-0.dll",
    "gstbasecamerabinsrc-1.0-0.dll",
    "gstcodecs-1.0-0.dll",
];
