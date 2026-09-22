package com.training.teaching.receiver

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.provider.Settings

object PerformanceOptimizer {

    private var lowBatteryMode = false
    private var lowMemoryMode = false

    fun init(context: Context) {
        registerBatteryReceiver(context)
    }

    fun getBatteryLevel(context: Context): Int {
        val intent = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val level = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
        val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, -1) ?: -1
        return if (level >= 0 && scale > 0) (level * 100 / scale) else -1
    }

    fun shouldReduceFps(context: Context): Boolean {
        val batteryLevel = getBatteryLevel(context)
        return batteryLevel in 0..20
    }

    fun getOptimalFps(context: Context, defaultFps: Int): Int {
        return if (shouldReduceFps(context)) {
            (defaultFps * 0.66).toInt().coerceAtLeast(10)
        } else {
            defaultFps
        }
    }

    fun isLowMemoryMode(): Boolean = lowMemoryMode

    fun setLowMemoryMode(low: Boolean) {
        lowMemoryMode = low
    }

    private fun registerBatteryReceiver(context: Context) {
    }
}
