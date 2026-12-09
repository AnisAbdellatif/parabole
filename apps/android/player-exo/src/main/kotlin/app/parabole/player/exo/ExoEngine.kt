package app.parabole.player.exo

import android.content.Context
import android.view.View
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.ui.PlayerView
import app.parabole.shared.EngineCaps
import app.parabole.shared.EngineSnapshot
import app.parabole.shared.FailureKind
import app.parabole.shared.Phase
import app.parabole.shared.PlayerEngine
import app.parabole.shared.PlayerEngineId
import app.parabole.shared.classifyErrorName
import app.parabole.shared.qualityLabel
import app.parabole.shared.toTickReport
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackItem
import uniffi.parabole_ffi.TrackKindItem

/**
 * Media3 ExoPlayer. [PlayerEngineId.EXOPLAYER_FFMPEG] additionally enables the FFmpeg audio extension when it is on the
 * classpath: platform decoders stay first, FFmpeg only takes formats the device cannot decode (AC3, E-AC3, DTS, TrueHD…).
 * [preferSoftwareDecoders] and [forceFail] are debug aids: emulator hardware codecs fail on the first buffer.
 */
class ExoEngine(
    private val context: Context,
    override val id: PlayerEngineId,
    preferSoftwareDecoders: Boolean = false,
    private val forceFail: Boolean = false,
) : PlayerEngine {
    override val caps = EngineCaps(supportsSpeed = true, supportsSubtitleTracks = true, hasOwnSurface = false)
    private val bufferingFlow = MutableStateFlow(false)
    private val qualityFlow = MutableStateFlow<String?>(null)
    override val buffering: StateFlow<Boolean> = bufferingFlow
    override val quality: StateFlow<String?> = qualityFlow
    override var failureKind: FailureKind? = null
        private set
    override var audioUnsupported = false
        private set
    override var onChange: (() -> Unit)? = null

    private val exoTracks = ExoTracks()
    private var trackItems = emptyList<TrackItem>()
    private var lastError: String? = null
    private var live = false
    private var liveCushionMs = 0L
    private var lastStallMs = 0L
    private var lastDecayMs = 0L
    private var lastLiveSeekMs = 0L
    private var catchupSpeed = 1f

    private val renderers = DefaultRenderersFactory(context)
        .setExtensionRendererMode(if (id == PlayerEngineId.EXOPLAYER_FFMPEG) DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON else DefaultRenderersFactory.EXTENSION_RENDERER_MODE_OFF)
        .setEnableDecoderFallback(true)
        .apply {
            if (preferSoftwareDecoders) {
                setMediaCodecSelector { mime, secure, tunneling ->
                    MediaCodecSelector.DEFAULT.getDecoderInfos(mime, secure, tunneling).sortedBy { !it.softwareOnly }
                }
            }
        }

    private val player: ExoPlayer = ExoPlayer.Builder(context, renderers)
        .setLoadControl(ExoMedia.loadControl())
        .setLivePlaybackSpeedControl(ExoMedia.liveSpeedControl())
        .setHandleAudioBecomingNoisy(true)
        .build()

    override val audioCodec: String?
        get() = selectedFormat(C.TRACK_TYPE_AUDIO)?.sampleMimeType?.let(::codecName)

    init {
        player.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                val isBuffering = playbackState == Player.STATE_BUFFERING
                bufferingFlow.value = isBuffering
                if (live && isBuffering) {
                    val now = android.os.SystemClock.elapsedRealtime()
                    lastStallMs = now
                    lastDecayMs = now
                    liveCushionMs = (liveCushionMs + 400L).coerceAtMost(2_000L)
                    if (catchupSpeed != 1f) {
                        catchupSpeed = 1f
                        player.setPlaybackSpeed(1f)
                    }
                }
                onChange?.invoke()
            }

            override fun onVideoSizeChanged(videoSize: VideoSize) {
                qualityFlow.value = qualityLabel(videoSize.width, videoSize.height)
            }

            override fun onTracksChanged(tracks: Tracks) {
                trackItems = exoTracks.items(tracks)
                audioUnsupported = tracks.groups.any { it.type == C.TRACK_TYPE_AUDIO } && !tracks.isTypeSupported(C.TRACK_TYPE_AUDIO)
            }

            override fun onPlayerError(error: PlaybackException) {
                lastError = error.errorCodeName
                failureKind = classifyErrorName(error.errorCodeName)
                onChange?.invoke()
            }
        })
    }

    override fun open(request: PlayRequestItem) {
        lastError = null
        failureKind = null
        audioUnsupported = false
        qualityFlow.value = null
        live = request.isLive
        liveCushionMs = 0L
        lastStallMs = 0L
        lastDecayMs = 0L
        lastLiveSeekMs = 0L
        if (catchupSpeed != 1f) {
            catchupSpeed = 1f
            player.setPlaybackSpeed(1f)
        }
        if (forceFail) {
            lastError = "ERROR_CODE_DEBUG_FORCED_DECODING_FAILED"
            failureKind = FailureKind.FORMAT
            player.stop()
            onChange?.invoke()
            return
        }
        val source = ExoMedia.source(context, request)
        val start = request.startS?.takeIf { it > 0 && !request.isLive }
        if (start != null) player.setMediaSource(source, (start * 1000).toLong()) else player.setMediaSource(source)
        player.prepare()
        player.playWhenReady = true
    }

    override fun selectTrack(kind: TrackKindItem, id: Long?) = exoTracks.select(player, kind, id)

    override fun report(): TickReport {
        val video = selectedFormat(C.TRACK_TYPE_VIDEO)
        val audio = selectedFormat(C.TRACK_TYPE_AUDIO)
        val isLive = live || player.isCurrentMediaItemLive
        val bufferedMs = (player.bufferedPosition - player.currentPosition).coerceAtLeast(0L)
        if (isLive) updateLiveCatchup(bufferedMs)
        return EngineSnapshot(
            phase = when (player.playbackState) {
                Player.STATE_READY -> Phase.READY
                Player.STATE_ENDED -> Phase.ENDED
                else -> Phase.LOADING
            },
            paused = !player.playWhenReady,
            positionMs = player.currentPosition,
            durationMs = player.duration.takeIf { it != C.TIME_UNSET },
            live = isLive,
            error = lastError,
            tracks = trackItems,
            videoCodec = video?.sampleMimeType?.substringAfter('/'),
            width = player.videoSize.width,
            height = player.videoSize.height,
            fps = video?.frameRate?.toDouble()?.takeIf { it > 0 },
            videoBitrate = video?.bitrate?.toDouble()?.takeIf { it > 0 },
            channels = audio?.channelCount ?: 0,
            bufferedMs = bufferedMs,
        ).toTickReport()
    }

    /** Progressive live streams (raw MPEG-TS) bypass ExoPlayer's windowed LiveConfiguration; catch up directly. */
    private fun updateLiveCatchup(bufferedMs: Long) {
        if (player.isCurrentMediaItemDynamic || player.playbackState != Player.STATE_READY || !player.playWhenReady) return
        val now = android.os.SystemClock.elapsedRealtime()
        if (liveCushionMs > 0L && now - lastStallMs >= 20_000L && now - lastDecayMs >= 10_000L) {
            lastDecayMs = now
            liveCushionMs = (liveCushionMs - 250L).coerceAtLeast(0L)
        }
        val effStop = 900L + liveCushionMs
        val effStart = 1_500L + liveCushionMs
        val effSeek = 4_500L + liveCushionMs
        if (bufferedMs > effSeek && player.isCurrentMediaItemSeekable && now - lastLiveSeekMs >= 4_000L) {
            lastLiveSeekMs = now
            val target = (player.bufferedPosition - (400L + liveCushionMs / 2)).coerceAtLeast(player.currentPosition)
            player.seekTo(target)
            if (catchupSpeed != 1f) {
                catchupSpeed = 1f
                player.setPlaybackSpeed(1f)
            }
            return
        }
        if (bufferedMs > effStart || (catchupSpeed > 1f && bufferedMs >= effStop)) {
            val excessS = (bufferedMs - effStop).coerceAtLeast(0L) / 1000f
            val raw = (1.04f + excessS * 0.14f).coerceIn(1.04f, 1.35f)
            val quantized = kotlin.math.round(raw * 50f) / 50f
            if (quantized != catchupSpeed) {
                catchupSpeed = quantized
                player.setPlaybackSpeed(quantized)
            }
        } else if (catchupSpeed > 1f && bufferedMs < effStop) {
            catchupSpeed = 1f
            player.setPlaybackSpeed(1f)
        }
    }

    private fun selectedFormat(type: Int): Format? {
        for (g in player.currentTracks.groups) {
            if (g.type != type) continue
            for (i in 0 until g.length) if (g.isTrackSelected(i)) return g.getTrackFormat(i)
        }
        return null
    }

    override fun createVideoView(context: Context): View = PlayerView(context).apply {
        useController = false
        player = this@ExoEngine.player
    }

    override fun play() {
        player.playWhenReady = true
    }

    override fun pause() {
        player.playWhenReady = false
    }

    override fun isPaused() = !player.playWhenReady
    override fun seekTo(positionMs: Long) = player.seekTo(positionMs)
    override fun positionMs() = player.currentPosition
    override fun durationMs(): Long? = if (live || player.isCurrentMediaItemLive) null else player.duration.takeIf { it != C.TIME_UNSET }
    override fun setSpeed(value: Float) = player.setPlaybackSpeed(value)

    override fun release() {
        onChange = null
        player.release()
    }

    companion object {
        /** True when the FFmpeg extension AAR is packaged and its native library loads. */
        fun ffmpegAvailable(): Boolean = runCatching {
            Class.forName("androidx.media3.decoder.ffmpeg.FfmpegLibrary").getMethod("isAvailable").invoke(null) as Boolean
        }.getOrDefault(false)

        private fun codecName(mime: String): String = when (val sub = mime.substringAfter('/')) {
            "mp4a-latm" -> "aac"
            "vnd.dts" -> "dts"
            "vnd.dts.hd" -> "dts-hd"
            "mpeg" -> "mp3"
            "mpeg-L2" -> "mp2"
            "true-hd" -> "truehd"
            else -> sub
        }
    }
}
