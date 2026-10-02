package com.training.mobilecontrol

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.View

/**
 * 批注画布（覆盖在教师端画面之上）
 *
 * 两个职责：
 * 1. **本地预览**：手指一动就画。端到端往返 50-100ms，不做本地预览的话
 *    笔迹会明显「追不上手」，手感像卡了。
 * 2. **把触摸转成归一化坐标**喂给 [McAnnotationSender]，发往教师端。
 *
 * 坐标：相对本控件宽高归一化到 0..1。**不按教师端分辨率换算**——
 * 批注坐标与教师端分辨率解耦（规格 §6.3），教师端渲染时才换像素。
 */
class McAnnotationView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : View(context, attrs, defStyle) {

    companion object {
        private const val TAG = "McAnnotation"
    }

    /** 上报回调：坐标已归一化到 0..1 */
    interface Listener {
        fun onDown(x: Float, y: Float)
        fun onMove(x: Float, y: Float)
        fun onUp(x: Float, y: Float)
        /** 文字工具：落点已归一化，文本由外部弹框收集 */
        fun onTextRequested(x: Float, y: Float)
    }

    var listener: Listener? = null
    var sender: McAnnotationSender? = null

    /** 当前工具，用于决定本地怎么预览 */
    var tool: Int = McAnnotationProtocol.TOOL_PEN
        set(value) {
            field = value
            invalidate()
        }

    var strokeColor: Int = 0xFF3B30.toInt()
        set(value) {
            field = value
            paint.color = value
            invalidate()
        }

    var strokeWidthDp: Int = 3
        set(value) {
            field = value
            paint.strokeWidth = value * resources.displayMetrics.density
            invalidate()
        }

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        color = 0xFF3B30.toInt()
    }
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = 0xFF3B30.toInt()
    }
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = 0xFFFFFFFF.toInt()
        textSize = 24f * resources.displayMetrics.density
    }

    /** 本地预览笔迹（已完成的） */
    private val done = ArrayList<LocalStroke>()

    /** 正在画的 */
    private var active: LocalStroke? = null
    /** 形状/文字的第一点 */
    private var anchorX = 0f
    private var anchorY = 0f
    private var hasAnchor = false

    private class LocalStroke(
        val tool: Int,
        val color: Int,
        val points: ArrayList<Float>,
        var text: String = ""
    )

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        for (s in done) drawStroke(canvas, s, w, h)
        active?.let { drawStroke(canvas, it, w, h) }
    }

    private fun drawStroke(canvas: Canvas, s: LocalStroke, w: Float, h: Float) {
        paint.color = s.color
        fillPaint.color = s.color
        when (s.tool) {
            McAnnotationProtocol.TOOL_PEN -> {
                if (s.points.size >= 4) {
                    val p = Path()
                    p.moveTo(s.points[0] * w, s.points[1] * h)
                    var i = 2
                    while (i + 1 < s.points.size) {
                        p.lineTo(s.points[i] * w, s.points[i + 1] * h)
                        i += 2
                    }
                    canvas.drawPath(p, paint)
                } else if (s.points.size >= 2) {
                    canvas.drawCircle(
                        s.points[0] * w, s.points[1] * h,
                        paint.strokeWidth / 2f, fillPaint
                    )
                }
            }
            McAnnotationProtocol.TOOL_LINE -> if (s.points.size >= 4) {
                canvas.drawLine(
                    s.points[0] * w, s.points[1] * h,
                    s.points[2] * w, s.points[3] * h, paint
                )
            }
            McAnnotationProtocol.TOOL_ARROW -> if (s.points.size >= 4) {
                drawArrow(canvas, s.points[0] * w, s.points[1] * h, s.points[2] * w, s.points[3] * h)
            }
            McAnnotationProtocol.TOOL_RECT -> if (s.points.size >= 4) {
                canvas.drawRect(
                    s.points[0] * w, s.points[1] * h,
                    s.points[2] * w, s.points[3] * h, paint
                )
            }
            McAnnotationProtocol.TOOL_TEXT -> if (s.points.size >= 2 && s.text.isNotEmpty()) {
                textPaint.color = s.color
                canvas.drawText(s.text, s.points[0] * w, s.points[1] * h, textPaint)
            }
            McAnnotationProtocol.TOOL_ERASER -> {
                // 橡皮不画预览：擦除是教师端按几何命中做的，
                // 本地画一个半透明圈告诉用户「这里会擦」
                if (s.points.size >= 2) {
                    fillPaint.color = 0x40FFFFFF
                    canvas.drawCircle(s.points[0] * w, s.points[1] * h, eraserRadiusPx(), fillPaint)
                }
            }
        }
    }

    private fun eraserRadiusPx(): Float {
        return 0.03f * width
    }

    private fun drawArrow(canvas: Canvas, x1: Float, y1: Float, x2: Float, y2: Float) {
        canvas.drawLine(x1, y1, x2, y2, paint)
        val dx = x2 - x1
        val dy = y2 - y1
        val len = kotlin.math.sqrt(dx * dx + dy * dy)
        if (len < 0.5f) return
        val size = (paint.strokeWidth * 3f).coerceAtLeast(12f)
        val ux = dx / len
        val uy = dy / len
        val bx = x2 - ux * size
        val by = y2 - uy * size
        canvas.drawLine(bx, by, bx - uy * size * 0.5f, by + ux * size * 0.5f, paint)
        canvas.drawLine(bx, by, bx + uy * size * 0.5f, by - ux * size * 0.5f, paint)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val sender = this.sender
        if (sender == null || !sender.enabled) return false
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return false
        val nx = (event.x / w).coerceIn(0f, 1f)
        val ny = (event.y / h).coerceIn(0f, 1f)

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                // 形状/文字在按下时就固定第一点
                if (tool != McAnnotationProtocol.TOOL_PEN && tool != McAnnotationProtocol.TOOL_ERASER) {
                    anchorX = nx
                    anchorY = ny
                    hasAnchor = true
                }
                active = LocalStroke(tool, strokeColor, arrayListOf(nx, ny))
                sender.onDown(nx, ny)
                listener?.onDown(nx, ny)
                invalidate()
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                sender.onMove(nx, ny, android.os.SystemClock.uptimeMillis())
                listener?.onMove(nx, ny)
                when (tool) {
                    McAnnotationProtocol.TOOL_PEN, McAnnotationProtocol.TOOL_ERASER -> {
                        active?.let {
                            it.points.add(nx)
                            it.points.add(ny)
                        }
                    }
                    else -> active?.let {
                        // 形状：持续刷新第二点，预览跟着手指走
                        it.points.clear()
                        it.points.add(anchorX)
                        it.points.add(anchorY)
                        it.points.add(nx)
                        it.points.add(ny)
                    }
                }
                invalidate()
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                sender.onUp(nx, ny)
                listener?.onUp(nx, ny)
                if (tool == McAnnotationProtocol.TOOL_TEXT) {
                    // 文字：不画线，交给外部弹输入框
                    listener?.onTextRequested(nx, ny)
                } else {
                    active?.let {
                        if (tool != McAnnotationProtocol.TOOL_ERASER && it.points.size < 2) {
                            it.points.add(nx)
                            it.points.add(ny)
                        }
                        if (tool == McAnnotationProtocol.TOOL_PEN ||
                            tool == McAnnotationProtocol.TOOL_LINE ||
                            tool == McAnnotationProtocol.TOOL_ARROW ||
                            tool == McAnnotationProtocol.TOOL_RECT
                        ) {
                            done.add(it)
                        }
                    }
                }
                active = null
                hasAnchor = false
                invalidate()
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    /** 追加一条已确认的文字（输入框回调） */
    fun addText(x: Float, y: Float, text: String) {
        if (text.isBlank()) return
        val s = LocalStroke(McAnnotationProtocol.TOOL_TEXT, strokeColor, arrayListOf(x, y), text)
        done.add(s)
        invalidate()
    }

    /** 清空本地预览（教师端已清空时同步，避免两边不一致） */
    fun clearLocal() {
        done.clear()
        active = null
        invalidate()
    }

    /**
     * 撤销本地预览的最后一笔。
     *
     * 教师端的撤销以笔画为单位退掉最后一条，本地必须跟着退，
     * 否则手机上还留着那条线、教师端已经没了——看着像「删不掉」。
     */
    fun undoLastLocal() {
        if (done.isNotEmpty()) {
            done.removeAt(done.size - 1)
            invalidate()
        }
    }
}
