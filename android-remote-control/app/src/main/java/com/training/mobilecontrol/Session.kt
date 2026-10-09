package com.training.mobilecontrol

/**
 * 全局会话：当前 WebSocket 连接与回传开关。
 *
 * 教师端、安卓端各有一条数据链路：
 *  - 下行：教师端桌面 JPEG 帧（二进制，首字节 0x00）
 *  - 上行：安卓摄像头 0x01 / 安卓桌面 0x02 的 JPEG 帧（旧方案）
 *  - 上行：H.264/AAC 流（新方案，通过 StreamProtocol TCP 连接）
 */
object Session {
    const val FRAME_DESKTOP: Int = 0x00
    const val FRAME_CAMERA: Int = 0x01
    const val FRAME_SCREEN: Int = 0x02
    /** 安卓音频：0x03 + 4 字节小端采样率 + PCM16 单声道 */
    const val FRAME_AUDIO: Int = 0x03

    @Volatile
    var client: TeacherClient? = null

    /** H.264 流媒体发送器（新方案） */
    @Volatile
    var streamSender: TcpStreamSender? = null

    /**
     * 重写协议的下行链路（教师端桌面 → 手机）。
     * 同时承载**上行媒体**（手机摄像头/桌面/音频）——控制与媒体同一条连接，
     * 这是重写方案的核心：一条连接、互不干扰的 UP/DOWN 通道。
     */
    @Volatile
    var mcTransport: McTransport? = null

    /** 安卓摄像头是否正在回传 */
    @Volatile
    var cameraOn: Boolean = false

    /** 安卓桌面是否正在回传 */
    @Volatile
    var screenOn: Boolean = false

    /**
     * 音频链路状态说明（联调诊断用）。
     *
     * 「教师端没有声音」有好几种断法，而这几种在教师端日志上长得一模一样——
     * 都是「一个 UP_AUDIO 帧都没到」。所以把断点直接写在手机侧，
     * 随心跳送到教师端控制台，不用看安卓 logcat 也能定位。
     */
    @Volatile
    var audioNote: String = ""

    @Volatile
    var cameraFrames: Long = 0

    /** CameraX 成功转换并提交给 MediaCodec 的输入帧数 */
    @Volatile
    var cameraInputFrames: Long = 0

    /**
     * 当前帧转正用的旋转角度（0/90/180/270）。
     *
     * 和 [cameraSrcSize] 一起随心跳上行。手机连不上 adb，「到底转没转、
     * 按几度转的」只有这两个数能从教师端控制台看到——真机上出过
     * 「手机竖屏、教师端横着」，靠它们一眼区分是没转正还是转错了方向。
     */
    @Volatile
    var cameraRotation: Int = 0

    /** CameraX 原始缓冲尺寸，如 "1280x720"（传感器朝向，不是正立后的） */
    @Volatile
    var cameraSrcSize: String = ""

    /**
     * CameraX 自己上报的 `imageInfo.rotationDegrees`（原始值，未做任何修正）。
     *
     * 用来和 [cameraRotation] 对照：两者不一样说明走了兜底，一眼分清
     * 「公式算的」还是「CameraX 报的」在起作用。
     */
    @Volatile
    var cameraXRotaDeg: Int = -1

    /** 手机显示方向（0/90/180/270），物理转到哪一档就是多少 */
    @Volatile
    var cameraDisplayDeg: Int = -1

    /** 最终采用的旋转来自哪里：disp=按显示方向算 / camx=退回 CameraX 上报值 */
    @Volatile
    var cameraRotSrc: String = ""

    /**
     * 编码器内部状态快照（配置是否成功、喂了几次、进队几次、卡在输入还是输出）。
     *
     * 手机连不上 adb、logcat 拿不到，这是唯一能知道「编码器到底卡在哪一步」
     * 的通道——进帧涨、出帧恒 0 时，靠它区分「configure 没成功 / 输入没被消费 /
     * 输出没出来」三种完全不同的原因。
     */
    @Volatile
    var encoderDiag: String = ""

    @Volatile
    var screenFrames: Long = 0

    /** 音频块计数 */
    @Volatile
    var audioChunks: Long = 0

    /** H.264 流媒体接收端口（教师端 welcome 消息下发；0 = 尚未同步，兜底用 控制端口+1） */
    @Volatile
    var streamPort: Int = 0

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
        streamSender?.disconnect()
        streamSender = null
        cameraFrames = 0
        cameraInputFrames = 0
        cameraRotation = 0
        cameraSrcSize = ""
        cameraXRotaDeg = -1
        cameraDisplayDeg = -1
        cameraRotSrc = ""
        encoderDiag = ""
        screenFrames = 0
        audioChunks = 0
        streamPort = 0
    }
}
