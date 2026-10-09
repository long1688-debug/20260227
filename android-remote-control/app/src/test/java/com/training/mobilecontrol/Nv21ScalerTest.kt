package com.training.mobilecontrol

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * NV21 缩放的回归测试。
 *
 * 真机联调踩过的坑：色度平面步长写成 `sw` 而不是 `sw/2`，导致每帧越界读，
 * 表现是「摄像输入一直涨、编码器出帧恒 0、心跳里编码器快照还是空的」——
 * 这类 bug 只在「原始分辨率 > 封顶分辨率」时才触发，只在真机上看到，
 * 所以必须用单测钉死。
 */
class Nv21ScalerTest {

    /** 造一张 NV21 帧：Y 全填 [y]，V 全填 [v]，U 全填 [u] */
    private fun makeNv21(w: Int, h: Int, y: Int, v: Int, u: Int): ByteArray {
        val src = ByteArray(w * h * 3 / 2)
        val ySize = w * h
        java.util.Arrays.fill(src, 0, ySize, y.toByte())
        var i = ySize
        while (i < src.size) {
            src[i] = v.toByte()
            src[i + 1] = u.toByte()
            i += 2
        }
        return src
    }

    @Test
    fun `1440x3200 缩到 864x1920 不越界且尺寸正确`() {
        // 真机分辨率 → 编码封顶尺寸。修复前这里必然抛 ArrayIndexOutOfBounds
        val src = makeNv21(1440, 3200, 100, 128, 128)
        val out = Nv21Scaler.scale(src, 1440, 3200, 864, 1920)
        assertEquals(864 * 1920 * 3 / 2, out?.size)
    }

    @Test
    fun `缩放保持色度不越界且不改变色值`() {
        val src = makeNv21(1440, 3200, 100, 200, 50)
        val out = Nv21Scaler.scale(src, 1440, 3200, 864, 1920)!!
        val dstY = 864 * 1920
        // UV 区只有 dstY/2 字节 = dstY/4 个 (V,U) 对，索引必须落在这个范围内
        val uvPairs = dstY / 4
        for (idx in listOf(0, 100, 5000, uvPairs / 2, uvPairs - 1)) {
            val p = dstY + idx * 2
            assertEquals(200, out[p].toInt() and 0xFF)
            assertEquals(50, out[p + 1].toInt() and 0xFF)
        }
    }

    @Test
    fun `纯色 Y 平面缩放后仍是原值`() {
        val src = makeNv21(640, 480, 77, 128, 128)
        val out = Nv21Scaler.scale(src, 640, 480, 320, 240)!!
        for (i in 0 until 320 * 240 step 37) {
            assertEquals(77, out[i].toInt() and 0xFF)
        }
    }

    @Test
    fun `放大同样不越界`() {
        // 缩小会越界，放大则要保证 UV 的 y 方向不会读出 sh/2 行
        val src = makeNv21(720, 480, 30, 60, 90)
        val out = Nv21Scaler.scale(src, 720, 480, 1440, 960)
        assertEquals(1440 * 960 * 3 / 2, out?.size)
    }

    @Test
    fun `参数非法返回 null`() {
        assertNull(Nv21Scaler.scale(ByteArray(10), 0, 10, 5, 5))
        assertNull(Nv21Scaler.scale(ByteArray(10), 10, 10, 0, 5))
        // 源数据不足（少于 w*h*3/2）
        assertNull(Nv21Scaler.scale(ByteArray(100), 64, 64, 32, 32))
    }

    @Test
    fun `同尺寸缩放等价于原样复制`() {
        val src = makeNv21(64, 64, 12, 34, 56)
        val out = Nv21Scaler.scale(src, 64, 64, 64, 64)
        assertArrayEquals(src, out)
    }

    // ── 色度对调（NV21 → NV12）────────────────────────────────────────

    /** Y 填 [y]，色度区按 index 填（便于验证只动了色度区） */
    private fun makeMarked(w: Int, h: Int, y: Int): ByteArray {
        val a = ByteArray(w * h * 3 / 2)
        java.util.Arrays.fill(a, 0, w * h, y.toByte())
        for (i in w * h until a.size) a[i] = (i % 251).toByte()
        return a
    }

    @Test
    fun `对调只改色度区 Y 平面原封不动`() {
        val a = makeMarked(64, 64, 77)
        val yClone = a.copyOfRange(0, 64 * 64)
        Nv21Scaler.swapChromaToNv12(a)
        for (i in yClone.indices) {
            assertEquals("Y[$i] 被改了", yClone[i], a[i])
        }
        // 色度区首对必须被对调
        val p = 64 * 64
        assertEquals((p % 251).toByte(), a[p + 1])
        assertEquals(((p + 1) % 251).toByte(), a[p])
    }

    @Test
    fun `对调两次回到原样`() {
        val orig = makeMarked(64, 64, 5)
        val copy = orig.copyOf()
        Nv21Scaler.swapChromaToNv12(copy)
        Nv21Scaler.swapChromaToNv12(copy)
        assertArrayEquals(orig, copy)
    }

    @Test
    fun `对调后的色度顺序是 NV12 的 U 在前`() {
        // 造一张纯红图：NV21 下色度对是 (V=255, U=128)
        // 对调后必须变成 NV12 的 (U=128, V=255)，编码器才不会再把红当蓝
        val w = 32
        val h = 32
        val nv21 = ByteArray(w * h * 3 / 2)
        java.util.Arrays.fill(nv21, 0, w * h, 0x51)
        var i = w * h
        while (i < nv21.size) {
            nv21[i] = 0xFF.toByte()     // V
            nv21[i + 1] = 0x80.toByte() // U
            i += 2
        }
        Nv21Scaler.swapChromaToNv12(nv21)
        val p = w * h
        assertEquals("NV12 的第一个色度字节应是 U=128", 0x80, nv21[p].toInt() and 0xFF)
        assertEquals("NV12 的第二个色度字节应是 V=255", 0xFF, nv21[p + 1].toInt() and 0xFF)
    }

    @Test
    fun `奇数长度色度区不越界`() {
        // 构造一个长度不是 3/2 倍数的数组，验证不会抛异常
        val odd = ByteArray(101)
        Nv21Scaler.swapChromaToNv12(odd)
        assertEquals(101, odd.size)
    }
}
