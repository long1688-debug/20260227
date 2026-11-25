Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class MM4 {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
}
"@

$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
[MM4]::ShowWindow($p.MainWindowHandle, 9) | Out-Null
[MM4]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 400
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)

function Focus-Edit([string]$name) {
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $field = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
  if (-not $field) { "NO-FIELD:$name"; return $false }
  try {
    $field.SetFocus()
    "FOCUS:$name"
    return $true
  } catch {
    "FOCUS-FAIL:$name $($_.Exception.Message)"
    return $false
  }
}

Focus-Edit '学号'
Start-Sleep -Milliseconds 500
[System.Windows.Forms.SendKeys]::SendWait("^a")
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("TEST001")
Start-Sleep -Milliseconds 400

Focus-Edit '身份证号'
Start-Sleep -Milliseconds 500
[System.Windows.Forms.SendKeys]::SendWait("^a")
Start-Sleep -Milliseconds 300
[System.Windows.Forms.SendKeys]::SendWait("110101199001011234")
Start-Sleep -Milliseconds 400

# 提交：聚焦到按钮并 Space/Enter
$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '登录并开始考试')
$btn = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
if ($btn) {
  try { $btn.SetFocus(); 'FOCUS-BTN' } catch { 'FOCUS-BTN-FAIL' }
  Start-Sleep -Milliseconds 300
  [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
  'ENTER-SENT'
} else { 'BTN-NOT-FOUND' }