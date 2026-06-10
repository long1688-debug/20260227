@echo off
setlocal
set SAFE_RM_ALLOWED_PATH=
set SAFE_RM_DENIED_PATH=
set SAFE_RM_PROTECTION_FLAG=
set SAFE_RM_AUTO_ADD_TEMP=
cd /d "f:\20260227\server"
node server.js
endlocal
