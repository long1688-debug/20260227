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
}
