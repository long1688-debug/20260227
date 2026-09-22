package com.training.teaching.receiver

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Color
import android.util.AttributeSet
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout

class ToolbarView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
    defStyle: Int = 0
) : FrameLayout(context, attrs, defStyle) {

    private var isCollapsed = false
    private var toolbarWidth = 400
    private var toolbarHeight = 60
    private var positionX = 0
    private var positionY = 0
    private var lastTouchX = 0f
    private var lastTouchY = 0f
    private var isDragging = false

    private val toolbarContainer: LinearLayout

    init {
        toolbarContainer = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            setBackgroundColor(Color.parseColor("#CC1A1A1A"))
            gravity = Gravity.CENTER_VERTICAL
            setPadding(16, 8, 16, 8)
        }
        addView(toolbarContainer, LayoutParams(toolbarWidth, toolbarHeight))

        setOnTouchListener { _, event ->
            when (event.action) {
                MotionEvent.ACTION_DOWN -> {
                    lastTouchX = event.rawX
                    lastTouchY = event.rawY
                    isDragging = false
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = event.rawX - lastTouchX
                    val dy = event.rawY - lastTouchY
                    if (Math.abs(dx) > 5 || Math.abs(dy) > 5) {
                        isDragging = true
                        positionX += dx.toInt()
                        positionY += dy.toInt()
                        x = positionX.toFloat()
                        y = positionY.toFloat()
                    }
                    lastTouchX = event.rawX
                    lastTouchY = event.rawY
                }
                MotionEvent.ACTION_UP -> {
                    if (isDragging) {
                        savePosition()
                    }
                }
            }
            true
        }
    }

    fun collapse() {
        if (isCollapsed) return
        isCollapsed = true
        val animator = ValueAnimator.ofInt(toolbarHeight, 0)
        animator.addUpdateListener { animation ->
            val value = animation.animatedValue as Int
            toolbarContainer.layoutParams.height = value
            toolbarContainer.requestLayout()
        }
        animator.duration = 300
        animator.start()
    }

    fun expand() {
        if (!isCollapsed) return
        isCollapsed = false
        val animator = ValueAnimator.ofInt(0, toolbarHeight)
        animator.addUpdateListener { animation ->
            val value = animation.animatedValue as Int
            toolbarContainer.layoutParams.height = value
            toolbarContainer.requestLayout()
        }
        animator.duration = 300
        animator.start()
    }

    fun setPosition(x: Int, y: Int) {
        positionX = x
        positionY = y
        this.x = x.toFloat()
        this.y = y.toFloat()
    }

    fun getPosition(): Pair<Int, Int> = Pair(positionX, positionY)

    private fun savePosition() {
        val prefs = context.getSharedPreferences("receiver_prefs", Context.MODE_PRIVATE)
        prefs.edit()
            .putInt("toolbar_x", positionX)
            .putInt("toolbar_y", positionY)
            .apply()
    }

    fun loadPosition(): Pair<Int, Int> {
        val prefs = context.getSharedPreferences("receiver_prefs", Context.MODE_PRIVATE)
        val x = prefs.getInt("toolbar_x", positionX)
        val y = prefs.getInt("toolbar_y", positionY)
        setPosition(x, y)
        return Pair(x, y)
    }
}
