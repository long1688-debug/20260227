package com.training.mobilecontrol

import android.content.Context
import android.util.Log
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.UseCase
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.lifecycle.LifecycleOwner
import java.nio.ByteBuffer
import java.util.concurrent.Executors

/**
 * 安卓摄像头 → 教师端推流（CameraX ImageAnalysis → H.264 硬编码 → TCP 流）。
 *
 * 通过 [Session.streamSender] 发送；未连接或开关关闭时会自动跳过。
 */
class CameraStreamer(
    private val lifecycleOwner: LifecycleOwner,
    private val maxFps: Int = 30,
    private val bitrate: Int = 2_000_000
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

    /** 本机预览（可选）：摄像直播时手机上显示摄像头画面，与桌面回显互斥 */
    @Volatile
    var previewView: PreviewView? = null

    private var cameraProvider: ProcessCameraProvider? = null
    private val executor = Executors.newSingleThreadExecutor()

    @Volatile
    private var running = false

    private var facingBack = true
    private var lastSentAt = 0L
    private val minIntervalMs: Long get() = (1000L / maxFps.coerceAtLeast(1)).coerceAtLeast(33L)

    // H.264 编码器
    private var h264Encoder: H264VideoEncoder? = null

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

                // 初始化 H.264 编码器
                h264Encoder = H264VideoEncoder(
                    width = TARGET_WIDTH,
                    height = TARGET_HEIGHT,
                    fps = maxFps,
                    bitrate = bitrate,
                    useSurface = false
                ).apply {
                    setCallback(object : H264VideoEncoder.Callback {
                        override fun onEncodedNalu(data: ByteArray, isKeyFrame: Boolean, timestampUs: Long) {
                            // 这里统计 H.264 编码器实际输出，供启动校验和心跳诊断使用。
                            Session.cameraFrames += 1
                            // 优先走重写协议的单连接（与下行共用 UP_VIDEO 通道），
                            // 未建连时退回旧 19282 TCP 链路。
                            //
                            // 这里曾经漏了——只改了 ProjectionService，摄像还在走旧路，
                            // 真机联调时表现为「摄像和桌面同时开」（camera=true screen=true），
                            // 两条路各发各的，教师端只收到桌面那一路。
                            val t = Session.mcTransport
                            if (t != null && t.isSocketConnected) {
                                val ps = McAnnexB.parse(data).paramSets
                                t.sendMediaVideo(data, isKeyFrame, ps != null)
                            } else {
                                Session.streamSender?.sendVideoNalu(data, isKeyFrame, timestampUs)
                            }
                        }
                        override fun onError(error: Exception) {
                            Log.e(TAG, "H.264 编码错误", error)
                        }
                    })
                    start()
                }

                val analysis = ImageAnalysis.Builder()
                    .setTargetResolution(android.util.Size(TARGET_WIDTH, TARGET_HEIGHT))
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                    .build()
                analysis.setAnalyzer(executor, ::analyze)

                provider.unbindAll()
                val selector = if (facingBack) CameraSelector.DEFAULT_BACK_CAMERA
                else CameraSelector.DEFAULT_FRONT_CAMERA
                // 预览 + 分析一起绑定：手机上显示摄像头画面，同时把帧推给教师端。
                // 两者分辨率一致（1280x720），CameraX 允许同时绑定。
                val useCases = mutableListOf<UseCase>(analysis)
                previewView?.let { pv ->
                    val preview = Preview.Builder()
                        .setTargetResolution(android.util.Size(TARGET_WIDTH, TARGET_HEIGHT))
                        .build()
                    preview.setSurfaceProvider(pv.surfaceProvider)
                    useCases.add(preview)
                }
                provider.bindToLifecycle(lifecycleOwner, selector, *useCases.toTypedArray())

                running = true
                onResult(true, null)
            } catch (e: Exception) {
                Log.e(TAG, "启动摄像头失败", e)
                running = false
                h264Encoder?.stop()
                h264Encoder = null
                onResult(false, e.message)
            }
        }, androidx.core.content.ContextCompat.getMainExecutor(context))
    }

    fun stop() {
        running = false
        h264Encoder?.stop()
        h264Encoder = null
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
            val encoder = h264Encoder ?: return
            val now = System.currentTimeMillis()
            if (now - lastSentAt < minIntervalMs) {
                proxy.close()
                return
            }

            val w = proxy.width
            val h = proxy.height
            if (w <= 0 || h <= 0) {
                proxy.close()
                return
            }

            // 获取 YUV 数据并喂给 H.264 编码器
            val nv21 = YuvUtil.toNv21(proxy)
            if (nv21 != null) {
                Session.cameraInputFrames += 1
                // 先取快照再喂帧：喂帧一旦抛异常，放在它后面的赋值就永远执行不到，
                // 而「喂帧为什么抛」恰恰是最需要从心跳里看到的信息。
                // （真机联调就踩过：缩放越界 → 快照恒空 → 教师端只能看到 0 帧）
                if (Session.cameraInputFrames % 15 == 0L) {
                    Session.encoderDiag = encoder.diagSnapshot()
                }
                encoder.encodeFrame(nv21, w, h)
                lastSentAt = now
            }
        } catch (e: Exception) {
            Log.w(TAG, "分析帧失败: ${e.message}")
        } finally {
            proxy.close()
        }
    }

}
