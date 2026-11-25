Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class FWin2 {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
}
"@
$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
[FWin2]::ShowWindow($p.MainWindowHandle, 9) | Out-Null
[FWin2]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 500
# 焦点已在学号框（青色高亮）：全选重填学号 -> Tab -> 身份证 -> Enter
[System.Windows.Forms.SendKeys]::SendWait("^aTEST001{TAB}110101199001011234{ENTER}")
'SENDKEYS2_DONE'