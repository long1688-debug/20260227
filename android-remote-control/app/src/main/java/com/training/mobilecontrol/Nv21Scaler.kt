package com.training.mobilecontrol

/**
 * NV21 帧缩放（Y 平面双线性 + UV 平面 2x2 块取值）。
 *
 * 抽成独立对象的原因：这函数里最容易写错的就是**色度步长**，而且一错就只在
 * 真机上表现（缩放路径只在「原始分辨率超过封顶」时才走）。私有方法没法在
 * JVM 单测里覆盖，所以单独提出来，用测试钉死索引不越界。
 *
 * 手机竖屏原生分辨率（如 1440×3200）远超硬编上限，编码前必须先压到封顶尺寸，
 * 缩放是必经路径，不是优化项。
 */
object Nv21Scaler {

    /**
     * NV21 → NV12：把色度区的 (V,U) 两两对调成 (U,V)。**原地修改。**
     *
     * 为什么必须做：MediaCodec 用 `COLOR_FormatYUV420Flexible` 声明时，
     * 真机（高通/联发科）实际按 NV12 消费输入缓冲——U 在前。我们从
     * `YuvUtil.toNv21` 拿到的是 V 在前，直接喂进去就是把 V 当成 Cb、
     * U 当成 Cr，编码进码流的色度整体对调，教师端表现为**红蓝互换**
     * （真实是蓝的卡片显示成红的，绿/橙却正常）。
     *
     * 这类"干净的红蓝互换"和"标错矩阵导致的整体偏色"是两回事：
     * 后者靠声明 BT.601 解决，前者只能靠这里对调色度对。
     *
     * 调用方必须**独占**这份数据（本帧专用、不会被别处复用），
     * 否则会把上游还没用完的数据改坏。
     */
    fun swapChromaToNv12(buf: ByteArray) {
        // Y 占 buf 的 2/3（w*h*3/2 里 Y = w*h）
        val ySize = buf.size * 2 / 3
        if (ySize <= 0) return
        // 色度区取成偶数长度，避免读到半个色度对
        val uvEnd = ySize + (buf.size - ySize) / 2 * 2
        var i = ySize
        while (i + 1 < uvEnd) {
            val t = buf[i]
            buf[i] = buf[i + 1]
            buf[i + 1] = t
            i += 2
        }
    }

    /**
     * 把 [sw]x[sh] 的 NV21 缩放到 [dw]x[dh]。尺寸非法或源数据不足时返回 null。
     *
     * NV21 布局：Y 平面 `sw*sh` 字节，随后是交错的 V,U 色度对，
     * 色度每行 `sw/2` 个对、共 `sh/2` 行，合计 `sw*sh/2` 字节。
     * 所以第 (sy, sx) 个色度对的偏移是 `sw*sh + (sy*(sw/2) + sx)*2`——
     * 用 `sw` 当步长会读到数组外（真机联调踩过：每帧抛越界，出帧恒 0）。
     */
    fun scale(src: ByteArray, sw: Int, sh: Int, dw: Int, dh: Int): ByteArray? {
        if (sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0) return null
        if (src.size < sw * sh * 3 / 2) return null
        val dst = ByteArray(dw * dh * 3 / 2)
        val ySize = sw * sh

        // Y 平面：逐点双线性
        val fx = sw.toFloat() / dw
        val fy = sh.toFloat() / dh
        for (y in 0 until dh) {
            val sy = ((y + 0.5f) * fy - 0.5f).toInt().coerceIn(0, sh - 1)
            val sy1 = (sy + 1).coerceAtMost(sh - 1)
            val wy = (y + 0.5f) * fy - 0.5f - sy
            val rowOut = y * dw
            val row0 = sy * sw
            val row1 = sy1 * sw
            for (x in 0 until dw) {
                val sx = ((x + 0.5f) * fx - 0.5f).toInt().coerceIn(0, sw - 1)
                val sx1 = (sx + 1).coerceAtMost(sw - 1)
                val wx = (x + 0.5f) * fx - 0.5f - sx
                val p00 = src[row0 + sx].toInt() and 0xFF
                val p01 = src[row0 + sx1].toInt() and 0xFF
                val p10 = src[row1 + sx].toInt() and 0xFF
                val p11 = src[row1 + sx1].toInt() and 0xFF
                val top = p00 + (p01 - p00) * wx
                val bot = p10 + (p11 - p10) * wx
                dst[rowOut + x] = (top + (bot - top) * wy).toInt().coerceIn(0, 255).toByte()
            }
        }

        // UV 平面：按 2x2 块处理，取块内对应色度对即可
        val cw = dw / 2
        val chh = dh / 2
        val scw = sw / 2
        val sch = sh / 2
        val dstY = dw * dh
        if (cw <= 0 || chh <= 0 || scw <= 0 || sch <= 0) return dst
        for (y in 0 until chh) {
            val sy = (y * sch / chh).coerceIn(0, sch - 1)
            for (x in 0 until cw) {
                val sx = (x * scw / cw).coerceIn(0, scw - 1)
                // 色度步长 = scw（每行 sw/2 个色度对），不是 sw
                val p = ySize + (sy * scw + sx) * 2
                val u = src[p].toInt() and 0xFF
                val v = src[p + 1].toInt() and 0xFF
                val o = dstY + (y * cw + x) * 2
                dst[o] = u.toByte()
                dst[o + 1] = v.toByte()
            }
        }
        return dst
    }
}
