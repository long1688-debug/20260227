package com.training.teaching.receiver.plugins

import android.content.Context
import android.view.Surface
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.RenderersFactory
import androidx.media3.exoplayer.DefaultRenderersFactory
import com.getcapacitor.JSObject
import com.getcapacitor.Plugin
import com.getcapacitor.PluginCall
import com.getcapacitor.PluginMethod
import com.getcapacitor.annotation.CapacitorPlugin

@CapacitorPlugin(name = "Player")
class PlayerModule : Plugin() {

    private var player: ExoPlayer? = null

    @PluginMethod
    fun initPlayer(call: PluginCall) {
        val hardwareDecode = call.getString("hardwareDecode", "auto") ?: "auto"

        // 防止重复初始化时旧实例仍保留旧 source/错误监听器。
        player?.release()
        player = null

        val renderersFactory = DefaultRenderersFactory(context)

        player = ExoPlayer.Builder(context, renderersFactory).build()

        player?.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(state: Int) {
                val ret = JSObject()
                when (state) {
                    Player.STATE_READY -> {
                        ret.put("event", "onPlaying")
                        notifyListeners("player-event", ret)
                    }
                    Player.STATE_BUFFERING -> {
                        ret.put("event", "onLoadingChanged")
                        ret.put("loading", true)
                        notifyListeners("player-event", ret)
                    }
                    Player.STATE_ENDED -> {
                        ret.put("event", "onEnded")
                        notifyListeners("player-event", ret)
                    }
                    Player.STATE_IDLE -> {
                        ret.put("event", "onIdle")
                        notifyListeners("player-event", ret)
                    }
                }
            }

            override fun onPlayerError(error: androidx.media3.common.PlaybackException) {
                val ret = JSObject()
                ret.put("event", "onError")
                ret.put("message", error.message)
                notifyListeners("player-event", ret)
            }
        })

        call.resolve()
    }

    @PluginMethod
    fun setSource(call: PluginCall) {
        val url = call.getString("url", "")?.trim() ?: ""
        if (url.isEmpty()) {
            call.reject("URL 不能为空")
            return
        }
        // tcp:// 是本项目自定义的 H.264 分帧协议，不能交给 ExoPlayer。
        // 即使旧信令把它标成 flv/mjpeg，也必须在原生层最后一道拦截。
        if (url.startsWith("tcp://", ignoreCase = true)) {
            call.reject("TCP H.264 流必须使用 H264PlayerPlugin")
            return
        }
        val currentPlayer = player
        if (currentPlayer == null) {
            call.reject("ExoPlayer 尚未初始化")
            return
        }
        val mediaItem = MediaItem.fromUri(url)
        currentPlayer.setMediaItem(mediaItem)
        currentPlayer.prepare()
        call.resolve()
    }

    @PluginMethod
    fun setSurface(call: PluginCall) {
        call.resolve()
    }

    @PluginMethod
    fun play(call: PluginCall) {
        val currentPlayer = player
        if (currentPlayer == null) {
            call.reject("ExoPlayer 尚未初始化")
            return
        }
        currentPlayer.play()
        call.resolve()
    }

    @PluginMethod
    fun pause(call: PluginCall) {
        player?.pause()
        call.resolve()
    }

    @PluginMethod
    fun release(call: PluginCall) {
        player?.release()
        player = null
        call.resolve()
    }

    override fun handleOnDestroy() {
        player?.release()
        player = null
    }
}
