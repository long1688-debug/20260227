package com.training.mobilecontrol

import android.content.Context
import android.os.Build
import android.util.Log
import android.view.Surface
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

    /**
     * 编码器当前请求的尺寸 = **正立后**的帧尺寸（旋转后）。
     *
     * 不是常量：手机竖屏时正立帧是 720x1280、横屏是 1280x720，
     * 转一下就变，所以编码器要按这个重建。教师端管道 caps 里没有写死
     * 分辨率（`force-aspect-ratio=true`），中途改分辨率能重新协商。
     */
    private var encReqW = 0
    private var encReqH = 0

    /** 上一帧用的朝向，只用来在变化时打一行日志（避免刷屏） */
    private var lastRot = -1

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

                // 编码器不在这里建：尺寸取决于摄像头朝向（竖屏转过来是 720x1280），
                // 而朝向要等第一帧的 imageInfo.rotationDegrees 才知道。
                // 由 analyze() 按实际正立尺寸首建，之后只在朝向变化时重建。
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

    /** 按给定尺寸建编码器。回调里负责把编码结果送出去（与下行共用 UP_VIDEO 通道）。 */
    private fun newEncoder(w: Int, h: Int): H264VideoEncoder {
        return H264VideoEncoder(
            width = w,
            height = h,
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
    }

    /**
     * 补算 `rotationDegrees` 恒为 0 的机型。
     *
     * 有些 HAL 会把缓冲**直接转到显示方向**、然后上报 rotationDegrees=0。
     * 这种情况下缓冲是横的、手机是竖的，两边自相矛盾——不补转，教师端
     * 就永远是横的画面（真机上就是「手机竖屏、教师端横着」）。
     *
     * 只在「缓冲朝向 ≠ 设备朝向」时才动手。上报正常的机型两边一致，
     * 走不到这里，所以不会二次旋转。
     */
    private fun fixRotation(rawRot: Int, w: Int, h: Int): Int {
        if (rawRot != 0) return rawRot
        if ((h > w) == isDevicePortrait()) return rawRot
        // 缓冲横、设备竖 → 顺时针补 90°；反过来补 270°
        return if (isDevicePortrait()) 90 else 270
    }

    /** 设备显示是否竖向（ROTATION_0 / ROTATION_180） */
    private fun isDevicePortrait(): Boolean {
        val r = try {
            val ctx = lifecycleOwner as? Context ?: return true
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                ctx.display?.rotation ?: Surface.ROTATION_0
            } else {
                @Suppress("DEPRECATION")
                val wm = ctx.getSystemService(Context.WINDOW_SERVICE) as? android.view.WindowManager
                @Suppress("DEPRECATION")
                wm?.defaultDisplay?.rotation ?: Surface.ROTATION_0
            }
        } catch (e: Exception) {
            Surface.ROTATION_0
        }
        return r == Surface.ROTATION_0 || r == Surface.ROTATION_180
    }

    private fun analyze(proxy: ImageProxy) {
        try {
            if (!running) return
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

            // ── 朝向 ────────────────────────────────────────────────
            // ImageAnalysis 给的是**传感器朝向**，不随手机转。
            // 以前根本没读 rotationDegrees，所以教师端永远一个方向，
            // 转手机画面不动——那不是教师端的问题，是这里没转正。
            val rawRot = (proxy.imageInfo.rotationDegrees + 360) % 360
            val rot = fixRotation(rawRot, w, h)
            if (rot != lastRot) {
                lastRot = rot
                Log.i(TAG, "朝向: 缓冲 ${w}x$h rotationDegrees=$rawRot → 采用 ${rot}°")
            }
            // 上行心跳会带这两个值，教师端控制台直接可见——手机连不上 adb，
            // 「到底转没转、按几度转的」只能这么送过去
            Session.cameraRotation = rot
            Session.cameraSrcSize = "${w}x$h"
            val turn90 = rot == 90 || rot == 270
            val uprightW = if (turn90) h else w
            val uprightH = if (turn90) w else h

            // 尺寸变了（手机转了 90°）就按正立尺寸重建编码器，
            // 否则缩放会把竖屏画面压成横屏、比例全歪
            if (h264Encoder == null || encReqW != uprightW || encReqH != uprightH) {
                h264Encoder?.stop()
                encReqW = uprightW
                encReqH = uprightH
                h264Encoder = newEncoder(uprightW, uprightH)
                Log.i(TAG, "编码器按朝向重建: ${uprightW}x$uprightH (旋转${rot}°)")
            }
            val encoder = h264Encoder ?: return

            val nv21 = YuvUtil.toNv21(proxy)
            if (nv21 != null) {
                Session.cameraInputFrames += 1
                // 先取快照再喂帧：喂帧一旦抛异常，放在它后面的赋值就永远执行不到，
                // 而「喂帧为什么抛」恰恰是最需要从心跳里看到的信息。
                // （真机联调就踩过：缩放越界 → 快照恒空 → 教师端只能看到 0 帧）
                if (Session.cameraInputFrames % 15 == 0L) {
                    Session.encoderDiag = encoder.diagSnapshot() + " 旋${rot}°"
                }
                // 转正后再喂：编码器按正立尺寸配，缩放再封顶
                val upright = YuvUtil.rotateNv21(nv21, w, h, rot)
                encoder.encodeFrame(upright, uprightW, uprightH)
                lastSentAt = now
            }
        } catch (e: Exception) {
            Log.w(TAG, "分析帧失败: ${e.message}")
        } finally {
            proxy.close()
        }
    }

}
