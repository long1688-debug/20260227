package com.training.teaching.receiver

import android.app.Activity
import android.app.AlertDialog
import android.content.DialogInterface

object ExitConfirmDialog {

    fun show(activity: Activity, onConfirm: () -> Unit, onCancel: () -> Unit) {
        AlertDialog.Builder(activity)
            .setTitle("确认退出")
            .setMessage("确定要退出接收端吗？")
            .setPositiveButton("确定") { _: DialogInterface, _: Int ->
                onConfirm()
            }
            .setNegativeButton("取消") { _: DialogInterface, _: Int ->
                onCancel()
            }
            .setCancelable(true)
            .show()
    }
}
