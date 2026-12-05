package app.parabole.shared

import android.content.Context
import android.view.View
import kotlinx.coroutines.flow.StateFlow

class EngineCaps(val supportsSpeed: Boolean, val supportsSubtitleTracks: Boolean, val hasOwnSurface: Boolean)

/**
 * One playback backend behind the driver. Main thread only, except [onChange] which may be called from any thread.
 * `open` gets requests whose URL carries credentials: never log, display or put it in an exception message.
 */
interface PlayerEngine : PlayerPort {
    val id: PlayerEngineId
    val caps: EngineCaps
    val buffering: StateFlow<Boolean>
    val quality: StateFlow<String?>

    /** Set once an open failed for good; reset by the next `open`. */
    val failureKind: FailureKind?

    /** True when the stream has audio this engine cannot decode (plays silent); AUTO treats it as a format failure. */
    val audioUnsupported: Boolean
    val audioCodec: String?

    /** Called when the engine state changes, so the driver can report without waiting for its tick. */
    var onChange: (() -> Unit)?

    /** The view the video renders into; the engine keeps it attached. May be called again after a surface loss. */
    fun createVideoView(context: Context): View
    fun play()
    fun pause()
    fun isPaused(): Boolean
    fun seekTo(positionMs: Long)
    fun positionMs(): Long
    fun durationMs(): Long?
    fun setSpeed(value: Float)

    /** Must not block the calling thread. */
    fun release()
}

/** What `:tv` provides: which engines can run on this build/device and how to build one; null if it fails to load. */
interface EngineSource {
    val available: Set<PlayerEngineId>
    fun create(id: PlayerEngineId): PlayerEngine?
}
