package app.parabole.player.exo

import android.content.Context
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.hls.DefaultHlsExtractorFactory
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.ts.DefaultTsPayloadReaderFactory
import uniffi.parabole_ffi.PlayRequestItem

/** Source and buffering setup tuned for IPTV: fast zapping, tolerant TS parsing, short network timeouts. */
internal object ExoMedia {
    // IPTV muxers often omit IDR flags and access-unit delimiters; HDMV DTS shows up on some satellite rips.
    private const val TS_FLAGS = DefaultTsPayloadReaderFactory.FLAG_ALLOW_NON_IDR_KEYFRAMES or
        DefaultTsPayloadReaderFactory.FLAG_DETECT_ACCESS_UNITS or
        DefaultTsPayloadReaderFactory.FLAG_ENABLE_HDMV_DTS_AUDIO_STREAMS
    private const val TIMEOUT_MS = 8_000

    /** Start playback after 1 s of media and resume after 2 s: quick zaps without stutter-prone minimal buffers. */
    fun loadControl(): DefaultLoadControl = DefaultLoadControl.Builder()
        .setBufferDurationsMs(6_000, 30_000, 1_000, 2_000)
        .setPrioritizeTimeOverSizeThresholds(true)
        .build()

    fun source(context: Context, request: PlayRequestItem): MediaSource {
        val http = DefaultHttpDataSource.Factory()
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(TIMEOUT_MS)
            .setReadTimeoutMs(TIMEOUT_MS)
            .setDefaultRequestProperties(request.headers.associate { it.name to it.value })
        request.userAgent?.let { http.setUserAgent(it) }
        val data = DefaultDataSource.Factory(context, http)
        val hls = request.url.substringBefore('?').endsWith(".m3u8", ignoreCase = true)
        val item = MediaItem.Builder().setUri(request.url).apply {
            if (hls) setMimeType(MimeTypes.APPLICATION_M3U8)
            if (request.isLive) setLiveConfiguration(MediaItem.LiveConfiguration.Builder().setMaxPlaybackSpeed(1.04f).build())
        }.build()
        if (hls) {
            return HlsMediaSource.Factory(data)
                .setExtractorFactory(DefaultHlsExtractorFactory(TS_FLAGS, false))
                .setAllowChunklessPreparation(true)
                .createMediaSource(item)
        }
        val extractors = DefaultExtractorsFactory().setTsExtractorFlags(TS_FLAGS).setConstantBitrateSeekingEnabled(true)
        return DefaultMediaSourceFactory(data, extractors).createMediaSource(item)
    }
}
