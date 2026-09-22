package com.training.teaching.receiver.plugins

import android.Manifest
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin
import com.getcapacitor.annotation.Permission
import java.net.URI
import kotlin.concurrent.thread
import org.java_websocket.client.WebSocketClient
import org.java_websocket.handshake.ServerHandshake

@CapacitorPlugin(
    name = "AudioCapture",
    permissions = [
        Permission(strings = [Manifest.permission.RECORD_AUDIO], alias = "audio")
    ]
)
class AudioCapturePlugin : Plugin() {

    private var audioRecord: AudioRecord? = null
    private var webSocketClient: WebSocketClient? = null
    private var recording = false

    @PluginMethod
    fun hasPermission(call: PluginCall) {
        val granted = context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        val ret = com.getcapacitor.JSObject()
        ret.put("granted", granted)
        call.resolve(ret)
    }

    @PluginMethod
    fun requestPermission(call: PluginCall) {
        requestPermissionForAlias("audio", call, "onAudioPermissionResult")
    }

    @PluginMethod
    fun startAudioStream(call: PluginCall) {
        val wsUrl = call.getString("wsUrl", "") ?: ""
        val sampleRate = call.getInt("sampleRate", 16000) ?: 16000

        if (context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            call.reject("未授权录音")
            return
        }

        recording = true
        connectWebSocket(wsUrl)

        thread {
            val minBufferSize = AudioRecord.getMinBufferSize(sampleRate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
            val bufferSize = minBufferSize * 2

            audioRecord = AudioRecord(
                MediaRecorder.AudioSource.MIC,
                sampleRate,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                bufferSize
            )

            audioRecord?.startRecording()
            val buffer = ShortArray(bufferSize)

            while (recording) {
                val read = audioRecord?.read(buffer, 0, buffer.size) ?: 0
                if (read > 0 && webSocketClient?.isOpen == true) {
                    val byteBuffer = java.nio.ByteBuffer.allocate(read * 2)
                    byteBuffer.order(java.nio.ByteOrder.LITTLE_ENDIAN)
                    for (i in 0 until read) {
                        byteBuffer.putShort(buffer[i])
                    }
                    webSocketClient!!.send(byteBuffer.array())
                }
            }

            audioRecord?.stop()
            audioRecord?.release()
            audioRecord = null
        }

        call.resolve()
    }

    @PluginMethod
    fun stopAudioStream(call: PluginCall) {
        recording = false
        audioRecord?.stop()
        audioRecord?.release()
        audioRecord = null
        webSocketClient?.close()
        webSocketClient = null
        call.resolve()
    }

    private fun connectWebSocket(wsUrl: String) {
        webSocketClient = object : WebSocketClient(URI(wsUrl)) {
            override fun onOpen(handshakedata: ServerHandshake?) {}
            override fun onMessage(message: String?) {}
            override fun onClose(code: Int, reason: String?, remote: Boolean) {}
            override fun onError(e: Exception?) {}
        }
        webSocketClient?.connect()
    }
}
