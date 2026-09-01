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
            // 复制 toolbar_native.exe 到 exe 同目录（方案A 独立进程）
            copy_toolbar_native_exe(&exe_dir);
        }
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
        println!("cargo:warning=toolbar_native.exe found at {}", src.display());
        // 已在 exe 同目录，无需复制
        // TODO: 若需要签名，在此调用 signtool.exe
    } else {
        println!("cargo:warning=toolbar_native.exe not found at {} (may not be built yet)", src.display());
    }
}
