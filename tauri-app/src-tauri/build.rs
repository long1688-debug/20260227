use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-lib=legacy_stdio_definitions");
        println!("cargo:rustc-link-lib=dylib=msvcrt");

        println!("cargo:rerun-if-env-changed=FFMPEG_DIR");
        println!("cargo:rerun-if-env-changed=FFMPEG_BIN_DIR");

        // 复制 GStreamer gstlibav.dll 所需的 FFmpeg DLL
        copy_gst_ffmpeg_dlls();

        // 复制额外的 FFmpeg 依赖（如 postproc）
        if let Some(exe_dir) = get_target_dir() {
            if let Err(e) = copy_ffmpeg_dependency_dlls(&exe_dir) {
                println!("cargo:warning=Failed to copy FFmpeg dependency DLLs: {}", e);
            }
        }

        // 复制 GStreamer 运行时 DLL（解决打包后 gstapp-1.0-0.dll 等缺失问题）
        copy_gstreamer_dlls();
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

/// 复制 GStreamer 运行时 DLL 和插件到构建输出目录。
/// 在 Windows 打包时自动收集 GStreamer 核心库和插件，解决运行时找不到 DLL 的问题。
#[cfg(target_os = "windows")]
fn copy_gstreamer_dlls() {
    let gst_base = PathBuf::from(r"C:\Program Files\gstreamer\1.0\msvc_x86_64");
    let gst_bin = gst_base.join("bin");
    let gst_plugins = gst_base.join("lib").join("gstreamer-1.0");

    if !gst_base.is_dir() {
        println!(
            "cargo:warning=GStreamer installation not found at {}, skipping runtime copy",
            gst_base.display()
        );
        return;
    }

    let exe_dir = match get_target_dir() {
        Some(d) => d,
        None => {
            println!("cargo:warning=Cannot determine target directory for GStreamer DLL copy");
            return;
        }
    };

    // 1. 复制 bin 目录下的所有 DLL（核心库 + 第三方依赖）
    if gst_bin.is_dir() {
        copy_dlls_from_dir(&gst_bin, &exe_dir, "bin");
    }

    // 2. 复制插件到 lib/gstreamer-1.0/ 子目录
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
        copy_dlls_from_dir(&gst_plugins, &plugins_dest, "plugins");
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
