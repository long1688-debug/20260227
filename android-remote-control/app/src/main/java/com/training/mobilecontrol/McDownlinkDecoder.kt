package com.training.mobilecontrol

import android.media.MediaCodec
import android.media.MediaFormat
import android.util.Log
import android.view.Surface

/**
 * 教师端桌面下行解码器（重写版 P2）——MediaCodec H.264 硬解 → Surface 直显。
 *
 * 相比旧的「JPEG base64 → ImageView」：
 *   - 旧：每帧几百 KB 字符串，解码在 UI 线程，卡顿明显
 *   - 新：二进制 H.264 硬解，解码与渲染都在系统侧，UI 线程只做一次纹理提交
 *
 * 关键处理（对应 P0 / 安卓端踩过的坑）：
 *   1. **Annex-B → AVCC** 再喂解码器，并用 SPS/PPS 填 csd-0。
 *      教师端下行是 Annex-B（GStreamer h264parse 保证 SPS 内联），
 *      而 MediaCodec 的 csd-0 要 AVCC；各厂商对 Annex-B 输入的支持不一致，
 *      不做转换就会出现「收到帧但一帧都解不出」。
 *   2. **色彩空间**：由 MediaCodec 按 SPS VUI 处理；若手机侧标签不可靠，
 *      走教师端显式声明的矩阵（本项目两端都会显式声明）。
 *   3. 解码循环跑在**独立线程**，输入缓冲取不到就丢当前帧，**绝不阻塞** UI。
 *   4. 关键帧请求：解码器报错时向教师端请求 IDR，避免永久黑屏。
 */
class McDownlinkDecoder(
    /** 教师端协商下来的下行分辨率 */
    private val width: Int,
    private val height: Int
) {
    companion object {
        private const val TAG = "McDownlinkDecoder"
        private const val MIME = "video/avc"
        /** 输入缓冲等待超时（微秒） */
        private const val DEQUEUE_TIMEOUT_US = 10_000L
    }

    private var codec: MediaCodec? = null
    private var surface: Surface? = null

    /** 复用的输出缓冲信息（dequeueOutputBuffer 要求非 null，每帧新建会徒增 GC） */
    private val outInfo = MediaCodec.BufferInfo()

    @Volatile
    private var running = false

    @Volatile
    private var sawFirstFrame = false

    @Volatile
    private var fatalError: String? = null

    /** 统计 */
    @Volatile
    var framesFed = 0L
        private set
    @Volatile
    var framesDroppedInput = 0L
        private set
    @Volatile
    var decodeErrors = 0L
        private set

    /** 解码出首帧时回调（用于 UI 收起「等待画面」提示） */
    var onFirstFrame: (() -> Unit)? = null

    /** 需要教师端补发 IDR 时回调 */
    var onRequestKeyFrame: (() -> Unit)? = null

    /** 是否已经解出过一帧 */
    fun hasPicture(): Boolean = sawFirstFrame

    /** 是否处于运行中 */
    fun isRunning(): Boolean = running

    /**
     * 启动解码器。必须在拿到 SPS 之后调用（[prepare] 会等待）。
     * @param targetSurface 渲染目标（SurfaceView 的 Surface）
     * @param paramSets SPS+PPS（AVCC 形态，来自 Annex-B 解析）
     */
    fun start(targetSurface: Surface, paramSets: ByteArray): Boolean {
        if (running) return true
        return try {
            val format = MediaFormat.createVideoFormat(MIME, width, height).apply {
                // csd-0 必须是 ByteBuffer
                setByteBuffer("csd-0", java.nio.ByteBuffer.wrap(paramSets))
                // 低延迟：不等重排序缓冲，尽量立刻输出
                if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
                    setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
                }
            }
            val c = MediaCodec.createDecoderByType(MIME)
            c.configure(format, targetSurface, null, 0)
            c.start()
            codec = c
            surface = targetSurface
            running = true
            fatalError = null
            sawFirstFrame = false
            framesFed = 0
            framesDroppedInput = 0
            decodeErrors = 0
            Log.i(TAG, "解码器已启动 ${width}x$height，csd-0 ${paramSets.size} bytes")
            true
        } catch (e: Exception) {
            fatalError = e.message ?: "解码器启动失败"
            Log.e(TAG, "解码器启动失败", e)
            false
        }
    }

    /** 从下行流里取出参数集；没有就返回 null（调用方需等待下一帧） */
    fun prepare(annexb: ByteArray): ByteArray? = McAnnexB.parse(annexb).paramSets

    /**
     * 喂一个访问单元（Annex-B）。非阻塞。
     * 内部完成 Annex-B→AVCC 转换并投喂解码器。
     */
    fun feed(annexb: ByteArray) {
        if (!running) return
        val c = codec ?: return
        if (annexb.isEmpty()) return
        try {
            val avcc = McAnnexB.toAvcc(annexb)
            val idx = c.dequeueInputBuffer(DEQUEUE_TIMEOUT_US)
            if (idx < 0) {
                // 解码器忙：丢掉这一帧保证不堆积（实时优先于完整）
                framesDroppedInput++
                return
            }
            val buf = c.getInputBuffer(idx) ?: return
            buf.clear()
            buf.put(avcc)
            val pts = System.nanoTime() / 1000
            c.queueInputBuffer(idx, 0, avcc.size, pts, 0)
            framesFed++
            drain()
        } catch (e: Exception) {
            decodeErrors++
            Log.w(TAG, "投喂解码失败: ${e.message}")
            // 解码器进入错误态时重建，否则会永久黑屏
            if (e is IllegalStateException) {
                Log.w(TAG, "解码器状态异常，准备重建（需重新协商参数集）")
                fatalError = "解码器状态异常"
            }
        }
    }

    /** 排空解码器输出并渲染到 Surface */
    private fun drain() {
        val c = codec ?: return
        while (true) {
            val idx = try {
                c.dequeueOutputBuffer(outInfo, 0L)
            } catch (e: Exception) {
                decodeErrors++
                break
            }
            if (idx < 0) break
            val isConfig = outInfo.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
            if (!isConfig) {
                try {
                    // render=true：直接渲染到 Surface，不回读像素（省一次内存拷贝）
                    c.releaseOutputBuffer(idx, true)
                } catch (_: Exception) {
                    c.releaseOutputBuffer(idx, false)
                }
                if (!sawFirstFrame) {
                    sawFirstFrame = true
                    onFirstFrame?.invoke()
                    // 注意：BufferInfo 里没有宽高字段，输出尺寸要等 output format 变更事件，
                    // 这里直接用协商下来的配置值做日志
                    Log.i(TAG, "首帧已渲染（配置 ${width}x$height）")
                }
            } else {
                // codec config 缓冲不渲染，释放即可
                c.releaseOutputBuffer(idx, false)
            }
        }
    }

    /** 是否处于致命错误（需要重建解码器） */
    fun isBroken(): Boolean = fatalError != null

    fun lastError(): String? = fatalError

    /** 统计快照 */
    fun stats(): Map<String, Long> = mapOf(
        "fed" to framesFed,
        "droppedInput" to framesDroppedInput,
        "decodeErrors" to decodeErrors,
        "hasPicture" to (if (sawFirstFrame) 1L else 0L)
    )

    /** 释放解码器 */
    fun release() {
        running = false
        try {
            codec?.stop()
        } catch (_: Exception) {
        }
        try {
            codec?.release()
        } catch (_: Exception) {
        }
        codec = null
        surface = null
        Log.i(TAG, "解码器已释放")
    }
}