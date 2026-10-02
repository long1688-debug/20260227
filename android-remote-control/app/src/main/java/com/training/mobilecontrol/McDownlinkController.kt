package com.training.mobilecontrol

import android.util.Log
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View

/**
 * 下行链路控制器（重写版 P2）：把「TCP 客户端 + H.264 解码器 + Surface 显示」
 * 收拢到一个对象里，供 Activity 最小化接入。
 *
 * 之所以单独抽一层：这三者有严格的启动顺序
 *   ClientAck(拿到分辨率) → 攒到 SPS/PPS → 建解码器 → 喂帧 → 首帧显示
 * 把顺序藏在这里，Activity 只需要 [start] / [stop] 和一个 SurfaceView。
 */
class McDownlinkController(
    private val deviceId: Int,
    /** 视图操作：显示/隐藏视频层、隐藏旧的 JPEG 层、收起等待提示 */
    private val ui: Ui
) {
    interface Ui {
        /** 视频 Surface 就绪（SurfaceView 的 holder 回调后调用） */
        fun onSurfaceReady(surfaceView: SurfaceView)
        fun onFirstPicture()
        fun onStatus(text: String)
        fun onDisconnected(reason: String)
    }

    companion object {
        private const val TAG = "McDownlink"
    }

    private var transport: McTransport? = null
    private var decoder: McDownlinkDecoder? = null
    private var surfaceView: SurfaceView? = null
    private var pendingParamSets: ByteArray? = null
    private var negotiated: McTransport.DownlinkParams? = null
    private var running = false

    /**
     * 底层连接，供**上行媒体**（摄像头/桌面/音频）复用。
     *
     * 重写协议的核心是「控制与媒体同一条连接、互不干扰的 UP/DOWN 通道」，
     * 所以上行不再单独开端口——它与下行共用这个 transport。
     */
    val uplinkTransport: McTransport? get() = transport

    /** 启动（幂等）。surfaceView 可后到（布局重建时再调 [onSurfaceReady]） */
    fun start(ip: String, port: Int, surface: SurfaceView?) {
        if (running) return
        running = true
        negotiated = null
        pendingParamSets = null
        surfaceView?.let { onSurfaceReady(it) }

        val t = McTransport(ip, port, deviceId, object : McTransport.Listener {
            override fun onConnected() {
                ui.onStatus("已连接教师端，等待桌面画面…")
            }

            override fun onClientAck(
                accepted: Boolean,
                downlink: McTransport.DownlinkParams?,
                reason: String?
            ) {
                if (!accepted) {
                    ui.onStatus("教师端拒绝连接：${reason ?: "未知原因"}")
                    return
                }
                negotiated = downlink
                Log.i(TAG, "下行参数协商完成: $downlink")
                // 拿到分辨率后重建解码器（参数集通常在第一个 IDR 里，稍后由 feed 触发）
                restartDecoderIfPossible()
            }

            override fun onDesktopFrame(frame: ByteArray, isKey: Boolean, hasParamSet: Boolean) {
                onFrame(frame)
            }

            override fun onDisconnected(reason: String) {
                releaseDecoder()
                ui.onDisconnected(reason)
            }
        })
        transport = t
        t.start()
        Log.i(TAG, "下行控制器启动 $ip:$port")
    }

    /** 停止 */
    fun stop() {
        if (!running) return
        running = false
        releaseDecoder()
        transport?.stop()
        transport = null
        Log.i(TAG, "下行控制器已停止")
    }

    /**
     * SurfaceView 的 Surface 就绪回调。必须在这里建解码器——
     * MediaCodec.configure 需要有效的 Surface。
     */
    fun onSurfaceReady(sv: SurfaceView) {
        surfaceView = sv
        sv.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                restartDecoderIfPossible()
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) {
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                releaseDecoder()
            }
        })
    }

    /** 收到桌面帧：先攒参数集，再喂解码器 */
    private fun onFrame(frame: ByteArray) {
        val d = decoder
        if (d != null && d.isRunning()) {
            d.feed(frame)
            return
        }

        // 还没解码器：从流里取参数集
        val ps = McAnnexB.parse(frame).paramSets
        if (ps != null) {
            pendingParamSets = ps
            if (!createDecoderIfPossible()) {
                return
            }
            decoder?.feed(frame)
        }
    }

    /** 参数集与 Surface 都齐了就建解码器 */
    private fun createDecoderIfPossible(): Boolean {
        if (decoder?.isRunning() == true) return true
        val ps = pendingParamSets ?: return false
        val n = negotiated ?: return false
        val sv = surfaceView ?: return false
        val surface = sv.holder.surface
        if (!surface.isValid) return false

        val d = McDownlinkDecoder(n.width, n.height)
        val ok = d.start(surface, ps)
        if (!ok) {
            ui.onStatus("解码器启动失败：${d.lastError()}")
            return false
        }
        d.onFirstFrame = {
            Log.i(TAG, "首帧渲染完成")
            ui.onFirstPicture()
        }
        decoder = d
        Log.i(TAG, "解码器已就绪 ${n.width}x${n.height}")
        return true
    }

    /** 参数变了（ClientAck 重新协商）就重建解码器 */
    private fun restartDecoderIfPossible() {
        releaseDecoder()
        createDecoderIfPossible()
    }

    private fun releaseDecoder() {
        decoder?.release()
        decoder = null
    }

    /** 统计（联调时看这个判断卡在哪） */
    fun stats(): String {
        val t = transport?.stats() ?: return "下行未启动"
        val d = decoder?.stats()?.entries?.joinToString { "${it.key}=${it.value}" } ?: "解码器未启动"
        return "传输[$t] 解码[$d]"
    }

    /** 视频层是否已经有画面（用于决定是否隐藏旧的 JPEG 层） */
    fun hasPicture(): Boolean = decoder?.hasPicture() == true
}

/** 便于 Activity 侧观察的视图辅助（避免把 View 操作散落在各处） */
object McDownlinkViews {
    /** 视频层可见、旧 JPEG 层隐藏 */
    fun switchToVideo(surfaceView: SurfaceView, legacyImageView: View, tip: View?) {
        surfaceView.visibility = View.VISIBLE
        legacyImageView.visibility = View.GONE
        tip?.visibility = View.GONE
    }

    /** 视频层隐藏、切回旧 JPEG 层 */
    fun switchToLegacy(surfaceView: SurfaceView, legacyImageView: View) {
        surfaceView.visibility = View.GONE
        legacyImageView.visibility = View.VISIBLE
    }
}