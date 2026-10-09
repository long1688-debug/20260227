package com.training.mobilecontrol

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.app.AlertDialog
import android.app.NotificationManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceView
import android.view.View
import android.view.ViewConfiguration
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.json.JSONObject
import java.net.URI
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 操控页：
 *  - 下行：教师端桌面 JPEG 帧 → ImageView
 *  - 上行：触摸（移动/左键/右键/滚轮）、快捷键、软键盘文字 → 输入事件
 *  - 上行：安卓摄像头（CameraX）与安卓桌面（MediaProjection）回传
 */
class ControlActivity : AppCompatActivity(),
    TeacherClient.Listener,
    CameraStreamer.FrameSink {

    companion object {
        const val EXTRA_IP = "ip"
        const val EXTRA_PORT = "port"
        const val EXTRA_TOKEN = "token"
        /** 通知栏「停止投屏」按钮：进入后停掉投屏服务并回到控制界面 */
        const val EXTRA_STOP_SCREEN = "stopScreen"
        private const val TAG = "MctrlControl"
        /**
         * 构建标识：报错时会带上，用于确认手机上跑的是哪个包。
         *
         * 以前是写死的 "0929-1540"，于是每个包都报同一个号——真机联调时
         * 分不清手机装的是新包还是旧包，为此白跑过好几轮。
         * 现在是 build.gradle 里 `buildConfigField` 编译期生成的真时间，
         * 并且会随心跳上报到教师端控制台，不用拍照也能看到。
         */
        private val BUILD_STAMP: String = BuildInfo.stamp
        private const val PING_INTERVAL_MS = 20_000L
        private const val LONG_PRESS_MS = 550L
        private const val MOVE_THROTTLE_MS = 16L
        private const val WHEEL_STEP_PX = 26f
        private const val PREFS = "mobile_control"
    }

    private lateinit var desktopView: ImageView

    /** 教师端桌面视频层（下行 H.264 硬解直显，重写版 P2）。出画面后替代 desktopView。 */
    private lateinit var desktopVideoView: SurfaceView
    private lateinit var previewView: androidx.camera.view.PreviewView
    private lateinit var tipOverlay: TextView
    private lateinit var btnCamera: Button
    private lateinit var btnScreen: Button
    private lateinit var btnDisconnect: Button
    private lateinit var btnColumn: LinearLayout

    // ===== 批注（重写版 P5）=====
    private lateinit var btnAnnotation: Button
    private lateinit var annotationView: McAnnotationView
    private lateinit var annotationPanel: HorizontalScrollView
    private lateinit var annToolPen: Button
    private lateinit var annToolLine: Button
    private lateinit var annToolArrow: Button
    private lateinit var annToolRect: Button
    private lateinit var annToolText: Button
    private lateinit var annToolEraser: Button
    private lateinit var annUndo: Button
    private lateinit var annClear: Button
    private lateinit var annDone: Button

    /** 批注发送器：与下行共用同一条连接 */
    private var annSender: McAnnotationSender? = null
    private var annOn = false

    /**
     * 是否还在用旧的 JPEG 下行帧。
     * 下行 H.264 出了第一帧就置 false，避免两套解码同时跑（那才是真卡顿）。
     */
    @Volatile
    private var downlinkFramesEnabled = true

    private var client: TeacherClient? = null
    private lateinit var cameraStreamer: CameraStreamer
    private val decodeExecutor = Executors.newSingleThreadExecutor()
    private val frameDecoding = AtomicBoolean(false)
    private val handler = Handler(Looper.getMainLooper())

    @Volatile
    private var connected = false

    /** 投屏服务启动中（startForegroundService 到 onStartCommand 有延迟） */
    @Volatile
    private var screenStarting = false

    private val pingRunnable = object : Runnable {
        override fun run() {
            client?.sendHeartbeat()
            handler.postDelayed(this, PING_INTERVAL_MS)
        }
    }

    // ------------------------------------------------------------- 触摸状态

    private val touchSlop by lazy { ViewConfiguration.get(this).scaledTouchSlop }
    private var tapPending = false
    private var dragging = false
    private var leftDown = false
    private var twoFingerPending = false
    private var scrollMode = false
    private var lastMoveAt = 0L
    private var lastX = 0f
    private var lastY = 0f
    private var downX = 0f
    private var downY = 0f
    private var prevCenterY = 0f
    private var wheelAcc = 0f
    private var longPressed = false

    private val longPressRunnable = Runnable {
        if (tapPending && !dragging && !scrollMode) {
            tapPending = false
            longPressed = true
            sendMove(lastX, lastY)
            client?.sendEvents(Events.click(2))
        }
    }

    // ------------------------------------------------------------- 权限

    private val cameraPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            if (granted) startCameraCast()
            else Toast.makeText(this, R.string.camera_permission_denied, Toast.LENGTH_SHORT).show()
        }

    private val notificationPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* 忽略结果 */ }

    private val projectionLauncher =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val data = result.data
            if (result.resultCode == RESULT_OK && data != null) {
                startProjectionService(result.resultCode, data, 0)
            } else {
                Toast.makeText(this, "已取消桌面投屏", Toast.LENGTH_SHORT).show()
            }
        }

    /** 桌面投屏回传系统声音所需的录音权限（Android 10+，不含麦克风） */
    private val audioPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { _ ->
            launchProjection()
        }

    private fun launchProjection() {
        val mpm = getSystemService(android.media.projection.MediaProjectionManager::class.java)
        projectionLauncher.launch(mpm.createScreenCaptureIntent())
    }

    /**
     * 启动录屏服务：授权数据放进进程内静态字段（避免部分机型 Intent extras 序列化失败）；
     * startForegroundService 偶发会因系统刚关闭授权弹窗被判为后台而抛异常，这里稍后重试一次，
     * 仍失败则把具体异常类名与信息提示出来。
     */
    private fun startProjectionService(resultCode: Int, data: Intent, attempt: Int) {
        // 初始化 H.264 流媒体连接（如果尚未连接）
        if (!ensureStreamSender()) return

        ProjectionService.pendingResultCode = resultCode
        ProjectionService.pendingData = data
        ProjectionService.lastError = null
        try {
            // 授权双通道下发：Intent extras（跨实例可靠）+ 进程内静态字段（extras 序列化
            // 失败时兜底），任一通道可用即可启动
            val intent = Intent(this, ProjectionService::class.java)
                .putExtra(ProjectionService.EXTRA_RESULT_CODE, resultCode)
                .putExtra(ProjectionService.EXTRA_RESULT_DATA, data)
            ContextCompat.startForegroundService(this, intent)
            screenStarting = true
            Session.screenOn = true
            syncMediaStatus()
            updateButtons()
            Toast.makeText(this, "正在启动桌面投屏（H.264 + 系统声音）…", Toast.LENGTH_SHORT).show()
            val baseline = Session.screenFrames
            // 服务启动有延迟，稍后核对真实状态
            handler.postDelayed({ verifyScreenCast(baseline) }, 1800)
            // 投屏一起来就把控制界面退到后台：我们自己的全屏回显、按钮和诊断浮层
            // 都会被一并录进画面，教师端看到的将是这些 UI 而不是手机的真实屏幕。
            // 投屏由前台服务独立维持，退后台不影响回传
            handler.postDelayed({
                if (isFinishing) return@postDelayed
                if (!moveTaskToBack(true)) {
                    try {
                        startActivity(
                            Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
                        )
                    } catch (_: Exception) {
                    }
                }
            }, 400)
        } catch (e: Exception) {
            Log.w(TAG, "startForegroundService 失败(第${attempt + 1}次): $e")
            if (attempt < 1) {
                // 授权系统弹窗刚关闭时可能被判为后台，稍后重试一次
                handler.postDelayed({ startProjectionService(resultCode, data, attempt + 1) }, 600)
            } else {
                screenStarting = false
                Session.screenOn = false
                syncMediaStatus()
                updateButtons()
                Toast.makeText(
                    this,
                    "桌面投屏启动失败：${e.javaClass.simpleName}: ${e.message}",
                    Toast.LENGTH_LONG
                ).show()
            }
        }
    }

    /**
     * 停止桌面投屏并同步状态。三态互斥（控制 / 摄像直播 / 桌面投屏）时复用：
     * 启动另一个回传功能前先调它。toast 传 null 表示不提示（切换场景）。
     */
    private fun stopScreenCast(toast: String?) {
        screenStarting = false
        try {
            stopService(Intent(this, ProjectionService::class.java))
        } catch (_: Exception) {
        }
        Session.screenOn = false
        syncMediaStatus()
        updateButtons()
        if (toast != null) Toast.makeText(this, toast, Toast.LENGTH_SHORT).show()
    }

    /** 停止摄像直播 */
    private fun stopCameraCast() {
        cameraStreamer.stop()
        Session.cameraOn = false
        syncMediaStatus()
        updateButtons()
    }

    /** 校验投屏服务是否真的跑起来了，避免「点了没反应」 */
    private fun verifyScreenCast(baseline: Long) {
        screenStarting = false
        if (ProjectionService.running) {
            Session.screenOn = true
            syncMediaStatus()
            updateButtons()
            if (Session.screenFrames > baseline) {
                Toast.makeText(
                    this,
                    "桌面投屏已开启，画面与声音正在教师端全屏显示（$BUILD_STAMP）",
                    Toast.LENGTH_SHORT
                ).show()
            } else {
                Toast.makeText(
                    this,
                    "桌面投屏已开启但未发出画面，请确认教师端服务在线",
                    Toast.LENGTH_LONG
                ).show()
            }
        } else if (Session.screenOn) {
            Session.screenOn = false
            syncMediaStatus()
            updateButtons()
            Toast.makeText(
                this,
                (ProjectionService.lastError ?: "桌面投屏启动失败，请重试") + "（$BUILD_STAMP）",
                Toast.LENGTH_LONG
            ).show()
        }
        updateButtons()
    }

    // ------------------------------------------------------------- 生命周期

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_control)
        window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

        // 全屏沉浸：隐藏系统状态栏/手势条，顶栏可完整展示（AppCompat 的 windowFullscreen 在
        // Android 15+ 边到边模式下可能不生效，这里显式隐藏）
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowCompat.getInsetsController(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }

        desktopView = findViewById(R.id.desktopView)
        desktopVideoView = findViewById(R.id.desktopVideoView)
        previewView = findViewById(R.id.previewView)
        tipOverlay = findViewById(R.id.tipOverlay)
        btnCamera = findViewById(R.id.btnCamera)
        btnScreen = findViewById(R.id.btnScreen)
        btnDisconnect = findViewById(R.id.btnDisconnect)
        btnColumn = findViewById(R.id.btnColumn)

        // ===== 批注（重写版 P5）=====
        btnAnnotation = findViewById(R.id.btnAnnotation)
        annotationView = findViewById(R.id.annotationView)
        annotationPanel = findViewById(R.id.annotationPanel)
        annToolPen = findViewById(R.id.annToolPen)
        annToolLine = findViewById(R.id.annToolLine)
        annToolArrow = findViewById(R.id.annToolArrow)
        annToolRect = findViewById(R.id.annToolRect)
        annToolText = findViewById(R.id.annToolText)
        annToolEraser = findViewById(R.id.annToolEraser)
        annUndo = findViewById(R.id.annUndo)
        annClear = findViewById(R.id.annClear)
        annDone = findViewById(R.id.annDone)
        setupAnnotation()

        cameraStreamer = CameraStreamer(this).also {
            it.sink = this
            it.previewView = previewView
        }

        setupTouch()
        setupButtons()
        applyInsets()
        initDiagnostics()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
            != PackageManager.PERMISSION_GRANTED
        ) {
            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
        }

        connect()
        handleStopScreenExtra()
    }

    /**
     * 处理通知栏「停止投屏」按钮：停掉投屏服务，让手机回到可操控教师桌面的控制界面。
     * 必须立即同步状态，否则教师端会一直停在「桌面投屏」全屏上。
     */
    private fun handleStopScreenExtra() {
        if (!intent.getBooleanExtra(EXTRA_STOP_SCREEN, false)) return
        try {
            stopService(Intent(this, ProjectionService::class.java))
        } catch (_: Exception) {
        }
        Session.screenOn = false
        syncMediaStatus()
        // 清掉 extra，避免配置变化重建 Activity 时重复执行
        intent.removeExtra(EXTRA_STOP_SCREEN)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleStopScreenExtra()
    }

    /** 避开系统状态栏 / 刘海 / 手势条，保证右侧按钮完整可见、可点 */
    private var colBase: IntArray = intArrayOf(0, 0, 0, 0)

    private fun applyInsets() {
        colBase = intArrayOf(
            btnColumn.paddingLeft, btnColumn.paddingTop,
            btnColumn.paddingRight, btnColumn.paddingBottom
        )
        val root = findViewById<View>(R.id.rootView)
        ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            applyInsetsTo(insets)
            insets
        }
        ViewCompat.requestApplyInsets(root)
        // 备份通道：直接在 decorView 上挂平台监听，确保横屏侧边栏（导航条/挖孔）insets 一定能拿到
        window.decorView.setOnApplyWindowInsetsListener { _, insets ->
            applyInsetsTo(WindowInsetsCompat.toWindowInsetsCompat(insets))
            insets
        }
        window.decorView.requestApplyInsets()
        applySystemInsetsFallback()
    }

    /**
     * 兜底：部分机型的 root 不回调 insets，直接从 decorView 当前值取；
     * 获得焦点后（系统栏隐藏/恢复之后）再补一次，避免按钮被状态栏或刘海切掉。
     */
    private fun applySystemInsetsFallback() {
        val ri = window.decorView.rootWindowInsets ?: return
        applyInsetsTo(WindowInsetsCompat.toWindowInsetsCompat(ri))
    }

    private fun applyInsetsTo(insets: WindowInsetsCompat) {
        val sys = WindowInsetsCompat.Type.systemBars()
        val visible = insets.getInsets(sys)
        // 部分机型在系统栏「可见但 inset 被报成 0」时会漏算，导致内容被导航条/状态栏盖住，
        // 这里用「忽略可见性」的值兜底；只有系统栏确实全部隐藏时才按 0 处理（保持满屏）
        val anyBarVisible = insets.isVisible(WindowInsetsCompat.Type.statusBars()) ||
            insets.isVisible(WindowInsetsCompat.Type.navigationBars())
        val ignoring = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            try {
                insets.getInsetsIgnoringVisibility(sys)
            } catch (e: IllegalArgumentException) {
                visible
            }
        } else {
            visible
        }
        val src = if (anyBarVisible) ignoring else visible
        val cut = insets.getInsets(WindowInsetsCompat.Type.displayCutout())
        val l = maxOf(src.left, cut.left)
        val t = maxOf(src.top, cut.top)
        val r = maxOf(src.right, cut.right)
        val b = maxOf(src.bottom, cut.bottom)
        lastBars = "$l,$t,$r,$b vis=$anyBarVisible"
        if (l == 0 && t == 0 && r == 0 && b == 0) {
            enforceColumnSafeArea()
            return
        }
        btnColumn.setPadding(
            colBase[0], colBase[1] + t,
            colBase[2] + r, colBase[3] + b
        )
        desktopView.setPadding(l, t, r, b)
        enforceColumnSafeArea()
    }

    /**
     * 兜底钳位：窗口按「屏幕坐标」对齐——
     * ① 横屏时系统可能把窗口横向偏移/加宽到超出可见屏幕（挖孔侧只偏移不收缩），
     *    此时按钮列和教师端镜像会一起被切出右侧，需整棵树左移补齐；
     * ② 按钮列右缘至少离屏幕右缘 24dp，保证「摄像直播 / 桌面投屏 / 断开」文字完整可读。
     */
    private fun enforceColumnSafeArea() {
        btnColumn.post {
            val root = findViewById<View>(R.id.rootView) ?: return@post
            val dm = resources.displayMetrics
            val screenW = screenWidth()
            if (screenW <= 400) return@post

            // 只修「小幅度错位」（系统把窗口横向偏移几十~几百 px 的情况）；
            // 数值异常大说明屏幕宽度取错了，宁可不修，避免把整块内容推飞
            val rootLoc = IntArray(2)
            root.getLocationOnScreen(rootLoc)
            val rootBaseLeft = rootLoc[0] - root.translationX
            val winOverflow = rootBaseLeft + root.width - screenW
            root.translationX = if (winOverflow > 0f && winOverflow <= 400f) -winOverflow else 0f

            // 按钮列右缘至少离「屏幕」右缘 24dp（文字本身再内缩 18dp，合计 42dp）
            val minEdge = (24 * dm.density).toInt()
            val colLoc = IntArray(2)
            btnColumn.getLocationOnScreen(colLoc)
            val colBaseRight = colLoc[0] + btnColumn.width - btnColumn.translationX
            lastRawCol = colBaseRight.toInt()
            val overflow = colBaseRight - (screenW - minEdge)
            btnColumn.translationX = if (overflow > 0f && overflow <= 600f) -overflow else 0f
            updateDiagnostics()
        }
    }

    /** 当前朝向下的屏幕宽度：优先取显示真实尺寸，避免 displayMetrics 在旋转后过期 */
    private fun screenWidth(): Int {
        try {
            val p = android.graphics.Point()
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.getRealSize(p)
            if (p.x in 400..20000) return p.x
        } catch (_: Exception) {
        }
        val dm = resources.displayMetrics
        return if (dm.widthPixels in 400..20000) dm.widthPixels else dm.heightPixels
    }

    // ------------------------------------------- 临时诊断浮层（定位横屏截断，联调后删除）

    private var diagView: TextView? = null
    private var lastBars: String = "-"
    /** 按钮列右缘在「钳位前」的屏幕坐标；raw > scr 即证明窗口错位超出屏幕 */
    private var lastRawCol: Int = -1

    private fun initDiagnostics() {
        val root = findViewById<FrameLayout>(R.id.rootView) ?: return
        val tv = TextView(this)
        tv.setTextColor(0xFFFFFFFF.toInt())
        tv.setTextSize(android.util.TypedValue.COMPLEX_UNIT_SP, 10f)
        tv.alpha = 0.55f
        tv.setBackgroundColor(0x99000000.toInt())
        tv.setPadding(6, 4, 6, 4)
        root.addView(
            tv,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.TOP or Gravity.START
            )
        )
        diagView = tv
        updateDiagnostics()
        btnColumn.post { updateDiagnostics() }
        // 诊断必须实时刷新：只在启动/恢复时刷一次会留下陈值，
        // 拿旧的 run/sf 去判定「帧有没有发出去」会得出相反结论
        val tick = object : Runnable {
            override fun run() {
                updateDiagnostics()
                handler.postDelayed(this, 500)
            }
        }
        handler.postDelayed(tick, 500)
    }

    private fun updateDiagnostics() {
        val tv = diagView ?: return
        val root = findViewById<View>(R.id.rootView) ?: return
        val dm = resources.displayMetrics
        val screenW = screenWidth()
        val decorLoc = IntArray(2)
        window.decorView.getLocationOnScreen(decorLoc)
        val colLoc = IntArray(2)
        btnColumn.getLocationOnScreen(colLoc)
        val colScr = colLoc[0] + btnColumn.width
        tv.text = "build $BUILD_STAMP  scr=$screenW  win=${root.width}x${root.height}" +
            "  dm=${dm.widthPixels}x${dm.heightPixels} d=${dm.density}\n" +
            "winXY=${decorLoc[0]},${decorLoc[1]}  bars=$lastBars\n" +
            "col r=${btnColumn.right}  raw=$lastRawCol  colScr=$colScr" +
            "  pad=${btnColumn.paddingRight}  tx=${btnColumn.translationX.toInt()}" +
            "\nsf=${Session.screenFrames} ci=${Session.cameraInputFrames}" +
            " cf=${Session.cameraFrames} au=${Session.audioChunks}" +
            "  scrOn=${Session.screenOn} run=${ProjectionService.running}" +
            "  camOn=${Session.cameraOn} sock=${client?.isOpen}" +
            "\nwhy=${ProjectionService.stopReason}  err=${ProjectionService.lastError}"
    }

    /**
     * manifest 声明了 configChanges，旋转 / 180° 翻转不会重建 Activity：
     * 挖孔会换到另一条短边，必须重新取 insets 并复位钳位，否则按钮列沿用上一朝向的排布。
     */
    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        val root = findViewById<View>(R.id.rootView)
        btnColumn.translationX = 0f
        root?.translationX = 0f
        window.decorView.requestApplyInsets()
        if (root != null) ViewCompat.requestApplyInsets(root)
        applySystemInsetsFallback()
        enforceColumnSafeArea()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) applySystemInsetsFallback()
    }

    override fun onResume() {
        super.onResume()
        // 系统状态栏可手动停止投屏，这里同步一次真实状态。
        // 注意：投屏服务是异步启动的，screenStarting 期间不能判为「已停止」——
        // 否则会把 screen 误置 false 并同步给教师端，导致全屏回显起不来
        if (Session.screenOn && !ProjectionService.running && !screenStarting) {
            Session.screenOn = false
            syncMediaStatus()
        }
        // 从「桌面投屏已停止」通知进入时，清掉残留通知
        if (!ProjectionService.running && ProjectionService.stopReason == "sys-revoke") {
            try {
                (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
                    .cancel(ProjectionService.NOTIFICATION_ID)
            } catch (_: Exception) {
            }
        }
        updateButtons()
        applySystemInsetsFallback()
    }

    override fun onDestroy() {
        // 定时器/心跳都持有 Activity 引用，即使不是主动退出也必须先清掉，避免泄漏
        handler.removeCallbacksAndMessages(null)
        // 相机与解码线程绑定在本实例上，销毁即释放
        try {
            cameraStreamer.release()
        } catch (_: Exception) {
        }
        try {
            decodeExecutor.shutdownNow()
        } catch (_: Exception) {
        }
        // 只有真正退出才拆链路：投屏过程中切到后台，系统可能销毁 Activity，
        // 若此时 teardown 会 stopService + 断开 WebSocket，投屏和回传会一起死
        if (isFinishing) teardown()
        super.onDestroy()
    }

    override fun onBackPressed() {
        confirmAndFinish()
    }

    // ------------------------------------------------------------- 连接

    private fun connect() {
        val ip = intent.getStringExtra(EXTRA_IP) ?: Session.ip
        val port = intent.getIntExtra(EXTRA_PORT, Session.port)
        val token = intent.getStringExtra(EXTRA_TOKEN) ?: Session.token
        if (ip.isBlank() || port <= 0 || token.isBlank()) {
            Toast.makeText(this, "缺少连接参数", Toast.LENGTH_SHORT).show()
            finish()
            return
        }
        Session.ip = ip
        Session.port = port
        Session.token = token

        // 投屏期间切后台，系统可能销毁并重建 Activity：此时必须复用已有的
        // 连接（否则会开出第二条 WebSocket、教师端多出一个控制器），
        // 只把回调重挂到当前界面上
        val existing = Session.client
        if (existing != null) {
            existing.rebind(this)
            client = existing
            connected = existing.isOpen
            handler.removeCallbacks(pingRunnable)
            handler.postDelayed(pingRunnable, PING_INTERVAL_MS)
            updateButtons()
            return
        }

        setOverlay(getString(R.string.status_connecting), false)

        val name = Build.MODEL?.take(24) ?: "Android"
        val uri = URI("ws://$ip:$port")
        val c = TeacherClient(uri, token, name, this)
        client = c
        Session.client = c
        c.connect()
        updateButtons()
    }

    private fun reconnect() {
        if (client != null) return
        connect()
    }

    private fun teardown() {
        handler.removeCallbacksAndMessages(null)
        stopDownlink()
        downlinkFramesEnabled = true
        try {
            cameraStreamer.release()
        } catch (_: Exception) {
        }
        if (Session.screenOn || ProjectionService.running) {
            try {
                stopService(Intent(this, ProjectionService::class.java))
            } catch (_: Exception) {
            }
        }
        // 释放 H.264 流媒体连接
        Session.streamSender?.disconnect()
        Session.streamSender = null
        val c = client
        client = null
        Session.reset()
        try {
            c?.close()
        } catch (_: Exception) {
        }
        try {
            decodeExecutor.shutdownNow()
        } catch (_: Exception) {
        }
    }

    private fun confirmAndFinish() {
        androidx.appcompat.app.AlertDialog.Builder(this)
            .setTitle(R.string.btn_disconnect)
            .setMessage("确定断开并退出操控吗？")
            .setPositiveButton("断开") { _, _ -> finish() }
            .setNegativeButton("取消", null)
            .show()
    }

    // ----------------------------------------------------- TeacherClient 回调

    override fun onSocketOpen() {
        runOnUiThread {
            connected = true
            setOverlay(getString(R.string.waiting_desktop), false)
            handler.removeCallbacks(pingRunnable)
            handler.postDelayed(pingRunnable, PING_INTERVAL_MS)
            syncMediaStatus()
            updateButtons()
        }
    }

    override fun onSocketMessage(text: String) {
        try {
            val json = JSONObject(text)
            when (json.optString("type")) {
                "error" -> runOnUiThread {
                    Toast.makeText(this, json.optString("message", "连接错误"), Toast.LENGTH_LONG)
                        .show()
                }
                "welcome" -> {
                    Log.i(TAG, "收到 welcome: $text")
                    // 重写协议的下行端口（教师端桌面 H.264 推送）
                    val dp = json.optInt("downlinkPort", 0)
                    if (dp > 0) {
                        startDownlinkIfNeeded(dp)
                    }
                    // 教师端联动的 H.264 流媒体端口；0 表示未启动，之后按 控制端口+1 兜底
                    val sp = json.optInt("streamPort", 0)
                    if (sp > 0 && sp != Session.streamPort) {
                        Session.streamPort = sp
                        // 已有流连接指向别的端口时重建（例如旧版本建到了控制端口上）
                        val cur = Session.streamSender
                        if (cur != null && cur.getServerPort() != sp) {
                            cur.disconnect()
                            Session.streamSender = null
                        }
                    }
                }
            }
        } catch (e: Exception) {
            Log.w(TAG, "消息解析失败: ${e.message}")
        }
    }

    override fun onSocketFrame(data: ByteArray) {
        if (data.isEmpty()) return
        if (data[0].toInt() and 0xFF != Session.FRAME_DESKTOP) return
        if (data.size < 3) return
        // 下行 H.264 已经出画面时，不再解码旧 JPEG 帧——两套解码同跑就是卡顿的来源
        if (!downlinkFramesEnabled) return
        if (!frameDecoding.compareAndSet(false, true)) return
        try {
            decodeExecutor.execute {
                val bmp = try {
                    BitmapFactory.decodeByteArray(data, 1, data.size - 1)
                } catch (e: Exception) {
                    Log.w(TAG, "桌面帧解码失败: ${e.message}")
                    null
                } finally {
                    frameDecoding.set(false)
                }
                runOnUiThread {
                    if (bmp != null) {
                        desktopView.setImageBitmap(bmp)
                        if (tipOverlay.visibility == View.VISIBLE) {
                            tipOverlay.visibility = View.GONE
                        }
                    }
                }
            }
        } catch (e: Exception) {
            frameDecoding.set(false)
            Log.w(TAG, "提交解码任务失败: ${e.message}")
        }
    }

    override fun onSocketClosed(code: Int, reason: String, remote: Boolean) {
        runOnUiThread {
            connected = false
            handler.removeCallbacks(pingRunnable)
            setOverlay(getString(R.string.status_closed, code, reason.ifBlank { "closed" }), true)
            // 把「实际连的是哪个地址」一起显示出来。
            //
            // 「Host unreachable」和「Connection refused」是两回事：
            //   前者 = 这个 IP 在网络上根本不存在（教师机 IP 变了、旧地址过期）
            //   后者 = 机器在，但那个端口没监听（教师端服务没启动）
            // 只报一句「已断开」两种情况长得一样，白排查过一轮。
            if (!remote) {
                val target = "${Session.ip}:${Session.port}"
                val hint = when {
                    reason.contains("unreachable", true) ->
                        "\n连的是 $target。该 IP 可能已过期——教师端换了网络，" +
                            "请回到教师端面板重新扫码。"
                    reason.contains("refused", true) ->
                        "\n连的是 $target。机器在但端口没开——教师端「移动操控」面板" +
                            "里点一下「启动服务」。"
                    else -> "\n连的是 $target。"
                }
                Log.w(TAG, "[连接失败] $target → code=$code reason=$reason$hint")
                tipOverlay.text = getString(R.string.status_closed, code, reason.ifBlank { "closed" }) + hint
            }
            // 关掉本地回传，避免对着断开的连接空转
            if (cameraStreamer.isRunning()) cameraStreamer.stop()
            Session.cameraOn = false
            if (ProjectionService.running) {
                stopService(Intent(this, ProjectionService::class.java))
            }
            Session.screenOn = false
            client = null
            Session.client = null
            updateButtons()
        }
    }

    override fun onSocketError(e: Throwable) {
        Log.e(TAG, "WebSocket 错误: ${e.message}")
        runOnUiThread {
            if (!connected) {
                setOverlay("连接失败：${e.message ?: "未知错误"}\n点击画面重试", true)
            }
        }
    }

    // ------------------------------------------------------------- 画面

    private fun setOverlay(text: CharSequence, clickable: Boolean) {
        tipOverlay.text = text
        tipOverlay.visibility = View.VISIBLE
        tipOverlay.isClickable = clickable
        tipOverlay.setOnClickListener {
            if (clickable) {
                tipOverlay.visibility = View.GONE
                tipOverlay.setOnClickListener(null)
                if (client == null) reconnect()
            }
        }
    }

    // ------------------------------------------------------------- 触摸

    private fun setupTouch() {
        desktopView.setOnTouchListener { v, ev ->
            if (desktopView.drawable == null) return@setOnTouchListener false
            val count = ev.pointerCount
            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downX = ev.x
                    downY = ev.y
                    lastX = ev.x
                    lastY = ev.y
                    tapPending = true
                    dragging = false
                    leftDown = false
                    longPressed = false
                    twoFingerPending = false
                    scrollMode = false
                    wheelAcc = 0f
                    sendMove(ev.x, ev.y)
                    handler.postDelayed(longPressRunnable, LONG_PRESS_MS)
                    v.parent?.requestDisallowInterceptTouchEvent(true)
                }

                MotionEvent.ACTION_POINTER_DOWN -> {
                    handler.removeCallbacks(longPressRunnable)
                    if (count == 2 && !dragging) {
                        twoFingerPending = true
                        tapPending = false
                        prevCenterY = centerY(ev)
                    }
                }

                MotionEvent.ACTION_MOVE -> {
                    lastX = ev.x
                    lastY = ev.y
                    if (count >= 2) {
                        val cy = centerY(ev)
                        if (scrollMode || kotlin.math.abs(cy - prevCenterY) > touchSlop ||
                            kotlin.math.abs(ev.x - downX) > touchSlop
                        ) {
                            twoFingerPending = false
                            if (!scrollMode) {
                                handler.removeCallbacks(longPressRunnable)
                                scrollMode = true
                                prevCenterY = cy
                                wheelAcc = 0f
                            } else {
                                wheelAcc += (prevCenterY - cy)
                                prevCenterY = cy
                                while (wheelAcc >= WHEEL_STEP_PX) {
                                    client?.sendSingle(Events.wheel(120))
                                    wheelAcc -= WHEEL_STEP_PX
                                }
                                while (wheelAcc <= -WHEEL_STEP_PX) {
                                    client?.sendSingle(Events.wheel(-120))
                                    wheelAcc += WHEEL_STEP_PX
                                }
                            }
                        }
                    } else {
                        if (tapPending &&
                            (kotlin.math.abs(ev.x - downX) > touchSlop ||
                                kotlin.math.abs(ev.y - downY) > touchSlop)
                        ) {
                            tapPending = false
                            handler.removeCallbacks(longPressRunnable)
                            dragging = true
                            client?.sendSingle(Events.down(0))
                            leftDown = true
                        }
                        if (dragging) {
                            val now = System.currentTimeMillis()
                            if (now - lastMoveAt >= MOVE_THROTTLE_MS) {
                                lastMoveAt = now
                                sendMove(ev.x, ev.y)
                            }
                        }
                    }
                }

                MotionEvent.ACTION_POINTER_UP -> {
                    if (ev.actionIndex == 1 || count > 2) {
                        scrollMode = false
                        twoFingerPending = false
                        wheelAcc = 0f
                    }
                }

                MotionEvent.ACTION_UP -> {
                    handler.removeCallbacks(longPressRunnable)
                    when {
                        twoFingerPending -> {
                            // 双指点按 = 右键
                            sendMove(lastX, lastY)
                            client?.sendEvents(Events.click(2))
                        }
                        tapPending && !longPressed -> {
                            sendMove(ev.x, ev.y)
                            client?.sendEvents(Events.click(0))
                        }
                        leftDown -> {
                            sendMove(ev.x, ev.y)
                            client?.sendSingle(Events.up(0))
                        }
                    }
                    tapPending = false
                    twoFingerPending = false
                    scrollMode = false
                    dragging = false
                    leftDown = false
                    wheelAcc = 0f
                    v.parent?.requestDisallowInterceptTouchEvent(false)
                }

                MotionEvent.ACTION_CANCEL -> {
                    handler.removeCallbacks(longPressRunnable)
                    if (leftDown) client?.sendSingle(Events.up(0))
                    tapPending = false
                    twoFingerPending = false
                    scrollMode = false
                    dragging = false
                    leftDown = false
                }
            }
            true
        }
    }

    private fun centerY(ev: MotionEvent): Float {
        var sum = 0f
        for (i in 0 until ev.pointerCount) sum += ev.getY(i)
        return sum / ev.pointerCount
    }

    /** 触摸点 → 归一化坐标（考虑 fitCenter 的留白） */
    private fun sendMove(x: Float, y: Float) {
        val d = desktopView.drawable ?: return
        val padL = desktopView.paddingLeft.toFloat()
        val padT = desktopView.paddingTop.toFloat()
        val vw = (desktopView.width - desktopView.paddingLeft - desktopView.paddingRight).toFloat()
        val vh = (desktopView.height - desktopView.paddingTop - desktopView.paddingBottom).toFloat()
        var dw = d.intrinsicWidth.toFloat()
        var dh = d.intrinsicHeight.toFloat()
        if (dw <= 0f || dh <= 0f) {
            dw = vw
            dh = vh
        }
        if (vw <= 0f || vh <= 0f) return
        val scale = minOf(vw / dw, vh / dh)
        val dispW = dw * scale
        val dispH = dh * scale
        val left = padL + (vw - dispW) / 2f
        val top = padT + (vh - dispH) / 2f
        val nx = if (dispW > 0f) ((x - left) / dispW).coerceIn(0f, 1f) else 0f
        val ny = if (dispH > 0f) ((y - top) / dispH).coerceIn(0f, 1f) else 0f
        client?.sendSingle(Events.move(nx, ny))
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        val k = KeyMap.map(keyCode) ?: return super.onKeyDown(keyCode, event)
        client?.sendSingle(Events.key(k.vk, true, k.ext))
        return true
    }

    override fun onKeyUp(keyCode: Int, event: KeyEvent?): Boolean {
        val k = KeyMap.map(keyCode) ?: return super.onKeyUp(keyCode, event)
        client?.sendSingle(Events.key(k.vk, false, k.ext))
        return true
    }

    // ------------------------------------------------------------- 顶栏按钮

    private fun setupButtons() {
        btnDisconnect.setOnClickListener { confirmAndFinish() }

        btnCamera.setOnClickListener {
            if (cameraStreamer.isRunning()) {
                // 停止摄像直播 → 回到控制模式（显示教师端桌面）
                cameraStreamer.stop()
                Session.cameraOn = false
                syncMediaStatus()
                updateButtons()
                Toast.makeText(this, "摄像直播已关闭", Toast.LENGTH_SHORT).show()
            } else {
                // 三态互斥：启动摄像直播前先停掉桌面投屏
                if (Session.screenOn || ProjectionService.running) stopScreenCast(null)
                if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA)
                    == PackageManager.PERMISSION_GRANTED
                ) startCameraCast()
                else cameraPermission.launch(Manifest.permission.CAMERA)
            }
        }

        btnCamera.setOnLongClickListener {
            if (cameraStreamer.isRunning()) {
                cameraStreamer.switchFacing(this) { ok, msg ->
                    runOnUiThread {
                        Session.cameraOn = ok
                        syncMediaStatus()
                        updateButtons()
                        if (!ok) Toast.makeText(
                            this, msg ?: "切换摄像头失败", Toast.LENGTH_SHORT
                        ).show()
                    }
                }
                Toast.makeText(this, "已切换前后摄像头", Toast.LENGTH_SHORT).show()
            } else {
                Toast.makeText(this, "长按可切换前后摄像头", Toast.LENGTH_SHORT).show()
            }
            true
        }

        btnScreen.setOnClickListener {

            if (Session.screenOn || ProjectionService.running) {
                // 停止桌面投屏 → 回到控制模式（显示教师端桌面）
                stopScreenCast("桌面投屏已关闭")
            } else {
                // 三态互斥：启动桌面投屏前先停掉摄像直播
                if (cameraStreamer.isRunning()) {
                    cameraStreamer.stop()
                    Session.cameraOn = false
                    syncMediaStatus()
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q &&
                    ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO)
                    != PackageManager.PERMISSION_GRANTED
                ) {
                    audioPermission.launch(Manifest.permission.RECORD_AUDIO)
                } else {
                    launchProjection()
                }
            }
        }
    }

    /**
     * 确保 H.264 流媒体 TCP 连接已建立。
     * 端口取教师端 welcome 消息下发的 streamPort（= 控制端口+1），
     * 未同步时按 控制端口+1 兜底——**绝不能**直接用 Session.port（那是 WebSocket
     * 控制端口，裸 TCP 流打过去会让教师端握手失败并疯狂断连重试，双方都卡）。
     */
    private fun ensureStreamSender(): Boolean {
        val ip = Session.ip
        val port = if (Session.streamPort > 0) Session.streamPort else Session.port + 1
        if (ip.isBlank() || port <= 1) {
            Toast.makeText(this, "缺少服务器地址，无法启动 H.264 流", Toast.LENGTH_LONG).show()
            return false
        }
        val cur = Session.streamSender
        if (cur != null) {
            if (cur.getServerPort() == port) return true
            cur.disconnect()
            Session.streamSender = null
        }
        Session.streamSender = TcpStreamSender(ip, port, deviceId = Build.MODEL ?: "Android")
        Session.streamSender?.connect()
        Log.i(TAG, "H.264 流媒体连接已初始化: $ip:$port")
        return true
    }

    private fun startCameraCast() {
        // 初始化 H.264 流媒体连接（如果尚未连接）
        if (!ensureStreamSender()) return

        // 先显示预览再绑定相机，确保 CameraX 的 surface 在绑定前已就绪
        previewView.visibility = View.VISIBLE
        cameraStreamer.start(this) { ok, msg ->
            runOnUiThread {
                Session.cameraOn = ok
                syncMediaStatus()
                updateButtons()
                if (ok) {
                    val baseline = Session.cameraFrames
                    Toast.makeText(this, "正在启动摄像直播（H.264）…", Toast.LENGTH_SHORT).show()
                    handler.postDelayed({ verifyCameraCast(baseline) }, 1800)
                } else {
                    Toast.makeText(this, msg ?: "摄像直播启动失败", Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    /** 校验摄像头帧是否真的发出去了 */
    private fun verifyCameraCast(baseline: Long) {
        if (!cameraStreamer.isRunning()) return
        if (Session.cameraFrames > baseline) {
            Toast.makeText(this, "摄像直播已开启，画面正在教师端全屏显示", Toast.LENGTH_SHORT).show()
        } else {
            Toast.makeText(
                this,
                "摄像直播已开启但未发出画面，请确认教师端服务在线",
                Toast.LENGTH_LONG
            ).show()
        }
    }

    /** 上次真正发给教师端的媒体开关，用于避免「本地已改、教师端没收到」的不一致 */
    private var syncedCamera: Boolean? = null
    private var syncedScreen: Boolean? = null

    private fun syncMediaStatus() {
        val c = client ?: return
        if (!c.isOpen) return
        c.sendMediaStatus(Session.cameraOn, Session.screenOn)
        syncedCamera = Session.cameraOn
        syncedScreen = Session.screenOn
    }

    // ================================================================
    // 下行链路（重写版 P2）：教师端桌面 → 手机
    //
    // 与旧链路的区别：不再收 JPEG base64 逐帧解码，而是连到教师端的
    // 下行端口收 H.264，用 MediaCodec 硬解后直显到 SurfaceView。
    // 视频层出画面后隐藏旧 ImageView，出问题时可切回。
    // ================================================================

    private var downlink: McDownlinkController? = null

    /** 启动下行链路（幂等）。失败不影响旧的 JPEG 链路。 */
    private fun startDownlinkIfNeeded(port: Int) {
        if (downlink != null) return
        try {
            val wm = resources.displayMetrics
            ScreenMetrics.width = wm.widthPixels
            ScreenMetrics.height = wm.heightPixels
            ScreenMetrics.density = wm.densityDpi
            ScreenMetrics.landscape = wm.widthPixels > wm.heightPixels

            val ip = Session.ip
            if (ip.isBlank()) {
                Log.w(TAG, "下行链路未启动：缺少教师端 IP")
                return
            }

            val ctl = McDownlinkController(deviceId = 1, ui = object : McDownlinkController.Ui {
                override fun onSurfaceReady(surfaceView: SurfaceView) {
                    runOnUiThread {
                        McDownlinkViews.switchToLegacy(surfaceView, desktopView)
                    }
                }

                override fun onFirstPicture() {
                    runOnUiThread {
                        McDownlinkViews.switchToVideo(desktopVideoView, desktopView, tipOverlay)
                        // 有了实时画面，关掉旧的 JPEG 帧解码，省 CPU
                        downlinkFramesEnabled = false
                    }
                }

                override fun onStatus(text: String) {
                    Log.i(TAG, "下行状态: $text")
                }

                override fun onDisconnected(reason: String) {
                    runOnUiThread {
                        McDownlinkViews.switchToLegacy(desktopVideoView, desktopView)
                        // 下行不可用时回退旧链路
                        downlinkFramesEnabled = true
                    }
                    Log.w(TAG, "下行断开: $reason")
                }
            })
            ctl.onSurfaceReady(desktopVideoView)
            ctl.start(ip, port, desktopVideoView)
            downlink = ctl
            // 上行媒体复用同一条连接（UP_VIDEO / UP_AUDIO 通道）
            Session.mcTransport = ctl.uplinkTransport
            Log.i(TAG, "下行链路已启动 $ip:$port（上行媒体共用此连接）")
        } catch (e: Exception) {
            // 下行是新增能力，任何异常都不能影响原有功能
            Log.w(TAG, "下行链路启动失败，回退旧链路", e)
            downlink = null
            downlinkFramesEnabled = true
        }
    }

    /** 关闭下行链路 */
    private fun stopDownlink() {
        try {
            downlink?.stop()
        } catch (_: Exception) {
        }
        downlink = null
        // 连接已随控制器一起关闭，上行不能再往这个句柄写
        Session.mcTransport = null
    }

    // =======================================================================
    // 批注（重写版 P5）
    // =======================================================================

    /**
     * 批注工具栏接线。
     *
     * 与下行共用 `Session.mcTransport` 那条连接（ANNOTATION 通道），
     * 所以批注不需要额外的端口或连接。
     */
    private fun setupAnnotation() {
        val sender = McAnnotationSender { Session.mcTransport }
        annSender = sender
        annotationView.sender = sender
        annotationView.strokeWidthDp = 3

        btnAnnotation.setOnClickListener { setAnnotationOn(!annOn) }

        fun pick(btn: Button, tool: Int) {
            btn.setOnClickListener {
                sender.setTool(tool)
                annotationView.tool = tool
                highlightTool()
            }
        }
        pick(annToolPen, McAnnotationProtocol.TOOL_PEN)
        pick(annToolLine, McAnnotationProtocol.TOOL_LINE)
        pick(annToolArrow, McAnnotationProtocol.TOOL_ARROW)
        pick(annToolRect, McAnnotationProtocol.TOOL_RECT)
        pick(annToolText, McAnnotationProtocol.TOOL_TEXT)
        pick(annToolEraser, McAnnotationProtocol.TOOL_ERASER)

        annUndo.setOnClickListener {
            sender.undo()
            // 本地预览也要跟着退一笔，否则手机上还留着、教师端已经没了
            undoLocalPreview()
        }
        annClear.setOnClickListener {
            sender.clear()
            annotationView.clearLocal()
        }
        annDone.setOnClickListener { setAnnotationOn(false) }

        annotationView.listener = object : McAnnotationView.Listener {
            override fun onDown(x: Float, y: Float) {}
            override fun onMove(x: Float, y: Float) {}
            override fun onUp(x: Float, y: Float) {}

            override fun onTextRequested(x: Float, y: Float) {
                promptText { text ->
                    if (text.isNotBlank()) {
                        annotationView.addText(x, y, text)
                        sender.onText(x, y, text, 32)
                    }
                }
            }
        }
        highlightTool()
    }

    private fun setAnnotationOn(on: Boolean) {
        if (on && Session.mcTransport?.connected != true) {
            Toast.makeText(this, "下行链路未就绪，无法批注", Toast.LENGTH_SHORT).show()
            return
        }
        annOn = on
        annSender?.setEnabled(on)
        annotationView.visibility = if (on) View.VISIBLE else View.GONE
        annotationPanel.visibility = if (on) View.VISIBLE else View.GONE
        btnAnnotation.setBackgroundTintList(
            ContextCompat.getColorStateList(
                this, if (on) R.color.accent else R.color.panel_border
            )
        )
        if (!on) annotationView.clearLocal()
        Log.i(TAG, "批注已${if (on) "开启" else "关闭"}")
    }

    private fun highlightTool() {
        val t = annSender?.tool ?: McAnnotationProtocol.TOOL_PEN
        val map = listOf(
            annToolPen to McAnnotationProtocol.TOOL_PEN,
            annToolLine to McAnnotationProtocol.TOOL_LINE,
            annToolArrow to McAnnotationProtocol.TOOL_ARROW,
            annToolRect to McAnnotationProtocol.TOOL_RECT,
            annToolText to McAnnotationProtocol.TOOL_TEXT,
            annToolEraser to McAnnotationProtocol.TOOL_ERASER
        )
        for ((b, tool) in map) {
            b.setBackgroundTintList(
                ContextCompat.getColorStateList(
                    this, if (t == tool) R.color.accent else R.color.panel_border
                )
            )
        }
    }

    /** 撤销本地预览的最后一笔 */
    private fun undoLocalPreview() {
        annotationView.post { annotationView.undoLastLocal() }
    }

    /** 文字工具的输入框 */
    private fun promptText(onOk: (String) -> Unit) {
        val input = EditText(this).apply {
            hint = getString(R.string.ann_text_hint)
            setSingleLine(false)
            setTextColor(0xFF111111.toInt())
        }
        AlertDialog.Builder(this)
            .setTitle(R.string.ann_text)
            .setView(input)
            .setPositiveButton(android.R.string.ok) { _, _ -> onOk(input.text.toString()) }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    private fun updateButtons() {
        val camOn = cameraStreamer.isRunning()
        Session.cameraOn = camOn
        val scrOn = ProjectionService.running || screenStarting
        Session.screenOn = scrOn

        // 显示策略（三态互斥）：
        //   控制模式 → 手机显示教师端桌面；摄像直播 → 手机显示本机摄像头画面
        desktopView.visibility = if (camOn) View.INVISIBLE else View.VISIBLE
        previewView.visibility = if (camOn) View.VISIBLE else View.GONE

        btnCamera.backgroundTintList =
            ContextCompat.getColorStateList(this, if (camOn) R.color.accent else R.color.panel_border)
        btnScreen.backgroundTintList =
            ContextCompat.getColorStateList(this, if (scrOn) R.color.accent else R.color.panel_border)
        // 本地状态变了但教师端手上还是旧值时补发一次，保证全屏回显跟着开关走
        if (syncedCamera != camOn || syncedScreen != scrOn) syncMediaStatus()
    }

    // ------------------------------------------------------------- 回传接口

    override fun isReady(): Boolean = client?.isOpen == true && Session.cameraOn

    override fun onCameraFrame(jpeg: ByteArray) {
        client?.sendMedia(Session.FRAME_CAMERA, jpeg)
        Session.cameraFrames += 1
    }
}
