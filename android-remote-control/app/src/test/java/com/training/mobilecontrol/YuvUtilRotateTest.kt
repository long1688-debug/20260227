package com.training.mobilecontrol

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

/**
 * `YuvUtil.rotateNv21` 的回归测试。
 *
 * 为什么单独给旋转写测试：旋转以前**从没被启用过**（`analyze()` 没读
 * `imageInfo.rotationDegrees`），所以 `rotate90` 里色度区的行列算错也一直
 * 测不出来——`rotate90` 用**源宽 uvW** 去算旋转后的列号，而旋转后列宽是
 * **新宽 uvH**。方形图两者相等所以对；非方形图（1280x720 → uvW640/uvH360）
 * 算出的列落在 (280,639]，列宽却只有 360 → 数组越界。
 *
 * 真机上的表现会是「一开旋转就没帧」：`analyze()` 那层 catch 把越界吞掉，
 * 只剩一句「分析帧失败」，看起来像摄像头坏了。
 *
 * 所有用例都用**非方形**图，这是它们唯一能咬住那个 bug 的原因。
 */
class YuvUtilRotateTest {

    /** Y 填序号、色度对填 (V=100+p, U=150+p)，p 是色度对序号，方便反查来源 */
    private fun makeLabeled(w: Int, h: Int): ByteArray {
        val a = ByteArray(w * h * 3 / 2)
        for (i in 0 until w * h) a[i] = (i % 100).toByte()
        var i = w * h
        var p = 0
        while (i + 1 < a.size) {
            a[i] = (100 + p % 100).toByte()
            a[i + 1] = (150 + p % 100).toByte()
            i += 2
            p++
        }
        return a
    }

    @Test
    fun `rotate90 非方形不越界且尺寸正确`() {
        val src = makeLabeled(8, 4)
        val out = YuvUtil.rotateNv21(src, 8, 4, 90)
        assertEquals("旋转后宽高应互换", 4 * 8 * 3 / 2, out.size)
    }

    @Test
    fun `rotate90 4x2 旧实现会越界`() {
        // uvW=2 / uvH=1：旧的 (uvW-1-y) 让 x=1 写到索引 12，而数组只有 12 字节
        val src = makeLabeled(4, 2)
        val out = YuvUtil.rotateNv21(src, 4, 2, 90)
        assertEquals(2 * 4 * 3 / 2, out.size)
    }

    @Test
    fun `rotate90 的 Y 平面顺时针转 90 度`() {
        val w = 8
        val h = 4
        val src = makeLabeled(w, h)
        val out = YuvUtil.rotateNv21(src, w, h, 90)
        // 顺时针 90°：dst(row = x, col = h-1-y)，dst 宽 = h
        for (y in 0 until h) {
            for (x in 0 until w) {
                val expect = src[y * w + x]
                val got = out[x * h + (h - 1 - y)]
                assertEquals("Y[$x,$h-1-$y]", expect, got)
            }
        }
    }

    @Test
    fun `rotate90 的色度按新宽落位`() {
        val w = 8
        val h = 4
        val src = makeLabeled(w, h)
        val out = YuvUtil.rotateNv21(src, w, h, 90)
        val uvW = w / 2
        val uvH = h / 2
        val ySize = w * h
        // 新宽 = uvH（旧错把它写成 uvW）：新高 = uvW
        val dstUvW = uvH
        for (y in 0 until uvH) {
            for (x in 0 until uvW) {
                val s = ySize + (y * uvW + x) * 2
                val d = ySize + (x * dstUvW + (dstUvW - 1 - y)) * 2
                assertEquals("V 来源($x,$y)", src[s], out[d])
                assertEquals("U 来源($x,$y)", src[s + 1], out[d + 1])
            }
        }
    }

    @Test
    fun `rotate270 非方形不越界且反向正确`() {
        val w = 8
        val h = 4
        val src = makeLabeled(w, h)
        val out = YuvUtil.rotateNv21(src, w, h, 270)
        assertEquals(w * h * 3 / 2, out.size)
        // 逆时针 90°：dst(row = w-1-x, col = y)，dst 宽 = h
        for (y in 0 until h) {
            for (x in 0 until w) {
                assertEquals(src[y * w + x], out[(w - 1 - x) * h + y])
            }
        }
    }

    @Test
    fun `rotate180 非方形不越界且行列都翻转`() {
        val w = 8
        val h = 4
        val src = makeLabeled(w, h)
        val out = YuvUtil.rotateNv21(src, w, h, 180)
        assertEquals(w * h * 3 / 2, out.size)
        for (y in 0 until h) {
            for (x in 0 until w) {
                assertEquals(src[y * w + x], out[(h - 1 - y) * w + (w - 1 - x)])
            }
        }
    }

    @Test
    fun `0 度原样返回不复制`() {
        val src = makeLabeled(8, 4)
        assertSame(src, YuvUtil.rotateNv21(src, 8, 4, 0))
        assertArrayEquals(src, YuvUtil.rotateNv21(src, 8, 4, 360))
    }

    @Test
    fun `旋转两次 90 度等于转 180 度`() {
        val w = 8
        val h = 4
        val src = makeLabeled(w, h)
        val twice = YuvUtil.rotateNv21(YuvUtil.rotateNv21(src, w, h, 90), h, w, 90)
        val once180 = YuvUtil.rotateNv21(src, w, h, 180)
        assertArrayEquals("两次 90 应与一次 180 一致", once180, twice)
    }
}
