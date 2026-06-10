@echo off
echo Fixing Git nul file issue...
echo.

cd /d "f:\20260227"

"C:\Program Files\Git\bin\git.exe" update-index --remove nul

echo.
echo Operation completed!
echo.
"C:\Program Files\Git\bin\git.exe" status

echo.
echo Press any key to exit...
pause >nul
