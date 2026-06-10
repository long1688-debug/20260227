@echo off
set SAFE_RM_PROTECTION_FLAG=
set SAFE_RM_ALLOWED_PATH=
set SAFE_RM_DENIED_PATH=
cd f:\20260227\tauri-app\src-tauri
cargo check --bin training-teaching-server 2>&1 | findstr /C:"error[E0716]" /C:"error[E0599]" /B
