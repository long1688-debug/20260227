package com.training.mobilecontrol

import android.content.Context
import android.util.Log
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 流媒体会话管理器
 *
 * 统一管理:
 * - 视频采集 (Camera2 / MediaProjection)
 * - 视频编码 (H.264 MediaCodec)
 * - 音频采集 (AudioRecord)
 * - 音频编码 (AAC MediaCodec)
 * - 网络传输 (TCP + DataFlow 流控)
 *
 * 生命周期:
 * 1. create() → 初始化所有组件
 * 2. start() → 开始采集、编码、传输
 * 3. stop() → 停止所有组件
 * 4. destroy() → 释放所有资源
 */
class StreamSession(
    private val context: Context,
    private val config: StreamConfig = StreamConfig()
) {
    companion object {
        private const val TAG = "StreamSession"
    }

    // 组件
    private var videoEncoder: H264VideoEncoder? = null
    private var audioEncoder: AacAudioEncoder? = null
    private var streamSender: TcpStreamSender? = null
    private var dataFlowController: DataFlowController? = null
    private var cameraCapture: CameraCapture? = null
    private var screenCapture: ScreenCapture? = null

    // 状态
    private val isRunning = AtomicBoolean(false)
    private var sessionStartTime = 0L
    private var currentMode = StreamMode.NONE

    /** 流媒体模式 */
    enum class StreamMode {
        NONE,
        CAMERA,      // 摄像直播
        SCREEN       // 桌面投屏
    }

    /** 会话状态 */
    data class SessionState(
        val isRunning: Boolean,
        val mode: StreamMode,
        val duration: Long,
        val videoEncoderStatus: Map<String, Any>?,
        val audioEncoderStatus: Map<String, Any>?,
        val senderStatus: Map<String, Any>?,
        val dataFlowState: DataFlowController.State?
    )

    /** 会话事件回调 */
    interface SessionListener {
        /** 会话开始 */
        fun onSessionStarted(mode: StreamMode)
        /** 会话停止 */
        fun onSessionStopped(reason: String)
        /** 码率调整 */
        fun onBitrateChanged(newBitrate: Int)
        /** 帧率调整 */
        fun onFpsChanged(newFps: Int)
        /** 分辨率调整 */
        fun onResolutionChanged(width: Int, height: Int)
        /** 统计上报 */
        fun onStats(stats: SessionStats)
        /** 错误 */
        fun onError(error: Exception)
    }

    private var listener: SessionListener? = null

    fun setSessionListener(l: SessionListener) {
        listener = l
    }

    /** 创建会话 (初始化组件) */
    fun create(): Boolean {
        try {
            Log.i(TAG, "创建流媒体会话: ${config}")

            // 初始化视频编码器
            videoEncoder = H264VideoEncoder(
                width = config.videoWidth,
                height = config.videoHeight,
                fps = config.videoFps,
                bitrate = config.videoBitrate
            )

            // 初始化音频编码器
            audioEncoder = AacAudioEncoder(
                sampleRate = config.audioSampleRate,
                channelCount = config.audioChannelCount,
                bitrate = config.audioBitrate,
                enableVad = config.enableVad
            )

            // 初始化 TCP 发送器
            streamSender = TcpStreamSender(
                serverIp = config.serverIp,
                serverPort = config.serverPort,
                deviceId = config.deviceId
            )

            // 初始化 DataFlow 流控
            dataFlowController = DataFlowController(
                config = DataFlowController.Config(
                    targetLatencyMs = config.targetLatencyMs,
                    minBitrate = config.minBitrate,
                    maxBitrate = config.maxBitrate,
                    initialBitrate = config.videoBitrate,
                    initialFps = config.videoFps
                )
            )

            // 设置回调
            setupCallbacks()

            Log.i(TAG, "流媒体会话创建成功")
            return true

        } catch (e: Exception) {
            Log.e(TAG, "创建流媒体会话失败", e)
            listener?.onError(e)
            return false
        }
    }

    /** 启动会话 (摄像头模式) */
    fun startCamera() {
        startInternal(StreamMode.CAMERA, null)
    }

    /** 启动会话 (屏幕投屏模式，需要 MediaProjection 实例) */
    fun startScreen(projection: android.media.projection.MediaProjection) {
        startInternal(StreamMode.SCREEN, projection)
    }

    /** 启动会话内部实现 */
    private fun startInternal(mode: StreamMode, projection: android.media.projection.MediaProjection?): Boolean {
        if (isRunning.get()) {
            Log.w(TAG, "会话已在运行")
            return false
        }

        try {
            currentMode = mode
            sessionStartTime = System.currentTimeMillis()

            Log.i(TAG, "启动流媒体会话: mode=$mode")

            // 启动 TCP 连接
            streamSender?.connect()

            // 启动视频编码器
            videoEncoder?.start()

            // 启动音频编码器
            audioEncoder?.start()

            // 启动 DataFlow 流控
            dataFlowController?.start()

            // 启动采集
            when (mode) {
                StreamMode.CAMERA -> {
                    startCameraCapture()
                }
                StreamMode.SCREEN -> {
                    if (projection == null) {
                        Log.e(TAG, "屏幕投屏需要 MediaProjection 实例")
                        return false
                    }
                    startScreenCapture(projection)
                }
                StreamMode.NONE -> {
                    Log.w(TAG, "无效的流媒体模式")
                    return false
                }
            }

            isRunning.set(true)
            listener?.onSessionStarted(mode)
            Log.i(TAG, "流媒体会话启动成功")
            return true

        } catch (e: Exception) {
            Log.e(TAG, "启动流媒体会话失败", e)
            listener?.onError(e)
            stop()
            return false
        }
    }

    /** 停止会话 */
    fun stop() {
        if (!isRunning.compareAndSet(true, false)) {
            return
        }

        Log.i(TAG, "停止流媒体会话")

        // 停止采集
        cameraCapture?.stop()
        cameraCapture = null
        screenCapture?.stop()
        screenCapture = null

        // 停止编码器
        videoEncoder?.stop()
        audioEncoder?.stop()

        // 停止流控
        dataFlowController?.stop()

        // 断开连接
        streamSender?.disconnect()

        currentMode = StreamMode.NONE
        listener?.onSessionStopped("用户主动停止")
        Log.i(TAG, "流媒体会话已停止")
    }

    /** 销毁会话 (释放资源) */
    fun destroy() {
        stop()

        videoEncoder = null
        audioEncoder = null
        streamSender = null
        dataFlowController = null
        listener = null

        Log.i(TAG, "流媒体会话已销毁")
    }

    /** 请求 I 帧 */
    fun requestIFrame() {
        videoEncoder?.requestSyncFrame()
        Log.d(TAG, "请求 I 帧")
    }

    /** 获取会话状态 */
    fun getState(): SessionState {
        val duration = if (sessionStartTime > 0) {
            System.currentTimeMillis() - sessionStartTime
        } else 0L

        return SessionState(
            isRunning = isRunning.get(),
            mode = currentMode,
            duration = duration,
            videoEncoderStatus = videoEncoder?.getStatus(),
            audioEncoderStatus = audioEncoder?.getStatus(),
            senderStatus = streamSender?.getStats(),
            dataFlowState = dataFlowController?.getCurrentState()
        )
    }

    // ========================================================================
    // 内部方法
    // ========================================================================

    /** 启动摄像头采集 */
    private fun startCameraCapture() {
        cameraCapture = CameraCapture(
            context = context,
            width = config.videoWidth,
            height = config.videoHeight,
            fps = config.videoFps
        )

        cameraCapture?.setPreviewSurface(videoEncoder?.getInputSurface())
        cameraCapture?.start()

        Log.i(TAG, "摄像头采集已启动")
    }

    /** 启动屏幕采集 */
    private fun startScreenCapture(projection: android.media.projection.MediaProjection) {
        screenCapture = ScreenCapture(
            context = context,
            width = config.videoWidth,
            height = config.videoHeight,
            fps = config.videoFps,
            density = config.screenDensity
        )

        screenCapture?.setInputSurface(videoEncoder?.getInputSurface())
        screenCapture?.start(projection)

        Log.i(TAG, "屏幕采集已启动")
    }

    /** 设置回调 */
    private fun setupCallbacks() {
        // 视频编码器回调
        videoEncoder?.setCallback(object : H264VideoEncoder.Callback {
            override fun onEncodedNalu(data: ByteArray, isKeyFrame: Boolean, timestampUs: Long) {
                streamSender?.sendVideoNalu(data, isKeyFrame, timestampUs)
                dataFlowController?.recordSuccess()
            }

            override fun onError(error: Exception) {
                listener?.onError(error)
            }
        })

        // 音频编码器回调
        audioEncoder?.setCallback(object : AacAudioEncoder.Callback {
            override fun onAacFrame(data: ByteArray, timestampUs: Long) {
                streamSender?.sendAudioAac(data, timestampUs)
            }

            override fun onError(error: Exception) {
                listener?.onError(error)
            }
        })

        // DataFlow 流控回调
        dataFlowController?.setCallback(object : DataFlowController.Callback {
            override fun onBitrateChanged(newBitrate: Int) {
                videoEncoder?.updateBitrate(newBitrate)
                listener?.onBitrateChanged(newBitrate)
            }

            override fun onFpsChanged(newFps: Int) {
                videoEncoder?.updateFrameRate(newFps)
                listener?.onFpsChanged(newFps)
            }

            override fun onResolutionChanged(width: Int, height: Int) {
                // 分辨率调整需要重新初始化编码器
                // 实际实现需要停止 → 重建 → 启动
                listener?.onResolutionChanged(width, height)
            }

            override fun onRequestIFrame() {
                videoEncoder?.requestSyncFrame()
            }

            override fun onStatsReport(stats: DataFlowController.Stats) {
                // 定期上报统计
                streamSender?.sendStats(
                    fps = stats.fps.toFloat(),
                    bitrate = stats.bitrate,
                    latencyMs = stats.avgLatencyMs
                )

                listener?.onStats(
                    SessionStats(
                        bitrate = stats.bitrate,
                        fps = stats.fps,
                        width = stats.width,
                        height = stats.height,
                        avgLatencyMs = stats.avgLatencyMs
                    )
                )
            }
        })

        // TCP 发送器连接回调
        streamSender?.setConnectionListener(object : TcpStreamSender.ConnectionListener {
            override fun onConnected() {
                Log.i(TAG, "TCP 连接已建立")
            }

            override fun onDisconnected(reason: String) {
                Log.w(TAG, "TCP 连接断开: $reason")
                if (isRunning.get()) {
                    listener?.onSessionStopped("连接断开: $reason")
                }
            }

            override fun onReconnecting(attempt: Int) {
                Log.i(TAG, "TCP 重连中 ($attempt)")
            }
        })
    }

    /** 会话统计 */
    data class SessionStats(
        val bitrate: Int,
        val fps: Int,
        val width: Int,
        val height: Int,
        val avgLatencyMs: Long
    )
}
