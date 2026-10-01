package com.training.mobilecontrol

/**
 * 移动操控协议（重写版 P1）—— 与教师端 `mc_protocol.rs` 一一对应。
 *
 * 帧格式：
 * ```
 *   0      2        1        1        1             4                    N
 *   +------+--------+--------+--------+-------------+--------------------+-----------------+
 *   | magic| type   | flags  |stream |  payload_len|      payload       |
 *   +------+--------+--------+--------+-------------+--------------------+-----------------+
 *     u16    u8      u8       u8        u32           length 字节
 * ```
 *
 * 本文件只做纯逻辑（编解码 + 常量），不涉及 socket，便于单元测试。
 * 传输层见 `McTransport.kt`。
 */
object McProtocol {
    /** 协议魔数 0x4D43（"MC"） */
    const val MAGIC: Short = 0x4D43

    /** 帧头长度：magic(2) + type(1) + flags(1) + stream(1) + length(4) */
    const val HEADER_SIZE = 9

    /** 单帧负载上限，超过视为协议错误直接断链 */
    const val MAX_PAYLOAD = 8 * 1024 * 1024

    /** 消息类型 */
    object Msg {
        // 建链
        const val CLIENT_HELLO = 0x01
        const val CLIENT_ACK = 0x02
        const val START_PULL_ACK = 0x03

        // 会话控制（服务端拉流）
        const val START_PULL = 0x10
        const val STOP_PULL = 0x11
        const val STOP_PULL_ACK = 0x12
        const val REQUEST_KEY_FRAME = 0x13
        const val RECONFIGURE_DOWNLINK = 0x14

        // 媒体
        const val DESKTOP_FRAME = 0x20
        const val MEDIA_FRAME = 0x50

        // 控制与批注
        const val INPUT_EVENT = 0x30
        const val ANNOTATION_OP = 0x60
        const val ANNOTATION_CMD = 0x61

        // 保活
        const val HEARTBEAT = 0x40
        const val HEARTBEAT_ACK = 0x41
    }

    /** 标志位 */
    object Flags {
        const val KEY_FRAME = 0x01
        const val CONFIG = 0x02
        const val FRAG_FIRST = 0x04
        const val FRAG_LAST = 0x08
    }

    /** 流通道 */
    object Stream {
        const val CONTROL = 0
        const val UP_VIDEO = 1
        const val UP_AUDIO = 2
        const val DOWN_VIDEO = 3
        const val ANNOTATION = 4
    }

    /** 心跳间隔与超时 */
    const val HEARTBEAT_INTERVAL_MS = 3000L
    const val HEARTBEAT_TIMEOUT_MS = 10_000L

    /** 消息类型是否已知：收到未知类型必须断链，否则两端状态会漂移 */
    fun isKnownMessage(type: Int): Boolean = when (type) {
        Msg.CLIENT_HELLO, Msg.CLIENT_ACK, Msg.START_PULL_ACK,
        Msg.START_PULL, Msg.STOP_PULL, Msg.STOP_PULL_ACK,
        Msg.REQUEST_KEY_FRAME, Msg.RECONFIGURE_DOWNLINK,
        Msg.DESKTOP_FRAME, Msg.MEDIA_FRAME,
        Msg.INPUT_EVENT, Msg.ANNOTATION_OP, Msg.ANNOTATION_CMD,
        Msg.HEARTBEAT, Msg.HEARTBEAT_ACK -> true
        else -> false
    }

    /**
     * 序列化一个帧。
     *
     * 与旧实现的关键区别：**不在这里 flush**。flush 由传输层的单写者线程统一做，
     * 避免每帧一次系统调用，也避免多个线程争抢同一个 DataOutputStream。
     */
    fun encode(type: Int, flags: Int, stream: Int, payload: ByteArray): ByteArray {
        val out = ByteArray(HEADER_SIZE + payload.size)
        val hi = (MAGIC.toInt() ushr 8) and 0xFF
        val lo = MAGIC.toInt() and 0xFF
        out[0] = hi.toByte()
        out[1] = lo.toByte()
        out[2] = type.toByte()
        out[3] = flags.toByte()
        out[4] = stream.toByte()
        val len = payload.size
        out[5] = ((len ushr 24) and 0xFF).toByte()
        out[6] = ((len ushr 16) and 0xFF).toByte()
        out[7] = ((len ushr 8) and 0xFF).toByte()
        out[8] = (len and 0xFF).toByte()
        System.arraycopy(payload, 0, out, HEADER_SIZE, len)
        return out
    }

    /** 帧头 */
    data class Header(
        val type: Int,
        val flags: Int,
        val stream: Int,
        val payloadLength: Int
    )

    /** 协议异常 */
    class ProtocolException(message: String) : Exception(message)

    /**
     * 解析帧头。`buf` 至少要有 HEADER_SIZE 字节。
     * 魔数/长度不合法一律抛异常——调用方据此断链。
     */
    fun decodeHeader(buf: ByteArray, offset: Int = 0): Header {
        if (buf.size - offset < HEADER_SIZE) throw ProtocolException("帧头不完整")
        val magicHi = buf[offset].toInt() and 0xFF
        val magicLo = buf[offset + 1].toInt() and 0xFF
        val magic = (magicHi shl 8) or magicLo
        if (magic != MAGIC.toInt() and 0xFFFF) {
            throw ProtocolException("魔数不匹配: 0x%04X".format(magic))
        }
        val len = ((buf[offset + 5].toInt() and 0xFF) shl 24) or
            ((buf[offset + 6].toInt() and 0xFF) shl 16) or
            ((buf[offset + 7].toInt() and 0xFF) shl 8) or
            (buf[offset + 8].toInt() and 0xFF)
        if (len < 0 || len > MAX_PAYLOAD) {
            throw ProtocolException("负载长度非法: $len")
        }
        return Header(
            type = buf[offset + 2].toInt() and 0xFF,
            flags = buf[offset + 3].toInt() and 0xFF,
            stream = buf[offset + 4].toInt() and 0xFF,
            payloadLength = len
        )
    }
}