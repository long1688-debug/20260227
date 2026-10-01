package com.training.mobilecontrol

import android.util.Log
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.Socket

/**
 * 流媒体二进制传输协议
 *
 * 帧格式:
 * ┌──────────┬──────┬───────┬──────────────────────┐
 * │ Magic    │ Type │ Flags │ Payload Length       │
 * │ 0x4D43   │ 1B   │ 1B    │ 4B (Big Endian)      │
 * └──────────┴──────┴───────┴──────────────────────┘
 *
 * Type:
 *   0x01 = H.264 NALU (视频)
 *   0x02 = AAC Frame (音频)
 *   0x03 = Control (控制命令)
 *   0x04 = I-Frame Request (请求 I 帧)
 *   0x05 = Stats Report (统计上报)
 *
 * Flags:
 *   Bit 0 = Key Frame (I 帧)
 *   Bit 1 = Audio
 *   Bit 2-7 = Reserved
 */
object StreamProtocol {
    const val MAGIC: Short = 0x4D43.toShort()
    const val HEADER_SIZE = 8  // 2 (magic) + 1 (type) + 1 (flags) + 4 (length)

    // Frame types
    const val TYPE_VIDEO_NALU = 0x01.toByte()
    const val TYPE_AUDIO_AAC = 0x02.toByte()
    const val TYPE_CONTROL = 0x03.toByte()
    const val TYPE_IFRAME_REQUEST = 0x04.toByte()
    const val TYPE_STATS = 0x05.toByte()

    // Flags
    const val FLAG_KEY_FRAME = 0x01.toByte()
    const val FLAG_AUDIO = 0x02.toByte()
}

/**
 * TCP 流媒体发送器 (安卓端)
 *
 * 负责将编码后的 H.264/AAC 数据按照二进制协议发送到教师端
 * 支持:
 * - 自动重连
 * - 发送统计
 * - 流控反馈
 */
class TcpStreamSender(
    private val serverIp: String,
    private val serverPort: Int,
    private val deviceId: String
) {
    companion object {
        private const val TAG = "TcpStreamSender"
        private const val CONNECT_TIMEOUT_MS = 5000
        private const val RECONNECT_DELAY_MS = 2000
        private const val MAX_RECONNECT_ATTEMPTS = 5
    }

    private var socket: Socket? = null
    private var outputStream: DataOutputStream? = null
    private val isConnected = java.util.concurrent.atomic.AtomicBoolean(false)
    private var reconnectAttempts = 0

    /** 发送统计 */
    @Volatile
    var totalBytesSent: Long = 0
    @Volatile
    var totalFramesSent: Long = 0
    @Volatile
    var lastSendTime: Long = 0

    /** 连接状态回调 */
    interface ConnectionListener {
        fun onConnected()
        fun onDisconnected(reason: String)
        fun onReconnecting(attempt: Int)
    }

    private var connectionListener: ConnectionListener? = null

    fun setConnectionListener(listener: ConnectionListener) {
        connectionListener = listener
    }

    /** 服务端口（供外部判断已有连接是否指向正确端口） */
    fun getServerPort(): Int = serverPort

    /** 连接到服务器 */
    fun connect() {
        if (isConnected.get()) {
            return
        }

        Thread(::connectLoop, "TcpSender").apply {
            isDaemon = true
            start()
        }
    }

    /** 断开连接 */
    fun disconnect() {
        isConnected.set(false)
        try {
            outputStream?.close()
            socket?.close()
        } catch (e: Exception) {
            // 忽略关闭异常
        }
        outputStream = null
        socket = null
    }

    /** 发送视频 NALU */
    fun sendVideoNalu(data: ByteArray, isKeyFrame: Boolean, timestampUs: Long) {
        if (!isConnected.get() || outputStream == null) {
            return
        }

        try {
            val flags = if (isKeyFrame) StreamProtocol.FLAG_KEY_FRAME else 0

            writeFrame(
                type = StreamProtocol.TYPE_VIDEO_NALU,
                flags = flags,
                payload = data
            )

            totalBytesSent += data.size + StreamProtocol.HEADER_SIZE
            totalFramesSent++
            lastSendTime = System.currentTimeMillis()

        } catch (e: Exception) {
            handleSendError(e)
        }
    }

    /** 发送音频 AAC 帧 */
    fun sendAudioAac(data: ByteArray, timestampUs: Long) {
        if (!isConnected.get() || outputStream == null) {
            return
        }

        try {
            writeFrame(
                type = StreamProtocol.TYPE_AUDIO_AAC,
                flags = StreamProtocol.FLAG_AUDIO,
                payload = data
            )

            totalBytesSent += data.size + StreamProtocol.HEADER_SIZE
            lastSendTime = System.currentTimeMillis()

        } catch (e: Exception) {
            handleSendError(e)
        }
    }

    /** 发送控制命令 */
    fun sendControlCommand(command: String) {
        if (!isConnected.get() || outputStream == null) {
            return
        }

        try {
            writeFrame(
                type = StreamProtocol.TYPE_CONTROL,
                flags = 0,
                payload = command.toByteArray(Charsets.UTF_8)
            )
        } catch (e: Exception) {
            handleSendError(e)
        }
    }

    /** 发送统计上报 */
    fun sendStats(fps: Float, bitrate: Int, latencyMs: Long) {
        if (!isConnected.get() || outputStream == null) {
            return
        }

        try {
            val statsJson = """
                {
                    "deviceId": "$deviceId",
                    "fps": $fps,
                    "bitrate": $bitrate,
                    "latencyMs": $latencyMs,
                    "totalBytes": $totalBytesSent,
                    "totalFrames": $totalFramesSent,
                    "timestamp": ${System.currentTimeMillis()}
                }
            """.trimIndent()

            writeFrame(
                type = StreamProtocol.TYPE_STATS,
                flags = 0,
                payload = statsJson.toByteArray(Charsets.UTF_8)
            )
        } catch (e: Exception) {
            handleSendError(e)
        }
    }

    /** 连接循环 (支持自动重连) */
    private fun connectLoop() {
        isConnected.set(true)
        reconnectAttempts = 0

        while (isConnected.get()) {
            try {
                socket = Socket().apply {
                    soTimeout = 30000  // 30 秒读超时
                    tcpNoDelay = true  // 禁用 Nagle 算法，降低延迟
                    keepAlive = true
                }
                socket?.connect(
                    java.net.InetSocketAddress(serverIp, serverPort),
                    CONNECT_TIMEOUT_MS
                )

                outputStream = DataOutputStream(socket?.getOutputStream())
                reconnectAttempts = 0

                // 发送握手消息
                sendHandshake()

                connectionListener?.onConnected()
                Log.i(TAG, "已连接到 $serverIp:$serverPort")

                // 等待连接断开
                waitForDisconnect()

                // 走到这里说明连接被服务端关闭（waitForDisconnect 正常返回）。
                // 必须延时再重连：之前这里是无间隔热重连，一旦连错端口
                // （如把裸 TCP 流打到 WebSocket 端口），会以最快速度无限冲击教师端，
                // 表现为双方 CPU 飙高、界面卡顿。
                if (isConnected.get()) {
                    connectionListener?.onDisconnected("连接被服务端关闭")
                    Log.w(TAG, "连接被服务端关闭，${RECONNECT_DELAY_MS}ms 后重连")
                    Thread.sleep(RECONNECT_DELAY_MS.toLong())
                }

            } catch (e: Exception) {
                if (!isConnected.get()) break

                reconnectAttempts++
                if (reconnectAttempts > MAX_RECONNECT_ATTEMPTS) {
                    Log.e(TAG, "重连次数超限，停止重连")
                    connectionListener?.onDisconnected("重连次数超限")
                    break
                }

                connectionListener?.onReconnecting(reconnectAttempts)
                Log.w(TAG, "连接失败，${RECONNECT_DELAY_MS}ms 后重连 ($reconnectAttempts/$MAX_RECONNECT_ATTEMPTS): ${e.message}")

                Thread.sleep(RECONNECT_DELAY_MS.toLong())
            }
        }

        isConnected.set(false)
    }

    /** 发送握手消息 */
    private fun sendHandshake() {
        val handshakeJson = """
            {
                "type": "handshake",
                "deviceId": "$deviceId",
                "version": 1,
                "timestamp": ${System.currentTimeMillis()}
            }
        """.trimIndent()

        writeFrame(
            type = StreamProtocol.TYPE_CONTROL,
            flags = 0,
            payload = handshakeJson.toByteArray(Charsets.UTF_8)
        )
    }

    /** 等待连接断开 */
    private fun waitForDisconnect() {
        val inputStream = DataInputStream(socket?.getInputStream())
        val buffer = ByteArray(1024)

        try {
            while (isConnected.get()) {
                val bytesRead = inputStream.read(buffer)
                if (bytesRead < 0) {
                    break  // 连接已关闭
                }

                // 处理服务器下发的命令 (如 I 帧请求、码率调整等)
                val command = String(buffer, 0, bytesRead, Charsets.UTF_8)
                handleServerCommand(command)
            }
        } catch (e: IOException) {
            // 连接断开
        }
    }

    /** 处理服务器命令 */
    private fun handleServerCommand(command: String) {
        try {
            val json = org.json.JSONObject(command)
            val cmd = json.optString("cmd", "")

            when (cmd) {
                // 教师端 10s 一次的保活心跳（防止 30s 读超时断连），忽略即可
                "heartbeat" -> {
                }
                "request_iframe" -> {
                    // 通知编码器生成 I 帧
                    Log.d(TAG, "收到 I 帧请求")
                }
                "adjust_bitrate" -> {
                    val newBitrate = json.optInt("bitrate", 0)
                    Log.d(TAG, "收到码率调整: $newBitrate")
                }
                else -> {
                    Log.w(TAG, "未知命令: $cmd")
                }
            }
        } catch (e: Exception) {
            Log.w(TAG, "解析服务器命令失败: ${e.message}")
        }
    }

    /** 写入一帧数据 */
    private fun writeFrame(type: Byte, flags: Byte, payload: ByteArray) {
        outputStream?.apply {
            writeShort(StreamProtocol.MAGIC.toInt())
            writeByte(type.toInt())
            writeByte(flags.toInt())
            writeInt(payload.size)
            write(payload)
            flush()
        }
    }

    /** 处理发送错误 */
    private fun handleSendError(e: Exception) {
        Log.e(TAG, "发送失败: ${e.message}")
        disconnect()
        connectionListener?.onDisconnected(e.message ?: "发送失败")
    }

    /** 获取发送统计 */
    fun getStats(): Map<String, Any> = mapOf(
        "connected" to isConnected.get(),
        "totalBytesSent" to totalBytesSent,
        "totalFramesSent" to totalFramesSent,
        "reconnectAttempts" to reconnectAttempts,
        "lastSendTime" to lastSendTime
    )
}
