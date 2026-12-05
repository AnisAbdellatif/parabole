package app.parabole.shared

/** Selectable player engines; [AUTO] is a policy, not an engine. [key] is what the settings store holds. */
enum class PlayerEngineId(val key: String) {
    AUTO("auto"),
    EXOPLAYER("exoplayer"),
    EXOPLAYER_FFMPEG("exoplayer_ffmpeg"),
    MPV("mpv"),
    VLC("vlc");

    companion object {
        /** Unknown or stale stored values fall back to [AUTO]. */
        fun fromKey(key: String?): PlayerEngineId = entries.firstOrNull { it.key == key } ?: AUTO

        fun fromName(name: String?): PlayerEngineId = entries.firstOrNull { it.name.equals(name, ignoreCase = true) } ?: AUTO
    }
}
