package com.training.mobilecontrol

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** P1/P2：协议增量帧解析（与教师端 mc_wire.rs 的用例一一对应） */
class McFrameReaderTest {

    private fun frame(type: Int, flags: Int, stream: Int, payload: ByteArray): ByteArray =
        McProtocol.encode(type, flags, stream, payload)

    @Test
    fun 空输入时不产出帧() {
        val r = McFrameReader()
        assertNull(r.nextFrame())
        assertEquals(0, r.buffered())
    }

    @Test
    fun 单帧一次读完() {
        val r = McFrameReader()
        r.push(frame(McProtocol.Msg.MEDIA_FRAME, McProtocol.Flags.KEY_FRAME, McProtocol.Stream.UP_VIDEO, byteArrayOf(1, 2, 3)))
        val f = r.nextFrame()
        assertNotNull(f)
        assertEquals(McProtocol.Msg.MEDIA_FRAME, f!!.type)
        assertEquals(McProtocol.Flags.KEY_FRAME, f.flags)
        assertEquals(McProtocol.Stream.UP_VIDEO, f.stream)
        assertArrayEquals(byteArrayOf(1, 2, 3), f.payload)
        assertTrue(f.isKeyFrame)
        assertEquals(0, r.buffered())
    }

    @Test
    fun 帧被拆到多次读取里也能拼回来() {
        val full = frame(McProtocol.Msg.DESKTOP_FRAME, McProtocol.Flags.KEY_FRAME, McProtocol.Stream.DOWN_VIDEO, ByteArray(50) { 7 })
        val r = McFrameReader()
        r.push(full, 4)          // 半个起始码
        assertNull(r.nextFrame())
        assertEquals(4, r.buffered())
        r.push(full, 10, offset = 4)   // 再给 10 个字节（第 4~13）
        assertNull(r.nextFrame())
        r.push(full, full.size - 14, offset = 14)
        val f = r.nextFrame()
        assertNotNull(f)
        assertEquals(50, f!!.payload.size)
        assertTrue(f.isKeyFrame)
        assertEquals(0, r.buffered())
    }

    @Test
    fun 逐字节喂也能拼出完整帧() {
        val full = frame(McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL, ByteArray(0))
        val r = McFrameReader()
        for (i in full.indices) {
            r.push(full, 1, offset = i)
            val got = r.nextFrame()
            if (i < full.size - 1) {
                assertNull("第 $i 字节时不该产出帧", got)
            } else {
                assertNotNull(got)
            }
        }
    }

    @Test
    fun 一次读取含多帧要能全部取出() {
        val r = McFrameReader()
        val all = frame(McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL, byteArrayOf(9)) +
            frame(McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_VIDEO, byteArrayOf(1)) +
            frame(McProtocol.Msg.MEDIA_FRAME, McProtocol.Flags.KEY_FRAME, McProtocol.Stream.UP_VIDEO, byteArrayOf(2, 3))
        r.push(all)
        val frames = r.drain()
        assertEquals(3, frames.size)
        assertEquals(McProtocol.Msg.HEARTBEAT, frames[0].type)
        assertArrayEquals(byteArrayOf(1), frames[1].payload)
        assertTrue(frames[2].isKeyFrame)
        assertEquals(0, r.buffered())
    }

    @Test
    fun 多帧加上末尾半帧能正确处理() {
        val r = McFrameReader()
        val two = frame(McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL, byteArrayOf(9)) +
            frame(McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_VIDEO, byteArrayOf(1, 2, 3, 4))
        val tail = frame(McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_VIDEO, byteArrayOf(5))
        r.push(two + tail, two.size + 5)
        val frames = r.drain()
        assertEquals(2, frames.size)
        assertEquals(5, r.buffered())
    }

    @Test(expected = McProtocol.ProtocolException::class)
    fun 魔数错立刻报错而不是等数据() {
        val r = McFrameReader()
        val bad = frame(McProtocol.Msg.HEARTBEAT, 0, McProtocol.Stream.CONTROL, ByteArray(0))
        bad[0] = 0xFF.toByte()
        r.push(bad)
        r.nextFrame()
    }

    @Test(expected = McProtocol.ProtocolException::class)
    fun 头里的超长声明要立刻报错() {
        val r = McFrameReader()
        val bad = frame(McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_VIDEO, ByteArray(0))
        bad[5] = 0x7F
        r.push(bad)
        r.nextFrame()
    }

    @Test
    fun reset能清掉残留的半个帧() {
        val full = frame(McProtocol.Msg.MEDIA_FRAME, 0, McProtocol.Stream.UP_VIDEO, byteArrayOf(1, 2, 3))
        val r = McFrameReader()
        r.push(full, McProtocol.HEADER_SIZE)
        assertTrue(r.buffered() > 0)
        r.reset()
        assertEquals(0, r.buffered())
        assertNull(r.nextFrame())
    }

    @Test
    fun 缓冲区异常膨胀会复位() {
        val r = McFrameReader()
        assertTrue(!r.resetIfOversized())
        r.push(ByteArray(McProtocol.HEADER_SIZE + McProtocol.MAX_PAYLOAD + 4096))
        assertTrue(r.resetIfOversized())
        assertEquals(0, r.buffered())
    }

    @Test
    fun 参数集标志识别() {
        val r = McFrameReader()
        r.push(
            frame(
                McProtocol.Msg.DESKTOP_FRAME,
                McProtocol.Flags.KEY_FRAME or McProtocol.Flags.CONFIG,
                McProtocol.Stream.DOWN_VIDEO,
                byteArrayOf(0)
            )
        )
        val f = r.nextFrame()
        assertNotNull(f)
        assertTrue(f!!.isKeyFrame)
        assertTrue(f.hasParamSet)
    }

    @Test
    fun 大负载往返不丢数据() {
        val payload = ByteArray(300_000) { (it % 251).toByte() }
        val bytes = frame(McProtocol.Msg.DESKTOP_FRAME, McProtocol.Flags.KEY_FRAME, McProtocol.Stream.DOWN_VIDEO, payload)
        val third = bytes.size / 3
        val r = McFrameReader()
        r.push(bytes, third, offset = 0)
        r.push(bytes, third, offset = third)
        assertNull(r.nextFrame())
        r.push(bytes, bytes.size - third * 2, offset = third * 2)
        val f = r.nextFrame()
        assertNotNull(f)
        assertEquals(payload.size, f!!.payload.size)
        assertTrue("大负载内容必须逐字节一致", payload.contentEquals(f.payload))
    }
}