@echo off
cd /d F:\20260227\tauri-app
set PATH=C:\Program Files\gstreamer\1.0\msvc_x86_64\bin;C:\Program Files\gstreamer\1.0\msvc_x86_64\lib\libproxy;%PATH%
set GIO_EXTRA_MODULES=
set GIO_USE_VFS=local
call npx tauri dev --features role-teacher -- --bin training-teaching-system > F:\20260227\tauri-dev-output.log 2>&1
echo EXIT_CODE=%ERRORLEVEL% >> F:\20260227\tauri-dev-output.log
