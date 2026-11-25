Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
if (-not $root) { 'NO-UIA-ROOT'; exit 1 }

function Set-Edit([string]$name, [string]$val) {
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $field = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
  if (-not $field) { "NO-FIELD:$name"; return $false }
  $vp = $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
  if (-not $vp) { "NO-VP:$name"; return $false }
  $vp.SetValue($val)
  "SET:$name=$val"
  return $true
}

Set-Edit '学号' 'TEST001'
Start-Sleep -Milliseconds 300
Set-Edit '身份证号' '110101199001011234'
Start-Sleep -Milliseconds 300

# 查找登录按钮并点击（InvokePattern）
$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '登录并开始考试')
$btn = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
if ($btn) {
  "BTN-FOUND: $($btn.Current.ControlType.ProgrammaticName)"
  try {
    $ip = $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $ip.Invoke()
    'BTN-INVOKED'
  } catch {
    "BTN-INVOKE-FAIL: $($_.Exception.Message)"
    # fallback：点击按钮中心
    $r = $btn.Current.BoundingRectangle
    $cx = [int]($r.X + $r.Width / 2); $cy = [int]($r.Y + $r.Height / 2)
    Add-Type -AssemblyName System.Windows.Forms
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public class MM2 { [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e); }
"@
    [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point($cx, $cy)
    [MM2]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 80
    [MM2]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
    "BTN-CLICKED:$cx,$cy"
  }
} else {
  # 按钮可能不是 Name 匹配，枚举按钮
  $btnCond2 = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
  $btns = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $btnCond2)
  "BTN-COUNT=$($btns.Count)"
  for ($i = 0; $i -lt $btns.Count; $i++) { "BTN[$i] Name='$($btns.Item($i).Current.Name)'" }
}