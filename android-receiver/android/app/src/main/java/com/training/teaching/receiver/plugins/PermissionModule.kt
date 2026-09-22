package com.training.teaching.receiver.plugins

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "Permission")
class PermissionModule : Plugin() {

    @PluginMethod
    fun checkPermission(call: PluginCall) {
        val permission = call.getString("permission", "") ?: ""
        if (permission.isEmpty()) {
            call.reject("permission 参数不能为空")
            return
        }
        val granted = context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
        val ret = JSObject()
        ret.put("granted", granted)
        call.resolve(ret)
    }

    @PluginMethod
    fun requestPermission(call: PluginCall) {
        val permission = call.getString("permission", "") ?: ""
        if (permission.isEmpty()) {
            call.reject("permission 参数不能为空")
            return
        }
        requestPermissionForAlias(permission, call, "onPermissionResult")
    }

    @PluginMethod
    fun openAppSettings(call: PluginCall) {
        try {
            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
            intent.data = Uri.fromParts("package", context.packageName, null)
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(intent)
            call.resolve()
        } catch (e: Exception) {
            call.reject("无法打开应用设置")
        }
    }
}
