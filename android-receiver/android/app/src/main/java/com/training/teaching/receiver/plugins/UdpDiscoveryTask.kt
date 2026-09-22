package com.training.teaching.receiver.plugins

import android.content.Context
import android.net.wifi.WifiManager
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.SocketTimeoutException
import kotlin.concurrent.thread

object UdpDiscoveryTask {

    private var socket: DatagramSocket? = null
    private var running = false
    private const val DISCOVERY_PORT = 30000
    private const val TIMEOUT_MS = 3000

    fun startDiscovery(context: Context, onDiscovered: (String, Int) -> Unit) {
        if (running) return
        running = true

        val wifiManager = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        val multicastLock = wifiManager.createMulticastLock("udp_discovery")
        multicastLock.acquire()

        thread {
            try {
                socket = DatagramSocket(DISCOVERY_PORT)
                socket?.broadcast = true
                socket?.soTimeout = TIMEOUT_MS

                val buffer = ByteArray(1024)
                while (running) {
                    try {
                        val packet = DatagramPacket(buffer, buffer.size)
                        socket?.receive(packet)
                        val data = String(packet.data, 0, packet.length)
                        val parts = data.split("|")
                        if (parts.size >= 4 && parts[0] == "TEACHER") {
                            val ip = parts[1]
                            val port = parts[2].toIntOrNull() ?: 8080
                            onDiscovered(ip, port)
                        }
                    } catch (e: SocketTimeoutException) {
                    } catch (e: Exception) {
                        if (running) Thread.sleep(1000)
                    }
                }
            } catch (e: Exception) {
            } finally {
                multicastLock.release()
                socket?.close()
                socket = null
            }
        }
    }

    fun stopDiscovery() {
        running = false
        socket?.close()
        socket = null
    }
}
