package com.training.mobilecontrol

import android.content.Context
import android.util.Log
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.lifecycle.LifecycleOwner
import java.util.concurrent.Executors

/**
 * 安卓摄像头 → 教师端推流（CameraX ImageAnalysis → NV21 → JPEG → 0x01 帧）。
 *
 * 通过 [Session.client] 发送；未连接或开关关闭时会自动跳过。
 */
class CameraStreamer(
    private val lifecycleOwner: LifecycleOwner,
    private val maxFps: Int = 10,
    private val quality: Int = 55
) {
    private companion object {
        const val TAG = "CameraStreamer"
        const val TARGET_WIDTH = 1280
        const val TARGET_HEIGHT = 720
    }

    interface FrameSink {
        fun onCameraFrame(jpeg: ByteArray)
        fun isReady(): Boolean
    }

    @Volatile
    var sink: FrameSink? = null

    private var cameraProvider: ProcessCameraProvider? = null
    private val executor = Executors.newSingleThreadExecutor()

    @Volatile
    private var running = false

    private var facingBack = true
    private var lastSentAt = 0L
    private val minIntervalMs: Long get() = (1000L / maxFps.coerceAtLeast(1)).coerceAtLeast(50L)

    fun isRunning(): Boolean = running

    fun start(context: Context, onResult: (Boolean, String?) -> Unit) {
        if (running) {
            onResult(true, null)
            return
        }
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            try {
                val provider = future.get()
                cameraProvider = provider

                val analysis = ImageAnalysis.Builder()
                    .setTargetResolution(android.util.Size(TARGET_WIDTH, TARGET_HEIGHT))
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                analysis.setAnalyzer(executor, ::analyze)

                provider.unbindAll()
                val selector = if (facingBack) CameraSelector.DEFAULT_BACK_CAMERA
                else CameraSelector.DEFAULT_FRONT_CAMERA
                // 只绑定分析用例：本 App 无需本机预览，避免 Preview 无 surface 影响相机会话
                provider.bindToLifecycle(lifecycleOwner, selector, analysis)

                running = true
                onResult(true, null)
            } catch (e: Exception) {
                Log.e(TAG, "启动摄像头失败", e)
                running = false
                onResult(false, e.message)
            }
        }, androidx.core.content.ContextCompat.getMainExecutor(context))
    }

    fun stop() {
        running = false
        try {
            cameraProvider?.unbindAll()
        } catch (e: Exception) {
            Log.w(TAG, "unbindAll 失败: ${e.message}")
        }
    }

    /** 切换前后摄像头（会重启推流） */
    fun switchFacing(context: Context, onResult: (Boolean, String?) -> Unit) {
        facingBack = !facingBack
        if (running) {
            stop()
            start(context, onResult)
        } else {
            onResult(true, null)
        }
    }

    fun release() {
        stop()
        executor.shutdownNow()
    }

    private fun analyze(proxy: ImageProxy) {
        try {
            if (!running) return
            val s = sink ?: return
            if (!s.isReady()) return
            val now = System.currentTimeMillis()
            if (now - lastSentAt < minIntervalMs) return

            val w = proxy.width
            val h = proxy.height
            if (w <= 0 || h <= 0) return

            var nv21 = YuvUtil.toNv21(proxy) ?: return
            val degrees = proxy.imageInfo.rotationDegrees
            var outW = w
            var outH = h
            if (degrees % 360 != 0) {
                nv21 = YuvUtil.rotateNv21(nv21, w, h, degrees)
                if (degrees % 180 != 0) {
                    outW = h
                    outH = w
                }
            }

            val jpeg = YuvUtil.nv21ToJpeg(nv21, outW, outH, quality) ?: return
            lastSentAt = now
            s.onCameraFrame(jpeg)
        } catch (e: Exception) {
            Log.w(TAG, "分析帧失败: ${e.message}")
        } finally {
            proxy.close()
        }
    }
}
