package app.parabole.shared

import uniffi.parabole_ffi.PlayerState
import uniffi.parabole_ffi.ProbeItem
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackItem

enum class Phase { LOADING, READY, ENDED }

/** Everything the core's tick needs, in engine-neutral units (ms, not seconds). */
class EngineSnapshot(
    val phase: Phase,
    val paused: Boolean,
    val positionMs: Long,
    val durationMs: Long?,
    val live: Boolean,
    val error: String? = null,
    val tracks: List<TrackItem> = emptyList(),
    val videoCodec: String? = null,
    val width: Int = 0,
    val height: Int = 0,
    val fps: Double? = null,
    val videoBitrate: Double? = null,
    val channels: Int = 0,
    val bufferedMs: Long = 0,
)

/** Same mapping for every engine: unknown/live duration is null, a failure wins over any phase. */
fun EngineSnapshot.toTickReport(): TickReport {
    val pos = positionMs.coerceAtLeast(0) / 1000.0
    val duration = durationMs?.takeIf { !live && it > 0 }?.let { it / 1000.0 }
    val state = when {
        error != null -> PlayerState.Failed(error)
        phase == Phase.ENDED -> PlayerState.Ended
        phase == Phase.READY -> if (paused) PlayerState.Paused else PlayerState.Playing
        else -> PlayerState.Loading
    }
    val probe = ProbeItem(
        tracks = tracks,
        timePos = pos,
        videoCodec = videoCodec?.takeIf { it.isNotEmpty() },
        width = width.takeIf { it > 0 }?.toLong(),
        height = height.takeIf { it > 0 }?.toLong(),
        fps = fps?.takeIf { it > 0 },
        videoBitrate = videoBitrate?.takeIf { it > 0 },
        channels = channels.takeIf { it > 0 }?.toLong(),
        bufferS = bufferedMs.coerceAtLeast(0) / 1000.0,
    )
    return TickReport(pos, duration, state, probe)
}
