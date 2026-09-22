package com.training.teaching.receiver.plugins

import android.Manifest
import android.content.pm.PackageManager
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin
import com.getcapacitor.annotation.Permission

@CapacitorPlugin(
    name = "CameraCapture",
    permissions = [
        Permission(strings = [Manifest.permission.CAMERA], alias = "camera")
    ]
)
class CameraCapturePlugin : Plugin() {

    @PluginMethod
    fun hasPermission(call: PluginCall) {
        val granted = context.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
        val ret = com.getcapacitor.JSObject()
        ret.put("granted", granted)
        call.resolve(ret)
    }

    @PluginMethod
    fun requestPermission(call: PluginCall) {
        requestPermissionForAlias("camera", call, "onCameraPermissionResult")
    }

    @PluginMethod
    fun startCameraStream(call: PluginCall) {
        val wsUrl = call.getString("wsUrl", "") ?: ""
        val width = call.getInt("width", 640) ?: 640
        val height = call.getInt("height", 480) ?: 480
        val fps = call.getInt("fps", 15) ?: 15
        val facing = call.getString("facing", "front") ?: "front"

        if (context.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            call.reject("未授权摄像头")
            return
        }

        CameraStreamManager.startStream(context, wsUrl, width, height, fps, facing)
        call.resolve()
    }

    @PluginMethod
    fun stopCameraStream(call: PluginCall) {
        CameraStreamManager.stopStream()
        call.resolve()
    }
}
