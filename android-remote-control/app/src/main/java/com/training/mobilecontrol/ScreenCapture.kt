package com.training.mobilecontrol

import android.content.Context
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.projection.MediaProjection
import android.util.Log
import android.view.Surface
import java.util.concurrent.atomic.AtomicBoolean

/**
 * MediaProjection 屏幕采集
 *
 * 使用 MediaProjection API 采集屏幕画面，通过 VirtualDisplay 输出到 MediaCodec 的 Input Surface。
 * 需要用户授权屏幕录制权限。
 *
 * @param context Android Context (用于获取 DisplayManager)
 * @param width 采集宽度
 * @param height 采集高度
 * @param fps 目标帧率
 * @param density 屏幕密度 (DPI)，0 表示使用系统默认值
 */
class ScreenCapture(
    private val context: Context,
    private val width: Int,
    private val height: Int,
    private val fps: Int = 30,
    private val density: Int = 0
) {
    companion object {
        private const val TAG = "ScreenCapture"
    }

    private var mediaProjection: MediaProjection? = null
    private var virtualDisplay: VirtualDisplay? = null
    private var inputSurface: Surface? = null
    private val isRunning = AtomicBoolean(false)

    /** 设置输入 Surface (MediaCodec Input Surface) */
    fun setInputSurface(surface: Surface?) {
        inputSurface = surface
    }

    /** 启动采集 (需要 MediaProjection 实例) */
    fun start(projection: MediaProjection) {
        if (isRunning.get()) {
            Log.w(TAG, "屏幕采集已在运行")
            return
        }

        if (inputSurface == null) {
            throw IllegalStateException("必须先调用 setInputSurface() 设置输出 Surface")
        }

        try {
            mediaProjection = projection
            Log.i(TAG, "启动屏幕采集: ${width}x${height}@${fps}fps, density=$density")

            val displayManager = context.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager

            val actualDensity = if (density > 0) density else getSystemDensity()

            virtualDisplay = mediaProjection?.createVirtualDisplay(
                "ScreenCapture",
                width,
                height,
                actualDensity,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                inputSurface,
                null,
                null
            )

            isRunning.set(true)
            Log.i(TAG, "屏幕采集已启动")

        } catch (e: Exception) {
            Log.e(TAG, "启动屏幕采集失败", e)
            isRunning.set(false)
            throw e
        }
    }

    /** 停止采集 */
    fun stop() {
        if (!isRunning.compareAndSet(true, false)) {
            return
        }

        Log.i(TAG, "停止屏幕采集")

        try {
            virtualDisplay?.release()
            virtualDisplay = null

            mediaProjection?.stop()
            mediaProjection = null

        } catch (e: Exception) {
            Log.w(TAG, "停止屏幕采集失败", e)
        }
    }

    /** 获取系统默认密度 */
    private fun getSystemDensity(): Int {
        return try {
            val displayMetrics = context.resources?.displayMetrics
            displayMetrics?.densityDpi ?: 320
        } catch (e: Exception) {
            320
        }
    }

    /** 调整分辨率 */
    fun resize(newWidth: Int, newHeight: Int) {
        val wasRunning = isRunning.get()
        if (wasRunning) {
            stop()
        }

        // 注意：实际实现需要重新创建 VirtualDisplay
        Log.i(TAG, "调整分辨率: ${newWidth}x${newHeight}")

        if (wasRunning && mediaProjection != null) {
            start(mediaProjection!!)
        }
    }

    /** 获取当前状态 */
    fun getStatus(): Map<String, Any> = mapOf(
        "running" to isRunning.get(),
        "resolution" to "${width}x${height}",
        "fps" to fps,
        "density" to density
    )
}
