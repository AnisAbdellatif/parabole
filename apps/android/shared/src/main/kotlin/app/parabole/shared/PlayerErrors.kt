package app.parabole.shared

private val urlPattern = Regex("""[a-zA-Z][a-zA-Z0-9+.-]*://\S+""")

private val codeLike = Regex("""[A-Z]{3,}_[A-Z_]+|exception|\b\d{3}\b|\.[a-z]+\(""")

/** Plain-language reason for a playback failure; never contains a URL or the raw provider text. */
fun friendlyError(detail: String?): String {
    val clean = detail.orEmpty().replace(urlPattern, "").trim()
    val d = clean.lowercase()
    return when {
        "401" in d || "403" in d || "forbidden" in d || "unauthor" in d || "denied" in d -> "The provider refused access. Check the source's account."
        "404" in d || "not found" in d || "410" in d -> "This channel is not available right now."
        "timeout" in d || "timed out" in d -> "The stream took too long to respond."
        "network" in d || "connect" in d || "unknown host" in d || "unresolved" in d || "io_" in d || "offline" in d -> "Cannot reach the stream. Check the connection."
        "decod" in d || "codec" in d || "format" in d || "unsupported" in d || "container" in d -> "This device cannot play this video format."
        "5" == d.trim().take(1) && d.trim().length == 3 || "502" in d || "503" in d || "500" in d -> "The provider's server had a problem. Try again shortly."
        clean.length in 8..140 && ' ' in clean && !codeLike.containsMatchIn(clean) -> clean
        else -> "Playback failed."
    }
}

/** Short badge for the picture size, or null while unknown. */
fun qualityLabel(width: Int, height: Int): String? = when {
    width <= 0 || height <= 0 -> null
    height >= 2000 || width >= 3600 -> "4K"
    height >= 1000 || width >= 1800 -> "FHD"
    height >= 700 || width >= 1200 -> "HD"
    else -> "SD"
}
