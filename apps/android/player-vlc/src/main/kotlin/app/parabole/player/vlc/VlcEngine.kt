package app.parabole.player.vlc

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.view.View
import app.parabole.shared.EngineCaps
import app.parabole.shared.EngineSnapshot
import app.parabole.shared.EngineTrack
import app.parabole.shared.FailureKind
import app.parabole.shared.Phase
import app.parabole.shared.PlayerEngine
import app.parabole.shared.PlayerEngineId
import app.parabole.shared.TrackIdMap
import app.parabole.shared.qualityLabel
import app.parabole.shared.toTickReport
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.videolan.libvlc.LibVLC
import org.videolan.libvlc.Media
import org.videolan.libvlc.MediaPlayer
import org.videolan.libvlc.interfaces.IMedia
import org.videolan.libvlc.util.VLCVideoLayout
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem

/**
 * libVLC rendering into a [VLCVideoLayout]. A stream starts once the layout is attached. Never log request URLs.
 * libVLC's own logcat output is silenced (`--quiet`): it prints the opened URL.
 */
class VlcEngine(context: Context, private val emulator: Boolean, weak: Boolean) : PlayerEngine {
    override val id = PlayerEngineId.VLC
    override val caps = EngineCaps(supportsSpeed = true, supportsSubtitleTracks = true, hasOwnSurface = true)
    private val bufferingFlow = MutableStateFlow(false)
    private val qualityFlow = MutableStateFlow<String?>(null)
    override val buffering: StateFlow<Boolean> = bufferingFlow
    override val quality: StateFlow<String?> = qualityFlow
    override var onChange: (() -> Unit)? = null
    override var failureKind: FailureKind? = null
        private set
    override val audioUnsupported = false
    @Volatile override var audioCodec: String? = null
        private set

    private val main = Handler(Looper.getMainLooper())
    private val libVlc = LibVLC(context, options(weak, emulator))
    private val player = MediaPlayer(libVlc)
    private val trackMap = TrackIdMap()
    private val lock = Any()
    @Volatile private var released = false
    private var layout: VLCVideoLayout? = null
    private var pending: PlayRequestItem? = null
    private var live = false

    @Volatile private var playing = false
    @Volatile private var paused = false
    @Volatile private var ended = false
    @Volatile private var bufferPct = 0f
    @Volatile private var error: String? = null
    @Volatile private var videoCodec: String? = null
    @Volatile private var width = 0
    @Volatile private var height = 0
    @Volatile private var fps = 0.0
    @Volatile private var channels = 0
    private var tracks = emptyList<TrackItem>()

    init {
        player.setEventListener { event ->
            when (event.type) {
                MediaPlayer.Event.Playing -> { playing = true; paused = false; readTracks() }
                MediaPlayer.Event.Paused -> paused = true
                MediaPlayer.Event.Stopped -> playing = false
                MediaPlayer.Event.EndReached -> ended = true
                MediaPlayer.Event.EncounteredError -> { error = "ERROR_CODE_VLC_PLAYBACK"; failureKind = FailureKind.OTHER }
                MediaPlayer.Event.Buffering -> bufferPct = event.buffering
                MediaPlayer.Event.Vout -> readVideo()
                MediaPlayer.Event.ESAdded, MediaPlayer.Event.ESSelected -> readTracks()
            }
            refresh()
        }
    }

    override fun open(request: PlayRequestItem) {
        live = request.isLive
        playing = false
        paused = false
        ended = false
        bufferPct = 0f
        error = null
        failureKind = null
        width = 0
        height = 0
        fps = 0.0
        channels = 0
        videoCodec = null
        audioCodec = null
        qualityFlow.value = null
        bufferingFlow.value = true
        synchronized(lock) { tracks = emptyList() }
        pending = request
        if (layout != null) startPending()
    }

    private fun startPending() {
        val request = pending ?: return
        pending = null
        val media = Media(libVlc, Uri.parse(request.url))
        media.setHWDecoderEnabled(!emulator, false)
        // Network caching trades zap speed for resilience: live stays short, files get a longer cushion.
        media.addOption(":network-caching=${if (request.isLive) 1500 else 4000}")
        if (request.isLive) {
            // Live clocks come from the stream itself; jitter correction only adds latency to an IPTV feed.
            media.addOption(":clock-jitter=0")
            media.addOption(":clock-synchro=0")
        }
        request.userAgent?.let { media.addOption(":http-user-agent=${clean(it)}") }
        request.headers.firstOrNull { it.name.equals("Referer", ignoreCase = true) }?.let { media.addOption(":http-referrer=${clean(it.value)}") }
        request.startS?.takeIf { it > 0 && !request.isLive }?.let { media.addOption(":start-time=${it.toLong()}") }
        player.media = media
        media.release()
        player.play()
    }

    override fun createVideoView(context: Context): View = VLCVideoLayout(context).also {
        layout = it
        player.attachViews(it, null, true, false)
        startPending()
    }

    override fun selectTrack(kind: TrackKindItem, id: Long?) {
        val engineId = synchronized(lock) { trackMap.engineId(kind, id) }?.toInt() ?: -1
        if (kind == TrackKindItem.AUDIO) player.setAudioTrack(engineId) else player.setSpuTrack(engineId)
    }

    override fun report(): TickReport = EngineSnapshot(
        phase = when {
            ended -> Phase.ENDED
            !playing || bufferPct < 100f -> Phase.LOADING
            else -> Phase.READY
        },
        paused = paused,
        positionMs = if (playing) player.time else 0,
        durationMs = player.length.takeIf { it > 0 },
        live = live,
        error = error,
        tracks = synchronized(lock) { tracks },
        videoCodec = videoCodec,
        width = width,
        height = height,
        fps = fps,
        channels = channels,
    ).toTickReport()

    override fun play() {
        player.play()
        paused = false
        refresh()
    }

    override fun pause() {
        player.pause()
        paused = true
        refresh()
    }

    override fun isPaused() = paused
    override fun positionMs() = player.time.coerceAtLeast(0)
    override fun durationMs(): Long? = if (live) null else player.length.takeIf { it > 0 }
    override fun seekTo(positionMs: Long) { player.time = positionMs }
    override fun setSpeed(value: Float) = player.setRate(value)

    override fun release() {
        if (released) return
        released = true
        onChange = null
        player.setEventListener(null)
        runCatching { player.detachViews() }
        // stop() and release() block until libVLC's threads are done.
        Thread({
            runCatching {
                player.stop()
                player.release()
                libVlc.release()
            }
        }, "vlc-release").start()
    }

    private fun readVideo() {
        val v = player.currentVideoTrack ?: return
        width = v.width
        height = v.height
        fps = if (v.frameRateDen > 0) v.frameRateNum.toDouble() / v.frameRateDen else 0.0
        videoCodec = v.codec
        qualityFlow.value = qualityLabel(width, height)
    }

    private fun readTracks() {
        if (released) return
        val media = player.media ?: return
        try {
            val out = ArrayList<EngineTrack>()
            val audioSelected = player.audioTrack
            val subSelected = player.spuTrack
            for (i in 0 until media.trackCount) {
                val t = media.getTrack(i)
                when (t.type) {
                    IMedia.Track.Type.Audio -> {
                        out += EngineTrack(TrackKindItem.AUDIO, t.id.toLong(), t.language, t.description, t.id == audioSelected)
                        if (t.id == audioSelected && t is IMedia.AudioTrack) { audioCodec = t.codec; channels = t.channels }
                    }
                    IMedia.Track.Type.Text -> out += EngineTrack(TrackKindItem.SUB, t.id.toLong(), t.language, t.description, t.id == subSelected)
                }
            }
            synchronized(lock) { tracks = trackMap.items(out) }
            readVideo()
        } finally {
            media.release()
        }
    }

    private fun refresh() {
        bufferingFlow.value = !ended && (!playing || bufferPct < 100f)
        main.post { onChange?.invoke() }
    }

    private fun clean(s: String) = s.replace('\r', ' ').replace('\n', ' ')

    private companion object {
        fun options(weak: Boolean, emulator: Boolean): ArrayList<String> = arrayListOf("--quiet", "--audio-time-stretch").apply {
            if (emulator) add("--avcodec-hw=none")
            if (weak) {
                // Slow CPUs: let libVLC skip the loop filter and drop late frames to hold A/V sync.
                add("--avcodec-skiploopfilter=1")
            } else {
                // VLC-Android's default on capable devices: never drop or skip frames, which avoids glitches after hardware decode.
                add("--no-drop-late-frames")
                add("--no-skip-frames")
            }
        }
    }
}
