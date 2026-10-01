package com.training.mobilecontrol

import java.io.ByteArrayOutputStream

/**
 * 移动操控协议 I/O：增量帧解析（重写版 P1/P2）—— 与教师端 `mc_wire.rs` 严格对称。
 *
 * TCP 是字节流：一次 `read` 可能只拿到半个帧，也可能一次带好几个帧。
 * 不做边界处理就会**字节流错位**，之后每一帧都被判成「魔数不匹配」而断链，
 * 且极难复现。旧实现没有这层处理，是 P0 记录里"连接莫名断开"的一个来源。
 *
 * 纯逻辑，无 socket 依赖，可单元测试。
 */
class McFrameReader {

    /** 解析出来的一帧 */
    data class Frame(
        val type: Int,
        val flags: Int,
        val stream: Int,
        val payload: ByteArray
    ) {
        val isKeyFrame: Boolean
            get() = flags and McProtocol.Flags.KEY_FRAME != 0

        val hasParamSet: Boolean
            get() = flags and McProtocol.Flags.CONFIG != 0

        // ByteArray 的 equals 是引用比较，数据类需要显式声明内容比较
        override fun equals(other: Any?): Boolean {
            if (this === other) return true
            if (other !is Frame) return false
            return type == other.type && flags == other.flags &&
                stream == other.stream && payload.contentEquals(other.payload)
        }

        override fun hashCode(): Int {
            var r = type
            r = 31 * r + flags
            r = 31 * r + stream
            r = 31 * r + payload.contentHashCode()
            return r
        }
    }

    /** 待解析字节缓冲。用 ByteArrayOutputStream 累积，避免自己扩容 */
    private val buf = ByteArrayOutputStream(64 * 1024)

    /** 缓存上限：一个满帧 + 余量 */
    private val maxBuffered = McProtocol.HEADER_SIZE + McProtocol.MAX_PAYLOAD + 1024

    /** 缓冲区里尚未解析的字节数 */
    fun buffered(): Int = buf.size()

    /**
     * 追加收到的字节。
     * @param length 本次追加的长度
     * @param offset 在 data 中的起始偏移（TCP 分片时从中间某段接着塞）
     */
    fun push(data: ByteArray, length: Int = data.size, offset: Int = 0) {
        if (length <= 0) return
        buf.write(data, offset, length)
    }

    /**
     * 取出下一个完整帧；返回 null 表示数据还不够，等下次读。
     * @throws McProtocol.ProtocolException 魔数/长度非法——调用方必须据此断链
     */
    fun nextFrame(): Frame? {
        if (buf.size() < McProtocol.HEADER_SIZE) return null
        val head = buf.toByteArray()
        val header = McProtocol.decodeHeader(head, 0)   // 非法立即抛，不等数据

        val total = McProtocol.HEADER_SIZE + header.payloadLength
        if (buf.size() < total) return null

        val payload = head.copyOfRange(McProtocol.HEADER_SIZE, total)
        // 消费掉这一帧
        val rest = head.copyOfRange(total, head.size)
        buf.reset()
        if (rest.isNotEmpty()) buf.write(rest, 0, rest.size)

        return Frame(header.type, header.flags, header.stream, payload)
    }

    /** 批量取出当前能解析出的所有帧 */
    fun drain(): List<Frame> {
        val out = ArrayList<Frame>()
        while (true) {
            val f = nextFrame() ?: break
            out.add(f)
        }
        return out
    }

    /**
     * 缓冲区异常膨胀说明字节流已经错位，清空重来。
     * 返回 true 表示发生了清理。
     */
    fun resetIfOversized(): Boolean {
        if (buf.size() > maxBuffered) {
            buf.reset()
            return true
        }
        return false
    }

    /** 连接复用/重连时清空残留（不能带上一条连接的半个帧） */
    fun reset() {
        buf.reset()
    }
}