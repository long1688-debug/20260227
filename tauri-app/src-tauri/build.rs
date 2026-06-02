use std::env;
use std::fs;
use std::path::Path;

fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rustc-link-lib=legacy_stdio_definitions");
        println!("cargo:rustc-link-lib=dylib=msvcrt");
    }

    tauri_build::build()
}
