package com.training.mobilecontrol

import android.util.Log
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 移动操控下行客户端（重写版 P2 I/O）—— 安卓端连接教师端，收教师端桌面 H.264。
 *
 * 与旧 `TcpStreamSender` 的关键区别（P0 教训逐条对应）：
 *
 * | 旧缺陷 | 本类做法 |
 * |---|---|
 * | 编码线程上同步阻塞写 | 发送只往 [McSendQueue] 投递；写 socket 只有一个线程 |
 * | 多线程并发写同一个流 | 单写者线程 |
 * | 重连 5 次后静默停摆 | 无限指数退避重连（1/2/4/8s 封顶），并通过回调上报状态 |
 * | `lastSendTime` 从不检查 | 写线程每轮检查队列看门狗，卡住就主动重连 |
 * | 无增量解析，字节流错位 | [McFrameReader] 处理 TCP 分片；魔数/长度非法立即断链 |
 *
 * 线程结构：连接线程 + 读线程 + 写线程 + 心跳（复用写线程的循环节拍）。
 */
class McTransport(
    private val serverIp: String,
    private val serverPort: Int,
    private val deviceId: Int,
    private val listener: Listener
) {
    interface Listener {
        fun onConnected()
        fun onClientAck(accepted: Boolean, downlink: DownlinkParams?, reason: String?)
        /** 教师端桌面帧（Annex-B） */
        fun onDesktopFrame(frame: ByteArray, isKey: Boolean, hasParamSet: Boolean)
        fun onDisconnected(reason: String)
    }

    companion object {
        private const val TAG = "McTransport"
        private const val CONNECT_TIMEOUT_MS = 5000
        private const val HEARTBEAT_INTERVAL_MS = 3000L
        private const val RECONNECT_MAX_MS = 8000L
        /** 写超时看门狗：这么久没能成功写出一帧就重连 */
        private const val WRITE_STALL_TIMEOUT_MS = 5000L
    }

    /** 服务端协商下来的下行参数 */
    data class DownlinkParams(
        val width: Int,
        val height: Int,
        val fps: Int,
        val bitrateBps: Int
    )

    private val running = AtomicBoolean(false)
    private val queue = McSendQueue(capacity = 32, keyFrameReserve = 4)
    private var socket: Socket? = null

    @Volatile
    private var downlinkParams: DownlinkParams? = null
        private set

    @Volatile
    private var handshakeDone = false

    /** Socket 已连接（不一定完成握手） */
    @Volatile
    private var socketConnected = false

    /** 完全就绪：Socket 连接 + 握手完成 */
    val connected: Boolean get() = handshakeDone

    /** Socket 层已连接（可用于发送上行媒体帧） */
    val isSocketConnected: Boolean get() = socketConnected

    /** 启动（幂等） */
    fun start() {
        if (running.getAndSet(true)) return
        Thread(::connectLoop, "McConnect").apply { isDaemon = true; start() }
    }

    /** 停止 */
    fun stop() {
        running.set(false)
        closeSocketQuietly()
        queue.close()
        Log.i(TAG, "下行客户端已停止")
    }

    fun stats(): Map<String, Long> = queue.stats()

    // -----------------------------------------------------------------------
    // 连接循环
    // -----------------------------------------------------------------------

    private fun connectLoop() {
        var delayMs = 1000L
        while (running.get()) {
            var s: Socket? = null
            try {
                Log.i(TAG, "连接教师端 $serverIp:$serverPort")
                val sock = Socket()
                sock.tcpNoDelay = true
                sock.keepAlive = true
                sock.soTimeout = 0 // 读线程自己管超时
                sock.connect(InetSocketAddress(serverIp, serverPort), CONNECT_TIMEOUT_MS)
                s = sock
                socket = sock
                socketConnected = true
                delayMs = 1000L

                val input = DataInputStream(BufferedInputStream(sock.getInputStream(), 128 * 1024))
                val output = DataOutputStream(BufferedOutputStream(sock.getOutputStream(), 128 * 1024))
                val reader = McFrameReader()

                handshakeDone = false
                // 写线程必须在握手之前起来，否则 ClientHello 根本发不出去
                startWriterLoop(output)
                sendClientHello()
                listener.onConnected()

                readLoop(sock, input, reader)

                if (running.get()) {
                    listener.onDisconnected("对端关闭连接")
                }
            } catch (e: Exception) {
                if (running.get()) {
                    Log.w(TAG, "连接异常: ${e.message}")
                    listener.onDisconnected(e.message ?: "连接异常")
                }
            } finally {
                handshakeDone = false
                socketConnected = false
                downlinkParams = null
                closeSocketQuietly()
            }

            if (!running.get()) break
            Log.i(TAG, "${delayMs}ms 后重连")
            Thread.sleep(delayMs)
            delayMs = (delayMs * 2).coerceAtMost(RECONNECT_MAX_MS)
        }
        Log.i(TAG, "连接循环退出")
    }

    /** 读循环：解析帧并分发。任何协议错误都直接断链（由外层重连） */
    private fun readLoop(sock: Socket, input: DataInputStream, reader: McFrameReader) {
        val buf = ByteArray(64 * 1024)
        while (running.get() && !sock.isClosed) {
            val n = input.read(buf)
            if (n <= 0) return
            reader.push(buf, n)
            if (reader.resetIfOversized()) {
                Log.w(TAG, "字节流错位，缓冲区已复位")
                continue
            }
            while (true) {
                val frame = reader.nextFrame() ?: break
                dispatch(frame)
            }
        }
    }

    private fun dispatch(frame: McFrameReader.Frame) {
        when (frame.type) {
            McProtocol.Msg.CLIENT_ACK -> {
                val v = runCatching {
                    org.json.JSONObject(String(frame.payload))
                }.getOrNull()
                if (v == null) {
                    Log.w(TAG, "ClientAck 解析失败")
                    return
                }
                val accepted = v.optBoolean("accepted", false)
                val reason = if (v.isNull("reason")) null else v.optString("reason")
                val dl = if (v.has("downlink")) {
                    val d = v.getJSONObject("downlink")
                    DownlinkParams(
                        d.optInt("width"), d.optInt("height"),
                        d.optInt("fps"), d.optInt("bitrateBps")
                    )
                } else null
                downlinkParams = dl
                handshakeDone = accepted
                Log.i(TAG, "ClientAck: accepted=$accepted 下行=$dl reason=$reason")
                if (accepted) startHeartbeat()
                listener.onClientAck(accepted, dl, reason)
            }

            McProtocol.Msg.DESKTOP_FRAME -> {
                listener.onDesktopFrame(frame.payload, frame.isKeyFrame, frame.hasParamSet)
            }

            McProtocol.Msg.HEARTBEAT -> {
                // 回 Ack，维持链路
                enqueue(McProtocol.Msg.HEARTBEAT_ACK, 0, McProtocol.Stream.CONTROL, ByteArray(0), false)
            }

            McProtocol.Msg.START_PULL, McProtocol.Msg.STOP_PULL,
            McProtocol.Msg.REQUEST_KEY_FRAME, McProtocol.Msg.RECONFIGURE_DOWNLINK ->
                Log.i(TAG, "收到会话指令 type=0x%02X（P3/P4 接入）".format(frame.type))

            else -> {
                // 未知类型：按协议约定断开，避免两端状态漂移
                Log.w(TAG, "未知消息类型 0x%02X，断开重连".format(frame.type))
                closeSocketQuietly()
            }
        }
    }

    // -----------------------------------------------------------------------
    // 发送
    // -----------------------------------------------------------------------

    private fun sendClientHello() {
        val metricsHolder = ScreenMetrics
        val json = org.json.JSONObject().apply {
            put("deviceId", deviceId)
            put("supportsCamera", true)
            put("supportsScreen", true)
            put("supportsAudio", true)
            put("supportsHevc", false)
            put("screenWidth", metricsHolder.width)
            put("screenHeight", metricsHolder.height)
            put("screenDensity", metricsHolder.density)
            put("landscape", metricsHolder.landscape)
        }
        enqueue(
            McProtocol.Msg.CLIENT_HELLO, 0, McProtocol.Stream.CONTROL,
            json.toString().toByteArray(Charsets.UTF_8), false
        )
    }

    /** 投递一帧到发送队列（非阻塞） */
    fun enqueue(type: Int, flags: Int, streamId: Int, payload: ByteArray, isKey: Boolean): McSendQueue.OfferResult {
        if (!running.get()) return McSendQueue.OfferResult.REJECTED
        return queue.offer(
            McSendQueue.Item(
                type = type,
                flags = flags,
                stream = streamId,
                payload = payload,
                isKeyFrame = isKey
            )
        )
    }

    /** 响应服务端的会话指令 */
    fun sendStartPullAck() = enqueue(
        McProtocol.Msg.START_PULL_ACK, 0, McProtocol.Stream.CONTROL, ByteArray(0), false
    )

    fun sendStopPullAck(reason: String) {
        val body = org.json.JSONObject().put("reason", reason).toString().toByteArray()
        enqueue(McProtocol.Msg.STOP_PULL_ACK, 0, McProtocol.Stream.CONTROL, body, false)
    }

    /** 上报输入事件（P3 接入） */
    fun sendInputEvent(json: String) = enqueue(
        McProtocol.Msg.INPUT_EVENT, 0, McProtocol.Stream.CONTROL, json.toByteArray(), false
    )

    /** 上报批注图元（协议字节，见 [McAnnotationProtocol]） */
    fun sendAnnotationBytes(bytes: ByteArray): McSendQueue.OfferResult = enqueue(
        McProtocol.Msg.ANNOTATION_OP, 0, McProtocol.Stream.ANNOTATION, bytes, false
    )

    /**
     * 上行媒体：摄像头 / 桌面 H.264（Annex-B）。
     *
     * 走同一条连接、但用独立的 UP_VIDEO 通道，因此与下行教师桌面互不影响。
     * 关键帧标记由调用方给出（教师端据此知道该帧可作为解码起点）。
     */
    fun sendMediaVideo(annexb: ByteArray, isKey: Boolean, hasParamSet: Boolean): McSendQueue.OfferResult {
        var flags = 0
        if (isKey) flags = flags or McProtocol.Flags.KEY_FRAME
        if (hasParamSet) flags = flags or McProtocol.Flags.CONFIG
        return enqueue(
            McProtocol.Msg.MEDIA_FRAME, flags, McProtocol.Stream.UP_VIDEO, annexb, isKey
        )
    }

    /**
     * 上行音频（AAC）。
     *
     * 用 AAC 而不是 PCM：48kHz 单声道 PCM 100ms 一块就是 96KB/s，
     * 白白占带宽；AAC 同等音质约 16KB/s。教师端 mpegaudioparse 两种都认。
     */
    fun sendMediaAudio(aac: ByteArray): McSendQueue.OfferResult = enqueue(
        McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_AUDIO, aac, false
    )

    // -----------------------------------------------------------------------
    // 心跳与写线程
    // -----------------------------------------------------------------------

    private var heartbeatThread: Thread? = null

    private fun startHeartbeat() {
        heartbeatThread?.interrupt()
        heartbeatThread = Thread({
            var tick = 0
            while (running.get() && handshakeDone) {
                val body = org.json.JSONObject()
                    .put("ts", System.currentTimeMillis())
                // 把手机自己的发送计数带上去。
                //
                // 为什么需要：教师端只知道自己收到几帧，分不清
                // 「手机根本没编码出来」和「帧发出去了但路上丢了」。
                // 手机连不上 adb、安卓日志看不到，心跳是唯一能把
                // 手机侧数字送到教师端控制台的通道。
                val s = queue.stats()
                body.put("qOffered", s["offered"] ?: 0L)
                    .put("qSent", s["sent"] ?: 0L)
                    .put("qRejected", s["rejected"] ?: 0L)
                    .put("qDroppedOld", s["droppedOld"] ?: 0L)
                    .put("qBacklog", s["backlog"] ?: 0L)
                    .put("vidFrames", Session.screenFrames)
                    .put("camFrames", Session.cameraFrames)
                    .put("camInputFrames", Session.cameraInputFrames)
                    .put("audioChunks", Session.audioChunks)
                    .put("audioNote", Session.audioNote)
                    // 装的是哪个包 + 摄像头按几度转正。
                    // 手机连不上 adb，「改了没生效」和「转没转」全靠这两行从
                    // 教师端控制台上判断——写死的构建号和没落盘的日志害我们
                    // 白跑过好几轮。
                    .put("build", BuildInfo.stamp)
                    .put("camRot", Session.cameraRotation)
                    .put("camSrc", Session.cameraSrcSize)
                    // 旋转的三个输入/输出：缓冲尺寸、CameraX 原始上报、显示物理转角、
                    // 最终采用值 + 来源。横屏不跟随时，靠这四个数一眼看出是
                    // 「显示没转」还是「公式算错」还是「退回了 camerax」。
                    .put("camXRot", Session.cameraXRotaDeg)
                    .put("camDisp", Session.cameraDisplayDeg)
                    .put("camRotSrc", Session.cameraRotSrc)
                    // 手机自己认为摄像/桌面投屏各是什么状态。
                    // 「退出桌面投屏后教师端还挂着画面」到底是手机没停、
                    // 还是停了教师端没收，靠这两个布尔值分界——
                    // 旧 WS 的 媒体状态 那条消息一旦没连上就永远看不到。
                    .put("cam", Session.cameraOn)
                    .put("scr", Session.screenOn)
                    // 编码器内部快照：手机连不上 adb，logcat 拿不到，
                // 「进帧 1505、出帧 0」这类问题只能靠它在教师端控制台上定位
                .put("encDiag", Session.encoderDiag)
                // 每 10 个心跳（30s）打一行 Android 日志，方便用户口头反馈
                if (tick++ % 10 == 0) {
                    Log.i(TAG, "上行统计 ${s}")
                }
                enqueue(
                    McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL,
                    body.toString().toByteArray(), false
                )
                try {
                    Thread.sleep(HEARTBEAT_INTERVAL_MS)
                } catch (_: InterruptedException) {
                    break
                }
            }
        }, "McHeartbeat").apply { isDaemon = true; start() }
    }

    /** 写线程（单写者）。由 connectLoop 在连接建立后启动，连接断开即退出。 */
    fun startWriterLoop(output: DataOutputStream) {
        Thread({
            while (running.get() && socket?.isClosed == false) {
                val batch = queue.pollBatch(4)
                if (batch.isEmpty()) {
                    // 看门狗：队列里有东西却一直发不出去 → 主动断链重连
                    if (queue.isStalled(WRITE_STALL_TIMEOUT_MS)) {
                        Log.w(TAG, "发送看门狗超时（${queue.stats()}），主动重连")
                        closeSocketQuietly()
                    }
                    try {
                        Thread.sleep(5)
                    } catch (_: InterruptedException) {
                        break
                    }
                    continue
                }
                try {
                    for (item in batch) {
                        val bytes = McProtocol.encode(item.type, item.flags, item.stream, item.payload)
                        output.write(bytes)
                    }
                    output.flush()
                    queue.onSent(batch.size)
                } catch (e: Exception) {
                    Log.w(TAG, "写失败，断开重连: ${e.message}")
                    closeSocketQuietly()
                    break
                }
            }
        }, "McWriter").apply { isDaemon = true; start() }
    }

    private fun closeSocketQuietly() {
        try {
            socket?.close()
        } catch (_: Exception) {
        }
        socket = null
    }
}

/** 手机屏幕参数（握手时上报给教师端做分辨率协商） */
object ScreenMetrics {
    var width: Int = 1080
    var height: Int = 1920
    var density: Int = 480
    var landscape: Boolean = false
}
