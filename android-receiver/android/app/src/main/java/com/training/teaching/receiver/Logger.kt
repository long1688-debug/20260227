package com.training.teaching.receiver

import android.content.Context
import android.util.Log
import java.io.File
import java.io.PrintWriter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

object Logger {

    private const val TAG = "ReceiverApp"
    private const val MAX_FILE_SIZE = 5 * 1024 * 1024L
    private const val MAX_DAYS = 7
    private var logDir: File? = null

    fun init(context: Context) {
        logDir = File(context.getExternalFilesDir(null), "logs")
        logDir?.mkdirs()
        cleanOldLogs()
    }

    fun d(message: String) {
        Log.d(TAG, message)
        writeLog("DEBUG", message)
    }

    fun i(message: String) {
        Log.i(TAG, message)
        writeLog("INFO", message)
    }

    fun w(message: String, throwable: Throwable? = null) {
        Log.w(TAG, message, throwable)
        writeLog("WARN", message, throwable)
    }

    fun e(message: String, throwable: Throwable? = null) {
        Log.e(TAG, message, throwable)
        writeLog("ERROR", message, throwable)
    }

    private fun writeLog(level: String, message: String, throwable: Throwable? = null) {
        val dir = logDir ?: return
        val dateFormat = SimpleDateFormat("yyyy-MM-dd", Locale.getDefault())
        val timeFormat = SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS", Locale.getDefault())
        val today = dateFormat.format(Date())
        val logFile = File(dir, "receiver_$today.log")

        try {
            if (logFile.exists() && logFile.length() > MAX_FILE_SIZE) {
                val archiveFile = File(dir, "receiver_${today}_${System.currentTimeMillis()}.log")
                logFile.renameTo(archiveFile)
            }

            java.io.FileWriter(logFile, true).use { writer ->
                val pw = java.io.PrintWriter(writer)
                pw.println("[${timeFormat.format(Date())}] [$level] $message")
                throwable?.printStackTrace(pw)
                pw.flush()
            }
        } catch (e: Exception) {
        }
    }

    private fun cleanOldLogs() {
        val dir = logDir ?: return
        val cutoff = System.currentTimeMillis() - MAX_DAYS * 24 * 60 * 60 * 1000L
        dir.listFiles()?.forEach { file ->
            if (file.lastModified() < cutoff) {
                file.delete()
            }
        }
    }
}
