package com.training.teaching.receiver.plugins

import android.view.WindowInsets
import android.view.WindowInsetsController
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "ImmersiveMode")
class ImmersiveModePlugin : Plugin() {

    @PluginMethod
    fun enterImmersiveMode(call: PluginCall) {
        activity?.runOnUiThread {
            val window = activity?.window
            if (window != null) {
                val controller = window.insetsController
                if (controller != null) {
                    controller.hide(WindowInsets.Type.systemBars())
                    controller.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                }
            }
        }
        call.resolve()
    }

    @PluginMethod
    fun exitImmersiveMode(call: PluginCall) {
        activity?.runOnUiThread {
            val window = activity?.window
            if (window != null) {
                val controller = window.insetsController
                if (controller != null) {
                    controller.show(WindowInsets.Type.systemBars())
                }
            }
        }
        call.resolve()
    }
}
