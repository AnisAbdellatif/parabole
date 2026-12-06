package app.parabole.shared

import java.util.Collections
import uniffi.parabole_ffi.NowNextItem
import uniffi.parabole_ffi.ProgrammeItem

private const val REFETCH_S = 300L

/** What the UI shows for a channel's current and next programme. Times are epoch seconds. */
data class EpgSlot(
    val nowTitle: String? = null,
    val nowStart: Long? = null,
    val nowEnd: Long? = null,
    val nextTitle: String? = null,
    val nextStart: Long? = null,
    val description: String? = null,
    val fetchedAt: Long = 0,
) {
    /** 0..1 through the current programme, or null without times. */
    fun progress(now: Long): Float? {
        val s = nowStart ?: return null
        val e = nowEnd ?: return null
        return if (e <= s) null else ((now - s).toFloat() / (e - s)).coerceIn(0f, 1f)
    }

    /** Re-fetch when the airing programme ended or the answer is older than five minutes. */
    fun stale(now: Long): Boolean = fetchedAt + REFETCH_S < now || (nowEnd != null && nowEnd <= now)
}

/** Joins a `nowNext` titles row with the schedule around now: the airing programme and the one after it. */
fun slotFrom(nn: NowNextItem?, schedule: List<ProgrammeItem>, now: Long): EpgSlot {
    val sorted = schedule.sortedBy { it.start }
    val current = sorted.lastOrNull { it.start <= now && now < it.end }
    val after = current?.end ?: now
    val next = sorted.firstOrNull { it.start >= after }
    return EpgSlot(
        nowTitle = current?.title ?: nn?.now,
        nowStart = current?.start,
        nowEnd = current?.end,
        nextTitle = next?.title ?: nn?.next,
        nextStart = next?.start,
        description = current?.description?.takeIf { it.isNotBlank() },
        fetchedAt = now,
    )
}

/** Remembers slots per stream id and says which of the asked ids need a fresh fetch. */
class EpgCache(private val clock: () -> Long = { System.currentTimeMillis() / 1000 }) {
    private val slots = object : LinkedHashMap<Long, EpgSlot>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Long, EpgSlot>?): Boolean = size > 256
    }

    @Synchronized
    fun missing(ids: List<Long>): List<Long> = clock().let { now -> ids.filter { slots[it]?.stale(now) != false } }

    @Synchronized
    fun put(items: Map<Long, EpgSlot>) { slots.putAll(items) }

    @Synchronized
    fun clear() = slots.clear()

    @Synchronized
    fun snapshot(): Map<Long, EpgSlot> = Collections.unmodifiableMap(HashMap(slots))
}

/** Digits typed on the remote build a channel number; the buffer restarts after [timeoutMs] of silence. */
class TypeAhead(private val timeoutMs: Long = 1500) {
    private var digits = ""
    private var last = 0L

    /** The number typed so far, including [digit]. */
    fun push(digit: Int, nowMs: Long): Int {
        if (nowMs - last > timeoutMs || digits.length >= 5) digits = ""
        digits += digit.coerceIn(0, 9)
        last = nowMs
        return digits.toInt()
    }

    fun pending(nowMs: Long): String = if (nowMs - last > timeoutMs) "" else digits
    fun reset() { digits = "" }
}
