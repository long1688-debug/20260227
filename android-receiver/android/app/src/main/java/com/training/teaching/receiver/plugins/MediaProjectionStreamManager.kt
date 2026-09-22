package com.training.teaching.receiver.plugins

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.Image
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.hardware.display.VirtualDisplay
import android.os.Handler
import android.os.Looper
import android.view.Surface
import java.io.ByteArrayOutputStream
import java.net.URI
import org.java_websocket.client.WebSocketClient
import org.java_websocket.handshake.ServerHandshake

object MediaProjectionStreamManager {

    private var virtualDisplay: VirtualDisplay? = null
    private var imageReader: ImageReader? = null
    private var mediaProjection: MediaProjection? = null
    private var webSocketClient: WebSocketClient? = null
    private var streaming = false

    fun startStream(projection: MediaProjection?, context: Context, wsUrl: String, width: Int, height: Int, fps: Int) {
        if (projection == null || streaming) return
        streaming = true
        mediaProjection = projection

        imageReader = ImageReader.newInstance(width, height, android.graphics.PixelFormat.RGBA_8888, 2)
        val surface = imageReader!!.surface
        val handler = Handler(Looper.getMainLooper())

        virtualDisplay = mediaProjection!!.createVirtualDisplay(
            "RemoteDesktop", width, height, context.resources.displayMetrics.densityDpi,
            android.view.Display.FLAG_PRIVATE, surface, null, null
        )

        imageReader!!.setOnImageAvailableListener({ reader ->
            val image = reader?.acquireLatestImage()
            if (image != null) {
                try {
                    val bitmap = imageToBitmap(image)
                    val jpegData = bitmapToJpeg(bitmap, 70)
                    if (webSocketClient?.isOpen == true) {
                        webSocketClient!!.send(jpegData)
                    }
                    bitmap.recycle()
                } catch (e: Exception) {
                } finally {
                    image.close()
                }
            }
        }, handler)

        connectWebSocket(wsUrl)
    }

    fun stopStream() {
        streaming = false
        virtualDisplay?.release()
        virtualDisplay = null
        imageReader?.close()
        imageReader = null
        mediaProjection?.stop()
        mediaProjection = null
        webSocketClient?.close()
        webSocketClient = null
    }

    private fun connectWebSocket(wsUrl: String) {
        webSocketClient = object : WebSocketClient(URI(wsUrl)) {
            override fun onOpen(handshakedata: ServerHandshake?) {}
            override fun onMessage(message: String?) {}
            override fun onClose(code: Int, reason: String?, remote: Boolean) {}
            override fun onError(e: Exception?) {}
        }
        webSocketClient?.connect()
    }

    private fun imageToBitmap(image: Image): Bitmap {
        val plane = image.planes[0]
        val buffer = plane.buffer
        val pixelStride = plane.pixelStride
        val rowStride = plane.rowStride
        val rowPadding = rowStride - pixelStride * image.width

        val bitmap = Bitmap.createBitmap(
            image.width + rowPadding / pixelStride, image.height,
            Bitmap.Config.ARGB_8888
        )
        bitmap.copyPixelsFromBuffer(buffer)
        return Bitmap.createBitmap(bitmap, 0, 0, image.width, image.height)
    }

    private fun bitmapToJpeg(bitmap: Bitmap, quality: Int): ByteArray {
        val stream = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, quality, stream)
        return stream.toByteArray()
    }
}
