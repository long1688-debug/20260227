@echo off
echo 正在修复Git nul文件问题...
echo.

:: 切换到仓库目录
cd /d "f:\20260227"

:: 从Git索引中移除nul文件
echo 正在从Git索引中移除nul文件...
"C:\Program Files\Git\bin\git.exe" update-index --remove nul

:: 检查是否成功
echo.
echo 操作完成！
echo.
"C:\Program Files\Git\bin\git.exe" status

echo.
echo 按任意键退出...
pause >nul
