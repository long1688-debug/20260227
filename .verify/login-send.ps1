Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class FWin {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
}
"@

$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
$h = $p.MainWindowHandle
[FWin]::ShowWindow($h, 9) | Out-Null   # SW_RESTORE
[FWin]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 500
$fg = [FWin]::GetForegroundWindow()
$fgpid = 0
[FWin]::GetWindowThreadProcessId($fg, [ref]$fgpid) | Out-Null
"ForegroundPid=$fgpid targetPid=$($p.Id)"

# 点击学号输入框（登录卡片垂直居中，估点坐标）
$x = 900; $y = 510
[System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point($x, $y)
$mdown = New-Object System.Windows.Forms.MouseEventArgs([System.Windows.Forms.MouseButtons]::Left, 1, $x, $y, 0)
# 简单鼠标点击：使用 user32 mouse_event
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class MM {
  [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);
}
"@
[MM]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)  # LEFTDOWN
Start-Sleep -Milliseconds 80
[MM]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)  # LEFTUP
Start-Sleep -Milliseconds 400

# 输入学号 + Tab + 身份证号 + Enter
[System.Windows.Forms.SendKeys]::SendWait("TEST001{TAB}110101199001011234{ENTER}")
'SENDKEYS_DONE'