# Keep Capacitor plugins
-keep class com.getcapacitor.** { *; }
-keep class com.training.teaching.receiver.plugins.** { *; }

# Keep ExoPlayer / Media3
-keep class androidx.media3.** { *; }

# Keep CameraX
-keep class androidx.camera.** { *; }

# Keep WebSocket
-keep class org.java_websocket.** { *; }

# Keep Kotlin metadata
-keepattributes *Annotation*
-keepattributes Signature
-keepattributes SourceFile,LineNumberTable
