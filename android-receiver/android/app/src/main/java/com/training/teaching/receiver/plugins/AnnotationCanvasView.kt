package com.training.teaching.receiver.plugins

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.util.AttributeSet
import android.view.MotionEvent
import android.view.View
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class AnnotationCanvasView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : View(context, attrs, defStyle) {

    enum class Tool { SELECT, PEN, HIGHLIGHTER, ERASER }

    private var currentTool: Tool = Tool.PEN
    private var brushColor: Int = Color.RED
    private var brushSize: Float = 8f
    private val paths = mutableListOf<Pair<Path, Paint>>()
    private var currentPath: Path? = null
    private var currentPaint: Paint? = null

    private val penPaint: Paint
        get() = Paint().apply {
            color = brushColor
            style = Paint.Style.STROKE
            strokeWidth = brushSize
            isAntiAlias = true
        }

    private val highlighterPaint: Paint
        get() = Paint().apply {
            color = brushColor
            alpha = 128
            style = Paint.Style.STROKE
            strokeWidth = brushSize * 3
            isAntiAlias = true
        }

    private val eraserPaint: Paint
        get() = Paint().apply {
            color = Color.TRANSPARENT
            style = Paint.Style.STROKE
            strokeWidth = brushSize * 4
            isAntiAlias = true
            xfermode = android.graphics.PorterDuffXfermode(android.graphics.PorterDuff.Mode.CLEAR)
        }

    fun setTool(tool: Tool) {
        currentTool = tool
    }

    fun setBrushColor(color: Int) {
        brushColor = color
    }

    fun setBrushSize(size: Float) {
        brushSize = size
    }

    fun clearAnnotation() {
        paths.clear()
        invalidate()
    }

    fun saveSnapshot(): String? {
        if (width == 0 || height == 0) return null
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        draw(canvas)

        val dir = File(context.getExternalFilesDir(null), "annotations")
        dir.mkdirs()
        val timestamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.getDefault()).format(Date())
        val file = File(dir, "$timestamp.png")
        FileOutputStream(file).use { fos ->
            bitmap.compress(Bitmap.CompressFormat.PNG, 100, fos)
        }
        bitmap.recycle()
        return file.absolutePath
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        for ((path, paint) in paths) {
            canvas.drawPath(path, paint)
        }
        currentPath?.let { path ->
            currentPaint?.let { paint ->
                canvas.drawPath(path, paint)
            }
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (currentTool == Tool.SELECT) return false

        val x = event.x
        val y = event.y

        when (event.action) {
            MotionEvent.ACTION_DOWN -> {
                currentPath = Path()
                currentPath!!.moveTo(x, y)
                currentPaint = when (currentTool) {
                    Tool.PEN -> penPaint
                    Tool.HIGHLIGHTER -> highlighterPaint
                    Tool.ERASER -> eraserPaint
                    Tool.SELECT -> null
                }
            }
            MotionEvent.ACTION_MOVE -> {
                currentPath?.lineTo(x, y)
            }
            MotionEvent.ACTION_UP -> {
                currentPath?.let { path ->
                    currentPaint?.let { paint ->
                        paths.add(Pair(path, paint))
                    }
                }
                currentPath = null
                currentPaint = null
            }
        }
        invalidate()
        return true
    }
}
