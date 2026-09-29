package com.training.mobilecontrol

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import java.io.ByteArrayOutputStream
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 安卓桌面回传前台服务（MediaProjection → ImageReader → JPEG → 0x02 帧）。
 *
 * 由 ControlActivity 在拿到录屏授权后启动，携带 resultCode + data。
 */
class ProjectionService : Service() {

    companion object {
        private const val TAG = "ProjectionService"
        private const val CHANNEL_ID = "mctrl_projection"
        private const val NOTIFICATION_ID = 1001
        const val EXTRA_RESULT_CODE = "resultCode"
        const val EXTRA_RESULT_DATA = "data"

        /**
         * resultCode 的「未设置」哨兵值。
         * 注意：Activity.RESULT_OK == -1，而录屏授权成功时 resultCode 就是 RESULT_OK，
         * 因此绝不能用 -1 当「缺失」哨兵，否则每次都会被误判为授权缺失。
         */
        private const val NO_RESULT_CODE = Int.MIN_VALUE

        @Volatile
        var running: Boolean = false
            private set

        /** 最近一次启动失败原因（供控制页展示） */
        @Volatile
        var lastError: String? = null

        /**
         * 录屏授权通过 Intent extras 传递时，部分机型序列化会失败。
         * 先在进程内静态保存一份，服务端优先读取，extras 作为兜底。
         */
        @Volatile
        var pendingResultCode: Int = NO_RESULT_CODE

        @Volatile
        var pendingData: Intent? = null

        // 安卓屏幕直播到教师端：1920 宽 + 70 质量 + 12fps（配合后台编码线程）
        const val MAX_WIDTH = 1920
        const val QUALITY = 70
        const val FPS = 12
    }

    private var mediaProjection: MediaProjection? = null
    private var virtualDisplay: android.hardware.display.VirtualDisplay? = null
    private var imageReader: ImageReader? = null
    private val handler = Handler(Looper.getMainLooper())
    private var lastSentAt = 0L
    private val minIntervalMs = 1000L / FPS

    /** 授权为空时是否已重读过一次（防止迟到的重复 onStartCommand 误报） */
    private var nullAuthRetried = false

    private val projectionCallback = object : MediaProjection.Callback() {
        override fun onStop() {
            Log.i(TAG, "录屏被系统/用户停止")
            stopSelf()
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        createChannel()
        startForegroundSafe()
    }

    /**
     * 每次 startForegroundService 之后都必须调用 startForeground，
     * 否则服务已在运行时重复启动会触发「did not then call Service.startForeground()」崩溃。
     *
     * @return 是否成功进入前台
     */
    private fun startForegroundSafe(): Boolean {
        return try {
            val notification: Notification = NotificationCompat.Builder(this, CHANNEL_ID)
                .setContentTitle(getString(R.string.projection_channel_name))
                .setContentText(getString(R.string.projection_notification))
                .setSmallIcon(android.R.drawable.ic_menu_camera)
                .setOngoing(true)
                .build()
            ServiceCompat.startForeground(
                this,
                NOTIFICATION_ID,
                notification,
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q)
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
                else 0
            )
            true
        } catch (e: Exception) {
            Log.e(TAG, "startForeground 失败", e)
            lastError = "前台服务启动失败：${e.javaClass.simpleName}: ${e.message}"
            false
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // 每次 startForegroundService 之后都要再调用一次 startForeground
        if (!startForegroundSafe()) {
            stopSelf()
            return START_NOT_STICKY
        }

        val extraCode = intent?.getIntExtra(EXTRA_RESULT_CODE, NO_RESULT_CODE) ?: NO_RESULT_CODE
        val extraData: Intent? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)
            intent?.getParcelableExtra(EXTRA_RESULT_DATA, Intent::class.java)
        else @Suppress("DEPRECATION") intent?.getParcelableExtra(EXTRA_RESULT_DATA)

        // 进程内静态保存的授权优先，extras 作为兜底。
        // 注意：这里不清除 pending，只有真正拿到投屏后才清除 —— 否则系统重复投递的
        // onStartCommand（或 startForegroundService 重试产生的第二次调用）会把授权读丢，
        // 导致误报「缺少录屏授权数据」。
        val resultCode = if (pendingResultCode != NO_RESULT_CODE) pendingResultCode else extraCode
        val data: Intent? = pendingData ?: extraData
        Log.i(
            TAG,
            "onStartCommand running=$running code=$resultCode hasData=${data != null} " +
                "pending=${pendingData != null} extra=${extraData != null}"
        )

        if (running) {
            // 已在运行（重复启动），无需重建
            return START_NOT_STICKY
        }

        // 授权成功时 resultCode == Activity.RESULT_OK(-1)，所以只用哨兵值判断缺失
        if (data == null || resultCode == NO_RESULT_CODE) {
            if (!nullAuthRetried) {
                // 可能是「迟到的重复投递」先到、当前授权稍后才投递；稍等重读一次，
                // 避免把正常的启动流程误判为授权丢失
                nullAuthRetried = true
                Log.w(TAG, "授权数据为空，400ms 后重读")
                handler.postDelayed({ onStartCommand(intent, flags, startId) }, 400)
                return START_NOT_STICKY
            }
            Log.w(TAG, "缺少录屏授权数据")
            lastError = "缺少录屏授权数据，请重新点击「桌面投屏」"
            stopSelf()
            return START_NOT_STICKY
        }

        val mpm = getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        val projection = try {
            mpm.getMediaProjection(resultCode, data)
        } catch (e: Exception) {
            Log.e(TAG, "获取 MediaProjection 失败", e)
            lastError = "获取录屏权限失败：${e.javaClass.simpleName}: ${e.message}"
            stopSelf()
            return START_NOT_STICKY
        }
        if (projection == null) {
            lastError = "系统未返回录屏权限"
            stopSelf()
            return START_NOT_STICKY
        }
        mediaProjection = projection
        projection.registerCallback(projectionCallback, handler)

        val dm = resources.displayMetrics
        val fullW = dm.widthPixels
        val fullH = dm.heightPixels
        val dpi = dm.densityDpi
        if (fullW <= 0 || fullH <= 0) {
            lastError = "获取屏幕尺寸失败"
            stopSelf()
            return START_NOT_STICKY
        }
        // 直接按 ≤MAX_WIDTH 宽采集：省掉「全屏 3200x1440 搬运 + 再缩放」两趟最贵的像素操作，
        // 单帧编码耗时约由 60ms 降到 20ms，摄像头推流不再被挤卡
        val capScale = if (fullW > MAX_WIDTH) MAX_WIDTH.toFloat() / fullW else 1f
        val width = ((fullW * capScale).toInt().coerceAtLeast(2)) and 1.inv()
        val height = ((fullH * capScale).toInt().coerceAtLeast(2)) and 1.inv()

        val reader = ImageReader.newInstance(width, height, PixelFormat.RGBA_8888, 2)
        imageReader = reader
        reader.setOnImageAvailableListener({ r -> onImage(r) }, handler)

        val display = try {
            projection.createVirtualDisplay(
                "mctrl_screen",
                width, height, dpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                reader.surface,
                null, null
            )
        } catch (e: Exception) {
            Log.e(TAG, "创建虚拟显示失败", e)
            lastError = "创建虚拟显示失败：${e.javaClass.simpleName}: ${e.message}"
            null
        }
        if (display == null) {
            if (lastError == null) lastError = "创建虚拟显示失败"
            stopSelf()
            return START_NOT_STICKY
        }
        virtualDisplay = display
        running = true
        statusAsserted = false
        lastError = null
        // 投屏成功，此时才丢弃授权（避免重复/迟到的 onStartCommand 读丢授权）
        pendingResultCode = NO_RESULT_CODE
        pendingData = null
        try {
            startAudioCapture(projection)
        } catch (e: Exception) {
            Log.w(TAG, "音频回传启动失败: ${e.message}")
        }
        Log.i(TAG, "开始回传安卓桌面 ${width}x${height}")
        return START_NOT_STICKY
    }

    // ---------------------------------------------------------------- 音频回传

    private var audioRecord: AudioRecord? = null
    private var audioThread: Thread? = null

    @Volatile
    private var audioRunning = false

    /**
     * 安卓端音频回传（MediaProjection 的 AudioPlaybackCapture，系统内放声音，
     * 不走麦克风）。帧格式：0x03 + 4 字节小端采样率 + PCM16 单声道数据。
     */
    private fun startAudioCapture(projection: MediaProjection) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            Log.w(TAG, "Android 10 以下不支持系统音频回传")
            return
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
            != PackageManager.PERMISSION_GRANTED
        ) {
            Log.w(TAG, "缺少录音权限，桌面投屏将没有声音")
            return
        }
        val record = createPlaybackRecord(projection)
        if (record == null) {
            Log.w(TAG, "音频录制初始化失败，桌面投屏将没有声音")
            return
        }
        val rate = record.sampleRate
        audioRecord = record
        audioRunning = true
        audioThread = Thread({
            val chunk = ByteArray(rate * 2 / 10) // 100ms
            val header = ByteArray(4)
            header[0] = (rate and 0xFF).toByte()
            header[1] = ((rate shr 8) and 0xFF).toByte()
            header[2] = ((rate shr 16) and 0xFF).toByte()
            header[3] = ((rate shr 24) and 0xFF).toByte()
            while (audioRunning) {
                val n = record.read(chunk, 0, chunk.size)
                if (n > 0) {
                    val payload = ByteArray(4 + n)
                    System.arraycopy(header, 0, payload, 0, 4)
                    System.arraycopy(chunk, 0, payload, 4, n)
                    Session.client?.sendMedia(Session.FRAME_AUDIO, payload)
                    Session.audioChunks += 1
                } else if (n < 0) {
                    Log.w(TAG, "音频读取失败: $n")
                    break
                }
            }
        }, "mctrl-audio").also { it.start() }
        Log.i(TAG, "开始回传安卓系统音频 ${rate}Hz")
    }

    private fun createPlaybackRecord(projection: MediaProjection): AudioRecord? {
        val config = AudioPlaybackCaptureConfiguration.Builder(projection)
            .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
            .addMatchingUsage(AudioAttributes.USAGE_GAME)
            .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
            .build()
        for (rate in intArrayOf(48000, 44100, 24000, 16000)) {
            try {
                val format = AudioFormat.Builder()
                    .setSampleRate(rate)
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setChannelMask(AudioFormat.CHANNEL_IN_MONO)
                    .build()
                val rec = AudioRecord.Builder()
                    .setAudioPlaybackCaptureConfig(config)
                    .setAudioFormat(format)
                    .setBufferSizeInBytes(rate / 5 * 2) // 200ms
                    .build()
                if (rec.state == AudioRecord.STATE_INITIALIZED) return rec
                rec.release()
            } catch (e: Exception) {
                Log.w(TAG, "音频初始化失败 rate=$rate: ${e.message}")
            }
        }
        return null
    }

    private fun stopAudioCapture() {
        audioRunning = false
        try {
            audioRecord?.stop()
        } catch (_: Exception) {
        }
        try {
            audioRecord?.release()
        } catch (_: Exception) {
        }
        audioRecord = null
        audioThread = null
    }

    /** YUV→RGB 与 JPEG 编码放到后台线程，避免卡住主线程；编码中则丢帧 */
    private val encodeExecutor = Executors.newSingleThreadExecutor { r -> Thread(r, "mctrl-encode") }
    private val encodeBusy = AtomicBoolean(false)

    /** 首帧发出后向教师端补发一次「桌面正在回传」，兜住启动期 onResume 把状态误置 false 的竞态 */
    @Volatile
    private var statusAsserted = false

    private fun onImage(reader: ImageReader) {
        val image = try {
            reader.acquireLatestImage()
        } catch (e: Exception) {
            null
        } ?: return
        val now = System.currentTimeMillis()
        if (now - lastSentAt < minIntervalMs) {
            image.close()
            return
        }
        if (encodeBusy.get()) {
            image.close()
            return
        }
        encodeBusy.set(true)
        encodeExecutor.execute {
            try {
                val client = Session.client
                if (client != null && client.isOpen) {
                    val bitmap = YuvUtil.imageToBitmap(image) ?: return@execute
                    val w = bitmap.width
                    val h = bitmap.height
                    val scale = (MAX_WIDTH.toFloat() / w).coerceAtMost(1f)
                    val targetW = ((w * scale).toInt()).coerceAtLeast(2) and 1.inv()
                    val targetH = ((h * scale).toInt()).coerceAtLeast(2) and 1.inv()
                    val scaled = if (scale < 1f)
                        Bitmap.createScaledBitmap(bitmap, targetW, targetH, true) else bitmap

                    val out = ByteArrayOutputStream()
                    scaled.compress(Bitmap.CompressFormat.JPEG, QUALITY, out)
                    if (scaled !== bitmap) scaled.recycle()
                    bitmap.recycle()

                    lastSentAt = now
                    client.sendMedia(Session.FRAME_SCREEN, out.toByteArray())
                    Session.screenFrames += 1
                    if (!statusAsserted) {
                        statusAsserted = true
                        client.sendMediaStatus(Session.cameraOn, true)
                    }
                }
            } catch (e: Exception) {
                Log.w(TAG, "回传帧失败: ${e.message}")
            } finally {
                try {
                    image.close()
                } catch (_: Exception) {
                }
                encodeBusy.set(false)
            }
        }
    }

    override fun onDestroy() {
        running = false
        stopAudioCapture()
        encodeExecutor.shutdown()
        try {
            virtualDisplay?.release()
        } catch (_: Exception) {
        }
        virtualDisplay = null
        try {
            imageReader?.close()
        } catch (_: Exception) {
        }
        imageReader = null
        try {
            mediaProjection?.unregisterCallback(projectionCallback)
            mediaProjection?.stop()
        } catch (_: Exception) {
        }
        mediaProjection = null
        handler.removeCallbacksAndMessages(null)
        Log.i(TAG, "安卓桌面回传已停止")
        super.onDestroy()
    }

    private fun createChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                getString(R.string.projection_channel_name),
                NotificationManager.IMPORTANCE_LOW
            )
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.createNotificationChannel(channel)
        }
    }
}
