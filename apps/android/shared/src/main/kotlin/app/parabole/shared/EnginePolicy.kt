package app.parabole.shared

import java.security.MessageDigest

enum class FailureKind { FORMAT, NETWORK, OTHER }

/** Which engine starts a stream and where it falls back to. Pure: availability and failures come in as arguments. */
object EnginePolicy {
    /** Engines AUTO walks through, in order, limited to what is compiled in and loadable. */
    fun autoChain(available: Set<PlayerEngineId>): List<PlayerEngineId> {
        val exo = if (PlayerEngineId.EXOPLAYER_FFMPEG in available) PlayerEngineId.EXOPLAYER_FFMPEG else PlayerEngineId.EXOPLAYER
        return listOf(exo, PlayerEngineId.MPV, PlayerEngineId.VLC).filter { it in available || it == PlayerEngineId.EXOPLAYER }
    }

    /** A pinned engine that is not available behaves like AUTO; [remembered] only counts in AUTO. */
    fun start(setting: PlayerEngineId, available: Set<PlayerEngineId>, remembered: PlayerEngineId?): PlayerEngineId {
        if (setting != PlayerEngineId.AUTO && setting in available) return setting
        val chain = autoChain(available)
        return remembered?.takeIf { it in chain } ?: chain.first()
    }

    /** Next engine after a failure, or null: pinned engines never fall back, only format failures do, once per channel. */
    fun fallback(setting: PlayerEngineId, available: Set<PlayerEngineId>, current: PlayerEngineId, failure: FailureKind, switchedAlready: Boolean): PlayerEngineId? {
        if (setting != PlayerEngineId.AUTO || failure != FailureKind.FORMAT || switchedAlready) return null
        val chain = autoChain(available)
        val after = chain.indexOf(current).let { if (it < 0) chain else chain.drop(it + 1) }
        return after.firstOrNull { it != current }
    }

    /** Manual "Player" switch: the next concrete engine in enum order. */
    fun cycle(available: Set<PlayerEngineId>, current: PlayerEngineId): PlayerEngineId {
        val all = PlayerEngineId.entries.filter { it != PlayerEngineId.AUTO && (it in available || it == PlayerEngineId.EXOPLAYER) }
        return all[(all.indexOf(current) + 1) % all.size]
    }
}

/** Engine that worked for a stream host this session. Keyed by a hash of the host; nothing is persisted. */
class EngineMemory {
    private val map = HashMap<String, PlayerEngineId>()

    fun get(url: String): PlayerEngineId? = map[hostKey(url)]

    fun put(url: String, engine: PlayerEngineId) {
        map[hostKey(url)] = engine
    }
}

/** Hash of the lower-cased host without credentials or port; same key for every URL on that host. */
fun hostKey(url: String): String {
    val host = url.substringAfter("://", "").substringBefore('/').substringBefore('?').substringAfterLast('@').substringBefore(':').lowercase()
    val digest = MessageDigest.getInstance("SHA-256").digest(host.toByteArray())
    return digest.take(8).joinToString("") { "%02x".format(it) }
}

/** Same channel = same URL without its query; a new channel re-arms the one-fallback budget. */
fun channelKey(url: String): String = hostKey(url) + url.substringBefore('?').hashCode()

private val formatErrors = listOf("DECOD", "FORMAT", "PARSING", "UNSUPPORTED", "UNKNOWN_FORMAT", "INIT_FAILED", "NOTHING_TO_PLAY")

/** Classifies a player error code name (ExoPlayer `errorCodeName`, mpv/VLC codes mapped to names by the engine). */
fun classifyErrorName(name: String?): FailureKind {
    val n = name.orEmpty().uppercase()
    return when {
        n.startsWith("ERROR_CODE_IO") || "TIMEOUT" in n || "NETWORK" in n || "CONNECTION" in n -> FailureKind.NETWORK
        formatErrors.any { it in n } -> FailureKind.FORMAT
        else -> FailureKind.OTHER
    }
}
