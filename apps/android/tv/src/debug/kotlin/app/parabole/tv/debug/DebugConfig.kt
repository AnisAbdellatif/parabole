package app.parabole.tv.debug

object DebugConfig {
    /** Emulator hardware codecs are broken (SELinux denial on the first buffer); prefer the software decoders there. */
    const val SOFTWARE_DECODERS = true
}
