package app.parabole.shared

/** Up to two initials for a logo fallback: "Sky Sports News" -> "SS", "bbc one" -> "BO", "" -> "?". */
fun initialsOf(name: String): String {
    val words = name.trim().split(Regex("\\s+")).filter { w -> w.any { it.isLetterOrDigit() } }
    val letters = words.take(2).mapNotNull { w -> w.firstOrNull { it.isLetterOrDigit() } }
    return if (letters.isEmpty()) "?" else letters.joinToString("").uppercase()
}

/** Remote artwork is only fetched over http(s); everything else (file:, content:, junk) is ignored. */
fun isHttpUrl(url: String): Boolean =
    url.startsWith("http://", ignoreCase = true) || url.startsWith("https://", ignoreCase = true)

/** "14:05" style clock text from epoch seconds in the given offset (seconds east of UTC). */
fun clockText(epochS: Long, offsetS: Int): String {
    val t = Math.floorMod(epochS + offsetS, 86_400L)
    return "%02d:%02d".format(t / 3600, t / 60 % 60)
}

/** "1:05:09" / "5:09" from seconds. */
fun durationText(seconds: Double): String {
    val s = seconds.toLong().coerceAtLeast(0)
    return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
}

/** Local wall-clock "HH:mm" for epoch seconds, DST-aware. */
fun clockLocal(epochS: Long, tz: java.util.TimeZone = java.util.TimeZone.getDefault()): String =
    clockText(epochS, tz.getOffset(epochS * 1000) / 1000)

/** "14:00 – 15:00" or null when either end is missing. */
fun timeRange(start: Long?, end: Long?, tz: java.util.TimeZone = java.util.TimeZone.getDefault()): String? =
    if (start == null || end == null) null else "${clockLocal(start, tz)} – ${clockLocal(end, tz)}"
