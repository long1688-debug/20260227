package com.training.mobilecontrol

import org.java_websocket.client.WebSocketClient
import org.java_websocket.handshake.ServerHandshake
import org.json.JSONArray
import org.json.JSONObject
import java.net.URI

/**
 * 教师端 WebSocket 客户端封装。
 *
 * 连接建立后立刻发送鉴权首帧：
 *   {"role":"controller","token":"...","name":"..."}
 * 之后：
 *  - 收到文本 JSON（welcome / pong / error）
 *  - 收到二进制帧（首字节 0x00 = 教师端桌面 JPEG）
 *  - 发送文本 JSON：{"type":"input","events":[...]}、{"type":"media",...}、{"type":"ping"}
 *  - 发送二进制：首字节 0x01/0x02 + JPEG 数据
 */
class TeacherClient(
    serverUri: URI,
    private val token: String,
    private val deviceName: String,
    listener: Listener
) : WebSocketClient(serverUri) {

    /** 可重挂：Activity 在投屏期间被系统销毁重建时，把回调接到新界面上，
     *  否则回调会指向已销毁的实例，画面回不来 */
    @Volatile
    private var listener: Listener = listener

    fun rebind(l: Listener) {
        listener = l
    }

    interface Listener {
        fun onSocketOpen()
        fun onSocketMessage(text: String)
        fun onSocketFrame(data: ByteArray)
        fun onSocketClosed(code: Int, reason: String, remote: Boolean)
        fun onSocketError(e: Throwable)
    }

    override fun onOpen(handshakedata: ServerHandshake?) {
        val hello = JSONObject()
            .put("role", "controller")
            .put("token", token)
            .put("name", deviceName)
        send(hello.toString())
        listener.onSocketOpen()
    }

    override fun onMessage(message: String?) {
        if (message != null) listener.onSocketMessage(message)
    }

    override fun onMessage(message: java.nio.ByteBuffer?) {
        if (message == null) return
        val dup = message.duplicate()
        val bytes = ByteArray(dup.remaining())
        dup.get(bytes)
        listener.onSocketFrame(bytes)
    }

    override fun onClose(code: Int, reason: String?, remote: Boolean) {
        listener.onSocketClosed(code, reason ?: "", remote)
    }

    override fun onError(e: Exception?) {
        if (e != null) listener.onSocketError(e)
    }

    // ------------------------------------------------------------------ 上行

    /** 发送一批输入事件 */
    fun sendEvents(events: List<JSONObject>) {
        if (events.isEmpty() || !isOpen) return
        val payload = JSONObject()
            .put("type", "input")
            .put("events", JSONArray(events))
        send(payload.toString())
    }

    fun sendSingle(event: JSONObject) = sendEvents(listOf(event))

    /** 心跳（教师端收到后回 pong） */
    fun sendHeartbeat() {
        if (isOpen) send(JSONObject().put("type", "ping").toString())
    }

    /** 媒体回传开关状态 */
    fun sendMediaStatus(camera: Boolean, screen: Boolean) {
        if (!isOpen) return
        val payload = JSONObject()
            .put("type", "media")
            .put("camera", camera)
            .put("screen", screen)
        send(payload.toString())
    }

    /** 发送上行媒体帧：kind 为 0x01 摄像头 / 0x02 桌面 */
    fun sendMedia(kind: Int, jpeg: ByteArray) {
        if (!isOpen || jpeg.isEmpty()) return
        val buf = ByteArray(jpeg.size + 1)
        buf[0] = kind.toByte()
        System.arraycopy(jpeg, 0, buf, 1, jpeg.size)
        try {
            send(buf)
        } catch (e: Exception) {
            // 连接正在关闭时忽略
        }
    }
}
