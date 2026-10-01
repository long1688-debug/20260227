package com.training.mobilecontrol

import android.os.Build
import android.util.Log

/**
 * 流媒体配置
 *
 * 管理视频/音频编码参数、网络配置、降级策略等。
 * 支持根据设备性能和网络状况动态调整。
 */
data class StreamConfig(
    // ========== 服务器配置 ==========
    /** 服务器 IP 地址 */
    val serverIp: String = "192.168.1.100",
    /** 服务器端口 */
    val serverPort: Int = 19282,
    /** 设备唯一标识 */
    val deviceId: String = Build.MODEL + "_" + Build.SERIAL,

    // ========== 视频配置 ==========
    /** 视频宽度 */
    val videoWidth: Int = 1280,
    /** 视频高度 */
    val videoHeight: Int = 720,
    /** 视频帧率 */
    val videoFps: Int = 30,
    /** 视频码率 (bps) */
    val videoBitrate: Int = 2_000_000,
    /** H.264 Profile (Baseline/Main) */
    val videoProfile: Int = android.media.MediaCodecInfo.CodecProfileLevel.AVCProfileMain,

    // ========== 音频配置 ==========
    /** 音频采样率 (Hz) */
    val audioSampleRate: Int = 44100,
    /** 音频声道数 */
    val audioChannelCount: Int = 1,
    /** 音频码率 (bps) */
    val audioBitrate: Int = 128_000,
    /** 启用 VAD 静音检测 */
    val enableVad: Boolean = true,

    // ========== 屏幕采集配置 ==========
    /** 屏幕采集密度 (DPI) */
    val screenDensity: Int = 0,  // 0 = 使用系统默认

    // ========== 流控配置 ==========
    /** 目标延迟 (ms) */
    val targetLatencyMs: Long = 200,
    /** 最小码率 (bps) */
    val minBitrate: Int = 500_000,
    /** 最大码率 (bps) */
    val maxBitrate: Int = 8_000_000,

    // ========== 降级配置 ==========
    /** 启用自适应降级 */
    val enableAutoDowngrade: Boolean = true,
    /** 降级触发延迟阈值 (ms) */
    val downgradeLatencyThreshold: Long = 500,
    /** 降级恢复延迟阈值 (ms) */
    val upgradeLatencyThreshold: Long = 150,

    // ========== 高级配置 ==========
    /** 启用硬件编码 */
    val enableHardwareEncoding: Boolean = true,
    /** 编码复杂度 (0-10, 越低越快) */
    val encodingComplexity: Int = 1,
    /** 启用 B 帧 (不推荐用于低延迟) */
    val enableBFrames: Boolean = false,
    /** I 帧间隔 (秒) */
    val iFrameInterval: Int = 2
) {
    companion object {
        private const val TAG = "StreamConfig"

        /** 预设：低延迟模式 (适合 WiFi 环境) */
        fun lowLatency(serverIp: String, deviceId: String): StreamConfig {
            return StreamConfig(
                serverIp = serverIp,
                deviceId = deviceId,
                videoWidth = 1280,
                videoHeight = 720,
                videoFps = 30,
                videoBitrate = 2_000_000,
                targetLatencyMs = 150,
                enableVad = true
            )
        }

        /** 预设：高质量模式 (适合稳定网络) */
        fun highQuality(serverIp: String, deviceId: String): StreamConfig {
            return StreamConfig(
                serverIp = serverIp,
                deviceId = deviceId,
                videoWidth = 1920,
                videoHeight = 1080,
                videoFps = 30,
                videoBitrate = 4_000_000,
                targetLatencyMs = 200,
                enableVad = false
            )
        }

        /** 预设：省电模式 (适合移动网络) */
        fun powerSaving(serverIp: String, deviceId: String): StreamConfig {
            return StreamConfig(
                serverIp = serverIp,
                deviceId = deviceId,
                videoWidth = 960,
                videoHeight = 540,
                videoFps = 15,
                videoBitrate = 1_000_000,
                targetLatencyMs = 300,
                enableVad = true,
                enableHardwareEncoding = true
            )
        }

        /** 预设：弱网模式 (适合不稳定网络) */
        fun weakNetwork(serverIp: String, deviceId: String): StreamConfig {
            return StreamConfig(
                serverIp = serverIp,
                deviceId = deviceId,
                videoWidth = 640,
                videoHeight = 360,
                videoFps = 10,
                videoBitrate = 500_000,
                targetLatencyMs = 400,
                minBitrate = 300_000,
                enableVad = true,
                enableAutoDowngrade = true
            )
        }

        /** 根据设备性能自动选择配置 */
        fun autoDetect(serverIp: String, deviceId: String): StreamConfig {
            val isHighEnd = isHighEndDevice()
            val isMidRange = isMidRangeDevice()

            return when {
                isHighEnd -> highQuality(serverIp, deviceId)
                isMidRange -> lowLatency(serverIp, deviceId)
                else -> powerSaving(serverIp, deviceId)
            }
        }

        /** 判断是否为高端设备 */
        private fun isHighEndDevice(): Boolean {
            // 简单判断：Android 版本 >= 12 且 RAM >= 6GB
            val runtime = Runtime.getRuntime()
            val maxMemory = runtime.maxMemory()
            val ramGB = maxMemory / (1024 * 1024 * 1024)

            return Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && ramGB >= 6
        }

        /** 判断是否为中端设备 */
        private fun isMidRangeDevice(): Boolean {
            val runtime = Runtime.getRuntime()
            val maxMemory = runtime.maxMemory()
            val ramGB = maxMemory / (1024 * 1024 * 1024)

            return Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && ramGB >= 4
        }
    }

    /** 验证配置是否合法 */
    fun validate(): Boolean {
        val issues = mutableListOf<String>()

        if (videoWidth <= 0 || videoHeight <= 0) {
            issues.add("视频分辨率必须大于 0")
        }

        if (videoFps < 5 || videoFps > 60) {
            issues.add("视频帧率必须在 5-60 之间")
        }

        if (videoBitrate < 100_000 || videoBitrate > 20_000_000) {
            issues.add("视频码率必须在 100kbps-20Mbps 之间")
        }

        if (audioSampleRate !in listOf(8000, 16000, 22050, 44100, 48000)) {
            issues.add("不支持的音频采样率: $audioSampleRate")
        }

        if (audioBitrate < 32_000 || audioBitrate > 320_000) {
            issues.add("音频码率必须在 32kbps-320kbps 之间")
        }

        if (minBitrate > maxBitrate) {
            issues.add("最小码率不能大于最大码率")
        }

        if (issues.isNotEmpty()) {
            Log.w(TAG, "配置验证失败:\n${issues.joinToString("\n")}")
            return false
        }

        return true
    }

    /** 获取视频分辨率字符串 */
    fun getResolutionString(): String = "${videoWidth}x${videoHeight}"

    /** 获取总码率 (视频 + 音频) */
    fun getTotalBitrate(): Int = videoBitrate + audioBitrate

    /** 获取配置摘要 */
    fun getSummary(): String {
        return buildString {
            appendLine("流媒体配置:")
            appendLine("  服务器: $serverIp:$serverPort")
            appendLine("  设备: $deviceId")
            appendLine("  视频: ${getResolutionString()}@${videoFps}fps, ${videoBitrate/1000}kbps")
            appendLine("  音频: ${audioSampleRate}Hz, ${audioChannelCount}ch, ${audioBitrate/1000}kbps, VAD=$enableVad")
            appendLine("  流控: 目标延迟=${targetLatencyMs}ms, 码率范围=${minBitrate/1000}-${maxBitrate/1000}kbps")
            appendLine("  降级: 自动=$enableAutoDowngrade, 触发=${downgradeLatencyThreshold}ms")
        }
    }

    override fun toString(): String = getSummary()
}
