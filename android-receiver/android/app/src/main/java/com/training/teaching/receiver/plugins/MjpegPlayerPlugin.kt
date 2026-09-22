package com.training.teaching.receiver.plugins

import android.util.Base64
import android.util.Log
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL

@CapacitorPlugin(name = "MjpegPlayer")
class MjpegPlayerPlugin : Plugin() {

    private var streamThread: Thread? = null
    @Volatile
    private var running = false

    @PluginMethod
    fun start(call: PluginCall) {
        val url = call.getString("url")
        if (url.isNullOrEmpty()) {
            call.reject("url required")
            return
        }

        stopStream()
        running = true

        streamThread = Thread {
            var connection: HttpURLConnection? = null
            try {
                Log.i("MjpegPlayer", "连接: $url")
                connection = URL(url).openConnection() as HttpURLConnection
                connection.connectTimeout = 5000
                connection.readTimeout = 0
                connection.connect()

                val input = BufferedInputStream(connection.inputStream, 16384)
                val frameBuffer = ByteArrayOutputStream(131072)
                var inFrame = false
                var prevByte = 0
                var frameCount = 0

                notifyListeners("mjpeg-connected", JSObject().put("url", url))
                Log.i("MjpegPlayer", "已连接, 开始读取流")

                while (running) {
                    val b = input.read()
                    if (b == -1) {
                        Log.i("MjpegPlayer", "流结束")
                        break
                    }

                    if (!inFrame) {
                        if (prevByte == 0xFF && b == 0xD8) {
                            inFrame = true
                            frameBuffer.reset()
                            frameBuffer.write(0xFF)
                            frameBuffer.write(0xD8)
                        }
                    } else {
                        frameBuffer.write(b)
                        if (prevByte == 0xFF && b == 0xD9) {
                            inFrame = false
                            frameCount++

                            val frameBytes = frameBuffer.toByteArray()
                            val base64 = Base64.encodeToString(frameBytes, Base64.NO_WRAP)
                            val ret = JSObject()
                            ret.put("data", base64)
                            ret.put("size", frameBytes.size)
                            ret.put("count", frameCount)
                            notifyListeners("mjpeg-frame", ret)

                            if (frameCount == 1) {
                                Log.i("MjpegPlayer", "首帧: ${frameBytes.size} bytes")
                            }
                        }
                    }
                    prevByte = b
                }

                Log.i("MjpegPlayer", "流读取结束, 共 $frameCount 帧")
            } catch (e: Exception) {
                if (running) {
                    Log.e("MjpegPlayer", "错误: ${e.message}", e)
                    val ret = JSObject()
                    ret.put("message", e.message ?: "unknown error")
                    notifyListeners("mjpeg-error", ret)
                }
            } finally {
                connection?.disconnect()
            }
        }

        streamThread?.start()
        call.resolve()
    }

    @PluginMethod
    fun stop(call: PluginCall) {
        stopStream()
        call.resolve()
    }

    private fun stopStream() {
        running = false
        try {
            streamThread?.interrupt()
        } catch (_: Exception) {}
        streamThread = null
    }
}
