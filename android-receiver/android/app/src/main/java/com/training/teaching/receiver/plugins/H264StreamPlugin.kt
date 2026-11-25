package com.training.teaching.receiver.plugins

import android.content.Context
import android.media.projection.MediaProjection
import android.util.Log
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

/**
 * H.264 屏幕流 Capacitor 插件
 *
 * 提供前端控制 H.264 屏幕流的接口：
 * - startStream: 启动 H.264 屏幕流
 * - stopStream: 停止 H.264 屏幕流
 * - getStatus: 获取流状态
 */
@CapacitorPlugin(name = "H264Stream")
class H264StreamPlugin : Plugin() {
    companion object {
        private const val TAG = "H264StreamPlugin"

        // 存储 MediaProjection 实例（由 MediaProjectionPlugin 提供）
        var mediaProjection: MediaProjection? = null
    }

    /**
     * 启动 H.264 屏幕流
     *
     * 参数：
     * - serverIp: 教师端 IP 地址（默认 127.0.0.1）
     * - serverPort: 教师端端口（默认 19282）
     * - width: 视频宽度（默认 1280）
     * - height: 视频高度（默认 720）
     * - deviceId: 设备 ID（默认 "android-device"）
     */
    @PluginMethod
    fun startStream(call: PluginCall) {
        val serverIp = call.getString("serverIp", "127.0.0.1") ?: "127.0.0.1"
        val serverPort = call.getInt("serverPort", 19282) ?: 19282
        val width = call.getInt("width", 1280) ?: 1280
        val height = call.getInt("height", 720) ?: 720
        val deviceId = call.getString("deviceId", "android-device") ?: "android-device"

        if (mediaProjection == null) {
            call.reject("MediaProjection 未初始化，请先调用 MediaProjection.requestPermission")
            return
        }

        if (H264StreamManager.isStreaming()) {
            call.reject("H.264 流已在运行中")
            return
        }

        try {
            H264StreamManager.startStream(
                projection = mediaProjection,
                context = context,
                serverIp = serverIp,
                serverPort = serverPort,
                width = width,
                height = height,
                deviceId = deviceId
            )

            val ret = JSObject().apply {
                put("success", true)
                put("message", "H.264 流已启动")
                put("serverIp", serverIp)
                put("serverPort", serverPort)
                put("resolution", "${width}x${height}")
            }
            call.resolve(ret)
        } catch (e: Exception) {
            Log.e(TAG, "启动 H.264 流失败", e)
            call.reject("启动失败：${e.message}")
        }
    }

    /**
     * 停止 H.264 屏幕流
     */
    @PluginMethod
    fun stopStream(call: PluginCall) {
        if (!H264StreamManager.isStreaming()) {
            call.reject("H.264 流未运行")
            return
        }

        try {
            H264StreamManager.stopStream()

            val ret = JSObject().apply {
                put("success", true)
                put("message", "H.264 流已停止")
            }
            call.resolve(ret)
        } catch (e: Exception) {
            Log.e(TAG, "停止 H.264 流失败", e)
            call.reject("停止失败：${e.message}")
        }
    }

    /**
     * 获取 H.264 流状态
     */
    @PluginMethod
    fun getStatus(call: PluginCall) {
        val ret = JSObject().apply {
            put("streaming", H264StreamManager.isStreaming())
            put("mediaProjectionReady", mediaProjection != null)
        }
        call.resolve(ret)
    }

    override fun handleOnDestroy() {
        if (H264StreamManager.isStreaming()) {
            H264StreamManager.stopStream()
        }
    }
}
