package app.parabole.player.exo

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultLivePlaybackSpeedControl
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.hls.DefaultHlsExtractorFactory
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.ts.DefaultTsPayloadReaderFactory
import uniffi.parabole_ffi.PlayRequestItem

/** Source and buffering setup tuned for IPTV: fast zapping, tolerant TS parsing, fast retry & tight live edge. */
internal object ExoMedia {
    // IPTV muxers often omit IDR flags and access-unit delimiters; HDMV DTS shows up on some satellite rips.
    private const val TS_FLAGS = DefaultTsPayloadReaderFactory.FLAG_ALLOW_NON_IDR_KEYFRAMES or
        DefaultTsPayloadReaderFactory.FLAG_DETECT_ACCESS_UNITS or
        DefaultTsPayloadReaderFactory.FLAG_ENABLE_HDMV_DTS_AUDIO_STREAMS
    private const val TIMEOUT_MS = 6_000

    /** Fast startup (600 ms) and quick rebuffer recovery (1.2 s) without stutter-prone zero buffers. */
    fun loadControl(): DefaultLoadControl = DefaultLoadControl.Builder()
        .setBufferDurationsMs(3_000, 15_000, 600, 1_200)
        .setPrioritizeTimeOverSizeThresholds(true)
        .build()

    /** Aggressive live-edge catch-up with adaptive rebuffer cushion. */
    fun liveSpeedControl(): DefaultLivePlaybackSpeedControl = DefaultLivePlaybackSpeedControl.Builder()
        .setFallbackMinPlaybackSpeed(0.97f)
        .setFallbackMaxPlaybackSpeed(1.25f)
        .setMinUpdateIntervalMs(500L)
        .setProportionalControlFactor(0.2f)
        .setMaxLiveOffsetErrorMsForUnitSpeed(200L)
        .setTargetLiveOffsetIncrementOnRebufferMs(500L)
        .build()

    /** Fast transient-error retries so server blips recover without tearing down the player. */
    private fun loadErrorPolicy(isLive: Boolean): LoadErrorHandlingPolicy = object : DefaultLoadErrorHandlingPolicy() {
        override fun getMinimumLoadableRetryCount(dataType: Int): Int = if (isLive) 5 else 3

        override fun getRetryDelayMsFor(loadErrorInfo: LoadErrorHandlingPolicy.LoadErrorInfo): Long {
            val base = super.getRetryDelayMsFor(loadErrorInfo)
            if (base == C.TIME_UNSET) return C.TIME_UNSET
            return when (loadErrorInfo.errorCount) {
                1 -> 300L
                2 -> 700L
                3 -> 1_500L
                4 -> 2_500L
                else -> 4_000L
            }
        }
    }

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
            if (request.isLive) {
                setLiveConfiguration(
                    MediaItem.LiveConfiguration.Builder()
                        .setTargetOffsetMs(1_500L)
                        .setMinOffsetMs(500L)
                        .setMaxOffsetMs(4_000L)
                        .setMinPlaybackSpeed(0.97f)
                        .setMaxPlaybackSpeed(1.25f)
                        .build()
                )
            }
        }.build()
        val errorPolicy = loadErrorPolicy(request.isLive)
        if (hls) {
            return HlsMediaSource.Factory(data)
                .setExtractorFactory(DefaultHlsExtractorFactory(TS_FLAGS, false))
                .setAllowChunklessPreparation(true)
                .setLoadErrorHandlingPolicy(errorPolicy)
                .createMediaSource(item)
        }
        val extractors = DefaultExtractorsFactory().setTsExtractorFlags(TS_FLAGS).setConstantBitrateSeekingEnabled(true)
        return DefaultMediaSourceFactory(data, extractors)
            .setLoadErrorHandlingPolicy(errorPolicy)
            .createMediaSource(item)
    }
}
