package com.training.mobilecontrol

import java.util.concurrent.atomic.AtomicReference

/**
 * 移动操控会话状态（重写版 P1）—— **跟随式状态机**。
 *
 * 旧实现里「当前在摄像直播还是在投屏」是手机自己的局部变量，再用一条
 * fire-and-forget 的文本消息告诉教师端。消息一丢，两端状态永久不一致，
 * 教师端就会一直卡在投屏全屏上出不来（这正是本次实测到的故障）。
 *
 * 新规则：
 *   1. 状态**只由服务端消息驱动**，本地不得自行推断或提前切换
 *   2. 本地只能在自己真正开始/停止发送媒体时上报，作为服务端的参考
 *   3. 任何本地状态与服务端不一致，以服务端为准
 *
 * 与教师端 `mc_session.rs` 的 `SessionMachine` 对称。
 */
class McSessionState {

    enum class State {
        /** 未连接 */
        IDLE,

        /** 已连接，等待服务端指令 */
        CONNECTED,

        /** 服务端要求开始拉流，等待本地确认 */
        PULLING,

        /** 正在推送媒体 */
        STREAMING,

        /** 服务端已要求停止，等待收尾 */
        STOPPING
    }

    /** 回传种类 */
    enum class Kind(val wire: String) {
        CAMERA("camera"),
        SCREEN("screen")
    }

    private val state = AtomicReference(State.IDLE)

    /** 当前推流种类，仅 STREAMING/PULLING 有效 */
    @Volatile
    var currentKind: Kind? = null
        private set

    /** 本地是否已经把停止确认发出去（避免重复回 Ack） */
    @Volatile
    private var stopAckSent = false

    /** 状态迁移回调，供 UI 与统计使用 */
    fun interface Listener {
        fun onStateChanged(from: State, to: State, kind: Kind?)
    }

    var listener: Listener? = null

    fun state(): State = state.get()

    fun isStreaming(): Boolean = state.get() == State.STREAMING

    private fun transition(to: State, kind: Kind? = currentKind) {
        val from = state.getAndSet(to)
        currentKind = kind
        if (from != to) {
            listener?.onStateChanged(from, to, kind)
        }
    }

    // -- 连接生命周期 ------------------------------------------------------

    /** TCP 连接建立（尚未收到服务端任何指令） */
    fun onConnected() {
        stopAckSent = false
        transition(State.CONNECTED, null)
    }

    /** 连接断开：一切归零 */
    fun onDisconnected() {
        stopAckSent = false
        transition(State.IDLE, null)
        currentKind = null
    }

    // -- 服务端指令 --------------------------------------------------------

    /**
     * 收到 StartPull：本地若已具备该能力则进入 PULLING，
     * 由调用方负责回 [McProtocol.Msg.START_PULL_ACK] 并真正开始采集/编码。
     */
    fun onStartPull(kind: Kind) {
        stopAckSent = false
        currentKind = kind
        transition(State.PULLING, kind)
    }

    /** 本地确认已开始推流 */
    fun onStreamingStarted() {
        if (state.get() == State.PULLING || state.get() == State.CONNECTED) {
            transition(State.STREAMING, currentKind)
        }
    }

    /** 收到 StopPull：进入收尾，由调用方停止采集并回 STOP_PULL_ACK */
    fun onStopPull() {
        stopAckSent = false
        transition(State.STOPPING, currentKind)
    }

    /** 标记已发出停止确认 */
    fun onStopAckSent() {
        stopAckSent = true
    }

    fun stopAckSent(): Boolean = stopAckSent

    /** 收尾完成，回到 CONNECTED（连接还在，只是没在推流） */
    fun onStopped() {
        currentKind = null
        stopAckSent = false
        transition(State.CONNECTED, null)
    }

    /** 请求关键帧：仅在 STREAMING 时有意义 */
    fun shouldSendKeyFrameRequest(): Boolean = state.get() == State.STREAMING

    /**
     * 是否应该显示教师端桌面。
     *
     * 三态互斥的第 0 条：只要本地在推流（PULLING 或 STREAMING），
     * 就**不能**显示教师端桌面，避免「投屏中 + 手机上还显示教师桌面」。
     */
    fun shouldShowTeacherDesktop(): Boolean =
        state.get() != State.PULLING && state.get() != State.STREAMING
}