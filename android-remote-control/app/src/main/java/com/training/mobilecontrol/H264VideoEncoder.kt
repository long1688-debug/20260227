package com.training.mobilecontrol

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.util.Log
import android.view.Surface
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean

/**
 * H.264 硬件视频编码器
 *
 * 使用 MediaCodec 进行 H.264 硬编码，支持：
 * - Baseline/Main Profile
 * - 自适应码率调整
 * - 按需 I 帧请求
 * - Surface 输入（用于 OpenGL ES 渲染或 MediaProjection）
 * - YUV 字节数组输入（用于 CameraX）
 *
 * @param width 视频宽度
 * @param height 视频高度
 * @param fps 目标帧率
 * @param bitrate 初始码率 (bps)
 * @param profile 编码配置 (Baseline/Main)
 * @param useSurface 是否使用 Surface 输入（true=Surface, false=YUV字节数组）
 */
class H264VideoEncoder(
    private var width: Int,
    private var height: Int,
    private var fps: Int = 30,
    private var bitrate: Int = 2_000_000,
    private val profile: Int = MediaCodecInfo.CodecProfileLevel.AVCProfileMain,
    private val useSurface: Boolean = false
) {
    companion object {
        private const val TAG = "H264VideoEncoder"
        private const val I_FRAME_INTERVAL = 2  // 每 2 秒一个 I 帧
        private const val TIMEOUT_US = 10_000L  // 10ms 超时
    }

    private var codec: MediaCodec? = null
    private var inputSurface: Surface? = null
    private val isRunning = AtomicBoolean(false)
    private var frameIndex = 0L
    /** SPS/PPS 的 Annex-B 形式，用于拼在每个 IDR 前面（没缓存到就不拼） */
    private var spsAnnexB: ByteArray? = null
    private var ppsAnnexB: ByteArray? = null

    /** 编码器回调接口 */
    interface Callback {
        /** 编码后的 NALU 数据 */
        fun onEncodedNalu(data: ByteArray, isKeyFrame: Boolean, timestampUs: Long)
        /** 编码器错误 */
        fun onError(error: Exception)
    }

    private var callback: Callback? = null

    /** 获取输入 Surface (用于 OpenGL ES 渲染或 MediaProjection) */
    fun getInputSurface(): Surface? = inputSurface

    /** 设置编码回调 */
    fun setCallback(cb: Callback) {
        callback = cb
    }

    /** 启动编码器 */
    fun start() {
        if (isRunning.get()) {
            Log.w(TAG, "编码器已在运行")
            return
        }

        try {
            // 创建 H.264 编码器
            codec = MediaCodec.createByCodecName(selectCodecName())
            val format = MediaFormat.createVideoFormat(
                MediaFormat.MIMETYPE_VIDEO_AVC,
                width,
                height
            ).apply {
                setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
                setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, I_FRAME_INTERVAL)

                if (useSurface) {
                    // Surface 输入模式
                    setInteger(
                        MediaFormat.KEY_COLOR_FORMAT,
                        MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface
                    )
                } else {
                    // YUV 输入模式
                    setInteger(
                        MediaFormat.KEY_COLOR_FORMAT,
                        MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible
                    )
                }

                setInteger(MediaFormat.KEY_PROFILE, profile)
                setInteger(
                    MediaFormat.KEY_LEVEL,
                    when {
                        width * height > 1920 * 1080 -> MediaCodecInfo.CodecProfileLevel.AVCLevel4
                        width * height > 1280 * 720 -> MediaCodecInfo.CodecProfileLevel.AVCLevel31
                        else -> MediaCodecInfo.CodecProfileLevel.AVCLevel3
                    }
                )
                // 低延迟优化
                setInteger(MediaFormat.KEY_LATENCY, 1)
                setInteger(MediaFormat.KEY_COMPLEXITY, 1)  // 最低复杂度
                setInteger(MediaFormat.KEY_QUALITY, 1)      // 最低质量 (最快)

                // ── 色彩空间声明（决定教师端会不会偏色）──────────────────────
                // 硬件编码器做 RGB→YUV 时用的是哪套矩阵，若不显式声明，
                // SPS 的 VUI 里就不会带色彩描述信息，接收端只能靠猜：
                // Chrome 对 >720p 默认按 BT.709 解码，而多数手机编码器实际按
                // BT.601 转换 —— 于是整幅画面偏蓝偏绿（实测现象）。
                // 这里显式声明，让 SPS VUI 带上正确矩阵，接收端就不用猜。
                // 注意：MediaFormat 没有 KEY_COLOR_PRIMARY（primaries 不可配），
                // 也没有 COLOR_TRANSFER_BT709，普通 SDR 视频用 SDR_VIDEO 即可。
                val isHd = width * height > 1280 * 720
                setInteger(
                    MediaFormat.KEY_COLOR_STANDARD,
                    if (isHd) {
                        MediaFormat.COLOR_STANDARD_BT709
                    } else {
                        MediaFormat.COLOR_STANDARD_BT601_NTSC
                    }
                )
                setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
                // 视频流用 limited range（16-235），与接收端默认一致
                setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
            }

            codec?.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)

            if (useSurface) {
                inputSurface = codec?.createInputSurface()
            }

            codec?.start()

            // 必须缓存 SPS/PPS：MediaCodec 把参数集放在 output format 的
            // csd-0/csd-1 里，不主动发出去的话接收端拿不到参数集，
            // WebCodecs 解码器就无法配置（表现为「收到帧但一帧都解不出来」）
            cacheCodecConfig()

            isRunning.set(true)
            frameIndex = 0
            Log.i(TAG, "H.264 编码器启动: ${width}x${height}@${fps}fps, ${bitrate/1000}kbps, mode=${if (useSurface) "Surface" else "YUV"}")

            // 启动编码线程
            Thread(::encodeLoop, "H264Encode").apply {
                isDaemon = true
                start()
            }

        } catch (e: Exception) {
            Log.e(TAG, "启动编码器失败", e)
            callback?.onError(e)
        }
    }

    /** 停止编码器 */
    fun stop() {
        if (!isRunning.compareAndSet(true, false)) {
            return
        }

        try {
            codec?.signalEndOfInputStream()
        } catch (e: Exception) {
            Log.w(TAG, "signalEndOfInputStream 失败", e)
        }

        try {
            inputSurface?.release()
            inputSurface = null
        } catch (e: Exception) {
            Log.w(TAG, "release input surface 失败", e)
        }

        try {
            codec?.stop()
            codec?.release()
            codec = null
        } catch (e: Exception) {
            Log.w(TAG, "release codec 失败", e)
        }

        Log.i(TAG, "H.264 编码器已停止")
    }

    /** 动态调整码率 */
    fun updateBitrate(newBitrate: Int) {
        bitrate = newBitrate.coerceIn(500_000, 8_000_000)
        try {
            val bundle = android.os.Bundle().apply {
                putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, bitrate)
            }
            codec?.setParameters(bundle)
            Log.d(TAG, "码率调整为: ${bitrate/1000}kbps")
        } catch (e: Exception) {
            Log.w(TAG, "调整码率失败", e)
        }
    }

    /** 动态调整帧率 */
    fun updateFrameRate(newFps: Int) {
        fps = newFps.coerceIn(5, 60)
        try {
            val bundle = android.os.Bundle().apply {
                putInt("frame-rate", fps)
            }
            codec?.setParameters(bundle)
            Log.d(TAG, "帧率调整为: ${fps}fps")
        } catch (e: Exception) {
            Log.w(TAG, "调整帧率失败", e)
        }
    }

    /** 请求同步 I 帧 */
    fun requestSyncFrame() {
        try {
            val bundle = android.os.Bundle().apply {
                putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0)
            }
            codec?.setParameters(bundle)
            Log.d(TAG, "已请求 I 帧")
        } catch (e: Exception) {
            Log.w(TAG, "请求 I 帧失败", e)
        }
    }

    /** 编码 YUV 帧 (NV21 格式) */
    fun encodeFrame(nv21Data: ByteArray, width: Int, height: Int) {
        if (!isRunning.get()) return

        try {
            val inputBufferIndex = codec?.dequeueInputBuffer(TIMEOUT_US) ?: return
            if (inputBufferIndex >= 0) {
                val inputBuffer = codec?.getInputBuffer(inputBufferIndex)
                if (inputBuffer != null) {
                    inputBuffer.clear()
                    inputBuffer.put(nv21Data)

                    val timestampUs = frameIndex * 1_000_000L / fps
                    codec?.queueInputBuffer(
                        inputBufferIndex,
                        0,
                        nv21Data.size,
                        timestampUs,
                        0
                    )
                    frameIndex++
                }
            }
        } catch (e: Exception) {
            Log.w(TAG, "编码帧失败", e)
        }
    }

    /** 从编码器 output format 读取 csd-0/csd-1 并转成 Annex-B 缓存 */
    private fun cacheCodecConfig() {
        try {
            val format = codec?.outputFormat ?: return
            spsAnnexB = format.getByteBuffer("csd-0")?.let { toAnnexB(it) }
            ppsAnnexB = format.getByteBuffer("csd-1")?.let { toAnnexB(it) }
            Log.i(
                TAG,
                "缓存参数集: SPS=${spsAnnexB?.size ?: -1} bytes, PPS=${ppsAnnexB?.size ?: -1} bytes"
            )
        } catch (e: Exception) {
            Log.w(TAG, "读取 csd 失败（部分编码器延迟到首个 codec config 缓冲才给）", e)
        }
    }

    /** csd 是 4 字节长度前缀（AVCC）格式，统一转成带 00 00 00 01 起始码的 Annex-B */
    private fun toAnnexB(buffer: java.nio.ByteBuffer): ByteArray {
        val src = ByteArray(buffer.remaining())
        buffer.get(src)
        // 已是 Annex-B 就原样返回
        if (src.size >= 4 && src[0] == 0.toByte() && src[1] == 0.toByte() &&
            src[2] == 0.toByte() && src[3] == 1.toByte()
        ) {
            return src
        }
        if (src.size >= 3 && src[0] == 0.toByte() && src[1] == 0.toByte() && src[2] == 1.toByte()) {
            return src
        }
        // AVCC：循环解析 4 字节大端长度
        val out = java.io.ByteArrayOutputStream(src.size + 32)
        var pos = 0
        while (pos + 4 <= src.size) {
            var len = ((src[pos].toInt() and 0xFF) shl 24) or
                ((src[pos + 1].toInt() and 0xFF) shl 16) or
                ((src[pos + 2].toInt() and 0xFF) shl 8) or
                (src[pos + 3].toInt() and 0xFF)
            var header = 4
            if (len <= 0 || pos + header + len > src.size) {
                // 不是长度前缀格式，按整体一个 NAL 处理
                out.write(0); out.write(0); out.write(0); out.write(1)
                out.write(src, pos, src.size - pos)
                break
            }
            out.write(0); out.write(0); out.write(0); out.write(1)
            out.write(src, pos + header, len)
            pos += header + len
        }
        return out.toByteArray()
    }

    /** 从 Annex-B 数据里取出指定类型的 NALU（含起始码），取不到返回 null */
    private fun pickNalu(annexB: ByteArray, type: Int): ByteArray? {
        var i = 0
        while (i + 4 < annexB.size) {
            if (annexB[i] == 0.toByte() && annexB[i + 1] == 0.toByte() &&
                annexB[i + 2] == 0.toByte() && annexB[i + 3] == 1.toByte()
            ) {
                val naluType = annexB[i + 4].toInt() and 0x1F
                // 找下一个起始码确定长度
                var end = i + 4
                while (end + 3 < annexB.size) {
                    if (annexB[end] == 0.toByte() && annexB[end + 1] == 0.toByte() &&
                        annexB[end + 2] == 0.toByte() && annexB[end + 3] == 1.toByte()
                    ) {
                        break
                    }
                    end++
                }
                if (end + 3 >= annexB.size) end = annexB.size
                if (naluType == type) {
                    return annexB.copyOfRange(i, end)
                }
                i = end
            } else {
                i++
            }
        }
        return null
    }

    /** 在 IDR 前面拼上 SPS+PPS */
    private fun prefixParamSets(data: ByteArray): ByteArray {
        val sps = spsAnnexB
        val pps = ppsAnnexB
        if (sps == null && pps == null) return data
        val total = (sps?.size ?: 0) + (pps?.size ?: 0) + data.size
        val out = ByteArray(total)
        var off = 0
        sps?.let { System.arraycopy(it, 0, out, off, it.size); off += it.size }
        pps?.let { System.arraycopy(it, 0, out, off, it.size); off += it.size }
        System.arraycopy(data, 0, out, off, data.size)
        return out
    }

    /** 编码主循环 */
    private fun encodeLoop() {
        val bufferInfo = MediaCodec.BufferInfo()

        while (isRunning.get()) {
            try {
                val outputBufferIndex = codec?.dequeueOutputBuffer(bufferInfo, TIMEOUT_US)
                    ?: continue

                if (outputBufferIndex >= 0) {
                    val outputBuffer = codec?.getOutputBuffer(outputBufferIndex)
                    if (outputBuffer != null && bufferInfo.size > 0) {
                        // 读取编码数据
                        val data = ByteArray(bufferInfo.size)
                        outputBuffer.position(bufferInfo.offset)
                        outputBuffer.get(data)

                        // 部分编码器把 SPS/PPS 作为 codec config 缓冲单独输出，
                        // 同样要转成 Annex-B 发出去（顺带缓存，供后续 IDR 前置）
                        val isCodecConfig =
                            (bufferInfo.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0

                        if (isCodecConfig) {
                            val annexB = toAnnexB(java.nio.ByteBuffer.wrap(data))
                            spsAnnexB = pickNalu(annexB, 7) ?: spsAnnexB
                            ppsAnnexB = pickNalu(annexB, 8) ?: ppsAnnexB
                            Log.i(TAG, "收到 codec config 缓冲 ${annexB.size} bytes")
                            callback?.onEncodedNalu(annexB, true, bufferInfo.presentationTimeUs)
                        } else {
                            val isKeyFrame =
                                (bufferInfo.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0
                            // 每个 IDR 前都拼上 SPS+PPS：接收端随时可能新建解码器
                            // （首帧、断线重连、切换推流对象），缺参数集就解不出来
                            val payload = if (isKeyFrame) prefixParamSets(data) else data
                            callback?.onEncodedNalu(
                                payload,
                                isKeyFrame,
                                bufferInfo.presentationTimeUs
                            )
                        }
                    }

                    codec?.releaseOutputBuffer(outputBufferIndex, false)
                }

                // 检查 EOS
                if ((bufferInfo.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                    Log.i(TAG, "收到 EOS，退出编码循环")
                    break
                }

            } catch (e: Exception) {
                if (isRunning.get()) {
                    Log.e(TAG, "编码循环异常", e)
                    callback?.onError(e)
                }
            }
        }
    }

    /** 选择最佳 H.264 编码器 */
    private fun selectCodecName(): String {
        val codecList = android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS)
        val codecs = codecList.codecInfos

        // 优先选择硬件编码器
        for (codecInfo in codecs) {
            if (!codecInfo.isEncoder) continue

            val types = codecInfo.supportedTypes
            if (types.any { type -> type.equals(MediaFormat.MIMETYPE_VIDEO_AVC, ignoreCase = true) }) {
                val name = codecInfo.name.lowercase()
                // 优先选择硬件编码器 (通常包含 "omx.qcom", "omx.exynos", "c2.android" 等)
                if (name.contains("omx") || name.contains("c2")) {
                    Log.i(TAG, "选择硬件编码器: ${codecInfo.name}")
                    return codecInfo.name
                }
            }
        }

        // 兜底：使用默认编码器
        Log.w(TAG, "未找到硬件编码器，使用默认 H.264 编码器")
        return MediaFormat.MIMETYPE_VIDEO_AVC
    }

    /** 获取当前编码器状态 */
    fun getStatus(): Map<String, Any> = mapOf(
        "running" to isRunning.get(),
        "width" to width,
        "height" to height,
        "fps" to fps,
        "bitrate" to bitrate,
        "profile" to when (profile) {
            MediaCodecInfo.CodecProfileLevel.AVCProfileBaseline -> "Baseline"
            MediaCodecInfo.CodecProfileLevel.AVCProfileMain -> "Main"
            else -> "Unknown"
        }
    )
}
