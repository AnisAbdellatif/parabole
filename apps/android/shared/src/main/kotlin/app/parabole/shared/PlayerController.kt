package app.parabole.shared

import android.content.Context
import android.content.pm.ApplicationInfo
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import kotlinx.coroutines.CoroutineScope
import uniffi.parabole_ffi.PlayRequestItem
import uniffi.parabole_ffi.TickReport
import uniffi.parabole_ffi.TrackKindItem

/**
 * ExoPlayer behind a [PlaybackDriver]. Main thread only. Request URLs carry credentials: never log them.
 * [decoderFallback] (debug flag, off by default) lets the emulator fall back to a software decoder.
 */
class PlayerController(
    private val context: Context,
    repo: CoreRepository,
    scope: CoroutineScope,
    neighbor: (current: Long, delta: Int) -> Long? = { _, _ -> null },
    decoderFallback: Boolean = false,
) : PlayerPort {
    private val debuggable = context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
    private val exoTracks = ExoTracks()
    private var trackItems = emptyList<uniffi.parabole_ffi.TrackItem>()
    private var lastError: String? = null

    val player: ExoPlayer = ExoPlayer.Builder(context, DefaultRenderersFactory(context).setEnableDecoderFallback(decoderFallback))
        .setHandleAudioBecomingNoisy(true)
        .build()
    val driver = PlaybackDriver(repo, this, scope, neighbor)

    init {
        player.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                logState()
                driver.tickNow()
            }

            override fun onVideoSizeChanged(videoSize: VideoSize) = logState()

            override fun onTracksChanged(tracks: androidx.media3.common.Tracks) {
                trackItems = exoTracks.items(tracks)
            }

            override fun onPlayerError(error: PlaybackException) {
                lastError = error.errorCodeName
                if (debuggable) PLog.i("player error=${error.errorCodeName}")
                driver.tickNow()
            }
        })
    }

    private fun logState() {
        val name = when (player.playbackState) {
            Player.STATE_IDLE -> "IDLE"
            Player.STATE_BUFFERING -> "BUFFERING"
            Player.STATE_READY -> "READY"
            else -> "ENDED"
        }
        val size = player.videoSize
        if (debuggable) PLog.i("player state=$name size=${size.width}x${size.height}")
    }

    override fun open(request: PlayRequestItem) {
        lastError = null
        val http = DefaultHttpDataSource.Factory()
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(15_000)
            .setReadTimeoutMs(15_000)
            .setDefaultRequestProperties(request.headers.associate { it.name to it.value })
        request.userAgent?.let { http.setUserAgent(it) }
        val item = MediaItem.Builder().setUri(request.url).apply {
            if (request.url.substringBefore('?').endsWith(".m3u8", ignoreCase = true)) setMimeType(MimeTypes.APPLICATION_M3U8)
        }.build()
        val source = DefaultMediaSourceFactory(DefaultDataSource.Factory(context, http)).createMediaSource(item)
        val start = request.startS?.takeIf { it > 0 && !request.isLive }
        if (start != null) player.setMediaSource(source, (start * 1000).toLong()) else player.setMediaSource(source)
        player.prepare()
        player.playWhenReady = true
    }

    override fun selectTrack(kind: TrackKindItem, id: Long?) = exoTracks.select(player, kind, id)

    override fun report(): TickReport? = report(player, trackItems, lastError)

    fun start(streamId: Long) = driver.start(streamId)

    fun togglePause() {
        player.playWhenReady = !player.playWhenReady
        driver.tickNow()
    }

    fun seekBy(deltaMs: Long) {
        if (player.isCurrentMediaItemLive || player.duration == C.TIME_UNSET) return
        player.seekTo((player.currentPosition + deltaMs).coerceIn(0, player.duration))
    }

    /** Closes the session first (final position save), then frees the player. */
    suspend fun release() {
        driver.release()
        player.release()
    }
}
