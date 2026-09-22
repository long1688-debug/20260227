@echo off
echo 正在添加防火墙规则...
netsh advfirewall firewall add rule name="ShiXun-MJPEG-19000" dir=in action=allow protocol=TCP localport=19000
echo.
echo 防火墙规则已添加: 19000 端口 (MJPEG流)
echo.
pause
