Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$p = Get-Process -Name training-teaching-student -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $p) { 'NO-PROC'; exit 1 }
$root = [System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
if (-not $root) { 'NO-UIA-ROOT'; exit 1 }

# 枚举窗口内所有 Button 与文本元素（含权限气泡）
$btnCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
$btns = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $btnCond)
"BTN-COUNT=$($btns.Count)"
for ($i = 0; $i -lt $btns.Count; $i++) { "BTN[$i] Name='$($btns.Item($i).Current.Name)' Off=$($btns.Item($i).Current.IsOffscreen)" }

# 枚举所有文本
$txtCond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
$txts = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $txtCond)
"TXT-COUNT=$($txts.Count)"
for ($i = 0; $i -lt $txts.Count; $i++) { $t = $txts.Item($i).Current.Name; if ($t -match '相机|允许|阻止|http') { "TXT[$i]='$t' Off=$($txts.Item($i).Current.IsOffscreen)" } }