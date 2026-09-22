@echo off
set JAVA_HOME=F:\Android\Android Studio\jbr
set ANDROID_HOME=C:\Users\15719\AppData\Local\Android\Sdk
set ANDROID_SDK_ROOT=%ANDROID_HOME%
set PATH=%JAVA_HOME%\bin;%PATH%
cd /d F:\20260227\android-receiver\android
"%JAVA_HOME%\bin\java.exe" -classpath "F:\20260227\android-receiver\android\gradle\wrapper\gradle-wrapper.jar" org.gradle.wrapper.GradleWrapperMain assembleDebug --no-daemon
