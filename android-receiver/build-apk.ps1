$env:JAVA_HOME = "F:\Android\Android Studio\jbr"
$env:ANDROID_HOME = "C:\Users\15719\AppData\Local\Android\Sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$env:PATH = "$env:JAVA_HOME\bin;$env:PATH"

Set-Location "F:\20260227\android-receiver\android"

& "$env:JAVA_HOME\bin\java.exe" -classpath "F:\20260227\android-receiver\android\gradle\wrapper\gradle-wrapper.jar" org.gradle.wrapper.GradleWrapperMain assembleDebug --no-daemon *>&1 | Out-File -FilePath "F:\20260227\android-receiver\build-output.log" -Encoding UTF8

"EXIT=$LASTEXITCODE" | Out-File -FilePath "F:\20260227\android-receiver\build-output.log" -Append -Encoding UTF8
