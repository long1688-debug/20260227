package com.training.teaching.receiver.plugins

import android.content.Context
import android.os.Build
import android.os.PowerManager
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "PowerCommand")
class PowerCommandPlugin : Plugin() {

    @PluginMethod
    fun shutdown(call: PluginCall) {
        val result = executePowerAction("shutdown")
        call.resolve(result)
    }

    @PluginMethod
    fun restart(call: PluginCall) {
        val result = executePowerAction("restart")
        call.resolve(result)
    }

    @PluginMethod
    fun sleep(call: PluginCall) {
        val result = executePowerAction("sleep")
        call.resolve(result)
    }

    @PluginMethod
    fun checkPermissionLevel(call: PluginCall) {
        val level = when {
            isSystemSigned() -> "system"
            hasDeviceAdmin() -> "device-admin"
            else -> "none"
        }
        val ret = JSObject()
        ret.put("level", level)
        call.resolve(ret)
    }

    private fun executePowerAction(action: String): JSObject {
        val ret = JSObject()
        val level = when {
            isSystemSigned() -> "system"
            hasDeviceAdmin() -> "device-admin"
            else -> "none"
        }

        try {
            when (action) {
                "shutdown" -> {
                    when (level) {
                        "system" -> {
                            ret.put("success", false)
                            ret.put("degraded", true)
                            ret.put("message", "需要系统签名权限")
                        }
                        else -> {
                            ret.put("success", false)
                            ret.put("degraded", true)
                            ret.put("message", "请手动关机")
                        }
                    }
                }
                "restart" -> {
                    when (level) {
                        "system" -> {
                            ret.put("success", false)
                            ret.put("degraded", true)
                            ret.put("message", "需要系统签名权限")
                        }
                        else -> {
                            ret.put("success", false)
                            ret.put("degraded", true)
                            ret.put("message", "请手动重启")
                        }
                    }
                }
                "sleep" -> {
                    when (level) {
                        "system" -> {
                            ret.put("success", false)
                            ret.put("degraded", true)
                            ret.put("message", "需要系统签名权限")
                        }
                        else -> {
                            ret.put("success", false)
                            ret.put("degraded", true)
                            ret.put("message", "请手动息屏")
                        }
                    }
                }
                else -> {
                    ret.put("success", false)
                    ret.put("degraded", false)
                    ret.put("message", "未知操作: $action")
                }
            }
        } catch (e: Exception) {
            ret.put("success", false)
            ret.put("degraded", true)
            ret.put("message", e.message)
        }

        return ret
    }

    private fun isSystemSigned(): Boolean {
        return try {
            val pm = context.packageManager
            val packageName = context.packageName
            val flags = pm.getApplicationInfo(packageName, 0).flags
            (flags and android.content.pm.ApplicationInfo.FLAG_SYSTEM) != 0
        } catch (e: Exception) {
            false
        }
    }

    private fun hasDeviceAdmin(): Boolean {
        return false
    }
}
