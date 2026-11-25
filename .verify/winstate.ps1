Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32 {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr hWnd, int nIndex);
  public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
Add-Type -AssemblyName System.Windows.Forms
$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit }
$h = $p.MainWindowHandle
$r = New-Object Win32+RECT
[Win32]::GetWindowRect($h, [ref]$r) | Out-Null
$GWLP_EXSTYLE = -20
$WS_EX_TOPMOST = 0x8
$ex = [Win32]::GetWindowLong($h, $GWLP_EXSTYLE)
$isTopmost = ($ex -band $WS_EX_TOPMOST) -ne 0
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"WindowRect: L=$($r.Left) T=$($r.Top) R=$($r.Right) B=$($r.Bottom)  W=$($r.Right-$r.Left) H=$($r.Bottom-$r.Top)"
"Screen: W=$($bounds.Width) H=$($bounds.Height)"
"IsFullscreen(cover screen): $(($r.Left -le $bounds.Left -and $r.Top -le $bounds.Top -and $r.Right -ge $bounds.Right -and $r.Bottom -ge $bounds.Bottom))"
"IsTopmost: $isTopmost"
