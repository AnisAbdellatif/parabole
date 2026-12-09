package app.parabole.player.mpv

import dev.jdtech.mpv.MPVLib
import uniffi.parabole_ffi.PlayRequestItem
import java.util.Locale

internal object MpvOptions {
    private const val STREAM_RECONNECT =
        "reconnect=1,reconnect_streamed=1,reconnect_on_network_error=1,reconnect_on_http_error=5xx,408,429,reconnect_delay_max=2"

    /** Options that must be set before `init()`; modelled on mpv-android's BaseMPVView. */
    fun apply(mpv: MPVLib, caFile: String?, emulator: Boolean, weak: Boolean) {
        val o = { k: String, v: String -> mpv.setOptionString(k, v) }
        o("config", "no")
        if (weak) o("profile", "fast")
        o("vo", "null")
        o("gpu-context", "android")
        o("opengl-es", "yes")
        // Hardware decoding is broken in the emulator image; real devices use MediaCodec, zero-copy first.
        o("hwdec", if (emulator) "no" else "mediacodec,mediacodec-copy")
        o("hwdec-codecs", "h264,hevc,mpeg4,mpeg2video,vp8,vp9,av1")
        o("ao", "audiotrack,opensles")
        o("framedrop", "vo")
        o("audio-pitch-correction", "yes")
        o("cache", "yes")
        o("demuxer-max-bytes", "32MiB")
        o("demuxer-readahead-secs", "10")
        o("cache-secs", "15")
        o("network-timeout", "10")
        o("stream-lavf-o", STREAM_RECONNECT)
        o("keep-open", "yes")
        o("idle", "yes")
        o("force-window", "no")
        o("save-position-on-quit", "no")
        // Playlist content is untrusted: no youtube-dl hook, no scripts, no sidecar file scanning, no UI.
        o("ytdl", "no")
        o("load-scripts", "no")
        o("osc", "no")
        o("input-default-bindings", "no")
        o("input-vo-keyboard", "no")
        o("sub-auto", "no")
        o("audio-display", "no")
        o("tls-verify", if (caFile != null) "yes" else "no")
        caFile?.let { o("tls-ca-file", it) }
    }

    /** Per-stream options as properties, set right before `loadfile`. */
    fun applyRequest(mpv: MPVLib, request: PlayRequestItem) {
        mpv.setPropertyString("user-agent", request.userAgent?.let(::clean) ?: "")
        mpv.setPropertyString("http-header-fields", headerFields(request))
        val start = request.startS?.takeIf { it > 0 && !request.isLive }
        mpv.setPropertyString("start", start?.let { "%.3f".format(Locale.ROOT, it) } ?: "none")
        if (request.isLive) {
            mpv.setPropertyString("audio-buffer", "0.1")
            mpv.setPropertyString("cache-pause", "yes")
            mpv.setPropertyString("cache-pause-initial", "yes")
            mpv.setPropertyString("cache-pause-wait", "0.5")
            mpv.setPropertyString("stream-buffer-size", "128k")
            mpv.setPropertyString("demuxer-readahead-secs", "4")
            mpv.setPropertyString("cache-secs", "6")
            mpv.setPropertyString("network-timeout", "6")
            mpv.setPropertyString("demuxer-lavf-analyzeduration", "0.5")
            mpv.setPropertyString("demuxer-lavf-o", "fflags=+nobuffer+discardcorrupt,live_start_index=-1")
        } else {
            mpv.setPropertyString("cache-pause", "yes")
            mpv.setPropertyString("cache-pause-wait", "1")
            mpv.setPropertyString("demuxer-readahead-secs", "10")
            mpv.setPropertyString("cache-secs", "15")
            mpv.setPropertyString("network-timeout", "10")
            mpv.setPropertyString("demuxer-lavf-o", "")
        }
    }

    // Length-prefixed list items (%n%value) keep commas inside header values from splitting the list.
    private fun headerFields(request: PlayRequestItem): String = request.headers
        .map { "${clean(it.name)}: ${clean(it.value)}" }
        .joinToString(",") { "%${it.toByteArray().size}%$it" }

    private fun clean(s: String) = s.replace('\r', ' ').replace('\n', ' ')
}
