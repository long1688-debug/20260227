package com.training.mobilecontrol

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * 批注协议编解码单测
 *
 * 重点是**与教师端 `mc_annotation.rs` 逐字节对齐**。
 * 两端各写一份编解码，最容易出的错是字段顺序/字节序悄悄不一致——
 * 症状是「手机画了、教师端什么都不出」，且没有任何报错。
 * 所以这里把每个字段的字节偏移都钉住。
 */
class McAnnotationProtocolTest {

    private fun u8(b: ByteArray, off: Int) = b[off].toInt() and 0xFF
    private fun u16(b: ByteArray, off: Int) = (u8(b, off) or (u8(b, off + 1) shl 8)).toShort().toInt()
    private fun u32(b: ByteArray, off: Int): Int =
        (u8(b, off) or (u8(b, off + 1) shl 8) or (u8(b, off + 2) shl 16) or (u8(b, off + 3) shl 24))

    private fun f32(b: ByteArray, off: Int): Float =
        ByteBuffer.wrap(b, off, 4).order(ByteOrder.LITTLE_ENDIAN).float

    @Test
    fun 固定头字段偏移固定() {
        val op = McAnnotationProtocol.Op(
            seq = 0x11223344,
            strokeId = 7,
            op = McAnnotationProtocol.OP_BEGIN_STROKE,
            tool = McAnnotationProtocol.TOOL_PEN,
            color = 0x00FF80,
            width = 300,
            points = floatArrayOf(0.25f, 0.75f)
        )
        val b = McAnnotationProtocol.encode(op)

        assertEquals(McAnnotationProtocol.OP_BEGIN_STROKE, u8(b, 0))
        assertEquals(McAnnotationProtocol.TOOL_PEN, u8(b, 1))
        assertEquals(300, u16(b, 2))
        assertEquals(0x00FF80, u32(b, 4))
        assertEquals(0x11223344.toInt(), u32(b, 8))
        assertEquals(7, u32(b, 12))
        assertEquals(1, u16(b, 16))
        assertEquals(0.25f, f32(b, 18), 0.0001f)
        assertEquals(0.75f, f32(b, 22), 0.0001f)
        // 末尾是 2 字节文本长度（此处为 0）
        assertEquals(0, u16(b, 26))
        assertEquals(28, b.size)
    }

    @Test
    fun 总长度与字段数一致() {
        val op = McAnnotationProtocol.Op(
            seq = 1, strokeId = 1, op = McAnnotationProtocol.OP_SHAPE,
            tool = McAnnotationProtocol.TOOL_ARROW, color = 0x112233, width = 4,
            points = floatArrayOf(0.1f, 0.2f, 0.3f, 0.4f)
        )
        val b = McAnnotationProtocol.encode(op)
        assertEquals(2, u16(b, 16))
        assertEquals(McAnnotationProtocol.HEADER_SIZE + 2 * 8 + 2, b.size)
    }

    @Test
    fun 中文文本按UTF8字节计长() {
        val text = "重点"
        val op = McAnnotationProtocol.Op(
            seq = 1, strokeId = 1, op = McAnnotationProtocol.OP_TEXT,
            tool = McAnnotationProtocol.TOOL_TEXT, color = 0xFF0000, width = 32,
            points = floatArrayOf(0.5f, 0.5f), text = text
        )
        val b = McAnnotationProtocol.encode(op)
        val tb = text.toByteArray(Charsets.UTF_8)
        assertEquals(tb.size, u16(b, 26))
        assertEquals(McAnnotationProtocol.HEADER_SIZE + 8 + 2 + tb.size, b.size)
        assertArrayEquals(tb, b.copyOfRange(28, b.size))
    }

    @Test
    fun 坐标夹在0到1之间() {
        val op = McAnnotationProtocol.Op(
            seq = 1, strokeId = 1, op = McAnnotationProtocol.OP_ERASE,
            tool = McAnnotationProtocol.TOOL_ERASER, color = 0, width = 4,
            points = floatArrayOf(-3f, Float.NaN, 5f, 0.5f)
        )
        val b = McAnnotationProtocol.encode(op)
        // Kotlin 的 assertEquals(Float, Float, Float) 不带消息参数，
        // 带消息的那个重载会把 delta 当成 String，所以这里分开断言
        assertEquals(0f, f32(b, 18), 0.0001f)
        assertEquals(0f, f32(b, 22), 0.0001f)   // NaN → 0
        assertEquals(1f, f32(b, 26), 0.0001f)   // 超界 → 1
        assertEquals(0.5f, f32(b, 30), 0.0001f) // 正常值不受影响
    }

    @Test
    fun 超长文本被截断而不是溢出() {
        val op = McAnnotationProtocol.Op(
            seq = 1, strokeId = 1, op = McAnnotationProtocol.OP_TEXT,
            tool = McAnnotationProtocol.TOOL_TEXT, color = 0, width = 32,
            points = floatArrayOf(0.5f, 0.5f), text = "字".repeat(9000)
        )
        val b = McAnnotationProtocol.encode(op)
        assertTrue("超长文本应被截断", u16(b, 26) <= McAnnotationProtocol.MAX_TEXT)
        assertEquals(
            McAnnotationProtocol.HEADER_SIZE + 8 + 2 + McAnnotationProtocol.MAX_TEXT,
            b.size
        )
    }
}
