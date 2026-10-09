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

        /**
         * 上行编码长边上限。
         *
         * 手机竖屏原生 1440×3200 = 463 万像素，超出多数硬编的边长上限，
         * 且 NV21 转换每帧要搬 6.9MB。教师端看的是桌面内容，
         * 1080p 封顶视觉上几乎无差别。
         */
        private const val MAX_LONG_EDGE = 1920

        /** configure 失败时最多降级重试几次（每次长边减半） */
        private const val MAX_CONFIG_ATTEMPTS = 4

        /** 降级下限，再小就没意义了 */
        private const val MIN_EDGE = 320
        private const val TIMEOUT_US = 10_000L  // 10ms 超时
    }

    private var codec: MediaCodec? = null
    private var inputSurface: Surface? = null
    private val isRunning = AtomicBoolean(false)
    private var frameIndex = 0L
    /** SPS/PPS 的 Annex-B 形式，用于拼在每个 IDR 前面（没缓存到就不拼） */
    private var spsAnnexB: ByteArray? = null
    private var ppsAnnexB: ByteArray? = null
    // —— 联调诊断计数：喂帧次数 / 真正进编码器输入队列的次数 ——
    // 两个数字差得多 = dequeueInputBuffer 拿不到 buffer，编码器没在消费输入
    private var feedDiag = 0
    private var inputQueued = 0
    private var noInputBuf = 0
    /** configure 是否真的成功过（false = 一帧都没喂进去过） */
    @Volatile private var configuredOk = false
    /** 降级重试走了几档 */
    @Volatile private var configAttempts = 0
    /** 真正出过的编码帧数（= 回调出去的条数） */
    @Volatile private var outputCount = 0
    /**
     * 喂帧前是否要把 NV21 换成 NV12。
     *
     * YUV 字节路径恒为 true（编码器 flexible 格式在真机上按 NV12 消费）；
     * Surface 路径不经过这个函数，恒为 false。
     */
    @Volatile private var chromaNeedsSwap = false
    /** 编码器声明支持的颜色格式（诊断用，写进 encoderDiag 心跳） */
    @Volatile private var colorFormatsDiag: String = ""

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

    /** 启动编码器。会按需封顶分辨率，并在 configure 失败时逐级降半重试。 */
    fun start() {
        if (isRunning.get()) {
            Log.w(TAG, "编码器已在运行")
            return
        }

        // 先封顶长边。手机竖屏原生分辨率远超硬编上限，必须先压
        val origW = width
        val origH = height
        var (cw, ch) = clampSize(width, height)
        // 诊断计数归零
        feedDiag = 0
        inputQueued = 0
        noInputBuf = 0
        frameIndex = 0
        configuredOk = false
        configAttempts = 0
        outputCount = 0
        // 某些机型的硬编对分辨率有非标准限制，configure 会抛异常。
        // 逐级降半重试，比直接失败体验好得多——真机联调见过 1440×3200
        // 跑 20 几帧就停的机型，很可能就是撞上这种限制。
        var attempts = 0
        while (attempts < MAX_CONFIG_ATTEMPTS) {
            try {
                if (tryStartOnce(cw, ch)) {
                    width = cw
                    height = ch
                    configuredOk = true
                    Log.i(TAG, "编码器配置 OK: ${cw}x${ch} (请求 ${origW}x${origH} 封顶降配而来，第${configAttempts}次尝试)")
                    return
                }
            } catch (e: Exception) {
                Log.w(TAG, "编码器 configure 失败 ${cw}x$ch：${e.message}")
            }
            configAttempts++
            cw = (cw / 2 / 2) * 2
            ch = (ch / 2 / 2) * 2
            attempts++
            if (cw < MIN_EDGE || ch < MIN_EDGE) break
        }
        Log.e(TAG, "编码器启动失败：分辨率降到 ${cw}x$ch 仍不可用")
        callback?.onError(IllegalStateException("H.264 编码器在 ${cw}x$ch 下仍无法启动"))
    }

    /** 单次启动尝试。成功返回 true。 */
    private fun tryStartOnce(cw: Int, ch: Int): Boolean {
        try {
            // 创建 H.264 编码器
            codec = MediaCodec.createByCodecName(selectCodecName())
            // 色度布局：YUV 字节路径喂 NV21，但编码器按 NV12 消费 → 必须对调。
            // Surface 路径色度由 GPU 决定，不经过字节喂帧，无需处理。
            chromaNeedsSwap = !useSurface
            colorFormatsDiag = describeColorFormats()
            val format = MediaFormat.createVideoFormat(
                MediaFormat.MIMETYPE_VIDEO_AVC,
                cw,
                ch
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
                        cw * ch > 1920 * 1080 -> MediaCodecInfo.CodecProfileLevel.AVCLevel4
                        cw * ch > 1280 * 720 -> MediaCodecInfo.CodecProfileLevel.AVCLevel31
                        else -> MediaCodecInfo.CodecProfileLevel.AVCLevel3
                    }
                )
                // 低延迟优化
                setInteger(MediaFormat.KEY_LATENCY, 1)
                setInteger(MediaFormat.KEY_COMPLEXITY, 1)  // 最低复杂度
                setInteger(MediaFormat.KEY_QUALITY, 1)      // 最低质量 (最快)

                // ── 色彩空间声明（决定教师端会不会偏色）──────────────────────
                // **必须与 YuvUtil.imageToNv21 实际用的矩阵一致。**
                //
                // 那个函数用软件做 RGB→NV21，系数是
                //   Y = (66R + 129G + 25B + 128)>>8 + 16
                // 即 BT.601（Kr=0.299 / Kb=0.114）。所以这里**一律声明 BT.601**。
                //
                // 真机联调实测：原先按「分辨率 >720p 就声明 BT.709」的写法
                // 导致教师端整幅偏色——数据是 601、标签写 709，
                // 解码端按 709 换算就偏了。（旧 WebCodecs 链路靠
                // localStorage.h264.forceMatrix 强制 smpte170m 兜住，
                // 换成 GStreamer 后没有这层兜底，偏色就暴露了。）
                //
                // BT.601 与 BT.709 在低分辨率下差异很小，
                // 视觉损失远小于「标错矩阵」带来的整体偏色。
                // 注意：MediaFormat 没有 KEY_COLOR_PRIMARY（primaries 不可配），
                // 也没有 COLOR_TRANSFER_BT709，普通 SDR 视频用 SDR_VIDEO 即可。
                setInteger(
                    MediaFormat.KEY_COLOR_STANDARD,
                    MediaFormat.COLOR_STANDARD_BT601_NTSC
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
            Log.i(TAG, "H.264 编码器启动: ${cw}x${ch}@${fps}fps, ${bitrate / 1000}kbps, mode=${if (useSurface) "Surface" else "YUV"}")

            // 启动编码线程
            Thread(::encodeLoop, "H264Encode").apply {
                isDaemon = true
                start()
            }
            return true

        } catch (e: Exception) {
            // 留给调用方降级重试；这里不吞异常也不回调 onError，
            // 否则重试成功后还会收到一次「启动失败」回调
            try {
                codec?.release()
            } catch (_: Exception) {
            }
            codec = null
            throw e
        }
    }

    /**
     * 把长边封顶到 [MAX_LONG_EDGE]，等比缩小。
     *
     * 为什么必须有：手机竖屏原生分辨率很高（本机 1440×3200，463 万像素）。
     * 直接按原生分辨率编码有两个问题：
     * 1. 很多硬编的**最大边长就是 1920**，超了 `configure` 直接失败
     * 2. 即使能编，NV21 转换每帧要搬 4.6M×1.5 = 6.9MB，12fps 就是 83MB/s，
     *    光色彩转换就吃满 CPU，其它全干不了
     *
     * 教师端看的是桌面内容，按 1080p 封顶完全够用。
     * 注意这跟**下行**协商是两回事：下行是「教师桌面推给手机」，
     * 这里封顶的是「手机屏幕/摄像头回传教师端」。
     */
    private fun clampSize(w: Int, h: Int): Pair<Int, Int> {
        val longEdge = maxOf(w, h)
        if (longEdge <= MAX_LONG_EDGE) return w to h
        val scale = MAX_LONG_EDGE.toFloat() / longEdge
        val nw = ((w * scale).toInt() / 2) * 2 // H.264 要求偶数
        val nh = ((h * scale).toInt() / 2) * 2
        Log.i(TAG, "分辨率封顶: ${w}x$h → ${nw}x$nh（长边上限 $MAX_LONG_EDGE）")
        return nw to nh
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

    /**
     * 把编码器内部状态拍成一行快照，塞进 [Session.encoderDiag] 随心跳上行。
     *
     * 手机连不上 adb、logcat 拿不到，教师端控制台是唯一能看手机状态的地方。
     * 「进帧多、出帧 0」必须靠这行分清三种原因：
     *   cfg=FAIL  → configure 从没成功（尺寸/编码器不支持）
     *   进队=0     → 输入没被消费（dequeueInputBuffer 拿不到，编码器僵住）
     *   出=0 但 进队>0 → 输入进了但不出帧（格式/驱动问题）
     */
    fun diagSnapshot(): String {
        val sb = StringBuilder(96)
        sb.append("cfg=").append(if (configuredOk) "OK" else "FAIL")
        sb.append(' ').append(width).append('x').append(height)
        sb.append(" 档").append(configAttempts)
        sb.append(" run=").append(isRunning.get())
        sb.append(" codec=").append(if (codec == null) "null" else "ok")
        sb.append(" 喂").append(feedDiag)
        sb.append(" 进队").append(inputQueued)
        sb.append(" 无入缓冲").append(noInputBuf)
        sb.append(" 出").append(outputCount)
        // 码率是写死的、全工程没有任何动态调整，清晰度问题必须先能从
        // 心跳里看到「到底按多少码率在编」，否则「改了没生效」无从判断
        sb.append(" 码率").append(bitrate / 1000).append("k")
        sb.append(" 色度").append(if (chromaNeedsSwap) "NV21→NV12" else "原样")
        if (colorFormatsDiag.isNotEmpty()) {
            sb.append(" 格式[").append(colorFormatsDiag).append(']')
        }
        return sb.toString()
    }

    /**
     * 编码 YUV 帧 (NV21 格式)。
     *
     * [encodeFrame] 收到的宽高是**原始帧**的（可能是 1440×3200），
     * 而编码器是按 [start] 里封顶后的尺寸配置的。两者不等时把原始 NV21
     * 直接喂进去会喂坏数据，表现是「能 configure 但跑几帧就没输出」。
     * 所以这里必须缩放到编码尺寸。
     */
    fun encodeFrame(nv21Data: ByteArray, srcWidth: Int, srcHeight: Int) {
        // 联调诊断：心跳里「摄像输入」在涨、输出恒 0 时，必须先分清是
        //   ① 这里直接 return（isRunning=false / codec 没起来）
        //   ② 喂进去了但编码器不出帧
        if (feedDiag < 5 || feedDiag % 200 == 0) {
            Log.i(
                TAG,
                "喂帧#$feedDiag running=${isRunning.get()} codec=${if (codec == null) "null" else "ok"} " +
                    "入${srcWidth}x$srcHeight → 编码${width}x$height 输入缓冲=${inputQueued}"
            )
        }
        feedDiag++
        if (!isRunning.get()) return

        // 尺寸不一致：先把 NV21 缩到编码尺寸
        val data: ByteArray
        if (srcWidth == width && srcHeight == height) {
            data = nv21Data
        } else {
            data = scaleNv21(nv21Data, srcWidth, srcHeight, width, height) ?: run {
                Log.w(TAG, "缩放失败：${srcWidth}x$srcHeight → ${width}x$height")
                return
            }
        }
        val expect = width * height * 3 / 2
        if (data.size < expect) {
            // 尺寸对不上就别硬喂：喂坏一次可能让整个编码器僵住
            Log.w(TAG, "NV21 数据不足: ${data.size} < 期望 $expect（${srcWidth}x$srcHeight → ${width}x$height）")
            return
        }

        // NV21(V在前) → NV12(U在前)：编码器 flexible 格式在真机上按 NV12 消费。
        // 不换的话色度整体对调，教师端红蓝互换（绿/橙却正常）。
        // 放在缩放之后：只动封顶后的那块，面积小得多。
        if (chromaNeedsSwap) {
            Nv21Scaler.swapChromaToNv12(data)
        }

        try {
            val inputBufferIndex = codec?.dequeueInputBuffer(TIMEOUT_US) ?: return
            if (inputBufferIndex >= 0) {
                val inputBuffer = codec?.getInputBuffer(inputBufferIndex)
                if (inputBuffer != null) {
                    inputBuffer.clear()
                    inputBuffer.put(data, 0, expect)

                    val timestampUs = frameIndex * 1_000_000L / fps
                    codec?.queueInputBuffer(
                        inputBufferIndex,
                        0,
                        expect,
                        timestampUs,
                        0
                    )
                    inputQueued++
                    frameIndex++
                }
            } else {
                // 拿不到输入缓冲 = 编码器没在消费输入（跑几帧就僵住的典型表现）
                if (noInputBuf < 5 || noInputBuf % 200 == 0) {
                    Log.w(TAG, "拿不到输入缓冲（第 $noInputBuf 次）：编码器可能已停止消费")
                }
                noInputBuf++
            }
        } catch (e: Exception) {
            Log.w(TAG, "编码帧失败", e)
        }
    }

    /**
     * NV21 双线性缩放（Y 平面 + 交错 UV 平面）。
     *
     * 实现搬到了 [Nv21Scaler]，因为这函数的色度步长写错只在真机上暴露
     * （每帧越界 → 出帧恒 0），必须用 JVM 单测钉住。这里只做转发。
     */
    private fun scaleNv21(
        src: ByteArray, sw: Int, sh: Int, dw: Int, dh: Int
    ): ByteArray? = Nv21Scaler.scale(src, sw, sh, dw, dh)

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
        // 联调诊断：编码器「进帧多、出帧 0」时，必须分清是
        //   ① dequeueOutputBuffer 一直拿不到帧（编码器内部卡住 / 输入没被真正消费）
        //   ② 拿到了但 bufferInfo.size==0（格式没协商好）
        // 所以前 N 次和之后每 200 次都把 dequeue 返回值打出来。
        var loopIter = 0
        var gotAny = 0
        var gotZeroSize = 0

        while (isRunning.get()) {
            try {
                val outputBufferIndex = codec?.dequeueOutputBuffer(bufferInfo, TIMEOUT_US)
                    ?: continue
                loopIter++

                val verbose = gotAny == 0 || loopIter <= 5 || loopIter % 200 == 0
                if (verbose) {
                    Log.i(TAG, "dequeueOutput: idx=$outputBufferIndex size=${bufferInfo.size} flags=${bufferInfo.flags} (迭代$loopIter 出帧$gotAny 空帧$gotZeroSize)")
                }

                if (outputBufferIndex >= 0) {
                    if (bufferInfo.size > 0) {
                        gotAny++
                        outputCount++
                    } else gotZeroSize++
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

    /**
     * 把所选编码器声明支持的 YUV 颜色格式打成一行，随 [diagSnapshot] 上行。
     *
     * 只为定位色度布局用：红蓝互换到底是"编码器要 NV12 我们给了 NV21"，
     * 还是别的环节——把编码器自己支持什么列出来，就能一眼排除或确认。
     * 21=NV12(SemiPlanar) 19=I420(Planar) 39=NV12(Packed) 2116602168=Flexible。
     */
    private fun describeColorFormats(): String {
        return try {
            val list = android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS)
            val info = list.codecInfos.firstOrNull { it.name == selectCodecName() }
                ?: return "未找到编码器"
            val caps = info.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC)
            val names = caps.colorFormats.map { f ->
                when (f) {
                    android.media.MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Planar -> "I420"
                    android.media.MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420PackedPlanar -> "I420packed"
                    android.media.MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar -> "NV12"
                    android.media.MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420PackedSemiPlanar -> "NV12packed"
                    android.media.MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible -> "flex"
                    android.media.MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface -> "surface"
                    else -> f.toString()
                }
            }
            names.joinToString(",")
        } catch (e: Exception) {
            "查询失败:${e.message}"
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
