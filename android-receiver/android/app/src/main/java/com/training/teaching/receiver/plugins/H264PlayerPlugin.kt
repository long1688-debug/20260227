package com.training.teaching.receiver.plugins

import android.graphics.Color
import android.graphics.PixelFormat
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.MediaCodec
import android.media.MediaFormat
import android.util.Log
import android.view.Gravity
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.widget.FrameLayout
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin
import java.io.BufferedInputStream
import java.io.EOFException
import java.io.InputStream
import java.net.InetSocketAddress
import java.net.ProtocolException
import java.net.Socket
import java.nio.ByteBuffer
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/**
 * Receives the teacher's private TCP H.264 stream.
 *
 * Wire format (little endian):
 *   [u32 total length][u32 JSON length][JSON][payload]
 *
 * The payload kind is selected by the JSON "cmd" field:
 *   media-start / video-data  → H.264 Annex-B access unit
 *   audio-start  / audio-data → AAC-LC access unit (raw, no ADTS)
 *
 * The teacher currently sends Annex-B access units.  SPS/PPS are therefore
 * present in-band (normally in the first IDR), but Android decoders still
 * require them in MediaFormat csd-0/csd-1 when the decoder is configured.
 * This plugin waits for the first SPS/PPS, configures MediaCodec with the
 * dimensions announced in media-start, and only then queues video frames.
 */
@CapacitorPlugin(name = "H264Player")
class H264PlayerPlugin : Plugin() {

    private companion object {
        const val TAG = "H264Player"
        const val MIME_TYPE = "video/avc"
        const val AUDIO_MIME_TYPE = "audio/mp4a-latm"
        const val HEADER_SIZE = 8
        const val MAX_PACKET_SIZE = 32 * 1024 * 1024
        const val MAX_JSON_SIZE = 1024 * 1024
        const val MAX_INPUT_SIZE = 4 * 1024 * 1024
        const val AUDIO_MAX_INPUT_SIZE = 32 * 1024
        const val DEFAULT_WIDTH = 1920
        const val DEFAULT_HEIGHT = 1080
        // AAC 帧队列容量：48kHz/1024 ≈ 47 帧/秒，96 帧 ≈ 2 秒缓冲。
        // 满则丢新帧，保证网络抖动时声音延迟有上界。
        const val AUDIO_QUEUE_CAPACITY = 96
    }

    private val codecLock = Any()
    private val sessionIds = AtomicLong(0L)

    @Volatile
    private var running = false

    @Volatile
    private var activeSession = 0L

    @Volatile
    private var codecReady = false

    @Volatile
    private var socket: Socket? = null

    private var mediaCodec: MediaCodec? = null

    @Volatile
    private var decoderSurface: Surface? = null

    @Volatile
    private var surfaceView: SurfaceView? = null

    private var configuredWidth = DEFAULT_WIDTH
    private var configuredHeight = DEFAULT_HEIGHT
    private var configuredFramerate = 30
    private var spsData: ByteArray? = null
    private var ppsData: ByteArray? = null
    private var lastPtsUs = 0L
    private var frameCount = 0

    // ---- 音频：AAC 解码（MediaCodec）+ PCM 输出（AudioTrack）----
    // 生命周期操作统一在 audioLock 下进行；音频线程只使用创建时捕获的
    // 局部引用，绝不获取 audioLock，避免 release 时 join 造成死锁。
    private val audioLock = Any()
    private var audioCodec: MediaCodec? = null
    private var audioTrack: AudioTrack? = null
    private var audioQueue: ArrayBlockingQueue<ByteArray>? = null
    private var audioThread: Thread? = null

    @Volatile
    private var audioReady = false

    // 音频异常后置位：丢弃后续帧并让播放线程退出；绝不影响视频。
    @Volatile
    private var audioBroken = false

    private var audioSampleRate = 48000
    private var audioChannels = 2
    private var audioTotalSamples = 0L
    private var audioFrameCount = 0
    private var audioDroppedCount = 0

    @PluginMethod
    fun start(call: PluginCall) {
        val host = call.getString("host") ?: ""
        val port = call.getInt("port") ?: 0
        if (host.isBlank() || port !in 1..65535) {
            call.reject("host and port required")
            return
        }

        val activity = getActivity()
        if (activity == null) {
            call.reject("activity unavailable")
            return
        }

        stopInternal()

        val session = sessionIds.incrementAndGet()
        activeSession = session
        running = true
        configuredWidth = call.getInt("width") ?: DEFAULT_WIDTH
        configuredHeight = call.getInt("height") ?: DEFAULT_HEIGHT
        configuredFramerate = call.getInt("fps") ?: 30
        spsData = null
        ppsData = null
        lastPtsUs = 0L
        frameCount = 0

        activity.runOnUiThread {
            if (!isSessionActive(session)) {
                return@runOnUiThread
            }

            try {
                val view = SurfaceView(activity)
                view.setZOrderOnTop(true)
                view.setBackgroundColor(Color.BLACK)
                view.holder.setFormat(PixelFormat.OPAQUE)
                view.holder.setKeepScreenOn(true)
                view.holder.addCallback(object : SurfaceHolder.Callback {
                    override fun surfaceCreated(holder: SurfaceHolder) {
                        if (!isSessionActive(session)) {
                            // Surface 的生命周期由系统/View 管理，不要在回调中手动 release。
                            return
                        }
                        Log.i(TAG, "Surface 已创建: ${holder.surface.isValid}")
                        decoderSurface = holder.surface
                        startTcp(host, port, session)
                    }

                    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                        Log.i(TAG, "Surface 尺寸变化: ${width}x$height")
                    }

                    override fun surfaceDestroyed(holder: SurfaceHolder) {
                        Log.i(TAG, "Surface 已销毁")
                        if (isSessionActive(session) && surfaceView === view) {
                            stopInternal()
                        }
                    }
                })

                surfaceView = view
                val params = FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT,
                    FrameLayout.LayoutParams.MATCH_PARENT
                )
                params.gravity = Gravity.CENTER
                activity.addContentView(view, params)
                // 确保 native Surface 位于 Capacitor WebView 之上；否则即使
                // MediaCodec 已输出帧，WebView 的黑色背景仍会把它遮住。
                view.bringToFront()
                activity.window.decorView.post { view.bringToFront() }
                call.resolve()
            } catch (e: Exception) {
                running = false
                Log.e(TAG, "创建 SurfaceView 失败: ${e.message}", e)
                call.reject("创建视频 Surface 失败: ${e.message}")
            }
        }
    }

    private fun startTcp(host: String, port: Int, session: Long) {
        Thread({
            var localSocket: Socket? = null
            try {
                Log.i(TAG, "连接 TCP: $host:$port (session=$session)")
                val candidate = Socket()
                localSocket = candidate
                socket = candidate
                candidate.connect(InetSocketAddress(host, port), 5_000)
                candidate.soTimeout = 15_000
                candidate.tcpNoDelay = true
                if (!isSessionActive(session)) {
                    return@Thread
                }

                notifyListeners(
                    "h264-connected",
                    JSObject().put("host", host).put("port", port)
                )
                Log.i(TAG, "TCP 已连接")

                val input = BufferedInputStream(candidate.getInputStream(), 64 * 1024)
                while (isSessionActive(session)) {
                    val totalLength = readLE32(input)
                    if (totalLength < HEADER_SIZE) {
                        throw EOFException("TCP H.264 流已关闭")
                    }
                    if (totalLength > MAX_PACKET_SIZE) {
                        throw ProtocolException("TCP 帧过大: $totalLength")
                    }

                    val jsonLength = readLE32(input)
                    if (jsonLength < 0 || jsonLength > MAX_JSON_SIZE ||
                        jsonLength > totalLength - HEADER_SIZE
                    ) {
                        throw ProtocolException("无效的 JSON 长度: $jsonLength")
                    }

                    val jsonBytes = ByteArray(jsonLength)
                    if (!readFully(input, jsonBytes)) {
                        throw EOFException("读取 JSON 头失败")
                    }

                    val dataLength = totalLength - HEADER_SIZE - jsonLength
                    val data = if (dataLength > 0) ByteArray(dataLength) else ByteArray(0)
                    if (dataLength > 0 && !readFully(input, data)) {
                        throw EOFException("读取视频帧失败")
                    }

                    val json = org.json.JSONObject(String(jsonBytes, Charsets.UTF_8))
                    when (json.optString("cmd", "")) {
                        "media-start" -> handleMediaStart(json, session)
                        "video-data" -> handleVideoData(data, session)
                        "audio-start" -> handleAudioStart(json, session)
                        "audio-data" -> handleAudioData(data, session)
                        "media-stop" -> {
                            Log.i(TAG, "收到 media-stop")
                            break
                        }
                    }
                }
            } catch (e: Exception) {
                if (isSessionActive(session)) {
                    Log.e(TAG, "TCP 错误: ${e.message}", e)
                    notifyListeners(
                        "h264-error",
                        JSObject().put("message", "TCP: ${e.message ?: "unknown"}")
                    )
                }
            } finally {
                try {
                    localSocket?.close()
                } catch (_: Exception) {
                }
                synchronized(codecLock) {
                    if (socket === localSocket) {
                        socket = null
                    }
                }
                // 读线程自然结束（EOF、media-stop 或异常）时也要释放解码器
                // 和 SurfaceView；否则下一次直播会复用失效的 MediaCodec。
                if (isSessionActive(session)) {
                    stopInternal()
                    notifyListeners("h264-disconnected", JSObject())
                }
                Log.i(TAG, "TCP 读取线程结束")
            }
        }, "H264PlayerReader").start()
    }

    private fun handleMediaStart(json: org.json.JSONObject, session: Long) {
        if (!isSessionActive(session)) return

        val width = json.optInt("width", configuredWidth).coerceAtLeast(16)
        val height = json.optInt("height", configuredHeight).coerceAtLeast(16)
        val fps = json.optInt("frameRate", configuredFramerate).coerceIn(1, 120)
        Log.i(TAG, "media-start: ${width}x$height, fps=$fps, codec=${json.optString("codec", "avc")}")

        // media-start normally arrives before the first video-data. If a
        // receiver reconnects to a running stream, reset a decoder created for
        // an older resolution rather than rendering with stale dimensions.
        if (codecReady && (width != configuredWidth || height != configuredHeight)) {
            Log.w(TAG, "分辨率变化，重建解码器: ${configuredWidth}x$configuredHeight -> ${width}x$height")
            resetCodec()
            spsData = null
            ppsData = null
        }
        configuredWidth = width
        configuredHeight = height
        configuredFramerate = fps
        notifyListeners(
            "h264-media-start",
            JSObject().put("width", width).put("height", height).put("fps", fps)
        )
    }

    private fun handleVideoData(data: ByteArray, session: Long) {
        if (!isSessionActive(session) || data.isEmpty()) return

        val units = parseNalUnits(data)
        if (units.isEmpty()) {
            Log.w(TAG, "收到非 Annex-B H.264 数据，长度=${data.size}")
            return
        }

        var hasSps = false
        var hasPps = false
        var hasIdr = false
        for (unit in units) {
            when (unit.type) {
                7 -> {
                    spsData = data.copyOfRange(unit.start, unit.payloadEnd)
                    hasSps = true
                }
                8 -> {
                    ppsData = data.copyOfRange(unit.start, unit.payloadEnd)
                    hasPps = true
                }
                5 -> hasIdr = true
            }
        }

        if (hasSps && hasPps) {
            Log.i(TAG, "收到 H.264 参数集: SPS=${spsData?.size ?: 0}B PPS=${ppsData?.size ?: 0}B")
        }

        if (!codecReady) {
            val sps = spsData
            val pps = ppsData
            if (sps != null && pps != null && hasIdr) {
                val surface = decoderSurface
                if (surface == null || !surface.isValid) {
                    Log.w(TAG, "收到 SPS/PPS，但 Surface 尚未就绪")
                    return
                }
                initDecoder(surface, sps, pps, session)
            } else {
                // Do not queue a P-frame before SPS/PPS. Most Android
                // decoders silently produce no output in that situation.
                Log.w(TAG, "等待 SPS/PPS，暂存当前 ${data.size}B 帧")
                return
            }
        }

        if (!isSessionActive(session) || !codecReady) return
        val isKeyFrame = hasIdr || hasSps || hasPps
        queueDecoderFrame(data, isKeyFrame, session)
    }

    // ==================== 音频 ====================

    /**
     * audio-start：教师端音频管道就绪后下发 AAC 参数。
     *
     * 教师端 avenc_aac 输出 raw AAC-LC access unit（无 ADTS 头），
     * MediaCodec 的 audio/mp4a-latm 需要 csd-0 = AudioSpecificConfig，
     * 这里按采样率/声道数自行构造（2 字节，AAC-LC）。
     */
    private fun handleAudioStart(json: org.json.JSONObject, session: Long) {
        if (!isSessionActive(session)) return

        val sampleRate = json.optInt("sampleRate", 48000).coerceIn(8000, 192000)
        val channels = json.optInt("channels", 2).coerceIn(1, 2)
        Log.i(
            TAG,
            "audio-start: codec=${json.optString("codec", "aac")} ${sampleRate}Hz ch=$channels"
        )

        synchronized(audioLock) {
            if (!isSessionActive(session)) return
            if (audioReady && !audioBroken &&
                sampleRate == audioSampleRate && channels == audioChannels
            ) {
                return
            }
            // 参数变化或重复 audio-start：先释放旧的音频资源
            releaseAudioLocked()
            try {
                startAudioLocked(sampleRate, channels, session)
                notifyListeners(
                    "h264-audio-start",
                    JSObject().put("sampleRate", sampleRate).put("channels", channels)
                )
            } catch (e: Exception) {
                // 音频失败只关声音，视频照常播放
                Log.e(TAG, "音频解码器初始化失败: ${e.message}", e)
                audioBroken = true
                releaseAudioLocked()
                notifyListeners(
                    "h264-audio-error",
                    JSObject().put("message", e.message ?: "audio init failed")
                )
            }
        }
    }

    /**
     * audio-data：单个 AAC access unit，仅入队；解码与播放在独立线程，
     * 绝不阻塞 TCP 读线程（否则声音缓冲会拖停视频）。
     */
    private fun handleAudioData(data: ByteArray, session: Long) {
        if (!isSessionActive(session) || audioBroken || !audioReady || data.isEmpty()) return
        val queue = audioQueue ?: return
        if (!queue.offer(data)) {
            audioDroppedCount++
            if (audioDroppedCount == 1 || audioDroppedCount % 100 == 0) {
                Log.w(TAG, "音频队列已满，丢帧 #$audioDroppedCount（保持延迟有界）")
            }
        }
    }

    private fun startAudioLocked(sampleRate: Int, channels: Int, session: Long) {
        val channelConfig = when (channels) {
            1 -> AudioFormat.CHANNEL_OUT_MONO
            else -> AudioFormat.CHANNEL_OUT_STEREO
        }
        val minBuffer = AudioTrack.getMinBufferSize(
            sampleRate,
            channelConfig,
            AudioFormat.ENCODING_PCM_16BIT
        )
        if (minBuffer <= 0) {
            throw IllegalStateException("AudioTrack 不支持 ${sampleRate}Hz / ch=$channels")
        }

        val codec = MediaCodec.createDecoderByType(AUDIO_MIME_TYPE)
        try {
            val format = MediaFormat.createAudioFormat(AUDIO_MIME_TYPE, sampleRate, channels)
            // AAC-LC profile 索引 = 2（MediaFormat.AACObjectLC 在新版 SDK 中已迁移）
            format.setInteger(MediaFormat.KEY_AAC_PROFILE, 2)
            format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, AUDIO_MAX_INPUT_SIZE)
            format.setByteBuffer("csd-0", ByteBuffer.wrap(buildAudioSpecificConfig(sampleRate, channels)))
            codec.configure(format, null, null, 0)
            codec.start()
        } catch (e: Exception) {
            try {
                codec.release()
            } catch (_: Exception) {
            }
            throw e
        }

        val track = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                    .build()
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setSampleRate(sampleRate)
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setChannelMask(channelConfig)
                    .build()
            )
            .setTransferMode(AudioTrack.MODE_STREAM)
            // 2 倍最小缓冲：吸收 TCP 突发，又不至于引入过大播放延迟
            .setBufferSizeInBytes(minBuffer * 2)
            .build()
        track.play()

        val queue = ArrayBlockingQueue<ByteArray>(AUDIO_QUEUE_CAPACITY)
        audioCodec = codec
        audioTrack = track
        audioQueue = queue
        audioSampleRate = sampleRate
        audioChannels = channels
        audioTotalSamples = 0L
        audioFrameCount = 0
        audioDroppedCount = 0
        audioBroken = false
        audioReady = true

        audioThread = Thread(
            { audioPlaybackLoop(codec, track, queue, session) },
            "H264AudioPlayer"
        ).apply { start() }
        Log.i(TAG, "音频播放已启动: ${sampleRate}Hz ch=$channels, 缓冲=${minBuffer * 2}B")
    }

    /** 构造 AudioSpecificConfig（2 字节：AAC-LC + 采样率索引 + 声道配置）。 */
    private fun buildAudioSpecificConfig(sampleRate: Int, channels: Int): ByteArray {
        val freqIndex = when (sampleRate) {
            96000 -> 0
            88200 -> 1
            64000 -> 2
            48000 -> 3
            44100 -> 4
            32000 -> 5
            24000 -> 6
            22050 -> 7
            16000 -> 8
            12000 -> 9
            11025 -> 10
            8000 -> 11
            7350 -> 12
            else -> 3
        }
        val objectType = 2 // AAC-LC
        val b0 = ((objectType shl 3) or (freqIndex shr 1)) and 0xff
        val b1 = (((freqIndex and 1) shl 7) or ((channels and 0x0f) shl 3)) and 0xff
        return byteArrayOf(b0.toByte(), b1.toByte())
    }

    /** 音频播放线程：取 AAC 帧 → 解码 → 写 AudioTrack（阻塞写即播放节流）。 */
    private fun audioPlaybackLoop(
        codec: MediaCodec,
        track: AudioTrack,
        queue: ArrayBlockingQueue<ByteArray>,
        session: Long
    ) {
        val info = MediaCodec.BufferInfo()
        try {
            while (isSessionActive(session) && !audioBroken) {
                val frame = try {
                    queue.poll(100, TimeUnit.MILLISECONDS)
                } catch (_: InterruptedException) {
                    break
                } ?: continue
                feedAudioFrame(codec, track, frame, info, session)
            }
        } catch (e: Exception) {
            // 任何音频异常只关闭声音，绝不影响视频解码
            Log.e(TAG, "音频播放线程错误: ${e.message}", e)
            audioBroken = true
            if (isSessionActive(session)) {
                notifyListeners(
                    "h264-audio-error",
                    JSObject().put("message", e.message ?: "audio playback failed")
                )
            }
        }
        Log.i(TAG, "音频播放线程结束 (解码 $audioFrameCount 帧)")
    }

    private fun feedAudioFrame(
        codec: MediaCodec,
        track: AudioTrack,
        frame: ByteArray,
        info: MediaCodec.BufferInfo,
        session: Long
    ) {
        val inputIndex = codec.dequeueInputBuffer(10_000)
        if (inputIndex < 0) return // 解码器忙：丢弃该 AAC 帧，下一帧继续
        val inputBuffer = codec.getInputBuffer(inputIndex)
        if (inputBuffer == null || frame.size > inputBuffer.capacity()) {
            codec.queueInputBuffer(inputIndex, 0, 0, 0, 0)
            return
        }
        inputBuffer.clear()
        inputBuffer.put(frame)
        // PTS 按累计采样数推算：1024 样本/AU
        val ptsUs = audioTotalSamples * 1_000_000L / audioSampleRate
        audioTotalSamples += 1024
        codec.queueInputBuffer(inputIndex, 0, frame.size, ptsUs, 0)

        // 排空解码输出 → 写入 AudioTrack
        while (isSessionActive(session)) {
            val outIndex = codec.dequeueOutputBuffer(info, 0)
            if (outIndex < 0) break
            val isConfig = (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0
            val isEos = (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0
            if (!isConfig && !isEos && info.size > 0) {
                val output = codec.getOutputBuffer(outIndex)
                if (output != null) {
                    val pcm = ByteArray(info.size)
                    output.position(info.offset)
                    output.get(pcm)
                    var written = 0
                    // 阻塞写：AudioTrack 缓冲满时自然按采样率节流（播放时钟）
                    while (written < pcm.size && isSessionActive(session) && !audioBroken) {
                        val n = track.write(pcm, written, pcm.size - written)
                        if (n <= 0) break
                        written += n
                    }
                }
            }
            codec.releaseOutputBuffer(outIndex, false)
            if (isEos) break
        }

        audioFrameCount++
        if (audioFrameCount == 1) {
            Log.i(TAG, "音频首帧已解码并播放")
        } else if (audioFrameCount % 500 == 0) {
            Log.i(TAG, "音频已播放 $audioFrameCount 帧")
        }
    }

    /** 释放音频资源（调用方需持有 audioLock）。 */
    private fun releaseAudioLocked() {
        audioReady = false
        val thread = audioThread
        audioThread = null
        val queue = audioQueue
        audioQueue = null

        thread?.interrupt()
        if (thread != null) {
            try {
                thread.join(800)
            } catch (_: InterruptedException) {
                Thread.currentThread().interrupt()
            }
            if (thread.isAlive) {
                Log.w(TAG, "音频线程未及时退出，继续释放底层资源")
            }
        }
        queue?.clear()

        try {
            audioCodec?.stop()
        } catch (_: Exception) {
        }
        try {
            audioCodec?.release()
        } catch (_: Exception) {
        }
        audioCodec = null

        try {
            audioTrack?.pause()
            audioTrack?.flush()
        } catch (_: Exception) {
        }
        try {
            audioTrack?.release()
        } catch (_: Exception) {
        }
        audioTrack = null
        audioTotalSamples = 0L
        audioFrameCount = 0
        audioDroppedCount = 0
    }

    /** 释放音频资源（含播放线程），线程安全。 */
    private fun releaseAudio() {
        synchronized(audioLock) {
            releaseAudioLocked()
        }
    }

    private fun initDecoder(surface: Surface, sps: ByteArray, pps: ByteArray, session: Long) {
        synchronized(codecLock) {
            if (!isSessionActive(session) || codecReady) return

            val variants = listOf(
                // Android MediaFormat 的 AVC 标准布局是 csd-0=SPS、csd-1=PPS，
                // 且每个 CSD buffer 都必须带 Annex-B start code。
                CsdVariant(
                    mapOf(
                        "csd-0" to sps,
                        "csd-1" to pps
                    )
                ),
                // 部分旧厂商解码器接受合并的 csd-0，作为兼容回退。
                CsdVariant(
                    mapOf("csd-0" to concatBytes(sps, pps))
                ),
                // 少数设备允许完全依赖码流内的 SPS/PPS。
                CsdVariant(emptyMap())
            )

            var lastError: Exception? = null
            for ((index, variant) in variants.withIndex()) {
                if (!isSessionActive(session)) return
                var codec: MediaCodec? = null
                try {
                    codec = MediaCodec.createDecoderByType(MIME_TYPE)
                    val format = MediaFormat.createVideoFormat(
                        MIME_TYPE,
                        configuredWidth,
                        configuredHeight
                    )
                    format.setInteger(MediaFormat.KEY_FRAME_RATE, configuredFramerate)
                    format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
                    format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, MAX_INPUT_SIZE)
                    format.setInteger("low-latency", 1)
                    for ((name, value) in variant.csd) {
                        format.setByteBuffer(name, ByteBuffer.wrap(value))
                    }

                    codec.configure(
                        format,
                        surface,
                        null,
                        0
                    )
                    codec.start()
                    mediaCodec = codec
                    decoderSurface = surface
                    codecReady = true
                    Log.i(
                        TAG,
                        "MediaCodec 已启动 (variant=$index, ${configuredWidth}x$configuredHeight)"
                    )
                    notifyListeners(
                        "h264-ready",
                        JSObject()
                            .put("width", configuredWidth)
                            .put("height", configuredHeight)
                            .put("csd", variant.csd.keys.joinToString(","))
                    )
                    return
                } catch (e: Exception) {
                    lastError = e
                    Log.w(TAG, "MediaCodec variant $index 初始化失败: ${e.message}")
                    try {
                        codec?.stop()
                    } catch (_: Exception) {
                    }
                    try {
                        codec?.release()
                    } catch (_: Exception) {
                    }
                }
            }

            val message = lastError?.message ?: "unknown codec error"
            Log.e(TAG, "MediaCodec 初始化失败: $message", lastError)
            stopInternal()
            notifyListeners("h264-error", JSObject().put("message", "codec init: $message"))
        }
    }

    private fun queueDecoderFrame(data: ByteArray, keyFrame: Boolean, session: Long) {
        synchronized(codecLock) {
            if (!isSessionActive(session) || !codecReady) return
            val codec = mediaCodec ?: return

            try {
                // 先 opportunistically 排空已有输出，再等待输入；不要在读线程
                // 上阻塞 10 秒，否则解码器稍有背压时首帧/画面会长时间停顿。
                drainDecoder(codec, session)
                val inputIndex = codec.dequeueInputBuffer(1_000)
                if (inputIndex < 0) {
                    drainDecoder(codec, session)
                    return
                }

                val inputBuffer = codec.getInputBuffer(inputIndex)
                if (inputBuffer == null) {
                    codec.queueInputBuffer(inputIndex, 0, 0, nextPts(), 0)
                    return
                }

                inputBuffer.clear()
                val bytesToQueue = minOf(data.size, inputBuffer.remaining())
                if (bytesToQueue < data.size) {
                    // 不能把 H.264 access unit 截断，否则会破坏 NAL/参考帧链。
                    // 归还空 buffer，等待下一个 IDR（服务端会重复发送参数集）。
                    Log.w(TAG, "输入缓冲区不足，丢弃完整 AU: ${data.size}B > ${bytesToQueue}B")
                    codec.queueInputBuffer(inputIndex, 0, 0, nextPts(), 0)
                    return
                }
                inputBuffer.put(data, 0, bytesToQueue)
                val flags = if (keyFrame) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
                codec.queueInputBuffer(inputIndex, 0, bytesToQueue, nextPts(), flags)
                drainDecoder(codec, session)
            } catch (e: Exception) {
                Log.e(TAG, "解码输入错误: ${e.message}", e)
                notifyListeners(
                    "h264-error",
                    JSObject().put("message", "decode: ${e.message ?: "unknown"}")
                )
            }
        }
    }

    private fun drainDecoder(codec: MediaCodec, session: Long) {
        val info = MediaCodec.BufferInfo()
        while (isSessionActive(session)) {
            val outputIndex = codec.dequeueOutputBuffer(info, 0)
            when {
                outputIndex >= 0 -> {
                    val endOfStream = (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0
                    val codecConfig = (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0
                    codec.releaseOutputBuffer(outputIndex, true)
                    if (!endOfStream && !codecConfig) {
                        frameCount++
                        if (frameCount == 1) {
                            Log.i(TAG, "首帧已渲染")
                            notifyListeners("h264-first-frame", JSObject())
                        } else if (frameCount % 30 == 0) {
                            Log.i(TAG, "已渲染 $frameCount 帧")
                        }
                    }
                }
                outputIndex == MediaCodec.INFO_TRY_AGAIN_LATER -> return
                outputIndex == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                    Log.i(TAG, "MediaCodec 输出格式已更新")
                }
                outputIndex == MediaCodec.INFO_OUTPUT_BUFFERS_CHANGED -> {
                    // Older Android versions use this notification; no action.
                }
            }
        }
    }

    private fun nextPts(): Long {
        val wallClockPts = System.nanoTime() / 1_000L
        val pts = if (wallClockPts > lastPtsUs) wallClockPts else lastPtsUs + 1L
        lastPtsUs = pts
        return pts
    }

    private fun parseNalUnits(data: ByteArray): List<NalUnit> {
        val result = ArrayList<NalUnit>()
        var codeStart = -1
        var payloadStart = -1
        var i = 0

        while (i < data.size) {
            val codeLength = startCodeLength(data, i)
            if (codeLength > 0) {
                if (payloadStart >= 0 && payloadStart < i) {
                    result.add(NalUnit(codeStart, payloadStart, i, data[payloadStart].toInt() and 0x1f))
                }
                codeStart = i
                payloadStart = i + codeLength
                i += codeLength
            } else {
                i++
            }
        }

        if (payloadStart >= 0 && payloadStart < data.size) {
            result.add(NalUnit(codeStart, payloadStart, data.size, data[payloadStart].toInt() and 0x1f))
        }
        if (codeStart < 0) return emptyList()
        return result
    }

    private fun startCodeLength(data: ByteArray, index: Int): Int {
        if (index + 3 < data.size &&
            data[index] == 0.toByte() && data[index + 1] == 0.toByte() &&
            data[index + 2] == 0.toByte() && data[index + 3] == 1.toByte()
        ) {
            return 4
        }
        if (index + 2 < data.size &&
            data[index] == 0.toByte() && data[index + 1] == 0.toByte() &&
            data[index + 2] == 1.toByte()
        ) {
            return 3
        }
        return 0
    }

    private fun concatBytes(first: ByteArray, second: ByteArray): ByteArray {
        val result = ByteArray(first.size + second.size)
        first.copyInto(result, 0)
        second.copyInto(result, first.size)
        return result
    }

    private fun readLE32(input: InputStream): Int {
        val bytes = ByteArray(4)
        if (!readFully(input, bytes)) return -1
        return (bytes[0].toInt() and 0xff) or
            ((bytes[1].toInt() and 0xff) shl 8) or
            ((bytes[2].toInt() and 0xff) shl 16) or
            ((bytes[3].toInt() and 0xff) shl 24)
    }

    private fun readFully(input: InputStream, buffer: ByteArray): Boolean {
        var offset = 0
        while (offset < buffer.size) {
            val count = input.read(buffer, offset, buffer.size - offset)
            if (count < 0) return false
            if (count == 0) continue
            offset += count
        }
        return true
    }

    @PluginMethod
    fun stop(call: PluginCall) {
        stopInternal()
        call.resolve()
    }

    private fun resetCodec(clearSurface: Boolean = false) {
        synchronized(codecLock) {
            codecReady = false
            try {
                mediaCodec?.stop()
            } catch (_: Exception) {
            }
            try {
                mediaCodec?.release()
            } catch (_: Exception) {
            }
            mediaCodec = null
            // 分辨率变化时仍可复用现有 Surface；只有会话结束/窗口销毁
            // 才清空它，否则下一帧会永远等不到新的 surfaceCreated。
            if (clearSurface) {
                decoderSurface = null
            }
        }
    }

    private fun stopInternal() {
        running = false
        // Invalidate callbacks belonging to the old SurfaceView/reader.
        activeSession = sessionIds.incrementAndGet()

        val oldSocket = socket
        socket = null
        try {
            oldSocket?.shutdownInput()
        } catch (_: Exception) {
        }
        try {
            oldSocket?.shutdownOutput()
        } catch (_: Exception) {
        }
        try {
            oldSocket?.close()
        } catch (_: Exception) {
        }

        resetCodec(clearSurface = true)
        releaseAudio()
        spsData = null
        ppsData = null

        val oldView = surfaceView
        surfaceView = null
        val activity = getActivity()
        if (oldView != null && activity != null) {
            activity.runOnUiThread {
                try {
                    (oldView.parent as? ViewGroup)?.removeView(oldView)
                    oldView.holder.setKeepScreenOn(false)
                } catch (_: Exception) {
                }
            }
        }
    }

    override fun handleOnDestroy() {
        stopInternal()
        super.handleOnDestroy()
    }

    private fun isSessionActive(session: Long): Boolean {
        return running && activeSession == session
    }

    private data class NalUnit(
        val start: Int,
        val payloadStart: Int,
        val payloadEnd: Int,
        val type: Int
    )

    private data class CsdVariant(
        val csd: Map<String, ByteArray>
    )
}
