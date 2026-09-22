package com.training.teaching.receiver.plugins

import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "UdpDiscovery")
class UdpDiscoveryPlugin : Plugin() {

    private var discoveryRunning = false

    @PluginMethod
    fun startDiscovery(call: PluginCall) {
        if (discoveryRunning) {
            call.resolve()
            return
        }
        discoveryRunning = true
        UdpDiscoveryTask.startDiscovery(context) { ip, port ->
            val ret = com.getcapacitor.JSObject()
            ret.put("ip", ip)
            ret.put("port", port)
            notifyListeners("server-discovered", ret)
        }
        call.resolve()
    }

    @PluginMethod
    fun stopDiscovery(call: PluginCall) {
        discoveryRunning = false
        UdpDiscoveryTask.stopDiscovery()
        call.resolve()
    }
}
