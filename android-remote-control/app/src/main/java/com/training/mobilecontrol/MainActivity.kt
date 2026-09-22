package com.training.mobilecontrol

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import android.graphics.ImageFormat
import android.graphics.Rect
import android.graphics.YuvImage
import android.os.Bundle
import android.util.Log
import android.view.View
import android.widget.Button
import android.widget.EditText
import android.widget.ProgressBar
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.common.HybridBinarizer
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * 扫码页：扫描教师端「移动操控」二维码 → 解析 {t:mctrl, ip, port, token} → 进入操控页。
 * 支持手动输入地址/令牌与「连接上次」。
 */
class MainActivity : AppCompatActivity() {

    private companion object {
        const val TAG = "MctrlScan"
        const val PREFS = "mobile_control"
        const val DECODE_COOLDOWN_MS = 350L
    }

    private lateinit var previewView: PreviewView
    private lateinit var permissionTip: TextView
    private lateinit var loading: ProgressBar
    private lateinit var btnManual: Button
    private lateinit var btnReconnect: Button

    private val mainThreadExecutor by lazy { ContextCompat.getMainExecutor(this) }
    private val decodeExecutor = Executors.newSingleThreadExecutor()
    private val decoding = AtomicBoolean(false)
    private var cameraProvider: ProcessCameraProvider? = null
    private var lastDecodeAt = 0L
    @Volatile private var handled = false

    private val reader = MultiFormatReader().apply {
        setHints(
            mapOf(
                DecodeHintType.POSSIBLE_FORMATS to listOf(com.google.zxing.BarcodeFormat.QR_CODE),
                DecodeHintType.TRY_HARDER to true
            )
        )
    }

    private val cameraPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            if (granted) startScan() else showPermissionTip(true)
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        previewView = findViewById(R.id.previewView)
        permissionTip = findViewById(R.id.permissionTip)
        loading = findViewById(R.id.loading)
        btnManual = findViewById(R.id.btnManual)
        btnReconnect = findViewById(R.id.btnReconnect)

        btnManual.setOnClickListener { showManualDialog() }
        btnReconnect.setOnClickListener { reconnectLast() }

        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        btnReconnect.isEnabled = prefs.getString("ip", null) != null

        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA)
            == PackageManager.PERMISSION_GRANTED
        ) {
            startScan()
        } else {
            showPermissionTip(true)
            cameraPermission.launch(Manifest.permission.CAMERA)
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        try {
            cameraProvider?.unbindAll()
        } catch (_: Exception) {
        }
        decodeExecutor.shutdownNow()
    }

    private fun showPermissionTip(show: Boolean) {
        permissionTip.visibility = if (show) View.VISIBLE else View.GONE
        loading.visibility = View.GONE
    }

    // ------------------------------------------------------------- 相机扫码

    private fun startScan() {
        showPermissionTip(false)
        loading.visibility = View.VISIBLE
        val future = ProcessCameraProvider.getInstance(this)
        future.addListener({
            try {
                val provider = future.get()
                cameraProvider = provider
                provider.unbindAll()

                val preview = Preview.Builder().build().also {
                    it.setSurfaceProvider(previewView.surfaceProvider)
                }
                val analysis = ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                analysis.setAnalyzer(decodeExecutor, ::analyzeFrame)

                provider.bindToLifecycle(
                    this, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis
                )
                loading.visibility = View.GONE
            } catch (e: Exception) {
                Log.e(TAG, "启动相机失败", e)
                loading.visibility = View.GONE
                Toast.makeText(this, "启动相机失败：${e.message}", Toast.LENGTH_LONG).show()
            }
        }, mainThreadExecutor)
    }

    private fun analyzeFrame(proxy: ImageProxy) {
        try {
            if (handled || !decoding.compareAndSet(false, true)) return
            try {
                val now = System.currentTimeMillis()
                if (now - lastDecodeAt < DECODE_COOLDOWN_MS) return
                lastDecodeAt = now

                val text = decodeQr(proxy) ?: return
                Log.i(TAG, "扫码结果: $text")
                if (text.length > 512) return
                runOnUiThread { onQrText(text) }
            } finally {
                decoding.set(false)
            }
        } finally {
            proxy.close()
        }
    }

    private fun decodeQr(proxy: ImageProxy): String? {
        val w = proxy.width
        val h = proxy.height
        if (w < 64 || h < 64) return null
        val nv21 = YuvUtil.toNv21(proxy) ?: return null

        return try {
            // 转 JPEG 再解码为 Bitmap（顺带规避 NV21 直接建 Bitmap 的兼容问题）
            val yuv = YuvImage(nv21, ImageFormat.NV21, w, h, null)
            val os = ByteArrayOutputStream()
            yuv.compressToJpeg(Rect(0, 0, w, h), 75, os)
            val bytes = os.toByteArray()
            val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
            val degrees = proxy.imageInfo.rotationDegrees
            val rotated = if (degrees % 360 != 0) {
                val m = android.graphics.Matrix().apply { postRotate(degrees.toFloat()) }
                android.graphics.Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, m, true)
                    .also { if (it !== bmp) bmp.recycle() }
            } else bmp

            val rw = rotated.width
            val rh = rotated.height
            val pixels = IntArray(rw * rh)
            rotated.getPixels(pixels, 0, rw, 0, 0, rw, rh)
            if (rotated !== bmp) bmp.recycle()
            rotated.recycle()

            val source = com.google.zxing.RGBLuminanceSource(rw, rh, pixels)
            val binary = BinaryBitmap(HybridBinarizer(source))
            reader.decodeWithState(binary).text
        } catch (e: Exception) {
            null
        } finally {
            reader.reset()
        }
    }

    // ------------------------------------------------------------- 结果处理

    private fun onQrText(text: String) {
        if (handled) return
        val payload = try {
            JSONObject(text)
        } catch (e: Exception) {
            Toast.makeText(this, "二维码不是教师端连接信息", Toast.LENGTH_SHORT).show()
            return
        }
        if (payload.optString("t") != "mctrl") {
            Toast.makeText(this, "二维码不是教师端「移动操控」码", Toast.LENGTH_SHORT).show()
            return
        }
        val ip = payload.optString("ip")
        val port = payload.optInt("port", 0)
        val token = payload.optString("token")
        if (ip.isBlank() || port <= 0 || token.isBlank()) {
            Toast.makeText(this, "二维码缺少连接参数", Toast.LENGTH_SHORT).show()
            return
        }
        connect(ip, port, token)
    }

    private fun showManualDialog() {
        val view = layoutInflater.inflate(R.layout.dialog_manual, null)
        val etAddress = view.findViewById<EditText>(R.id.etAddress)
        val etToken = view.findViewById<EditText>(R.id.etToken)

        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        prefs.getString("ip", null)?.let { ip ->
            val port = prefs.getInt("port", 0)
            if (port > 0) etAddress.setText("$ip:$port")
        }
        prefs.getString("token", null)?.let { etToken.setText(it) }

        AlertDialog.Builder(this)
            .setTitle(R.string.manual_connect)
            .setView(view)
            .setPositiveButton("连接") { _, _ ->
                val addr = etAddress.text.toString().trim()
                val token = etToken.text.toString().trim()
                val idx = addr.lastIndexOf(':')
                if (idx <= 0 || idx == addr.length - 1) {
                    Toast.makeText(this, "地址格式应为 IP:端口", Toast.LENGTH_SHORT).show()
                    return@setPositiveButton
                }
                val ip = addr.substring(0, idx)
                val port = addr.substring(idx + 1).toIntOrNull()
                if (port == null || port <= 0 || port > 65535) {
                    Toast.makeText(this, "端口不正确", Toast.LENGTH_SHORT).show()
                    return@setPositiveButton
                }
                if (token.isBlank()) {
                    Toast.makeText(this, "请输入令牌", Toast.LENGTH_SHORT).show()
                    return@setPositiveButton
                }
                connect(ip, port, token)
            }
            .setNegativeButton("取消", null)
            .show()
    }

    private fun reconnectLast() {
        val prefs = getSharedPreferences(PREFS, MODE_PRIVATE)
        val ip = prefs.getString("ip", null)
        val port = prefs.getInt("port", 0)
        val token = prefs.getString("token", null)
        if (ip.isNullOrBlank() || port <= 0 || token.isNullOrBlank()) {
            Toast.makeText(this, "没有保存的连接", Toast.LENGTH_SHORT).show()
            return
        }
        connect(ip, port, token)
    }

    private fun connect(ip: String, port: Int, token: String) {
        if (handled) return
        handled = true
        getSharedPreferences(PREFS, MODE_PRIVATE).edit()
            .putString("ip", ip)
            .putInt("port", port)
            .putString("token", token)
            .apply()

        Session.ip = ip
        Session.port = port
        Session.token = token

        startActivity(
            Intent(this, ControlActivity::class.java)
                .putExtra(ControlActivity.EXTRA_IP, ip)
                .putExtra(ControlActivity.EXTRA_PORT, port)
                .putExtra(ControlActivity.EXTRA_TOKEN, token)
        )
        finish()
    }
}
