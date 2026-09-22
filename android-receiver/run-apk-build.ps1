$env:JAVA_HOME = "F:\Android\Android Studio\jbr"
$env:ANDROID_HOME = "C:\Users\15719\AppData\Local\Android\Sdk"
$env:ANDROID_SDK_ROOT = "C:\Users\15719\AppData\Local\Android\Sdk"
$env:PATH = "$env:JAVA_HOME\bin;$env:ANDROID_HOME\platform-tools;$env:PATH"
Set-Location "F:\20260227\android-receiver\android"
& java -classpath "gradle\wrapper\gradle-wrapper.jar" org.gradle.wrapper.GradleWrapperMain assembleDebug --no-daemon --no-build-cache 2>&1 | Out-File -FilePath "F:\20260227\android-receiver\apk-build.log" -Encoding UTF8
