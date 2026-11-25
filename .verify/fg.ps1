Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class FG {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder sb, int max);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
}
"@
$fg = [FG]::GetForegroundWindow()
$pid2 = 0
[FG]::GetWindowThreadProcessId($fg, [ref]$pid2) | Out-Null
$sb = New-Object System.Text.StringBuilder 256
[FG]::GetWindowText($fg, $sb, 256) | Out-Null
"Foreground HWND=$fg PID=$pid2 Title=$($sb.ToString())"
"---visible windows of key procs---"
foreach ($name in @('training-teaching-student','srv3','training-teaching-system')) {
  Get-Process -Name $name -ErrorAction SilentlyContinue | ForEach-Object {
    $h = $_.MainWindowHandle
    $t = $_.MainWindowTitle
    $vis = [FG]::IsWindowVisible($h)
    "$name PID=$($_.Id) HWND=$h visible=$vis title='$t'"
  }
}
"---srv3 process---"
Get-Process -Name srv3 -ErrorAction SilentlyContinue | Select-Object Id,Path,StartTime | Format-List
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match 'srv' } | Select-Object ProcessName,Id,Path | Format-Table -AutoSize
