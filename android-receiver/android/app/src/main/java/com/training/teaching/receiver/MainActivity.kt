package com.training.teaching.receiver

import android.os.Bundle
import com.getcapacitor.BridgeActivity
import com.training.teaching.receiver.plugins.UdpDiscoveryPlugin
import com.training.teaching.receiver.plugins.MediaProjectionPlugin
import com.training.teaching.receiver.plugins.CameraCapturePlugin
import com.training.teaching.receiver.plugins.AudioCapturePlugin
import com.training.teaching.receiver.plugins.PowerCommandPlugin
import com.training.teaching.receiver.plugins.NotificationPlugin
import com.training.teaching.receiver.plugins.ConfigPlugin
import com.training.teaching.receiver.plugins.AnnotationPlugin
import com.training.teaching.receiver.plugins.ImmersiveModePlugin
import com.training.teaching.receiver.plugins.BootStartPlugin
import com.training.teaching.receiver.plugins.PlayerModule
import com.training.teaching.receiver.plugins.PermissionModule
import com.training.teaching.receiver.plugins.MjpegPlayerPlugin
import com.training.teaching.receiver.plugins.H264PlayerPlugin

class MainActivity : BridgeActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        registerPlugins()
        super.onCreate(savedInstanceState)
    }

    private fun registerPlugins() {
        registerPlugin(UdpDiscoveryPlugin::class.java)
        registerPlugin(MediaProjectionPlugin::class.java)
        registerPlugin(CameraCapturePlugin::class.java)
        registerPlugin(AudioCapturePlugin::class.java)
        registerPlugin(PowerCommandPlugin::class.java)
        registerPlugin(NotificationPlugin::class.java)
        registerPlugin(ConfigPlugin::class.java)
        registerPlugin(AnnotationPlugin::class.java)
        registerPlugin(ImmersiveModePlugin::class.java)
        registerPlugin(BootStartPlugin::class.java)
        registerPlugin(PlayerModule::class.java)
        registerPlugin(PermissionModule::class.java)
        registerPlugin(MjpegPlayerPlugin::class.java)
        registerPlugin(H264PlayerPlugin::class.java)
    }
}
