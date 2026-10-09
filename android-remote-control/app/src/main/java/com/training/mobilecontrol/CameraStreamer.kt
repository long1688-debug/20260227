package com.training.mobilecontrol

import android.content.Context
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.os.Build
import android.util.Log
import android.view.Surface
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.UseCase
import androidx.camera.core.resolutionselector.AspectRatioStrategy
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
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
    private val bitrate: Int = TARGET_BITRATE
) {
    private companion object {
        const val TAG = "CameraStreamer"

        /**
         * 摄像目标分辨率。
         *
         * 曾是 1280x720 + 2Mbps，真机反馈「不是很清晰」。码率这里是写死的、
         * 又没有任何动态调整（`setBitrate` 全工程无人调用），2Mbps 摊到
         * 百万像素级的画面上就是一团糊——把两头一起提上来：
         * 1080p + 6Mbps，教师端要认屏幕上的字，清晰度优先于流量。
         */
        const val TARGET_WIDTH = 1920
        const val TARGET_HEIGHT = 1080

        /** 摄像上行码率（bps）。优先保清晰度，CPU/流量可让步 */
        const val TARGET_BITRATE = 6_000_000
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
    /** 上一次采用的旋转来源（disp=按显示方向算 / camx=退回 CameraX 上报值），只用于打日志 */
    private var lastRotSrc = ""

    /**
     * 传感器朝向（0/90/180/270），由 Camera2 characteristics 读，多数机型 90。
     *
     * 「缓冲该转几度」= 传感器朝向 − 显示方向，这个数是公式里的被减数，
     * 只在切前后摄时重读。
     */
    @Volatile
    private var sensorDeg: Int = 90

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
                // 而朝向要等第一帧才知道。
                // 由 analyze() 按实际正立尺寸首建，之后只在朝向变化时重建。
                val sel = resolutionSelector()
                val analysis = ImageAnalysis.Builder()
                    .setResolutionSelector(sel)
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                    .build()
                analysis.setAnalyzer(executor, ::analyze)

                readSensorOrientationDeg(context, facingBack)

                provider.unbindAll()
                val selector = if (facingBack) CameraSelector.DEFAULT_BACK_CAMERA
                else CameraSelector.DEFAULT_FRONT_CAMERA
                // 预览 + 分析一起绑定：手机上显示摄像头画面，同时把帧推给教师端。
                // 两者用同一个分辨率选择，CameraX 才能凑出可支持的流组合。
                val useCases = mutableListOf<UseCase>(analysis)
                previewView?.let { pv ->
                    val preview = Preview.Builder()
                        .setResolutionSelector(sel)
                        .build()
                    preview.setSurfaceProvider(pv.surfaceProvider)
                    useCases.add(preview)
                }
                try {
                    provider.bindToLifecycle(lifecycleOwner, selector, *useCases.toTypedArray())
                } catch (e: Exception) {
                    // 16:9 这套分辨率选择在这台机上凑不出可支持的流组合。
                    // 退回老写法（按 TARGET 尺寸直报），摄像头照样能开——
                    // 不能因为改分辨率把「能用」改成「打不开」。
                    Log.w(TAG, "16:9 分辨率绑定失败，退回直报目标尺寸: ${e.message}")
                    provider.unbindAll()
                    val legacy = ImageAnalysis.Builder()
                        .setTargetResolution(android.util.Size(TARGET_WIDTH, TARGET_HEIGHT))
                        .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                        .setOutputImageFormat(ImageAnalysis.OUTPUT_IMAGE_FORMAT_YUV_420_888)
                        .build()
                    legacy.setAnalyzer(executor, ::analyze)
                    val legacyUse = mutableListOf<UseCase>(legacy)
                    previewView?.let { pv ->
                        val p = Preview.Builder()
                            .setTargetResolution(android.util.Size(TARGET_WIDTH, TARGET_HEIGHT))
                            .build()
                        p.setSurfaceProvider(pv.surfaceProvider)
                        legacyUse.add(p)
                    }
                    provider.bindToLifecycle(lifecycleOwner, selector, *legacyUse.toTypedArray())
                }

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
     * 摄像分辨率选择：显式钉死 16:9。
     *
     * 老写法 `setTargetResolution(Size(1280,720))` 在 CameraX 1.3.1 已废弃，
     * 真机上选出来的是 **1920x1920 的 1:1 缓冲**——之前我们按 1280x720 编码，
     * 等于一直把正方形画面压扁成 16:9；改成按实际尺寸编码后这个正方形才露出来
     * （教师端日志里 `cfg=OK 1920x1920` 就是它，clampSize 是保比例的，输出方
     * 说明输入就是方的）。
     *
     * 目标尺寸给 1920x1080：教师端要认屏幕上的字，清晰度优先；
     * NV21 转换每帧搬 3.1MB，跟不上时帧率自己会掉，不会卡死。
     */
    private fun resolutionSelector(): ResolutionSelector =
        ResolutionSelector.Builder()
            .setAspectRatioStrategy(AspectRatioStrategy.RATIO_16_9_FALLBACK_AUTO_STRATEGY)
            .setResolutionStrategy(
                ResolutionStrategy(
                    android.util.Size(TARGET_WIDTH, TARGET_HEIGHT),
                    // 先取「不高于目标」的：万一这台机没有 1920x1080，
                    // 宁可落到 720p 也不要按「取更高的」规则跳到 4K ——
                    // NV21 转换按缓冲原始尺寸算，4K 一帧 8.3MB 直接吃满 CPU
                    ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER
                )
            )
            .build()

    /** 读传感器朝向（0/90/180/270），切前后摄时重读。读不到按 90 兜底。 */
    private fun readSensorOrientationDeg(context: Context, back: Boolean) {
        sensorDeg = try {
            val cm = context.getSystemService(Context.CAMERA_SERVICE) as? CameraManager
            val want = if (back) CameraCharacteristics.LENS_FACING_BACK
            else CameraCharacteristics.LENS_FACING_FRONT
            val id = cm?.cameraIdList?.firstOrNull { cid ->
                cm.getCameraCharacteristics(cid)
                    .get(CameraCharacteristics.LENS_FACING) == want
            }
            val d = if (id != null) {
                cm.getCameraCharacteristics(id)
                    .get(CameraCharacteristics.SENSOR_ORIENTATION)
            } else {
                null
            }
            (((d ?: 90) % 360) + 360) % 360
        } catch (e: Exception) {
            90
        }
    }

    /**
     * 当前显示方向的度数（0/90/180/270）。手机物理转到哪一档，这里就是多少。
     *
     * 和 `imageInfo.rotationDegrees` 的区别：后者是 CameraX 按**绑定时的显示
     * 方向**算死的，真机上恒为 90，手机转横屏它不跟着变——教师端画面就横过来。
     * 这里读的是显示本身，转了就是转了。
     */
    private fun displayRotationDeg(): Int {
        val r = try {
            val ctx = lifecycleOwner as? Context ?: return 0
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
        return when (r) {
            Surface.ROTATION_90 -> 90
            Surface.ROTATION_180 -> 180
            Surface.ROTATION_270 -> 270
            else -> 0
        }
    }

    /**
     * 「传感器缓冲转正该转几度」 = 传感器朝向 − 显示方向（Camera2 标准公式）。
     *
     * 后摄竖屏：90 − 0 = 90 ✓；横屏：90 − 90 = 0 ✓；反竖屏 90 − 180 = 270。
     * 公式只依赖显示物理转了几度，所以竖横屏都跟着走。
     */
    private fun uprightRotationDeg(dispDeg: Int): Int =
        if (facingBack) (sensorDeg - dispDeg + 360) % 360
        else (sensorDeg + dispDeg) % 360

    /** 按 [rotDeg] 转正之后的画幅是不是竖的（缓冲是传感器朝向的 w × h） */
    private fun uprightIsPortrait(rotDeg: Int, w: Int, h: Int): Boolean {
        val turn = rotDeg == 90 || rotDeg == 270
        return if (turn) w > h else h > w
    }

    /**
     * 兜底：按显示方向算出来的结果自相矛盾时，退回 CameraX 的上报值。
     *
     * 矛盾 = 转完的画幅朝向和设备朝向对不上。出现这种事只有一种解释：
     * 这台机的缓冲**不是**传感器原生朝向（HAL 已经代转过了），标准公式会
     * 二次旋转。这时 `imageInfo.rotationDegrees` 反而可信，因为它认得 HAL 的代转。
     *
     * 同时也兜住 `rotationDegrees` 恒为 0 的老机型：那种机型缓冲是横的、
     * 手机是竖的，两边对不上，补 90°/270°。
     */
    private fun fixRotation(rawRot: Int, w: Int, h: Int): Int {
        if (rawRot != 0) return rawRot
        if ((h > w) == isDevicePortrait()) return rawRot
        // 缓冲横、设备竖 → 顺时针补 90°；反过来补 270°
        return if (isDevicePortrait()) 90 else 270
    }

    /** 设备显示是否竖向（ROTATION_0 / ROTATION_180） */
    private fun isDevicePortrait(): Boolean {
        val d = displayRotationDeg()
        return d == 0 || d == 180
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
            // ImageAnalysis 给的是**传感器朝向**缓冲，它不随手机转；
            // 该转几度取决于手机现在被怎么拿着。
            //
            // 这里以前直接用 imageInfo.rotationDegrees，真机上它恒为 90：
            // 竖屏碰巧对（所以「竖屏可以了」），转到横屏还是按 90° 转，
            // 教师端画面就横过来（「横屏又不行了」）。
            // 改成按 传感器朝向 − 显示方向 自己算，显示转了它就跟着变。
            val rawRot = (proxy.imageInfo.rotationDegrees + 360) % 360
            val dispDeg = displayRotationDeg()
            val calc = uprightRotationDeg(dispDeg)
            // 公式结果自相矛盾时才退回 CameraX 的上报值（见 fixRotation 注释）
            val calcOk = uprightIsPortrait(calc, w, h) == isDevicePortrait()
            val rot = if (calcOk) calc else fixRotation(rawRot, w, h)
            val rotSrc = if (calcOk) "disp" else "camx"
            if (rot != lastRot || rotSrc != lastRotSrc) {
                lastRot = rot
                lastRotSrc = rotSrc
                Log.i(
                    TAG,
                    "朝向: 缓冲 ${w}x$h sensor=$sensorDeg disp=$dispDeg " +
                        "公式=$calc camerax=$rawRot → 采用 ${rot}°($rotSrc)"
                )
            }
            // 上行心跳会带这几个值，教师端控制台直接可见——手机连不上 adb，
            // 「到底转没转、按几度转的、公式和上报谁说了算」只能这么送过去
            Session.cameraRotation = rot
            Session.cameraSrcSize = "${w}x$h"
            Session.cameraXRotaDeg = rawRot
            Session.cameraDisplayDeg = dispDeg
            Session.cameraRotSrc = rotSrc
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
