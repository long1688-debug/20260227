use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-lib=legacy_stdio_definitions");
        println!("cargo:rustc-link-lib=dylib=msvcrt");

        // 复制 MediaLib DLL 文件到输出目录
        if let Err(e) = copy_medialib_dlls() {
            println!("cargo:warning=Failed to copy MediaLib DLLs: {}", e);
        }

        // 设置 MediaLib 链接路径（使用绝对路径）
        if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
            let lib_path = Path::new(&manifest_dir)
                .join("../../MediaLib/lib")
                .canonicalize()
                .unwrap_or_else(|_| PathBuf::from("../../MediaLib/lib"));
            println!("cargo:rustc-link-search=native={}", lib_path.display());
        }
        println!("cargo:rustc-link-lib=dylib=MediaCoreX");
    }

    tauri_build::build()
}

#[cfg(target_os = "windows")]
fn copy_medialib_dlls() -> Result<(), String> {
    // 获取 Cargo.toml 所在目录（src-tauri）
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?;

    // 获取目标目录（target/debug 或 target/release）
    let target_dir = env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("target"));

    // 获取构建配置（debug 或 release）
    let profile = env::var("PROFILE").map_err(|e| e.to_string())?;

    // 可执行文件所在目录（最终目标目录）
    let exe_dir = target_dir.join(profile);

    println!("cargo:warning=Target directory for DLLs: {}", exe_dir.display());

    // 源 DLL 路径（绝对路径，从 manifest_dir 向上查找）
    let medialib_bin = Path::new(&manifest_dir)
        .join("../../MediaLib/bin")
        .canonicalize()
        .map_err(|e| format!("无法解析 MediaLib 路径: {}", e))?;

    println!("cargo:warning=Source MediaLib directory: {}", medialib_bin.display());

    // 需要复制的 DLL 文件列表
    let dll_files = [
        "MediaCoreX.dll",
        "avcodec-61.dll",
        "avformat-61.dll",
        "avutil-59.dll",
        "libcurl.dll",
        "libyuv.dll",
        "swresample-5.dll",
        "swscale-8.dll",
        "zlib.dll",
    ];

    for dll in &dll_files {
        let src = medialib_bin.join(dll);
        let dst = exe_dir.join(dll);

        if src.exists() {
            match fs::copy(&src, &dst) {
                Ok(_) => println!("cargo:warning=Copied MediaLib DLL: {} -> {}", dll, exe_dir.display()),
                Err(e) => println!("cargo:warning=Failed to copy {}: {}", dll, e),
            }
        } else {
            println!("cargo:warning=MediaLib DLL not found: {}", src.display());
        }
    }

    // 复制 MediaCoreX 子目录中的 DLL 文件到目标目录根目录
    let medialib_subdir = medialib_bin.join("MediaCoreX");

    if medialib_subdir.exists() {
        let subdir_dlls = [
            "h264_qsv_encoder.dll",
            "hi_mjpeg_dec_w64.dll",
            "libavserver_MT.dll",
            "libmrsoap.dll",
            "MRCamera.dll",
            "VCAM_x64.dll",
            "VCAM_x86.dll",
            "wgc.dll",
            "xvidcore.dll",
        ];

        for dll in &subdir_dlls {
            let src = medialib_subdir.join(dll);
            let dst = exe_dir.join(dll);

            if src.exists() {
                match fs::copy(&src, &dst) {
                    Ok(_) => println!("cargo:warning=Copied MediaCoreX subdir DLL: {} -> {}", dll, exe_dir.display()),
                    Err(e) => println!("cargo:warning=Failed to copy {}: {}", dll, e),
                }
            } else {
                println!("cargo:warning=MediaCoreX subdir DLL not found: {}", src.display());
            }
        }
    } else {
        println!("cargo:warning=MediaCoreX subdirectory not found: {}", medialib_subdir.display());
    }

    Ok(())
}
