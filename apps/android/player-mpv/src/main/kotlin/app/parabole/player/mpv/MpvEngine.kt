package app.parabole.player.mpv

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import app.parabole.shared.EngineCaps
import app.parabole.shared.EngineSnapshot
import app.parabole.shared.EngineTrack
import app.parabole.shared.FailureKind
import app.parabole.shared.NativeLog
import app.parabole.shared.PLog
import app.parabole.shared.Phase
import app.parabole.shared.PlayerEngine
import app.parabole.shared.PlayerEngineId
import app.parabole.shared.TrackIdMap
import app.parabole.shared.classifyErrorName
import app.parabole.shared.qualityLabel
import app.parabole.shared.toTickReport
import dev.jdtech.mpv.MPVLib
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem
import java.util.Locale

/**
 * libmpv in its own SurfaceView. Events arrive on mpv's thread and only update volatile fields; open, seek and
 * release run on the main thread. A stream starts once a surface exists. Never log request URLs.
 */
class MpvEngine(context: Context, emulator: Boolean, weak: Boolean) : PlayerEngine, MPVLib.EventObserver, MPVLib.LogObserver {
    override val id = PlayerEngineId.MPV
    override val caps = EngineCaps(supportsSpeed = true, supportsSubtitleTracks = true, hasOwnSurface = true)
    private val bufferingFlow = MutableStateFlow(false)
    private val qualityFlow = MutableStateFlow<String?>(null)
    override val buffering: StateFlow<Boolean> = bufferingFlow
    override val quality: StateFlow<String?> = qualityFlow
    override var onChange: (() -> Unit)? = null
    @Volatile override var failureKind: FailureKind? = null
        private set
    override val audioUnsupported = false
    @Volatile override var audioCodec: String? = null
        private set

    private val main = Handler(Looper.getMainLooper())
    private val mpv: MPVLib = checkNotNull(MPVLib.create(context)) { "libmpv could not be created" }
    private val trackMap = TrackIdMap()
    private val lock = Any()
    @Volatile private var released = false
    private var surfaceReady = false
    private var pending: PlayRequestItem? = null
    private var live = false

    @Volatile private var posS = 0.0
    @Volatile private var durS = 0.0
    @Volatile private var paused = false
    @Volatile private var cacheStall = false
    @Volatile private var coreIdle = true
    @Volatile private var eof = false
    @Volatile private var loaded = false
    @Volatile private var error: String? = null
    @Volatile private var videoFormat: String? = null
    @Volatile private var width = 0
    @Volatile private var height = 0
    @Volatile private var fps = 0.0
    @Volatile private var channels = 0
    private var tracks = emptyList<TrackItem>()
    @Volatile private var liveCushionS = 0.0
    @Volatile private var lastStallMs = 0L
    @Volatile private var lastDecayMs = 0L
    @Volatile private var lastLiveSeekMs = 0L
    @Volatile private var loadedAtMs = 0L
    @Volatile private var catchupSpeed = 1.0

    init {
        MpvOptions.apply(mpv, CaBundle.file(context)?.absolutePath, emulator, weak)
        mpv.init()
        mpv.addObserver(this)
        mpv.addLogObserver(this)
        mpv.requestLogMessages("warn")
        val f = MPVLib.MpvFormat
        mapOf(
            "time-pos" to f.MPV_FORMAT_DOUBLE, "duration" to f.MPV_FORMAT_DOUBLE, "pause" to f.MPV_FORMAT_FLAG,
            "paused-for-cache" to f.MPV_FORMAT_FLAG, "eof-reached" to f.MPV_FORMAT_FLAG, "core-idle" to f.MPV_FORMAT_FLAG,
            "track-list" to f.MPV_FORMAT_NONE, "estimated-vf-fps" to f.MPV_FORMAT_DOUBLE,
            "video-params/w" to f.MPV_FORMAT_INT64, "video-params/h" to f.MPV_FORMAT_INT64,
            "audio-params/channel-count" to f.MPV_FORMAT_INT64,
            "video-format" to f.MPV_FORMAT_STRING, "audio-codec-name" to f.MPV_FORMAT_STRING,
        ).forEach { (name, format) -> mpv.observeProperty(name, format) }
    }

    override fun open(request: PlayRequestItem) {
        live = request.isLive
        resetStream()
        pending = request
        if (surfaceReady) startPending()
    }

    private fun resetStream() {
        error = null
        failureKind = null
        loaded = false
        eof = false
        posS = 0.0
        durS = 0.0
        width = 0
        height = 0
        fps = 0.0
        channels = 0
        videoFormat = null
        audioCodec = null
        cacheStall = false
        coreIdle = true
        liveCushionS = 0.0
        lastStallMs = 0L
        lastDecayMs = 0L
        lastLiveSeekMs = 0L
        loadedAtMs = 0L
        catchupSpeed = 1.0
        qualityFlow.value = null
        bufferingFlow.value = true
        synchronized(lock) { tracks = emptyList() }
    }

    private fun startPending() {
        val request = pending ?: return
        pending = null
        MpvOptions.applyRequest(mpv, request)
        mpv.setPropertyBoolean("pause", false)
        paused = false
        mpv.command(arrayOf("loadfile", request.url, "replace"))
    }

    override fun createVideoView(context: Context): View = SurfaceView(context).apply {
        holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                if (released) return
                mpv.attachSurface(holder.surface)
                mpv.setOptionString("force-window", "yes")
                mpv.setPropertyString("vo", "gpu")
                surfaceReady = true
                startPending()
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) {
                if (!released) mpv.setPropertyString("android-surface-size", "${w}x$h")
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                if (released) return
                surfaceReady = false
                mpv.setPropertyString("vo", "null")
                mpv.setOptionString("force-window", "no")
                mpv.detachSurface()
            }
        })
    }

    override fun selectTrack(kind: TrackKindItem, id: Long?) {
        val prop = if (kind == TrackKindItem.AUDIO) "aid" else "sid"
        val engineId = synchronized(lock) { trackMap.engineId(kind, id) }
        mpv.setPropertyString(prop, engineId?.toString() ?: "no")
    }

    override fun report(): TickReport {
        val phase = when {
            eof -> Phase.ENDED
            !loaded || cacheStall || (coreIdle && !paused) -> Phase.LOADING
            else -> Phase.READY
        }
        val cached = (if (loaded && !released) mpv.getPropertyDouble("demuxer-cache-duration") else null) ?: 0.0
        if (live && loaded && !released) updateLiveCatchup(cached)
        return EngineSnapshot(
            phase = phase,
            paused = paused,
            positionMs = (posS * 1000).toLong(),
            durationMs = (durS * 1000).toLong(),
            live = live,
            error = error,
            tracks = synchronized(lock) { tracks },
            videoCodec = videoFormat,
            width = width,
            height = height,
            fps = fps,
            channels = channels,
            bufferedMs = (cached * 1000).toLong(),
        ).toTickReport()
    }

    override fun play() = setPaused(false)
    override fun pause() = setPaused(true)
    override fun isPaused() = paused
    override fun positionMs() = (posS * 1000).toLong()
    override fun durationMs(): Long? = if (live || durS <= 0) null else (durS * 1000).toLong()

    private fun setPaused(on: Boolean) {
        paused = on
        mpv.setPropertyBoolean("pause", on)
        refresh()
    }

    override fun seekTo(positionMs: Long) {
        mpv.command(arrayOf("seek", "%.3f".format(Locale.ROOT, positionMs / 1000.0), "absolute"))
    }

    override fun setSpeed(value: Float) {
        mpv.setPropertyDouble("speed", value.toDouble())
    }

    override fun release() {
        if (released) return
        released = true
        onChange = null
        mpv.removeObserver(this)
        mpv.removeLogObserver(this)
        // destroy() joins mpv's threads; keep it off the main thread.
        Thread({
            runCatching {
                mpv.setPropertyString("vo", "null")
                mpv.detachSurface()
                mpv.destroy()
            }
        }, "mpv-destroy").start()
    }

    override fun eventProperty(property: String) {
        if (property == "track-list") readTracks()
    }

    override fun eventProperty(property: String, value: Boolean) {
        when (property) {
            "pause" -> paused = value
            "paused-for-cache" -> {
                cacheStall = value
                if (live && value) {
                    val now = android.os.SystemClock.elapsedRealtime()
                    lastStallMs = now
                    lastDecayMs = now
                    liveCushionS = (liveCushionS + 0.4).coerceAtMost(2.0)
                    if (catchupSpeed != 1.0) {
                        catchupSpeed = 1.0
                        mpv.setPropertyDouble("speed", 1.0)
                    }
                }
            }
            "eof-reached" -> eof = value
            "core-idle" -> coreIdle = value
        }
        refresh()
    }

    override fun eventProperty(property: String, value: Long) {
        when (property) {
            "video-params/w" -> width = value.toInt()
            "video-params/h" -> height = value.toInt()
            "audio-params/channel-count" -> channels = value.toInt()
        }
        if (property.startsWith("video-params")) qualityFlow.value = qualityLabel(width, height)
    }

    override fun eventProperty(property: String, value: Double) {
        when (property) {
            "time-pos" -> posS = value
            "duration" -> durS = value
            "estimated-vf-fps" -> fps = value
        }
    }

    override fun eventProperty(property: String, value: String) {
        when (property) {
            "video-format" -> videoFormat = value
            "audio-codec-name" -> audioCodec = value
        }
    }

    override fun event(eventId: Int) {
        when (eventId) {
            MPVLib.MpvEvent.MPV_EVENT_FILE_LOADED -> {
                loaded = true
                loadedAtMs = android.os.SystemClock.elapsedRealtime()
                refresh()
            }
            MPVLib.MpvEvent.MPV_EVENT_START_FILE -> { loaded = false; eof = false }
        }
    }

    /** Mirrors core live-catchup.lua on Android where load-scripts=no. */
    private fun updateLiveCatchup(cacheS: Double) {
        if (paused || cacheStall || coreIdle) return
        val now = android.os.SystemClock.elapsedRealtime()
        if (liveCushionS > 0.0 && now - lastStallMs >= 20_000L && now - lastDecayMs >= 10_000L) {
            lastDecayMs = now
            liveCushionS = (liveCushionS - 0.25).coerceAtLeast(0.0)
        }
        val effStop = 1.0 + liveCushionS
        val effStart = 1.5 + liveCushionS
        val effSeek = 4.5 + liveCushionS
        val burstReady = loadedAtMs > 0L && (now - loadedAtMs) in 600L..5_000L && cacheS > 1.8 + liveCushionS
        if (burstReady || (cacheS > effSeek && now - lastLiveSeekMs >= 4_000L)) {
            val edge = mpv.getPropertyDouble("demuxer-cache-time")
            if (edge != null) {
                loadedAtMs = 0L
                lastLiveSeekMs = now
                val target = (edge - (0.4 + liveCushionS * 0.5)).coerceAtLeast(0.0)
                val mode = if (cacheS >= 8.0) "absolute+keyframes" else "absolute+exact"
                mpv.command(arrayOf("seek", "%.3f".format(Locale.ROOT, target), mode))
                if (catchupSpeed != 1.0) {
                    catchupSpeed = 1.0
                    mpv.setPropertyDouble("speed", 1.0)
                }
                return
            }
        }
        if (cacheS > effStart || (catchupSpeed > 1.0 && cacheS >= effStop)) {
            val excess = (cacheS - effStop).coerceAtLeast(0.0)
            val raw = (1.04 + excess * 0.14).coerceIn(1.04, 1.45)
            val quantized = kotlin.math.round(raw * 50.0) / 50.0
            if (quantized != catchupSpeed) {
                catchupSpeed = quantized
                mpv.setPropertyDouble("speed", quantized)
            }
        } else if (catchupSpeed > 1.0 && cacheS < effStop) {
            catchupSpeed = 1.0
            mpv.setPropertyDouble("speed", 1.0)
        }
    }

    override fun eventEndFile(reason: Int, error: Int) {
        if (reason != MPVLib.MpvEndFileReason.MPV_END_FILE_REASON_ERROR) return
        val name = errorName(error)
        this.error = name
        failureKind = classifyErrorName(name)
        refresh()
    }

    override fun logMessage(prefix: String, level: Int, text: String) {
        if (NativeLog.mpvEnabled(level)) PLog.i(NativeLog.line("mpv/$prefix", text))
    }

    private fun readTracks() {
        if (released) return
        val count = mpv.getPropertyInt("track-list/count") ?: return
        val out = ArrayList<EngineTrack>()
        for (i in 0 until count) {
            val kind = when (mpv.getPropertyString("track-list/$i/type")) {
                "audio" -> TrackKindItem.AUDIO
                "sub" -> TrackKindItem.SUB
                else -> continue
            }
            val trackId = mpv.getPropertyInt("track-list/$i/id") ?: continue
            out += EngineTrack(
                kind, trackId.toLong(), mpv.getPropertyString("track-list/$i/lang"),
                mpv.getPropertyString("track-list/$i/title"), mpv.getPropertyBoolean("track-list/$i/selected") == true,
            )
        }
        synchronized(lock) { tracks = trackMap.items(out) }
    }

    private fun refresh() {
        bufferingFlow.value = !eof && (!loaded || cacheStall || (coreIdle && !paused))
        main.post { onChange?.invoke() }
    }

    private fun errorName(code: Int): String = when (code) {
        MPVLib.MpvError.MPV_ERROR_LOADING_FAILED -> "ERROR_CODE_IO_LOADING_FAILED"
        MPVLib.MpvError.MPV_ERROR_UNKNOWN_FORMAT -> "ERROR_CODE_PARSING_UNKNOWN_FORMAT"
        MPVLib.MpvError.MPV_ERROR_NOTHING_TO_PLAY -> "ERROR_CODE_DECODING_NOTHING_TO_PLAY"
        MPVLib.MpvError.MPV_ERROR_UNSUPPORTED -> "ERROR_CODE_DECODING_UNSUPPORTED"
        MPVLib.MpvError.MPV_ERROR_VO_INIT_FAILED, MPVLib.MpvError.MPV_ERROR_AO_INIT_FAILED -> "ERROR_CODE_DECODER_INIT_FAILED"
        else -> "ERROR_CODE_MPV_$code"
    }
}
