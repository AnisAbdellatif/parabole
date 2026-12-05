package app.parabole.tv.debug

object DebugConfig {
    /** Emulator hardware codecs are broken (SELinux denial on the first buffer); prefer the software decoders there. */
    const val SOFTWARE_DECODERS = true

    /** Set by the DEBUG_FORCE_EXO_FAIL broadcast: ExoPlayer reports a format failure on open, to exercise the AUTO fallback. */
    @Volatile
    var forceExoFail = false
}
