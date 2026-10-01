package com.training.mobilecontrol

/**
 * Annex-B 位流处理（重写版 P2 下行解码用）—— 纯逻辑，无 Android 依赖，可单元测试。
 *
 * 教师端下行发的是 **Annex-B**（带 `00 00 00 01` 起始码的字节流，由 GStreamer
 * `h264parse` 保证 SPS/PPS 内联）。但 Android `MediaCodec` 解码器的 `csd-0`
 * 要的是 **AVCC**（4 字节大端长度前缀），而且各厂商对输入缓冲是否接受
 * Annex-B 的处理并不一致——历史上「收到帧却一帧都解不出」就是这么来的。
 *
 * 所以统一做法：**收到 Annex-B 先切成 NALU，再重新拼成 AVCC 喂解码器**，
 * 同时把 SPS/PPS 单独取出做 csd-0。这样与设备差异解耦。
 */
object McAnnexB {

    /** NAL 类型 */
    object NalType {
        const val SLICE_NON_IDR = 1
        const val SLICE_IDR = 5
        const val SPS = 7
        const val PPS = 8
        const val AUD = 9
    }

    /** 解析出的访问单元信息 */
    data class Parsed(
        /** 全部 NALU（含起始码之外的数据） */
        val nals: List<ByteArray>,
        val sps: ByteArray?,
        val pps: ByteArray?
    ) {
        val hasIdr: Boolean
            get() = nals.any { it.isNotEmpty() && (it[0].toInt() and 0x1f) == NalType.SLICE_IDR }

        val hasSps: Boolean get() = sps != null
        val hasPps: Boolean get() = pps != null

        /** 完整参数集（没有则返回 null） */
        val paramSets: ByteArray?
            get() = if (sps != null && pps != null) sps + pps!! else null
    }

    /** 是否是 NAL 起始码（3 字节或 4 字节） */
    private fun startCodeLen(b: ByteArray, i: Int): Int {
        if (i + 3 < b.size && b[i] == 0.toByte() && b[i + 1] == 0.toByte() &&
            b[i + 2] == 1.toByte()
        ) return 3
        if (i + 4 < b.size && b[i] == 0.toByte() && b[i + 1] == 0.toByte() &&
            b[i + 2] == 0.toByte() && b[i + 3] == 1.toByte()
        ) return 4
        return 0
    }

    /** 把 Annex-B 访问单元切成 NALU 列表（不含起始码） */
    fun split(annexb: ByteArray): List<ByteArray> {
        val out = ArrayList<ByteArray>()
        var i = 0
        var nalStart = -1
        while (i < annexb.size) {
            val sc = startCodeLen(annexb, i)
            if (sc > 0) {
                if (nalStart >= 0 && i > nalStart) {
                    out.add(annexb.copyOfRange(nalStart, i))
                }
                nalStart = i + sc
                i += sc
                continue
            }
            i++
        }
        if (nalStart >= 0 && nalStart < annexb.size) {
            out.add(annexb.copyOfRange(nalStart, annexb.size))
        }
        return out
    }

    /** 解析：切 NALU 并挑出 SPS/PPS */
    fun parse(annexb: ByteArray): Parsed {
        val nals = split(annexb)
        var sps: ByteArray? = null
        var pps: ByteArray? = null
        for (n in nals) {
            if (n.isEmpty()) continue
            when (n[0].toInt() and 0x1f) {
                NalType.SPS -> if (sps == null) sps = n
                NalType.PPS -> if (pps == null) pps = n
            }
        }
        return Parsed(nals, sps, pps)
    }

    /**
     * Annex-B → AVCC（4 字节大端长度前缀）。
     * 这是喂 MediaCodec 解码器输入缓冲的标准形态。
     */
    fun toAvcc(annexb: ByteArray): ByteArray {
        val nals = split(annexb)
        var total = 0
        for (n in nals) total += 4 + n.size
        val out = ByteArray(total)
        var off = 0
        for (n in nals) {
            val len = n.size
            out[off] = ((len shr 24) and 0xFF).toByte()
            out[off + 1] = ((len shr 16) and 0xFF).toByte()
            out[off + 2] = ((len shr 8) and 0xFF).toByte()
            out[off + 3] = (len and 0xFF).toByte()
            System.arraycopy(n, 0, out, off + 4, len)
            off += 4 + len
        }
        return out
    }

    /** 该访问单元是否含 IDR（可作为解码起点） */
    fun containsIdr(annexb: ByteArray): Boolean = parse(annexb).hasIdr
}