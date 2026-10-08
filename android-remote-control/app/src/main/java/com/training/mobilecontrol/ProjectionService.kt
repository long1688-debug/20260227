package com.training.mobilecontrol

import android.Manifest
import android.app.ActivityManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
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

        /** 供 ControlActivity 清理「已停止」残留通知用 */
        const val NOTIFICATION_ID = 1001
        const val EXTRA_RESULT_CODE = "resultCode"
        const val EXTRA_RESULT_DATA = "data"

        /** 通知栏「停止投屏」按钮：ControlActivity 收到后停掉投屏服务 */
        const val EXTRA_STOP_SCREEN = "stopScreen"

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

        /** 服务为何停止：`sys-revoke`=系统/用户撤销录屏，`destroyed`=被 stopService/销毁，
         *  启动成功期间为 `-`。联调用，随诊断浮层一起删除。 */
        @Volatile
        var stopReason: String = "-"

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

    /** 投屏音频编码器（AAC）。为空表示退回 PCM 直传 */
    private var aacEncoder: AacAudioEncoder? = null
    private var audioPtsUs = 0L

    /** 授权为空时是否已重读过一次（防止迟到的重复 onStartCommand 误报） */
    private var nullAuthRetried = false

    private val projectionCallback = object : MediaProjection.Callback() {
        override fun onStop() {
            Log.i(TAG, "录屏被系统/用户停止")
            stopReason = "sys-revoke"
            // 立刻把真实状态告诉教师端，别等 Activity 回到前台才同步，
            // 否则教师端会一直停在「桌面投屏」全屏上
            running = false
            Session.screenOn = false
            try {
                Session.client?.sendMediaStatus(Session.cameraOn, false)
            } catch (_: Exception) {
            }
            // ① 直接拉起：原生 Android 可用；MIUI 等 ROM 会静默拦截后台启动 Activity
            bringBackControlUi()
            // ② 兜底：留一条带「打开控制界面」按钮的通知。
            //    PendingIntent 由系统代为启动，不受后台启动限制，MIUI 也拦不住
            postStoppedNotification()
            stopSelf()
        }
    }

    /**
     * 把控制界面拉回前台。
     * 用 REORDER_TO_FRONT 复用任务栈里已有的实例（系统销毁过则会新建，
     * 新实例会通过 Session.client 自动接回原有 WebSocket）。
     */
    private fun bringBackControlUi() {
        // ① 首选 moveTaskToFront：只是把自己的任务栈提到前台，并不新建 Activity，
        //    MIUI 等 ROM 的「后台启动 Activity」限制管不到它 —— 这是回到控制界面
        //    最可靠的方式（用户点的是系统那条「停止共享」，此时应用已在后台）
        if (moveOwnTaskToFront()) {
            Log.i(TAG, "已通过 moveTaskToFront 把控制界面拉回前台")
            return
        }

        // ② 兜底：原生 Android 可用；MIUI 等 ROM 会静默拦截后台启动 Activity
        try {
            val intent = Intent(this, ControlActivity::class.java).apply {
                addFlags(
                    Intent.FLAG_ACTIVITY_NEW_TASK or
                        Intent.FLAG_ACTIVITY_REORDER_TO_FRONT or
                        Intent.FLAG_ACTIVITY_SINGLE_TOP
                )
            }
            startActivity(intent)
        } catch (e: Exception) {
            Log.w(TAG, "拉回控制界面失败: $e")
        }

        // ③ 再兜底：延迟重试一次。部分 ROM 在 onStop 之后才生效拦截，
        //    紧接着的那次 startActivity 会被吞掉，隔几百毫秒再试就能过
        handler.postDelayed({
            try {
                val intent = Intent(this, ControlActivity::class.java).apply {
                    addFlags(
                        Intent.FLAG_ACTIVITY_NEW_TASK or
                            Intent.FLAG_ACTIVITY_REORDER_TO_FRONT or
                            Intent.FLAG_ACTIVITY_SINGLE_TOP
                    )
                }
                startActivity(intent)
            } catch (e: Exception) {
                Log.w(TAG, "延迟拉回控制界面仍失败: $e")
            }
        }, 400)
    }

    /** 把本应用的任务栈提到前台（只对自己 app 的任务有效，不需要额外权限） */
    private fun moveOwnTaskToFront(): Boolean {
        val am = getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager ?: return false
        val taskId = try {
            val target = am.appTasks.firstOrNull {
                it.taskInfo?.baseIntent?.component?.className == ControlActivity::class.java.name
            } ?: am.appTasks.firstOrNull()
            target?.taskInfo?.taskId
        } catch (e: Exception) {
            Log.w(TAG, "读取任务栈失败: $e")
            null
        } ?: return false
        return try {
            // API 33+ 的签名是 void（早期版本返回 boolean），只能用是否抛异常判断成败
            am.moveTaskToFront(taskId, 0)
            true
        } catch (e: Exception) {
            Log.w(TAG, "moveTaskToFront 失败: $e")
            false
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        createChannel()
        startForegroundSafe()
    }

    /**
     * 打开控制界面的 PendingIntent。
     * stopScreen=true 时附带「停止投屏」标记，ControlActivity 收到后停掉投屏服务。
     */
    private fun openControlUiIntent(stopScreen: Boolean): PendingIntent {
        val intent = Intent(this, ControlActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_REORDER_TO_FRONT)
        if (stopScreen) intent.putExtra(EXTRA_STOP_SCREEN, true)
        return PendingIntent.getActivity(
            this,
            if (stopScreen) 2 else 1,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    /** stopped=false 投屏中（常驻）；stopped=true 已被系统停止（可点击返回） */
    private fun buildNotification(stopped: Boolean): Notification {
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_menu_camera)
            .setContentIntent(openControlUiIntent(false))
        if (stopped) {
            // 已被系统停止：只需「打开控制界面」
            builder.setContentTitle("桌面投屏已停止")
                .setContentText("点击打开控制界面")
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setVibrate(longArrayOf(0, 200, 120, 200))
                .setAutoCancel(true)
                .addAction(
                    NotificationCompat.Action.Builder(
                        android.R.drawable.ic_menu_view, "打开控制界面", openControlUiIntent(false)
                    ).build()
                )
        } else {
            // 投屏中：「停止投屏」一步到位（停掉投屏 + 回到控制界面），外加「打开控制界面」
            builder.setContentTitle(getString(R.string.projection_channel_name))
                .setContentText(getString(R.string.projection_notification))
                .setOngoing(true)
                .addAction(
                    NotificationCompat.Action.Builder(
                        android.R.drawable.ic_menu_close_clear_cancel, "停止投屏", openControlUiIntent(true)
                    ).build()
                )
                .addAction(
                    NotificationCompat.Action.Builder(
                        android.R.drawable.ic_menu_view, "打开控制界面", openControlUiIntent(false)
                    ).build()
                )
        }
        return builder.build()
    }

    /**
     * 每次 startForegroundService 之后都必须调用 startForeground，
     * 否则服务已在运行时重复启动会触发「did not then call Service.startForeground()」崩溃。
     *
     * @return 是否成功进入前台
     */
    private fun startForegroundSafe(): Boolean {
        return try {
            val notification: Notification = buildNotification(stopped = false)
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

    /** 投屏被系统停止后留一条可点击的通知，作为「返回控制界面」的可靠入口 */
    private fun postStoppedNotification() {
        try {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.notify(NOTIFICATION_ID, buildNotification(stopped = true))
        } catch (e: Exception) {
            Log.w(TAG, "发送「已停止」通知失败: $e")
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // 每次 startForegroundService 之后都要再调用一次 startForeground
        if (!startForegroundSafe()) {
            stopSelf()
            return START_NOT_STICKY
        }

        // 确保 H.264 流媒体连接已建立（ControlActivity 可能没有调用 ensureStreamSender）
        ensureStreamSenderForProjection()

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
        stopReason = "-"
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
        // 逐步日志：教师端看不到安卓 logcat，只能靠心跳把这些计数带上去。
        // 「没有声音」要定位到具体哪一环断掉，只能这么干。
        Log.i(TAG, "[音频] 开始采集：SDK=${Build.VERSION.SDK_INT}")
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            Log.w(TAG, "[音频] Android 10 以下不支持系统音频回传")
            Session.audioNote = "sdk<29"
            return
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
            != PackageManager.PERMISSION_GRANTED
        ) {
            Log.w(TAG, "[音频] 缺少 RECORD_AUDIO 权限，桌面投屏没有声音")
            Session.audioNote = "no-RECORD_AUDIO"
            return
        }
        // Android 14+ 回放采集需要 CAPTURE_AUDIO_OUTPUT。
        // 缺失时**不报错也不崩**，而是静默录到一路静音——这是最难查的一种。
        if (Build.VERSION.SDK_INT >= 34 &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.CAPTURE_AUDIO_OUTPUT)
            != PackageManager.PERMISSION_GRANTED
        ) {
            Log.w(TAG, "[音频] 缺少 CAPTURE_AUDIO_OUTPUT（Android 14+ 必需，缺失=静默静音）")
            Session.audioNote = "no-CAPTURE_AUDIO_OUTPUT"
        } else {
            Log.i(TAG, "[音频] 权限检查通过（CAPTURE_AUDIO_OUTPUT 已授予或不需要）")
        }
        val record = createPlaybackRecord(projection)
        if (record == null) {
            Log.w(TAG, "[音频] 音频录制初始化失败，桌面投屏没有声音")
            Session.audioNote = "AudioRecord-init-failed"
            return
        }
        val rate = record.sampleRate
        audioRecord = record
        audioRunning = true

        // 新协议下走 AAC：48kHz 单声道 PCM 100ms 一块就是 96KB/s，
        // AAC 同等音质约 16KB/s。编不出来（个别机型 MediaCodec 异常）就退回 PCM。
        val aac = AacAudioEncoder(sampleRate = rate, channelCount = 1, bitrate = 96_000).apply {
            setCallback(object : AacAudioEncoder.Callback {
                override fun onAacFrame(data: ByteArray, timestampUs: Long) {
                    val t = Session.mcTransport
                    if (t != null && t.isSocketConnected) {
                        t.sendMediaAudio(data)
                    } else {
                        // 新链路没连上：退到旧 WS。
                        // 注意旧 WS 那一路要靠 WebView 的 mobileCastAudio 播放，
                        // 而原生显示开启时 WebView 已退位，那条路等于哑的——
                        // 所以「没声音」往往就是掉进了这里。
                        Session.audioNote = "旧WS通道(WebView已退位)"
                        Session.client?.sendMedia(Session.FRAME_AUDIO, data)
                    }
                    Session.audioChunks += 1
                }

                override fun onError(error: Exception) {
                    Log.w(TAG, "[音频] AAC 编码异常，退回 PCM 直传: ${error.message}")
                    Session.audioNote = "AAC-err:${error.message}"
                }
            })
            startExternal()
        }
        aacEncoder = aac
        Log.i(
            TAG,
            "[音频] 采集就绪 ${rate}Hz 单声道；重传通道=${
                if (Session.mcTransport?.connected == true) "新协议 UP_AUDIO" else "旧 WS(可能无声)"
            }"
        )

        audioThread = Thread({
            val chunk = ByteArray(rate * 2 / 10) // 100ms
            val header = ByteArray(4)
            header[0] = (rate and 0xFF).toByte()
            header[1] = ((rate shr 8) and 0xFF).toByte()
            header[2] = ((rate shr 16) and 0xFF).toByte()
            header[3] = ((rate shr 24) and 0xFF).toByte()
            var ptsUs = 0L
            while (audioRunning) {
                val n = record.read(chunk, 0, chunk.size)
                if (n > 0) {
                    val enc = aacEncoder
                    if (enc != null) {
                        enc.feedPcm(chunk, n, ptsUs)
                    } else {
                        // AAC 编码器起不来：退回 PCM。
                        // 这条路只在旧 WS 还能播时有效——原生显示开启后
                        // WebView 已退位，旧 WS 的音频播放不出来。
                        Session.audioNote = "PCM兜底(新链路无声)"
                        // AAC 编码器不可用：退回旧链路的 PCM 帧格式
                        val payload = ByteArray(4 + n)
                        System.arraycopy(header, 0, payload, 0, 4)
                        System.arraycopy(chunk, 0, payload, 4, n)
                        Session.client?.sendMedia(Session.FRAME_AUDIO, payload)
                        Session.audioChunks += 1
                    }
                    ptsUs += n / 2L * 1_000_000L / rate
                } else if (n < 0) {
                    Log.w(TAG, "音频读取失败: $n")
                    break
                }
            }
        }, "mctrl-audio").also { it.start() }
        audioPtsUs = 0L
        Log.i(TAG, "开始回传安卓系统音频 ${rate}Hz（AAC=${aacEncoder != null}）")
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
            aacEncoder?.stop()
        } catch (_: Exception) {
        }
        aacEncoder = null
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

    /**
     * 确保 H.264 流媒体 TCP 连接已建立。
     * 由 ProjectionService 自己调用，不依赖 ControlActivity 的 ensureStreamSender。
     */
    private fun ensureStreamSenderForProjection() {
        if (Session.streamSender != null) {
            Log.i(TAG, "[诊断] streamSender 已存在，端口=${Session.streamSender?.getServerPort()}")
            return
        }
        // 从 Session 获取 IP 和端口
        val ip = Session.ip
        val port = if (Session.streamPort > 0) Session.streamPort else Session.port + 1
        if (ip.isBlank() || port <= 1) {
            Log.w(TAG, "[诊断] 无法初始化 streamSender: ip='$ip', port=$port")
            return
        }
        Log.i(TAG, "[诊断] 初始化 streamSender: $ip:$port")
        Session.streamSender = TcpStreamSender(ip, port, deviceId = Build.MODEL ?: "Android")
        Session.streamSender?.connect()
    }

    /** YUV→H.264 编码放到后台线程，避免卡住主线程；编码中则丢帧 */
    private val encodeExecutor = Executors.newSingleThreadExecutor { r -> Thread(r, "mctrl-encode") }
    private val encodeBusy = AtomicBoolean(false)

    /** H.264 编码器 */
    private var h264Encoder: H264VideoEncoder? = null

    /** 首帧发出后向教师端补发一次「桌面正在回传」，兜住启动期 onResume 把状态误置 false 的竞态 */
    @Volatile
    private var statusAsserted = false

    /** 诊断计数 */
    private var imageCount = 0
    private var encodeCount = 0

    private fun onImage(reader: ImageReader) {
        val image = try {
            reader.acquireLatestImage()
        } catch (e: Exception) {
            Log.w(TAG, "[诊断] acquireLatestImage 异常: ${e.message}")
            null
        } ?: return
        imageCount++
        val now = System.currentTimeMillis()
        if (now - lastSentAt < minIntervalMs) {
            image.close()
            if (imageCount % 30 == 0) {
                Log.i(TAG, "[诊断] 帧率限制跳过: imageCount=$imageCount, interval=${now - lastSentAt}ms < ${minIntervalMs}ms")
            }
            return
        }
        if (encodeBusy.get()) {
            image.close()
            if (imageCount % 30 == 0) {
                Log.i(TAG, "[诊断] 编码忙跳过: imageCount=$imageCount")
            }
            return
        }
        encodeBusy.set(true)
        encodeExecutor.execute {
            try {
                // 初始化 H.264 编码器（首次调用时）
                if (h264Encoder == null) {
                    val w = image.width
                    val h = image.height
                    Log.i(TAG, "[诊断] 首次收到画面，初始化 H.264 编码器: ${w}x${h}@${FPS}fps")
                    h264Encoder = H264VideoEncoder(
                        width = w,
                        height = h,
                        fps = FPS,
                        bitrate = 2_000_000,
                        useSurface = false
                    ).apply {
                        setCallback(object : H264VideoEncoder.Callback {
                            override fun onEncodedNalu(data: ByteArray, isKeyFrame: Boolean, timestampUs: Long) {
                                // 优先走重写协议的单连接；未建连时退回旧 TCP 通道，
                                // 保证迁移期间功能不中断
                                val t = Session.mcTransport
                                if (t != null && t.isSocketConnected) {
                                    val ps = McAnnexB.parse(data).paramSets
                                    t.sendMediaVideo(data, isKeyFrame, ps != null)
                                } else {
                                    val sender = Session.streamSender
                                    if (sender != null) {
                                        sender.sendVideoNalu(data, isKeyFrame, timestampUs)
                                        encodeCount++
                                        if (encodeCount == 1 || encodeCount % 30 == 0) {
                                            Log.i(TAG, "[诊断] 已发送 H.264 帧: count=$encodeCount, key=$isKeyFrame, size=${data.size}")
                                        }
                                    } else {
                                        Log.w(TAG, "[诊断] streamSender 为 null，无法发送视频帧！")
                                    }
                                }
                            }
                            override fun onError(error: Exception) {
                                Log.e(TAG, "H.264 编码错误", error)
                            }
                        })
                        start()
                    }
                    Log.i(TAG, "H.264 编码器已初始化: ${w}x${h}@${FPS}fps")
                }

                val encoder = h264Encoder ?: return@execute

                // 将 Image 转换为 NV21 并编码
                val nv21 = YuvUtil.imageToNv21(image)
                if (nv21 != null) {
                    encoder.encodeFrame(nv21, image.width, image.height)
                    lastSentAt = now
                    Session.screenFrames += 1

                    if (!statusAsserted) {
                        statusAsserted = true
                        Session.client?.sendMediaStatus(Session.cameraOn, true)
                    }
                } else {
                    Log.w(TAG, "[诊断] YuvUtil.imageToNv21 返回 null")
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
        if (stopReason == "-") stopReason = "destroyed"

        // 无论因何销毁（含被系统回收、编码器异常），都必须告诉教师端「已停止」，
        // 否则教师端会一直停在投屏全屏上出不来。
        // 正常点「停止投屏」时 ControlActivity 已经发过一次，重复发是幂等的。
        Session.screenOn = false
        try {
            Session.client?.sendMediaStatus(Session.cameraOn, false)
        } catch (_: Exception) {
        }

        stopAudioCapture()

        // 停止 H.264 编码器
        h264Encoder?.stop()
        h264Encoder = null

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
