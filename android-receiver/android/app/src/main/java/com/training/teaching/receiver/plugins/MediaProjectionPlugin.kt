package com.training.teaching.receiver.plugins

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.projection.MediaProjectionManager
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "MediaProjection")
class MediaProjectionPlugin : Plugin() {

    private var projectionManager: MediaProjectionManager? = null
    private var projectionResultCode = 0
    private var projectionResultData: Intent? = null
    private var savedCall: PluginCall? = null

    companion object {
        private const val REQUEST_CODE = 1001
    }

    override fun load() {
        super.load()
        projectionManager = context.getSystemService(Context.MEDIA_PROJECTION_SERVICE) as? MediaProjectionManager
    }

    @PluginMethod
    fun requestProjection(call: PluginCall) {
        val intent = projectionManager?.createScreenCaptureIntent()
        if (intent != null) {
            savedCall = call
            activity?.startActivityForResult(intent, REQUEST_CODE)
        } else {
            call.reject("无法创建屏幕捕获意图")
        }
    }

    override fun handleOnActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == REQUEST_CODE) {
            val call = savedCall
            if (call != null) {
                if (resultCode == Activity.RESULT_OK && data != null) {
                    projectionResultCode = resultCode
                    projectionResultData = data
                    call.resolve()
                } else {
                    call.reject("授权被拒绝")
                }
                savedCall = null
            }
        }
    }

    @PluginMethod
    fun startProjectionStream(call: PluginCall) {
        val wsUrl = call.getString("wsUrl", "") ?: ""
        val width = call.getInt("width", 1280) ?: 1280
        val height = call.getInt("height", 720) ?: 720
        val fps = call.getInt("fps", 15) ?: 15

        if (projectionResultData == null) {
            call.reject("未授权屏幕录制")
            return
        }

        val projection = projectionManager?.getMediaProjection(projectionResultCode, projectionResultData!!)
        MediaProjectionStreamManager.startStream(projection, context, wsUrl, width, height, fps)
        call.resolve()
    }

    @PluginMethod
    fun stopProjectionStream(call: PluginCall) {
        MediaProjectionStreamManager.stopStream()
        call.resolve()
    }
}
