package com.training.mobilecontrol

import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * 批注矢量图元协议（对应教师端 `mc_annotation.rs`）
 *
 * 布局（小端，与教师端 `encode`/`decode` 逐字节对齐）：
 * ```
 *   u8  op
 *   u8  tool
 *   u16 width          笔画宽度（教师端逻辑像素）
 *   u32 color          0xRRGGBB
 *   u32 seq            单调递增（教师端据此去重与丢乱序包）
 *   u32 strokeId       笔画编号（撤销以笔画为单位）
 *   u16 pointCount
 *   f32 points[pointCount*2]     归一化坐标 (0..1)
 *   u16 textLen        UTF-8 字节数
 *   u8  text[textLen]
 * ```
 *
 * 传矢量不传位图：与教师端分辨率解耦，一条笔迹几十到几百字节。
 */
object McAnnotationProtocol {

    /** 固定头长度 */
    const val HEADER_SIZE = 18

    /** 单条操作上限，防止教师端被畸形长度声明撑爆 */
    const val MAX_POINTS = 4096
    const val MAX_TEXT = 4096

    // op
    const val OP_BEGIN_STROKE = 0
    const val OP_POINT = 1
    const val OP_END_STROKE = 2
    const val OP_SHAPE = 3
    const val OP_TEXT = 4
    const val OP_ERASE = 5
    const val OP_UNDO = 6
    const val OP_CLEAR = 7

    // tool
    const val TOOL_PEN = 0
    const val TOOL_LINE = 1
    const val TOOL_ARROW = 2
    const val TOOL_RECT = 3
    const val TOOL_TEXT = 4
    const val TOOL_ERASER = 5

    data class Op(
        val seq: Int,
        val strokeId: Int,
        val op: Int,
        val tool: Int,
        val color: Int,
        val width: Int,
        val points: FloatArray,
        val text: String = ""
    )

    /**
     * 编码成协议字节。
     *
     * 坐标在这里夹到 0..1 并把 NaN 归零——教师端也会再夹一次，
     * 双保险：手指滑出屏幕边界时不该把线画到屏幕外。
     */
    fun encode(o: Op): ByteArray {
        val tb = o.text.toByteArray(Charsets.UTF_8)
        val textLen = tb.size.coerceAtMost(MAX_TEXT)
        val npts = o.points.size / 2
        val size = HEADER_SIZE + npts * 8 + 2 + textLen
        val bb = ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN)
        bb.put(o.op.toByte())
        bb.put(o.tool.toByte())
        bb.putShort(o.width.coerceIn(1, 65535).toShort())
        bb.putInt(o.color and 0x00FFFFFF)
        bb.putInt(o.seq)
        bb.putInt(o.strokeId)
        bb.putShort(npts.coerceAtMost(MAX_POINTS).toShort())
        for (i in 0 until npts.coerceAtMost(MAX_POINTS)) {
            bb.putFloat(clamp01(o.points[i * 2]))
            bb.putFloat(clamp01(o.points[i * 2 + 1]))
        }
        bb.putShort(textLen.toShort())
        bb.put(tb, 0, textLen)
        return bb.array()
    }

    private fun clamp01(v: Float): Float = when {
        v.isNaN() -> 0f
        v < 0f -> 0f
        v > 1f -> 1f
        else -> v
    }
}

/**
 * 批注发送器：把触摸事件转成协议操作，经 [McTransport] 发出。
 *
 * 三条约束：
 * - 画笔 30Hz 上报（规格 §6.6），但**只报有位移的点**——手抖不产生数据
 * - 批注走 ANNOTATION 通道，且不受媒体帧的丢弃策略影响（丢一笔就少一块内容）
 * - seq 单调递增；断线重连后 `resetForResync()` 让教师端清空重建
 */
class McAnnotationSender(
    private val transportProvider: () -> McTransport?
) {

    companion object {
        private const val TAG = "McAnnotation"
        /** 采样上报间隔：30Hz（规格要求端到端 < 100ms） */
        private const val MIN_SAMPLE_MS = 33L
        /** 小于此位移（归一化）不上报：滤掉手指抖动 */
        private const val MIN_DIST = 0.004f
        /** 单笔最多采样点，防长笔画无限增长 */
        private const val MAX_POINTS_PER_STROKE = 4096
    }

    private var seq = 0
    private var strokeId = 0
    private var currentStrokeId = 0
    private var sampling = false
    private var lastSentAt = 0L
    private var lastX = 0f
    private var lastY = 0f
    private var pendingPoints = ArrayList<Float>(64)
    var enabled: Boolean = false
        private set

    /** 当前工具（TOOL_*） */
    var tool: Int = McAnnotationProtocol.TOOL_PEN
        private set

    /** 当前颜色 0xRRGGBB */
    var color: Int = 0xFF3B30.toInt()
        private set

    /** 笔画宽度（教师端逻辑像素） */
    var width: Int = 4
        private set

    fun setTool(t: Int) {
        tool = t
    }

    fun setColor(c: Int) {
        color = c and 0x00FFFFFF
    }

    fun setWidth(w: Int) {
        width = w.coerceIn(1, 4096)
    }

    /**
     * 打开/关闭批注开关。
     *
     * 关掉时先发一条 CLEAR：教师端上留着上一轮的笔迹、
     * 而手机上工具栏已经收起来了，再开就是「凭空多出一堆线」。
     */
    fun setEnabled(on: Boolean) {
        if (enabled == on) return
        enabled = on
        if (!on) {
            endStroke()
            send(McAnnotationProtocol.Op(seq++, 0, McAnnotationProtocol.OP_CLEAR, tool, color, width, FloatArray(0)))
        }
    }

    /** 断线重连：让教师端清空重建，避免状态漂移（规格 §6.5） */
    fun resetForResync() {
        seq = 0
        strokeId = 0
        currentStrokeId = 0
        sampling = false
        pendingPoints.clear()
        enabled = false
    }

    // ------------------------------------------------------------------
    // 触摸事件
    // ------------------------------------------------------------------

    /** 触摸按下 */
    fun onDown(x: Float, y: Float) {
        if (!enabled) return
        endStroke()
        currentStrokeId = ++strokeId
        sampling = true
        pendingPoints.clear()
        lastSentAt = 0
        lastX = x
        lastY = y
        when (tool) {
            McAnnotationProtocol.TOOL_ERASER ->
                send(
                    McAnnotationProtocol.Op(
                        seq++, currentStrokeId, McAnnotationProtocol.OP_ERASE,
                        tool, color, width, floatArrayOf(x, y)
                    )
                )
            // 形状与文字要等抬起才知道第二点，先不发
            McAnnotationProtocol.TOOL_PEN ->
                send(
                    McAnnotationProtocol.Op(
                        seq++, currentStrokeId, McAnnotationProtocol.OP_BEGIN_STROKE,
                        tool, color, width, floatArrayOf(x, y)
                    )
                )
        }
    }

    /** 触摸移动（归一化坐标） */
    fun onMove(x: Float, y: Float, nowMs: Long) {
        if (!enabled || !sampling) return
        // 橡皮：按住拖着擦，不需要 30Hz 节流到那么准，但也要限流
        if (tool == McAnnotationProtocol.TOOL_ERASER) {
            if (nowMs - lastSentAt < MIN_SAMPLE_MS) return
            lastSentAt = nowMs
            send(
                McAnnotationProtocol.Op(
                    seq++, currentStrokeId, McAnnotationProtocol.OP_ERASE,
                    tool, color, width, floatArrayOf(x, y)
                )
            )
            return
        }
        // 画笔：按最小间距去抖 + 30Hz 节流
        if (tool == McAnnotationProtocol.TOOL_PEN) {
            val dx = x - lastX
            val dy = y - lastY
            if (dx * dx + dy * dy < MIN_DIST * MIN_DIST) return
            if (nowMs - lastSentAt < MIN_SAMPLE_MS) return
            lastSentAt = nowMs
            lastX = x
            lastY = y
            if (pendingPoints.size / 2 >= MAX_POINTS_PER_STROKE) return
            pendingPoints.add(x)
            pendingPoints.add(y)
            return
        }
        // 形状：记下第二点，抬起时才发
        lastX = x
        lastY = y
    }

    /** 触摸抬起 */
    fun onUp(x: Float, y: Float) {
        if (!enabled || !sampling) return
        sampling = false
        when (tool) {
            McAnnotationProtocol.TOOL_PEN -> {
                if (pendingPoints.isNotEmpty()) {
                    send(
                        McAnnotationProtocol.Op(
                            seq++, currentStrokeId, McAnnotationProtocol.OP_POINT,
                            tool, color, width, pendingPoints.toFloatArray()
                        )
                    )
                    pendingPoints.clear()
                }
                send(
                    McAnnotationProtocol.Op(
                        seq++, currentStrokeId, McAnnotationProtocol.OP_END_STROKE,
                        tool, color, width, FloatArray(0)
                    )
                )
            }
            McAnnotationProtocol.TOOL_LINE,
            McAnnotationProtocol.TOOL_ARROW,
            McAnnotationProtocol.TOOL_RECT -> {
                currentStrokeId = ++strokeId
                send(
                    McAnnotationProtocol.Op(
                        seq++, currentStrokeId, McAnnotationProtocol.OP_SHAPE,
                        tool, color, width, floatArrayOf(lastX, lastY, x, y)
                    )
                )
            }
            McAnnotationProtocol.TOOL_ERASER -> {
                send(
                    McAnnotationProtocol.Op(
                        seq++, currentStrokeId, McAnnotationProtocol.OP_ERASE,
                        tool, color, width, floatArrayOf(x, y)
                    )
                )
            }
            McAnnotationProtocol.TOOL_TEXT -> {
                // 文字走 onText：这里只把落点记下（不重复发）
            }
        }
    }

    /** 文字：锚点（归一化）+ 文本 + 字号（教师端逻辑像素） */
    fun onText(x: Float, y: Float, text: String, fontSize: Int) {
        if (!enabled) return
        if (text.isBlank()) return
        currentStrokeId = ++strokeId
        send(
            McAnnotationProtocol.Op(
                seq++, currentStrokeId, McAnnotationProtocol.OP_TEXT,
                McAnnotationProtocol.TOOL_TEXT, color, fontSize.coerceAtLeast(8),
                floatArrayOf(x, y), text.take(200)
            )
        )
    }

    fun undo() {
        if (!enabled) return
        endStroke()
        send(McAnnotationProtocol.Op(seq++, 0, McAnnotationProtocol.OP_UNDO, tool, color, width, FloatArray(0)))
    }

    fun clear() {
        if (!enabled) return
        endStroke()
        send(McAnnotationProtocol.Op(seq++, 0, McAnnotationProtocol.OP_CLEAR, tool, color, width, FloatArray(0)))
    }

    private fun endStroke() {
        if (sampling && tool == McAnnotationProtocol.TOOL_PEN) {
            if (pendingPoints.isNotEmpty()) {
                send(
                    McAnnotationProtocol.Op(
                        seq++, currentStrokeId, McAnnotationProtocol.OP_POINT,
                        tool, color, width, pendingPoints.toFloatArray()
                    )
                )
                pendingPoints.clear()
            }
            send(
                McAnnotationProtocol.Op(
                    seq++, currentStrokeId, McAnnotationProtocol.OP_END_STROKE,
                    tool, color, width, FloatArray(0)
                )
            )
        }
        sampling = false
    }

    /**
     * 发出。批注走 ANNOTATION 通道，标记为「不可丢」——
     * 媒体帧丢了只是掉一帧，批注丢了教师端就少一块内容。
     */
    private fun send(o: McAnnotationProtocol.Op) {
        val t = transportProvider() ?: return
        if (!t.connected) return
        val bytes = McAnnotationProtocol.encode(o)
        t.sendAnnotationBytes(bytes)
    }
}
