@echo off
setlocal

set PYTHONPATH=%~dp0packages;%PYTHONPATH%
set PIP_CACHE_DIR=%~dp0.pip-cache
set TEMP=%~dp0.temp
set TMP=%~dp0.temp

echo [Vision Inference Service] Starting Python inference service...
echo [Vision Inference Service] Python path: %PYTHONPATH%
echo.

python "%~dp0main.py"

endlocal
