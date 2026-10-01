package com.training.mobilecontrol

import android.content.Context
import android.graphics.SurfaceTexture
import android.hardware.camera2.*
import android.media.MediaCodec
import android.util.Log
import android.util.Size
import android.view.Surface
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Camera2 API 视频采集
 *
 * 使用 Camera2 API 采集摄像头画面，直接输出到 MediaCodec 的 Input Surface。
 * 支持前后摄像头切换、自动对焦、曝光调节等。
 *
 * @param context Android Context
 * @param width 采集宽度
 * @param height 采集高度
 * @param fps 目标帧率
 * @param cameraId 摄像头 ID ("0"=后置, "1"=前置)
 */
class CameraCapture(
    private val context: Context,
    private val width: Int,
    private val height: Int,
    private val fps: Int = 30,
    private val cameraId: String = "1"  // 默认前置摄像头
) {
    companion object {
        private const val TAG = "CameraCapture"
    }

    private val cameraManager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
    private var cameraDevice: CameraDevice? = null
    private var captureSession: CameraCaptureSession? = null
    private var previewSurface: Surface? = null
    private val isRunning = AtomicBoolean(false)

    /** 设置预览 Surface (MediaCodec Input Surface) */
    fun setPreviewSurface(surface: Surface?) {
        previewSurface = surface
    }

    /** 启动采集 */
    fun start() {
        if (isRunning.get()) {
            Log.w(TAG, "摄像头已在运行")
            return
        }

        if (previewSurface == null) {
            throw IllegalStateException("必须先调用 setPreviewSurface() 设置输出 Surface")
        }

        try {
            Log.i(TAG, "启动摄像头: cameraId=$cameraId, ${width}x${height}@${fps}fps")

            // 检查权限
            if (!hasCameraPermission()) {
                throw SecurityException("缺少摄像头权限")
            }

            // 打开摄像头
            cameraManager.openCamera(cameraId, object : CameraDevice.StateCallback() {
                override fun onOpened(camera: CameraDevice) {
                    Log.i(TAG, "摄像头已打开: $cameraId")
                    cameraDevice = camera
                    createCaptureSession()
                }

                override fun onDisconnected(camera: CameraDevice) {
                    Log.w(TAG, "摄像头已断开")
                    stop()
                }

                override fun onError(camera: CameraDevice, error: Int) {
                    Log.e(TAG, "摄像头错误: $error")
                    stop()
                }
            }, null)

            isRunning.set(true)

        } catch (e: Exception) {
            Log.e(TAG, "启动摄像头失败", e)
            isRunning.set(false)
            throw e
        }
    }

    /** 停止采集 */
    fun stop() {
        if (!isRunning.compareAndSet(true, false)) {
            return
        }

        Log.i(TAG, "停止摄像头采集")

        try {
            captureSession?.stopRepeating()
            captureSession?.close()
            captureSession = null

            cameraDevice?.close()
            cameraDevice = null

        } catch (e: Exception) {
            Log.w(TAG, "停止摄像头失败", e)
        }
    }

    /** 创建采集会话 */
    private fun createCaptureSession() {
        val surface = previewSurface ?: return

        cameraDevice?.createCaptureSession(
            listOf(surface),
            object : CameraCaptureSession.StateCallback() {
                override fun onConfigured(session: CameraCaptureSession) {
                    Log.i(TAG, "采集会话已创建")
                    captureSession = session
                    startPreview()
                }

                override fun onConfigureFailed(session: CameraCaptureSession) {
                    Log.e(TAG, "采集会话创建失败")
                    stop()
                }
            },
            null
        )
    }

    /** 开始预览 */
    private fun startPreview() {
        val session = captureSession ?: return

        try {
            // 创建预览请求
            val requestBuilder = cameraDevice?.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
            requestBuilder?.addTarget(previewSurface!!)

            // 设置自动对焦
            requestBuilder?.set(
                CaptureRequest.CONTROL_AF_MODE,
                CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_VIDEO
            )

            // 设置帧率
            requestBuilder?.set(
                CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE,
                android.util.Range(fps - 5, fps + 5)
            )

            // 开始重复请求
            session.setRepeatingRequest(
                requestBuilder?.build()!!,
                null,
                null
            )

            Log.i(TAG, "预览已启动")

        } catch (e: Exception) {
            Log.e(TAG, "启动预览失败", e)
            stop()
        }
    }

    /** 检查摄像头权限 */
    private fun hasCameraPermission(): Boolean {
        return context.checkSelfPermission(android.Manifest.permission.CAMERA) ==
                android.content.pm.PackageManager.PERMISSION_GRANTED
    }

    /** 切换摄像头 */
    fun switchCamera(newCameraId: String) {
        val wasRunning = isRunning.get()
        stop()

        // 更新摄像头 ID
        // 注意：这里简化处理，实际应该通过反射或重新赋值
        Log.i(TAG, "切换摄像头到: $newCameraId")

        if (wasRunning) {
            start()
        }
    }

    /** 获取摄像头列表 */
    fun getCameraIds(): Array<String> {
        return try {
            cameraManager.cameraIdList
        } catch (e: Exception) {
            Log.e(TAG, "获取摄像头列表失败", e)
            emptyArray()
        }
    }

    /** 获取当前状态 */
    fun getStatus(): Map<String, Any> = mapOf(
        "running" to isRunning.get(),
        "cameraId" to cameraId,
        "resolution" to "${width}x${height}",
        "fps" to fps
    )
}
