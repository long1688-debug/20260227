package com.training.teaching.receiver.plugins

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "Notification")
class NotificationPlugin : Plugin() {

    companion object {
        private const val CHANNEL_ID = "receiver_channel"
        private const val NOTIFICATION_ID = 1
    }

    override fun load() {
        super.load()
        createNotificationChannel()
    }

    @PluginMethod
    fun showForegroundNotification(call: PluginCall) {
        val title = call.getString("title", "实训教学接收端") ?: "实训教学接收端"
        val content = call.getString("content", "运行中") ?: "运行中"
        showNotification(title, content)
        call.resolve()
    }

    @PluginMethod
    fun updateNotificationContent(call: PluginCall) {
        val content = call.getString("content", "") ?: ""
        showNotification("实训教学接收端", content)
        call.resolve()
    }

    @PluginMethod
    fun hideNotification(call: PluginCall) {
        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.cancel(NOTIFICATION_ID)
        call.resolve()
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "接收端通知",
                NotificationManager.IMPORTANCE_LOW
            )
            channel.description = "接收端运行状态通知"
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.createNotificationChannel(channel)
        }
    }

    private fun showNotification(title: String, content: String) {
        val mainIntent = context.packageManager.getLaunchIntentForPackage(context.packageName)
        val pendingIntent = PendingIntent.getActivity(
            context, 0, mainIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setContentTitle(title)
            .setContentText(content)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setOngoing(true)
            .setContentIntent(pendingIntent)
            .build()

        val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.notify(NOTIFICATION_ID, notification)
    }
}
