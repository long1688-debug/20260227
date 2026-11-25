Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class MM3 {
  [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
}
"@

$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
[MM3]::ShowWindow($p.MainWindowHandle, 9) | Out-Null
[MM3]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 400
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)

function Fill-Edit([string]$name, [string]$val) {
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $field = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
  if (-not $field) { "NO-FIELD:$name"; return $false }
  $r = $field.Current.BoundingRectangle
  $cx = [int]($r.X + $r.Width / 2); $cy = [int]($r.Y + $r.Height / 2)
  "FIELD:$name rect=($([int]$r.X),$([int]$r.Y),$([int]$r.Width)x$([int]$r.Height)) click=($cx,$cy)"
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point($cx, $cy)
  [MM3]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 80
  [MM3]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 400
  [System.Windows.Forms.SendKeys]::SendWait("^a"); Start-Sleep -Milliseconds 200
  [System.Windows.Forms.SendKeys]::SendWait($val); Start-Sleep -Milliseconds 250
  return $true
}

Fill-Edit '学号' 'TEST001'
Fill-Edit '身份证号' '110101199001011234'

# 点击登录按钮
$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '登录并开始考试')
$btn = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
if ($btn) {
  $r = $btn.Current.BoundingRectangle
  $cx = [int]($r.X + $r.Width / 2); $cy = [int]($r.Y + $r.Height / 2)
  "BTN rect=($([int]$r.X),$([int]$r.Y),$([int]$r.Width)x$([int]$r.Height)) click=($cx,$cy)"
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point($cx, $cy)
  [MM3]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 80
  [MM3]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
  'BTN-CLICKED'
} else { 'BTN-NOT-FOUND' }