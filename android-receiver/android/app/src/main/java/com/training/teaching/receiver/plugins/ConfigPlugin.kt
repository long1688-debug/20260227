package com.training.teaching.receiver.plugins

import android.content.Context
import android.content.SharedPreferences
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "Config")
class ConfigPlugin : Plugin() {

    companion object {
        private const val PREFS_NAME = "receiver_prefs"
    }

    private fun getPrefs(): SharedPreferences {
        return context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    }

    @PluginMethod
    fun get(call: PluginCall) {
        val key = call.getString("key") ?: ""
        val value = getPrefs().getString(key, null)
        val ret = JSObject()
        ret.put("value", value)
        call.resolve(ret)
    }

    @PluginMethod
    fun set(call: PluginCall) {
        try {
            val key = call.getString("key") ?: ""
            val value = call.getString("value") ?: ""
            getPrefs().edit().putString(key, value).apply()

            val ret = JSObject()
            ret.put("success", true)
            call.resolve(ret)
        } catch (e: Exception) {
            call.reject("保存配置失败: ${e.message}")
        }
    }

    @PluginMethod
    fun remove(call: PluginCall) {
        val key = call.getString("key") ?: ""
        getPrefs().edit().remove(key).apply()
        call.resolve()
    }
}
