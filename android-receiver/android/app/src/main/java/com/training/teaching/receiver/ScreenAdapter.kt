package com.training.teaching.receiver

import android.content.Context
import android.util.DisplayMetrics
import android.view.WindowManager

object ScreenAdapter {

    enum class DeviceType { PHONE, TABLET }

    data class LayoutParams(
        val buttonSize: Int,
        val buttonSpacing: Int,
        val toolbarWidth: Int,
        val toolbarHeight: Int,
        val defaultX: Int,
        val defaultY: Int
    )

    fun getDeviceType(context: Context): DeviceType {
        val dm = DisplayMetrics()
        val wm = context.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        wm.defaultDisplay.getMetrics(dm)
        val widthInch = dm.widthPixels / dm.xdpi
        val heightInch = dm.heightPixels / dm.ydpi
        val diagonalInch = Math.sqrt((widthInch * widthInch + heightInch * heightInch).toDouble())
        return if (diagonalInch >= 7.0) DeviceType.TABLET else DeviceType.PHONE
    }

    fun getLayoutParams(context: Context): LayoutParams {
        val dm = DisplayMetrics()
        val wm = context.getSystemService(Context.WINDOW_SERVICE) as WindowManager
        wm.defaultDisplay.getMetrics(dm)

        val density = dm.density
        val isTablet = getDeviceType(context) == DeviceType.TABLET

        val buttonSize = if (isTablet) (64 * density).toInt() else (48 * density).toInt()
        val buttonSpacing = (8 * density).toInt()
        val toolbarWidth = if (isTablet) (400 * density).toInt() else (300 * density).toInt()
        val toolbarHeight = (60 * density).toInt()
        val defaultX = (dm.widthPixels - toolbarWidth) / 2
        val defaultY = dm.heightPixels - toolbarHeight - (40 * density).toInt()

        return LayoutParams(buttonSize, buttonSpacing, toolbarWidth, toolbarHeight, defaultX, defaultY)
    }
}
