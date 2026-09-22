package com.training.teaching.receiver

import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity

class LifecycleHelper(private val activity: AppCompatActivity) {

    fun onPaused() {
        val serviceIntent = Intent(activity, ReceiverForegroundService::class.java)
        serviceIntent.action = "START_FOREGROUND"
        activity.startService(serviceIntent)
    }

    fun onResumed() {
        val serviceIntent = Intent(activity, ReceiverForegroundService::class.java)
        serviceIntent.action = "STOP_FOREGROUND"
        activity.startService(serviceIntent)
    }

    fun onDestroyed() {
        val serviceIntent = Intent(activity, ReceiverForegroundService::class.java)
        activity.stopService(serviceIntent)
    }

    fun onConfigurationChanged(newConfig: Configuration) {
    }
}
