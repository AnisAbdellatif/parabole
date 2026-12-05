package app.parabole.shared

private val schemeUrl = Regex("""[a-zA-Z][a-zA-Z0-9+.-]*://\S*""")
private val userInfo = Regex("""[^\s/:@]+:[^\s/@]+@\S*""")
private val secretParam = Regex("""(?i)\b(password|passwd|pass|pwd|token|username|user|key|auth)=[^\s&]*""")
private val xtreamPath = Regex("""/(live|movie|series|timeshift|streaming)/[^/\s]+/[^/\s]+/\S*""")

/** Removes anything that can carry credentials from a native log line or error text. */
fun scrubUrls(text: String): String = text
    .replace(schemeUrl, "<url>")
    .replace(userInfo, "<url>")
    .replace(xtreamPath, "<path>")
    .replace(secretParam, "$1=<hidden>")

/** libmpv/libVLC log level filter + scrubber; only warnings and worse are logged. */
object NativeLog {
    const val WARN_LEVEL_MPV = 30

    fun line(source: String, text: String): String = "$source: ${scrubUrls(text).trim().take(200)}"

    fun mpvEnabled(level: Int) = level in 1..WARN_LEVEL_MPV
}

private val streamScheme = Regex("""^(https?|rtmps?|rtsp|udp|rtp|mms)://\S+$""", RegexOption.IGNORE_CASE)

/** Playlist content is untrusted: engines only get network stream URLs, never file:, content: or asset:. */
fun isStreamUrl(url: String): Boolean = streamScheme.matches(url)
