# UIA 探测 WebView2 内输入框
param([string]$Mode = 'probe')
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
if (-not $root) { 'NO-UIA-ROOT'; exit 1 }

$edits = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants,
  (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,
   [System.Windows.Automation.ControlType]::Edit)))
"EditCount=$($edits.Count)"
for ($i = 0; $i -lt $edits.Count; $i++) {
  $e = $edits.Item($i)
  $name = $e.Current.Name
  $aid = $e.Current.AutomationId
  $cls = $e.Current.ClassName
  $isOffscreen = $e.Current.IsOffscreen
  $vp = $null
  try {
    $vp = $e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
  } catch {}
  $val = ''
  if ($vp) { $val = $vp.Current.Value }
  "EDIT[$i] Name='$name' AID='$aid' Class='$cls' Offscreen=$isOffscreen Val='$val'"
}