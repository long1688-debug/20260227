@echo off
taskkill /F /IM node.exe 2>nul
cd /d f:\20260227\tauri-app
npm run tauri:dev
