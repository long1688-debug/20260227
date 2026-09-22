$env:PATH = "C:\Program Files\nodejs;$env:PATH"
Set-Location "F:\20260227\android-receiver"
npx vite build 2>&1 | Out-File -FilePath "F:\20260227\android-receiver\build-frontend.log" -Encoding UTF8
