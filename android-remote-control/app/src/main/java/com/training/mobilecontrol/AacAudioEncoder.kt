package com.training.mobilecontrol

import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaRecorder
import android.util.Log
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean

/**
 * AAC 音频编码器
 *
 * 使用 MediaCodec 进行 AAC-LC 硬编码，支持：
 * - 128kbps 固定码率
 * - 44.1kHz/48kHz 采样率
 * - VAD 静音检测 (可选)
 * - 单声道/立体声
 *
 * @param sampleRate 采样率 (Hz)
 * @param channelCount 声道数 (1=单声道, 2=立体声)
 * @param bitrate 码率 (bps)
 * @param enableVad 是否启用 VAD 静音检测
 */
class AacAudioEncoder(
    private val sampleRate: Int = 44100,
    private val channelCount: Int = 1,
    private val bitrate: Int = 128_000,
    private val enableVad: Boolean = true
) {
    companion object {
        private const val TAG = "AacAudioEncoder"
        private const val AAC_PROFILE = MediaCodecInfo.CodecProfileLevel.AACObjectLC
        private const val VAD_THRESHOLD = 0.01f  // VAD 阈值 (RMS)
    }

    private var codec: MediaCodec? = null
    private var audioRecord: AudioRecord? = null
    private val isRunning = AtomicBoolean(false)
    private var recordThread: Thread? = null

    /** 编码器回调接口 */
    interface Callback {
        /** 编码后的 AAC 帧数据 */
        fun onAacFrame(data: ByteArray, timestampUs: Long)
        /** 编码器错误 */
        fun onError(error: Exception)
    }

    private var callback: Callback? = null

    /** 设置编码回调 */
    fun setCallback(cb: Callback) {
        callback = cb
    }

    /**
     * 只启动编码器，**不建 AudioRecord**，PCM 由外部通过 [feedPcm] 喂入。
     *
     * 桌面投屏的音频不是麦克风，而是 `AudioPlaybackCaptureConfiguration`
     * 采到的其它 App 播放音——那套采集逻辑在 ProjectionService 里，
     * 所以这里必须支持外部喂数据，否则只能走 PCM 直传（带宽是 AAC 的 6 倍）。
     */
    fun startExternal() {
        if (isRunning.get()) {
            Log.w(TAG, "音频编码器已在运行")
            return
        }
        try {
            codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC)
            val format = MediaFormat.createAudioFormat(
                MediaFormat.MIMETYPE_AUDIO_AAC,
                sampleRate,
                channelCount
            ).apply {
                setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
                setInteger(MediaFormat.KEY_AAC_PROFILE, AAC_PROFILE)
                setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, sampleRate * 2 * channelCount / 10)
            }
            codec?.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            codec?.start()
            isRunning.set(true)
            Log.i(TAG, "AAC 编码器已启动（外部喂 PCM）: ${sampleRate}Hz, ${channelCount}ch, ${bitrate / 1000}kbps")
        } catch (e: Exception) {
            Log.e(TAG, "启动音频编码器失败", e)
            callback?.onError(e)
            stop()
        }
    }

    /** 喂入一帧外部采集的 PCM16（调用方保证字节数与 sampleRate/channelCount 匹配） */
    fun feedPcm(pcm: ByteArray, length: Int, timestampUs: Long) {
        if (!isRunning.get() || length <= 0) return
        try {
            // 投屏场景**不过 VAD**：抖音/视频播放的声音本就有大段静音片段，
            // 静音跳过会造成教师端声音断断续续
            val idx = codec?.dequeueInputBuffer(10_000) ?: return
            if (idx < 0) return
            val buf = codec?.getInputBuffer(idx) ?: return
            buf.clear()
            buf.put(pcm, 0, length)
            codec?.queueInputBuffer(idx, 0, length, timestampUs, 0)
            drainOutput()
        } catch (e: Exception) {
            if (isRunning.get()) {
                Log.w(TAG, "PCM 喂入失败: ${e.message}")
            }
        }
    }

    /** 取出编码好的 AAC 帧 */
    private fun drainOutput() {
        val bufferInfo = MediaCodec.BufferInfo()
        while (true) {
            val out = codec?.dequeueOutputBuffer(bufferInfo, 0) ?: return
            if (out < 0) return
            val isConfig = bufferInfo.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
            val data = codec?.getOutputBuffer(out)
            if (!isConfig && data != null && bufferInfo.size > 0) {
                val bytes = ByteArray(bufferInfo.size)
                data.position(bufferInfo.offset)
                data.get(bytes)
                callback?.onAacFrame(bytes, bufferInfo.presentationTimeUs)
            }
            codec?.releaseOutputBuffer(out, false)
            // config 帧只在开头出现一次，出一次就够
            if (!isConfig) return
        }
    }

    /** 启动编码器 */
    fun start() {
        if (isRunning.get()) {
            Log.w(TAG, "音频编码器已在运行")
            return
        }

        try {
            // 创建 AAC 编码器
            codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC)
            val format = MediaFormat.createAudioFormat(
                MediaFormat.MIMETYPE_AUDIO_AAC,
                sampleRate,
                channelCount
            ).apply {
                setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
                setInteger(MediaFormat.KEY_AAC_PROFILE, AAC_PROFILE)
                setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, sampleRate * 2 / 10)  // 100ms 缓冲
            }

            codec?.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            codec?.start()

            // 创建 AudioRecord
            val channelConfig = if (channelCount == 1) {
                AudioFormat.CHANNEL_IN_MONO
            } else {
                AudioFormat.CHANNEL_IN_STEREO
            }

            val bufferSize = AudioRecord.getMinBufferSize(
                sampleRate,
                channelConfig,
                AudioFormat.ENCODING_PCM_16BIT
            ) * 2  // 双倍缓冲

            audioRecord = AudioRecord(
                MediaRecorder.AudioSource.MIC,
                sampleRate,
                channelConfig,
                AudioFormat.ENCODING_PCM_16BIT,
                bufferSize
            )

            if (audioRecord?.state != AudioRecord.STATE_INITIALIZED) {
                throw IllegalStateException("AudioRecord 初始化失败")
            }

            isRunning.set(true)
            audioRecord?.startRecording()

            Log.i(TAG, "AAC 编码器启动: ${sampleRate}Hz, ${channelCount}ch, ${bitrate/1000}kbps, VAD=$enableVad")

            // 启动录制线程
            recordThread = Thread(::recordLoop, "AacRecord").apply {
                isDaemon = true
                start()
            }

        } catch (e: Exception) {
            Log.e(TAG, "启动音频编码器失败", e)
            callback?.onError(e)
            stop()
        }
    }

    /** 停止编码器 */
    fun stop() {
        if (!isRunning.compareAndSet(true, false)) {
            return
        }

        try {
            audioRecord?.stop()
            audioRecord?.release()
            audioRecord = null
        } catch (e: Exception) {
            Log.w(TAG, "release AudioRecord 失败", e)
        }

        try {
            codec?.stop()
            codec?.release()
            codec = null
        } catch (e: Exception) {
            Log.w(TAG, "release codec 失败", e)
        }

        recordThread?.join(1000)
        recordThread = null

        Log.i(TAG, "AAC 编码器已停止")
    }

    /** 录制 + 编码主循环 */
    private fun recordLoop() {
        val bufferInfo = MediaCodec.BufferInfo()
        val inputBufferSize = sampleRate * 2 * channelCount / 10  // 100ms PCM 数据
        val inputBuffer = ByteArray(inputBufferSize)

        while (isRunning.get()) {
            try {
                // 从 AudioRecord 读取 PCM 数据
                val bytesRead = audioRecord?.read(inputBuffer, 0, inputBufferSize) ?: 0
                if (bytesRead <= 0) {
                    Thread.sleep(10)
                    continue
                }

                // VAD 静音检测
                if (enableVad && isSilent(inputBuffer, bytesRead)) {
                    continue  // 静音期间跳过编码
                }

                // 将 PCM 数据送入编码器
                val inputBufferIndex = codec?.dequeueInputBuffer(10_000)
                if (inputBufferIndex != null && inputBufferIndex >= 0) {
                    val inputBuf = codec?.getInputBuffer(inputBufferIndex)
                    inputBuf?.clear()
                    inputBuf?.put(inputBuffer, 0, bytesRead)
                    codec?.queueInputBuffer(
                        inputBufferIndex,
                        0,
                        bytesRead,
                        System.nanoTime() / 1000,  // 微秒时间戳
                        0
                    )
                }

                // 获取编码后的 AAC 数据
                val outputBufferIndex = codec?.dequeueOutputBuffer(bufferInfo, 10_000)
                if (outputBufferIndex != null && outputBufferIndex >= 0) {
                    val outputBuffer = codec?.getOutputBuffer(outputBufferIndex)
                    if (outputBuffer != null && bufferInfo.size > 0) {
                        val data = ByteArray(bufferInfo.size)
                        outputBuffer.position(bufferInfo.offset)
                        outputBuffer.get(data)

                        callback?.onAacFrame(data, bufferInfo.presentationTimeUs)
                    }

                    codec?.releaseOutputBuffer(outputBufferIndex, false)
                }

            } catch (e: Exception) {
                if (isRunning.get()) {
                    Log.e(TAG, "录制循环异常", e)
                    callback?.onError(e)
                }
            }
        }
    }

    /** VAD 静音检测 (RMS 算法) */
    private fun isSilent(buffer: ByteArray, length: Int): Boolean {
        if (length < 2) return true

        var sumSquares = 0.0
        val sampleCount = length / 2  // 16-bit samples

        for (i in 0 until sampleCount) {
            val sample = (buffer[i * 2].toInt() and 0xFF or (buffer[i * 2 + 1].toInt() shl 8))
            val normalized = sample / 32768.0
            sumSquares += normalized * normalized
        }

        val rms = Math.sqrt(sumSquares / sampleCount).toFloat()
        return rms < VAD_THRESHOLD
    }

    /** 获取当前编码器状态 */
    fun getStatus(): Map<String, Any> = mapOf(
        "running" to isRunning.get(),
        "sampleRate" to sampleRate,
        "channelCount" to channelCount,
        "bitrate" to bitrate,
        "vadEnabled" to enableVad
    )
}
