package com.training.teaching.receiver.plugins

import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "Annotation")
class AnnotationPlugin : Plugin() {

    @PluginMethod
    fun enterAnnotationMode(call: PluginCall) {
        val ret = JSObject()
        ret.put("success", true)
        call.resolve(ret)
    }

    @PluginMethod
    fun exitAnnotationMode(call: PluginCall) {
        val ret = JSObject()
        ret.put("success", true)
        call.resolve(ret)
    }

    @PluginMethod
    fun setTool(call: PluginCall) {
        call.resolve()
    }

    @PluginMethod
    fun setBrushColor(call: PluginCall) {
        call.resolve()
    }

    @PluginMethod
    fun setBrushSize(call: PluginCall) {
        call.resolve()
    }

    @PluginMethod
    fun clearAnnotation(call: PluginCall) {
        call.resolve()
    }

    @PluginMethod
    fun saveSnapshot(call: PluginCall) {
        call.resolve()
    }
}
