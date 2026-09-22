package com.training.teaching.receiver

import android.content.Context
import android.media.MediaRecorder
import android.os.Build
import android.view.Surface
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@CapacitorPlugin(name = "Recording")
class RecordingService : Plugin() {

    private var mediaRecorder: MediaRecorder? = null
    private var isRecording = false
    private var outputFile: File? = null

    @PluginMethod
    fun startRecording(call: PluginCall) {
        if (isRecording) {
            call.resolve()
            return
        }

        val dir = File(context.getExternalFilesDir(null), "recordings")
        dir.mkdirs()
        val timestamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.getDefault()).format(Date())
        outputFile = File(dir, "$timestamp.mp4")

        try {
            mediaRecorder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                MediaRecorder(context)
            } else {
                @Suppress("DEPRECATION")
                MediaRecorder()
            }

            mediaRecorder?.apply {
                setAudioSource(MediaRecorder.AudioSource.MIC)
                setVideoSource(MediaRecorder.VideoSource.SURFACE)
                setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
                setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
                setVideoEncoder(MediaRecorder.VideoEncoder.H264)
                setVideoEncodingBitRate(2_000_000)
                setVideoFrameRate(15)
                setVideoSize(1280, 720)
                setOutputFile(outputFile!!.absolutePath)
                prepare()
                start()
            }

            isRecording = true
            val ret = JSObject()
            ret.put("success", true)
            ret.put("path", outputFile!!.absolutePath)
            call.resolve(ret)
        } catch (e: Exception) {
            call.reject("录制启动失败: ${e.message}")
        }
    }

    @PluginMethod
    fun stopRecording(call: PluginCall) {
        if (!isRecording) {
            call.resolve()
            return
        }

        try {
            mediaRecorder?.stop()
            mediaRecorder?.release()
            mediaRecorder = null
            isRecording = false

            val ret = JSObject()
            ret.put("success", true)
            ret.put("path", outputFile?.absolutePath ?: "")
            call.resolve(ret)
        } catch (e: Exception) {
            call.reject("录制停止失败: ${e.message}")
        }
    }

    @PluginMethod
    fun isRecording(call: PluginCall) {
        val ret = JSObject()
        ret.put("recording", isRecording)
        call.resolve(ret)
    }

    override fun handleOnDestroy() {
        if (isRecording) {
            try {
                mediaRecorder?.stop()
            } catch (_: Exception) {}
            mediaRecorder?.release()
            mediaRecorder = null
            isRecording = false
        }
    }
}
