package com.training.mobilecontrol

import android.util.Log
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.max
import kotlin.math.min

/**
 * DataFlow 自适应流控器
 *
 * 根据网络延迟和丢包情况动态调整:
 * - 视频码率 (500kbps ~ 8Mbps)
 * - 视频帧率 (5 ~ 30 fps)
 * - 视频分辨率 (640x360 ~ 1920x1080)
 * - 按需请求 I 帧
 *
 * 核心算法:
 * 1. 维护一个延迟滑动窗口 (最近 N 个样本)
 * 2. 根据平均延迟与目标延迟的比值调整码率
 * 3. 延迟过高时降码率 + 请求 I 帧
 * 4. 延迟很低时提升码率
 * 5. 连续丢包时降分辨率/帧率
 */
class DataFlowController(
    private val config: Config = Config()
) {
    companion object {
        private const val TAG = "DataFlowController"
        private const val SAMPLE_WINDOW = 20  // 滑动窗口大小
        private const val STATS_REPORT_INTERVAL_MS = 5000L  // 统计上报间隔
    }

    /** 流控配置 */
    data class Config(
        val targetLatencyMs: Long = 200,           // 目标延迟
        val minBitrate: Int = 500_000,             // 最小码率 500kbps
        val maxBitrate: Int = 8_000_000,           // 最大码率 8Mbps
        val initialBitrate: Int = 2_000_000,       // 初始码率 2Mbps
        val minFps: Int = 5,                       // 最小帧率
        val maxFps: Int = 30,                      // 最大帧率
        val initialFps: Int = 30,                  // 初始帧率
        val resolutions: List<Pair<Int, Int>> = listOf(  // 分辨率阶梯
            1920 to 1080,
            1280 to 720,
            960 to 540,
            640 to 360
        ),
        val initialResolutionIndex: Int = 1,       // 初始分辨率索引 (1280x720)
        val bitrateDecreaseFactor: Float = 0.7f,   // 码率降低系数
        val bitrateIncreaseFactor: Float = 1.2f,   // 码率提升系数
        val highLatencyThreshold: Float = 1.5f,    // 高延迟阈值 (目标延迟的倍数)
        val lowLatencyThreshold: Float = 0.7f,     // 低延迟阈值
        val consecutiveLossThreshold: Int = 5      // 连续丢包阈值
    )

    /** 流控状态 */
    data class State(
        var currentBitrate: Int,
        var currentFps: Int,
        var currentResolutionIndex: Int,
        var consecutiveLossCount: Int = 0,
        var lastAdjustTimeMs: Long = 0
    )

    private val state = State(
        currentBitrate = config.initialBitrate,
        currentFps = config.initialFps,
        currentResolutionIndex = config.initialResolutionIndex
    )

    private val latencySamples = mutableListOf<Long>()
    private val isRunning = AtomicBoolean(false)
    private var lastStatsReportTime = 0L

    /** 流控回调 */
    interface Callback {
        /** 码率调整 */
        fun onBitrateChanged(newBitrate: Int)
        /** 帧率调整 */
        fun onFpsChanged(newFps: Int)
        /** 分辨率调整 */
        fun onResolutionChanged(width: Int, height: Int)
        /** 请求 I 帧 */
        fun onRequestIFrame()
        /** 统计上报 */
        fun onStatsReport(stats: Stats)
    }

    private var callback: Callback? = null

    fun setCallback(cb: Callback) {
        callback = cb
    }

    /** 启动流控 */
    fun start() {
        isRunning.set(true)
        Log.i(TAG, "DataFlow 流控启动: ${state.currentBitrate/1000}kbps, ${state.currentFps}fps, " +
                "${config.resolutions[state.currentResolutionIndex]}")
    }

    /** 停止流控 */
    fun stop() {
        isRunning.set(false)
        latencySamples.clear()
    }

    /** 记录一次传输延迟样本 */
    fun recordLatency(latencyMs: Long) {
        if (!isRunning.get()) return

        latencySamples.add(latencyMs)
        if (latencySamples.size > SAMPLE_WINDOW) {
            latencySamples.removeAt(0)
        }

        // 检查是否需要调整
        adjustIfNeeded()
    }

    /** 记录一次丢包 */
    fun recordPacketLoss() {
        if (!isRunning.get()) return

        state.consecutiveLossCount++

        if (state.consecutiveLossCount >= config.consecutiveLossThreshold) {
            Log.w(TAG, "连续丢包 ${state.consecutiveLossCount} 次，执行激进降级")
            aggressiveDowngrade()
            state.consecutiveLossCount = 0
        }
    }

    /** 记录一次成功传输 */
    fun recordSuccess() {
        if (!isRunning.get()) return
        state.consecutiveLossCount = 0
    }

    /** 按需调整 */
    private fun adjustIfNeeded() {
        val now = System.currentTimeMillis()
        if (now - state.lastAdjustTimeMs < 1000) {
            return  // 至少间隔 1 秒再调整
        }

        if (latencySamples.size < 5) {
            return  // 样本不足
        }

        val avgLatency = latencySamples.average().toLong()
        val ratio = avgLatency.toDouble() / config.targetLatencyMs

        when {
            ratio > config.highLatencyThreshold -> {
                // 延迟过高，降低码率
                decreaseBitrate("延迟过高 (${avgLatency}ms)")
                callback?.onRequestIFrame()  // 降码率后请求 I 帧
            }
            ratio < config.lowLatencyThreshold -> {
                // 延迟很低，提升码率
                increaseBitrate("延迟很低 (${avgLatency}ms)")
            }
        }

        state.lastAdjustTimeMs = now

        // 定期上报统计
        if (now - lastStatsReportTime > STATS_REPORT_INTERVAL_MS) {
            reportStats(avgLatency)
            lastStatsReportTime = now
        }
    }

    /** 降低码率 */
    private fun decreaseBitrate(reason: String) {
        val newBitrate = (state.currentBitrate * config.bitrateDecreaseFactor).toInt()
            .coerceAtLeast(config.minBitrate)

        if (newBitrate < state.currentBitrate) {
            state.currentBitrate = newBitrate
            callback?.onBitrateChanged(newBitrate)
            Log.i(TAG, "降低码率: ${newBitrate/1000}kbps, 原因: $reason")

            // 如果码率已降到最低，考虑降帧率
            if (newBitrate <= config.minBitrate && state.currentFps > config.minFps) {
                decreaseFps("码率已最低，降低帧率")
            }
        }
    }

    /** 提升码率 */
    private fun increaseBitrate(reason: String) {
        val newBitrate = (state.currentBitrate * config.bitrateIncreaseFactor).toInt()
            .coerceAtMost(config.maxBitrate)

        if (newBitrate > state.currentBitrate) {
            state.currentBitrate = newBitrate
            callback?.onBitrateChanged(newBitrate)
            Log.i(TAG, "提升码率: ${newBitrate/1000}kbps, 原因: $reason")
        }
    }

    /** 降低帧率 */
    private fun decreaseFps(reason: String) {
        val fpsSteps = listOf(30, 25, 20, 15, 10, 5)
        val currentIndex = fpsSteps.indexOf(state.currentFps)
        if (currentIndex < fpsSteps.size - 1) {
            val newFps = fpsSteps[currentIndex + 1]
            state.currentFps = newFps
            callback?.onFpsChanged(newFps)
            Log.i(TAG, "降低帧率: ${newFps}fps, 原因: $reason")
        }
    }

    /** 提升帧率 */
    private fun increaseFps(reason: String) {
        val fpsSteps = listOf(5, 10, 15, 20, 25, 30)
        val currentIndex = fpsSteps.indexOf(state.currentFps)
        if (currentIndex < fpsSteps.size - 1) {
            val newFps = fpsSteps[currentIndex + 1]
            state.currentFps = newFps
            callback?.onFpsChanged(newFps)
            Log.i(TAG, "提升帧率: ${newFps}fps, 原因: $reason")
        }
    }

    /** 激进降级 (连续丢包时) */
    private fun aggressiveDowngrade() {
        // 降低码率
        decreaseBitrate("连续丢包")

        // 降低帧率
        decreaseFps("连续丢包")

        // 降低分辨率
        if (state.currentResolutionIndex < config.resolutions.size - 1) {
            state.currentResolutionIndex++
            val (width, height) = config.resolutions[state.currentResolutionIndex]
            callback?.onResolutionChanged(width, height)
            Log.i(TAG, "降低分辨率: ${width}x${height}, 原因: 连续丢包")
        }

        // 请求 I 帧
        callback?.onRequestIFrame()
    }

    /** 上报统计 */
    private fun reportStats(avgLatency: Long) {
        val (width, height) = config.resolutions[state.currentResolutionIndex]
        val stats = Stats(
            bitrate = state.currentBitrate,
            fps = state.currentFps,
            width = width,
            height = height,
            avgLatencyMs = avgLatency,
            consecutiveLossCount = state.consecutiveLossCount
        )
        callback?.onStatsReport(stats)
    }

    /** 获取当前状态 */
    fun getCurrentState(): State = state.copy()

    /** 获取配置 */
    fun getConfig(): Config = config

    /** 统计信息 */
    data class Stats(
        val bitrate: Int,
        val fps: Int,
        val width: Int,
        val height: Int,
        val avgLatencyMs: Long,
        val consecutiveLossCount: Int
    )
}
