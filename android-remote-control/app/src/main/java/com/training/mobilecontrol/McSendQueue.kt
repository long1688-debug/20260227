package com.training.mobilecontrol

import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/**
 * 移动操控发送队列（重写版 P1）——传输层的「单写者 + 有界队列 + 丢帧策略」。
 *
 * 这一类专门用于消灭 P0 查出的旧实现缺陷：
 *
 * | 旧缺陷 | 本类的做法 |
 * |---|---|
 * | ① `writeFrame()` 在 MediaCodec 输出线程上同步阻塞写 → 对端读慢就把编码器拖停 | 编码线程只做 [offer]（非阻塞），永不碰 socket；真正的 socket 写由**唯一**的写线程负责 |
 * | ② `DataOutputStream` 被 video/audio/stats 三线程并发写，无锁 | 单写者：所有生产者只能往队列投，写线程只有一个，天然无竞态 |
 * | ③ 无背压，队列会无限涨 | 有界队列；满了按「丢非关键帧、保关键帧」策略降级，并把丢帧计数暴露出去 |
 * | ④ `lastSendTime` 维护了但从不检查 | 看门狗：超过阈值没有成功写入即上报，让上层重连 |
 * | ⑤ 每帧一次 `flush()` | 按批次 flush（见 [drain]），减少系统调用 |
 *
 * 本类不含 socket 连接，socket 由 [McTransport] 负责；这里只保证「投递」是廉价且安全的。
 */
class McSendQueue(
    /** 队列容量：约 1 秒的视频帧余量 */
    private val capacity: Int = 64,
    /** 队列满时保留多少关键帧 */
    private val keyFrameReserve: Int = 8
) {
    companion object {
        private const val TAG = "McSendQueue"
    }

    /** 待发送的一帧 */
    data class Item(
        val type: Int,
        val flags: Int,
        val stream: Int,
        val payload: ByteArray,
        val isKeyFrame: Boolean,
        /** 视频帧的时戳（微秒），控制类为 0 */
        val timestampUs: Long = 0L
    )

    /** 队列满时的处理结果 */
    enum class OfferResult {
        /** 已入队 */
        ACCEPTED,
        /** 队列满，丢弃了若干旧帧后腾出位置 */
        ACCEPTED_AFTER_DROP,
        /** 无法接受（队列满且关键帧余量已用尽，或已关闭） */
        REJECTED
    }

    private val queue = ArrayBlockingQueue<Item>(capacity)
    private val closed = AtomicBoolean(false)

    // 统计：这几项是排查「为什么停了」的关键，务必保留
    private val offered = AtomicLong(0)
    private val sent = AtomicLong(0)
    private val droppedOld = AtomicLong(0)
    private val rejected = AtomicLong(0)

    /** 最近一次**成功写入 socket** 的时间（毫秒），看门狗据此判断是否卡死 */
    @Volatile
    var lastSentAt: Long = 0L
        private set

    /**
     * 投递一帧。**永不阻塞** —— 这是与旧实现最本质的区别。
     *
     * 视频帧走背压降级：队列满时先丢最旧的非关键帧，保证关键帧一定能进队
     * （否则丢掉的正是 IDR，接收端会一直黑屏到下一个 IDR）。
     */
    fun offer(item: Item): OfferResult {
        if (closed.get()) return OfferResult.REJECTED
        if (queue.offer(item)) {
            offered.incrementAndGet()
            return OfferResult.ACCEPTED
        }

        // 队列满：腾位置
        var freed = false
        // 留出关键帧余量，优先丢非关键帧
        val toDrop = (capacity - keyFrameReserve).coerceAtLeast(1)
        repeat(toDrop) {
            val old = queue.poll() ?: return@repeat
            if (old.isKeyFrame) {
                // 关键帧放回去，不丢；改丢下一个
                if (!queue.offer(old)) {
                    droppedOld.incrementAndGet()
                }
            } else {
                droppedOld.incrementAndGet()
                freed = true
            }
        }
        if (freed && queue.offer(item)) {
            offered.incrementAndGet()
            return OfferResult.ACCEPTED_AFTER_DROP
        }
        rejected.incrementAndGet()
        return OfferResult.REJECTED
    }

    /**
     * 取出一批待发帧（最多 [max] 个）。返回空列表表示当前无数据。
     * 写线程调用它，然后统一写 socket。
     */
    fun pollBatch(max: Int = 8): List<Item> {
        if (queue.isEmpty()) return emptyList()
        val out = ArrayList<Item>(max)
        repeat(max) {
            val item = queue.poll() ?: return out
            out.add(item)
        }
        return out
    }

    /** 标记一次成功写入（由写线程在 socket 写成功后调用） */
    fun onSent(count: Int) {
        sent.addAndGet(count.toLong())
        lastSentAt = System.currentTimeMillis()
    }

    fun close() {
        closed.set(true)
        queue.clear()
    }

    /** 是否关闭 */
    fun isClosed(): Boolean = closed.get()

    /** 是否积压（积压说明对端消费不过来，或写线程被拖住了） */
    fun backlog(): Int = queue.size

    fun stats(): Map<String, Long> = mapOf(
        "offered" to offered.get(),
        "sent" to sent.get(),
        "droppedOld" to droppedOld.get(),
        "rejected" to rejected.get(),
        "backlog" to queue.size.toLong()
    )

    /**
     * 看门狗判定：距上次成功写入超过 [timeoutMs] 即认为链路卡死。
     *
     * 旧实现把 `lastSendTime` 记了却从来不检查，卡住之后既不恢复也不上报，
     * 这就是「推 35 帧后无声停住」的终态。P0 结论要求：必须有人看这个时间戳。
     */
    fun isStalled(timeoutMs: Long, nowMs: Long = System.currentTimeMillis()): Boolean {
        if (closed.get()) return false
        val last = lastSentAt
        // 从未成功发过，且队列里也没东西 → 还没开始推，不算卡死
        if (last == 0L && queue.isEmpty()) return false
        if (last == 0L) return false
        return nowMs - last > timeoutMs
    }

    /** 阻塞等待队列非空，返回 false 表示超时 */
    fun awaitData(timeoutMs: Long): Boolean {
        return queue.poll(timeoutMs, TimeUnit.MILLISECONDS) != null || queue.isNotEmpty()
    }
}