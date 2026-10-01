package com.training.mobilecontrol

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** P2：Annex-B 位流处理（教师端下行解码的输入侧） */
class McAnnexBTest {

    private fun startCode3() = byteArrayOf(0, 0, 1)
    private fun startCode4() = byteArrayOf(0, 0, 0, 1)

    private fun nal(type: Int, body: ByteArray): ByteArray {
        val out = ByteArray(1 + body.size)
        out[0] = type.toByte()
        System.arraycopy(body, 0, out, 1, body.size)
        return out
    }

    private fun concat(vararg parts: ByteArray): ByteArray {
        var total = 0
        for (p in parts) total += p.size
        val out = ByteArray(total)
        var off = 0
        for (p in parts) {
            System.arraycopy(p, 0, out, off, p.size)
            off += p.size
        }
        return out
    }

    private val sps = nal(McAnnexB.NalType.SPS, byteArrayOf(0x42, 0xc0.toByte(), 0x1f, 0x11))
    private val pps = nal(McAnnexB.NalType.PPS, byteArrayOf(0xce.toByte(), 0x06, 0xe2.toByte()))
    private val slice = nal(McAnnexB.NalType.SLICE_NON_IDR, byteArrayOf(0x9a.toByte(), 0x01, 0x02))
    private val idr = nal(McAnnexB.NalType.SLICE_IDR, byteArrayOf(0x88.toByte(), 0x84.toByte()))

    @Test
    fun 四字节起始码能正确切分() {
        val au = concat(startCode4(), sps, startCode4(), pps, startCode4(), idr)
        val nals = McAnnexB.split(au)
        assertEquals(3, nals.size)
        assertArrayEquals(sps, nals[0])
        assertArrayEquals(pps, nals[1])
        assertArrayEquals(idr, nals[2])
    }

    @Test
    fun 三字节起始码能正确切分() {
        val au = concat(startCode3(), sps, startCode3(), slice)
        val nals = McAnnexB.split(au)
        assertEquals(2, nals.size)
        assertArrayEquals(sps, nals[0])
        assertArrayEquals(slice, nals[1])
    }

    @Test
    fun 三四字节起始码混用也能切分() {
        // GStreamer 实际输出里两种起始码是混着的
        val au = concat(startCode4(), sps, startCode3(), pps, startCode4(), slice)
        val nals = McAnnexB.split(au)
        assertEquals(3, nals.size)
        assertArrayEquals(sps, nals[0])
        assertArrayEquals(pps, nals[1])
        assertArrayEquals(slice, nals[2])
    }

    @Test
    fun 解析能挑出SPS和PPS() {
        val au = concat(startCode4(), sps, startCode4(), pps, startCode4(), idr)
        val p = McAnnexB.parse(au)
        assertNotNull(p.sps)
        assertNotNull(p.pps)
        assertArrayEquals(sps, p.sps)
        assertArrayEquals(pps, p.pps)
        assertTrue(p.hasSps)
        assertTrue(p.hasPps)
        assertTrue(p.hasIdr)
        assertArrayEquals(concat(sps, pps), p.paramSets)
    }

    @Test
    fun 没有参数集时paramSets为null() {
        val au = concat(startCode4(), slice)
        val p = McAnnexB.parse(au)
        assertNull(p.sps)
        assertNull(p.pps)
        assertNull(p.paramSets)
        assertFalse(p.hasIdr)
    }

    @Test
    fun AUD帧不该被当成参数集() {
        // GStreamer 每个访问单元前常带 AUD(type 9)
        val aud = nal(McAnnexB.NalType.AUD, byteArrayOf(0x10))
        val au = concat(startCode4(), aud, startCode4(), sps, startCode4(), pps, startCode4(), idr)
        val p = McAnnexB.parse(au)
        assertNotNull(p.sps)
        assertNotNull(p.pps)
        assertEquals(4, p.nals.size)
    }

    @Test
    fun 识别IDR() {
        assertTrue(McAnnexB.containsIdr(concat(startCode4(), idr)))
        assertFalse(McAnnexB.containsIdr(concat(startCode4(), slice)))
    }

    @Test
    fun AVCC转换加上4字节大端长度前缀() {
        val au = concat(startCode4(), sps, startCode4(), pps)
        val avcc = McAnnexB.toAvcc(au)
        // 每个 NAL 4 字节长度 + 数据
        assertEquals(sps.size + pps.size + 8, avcc.size)
        val len0 = ((avcc[0].toInt() and 0xFF) shl 24) or ((avcc[1].toInt() and 0xFF) shl 16) or
            ((avcc[2].toInt() and 0xFF) shl 8) or (avcc[3].toInt() and 0xFF)
        assertEquals(sps.size, len0)
        assertArrayEquals(sps, avcc.copyOfRange(4, 4 + sps.size))
        val off = 4 + sps.size
        val len1 = ((avcc[off].toInt() and 0xFF) shl 24) or ((avcc[off + 1].toInt() and 0xFF) shl 16) or
            ((avcc[off + 2].toInt() and 0xFF) shl 8) or (avcc[off + 3].toInt() and 0xFF)
        assertEquals(pps.size, len1)
        assertArrayEquals(pps, avcc.copyOfRange(off + 4, off + 4 + pps.size))
    }

    @Test
    fun 空数据不崩() {
        assertEquals(0, McAnnexB.split(ByteArray(0)).size)
        assertEquals(0, McAnnexB.toAvcc(ByteArray(0)).size)
        assertFalse(McAnnexB.containsIdr(ByteArray(0)))
    }

    @Test
    fun 只有起始码没有内容也不能崩() {
        val only = startCode4()
        assertEquals(0, McAnnexB.split(only).size)
    }
}