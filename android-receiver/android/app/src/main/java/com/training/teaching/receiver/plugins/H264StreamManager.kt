package com.training.teaching.receiver.plugins

import android.content.Context
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.util.Log
import java.io.DataOutputStream
import java.net.Socket
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean

/**
 * H.264 屏幕流管理器
 *
 * 使用 MediaCodec 进行 H.264 硬件编码，通过 TCP 连接到教师端。
 * 确保在每个 IDR 帧前输出 SPS/PPS 参数集，使 WebCodecs 解码器能够正确配置。
 */
object H264StreamManager {
    private const val TAG = "H264StreamManager"

    // 协议常量
    private const val MAGIC: Short = 0x4D43.toShort()
    private const val TYPE_VIDEO_NALU: Byte = 0x01
    private const val TYPE_CONTROL: Byte = 0x03
    private const val FLAG_KEY_FRAME: Byte = 0x01

    // 编码参数
    private const val BITRATE = 2_000_000 // 2 Mbps
    private const val FRAME_RATE = 30
    private const val I_FRAME_INTERVAL = 2 // 每 2 秒一个 IDR 帧

    // 状态
    private var mediaProjection: MediaProjection? = null
    private var mediaCodec: MediaCodec? = null
    private var virtualDisplay: VirtualDisplay? = null
    private var tcpSocket: Socket? = null
    private var tcpOutputStream: DataOutputStream? = null
    private var codecThread: HandlerThread? = null
    private var codecHandler: Handler? = null
    private val isStreaming = AtomicBoolean(false)

    // SPS/PPS 缓存
    private var spsBuffer: ByteArray? = null
    private var ppsBuffer: ByteArray? = null

    /**
     * 启动 H.264 屏幕流
     *
     * @param projection MediaProjection 实例
     * @param context Android Context
     * @param serverIp 教师端 IP 地址
     * @param serverPort 教师端端口（默认 19282）
     * @param width 视频宽度
     * @param height 视频高度
     * @param deviceId 设备 ID（用于握手）
     */
    fun startStream(
        projection: MediaProjection?,
        context: Context,
        serverIp: String,
        serverPort: Int = 19282,
        width: Int = 1280,
        height: Int = 720,
        deviceId: String = "android-device"
    ) {
        if (projection == null || isStreaming.get()) {
            Log.w(TAG, "无法启动流：projection=$projection, isStreaming=${isStreaming.get()}")
            return
        }

        mediaProjection = projection
        isStreaming.set(true)
        spsBuffer = null
        ppsBuffer = null

        try {
            // 1. 创建 MediaCodec 编码器
            createEncoder(width, height)

            // 2. 连接 TCP 服务器
            connectTcp(serverIp, serverPort, deviceId)

            // 3. 创建 VirtualDisplay
            createVirtualDisplay(context, width, height)

            // 4. 启动编码线程
            startCodecThread()

            Log.i(TAG, "H.264 流已启动：${width}x${height} @ ${FRAME_RATE}fps, $serverIp:$serverPort")
        } catch (e: Exception) {
            Log.e(TAG, "启动 H.264 流失败", e)
            stopStream()
        }
    }

    /**
     * 停止 H.264 屏幕流
     */
    fun stopStream() {
        isStreaming.set(false)

        // 停止编码线程
        codecThread?.quitSafely()
        codecThread = null
        codecHandler = null

        // 释放 VirtualDisplay
        virtualDisplay?.release()
        virtualDisplay = null

        // 停止并释放 MediaCodec
        try {
            mediaCodec?.stop()
            mediaCodec?.release()
        } catch (e: Exception) {
            Log.e(TAG, "释放 MediaCodec 失败", e)
        }
        mediaCodec = null

        // 关闭 TCP 连接
        try {
            tcpOutputStream?.close()
            tcpSocket?.close()
        } catch (e: Exception) {
            Log.e(TAG, "关闭 TCP 连接失败", e)
        }
        tcpOutputStream = null
        tcpSocket = null

        // 停止 MediaProjection
        mediaProjection?.stop()
        mediaProjection = null

        // 清除 SPS/PPS 缓存
        spsBuffer = null
        ppsBuffer = null

        Log.i(TAG, "H.264 流已停止")
    }

    /**
     * 创建 MediaCodec H.264 编码器
     */
    private fun createEncoder(width: Int, height: Int) {
        // 确保宽高为偶数（MediaCodec 要求）
        val alignedWidth = width and 1.inv()
        val alignedHeight = height and 1.inv()

        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, alignedWidth, alignedHeight).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, BITRATE)
            setInteger(MediaFormat.KEY_FRAME_RATE, FRAME_RATE)
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, I_FRAME_INTERVAL)
        }

        // 创建编码器
        mediaCodec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC).apply {
            configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            start()

            Log.i(TAG, "MediaCodec 编码器已创建：${alignedWidth}x${alignedHeight}")
        }
    }

    /**
     * 创建 VirtualDisplay
     */
    private fun createVirtualDisplay(context: Context, width: Int, height: Int) {
        val surface = mediaCodec?.createInputSurface()

        if (surface == null) {
            Log.e(TAG, "无法创建编码器输入 Surface")
            return
        }

        virtualDisplay = mediaProjection?.createVirtualDisplay(
            "H264ScreenStream",
            width,
            height,
            context.resources.displayMetrics.densityDpi,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
            surface,
            null,
            null
        )

        Log.i(TAG, "VirtualDisplay 已创建：${width}x${height}")
    }

    /**
     * 连接 TCP 服务器
     */
    private fun connectTcp(serverIp: String, serverPort: Int, deviceId: String) {
        tcpSocket = Socket(serverIp, serverPort)
        tcpOutputStream = DataOutputStream(tcpSocket?.outputStream)

        // 发送握手消息
        sendHandshake(deviceId)

        Log.i(TAG, "TCP 连接已建立：$serverIp:$serverPort")
    }

    /**
     * 发送握手消息
     */
    private fun sendHandshake(deviceId: String) {
        val handshakeJson = """{"type":"handshake","deviceId":"$deviceId"}"""
        sendFrame(TYPE_CONTROL, 0, handshakeJson.toByteArray())
        Log.i(TAG, "握手消息已发送：$deviceId")
    }

    /**
     * 启动编码线程
     */
    private fun startCodecThread() {
        codecThread = HandlerThread("H264CodecThread").apply { start() }
        codecHandler = Handler(codecThread!!.looper)

        // 在编码线程中处理输出
        codecHandler?.post {
            encodeLoop()
        }
    }

    /**
     * 编码循环：从 MediaCodec 读取编码后的数据并发送到 TCP
     */
    private fun encodeLoop() {
        val codec = mediaCodec ?: return
        val bufferInfo = MediaCodec.BufferInfo()
        var frameCount = 0

        while (isStreaming.get()) {
            try {
                val outputBufferIndex = codec.dequeueOutputBuffer(bufferInfo, 10000) // 10ms 超时

                if (outputBufferIndex >= 0) {
                    val outputBuffer = codec.getOutputBuffer(outputBufferIndex)

                    if (outputBuffer != null && bufferInfo.size > 0) {
                        val isKeyFrame = (bufferInfo.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0
                        val isCodecConfig = (bufferInfo.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0

                        // 读取编码后的数据
                        val data = ByteArray(bufferInfo.size)
                        outputBuffer.get(data)
                        outputBuffer.position(0)

                        // 处理 SPS/PPS（codec config 帧）
                        if (isCodecConfig) {
                            parseSpsPps(data)
                            Log.i(TAG, "收到 SPS/PPS 配置帧：${data.size} bytes")
                        } else {
                            // 发送视频帧
                            val flags = if (isKeyFrame) FLAG_KEY_FRAME else 0
                            sendVideoFrame(data, flags)
                            frameCount++

                            if (frameCount % 30 == 0) {
                                Log.d(TAG, "已发送 $frameCount 帧，关键帧=$isKeyFrame, 大小=${data.size}")
                            }
                        }
                    }

                    codec.releaseOutputBuffer(outputBufferIndex, false)
                }
            } catch (e: Exception) {
                Log.e(TAG, "编码循环异常", e)
                break
            }
        }

        Log.i(TAG, "编码循环已结束，总帧数：$frameCount")
    }

    /**
     * 解析 SPS/PPS 数据
     *
     * MediaCodec 输出的 codec config 帧格式：
     * - SPS: 00 00 00 01 67 ...
     * - PPS: 00 00 00 01 68 ...
     */
    private fun parseSpsPps(data: ByteArray) {
        try {
            // 查找 SPS (NALU type 7 = 0x67)
            var spsStart = -1
            var ppsStart = -1

            for (i in 0 until data.size - 4) {
                if (data[i] == 0x00.toByte() && data[i + 1] == 0x00.toByte() &&
                    data[i + 2] == 0x00.toByte() && data[i + 3] == 0x01.toByte()) {
                    if (i + 4 < data.size) {
                        val naluType = data[i + 4].toInt() and 0x1F
                        if (naluType == 7 && spsStart == -1) {
                            spsStart = i
                        } else if (naluType == 8 && ppsStart == -1) {
                            ppsStart = i
                        }
                    }
                }
            }

            // 提取 SPS
            if (spsStart >= 0) {
                val spsEnd = if (ppsStart > 0) ppsStart else data.size
                spsBuffer = data.copyOfRange(spsStart, spsEnd)
                Log.i(TAG, "SPS 已提取：${spsBuffer!!.size} bytes")
            }

            // 提取 PPS
            if (ppsStart >= 0) {
                ppsBuffer = data.copyOfRange(ppsStart, data.size)
                Log.i(TAG, "PPS 已提取：${ppsBuffer!!.size} bytes")
            }
        } catch (e: Exception) {
            Log.e(TAG, "解析 SPS/PPS 失败", e)
        }
    }

    /**
     * 发送视频帧
     *
     * 协议格式：
     * - Magic (2 bytes): 0x4D43
     * - Type (1 byte): 0x01 (Video NALU)
     * - Flags (1 byte): 0x01 (Key Frame)
     * - Length (4 bytes): 负载长度（大端）
     * - Payload: H.264 NALU 数据
     */
    private fun sendVideoFrame(data: ByteArray, flags: Byte) {
        // 如果是关键帧，先发送 SPS/PPS
        if (flags == FLAG_KEY_FRAME.toInt().toByte() && spsBuffer != null && ppsBuffer != null) {
            sendFrame(TYPE_VIDEO_NALU, FLAG_KEY_FRAME, spsBuffer!!)
            sendFrame(TYPE_VIDEO_NALU, FLAG_KEY_FRAME, ppsBuffer!!)
        }

        sendFrame(TYPE_VIDEO_NALU, flags, data)
    }

    /**
     * 发送帧到 TCP 服务器
     */
    private fun sendFrame(type: Byte, flags: Byte, payload: ByteArray) {
        val outputStream = tcpOutputStream ?: return

        synchronized(outputStream) {
            try {
                // 写入 Magic (2 bytes)
                outputStream.writeShort(MAGIC.toInt())

                // 写入 Type (1 byte)
                outputStream.writeByte(type.toInt())

                // 写入 Flags (1 byte)
                outputStream.writeByte(flags.toInt())

                // 写入 Length (4 bytes, 大端)
                outputStream.writeInt(payload.size)

                // 写入 Payload
                outputStream.write(payload)

                outputStream.flush()
            } catch (e: Exception) {
                Log.e(TAG, "发送帧失败", e)
            }
        }
    }

    /**
     * 检查是否正在流式传输
     */
    fun isStreaming(): Boolean = isStreaming.get()
}
