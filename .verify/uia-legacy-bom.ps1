Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)

function Try-LegacySet([string]$name, [string]$val) {
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $field = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
  if (-not $field) { "NO-FIELD:$name"; return }
  $patterns = $field.GetSupportedPatterns()
  "FIELD:$name patterns: " + (($patterns | ForEach-Object { $_.ProgrammaticName }) -join ', ')
  try {
    $lp = $field.GetCurrentPattern([System.Windows.Automation.LegacyIAccessiblePattern]::Pattern)
    "  legacy value before: '$($lp.Current.Value)'"
    $lp.SetValue($val)
    "  legacy SET OK: $val"
  } catch {
    "  legacy FAIL: $($_.Exception.Message)"
  }
}

Try-LegacySet '学号' 'TEST001'
Try-LegacySet '身份证号' '110101199001011234'

# 重新读取当前值确认
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '学号')
$f = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
if ($f) { "FINAL 学号 legacy value: '$($f.GetCurrentPattern([System.Windows.Automation.LegacyIAccessiblePattern]::Pattern).Current.Value)'" }