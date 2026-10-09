package com.training.mobilecontrol

import android.graphics.ImageFormat
import android.graphics.Rect
import android.media.Image
import android.util.Log
import androidx.camera.core.ImageProxy
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer

/**
 * YUV_420_888 → NV21 转换与 NV21 旋转（扫码 / 摄像头推流共用）。
 */
object YuvUtil {
    private const val TAG = "YuvUtil"

    /** 将 ImageProxy(YUV_420_888) 转成 NV21（Y 平面 + VU 交错），失败返回 null */
    fun toNv21(image: ImageProxy): ByteArray? {
        return try {
            val w = image.width
            val h = image.height
            if (w <= 0 || h <= 0 || image.planes.size < 3) return null

            val yPlane = image.planes[0]
            val uPlane = image.planes[1]
            val vPlane = image.planes[2]
            val out = ByteArray(w * h * 3 / 2)

            // ---- Y 平面 ----
            val yBuf = yPlane.buffer
            val yRowStride = yPlane.rowStride
            val yPixelStride = yPlane.pixelStride
            val ySize = w * h
            if (yPixelStride == 1 && yRowStride == w) {
                yBuf.position(0)
                yBuf.get(out, 0, ySize)
            } else {
                var dst = 0
                for (row in 0 until h) {
                    val base = row * yRowStride
                    if (yPixelStride == 1) {
                        yBuf.position(base)
                        yBuf.get(out, dst, w)
                        dst += w
                    } else {
                        for (col in 0 until w) {
                            out[dst++] = yBuf.get(base + col * yPixelStride)
                        }
                    }
                }
            }

            // ---- VU 平面（NV21 顺序） ----
            val uBuf = uPlane.buffer
            val vBuf = vPlane.buffer
            val uRowStride = uPlane.rowStride
            val uPixelStride = uPlane.pixelStride
            val vRowStride = vPlane.rowStride
            val vPixelStride = vPlane.pixelStride
            var pos = ySize
            val uvHeight = h / 2
            val uvWidth = w / 2
            for (row in 0 until uvHeight) {
                val uRowBase = row * uRowStride
                val vRowBase = row * vRowStride
                var uIdx = 0
                var vIdx = 0
                for (col in 0 until uvWidth) {
                    out[pos++] = vBuf.get(vRowBase + vIdx)
                    out[pos++] = uBuf.get(uRowBase + uIdx)
                    uIdx += uPixelStride
                    vIdx += vPixelStride
                }
            }
            out
        } catch (e: Exception) {
            Log.w(TAG, "toNv21 失败: ${e.message}")
            null
        }
    }

    /** NV21 旋转（顺时针 90 / 180 / 270），返回旋转后的新数组 */
    fun rotateNv21(src: ByteArray, width: Int, height: Int, degrees: Int): ByteArray {
        val d = ((degrees % 360) + 360) % 360
        if (d == 0) return src
        return when (d) {
            90 -> rotate90(src, width, height)
            180 -> rotate180(src, width, height)
            270 -> rotate270(src, width, height)
            else -> src
        }
    }

    private fun rotate90(src: ByteArray, w: Int, h: Int): ByteArray {
        val dst = ByteArray(src.size)
        val dstW = h
        // Y
        for (y in 0 until h) {
            for (x in 0 until w) {
                dst[x * dstW + (h - 1 - y)] = src[y * w + x]
            }
        }
        // VU（成对）
        val ySize = w * h
        val uvW = w / 2
        val uvH = h / 2
        // 旋转后宽高互换：新宽 = uvH、新高 = uvW
        val dstUvW = uvH
        for (y in 0 until uvH) {
            for (x in 0 until uvW) {
                val s = ySize + (y * uvW + x) * 2
                // 列必须用**新宽** dstUvW 来算，不是源宽 uvW。
                // 写成 uvW 的话，非方形图（如 1280x720 → uvW640/uvH360）
                // 算出的列会落到 (280,639]，而列宽只有 360 → 越界崩，
                // 表现是「开了旋转就没帧」。方形图上两者相等，所以
                // 这个错以前一直测不出来。
                val d = ySize + (x * dstUvW + (dstUvW - 1 - y)) * 2
                dst[d] = src[s]
                dst[d + 1] = src[s + 1]
            }
        }
        return dst
    }

    private fun rotate180(src: ByteArray, w: Int, h: Int): ByteArray {
        val dst = ByteArray(src.size)
        for (y in 0 until h) {
            for (x in 0 until w) {
                dst[(h - 1 - y) * w + (w - 1 - x)] = src[y * w + x]
            }
        }
        val ySize = w * h
        val uvW = w / 2
        val uvH = h / 2
        for (y in 0 until uvH) {
            for (x in 0 until uvW) {
                val s = ySize + (y * uvW + x) * 2
                val d = ySize + ((uvH - 1 - y) * uvW + (uvW - 1 - x)) * 2
                dst[d] = src[s]
                dst[d + 1] = src[s + 1]
            }
        }
        return dst
    }

    private fun rotate270(src: ByteArray, w: Int, h: Int): ByteArray {
        val dst = ByteArray(src.size)
        val dstW = h
        for (y in 0 until h) {
            for (x in 0 until w) {
                dst[(w - 1 - x) * dstW + y] = src[y * w + x]
            }
        }
        val ySize = w * h
        val uvW = w / 2
        val uvH = h / 2
        val dstUvW = uvH
        for (y in 0 until uvH) {
            for (x in 0 until uvW) {
                val s = ySize + (y * uvW + x) * 2
                val d = ySize + ((uvW - 1 - x) * dstUvW + y) * 2
                dst[d] = src[s]
                dst[d + 1] = src[s + 1]
            }
        }
        return dst
    }

    /** NV21 → JPEG（quality 20..90） */
    fun nv21ToJpeg(nv21: ByteArray, width: Int, height: Int, quality: Int): ByteArray? {
        return try {
            val yuv = android.graphics.YuvImage(
                nv21, ImageFormat.NV21, width, height, null
            )
            val out = ByteArrayOutputStream()
            yuv.compressToJpeg(Rect(0, 0, width, height), quality.coerceIn(20, 90), out)
            out.toByteArray()
        } catch (e: Exception) {
            Log.w(TAG, "nv21ToJpeg 失败: ${e.message}")
            null
        }
    }

    /** RGBA ImageReader 平面 → Bitmap（含 rowStride 补齐处理） */
    fun imageToBitmap(image: Image): android.graphics.Bitmap? {
        return try {
            val plane = image.planes[0]
            val buffer: ByteBuffer = plane.buffer
            val pixelStride = plane.pixelStride
            val rowStride = plane.rowStride
            val rowPadding = rowStride - pixelStride * image.width
            val bmp = android.graphics.Bitmap.createBitmap(
                image.width + rowPadding / pixelStride,
                image.height,
                android.graphics.Bitmap.Config.ARGB_8888
            )
            buffer.rewind()
            bmp.copyPixelsFromBuffer(buffer)
            val cropped =
                android.graphics.Bitmap.createBitmap(bmp, 0, 0, image.width, image.height)
            if (cropped !== bmp) bmp.recycle()
            cropped
        } catch (e: Exception) {
            Log.w(TAG, "imageToBitmap 失败: ${e.message}")
            null
        }
    }

    /** RGBA Image → NV21（用于 H.264 编码） */
    fun imageToNv21(image: Image): ByteArray? {
        return try {
            val w = image.width
            val h = image.height
            if (w <= 0 || h <= 0 || image.planes.isEmpty()) return null

            val plane = image.planes[0]
            val buffer = plane.buffer
            val pixelStride = plane.pixelStride
            val rowStride = plane.rowStride

            val nv21 = ByteArray(w * h * 3 / 2)
            val ySize = w * h

            // 转换 RGBA → NV21
            // RGBA 格式：每个像素 4 字节 (R, G, B, A)
            // NV21 格式：Y 平面 + VU 交错平面
            var yIdx = 0
            var uvIdx = ySize

            buffer.rewind()
            val rgba = ByteArray(w * 4)

            for (row in 0 until h) {
                val rowOffset = row * rowStride
                buffer.position(rowOffset)
                buffer.get(rgba, 0, w * pixelStride)

                for (col in 0 until w) {
                    val pixelOffset = col * pixelStride
                    val r = rgba[pixelOffset].toInt() and 0xFF
                    val g = rgba[pixelOffset + 1].toInt() and 0xFF
                    val b = rgba[pixelOffset + 2].toInt() and 0xFF

                    // RGB → YUV 转换
                    val y = ((66 * r + 129 * g + 25 * b + 128) shr 8) + 16
                    val u = ((-38 * r - 74 * g + 112 * b + 128) shr 8) + 128
                    val v = ((112 * r - 94 * g - 18 * b + 128) shr 8) + 128

                    nv21[yIdx++] = y.toByte()

                    // UV 采样（每 2x2 块采样一次）
                    if (row % 2 == 0 && col % 2 == 0) {
                        nv21[uvIdx++] = v.toByte()
                        nv21[uvIdx++] = u.toByte()
                    }
                }
            }

            nv21
        } catch (e: Exception) {
            Log.w(TAG, "imageToNv21 失败: ${e.message}")
            null
        }
    }
}
