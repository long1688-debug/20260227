$command = @'
taskkill /F /IM node.exe 2>$null
Set-Location "f:\20260227\tauri-app"
npm run tauri:dev
'@

$bytes = [System.Text.Encoding]::Unicode.GetBytes($command)
$encodedCommand = [Convert]::ToBase64String($bytes)

Start-Process powershell.exe -ArgumentList "-EncodedCommand", $encodedCommand -NoNewWindow
