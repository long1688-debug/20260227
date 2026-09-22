package com.training.mobilecontrol

/**
 * 全局会话：当前 WebSocket 连接与回传开关。
 *
 * 教师端、安卓端各有一条数据链路：
 *  - 下行：教师端桌面 JPEG 帧（二进制，首字节 0x00）
 *  - 上行：安卓摄像头 0x01 / 安卓桌面 0x02 的 JPEG 帧
 *  - 上行：输入事件 JSON、媒体开关状态 JSON
 */
object Session {
    const val FRAME_DESKTOP: Int = 0x00
    const val FRAME_CAMERA: Int = 0x01
    const val FRAME_SCREEN: Int = 0x02
    /** 安卓音频：0x03 + 4 字节小端采样率 + PCM16 单声道 */
    const val FRAME_AUDIO: Int = 0x03

    @Volatile
    var client: TeacherClient? = null

    /** 安卓摄像头是否正在回传 */
    @Volatile
    var cameraOn: Boolean = false

    /** 安卓桌面是否正在回传 */
    @Volatile
    var screenOn: Boolean = false

    /** 上行媒体帧计数（用于自检是否真的发出去了） */
    @Volatile
    var cameraFrames: Long = 0

    @Volatile
    var screenFrames: Long = 0

    /** 音频块计数 */
    @Volatile
    var audioChunks: Long = 0

    /** 服务端地址（扫码/手动输入后缓存，供「连接上次」使用） */
    @Volatile
    var ip: String = ""

    @Volatile
    var port: Int = 0

    @Volatile
    var token: String = ""

    fun reset() {
        cameraOn = false
        screenOn = false
        client = null
        cameraFrames = 0
        screenFrames = 0
    }
}
