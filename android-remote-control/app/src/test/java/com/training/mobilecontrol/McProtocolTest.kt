package com.training.mobilecontrol

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** P1：协议编解码 + 发送队列 + 会话状态机的单元测试 */
class McProtocolTest {

    private fun header(type: Int, flags: Int, stream: Int, payload: ByteArray): ByteArray {
        return McProtocol.encode(type, flags, stream, payload)
    }

    @Test
    fun 帧编解码往返一致() {
        val payload = byteArrayOf(1, 2, 3, 4, 5)
        val buf = header(McProtocol.Msg.MEDIA_FRAME, McProtocol.Flags.KEY_FRAME, McProtocol.Stream.UP_VIDEO, payload)
        assertEquals(McProtocol.HEADER_SIZE + payload.size, buf.size)
        val h = McProtocol.decodeHeader(buf)
        assertEquals(McProtocol.Msg.MEDIA_FRAME, h.type)
        assertEquals(McProtocol.Flags.KEY_FRAME, h.flags)
        assertEquals(McProtocol.Stream.UP_VIDEO, h.stream)
        assertEquals(payload.size, h.payloadLength)
        for (i in payload.indices) {
            assertEquals(payload[i], buf[McProtocol.HEADER_SIZE + i])
        }
    }

    @Test
    fun 空负载也能编解码() {
        val buf = header(McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL, ByteArray(0))
        assertEquals(McProtocol.HEADER_SIZE, buf.size)
        val h = McProtocol.decodeHeader(buf)
        assertEquals(0, h.payloadLength)
        assertEquals(McProtocol.Msg.HEARTBEAT, h.type)
    }

    @Test(expected = McProtocol.ProtocolException::class)
    fun 魔数错误要能报出来() {
        val buf = header(McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL, ByteArray(0))
        buf[0] = 0x00
        McProtocol.decodeHeader(buf)
    }

    @Test(expected = McProtocol.ProtocolException::class)
    fun 头不完整要能报出来() {
        // 不足一个帧头（9 字节）
        McProtocol.decodeHeader(ByteArray(4))
    }

    @Test(expected = McProtocol.ProtocolException::class)
    fun 超长负载要拒掉() {
        val buf = header(McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_VIDEO, ByteArray(0))
        buf[5] = 0x7F // 长度是 4 字节大端，改最高字节 → 远超 MAX_PAYLOAD
        McProtocol.decodeHeader(buf)
    }

    @Test
    fun 已知消息类型校验() {
        assertTrue(McProtocol.isKnownMessage(McProtocol.Msg.CLIENT_HELLO))
        assertTrue(McProtocol.isKnownMessage(McProtocol.Msg.START_PULL))
        assertTrue(McProtocol.isKnownMessage(McProtocol.Msg.ANNOTATION_OP))
        assertFalse(McProtocol.isKnownMessage(0xFE))
    }
}

class McSendQueueTest {

    private fun item(key: Boolean, size: Int = 8) = McSendQueue.Item(
        type = McProtocol.Msg.MEDIA_FRAME,
        flags = if (key) McProtocol.Flags.KEY_FRAME else 0,
        stream = McProtocol.Stream.UP_VIDEO,
        payload = ByteArray(size),
        isKeyFrame = key
    )

    @Test
    fun 正常投递与取出() {
        val q = McSendQueue(capacity = 8)
        assertEquals(McSendQueue.OfferResult.ACCEPTED, q.offer(item(false)))
        assertEquals(McSendQueue.OfferResult.ACCEPTED, q.offer(item(true)))
        assertEquals(2, q.backlog())
        val batch = q.pollBatch(8)
        assertEquals(2, batch.size)
        assertEquals(0, q.backlog())
    }

    @Test
    fun 投递永不阻塞_队列满时丢旧帧保关键帧() {
        val q = McSendQueue(capacity = 8, keyFrameReserve = 4)
        // 先塞满，且塞的都是非关键帧
        repeat(8) { q.offer(item(false)) }
        assertEquals(8, q.backlog())

        // 再来一个关键帧：应该挤掉旧的非关键帧而不是被拒
        val r = q.offer(item(true))
        assertEquals(McSendQueue.OfferResult.ACCEPTED_AFTER_DROP, r)
        assertTrue(q.backlog() <= 8)
        assertTrue("旧帧应被丢弃", q.stats()["droppedOld"]!! > 0)

        // 关键帧必须在队列里
        val batch = q.pollBatch(16)
        assertTrue("关键帧不能被丢掉", batch.any { it.isKeyFrame })
    }

    @Test
    fun 大量关键帧时最终会拒收而不是无限膨胀() {
        val q = McSendQueue(capacity = 8, keyFrameReserve = 4)
        var accepted = 0
        var rejected = 0
        repeat(64) {
            when (q.offer(item(true))) {
                McSendQueue.OfferResult.REJECTED -> rejected++
                else -> accepted++
            }
        }
        assertTrue("队列必须有界", q.backlog() <= 8)
        assertTrue("应该有拒收记录", rejected > 0 || q.stats()["droppedOld"]!! > 0)
        assertTrue(accepted > 0)
    }

    @Test
    fun 关闭后拒收() {
        val q = McSendQueue(capacity = 4)
        q.close()
        assertTrue(q.isClosed())
        assertEquals(McSendQueue.OfferResult.REJECTED, q.offer(item(true)))
    }

    @Test
    fun 看门狗_没成功发过不算卡死() {
        val q = McSendQueue(capacity = 4)
        assertFalse(q.isStalled(1000, nowMs = 10_000))
    }

    @Test
    fun 看门狗_超过阈值未成功写入要报卡死() {
        val q = McSendQueue(capacity = 4)
        q.offer(item(false))
        q.onSent(1)                       // 成功写入过，lastSentAt = now
        val t0 = System.currentTimeMillis()
        assertFalse(q.isStalled(3000, t0 + 1000))
        assertTrue("超过阈值必须判定卡死", q.isStalled(3000, t0 + 5000))
    }

    @Test
    fun 统计字段齐全() {
        val q = McSendQueue(capacity = 8)
        q.offer(item(false))
        q.pollBatch(1)
        q.onSent(1)
        val s = q.stats()
        for (k in listOf("offered", "sent", "droppedOld", "rejected", "backlog")) {
            if (!s.containsKey(k)) fail("缺少统计字段 $k")
        }
        assertEquals(1L, s["offered"])
        assertEquals(1L, s["sent"])
    }
}

class McSessionStateTest {

    @Test
    fun 完整流程_idle到streaming再回connected() {
        val s = McSessionState()
        assertEquals(McSessionState.State.IDLE, s.state())

        s.onConnected()
        assertEquals(McSessionState.State.CONNECTED, s.state())

        s.onStartPull(McSessionState.Kind.SCREEN)
        assertEquals(McSessionState.State.PULLING, s.state())
        assertEquals(McSessionState.Kind.SCREEN, s.currentKind)

        s.onStreamingStarted()
        assertTrue(s.isStreaming())

        s.onStopPull()
        assertEquals(McSessionState.State.STOPPING, s.state())

        s.onStopAckSent()
        assertTrue(s.stopAckSent())

        s.onStopped()
        assertEquals(McSessionState.State.CONNECTED, s.state())
        assertEquals(null, s.currentKind)
    }

    @Test
    fun 推流期间不显示教师桌面() {
        val s = McSessionState()
        s.onConnected()
        assertTrue("控制模式应显示教师桌面", s.shouldShowTeacherDesktop())

        s.onStartPull(McSessionState.Kind.CAMERA)
        assertFalse("推流中不能显示教师桌面", s.shouldShowTeacherDesktop())
        s.onStreamingStarted()
        assertFalse(s.shouldShowTeacherDesktop())

        s.onStopPull()
        s.onStopped()
        assertTrue("停止后应恢复教师桌面", s.shouldShowTeacherDesktop())
    }

    @Test
    fun 断开连接归零() {
        val s = McSessionState()
        s.onConnected()
        s.onStartPull(McSessionState.Kind.CAMERA)
        s.onStreamingStarted()
        s.onDisconnected()
        assertEquals(McSessionState.State.IDLE, s.state())
        assertEquals(null, s.currentKind)
        assertTrue(s.shouldShowTeacherDesktop())
    }

    @Test
    fun 状态迁移回调会被触发() {
        val s = McSessionState()
        val seen = mutableListOf<McSessionState.State>()
        s.listener = McSessionState.Listener { _, to, _ -> seen.add(to) }
        s.onConnected()
        s.onStartPull(McSessionState.Kind.SCREEN)
        s.onStreamingStarted()
        assertEquals(
            listOf(
                McSessionState.State.CONNECTED,
                McSessionState.State.PULLING,
                McSessionState.State.STREAMING
            ),
            seen
        )
    }
}